//! The commands behind the Settings page.

use std::path::PathBuf;

use icon_picker_core::applying::IconTarget;
use icon_picker_core::shell;
use icon_picker_core::storage::{AppTheme, DataLocation};
use serde::Serialize;
use tauri::{AppHandle, Manager, State};
use ts_rs::TS;

use crate::data::AppData;
use crate::{folder, in_background, window};

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SettingsView {
    pub version: String,
    pub theme: AppTheme,
    pub icon_target: IconTarget,
    /// The width of the column beside Single's picker.
    pub single_column_width: f64,
    pub data_folder: PathBuf,
    /// Where the data goes when `is_portable` changes.
    pub other_data_folder: PathBuf,
    pub is_portable: bool,
    /// False when the app's own folder can't be written to, as in Program Files.
    pub can_be_portable: bool,
}

#[tauri::command]
pub async fn settings(app: AppHandle) -> Result<SettingsView, String> {
    in_background(move || {
        let data = app.state::<AppData>();
        let settings = data.settings().current().clone();
        SettingsView {
            version: app.package_info().version.to_string(),
            theme: settings.theme,
            icon_target: settings.icon_target,
            single_column_width: settings.single_mode_column_width,
            data_folder: data.location.folder(),
            other_data_folder: data.location.other_folder(),
            is_portable: data.location.is_portable(),
            can_be_portable: data.location.can_be_portable(),
        }
    })
    .await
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
