using System.ComponentModel;
using System.Diagnostics;
using System.Text.Json;
using System.Text.Json.Serialization;
using IconPicker.Core.Icons;
using Windows.Win32;
using Windows.Win32.System.Threading;

namespace IconPicker.Core.Patching;

public enum ExeIconOperationKind
{
    /// <summary>Give the exe the icon in <see cref="ExeIconOperation.InputPath"/> (an .ico file).</summary>
    Patch,

    /// <summary>Put back the main icon saved in <see cref="ExeIconOperation.InputPath"/> (a saved <see cref="IconResourceBackup"/>).</summary>
    RestoreIcon,

    /// <summary>Put back the full copy of the original exe at <see cref="ExeIconOperation.InputPath"/>.</summary>
    RestoreCopy,
}

/// <summary>One change to an exe, run by the app or, when Windows refuses it, by the elevated helper.</summary>
/// <param name="Kind">What to do.</param>
/// <param name="ExePath">The exe's full path.</param>
/// <param name="InputPath">The file it is done from, in the app's data folder.</param>
public sealed record ExeIconOperation(ExeIconOperationKind Kind, string ExePath, string InputPath);

public enum ExeIconResult
{
    Applied,

    /// <summary>The app is running; it has to be closed first.</summary>
    Running,

    /// <summary>Windows refused access; the elevated helper may manage.</summary>
    Refused,

    /// <summary>Admin rights were asked for and not granted.</summary>
    AdminDeclined,

    /// <summary>The exe has no icon to replace.</summary>
    NoIcon,

    /// <summary>The exe carries data after its code, which Windows' resource editor would drop.</summary>
    AppendedData,

    /// <summary>The exe, or the file to restore it from, is gone.</summary>
    Missing,

    Failed,
}

/// <summary>What happened to one exe.</summary>
/// <param name="Result">How it went.</param>
/// <param name="FailureMessage">Windows' own message, for <see cref="ExeIconResult.Failed"/>.</param>
public sealed record ExeIconOutcome(ExeIconResult Result, string? FailureMessage = null);

/// <summary>What the patch dialog tells before an exe is changed.</summary>
/// <param name="Size">The exe's size in bytes, which a full copy takes.</param>
/// <param name="HasIcon">It holds an icon to replace.</param>
/// <param name="IsSigned">It carries a signature, which a patch breaks.</param>
/// <param name="HasAppendedData">It carries data after its code, so it can't be patched.</param>
/// <param name="IsRunning">The app is running.</param>
public sealed record ExeInspection(long Size, bool HasIcon, bool IsSigned, bool HasAppendedData, bool IsRunning)
{
    public bool CanPatch => HasIcon && !HasAppendedData;
}

/// <summary>
/// Replaces the main icon inside an exe, and puts the original back. Every change is made on a copy beside the exe, then swapped in with ReplaceFile, which keeps the exe's permissions and attributes,
/// so an exe is never left half-written.
/// </summary>
public static class ExeIconPatcher
{
    private const int SharingViolation = unchecked((int)0x80070020);
    private const int LockViolation = unchecked((int)0x80070021);
    private const string TemporarySuffix = ".iconpicker.tmp";

    public static ExeInspection Inspect(string exePath)
    {
        var layout = PeLayout.Read(exePath);
        var size = File.Exists(exePath) ? new FileInfo(exePath).Length : 0;
        var hasIcon = ExeIconExtractor.CountIcons(exePath) > 0;
        return new ExeInspection(size, hasIcon, layout?.IsSigned == true, layout?.HasAppendedData == true, IsRunning(exePath));
    }

    /// <summary>Whether a running process was started from the exe. Uses limited query rights, which also work on elevated processes.</summary>
    public static bool IsRunning(string exePath)
    {
        var fullPath = Path.GetFullPath(exePath);
        var fileName = Path.GetFileNameWithoutExtension(fullPath);
        foreach (var process in Process.GetProcesses())
        {
            using (process)
            {
                try
                {
                    // Only processes named like the exe can have been started from it, which spares opening every other one.
                    if (!string.Equals(process.ProcessName, fileName, StringComparison.OrdinalIgnoreCase))
                    {
                        continue;
                    }
                    if (string.Equals(GetImagePath(process.Id), fullPath, StringComparison.OrdinalIgnoreCase))
                    {
                        return true;
                    }
                }
                catch (Exception exception) when (exception is InvalidOperationException or Win32Exception)
                {
                    // Exited meanwhile.
                }
            }
        }
        return false;
    }

