using System.ComponentModel;
using System.Runtime.InteropServices;
using IconPicker.Core.Icons;
using Windows.Win32;
using Windows.Win32.Foundation;
using Windows.Win32.System.LibraryLoader;

namespace IconPicker.Core.Patching;

/// <summary>One image of an icon, as an executable keeps it: a resource of its own, referenced by number from its icon group.</summary>
/// <param name="Id">Its resource number.</param>
/// <param name="Language">Its resource language.</param>
/// <param name="Data">The image, PNG or bitmap.</param>
public sealed record IconImageResource(ushort Id, ushort Language, byte[] Data);

/// <summary>
/// An executable's main icon as it is stored inside it: the icon group Explorer shows (the first one) and the images it lists. Saved before a patch, so the original icon can be put back.
/// </summary>
/// <param name="GroupId">The group's resource number, when it has one.</param>
/// <param name="GroupName">The group's resource name, when it is named by a string instead.</param>
/// <param name="GroupLanguage">The group's resource language.</param>
/// <param name="GroupData">The group itself: a header and a 14-byte entry per image.</param>
/// <param name="Images">The images it lists.</param>
public sealed record IconResourceBackup(ushort GroupId, string? GroupName, ushort GroupLanguage, byte[] GroupData, IReadOnlyList<IconImageResource> Images)
{
    /// <summary>The original icon as an .ico file, to show it.</summary>
    public byte[] ToIconFile()
    {
        var images = new List<IcoImage>();
        var entryCount = GroupData.Length >= 6 ? BitConverter.ToUInt16(GroupData, 4) : 0;
        for (var i = 0; i < entryCount; i++)
        {
            var entryOffset = 6 + (i * 14);
            if (entryOffset + 14 > GroupData.Length)
            {
                break;
            }
            var imageId = BitConverter.ToUInt16(GroupData, entryOffset + 12);
            if (Images.FirstOrDefault(image => image.Id == imageId) is { } image)
            {
                images.Add(new IcoImage(GroupData[entryOffset..(entryOffset + 8)], image.Data));
            }
        }
        return IcoFileBuilder.Build(images);
    }
}

/// <summary>Reads and rewrites the main icon inside an executable through Windows' resource editor (UpdateResource). Only the main icon changes: document icons and other secondary icons stay as they are.</summary>
internal static class ExeIconResources
{
    private const int GroupHeaderSize = 6;
    private const int GroupEntrySize = 14;

    /// <summary>The executable's main icon, or null when it has none.</summary>
    public static IconResourceBackup? ReadMainIcon(string exePath)
    {
        return ExeIconExtractor.WithModule(exePath, module =>
        {
            var groupNames = ExeIconExtractor.GetIconGroupNames(module);
            if (groupNames.Count == 0)
            {
                return null;
            }
            var groupName = groupNames[0];
            var groupLanguage = GetLanguages(module, ExeIconExtractor.ResourceTypeGroupIcon, groupName).FirstOrDefault();
            var groupData = Read(module, ExeIconExtractor.ResourceTypeGroupIcon, groupName, groupLanguage);
            if (groupData is null || groupData.Length < GroupHeaderSize)
            {
                return null;
            }
            var images = new List<IconImageResource>();
            foreach (var imageId in ReadImageIds(groupData).Distinct())
            {
                var imageName = new ExeIconExtractor.ResourceName(imageId, null);
                var languages = GetLanguages(module, ExeIconExtractor.ResourceTypeIcon, imageName);
                if (languages.Count == 0)
                {
                    continue;
                }
                var imageLanguage = languages.Contains(groupLanguage) ? groupLanguage : languages[0];
                if (Read(module, ExeIconExtractor.ResourceTypeIcon, imageName, imageLanguage) is { } imageData)
                {
                    images.Add(new IconImageResource(imageId, imageLanguage, imageData));
                }
            }
            return images.Count == 0 ? null : new IconResourceBackup(groupName.Id, groupName.Name, groupLanguage, groupData, images);
        });
    }

