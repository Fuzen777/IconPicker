//! The commands behind the Settings page.

use std::io;
use std::path::PathBuf;

use fuzen_launch::FileAssociationsStatus;
use icon_picker_core::applying::IconTarget;
use icon_picker_core::shell::{self, RightClickEntryState};
use icon_picker_core::storage::{AppTheme, DataLocation, SettingsStore, UpdateMode};
use serde::Serialize;
use tauri::{AppHandle, Manager, State};
use ts_rs::TS;

use crate::data::AppData;
use crate::{app_name, folder, in_background, window};

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SettingsView {
    pub version: String,
    /// Icon Picker Dev, which never updates itself.
    pub is_dev: bool,
    pub theme: AppTheme,
    pub icon_target: IconTarget,
    /// The width of the column beside Single's picker.
    pub single_column_width: f64,
    /// The width of the panel beside Batch's rows.
    pub picker_panel_width: f64,
    /// The width of the saved icons beside My Icons' builder.
    pub my_icons_list_width: f64,
    pub data_folder: PathBuf,
    /// Where the data goes when `is_portable` changes.
    pub other_data_folder: PathBuf,
    pub is_portable: bool,
    /// False when the app's own folder can't be written to, as in Program Files.
    pub can_be_portable: bool,
    pub right_click_entry: RightClickEntryState,
    /// The version updated from, until What's New was seen.
    pub updated_from: Option<String>,
    /// Whether What's New opens by itself after an update.
    pub shows_whats_new: bool,
    /// Preferred in-app updater automation level.
    pub update_mode: UpdateMode,
}

#[tauri::command]
pub async fn settings(app: AppHandle) -> Result<SettingsView, String> {
    in_background(move || {
        let data = app.state::<AppData>();
        let version = app.package_info().version.to_string();
        let updated_from = data.settings().version_updated_from(&version);
        let settings = data.settings().current().clone();
        Ok(SettingsView {
            version,
            is_dev: crate::IS_DEV_BUILD,
            theme: settings.theme,
            icon_target: settings.icon_target,
            single_column_width: settings.single_mode_column_width,
            picker_panel_width: settings.picker_panel_width,
            my_icons_list_width: settings.my_icons_list_width,
            data_folder: data.location.folder(),
            other_data_folder: data.location.other_folder(),
            is_portable: data.location.is_portable(),
            can_be_portable: data.location.can_be_portable(),
            right_click_entry: data.right_click_entry.state()?,
            updated_from,
            shows_whats_new: settings.shows_whats_new,
            update_mode: settings.update_mode,
        })
    })
    .await?
    .map_err(|error: io::Error| error.to_string())
}

/// Adds the right-click entry or points it at this copy, or takes it away. Gives how it is then.
#[tauri::command]
pub async fn save_right_click_entry(
    app: AppHandle,
    is_on: bool,
) -> Result<RightClickEntryState, String> {
    in_background(move || {
        let entry = &app.state::<AppData>().right_click_entry;
        if is_on {
            entry.turn_on()?;
        } else {
            entry.turn_off()?;
        }
        entry.state()
    })
    .await?
    .map_err(|error: io::Error| error.to_string())
}

/// What opens each file type the app can open.
#[tauri::command]
pub async fn file_types(app: AppHandle) -> Result<FileAssociationsStatus, String> {
    in_background(move || {
        let data = app.state::<AppData>();
        let ticked = data.settings().current().file_types.clone();
        data.file_types.status(&ticked)
    })
    .await
}

/// Has the ticked file types open with this copy, and gives the others back. Gives how they are then.
#[tauri::command]
pub async fn save_file_types(
    app: AppHandle,
    ticked: Vec<String>,
) -> Result<FileAssociationsStatus, String> {
    in_background(move || {
        let data = app.state::<AppData>();
        data.file_types.apply(&ticked)?;
        let status = data.file_types.status(&ticked);
        data.settings()
            .update(|settings| settings.file_types = ticked)?;
        Ok(status)
    })
    .await?
    .map_err(|error: io::Error| error.to_string())
}

