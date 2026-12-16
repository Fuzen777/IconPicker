using System.Text.Json;
using System.Text.Json.Serialization;

namespace IconPicker.Core.Patching;

/// <summary>An exe whose icon the app replaced.</summary>
/// <param name="Id">Names its folder of saved files.</param>
/// <param name="ExePath">The exe's full path.</param>
/// <param name="PatchedAt">When it was last patched.</param>
/// <param name="OriginalSize">The original exe's size in bytes.</param>
/// <param name="HasFullCopy">A full copy of the original exe was kept, so restoring gives back the exact file.</param>
/// <param name="WasSigned">The original exe was signed.</param>
/// <param name="PatchedSize">The exe's size right after the patch, to tell when an update replaced it.</param>
/// <param name="PatchedWriteTime">The exe's last write time right after the patch, for the same.</param>
public sealed record PatchedApp(string Id, string ExePath, DateTimeOffset PatchedAt, long OriginalSize, bool HasFullCopy, bool WasSigned, long PatchedSize, DateTime PatchedWriteTime);

public enum PatchedAppState
{
    /// <summary>The exe is as the patch left it.</summary>
    Patched,

    /// <summary>The exe changed since: usually an update that brought its own icon back.</summary>
    Changed,

    /// <summary>The exe is gone.</summary>
    Missing,
}

/// <summary>A patch being made: its saved files are written, and it is recorded once the exe is changed, or dropped if it isn't.</summary>
/// <param name="Id">The patched app's id.</param>
/// <param name="ExePath">The exe.</param>
/// <param name="IconPath">The new icon, waiting to be applied.</param>
/// <param name="Previous">The record kept for this exe so far, or null for a first patch.</param>
/// <param name="HasFullCopy">A full copy of the original is kept.</param>
/// <param name="OriginalSize">The original exe's size.</param>
/// <param name="WasSigned">The original exe was signed.</param>
/// <param name="IsBackupNew">The original was saved now, rather than kept from an earlier patch.</param>
public sealed record PatchDraft(string Id, string ExePath, string IconPath, PatchedApp? Previous, bool HasFullCopy, long OriginalSize, bool WasSigned, bool IsBackupNew);

/// <summary>The exe could not be patched, so nothing was saved for it.</summary>
public sealed class PatchPreparationException(ExeIconResult result) : Exception(result.ToString())
{
    public ExeIconResult Result { get; } = result;
}

/// <summary>
/// The exes the app patched, in its data folder's Patched apps: patched.json listing them, and a folder per exe holding its original main icon (original-icon.json, and original.ico to show it),
/// the icon it was given (icon.ico, to apply it again after an update) and, when asked for, a full copy of the original exe (original.exe).
/// </summary>
public sealed class PatchedAppStore(string rootFolder)
{
    private const string IndexFileName = "patched.json";
    private const string BackupFileName = "original-icon.json";
    private const string OriginalIconFileName = "original.ico";
    private const string IconFileName = "icon.ico";
    private const string PendingIconFileName = "icon.pending.ico";
    private const string FullCopyFileName = "original.exe";

    private readonly SemaphoreSlim _writeLock = new(1, 1);

    public string RootFolder { get; } = rootFolder;

    private string IndexPath => Path.Combine(RootFolder, IndexFileName);

    public string GetFolder(string id)
    {
        return Path.Combine(RootFolder, id);
    }

    public string GetBackupPath(PatchedApp app)
    {
        return Path.Combine(GetFolder(app.Id), BackupFileName);
    }

    public string GetOriginalIconPath(PatchedApp app)
    {
        return Path.Combine(GetFolder(app.Id), OriginalIconFileName);
    }

    public string GetIconPath(PatchedApp app)
    {
        return Path.Combine(GetFolder(app.Id), IconFileName);
    }

    public string GetFullCopyPath(PatchedApp app)
    {
        return Path.Combine(GetFolder(app.Id), FullCopyFileName);
    }

    /// <summary>The patched exes, most recently patched first.</summary>
    public List<PatchedApp> List()
    {
        return ReadIndex().OrderByDescending(app => app.PatchedAt).ToList();
    }

    public PatchedApp? Find(string exePath)
    {
        var fullPath = Path.GetFullPath(exePath);
        return ReadIndex().FirstOrDefault(app => string.Equals(app.ExePath, fullPath, StringComparison.OrdinalIgnoreCase));
    }

    public static PatchedAppState GetState(PatchedApp app)
    {
        var exe = new FileInfo(app.ExePath);
        if (!exe.Exists)
        {
            return PatchedAppState.Missing;
        }
        return exe.Length == app.PatchedSize && exe.LastWriteTimeUtc == app.PatchedWriteTime ? PatchedAppState.Patched : PatchedAppState.Changed;
    }

