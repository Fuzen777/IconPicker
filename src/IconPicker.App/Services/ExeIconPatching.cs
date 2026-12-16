using IconPicker.App.Views;
using IconPicker.Core.Applying;
using IconPicker.Core.Patching;
using IconPicker.Core.Shell;
using Microsoft.UI.Xaml.Controls;

namespace IconPicker.App.Services;

/// <summary>
/// Patches exe icons and restores them for "Single" and Patched Apps: saves the original first, runs the change, asks for admin rights only when Windows refuses it, records the patch, and refreshes Windows' icon cache.
/// </summary>
internal sealed class ExeIconPatching(PatchedAppStore store, ElevatedRetry elevatedRetry, DialogService dialogs)
{
    public PatchedAppStore Store { get; } = store;

    /// <summary>Raised on the UI thread after an exe was patched, restored or forgotten.</summary>
    public event EventHandler? Changed;

    /// <summary>Asks which exe to patch and whether to keep a full copy of it. Null when cancelled.</summary>
    /// <param name="exePaths">The folder's exes that hold an icon, the one to start with first.</param>
    public async Task<(string ExePath, bool KeepsFullCopy)?> AskAsync(string folderPath, IReadOnlyList<string> exePaths)
    {
        var antiCheat = await Task.Run(() => AntiCheatDetector.Detect(new DirectoryInfo(folderPath)));
        var dialog = new PatchExeDialog(folderPath, exePaths, Store, antiCheat);
        return await dialogs.ShowAsync(dialog) == ContentDialogResult.Primary ? (dialog.SelectedExePath, dialog.KeepsFullCopy) : null;
    }

    /// <summary>Gives the exe the icon, saving its original first (and a full copy when asked).</summary>
    public async Task<ExeIconOutcome> PatchAsync(string exePath, Core.Candidates.IconSource source, bool keepFullCopy)
    {
        byte[] iconFile;
        try
        {
            iconFile = await IconTargetResolver.CreateIconFileAsync(source, CancellationToken.None);
        }
        catch (IconSourceException exception)
        {
            return new ExeIconOutcome(ExeIconResult.Failed, exception.Message);
        }
        return await PatchAsync(exePath, iconFile, keepFullCopy);
    }

    /// <summary>Gives the exe its patched icon again, after an update brought the original back. The new version's original is saved first.</summary>
    public async Task<ExeIconOutcome> ReapplyAsync(PatchedApp app)
    {
        var iconFile = await File.ReadAllBytesAsync(Store.GetIconPath(app));
        return await PatchAsync(app.ExePath, iconFile, keepFullCopy: false);
    }

    /// <summary>Puts the original back (the full copy when one was kept, otherwise the saved icon) and forgets the exe. Only for an exe still as the patch left it.</summary>
    public async Task<ExeIconOutcome> RestoreAsync(PatchedApp app)
    {
        var operation = app.HasFullCopy && File.Exists(Store.GetFullCopyPath(app))
            ? new ExeIconOperation(ExeIconOperationKind.RestoreCopy, app.ExePath, Store.GetFullCopyPath(app))
            : new ExeIconOperation(ExeIconOperationKind.RestoreIcon, app.ExePath, Store.GetBackupPath(app));
        var outcome = await RunAsync(operation);
        if (outcome.Result == ExeIconResult.Applied)
        {
            await Store.ForgetAsync(app.Id);
            Changed?.Invoke(this, EventArgs.Empty);
        }
        return outcome;
    }

    /// <summary>Takes the exe off the list, deleting what was saved for it; the exe stays as it is.</summary>
    public async Task ForgetAsync(PatchedApp app)
    {
        await Store.ForgetAsync(app.Id);
        Changed?.Invoke(this, EventArgs.Empty);
    }

    public async Task ConfirmAndRestartExplorerAsync()
    {
        if (await dialogs.ConfirmAsync(Strings.Get("RestartExplorerConfirmTitle"), Strings.Get("RestartExplorerConfirmMessage"), Strings.Get("RestartExplorerConfirmButton")))
        {
            await ExplorerRestarter.RestartAsync();
        }
    }

    private async Task<ExeIconOutcome> PatchAsync(string exePath, byte[] iconFile, bool keepFullCopy)
    {
        PatchDraft draft;
        try
        {
            draft = await Task.Run(() => Store.PrepareAsync(exePath, iconFile, keepFullCopy));
        }
        catch (PatchPreparationException exception)
        {
            return new ExeIconOutcome(exception.Result);
        }
        catch (Exception exception) when (exception is IOException or UnauthorizedAccessException)
        {
            ErrorLog.Write(exception);
            return new ExeIconOutcome(ExeIconResult.Failed, exception.Message);
        }
        var outcome = await RunAsync(new ExeIconOperation(ExeIconOperationKind.Patch, draft.ExePath, draft.IconPath));
        if (outcome.Result == ExeIconResult.Applied)
        {
            await Store.CommitAsync(draft);
            Changed?.Invoke(this, EventArgs.Empty);
        }
        else
        {
            await Store.DiscardAsync(draft);
        }
        return outcome;
    }

    /// <summary>Runs the change, in the elevated helper when Windows refuses it here.</summary>
    private async Task<ExeIconOutcome> RunAsync(ExeIconOperation operation)
    {
        var outcome = await Task.Run(() => ExeIconPatcher.Run(operation));
        if (outcome.Result == ExeIconResult.Refused)
        {
            outcome = await elevatedRetry.RunAsync(operation) ?? new ExeIconOutcome(ExeIconResult.AdminDeclined);
        }
        if (outcome.Result == ExeIconResult.Applied)
        {
            await ShellNotifier.RefreshExeIconAsync(operation.ExePath);
        }
        return outcome;
    }
}
