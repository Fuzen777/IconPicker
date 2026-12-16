using IconPicker.App.ViewModels;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Navigation;

namespace IconPicker.App.Views;

/// <summary>Patched Apps: the exes whose own icon the app replaced, read afresh each visit, since an update can change them at any time.</summary>
public sealed partial class PatchedAppsPage : Page
{
    public PatchedAppsPage()
    {
        ViewModel = new PatchedAppsViewModel(App.Services);
        InitializeComponent();
    }

    public PatchedAppsViewModel ViewModel { get; }

    protected override async void OnNavigatedTo(NavigationEventArgs e)
    {
        base.OnNavigatedTo(e);
        await ViewModel.LoadAsync();
    }
}
