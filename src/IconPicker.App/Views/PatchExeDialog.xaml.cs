using IconPicker.App.Services;
using IconPicker.App.ViewModels;
using IconPicker.Core.Patching;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace IconPicker.App.Views;

/// <summary>
/// Asks before an exe's own icon is replaced: which exe when the folder has several, what the patch breaks (a signature, anti-cheat), what can't be patched,
/// and whether to keep a full copy of the exe besides its original icon, showing what that copy takes.
/// </summary>
public sealed partial class PatchExeDialog : ContentDialog
{
    private readonly IReadOnlyList<string> _exePaths;
    private readonly PatchedAppStore _store;
    private readonly string? _antiCheat;
    private int _inspectionVersion;

    /// <param name="folderPath">The folder the exes are in, which their names are shown from.</param>
    /// <param name="exePaths">The exes that can be patched, the one to start with first.</param>
    /// <param name="antiCheat">The anti-cheat found in the folder, or null.</param>
    internal PatchExeDialog(string folderPath, IReadOnlyList<string> exePaths, PatchedAppStore store, string? antiCheat)
    {
        _exePaths = exePaths;
        _store = store;
        _antiCheat = antiCheat;
        InitializeComponent();
        PrimaryButtonText = Strings.Get("PatchExeConfirmButton");
        CloseButtonText = Strings.Get("CancelButton");
        foreach (var exePath in exePaths)
        {
            ExeBox.Items.Add(Path.GetRelativePath(folderPath, exePath));
        }
        ExeBox.Visibility = exePaths.Count > 1 ? Visibility.Visible : Visibility.Collapsed;
        if (antiCheat is not null)
        {
            AntiCheatWarning.Title = Strings.Format("PatchExeAntiCheatTitle", antiCheat);
        }
        ExeBox.SelectedIndex = 0;
    }

    /// <summary>The exe chosen, once the dialog was confirmed.</summary>
    public string SelectedExePath => _exePaths[Math.Max(0, ExeBox.SelectedIndex)];

    /// <summary>Whether a full copy of the exe is kept besides its original icon.</summary>
    public bool KeepsFullCopy => FullCopyPanel.Visibility == Visibility.Visible && FullCopyBox.IsChecked == true;

    private async void OnExeSelectionChanged(object sender, SelectionChangedEventArgs eventArgs)
    {
        var exePath = SelectedExePath;
        var version = ++_inspectionVersion;
        Title = Strings.Format("PatchExeDialogTitle", Path.GetFileName(exePath));
        IsPrimaryButtonEnabled = false;
        var (inspection, isAlreadyPatched) = await Task.Run(() =>
        {
            var previous = _store.Find(exePath);
            return (ExeIconPatcher.Inspect(exePath), previous is not null && PatchedAppStore.GetState(previous) == PatchedAppState.Patched);
        });
        // A later choice may have finished first.
        if (version != _inspectionVersion)
        {
            return;
        }
        RunningWarning.IsOpen = inspection.IsRunning;
        RunningWarning.Title = Strings.Format("PatchExeRunningTitle", Path.GetFileNameWithoutExtension(exePath));
        AppendedDataError.IsOpen = inspection.HasIcon && inspection.HasAppendedData;
        NoIconError.IsOpen = !inspection.HasIcon;
        AntiCheatWarning.IsOpen = _antiCheat is not null && inspection.CanPatch;
        SignedWarning.IsOpen = inspection.IsSigned && inspection.CanPatch && !isAlreadyPatched;
        // An exe already patched can't be copied as it was: the original icon saved the first time stays.
        AlreadyPatchedText.Visibility = isAlreadyPatched && inspection.CanPatch ? Visibility.Visible : Visibility.Collapsed;
        FullCopyPanel.Visibility = !isAlreadyPatched && inspection.CanPatch ? Visibility.Visible : Visibility.Collapsed;
        FullCopyBox.Content = Strings.Format("PatchExeFullCopyBox", DisplayText.FileSize(inspection.Size));
        IsPrimaryButtonEnabled = inspection.CanPatch;
    }
}