    /// <summary>
    /// Saves what a patch needs before the exe changes: the new icon, and the original main icon (with a full copy of the exe when <paramref name="keepFullCopy"/>).
    /// An exe already patched and unchanged keeps the original saved the first time, since its icon now is the patched one.
    /// </summary>
    /// <exception cref="PatchPreparationException">The exe has no icon to replace.</exception>
    public async Task<PatchDraft> PrepareAsync(string exePath, byte[] iconFile, bool keepFullCopy, CancellationToken cancellationToken = default)
    {
        var fullPath = Path.GetFullPath(exePath);
        var previous = Find(fullPath);
        var keepsBackup = previous is not null && GetState(previous) == PatchedAppState.Patched;
        var id = previous?.Id ?? Guid.NewGuid().ToString("N")[..12];
        var folder = GetFolder(id);
        Directory.CreateDirectory(folder);
        var pendingIconPath = Path.Combine(folder, PendingIconFileName);
        await File.WriteAllBytesAsync(pendingIconPath, iconFile, cancellationToken).ConfigureAwait(false);
        if (keepsBackup)
        {
            return new PatchDraft(id, fullPath, pendingIconPath, previous, previous!.HasFullCopy, previous.OriginalSize, previous.WasSigned, IsBackupNew: false);
        }
        var backup = ExeIconPatcher.ReadMainIcon(fullPath);
        if (backup is null)
        {
            File.Delete(pendingIconPath);
            if (previous is null)
            {
                DeleteFolder(folder);
            }
            throw new PatchPreparationException(ExeIconResult.NoIcon);
        }
        var inspection = ExeIconPatcher.Inspect(fullPath);
        ExeIconPatcher.WriteBackup(Path.Combine(folder, BackupFileName), backup);
        await File.WriteAllBytesAsync(Path.Combine(folder, OriginalIconFileName), backup.ToIconFile(), cancellationToken).ConfigureAwait(false);
        var fullCopyPath = Path.Combine(folder, FullCopyFileName);
        // A copy from before an update is of the old version, which restoring must never bring back.
        DeleteFile(fullCopyPath);
        if (keepFullCopy)
        {
            await Task.Run(() => File.Copy(fullPath, fullCopyPath, overwrite: true), cancellationToken).ConfigureAwait(false);
            File.SetAttributes(fullCopyPath, FileAttributes.Normal);
        }
        return new PatchDraft(id, fullPath, pendingIconPath, previous, keepFullCopy, inspection.Size, inspection.IsSigned, IsBackupNew: true);
    }

    /// <summary>Records the patch once the exe has changed.</summary>
    public async Task<PatchedApp> CommitAsync(PatchDraft draft)
    {
        File.Move(draft.IconPath, Path.Combine(GetFolder(draft.Id), IconFileName), overwrite: true);
        var exe = new FileInfo(draft.ExePath);
        var app = new PatchedApp(draft.Id, draft.ExePath, DateTimeOffset.Now, draft.OriginalSize, draft.HasFullCopy, draft.WasSigned, exe.Length, exe.LastWriteTimeUtc);
        await UpdateIndexAsync(index =>
        {
            index.RemoveAll(other => other.Id == draft.Id);
            index.Add(app);
        }).ConfigureAwait(false);
        return app;
    }

    /// <summary>Drops a patch that didn't happen. When it saved the original afresh, the exe is no longer one the app patched, so its record goes too.</summary>
    public async Task DiscardAsync(PatchDraft draft)
    {
        DeleteFile(draft.IconPath);
        if (draft.IsBackupNew)
        {
            await ForgetAsync(draft.Id).ConfigureAwait(false);
        }
    }

    /// <summary>Takes an exe off the list and deletes what was saved for it.</summary>
    public async Task ForgetAsync(string id)
    {
        await UpdateIndexAsync(index => index.RemoveAll(app => app.Id == id)).ConfigureAwait(false);
        DeleteFolder(GetFolder(id));
    }

    private async Task UpdateIndexAsync(Action<List<PatchedApp>> change)
    {
        await _writeLock.WaitAsync().ConfigureAwait(false);
        try
        {
            Directory.CreateDirectory(RootFolder);
            var index = ReadIndex();
            change(index);
            var temporaryPath = IndexPath + ".tmp";
            await File.WriteAllBytesAsync(temporaryPath, JsonSerializer.SerializeToUtf8Bytes(index, PatchedAppJsonContext.Default.ListPatchedApp)).ConfigureAwait(false);
            File.Move(temporaryPath, IndexPath, overwrite: true);
        }
        finally
        {
            _writeLock.Release();
        }
    }

    /// <summary>The list as saved, without entries whose saved original is gone. An unreadable list counts as empty.</summary>
    private List<PatchedApp> ReadIndex()
    {
        try
        {
            if (!File.Exists(IndexPath))
            {
                return [];
            }
            var index = JsonSerializer.Deserialize(File.ReadAllBytes(IndexPath), PatchedAppJsonContext.Default.ListPatchedApp) ?? [];
            return index.Where(app => app is not null && IsValidId(app.Id) && Path.IsPathFullyQualified(app.ExePath) && File.Exists(GetBackupPath(app))).ToList();
        }
        catch (Exception exception) when (exception is IOException or UnauthorizedAccessException or JsonException or NotSupportedException or ArgumentException)
        {
            return [];
        }
    }

    private static bool IsValidId(string? id)
    {
        return id is { Length: 12 } && id.All(char.IsAsciiHexDigitLower);
    }

    private static void DeleteFile(string filePath)
    {
        if (File.Exists(filePath))
        {
            File.SetAttributes(filePath, FileAttributes.Normal);
            File.Delete(filePath);
        }
    }

    private static void DeleteFolder(string folder)
    {
        if (!Directory.Exists(folder))
        {
            return;
        }
        foreach (var file in Directory.EnumerateFiles(folder))
        {
            File.SetAttributes(file, FileAttributes.Normal);
        }
        Directory.Delete(folder, recursive: true);
    }
}

[JsonSourceGenerationOptions(WriteIndented = true)]
[JsonSerializable(typeof(List<PatchedApp>))]
internal sealed partial class PatchedAppJsonContext : JsonSerializerContext;