    /// <summary>Every icon image number in use in the executable, so new images get numbers of their own.</summary>
    public static HashSet<ushort> ReadAllImageIds(string exePath)
    {
        return ExeIconExtractor.WithModule(exePath, module =>
        {
            var ids = new HashSet<ushort>();
            ENUMRESNAMEPROCW callback = (callbackModule, resourceType, resourceName, parameter) =>
            {
                var name = ExeIconExtractor.ResourceName.From(resourceName);
                if (name.Name is null)
                {
                    ids.Add(name.Id);
                }
                return true;
            };
            PInvoke.EnumResourceNames(module, ExeIconExtractor.IntResource(ExeIconExtractor.ResourceTypeIcon), callback, 0);
            GC.KeepAlive(callback);
            return ids;
        }) ?? [];
    }

    /// <summary>Replaces the main icon of <paramref name="exePath"/>, which has to be <paramref name="current"/>, with the images of an .ico file. The group keeps its name and language, so Explorer still shows it first.</summary>
    /// <exception cref="Win32Exception">Windows' resource editor failed.</exception>
    public static void ReplaceMainIcon(string exePath, IconResourceBackup current, IReadOnlyList<IcoImage> newImages)
    {
        var usedIds = ReadAllImageIds(exePath);
        var currentIds = current.Images.Select(image => image.Id).ToHashSet();
        var nextId = (ushort)1;
        var newIconImages = new List<IconImageResource>(newImages.Count);
        var groupData = new byte[GroupHeaderSize + (newImages.Count * GroupEntrySize)];
        BitConverter.TryWriteBytes(groupData.AsSpan(2), (ushort)1);
        BitConverter.TryWriteBytes(groupData.AsSpan(4), (ushort)newImages.Count);
        for (var i = 0; i < newImages.Count; i++)
        {
            // Numbers no other icon uses, nor the images being replaced, so a restore can give those back their own numbers.
            while (usedIds.Contains(nextId) || currentIds.Contains(nextId))
            {
                nextId++;
            }
            usedIds.Add(nextId);
            var image = newImages[i];
            var entryOffset = GroupHeaderSize + (i * GroupEntrySize);
            image.EntryHeader.AsSpan(0, 8).CopyTo(groupData.AsSpan(entryOffset));
            BitConverter.TryWriteBytes(groupData.AsSpan(entryOffset + 8), (uint)image.Data.Length);
            BitConverter.TryWriteBytes(groupData.AsSpan(entryOffset + 12), nextId);
            newIconImages.Add(new IconImageResource(nextId, current.GroupLanguage, image.Data));
        }
        Rewrite(exePath, current, current with { GroupData = groupData, Images = newIconImages });
    }

    /// <summary>Puts a saved main icon back in place of <paramref name="current"/>.</summary>
    /// <exception cref="Win32Exception">Windows' resource editor failed.</exception>
    public static void RestoreMainIcon(string exePath, IconResourceBackup current, IconResourceBackup original)
    {
        Rewrite(exePath, current, original);
    }