    /// <summary>Runs one operation and reports how it went. Used by the app and by the elevated helper.</summary>
    public static ExeIconOutcome Run(ExeIconOperation operation)
    {
        try
        {
            if (!File.Exists(operation.ExePath) || !File.Exists(operation.InputPath))
            {
                return new ExeIconOutcome(ExeIconResult.Missing);
            }
            if (IsRunning(operation.ExePath))
            {
                return new ExeIconOutcome(ExeIconResult.Running);
            }
            return operation.Kind switch
            {
                ExeIconOperationKind.Patch => Patch(operation.ExePath, File.ReadAllBytes(operation.InputPath)),
                ExeIconOperationKind.RestoreIcon => RestoreIcon(operation.ExePath, ReadBackup(operation.InputPath)),
                _ => Replace(operation.ExePath, temporaryPath => File.Copy(operation.InputPath, temporaryPath, overwrite: true)),
            };
        }
        catch (UnauthorizedAccessException)
        {
            return new ExeIconOutcome(ExeIconResult.Refused);
        }
        catch (IOException exception) when (exception.HResult is SharingViolation or LockViolation)
        {
            return new ExeIconOutcome(ExeIconResult.Running);
        }
        catch (Exception exception) when (exception is IOException or Win32Exception or JsonException or InvalidDataException or System.Security.SecurityException)
        {
            return new ExeIconOutcome(ExeIconResult.Failed, exception.Message);
        }
    }

    public static IconResourceBackup ReadBackup(string backupPath)
    {
        return JsonSerializer.Deserialize(File.ReadAllBytes(backupPath), PatchingJsonContext.Default.IconResourceBackup)
            ?? throw new InvalidDataException($"{backupPath} holds no saved icon.");
    }

    public static void WriteBackup(string backupPath, IconResourceBackup backup)
    {
        File.WriteAllBytes(backupPath, JsonSerializer.SerializeToUtf8Bytes(backup, PatchingJsonContext.Default.IconResourceBackup));
    }

    /// <summary>The exe's main icon as it is now, to keep before patching, or null when it has none.</summary>
    public static IconResourceBackup? ReadMainIcon(string exePath)
    {
        return ExeIconResources.ReadMainIcon(exePath);
    }

    private static ExeIconOutcome Patch(string exePath, byte[] iconFile)
    {
        var images = IcoFileBuilder.ReadImages(iconFile) ?? throw new InvalidDataException("The new icon is not a valid .ico file.");
        if (images.Count == 0)
        {
            throw new InvalidDataException("The new icon holds no image.");
        }
        return Rewrite(exePath, (temporaryPath, current) => ExeIconResources.ReplaceMainIcon(temporaryPath, current, images));
    }

    private static ExeIconOutcome RestoreIcon(string exePath, IconResourceBackup original)
    {
        return Rewrite(exePath, (temporaryPath, current) => ExeIconResources.RestoreMainIcon(temporaryPath, current, original));
    }

    /// <summary>Changes the main icon of a copy of the exe, with its signature taken off, then swaps the copy in.</summary>
    private static ExeIconOutcome Rewrite(string exePath, Action<string, IconResourceBackup> change)
    {
        var layout = PeLayout.Read(exePath) ?? throw new InvalidDataException($"{exePath} is not a Windows executable.");
        if (layout.HasAppendedData)
        {
            return new ExeIconOutcome(ExeIconResult.AppendedData);
        }
        if (ExeIconResources.ReadMainIcon(exePath) is not { } current)
        {
            return new ExeIconOutcome(ExeIconResult.NoIcon);
        }
        return Replace(exePath, temporaryPath =>
        {
            File.Copy(exePath, temporaryPath, overwrite: true);
            File.SetAttributes(temporaryPath, FileAttributes.Normal);
            layout.RemoveSignature(temporaryPath);
            change(temporaryPath, current);
        });
    }

    /// <summary>Writes the new exe beside the old one, then swaps it in. ReplaceFile gives it the old one's permissions, attributes and creation time.</summary>
    private static ExeIconOutcome Replace(string exePath, Action<string> writeReplacement)
    {
        var temporaryPath = exePath + TemporarySuffix;
        try
        {
            writeReplacement(temporaryPath);
            File.Replace(temporaryPath, exePath, destinationBackupFileName: null, ignoreMetadataErrors: true);
            return new ExeIconOutcome(ExeIconResult.Applied);
        }
        finally
        {
            try
            {
                if (File.Exists(temporaryPath))
                {
                    File.SetAttributes(temporaryPath, FileAttributes.Normal);
                    File.Delete(temporaryPath);
                }
            }
            catch (Exception exception) when (exception is IOException or UnauthorizedAccessException)
            {
                // Left beside the exe; harmless, and replaced by the next attempt.
            }
        }
    }

    private static unsafe string? GetImagePath(int processId)
    {
        using var process = PInvoke.OpenProcess_SafeHandle(PROCESS_ACCESS_RIGHTS.PROCESS_QUERY_LIMITED_INFORMATION, false, (uint)processId);
        if (process.IsInvalid)
        {
            return null;
        }
        Span<char> buffer = stackalloc char[1024];
        var length = (uint)buffer.Length;
        return PInvoke.QueryFullProcessImageName(process, PROCESS_NAME_FORMAT.PROCESS_NAME_WIN32, buffer, ref length) ? buffer[..(int)length].ToString() : null;
    }
}

[JsonSerializable(typeof(IconResourceBackup))]
internal sealed partial class PatchingJsonContext : JsonSerializerContext;
