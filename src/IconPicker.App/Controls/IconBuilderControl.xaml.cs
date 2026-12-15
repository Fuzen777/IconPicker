using IconPicker.App.Services;
using IconPicker.App.ViewModels;
using IconPicker.Core.Builder;
using Microsoft.UI.Input;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Windows.Foundation;

namespace IconPicker.App.Controls;

/// <summary>The icon builder, shared by the My icons tab and the dialog opened from a folder's picker. A file dropped on it becomes the glyph, as with Browse.</summary>
public sealed partial class IconBuilderControl : UserControl, IIconFileDropTarget
{
    /// <summary>The preview's 208 px, the 24 px gap and the settings' 300 px: below this, the preview goes above the settings.</summary>
    private const double SideBySideMinimumWidth = 532;

    private bool _isStacked;

    /// <summary>Where the pointer was when the last drag move was applied, while dragging the preview.</summary>
    private Point? _lastPanPoint;

    public static readonly DependencyProperty ViewModelProperty = DependencyProperty.Register(nameof(ViewModel), typeof(IconBuilderViewModel), typeof(IconBuilderControl), new PropertyMetadata(null, OnViewModelChanged));

    public IconBuilderControl()
    {
        InitializeComponent();
        // Handled events too: the slider's own parts may take them first.
        foreach (var slider in new[] { IconSizeSlider, FillZoomSlider })
        {
            slider.AddHandler(PointerWheelChangedEvent, new PointerEventHandler(OnIconSizeWheel), handledEventsToo: true);
            slider.AddHandler(RightTappedEvent, new RightTappedEventHandler(OnIconSizeRightTapped), handledEventsToo: true);
        }
        LargePreviewBorder.PointerEntered += OnPreviewPointerEntered;
        LargePreviewBorder.PointerExited += OnPreviewPointerExited;
        LargePreviewBorder.PointerPressed += OnPreviewPointerPressed;
        LargePreviewBorder.PointerMoved += OnPreviewPointerMoved;
        LargePreviewBorder.PointerReleased += OnPreviewPointerReleased;
        LargePreviewBorder.PointerCaptureLost += OnPreviewPointerCaptureLost;
        LargePreviewBorder.DoubleTapped += OnPreviewDoubleTapped;
        LargePreviewBorder.RightTapped += OnPreviewRightTapped;
    }

    public IconBuilderViewModel? ViewModel
    {
        get => (IconBuilderViewModel?)GetValue(ViewModelProperty);
        set => SetValue(ViewModelProperty, value);
    }

    bool IIconFileDropTarget.TakesDropOn(DependencyObject element)
    {
        return ViewModel is not null;
    }

    /// <summary>The builder holds one glyph: the first file is used.</summary>
    Task IIconFileDropTarget.DropAsync(DependencyObject element, IReadOnlyList<string> iconFiles)
    {
        return ViewModel?.OpenFileAsync(iconFiles[0]) ?? Task.CompletedTask;
    }

    /// <summary>
    /// Picks the layout from the width offered, before laying out: once squeezed below its minimum, the control would still report that minimum as its size, so its actual size can't tell.
    /// </summary>
    protected override Size MeasureOverride(Size availableSize)
    {
        var isStacked = availableSize.Width < SideBySideMinimumWidth;
        if (isStacked != _isStacked)
        {
            _isStacked = isStacked;
            VisualStateManager.GoToState(this, isStacked ? "Stacked" : "SideBySide", useTransitions: false);
        }
        return base.MeasureOverride(availableSize);
    }

    private static void OnViewModelChanged(DependencyObject owner, DependencyPropertyChangedEventArgs eventArgs)
    {
        ((IconBuilderControl)owner).Bindings.Update();
    }

    private void OnIconSizeWheel(object sender, PointerRoutedEventArgs eventArgs)
    {
        var wheelDelta = eventArgs.GetCurrentPoint((UIElement)sender).Properties.MouseWheelDelta;
        if (wheelDelta != 0)
        {
            ViewModel?.NudgeIconSize(Math.Sign(wheelDelta));
            // The settings pane would scroll otherwise.
            eventArgs.Handled = true;
        }
    }

    /// <summary>The move cursor shows over the preview only while the glyph covers its shape, so dragging it does something.</summary>
    private void OnPreviewPointerEntered(object sender, PointerRoutedEventArgs eventArgs)
    {
        ProtectedCursor = ViewModel?.ShowsFillZoom == true ? InputSystemCursor.Create(InputSystemCursorShape.SizeAll) : null;
    }

    private void OnPreviewPointerExited(object sender, PointerRoutedEventArgs eventArgs)
    {
        if (_lastPanPoint is null)
        {
            ProtectedCursor = null;
        }
    }

    private void OnPreviewPointerPressed(object sender, PointerRoutedEventArgs eventArgs)
    {
        var point = eventArgs.GetCurrentPoint(LargePreviewImage);
        if (ViewModel?.ShowsFillZoom != true || !point.Properties.IsLeftButtonPressed)
        {
            return;
        }
        // The cursor may have entered before Fill Shape was turned on.
        ProtectedCursor = InputSystemCursor.Create(InputSystemCursorShape.SizeAll);
        _lastPanPoint = point.Position;
        LargePreviewBorder.CapturePointer(eventArgs.Pointer);
        eventArgs.Handled = true;
    }

    /// <summary>The glyph follows the pointer: a move across the shape's side on screen moves it by that side.</summary>
    private void OnPreviewPointerMoved(object sender, PointerRoutedEventArgs eventArgs)
    {
        if (_lastPanPoint is not { } lastPoint || ViewModel is null)
        {
            return;
        }
        var position = eventArgs.GetCurrentPoint(LargePreviewImage).Position;
        var shapeSide = LargePreviewImage.ActualWidth * IconComposer.GetShapeSideShare(IconBuilderViewModel.LargePreviewSize);
        if (shapeSide > 0)
        {
            ViewModel.PanFill((position.X - lastPoint.X) / shapeSide, (position.Y - lastPoint.Y) / shapeSide);
        }
        _lastPanPoint = position;
        eventArgs.Handled = true;
    }

    private void OnPreviewPointerReleased(object sender, PointerRoutedEventArgs eventArgs)
    {
        LargePreviewBorder.ReleasePointerCapture(eventArgs.Pointer);
    }

    private void OnPreviewPointerCaptureLost(object sender, PointerRoutedEventArgs eventArgs)
    {
        if (_lastPanPoint is not null)
        {
            _lastPanPoint = null;
            ViewModel?.EndPanFill();
        }
    }

    private void OnPreviewDoubleTapped(object sender, DoubleTappedRoutedEventArgs eventArgs)
    {
        ViewModel?.CenterFill();
    }

    private void OnPreviewRightTapped(object sender, RightTappedRoutedEventArgs eventArgs)
    {
        ViewModel?.CenterFill();
    }

    private void OnIconSizeRightTapped(object sender, RightTappedRoutedEventArgs eventArgs)
    {
        ViewModel?.ResetIconSize();
        eventArgs.Handled = true;
    }

    private void OnModuleIconClick(object sender, ItemClickEventArgs eventArgs)
    {
        if (eventArgs.ClickedItem is CandidateViewModel moduleIcon)
        {
            ViewModel?.PickModuleIcon(moduleIcon);
        }
    }
}