/// Opens Windows' page where the app's file types are confirmed.
#[tauri::command]
pub async fn open_default_apps(app: AppHandle) -> Result<(), String> {
    in_background(move || fuzen_launch::open_default_apps_settings(app_name(app.config())))
        .await?
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn save_theme(app: AppHandle, data: State<'_, AppData>, theme: AppTheme) -> Result<(), String> {
    window::set_theme(&app, theme).map_err(|error| error.to_string())?;
    let result = data.settings().update(|settings| settings.theme = theme);
    result.map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn save_icon_target(app: AppHandle, icon_target: IconTarget) -> Result<(), String> {
    in_background(move || {
        let data = app.state::<AppData>();
        let result = data
            .settings()
            .update(|settings| settings.icon_target = icon_target);
        // What the open folder says about its new icon depends on it.
        folder::publish(&app);
        result.map_err(|error| error.to_string())
    })
    .await?
}

#[tauri::command]
pub fn save_single_column_width(data: State<'_, AppData>, width: f64) -> Result<(), String> {
    let result = data
        .settings()
        .update(|settings| settings.single_mode_column_width = width);
    result.map_err(|error| error.to_string())
}

#[tauri::command]
pub fn save_picker_panel_width(data: State<'_, AppData>, width: f64) -> Result<(), String> {
    let result = data
        .settings()
        .update(|settings| settings.picker_panel_width = width);
    result.map_err(|error| error.to_string())
}

#[tauri::command]
pub fn save_my_icons_list_width(data: State<'_, AppData>, width: f64) -> Result<(), String> {
    let result = data
        .settings()
        .update(|settings| settings.my_icons_list_width = width);
    result.map_err(|error| error.to_string())
}

/// A folder rescanned often, such as a Steam library.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LibraryView {
    pub folder: PathBuf,
    /// False for one that was moved, deleted or unplugged.
    pub is_there: bool,
}

/// The libraries, by path. Looking whether each is there can take a moment.
#[tauri::command]
pub async fn libraries(app: AppHandle) -> Result<Vec<LibraryView>, String> {
    in_background(move || {
        let folders = app.state::<AppData>().settings().sorted_libraries();
        let views = folders.into_iter().map(|folder| LibraryView {
            is_there: folder.is_dir(),
            folder,
        });
        views.collect()
    })
    .await
}

#[tauri::command]
pub async fn add_library(app: AppHandle, folder: PathBuf) -> Result<(), String> {
    change_libraries(app, move |settings| settings.add_library(&folder)).await
}

#[tauri::command]
pub async fn remove_library(app: AppHandle, folder: PathBuf) -> Result<(), String> {
    change_libraries(app, move |settings| settings.remove_library(&folder)).await
}

async fn change_libraries(
    app: AppHandle,
    change: impl FnOnce(&mut SettingsStore) -> io::Result<()> + Send + 'static,
) -> Result<(), String> {
    in_background(move || {
        let result = change(&mut app.state::<AppData>().settings());
        // The open folder's page says whether it is a library.
        folder::publish(&app);
        result.map_err(|error| error.to_string())
    })
    .await?
}

/// Closes the app and opens it again with its data moved next to it, or back to the user's folder.
#[tauri::command]
pub fn move_data(app: AppHandle, to_portable: bool) -> Result<(), String> {
    // Saved now, so the new copy finds it in the moved data: it waits for this one to exit before moving anything.
    window::save_placement(&app);
    DataLocation::restart_to_move(to_portable).map_err(|error| error.to_string())?;
    app.exit(0);
    Ok(())
}

#[tauri::command]
pub async fn restart_explorer() -> Result<(), String> {
    in_background(shell::restart_explorer)
        .await?
        .map_err(|error| error.to_string())
}

/// Remembers that this version's changes were seen.
#[tauri::command]
pub fn see_whats_new(app: AppHandle, data: State<'_, AppData>) -> Result<(), String> {
    let version = app.package_info().version.to_string();
    data.settings()
        .update(|settings| settings.last_seen_version = Some(version))
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn save_shows_whats_new(data: State<'_, AppData>, shows: bool) -> Result<(), String> {
    data.settings()
        .update(|settings| settings.shows_whats_new = shows)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn save_update_mode(data: State<'_, AppData>, mode: UpdateMode) -> Result<(), String> {
    data.settings()
        .update(|settings| settings.update_mode = mode)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn open_data_folder(app: AppHandle) -> Result<(), String> {
    in_background(move || {
        let folder = app.state::<AppData>().location.folder();
        std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
        shell::open_folder(&folder).map_err(|error| error.to_string())
    })
    .await?
}

/// Opens a link of the changelog's in the browser.
#[tauri::command]
pub async fn open_web_page(address: String) -> Result<(), String> {
    in_background(move || shell::open_web_page(&address))
        .await?
        .map_err(|error| error.to_string())
}
