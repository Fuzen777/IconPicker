using System.Collections.ObjectModel;
using System.Diagnostics;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using IconPicker.App.Services;
using IconPicker.Core.Candidates;
using IconPicker.Core.Icons;
using IconPicker.Core.Patching;
using Microsoft.Extensions.DependencyInjection;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;

namespace IconPicker.App.ViewModels;

/// <summary>Patched Apps: every exe whose icon the app replaced, to restore its original, apply the icon again after an update, or forget it.</summary>
public sealed partial class PatchedAppsViewModel : ObservableObject
{
    private const int RowIconSize = 48;

    private readonly ExeIconPatching _patching;
    private readonly ThumbnailLoader _thumbnailLoader;
    private readonly DialogService _dialogs;

    internal PatchedAppsViewModel(IServiceProvider services)
    {
        _patching = services.GetRequiredService<ExeIconPatching>();
        _thumbnailLoader = services.GetRequiredService<ThumbnailLoader>();
        _dialogs = services.GetRequiredService<DialogService>();
    }

    public ObservableCollection<PatchedAppViewModel> Apps { get; } = [];

    public StatusMessage Status { get; } = new();

    [ObservableProperty]
    public partial bool IsEmpty { get; private set; }

    [ObservableProperty]
    public partial bool IsBusy { get; private set; }

    public async Task LoadAsync()
    {
        var apps = await Task.Run(() => _patching.Store.List().Select(app => (App: app, State: PatchedAppStore.GetState(app))).ToList());
        Apps.Clear();
        foreach (var (app, state) in apps)
        {
            var row = new PatchedAppViewModel(app, state, this);
            Apps.Add(row);
            _ = LoadIconAsync(row);
        }
        IsEmpty = Apps.Count == 0;
    }

    internal async Task RestoreAsync(PatchedAppViewModel row)
    {
        await RunAsync(row, () => _patching.RestoreAsync(row.App), "ExeOutcomeRestoredTitle");
    }

    internal async Task ReapplyAsync(PatchedAppViewModel row)
    {
        await RunAsync(row, () => _patching.ReapplyAsync(row.App), "ExeOutcomePatchedTitle");
    }

    internal async Task ForgetAsync(PatchedAppViewModel row)
    {
        if (!await _dialogs.ConfirmAsync(Strings.Format("ForgetPatchedAppTitle", row.Name), Strings.Get("ForgetPatchedAppMessage"), Strings.Get("ForgetPatchedAppButton")))
        {
            return;
        }
        try
        {
            await _patching.ForgetAsync(row.App);
        }
        catch (Exception exception) when (exception is IOException or UnauthorizedAccessException)
        {
            ErrorLog.Write(exception);
            Status.Show(InfoBarSeverity.Error, Strings.Format("ForgetPatchedAppFailedTitle", row.Name), exception.Message);
        }
        await LoadAsync();
    }

    internal static void OpenFolder(PatchedAppViewModel row)
    {
        var folderPath = Path.GetDirectoryName(row.App.ExePath);
        if (folderPath is not null && Directory.Exists(folderPath))
        {
            Process.Start(new ProcessStartInfo(folderPath) { UseShellExecute = true })?.Dispose();
        }
    }

    [RelayCommand]
    private Task RestartExplorerAsync()
    {
        return _patching.ConfirmAndRestartExplorerAsync();
    }

    private async Task RunAsync(PatchedAppViewModel row, Func<Task<ExeIconOutcome>> change, string appliedTitleKey)
    {
        if (IsBusy)
        {
            return;
        }
        IsBusy = true;
        Status.Close();
        try
        {
            var outcome = await change();
            DisplayText.ShowExeOutcome(Status, outcome, row.App.ExePath, appliedTitleKey, RestartExplorerCommand);
        }
        catch (Exception exception) when (exception is IOException or UnauthorizedAccessException)
        {
            ErrorLog.Write(exception);
            DisplayText.ShowExeOutcome(Status, new ExeIconOutcome(ExeIconResult.Failed, exception.Message), row.App.ExePath, appliedTitleKey, RestartExplorerCommand);
        }
        finally
        {
            IsBusy = false;
        }
        await LoadAsync();
    }

    /// <summary>The exe's icon as it is now, or its saved original when the exe is gone.</summary>
    private async Task LoadIconAsync(PatchedAppViewModel row)
    {
        var app = row.App;
        var originalIconPath = _patching.Store.GetOriginalIconPath(app);
        row.Icon = await _thumbnailLoader.LoadAsync(() => row.State == PatchedAppState.Missing
            ? RenderOriginalAsync(originalIconPath)
            : IconPreviewRenderer.RenderAsync(new Core.Candidates.IconSource(app.ExePath, IconSourceKind.Module), RowIconSize));
    }

    private static async Task<Windows.Graphics.Imaging.SoftwareBitmap?> RenderOriginalAsync(string originalIconPath)
    {
        return File.Exists(originalIconPath) ? await IconPreviewRenderer.RenderIconFileAsync(await File.ReadAllBytesAsync(originalIconPath), RowIconSize) : null;
    }
}

/// <summary>One patched exe in Patched Apps.</summary>
public sealed partial class PatchedAppViewModel : ObservableObject
{
    private readonly PatchedAppsViewModel _owner;

    internal PatchedAppViewModel(PatchedApp app, PatchedAppState state, PatchedAppsViewModel owner)
    {
        App = app;
        State = state;
        _owner = owner;
    }

    public PatchedApp App { get; }

    public PatchedAppState State { get; }

    public string Name => Path.GetFileNameWithoutExtension(App.ExePath);

    public string ExePath => App.ExePath;

    /// <summary>What screen readers call its row.</summary>
    public override string ToString()
    {
        return Name;
    }

    [ObservableProperty]
    public partial ImageSource? Icon { get; set; }

    /// <summary>When it was patched, and what restoring it gives back.</summary>
    public string Details => Strings.Format(
        "PatchedAppDetails",
        App.PatchedAt.LocalDateTime.ToString("g", System.Globalization.CultureInfo.CurrentCulture),
        App.HasFullCopy ? Strings.Format("PatchedAppFullCopy", DisplayText.FileSize(App.OriginalSize)) : Strings.Get("PatchedAppIconOnly"));

    /// <summary>Why it can't be restored, when it can't.</summary>
    public string StateText => State switch
    {
        PatchedAppState.Changed => Strings.Get("PatchedAppChanged"),
        PatchedAppState.Missing => Strings.Get("PatchedAppMissing"),
        _ => "",
    };

    public Visibility StateVisibility => State == PatchedAppState.Patched ? Visibility.Collapsed : Visibility.Visible;

    public InfoBarSeverity StateSeverity => State == PatchedAppState.Missing ? InfoBarSeverity.Error : InfoBarSeverity.Warning;

    public bool CanRestore => State == PatchedAppState.Patched;

    public bool CanReapply => State == PatchedAppState.Changed;

    public bool CanOpenFolder => State != PatchedAppState.Missing;

    [RelayCommand(CanExecute = nameof(CanRestore))]
    private Task RestoreAsync()
    {
        return _owner.RestoreAsync(this);
    }

    [RelayCommand]
    private Task ReapplyAsync()
    {
        return _owner.ReapplyAsync(this);
    }

    [RelayCommand]
    private Task ForgetAsync()
    {
        return _owner.ForgetAsync(this);
    }

    [RelayCommand(CanExecute = nameof(CanOpenFolder))]
    private void OpenFolder()
    {
        PatchedAppsViewModel.OpenFolder(this);
    }
}
