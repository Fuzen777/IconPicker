//! The window: its place on the screen, its theme and when it shows.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use icon_picker_core::storage::{AppTheme, WindowPlacement};
use tauri::window::Color;
use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize, Theme, WebviewWindow};
use tauri::{WebviewWindowBuilder, Window, WindowEvent};

use crate::data::AppData;

pub const LABEL: &str = "main";

/// DESIGN.md's Page, which shows until the page is drawn and past its edge while the window is resized.
const LIGHT_PAGE: Color = Color(0xf3, 0xf3, 0xf3, 0xff);
const DARK_PAGE: Color = Color(0x20, 0x20, 0x20, 0xff);

/// How long the hidden window waits for the page before showing anyway, so a page that fails still leaves a window to close.
const SHOW_TIMEOUT: Duration = Duration::from_secs(4);

#[derive(Default)]
pub struct WindowState {
    /// Where the window is when it isn't maximized, which is what a maximized one goes back to.
    restored: Mutex<WindowPlacement>,
    starts_maximized: AtomicBool,
}

/// Makes the window, hidden until the page asks to show it.
pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let data = app.state::<AppData>();
    let (theme, placement) = {
        let settings = data.settings();
        let settings = settings.current();
        (settings.theme, settings.window_placement)
    };
    let config = app.config().app.windows.first();
    let config = config
        .expect("tauri.conf.json describes the window")
        .clone();
    let window = WebviewWindowBuilder::from_config(app, &config)?
        .title(crate::app_name(app.config()))
        .data_directory(data.web_view_folder())
        .theme(to_window_theme(theme))
        .build()?;
    paint_background(&window, window.theme()?);
    let smallest = (
        config.min_width.unwrap_or(0.0),
        config.min_height.unwrap_or(0.0),
    );
    restore(&window, placement, smallest)?;

    let app = app.clone();
    thread::spawn(move || {
        thread::sleep(SHOW_TIMEOUT);
        let is_hidden = app
            .get_webview_window(LABEL)
            .is_some_and(|window| !window.is_visible().unwrap_or(true));
        if is_hidden {
            show(&app);
        }
    });
    Ok(())
}

/// `smallest` is the window's least width and height, in the page's pixels: Windows holds the user to them, not the app.
fn restore(
    window: &WebviewWindow,
    placement: Option<WindowPlacement>,
    smallest: (f64, f64),
) -> tauri::Result<()> {
    let screens: Vec<_> = window
        .available_monitors()?
        .iter()
        .map(|screen| {
            let (position, size) = (screen.position(), screen.size());
            (position.x, position.y, size.width, size.height)
        })
        .collect();
    let state = window.state::<WindowState>();
    if let Some(placement) = placement.filter(|placement| placement.is_on_screen(&screens)) {
        // Moved first: a screen with another scale resizes the window.
        window.set_position(PhysicalPosition::new(placement.x, placement.y))?;
        let (outer, inner) = (window.outer_size()?, window.inner_size()?);
        let scale = window.scale_factor()?;
        let inside = |length: i32, outer: u32, inner: u32, smallest: f64| {
            let inside = length
                .unsigned_abs()
                .saturating_sub(outer.saturating_sub(inner));
            inside.max((smallest * scale).round() as u32)
        };
        window.set_size(PhysicalSize::new(
            inside(placement.width, outer.width, inner.width, smallest.0),
            inside(placement.height, outer.height, inner.height, smallest.1),
        ))?;
        // Maximizing shows the window, so it waits for the page.
        state
            .starts_maximized
            .store(placement.is_maximized, Ordering::Relaxed);
    }
    remember_bounds(&window.as_ref().window());
    Ok(())
}

/// Shows the window once there is something in it.
pub fn show(app: &AppHandle) {
    let Some(window) = app.get_webview_window(LABEL) else {
        return;
    };
    if tauri_plugin_fuzen_updater::restore_window_after_update(&window).unwrap_or(false) {
        return;
    }
    // Best effort: there is nowhere to say that a window can't be shown.
    let state = app.state::<WindowState>();
    if state.starts_maximized.swap(false, Ordering::Relaxed) {
        let _ = window.maximize();
    }
    let _ = window.show();
    let _ = window.set_focus();
}

/// Brings the window to the front, for a second launch of the app.
pub fn bring_to_front(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(LABEL) {
        if window.is_minimized().unwrap_or(false) {
            let _ = window.unminimize();
        }
        let _ = window.set_focus();
    }
}

pub fn set_theme(app: &AppHandle, theme: AppTheme) -> tauri::Result<()> {
    let Some(window) = app.get_webview_window(LABEL) else {
        return Ok(());
    };
    window.set_theme(to_window_theme(theme))?;
    paint_background(&window, window.theme()?);
    Ok(())
}

/// None follows Windows, as it changes too.
fn to_window_theme(theme: AppTheme) -> Option<Theme> {
    match theme {
        AppTheme::System => None,
        AppTheme::Light => Some(Theme::Light),
        AppTheme::Dark => Some(Theme::Dark),
    }
}

fn paint_background(window: &WebviewWindow, theme: Theme) {
    let color = if theme == Theme::Dark {
        DARK_PAGE
    } else {
        LIGHT_PAGE
    };
    // Only a flash of the other theme's gray while resizing is at stake.
    let _ = window.set_background_color(Some(color));
}

pub fn on_event(window: &Window, event: &WindowEvent) {
    match event {
        WindowEvent::Moved(_) | WindowEvent::Resized(_) => remember_bounds(window),
        WindowEvent::ThemeChanged(theme) => {
            if let Some(window) = window.app_handle().get_webview_window(LABEL) {
                paint_background(&window, *theme);
            }
        }
        WindowEvent::CloseRequested { .. } => save_placement(window.app_handle()),
        _ => {}
    }
}

fn remember_bounds(window: &Window) {
    if window.is_maximized().unwrap_or(true) || window.is_minimized().unwrap_or(true) {
        return;
    }
    let (Ok(position), Ok(size)) = (window.outer_position(), window.outer_size()) else {
        return;
    };
    let state = window.state::<WindowState>();
    let mut restored = state
        .restored
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    *restored = WindowPlacement {
        x: position.x,
        y: position.y,
        width: size.width.cast_signed(),
        height: size.height.cast_signed(),
        is_maximized: false,
    };
}

/// Saves where and how big the window is, for the next start.
pub fn save_placement(app: &AppHandle) {
    let Some(window) = app.get_webview_window(LABEL) else {
        return;
    };
    let state = app.state::<WindowState>();
    let restored = *state
        .restored
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    let placement = WindowPlacement {
        is_maximized: window.is_maximized().unwrap_or(false),
        ..restored
    };
    let data = app.state::<AppData>();
    let result = data
        .settings()
        .update(|settings| settings.window_placement = Some(placement));
    if let Err(error) = result {
        data.log
            .write(&format!("The window's place wasn't saved: {error}"));
    }
}