    /// <summary>Deletes the current group's images, writes the new ones and the new group, in one update.</summary>
    private static unsafe void Rewrite(string exePath, IconResourceBackup current, IconResourceBackup replacement)
    {
        var update = PInvoke.BeginUpdateResource(exePath, false);
        if (update.IsNull)
        {
            throw new Win32Exception(Marshal.GetLastWin32Error());
        }
        var isWritten = false;
        try
        {
            foreach (var image in current.Images)
            {
                Update(update, ExeIconExtractor.ResourceTypeIcon, new ExeIconExtractor.ResourceName(image.Id, null), image.Language, null);
            }
            if (current.GroupId != replacement.GroupId || current.GroupName != replacement.GroupName || current.GroupLanguage != replacement.GroupLanguage)
            {
                Update(update, ExeIconExtractor.ResourceTypeGroupIcon, new ExeIconExtractor.ResourceName(current.GroupId, current.GroupName), current.GroupLanguage, null);
            }
            foreach (var image in replacement.Images)
            {
                Update(update, ExeIconExtractor.ResourceTypeIcon, new ExeIconExtractor.ResourceName(image.Id, null), image.Language, image.Data);
            }
            Update(update, ExeIconExtractor.ResourceTypeGroupIcon, new ExeIconExtractor.ResourceName(replacement.GroupId, replacement.GroupName), replacement.GroupLanguage, replacement.GroupData);
            isWritten = true;
        }
        finally
        {
            if (!PInvoke.EndUpdateResource(update, !isWritten) && isWritten)
            {
                throw new Win32Exception(Marshal.GetLastWin32Error());
            }
        }
    }

    /// <summary>Writes a resource, or deletes it when <paramref name="data"/> is null.</summary>
    private static unsafe void Update(HANDLE update, int resourceType, ExeIconExtractor.ResourceName name, ushort language, byte[]? data)
    {
        BOOL isUpdated;
        fixed (char* namePointer = name.Name)
        fixed (byte* dataPointer = data)
        {
            var resourceName = name.Name is null ? ExeIconExtractor.IntResource(name.Id) : new PCWSTR(namePointer);
            isUpdated = PInvoke.UpdateResource(update, ExeIconExtractor.IntResource(resourceType), resourceName, language, data is null ? null : dataPointer, (uint)(data?.Length ?? 0));
        }
        if (!isUpdated)
        {
            throw new Win32Exception(Marshal.GetLastWin32Error());
        }
    }

    private static List<ushort> ReadImageIds(byte[] groupData)
    {
        var ids = new List<ushort>();
        int entryCount = BitConverter.ToUInt16(groupData, 4);
        for (var i = 0; i < entryCount; i++)
        {
            var entryOffset = GroupHeaderSize + (i * GroupEntrySize);
            if (entryOffset + GroupEntrySize > groupData.Length)
            {
                break;
            }
            ids.Add(BitConverter.ToUInt16(groupData, entryOffset + 12));
        }
        return ids;
    }

    private static unsafe List<ushort> GetLanguages(HMODULE module, int resourceType, ExeIconExtractor.ResourceName name)
    {
        var languages = new List<ushort>();
        ENUMRESLANGPROCW callback = (callbackModule, type, resourceName, language, parameter) =>
        {
            languages.Add(language);
            return true;
        };
        fixed (char* namePointer = name.Name)
        {
            var resourceName = name.Name is null ? ExeIconExtractor.IntResource(name.Id) : new PCWSTR(namePointer);
            PInvoke.EnumResourceLanguages(module, ExeIconExtractor.IntResource(resourceType), resourceName, callback, 0);
        }
        GC.KeepAlive(callback);
        return languages;
    }

    private static unsafe byte[]? Read(HMODULE module, int resourceType, ExeIconExtractor.ResourceName name, ushort language)
    {
        fixed (char* namePointer = name.Name)
        {
            var resourceName = name.Name is null ? ExeIconExtractor.IntResource(name.Id) : new PCWSTR(namePointer);
            var resourceInfo = PInvoke.FindResourceEx(module, ExeIconExtractor.IntResource(resourceType), resourceName, language);
            if (resourceInfo.IsNull)
            {
                return null;
            }
            var resourceSize = PInvoke.SizeofResource(module, resourceInfo);
            var resourceHandle = PInvoke.LoadResource(module, resourceInfo);
            if (resourceHandle.IsNull || resourceSize == 0)
            {
                return null;
            }
            var resourceData = PInvoke.LockResource(resourceHandle);
            return resourceData is null ? null : new ReadOnlySpan<byte>(resourceData, (int)resourceSize).ToArray();
        }
    }
}
