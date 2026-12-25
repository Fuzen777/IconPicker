//! The commands that change the icon of an exe itself: patching one of the open folder's, and the Patched Apps page.

use std::path::Path;

use icon_picker_core::icons::create_icon_file;
use icon_picker_core::patching::{
    self, ExeIconOperation, ExeIconOutcome, ExeInspection, PatchedApp, PatchedAppState,
    detect_anti_cheat, inspect_exe,
};
use icon_picker_core::shell;
use icon_picker_core::storage::Timestamp;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};
use ts_rs::TS;

use crate::changes::{ExeReport, change_exe_as_admin};
use crate::data::AppData;
use crate::folder::{self, View};
use crate::in_background;
use crate::session::Session;

/// Tells the page to read the patched apps again.
const PATCHED_APPS_CHANGED: &str = "patched-apps-changed";

/// What can be patched in the open folder.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PatchChoices {
    /// The one to start with first.
    pub exes: Vec<ExeChoice>,
    /// The anti-cheat found in the folder.
    pub anti_cheat: Option<String>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ExeChoice {
    #[ts(type = "number")]
    pub id: u64,
    /// Its path from the folder.
    pub path: String,
}

/// What patching an exe would do to it.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct InspectedExe {
    pub inspection: ExeInspection,
    /// Its original icon is saved already, and stays.
    pub is_patched: bool,
}

/// An exe whose icon was changed, as Patched Apps lists it.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PatchedAppView {
    pub id: String,
    #[ts(type = "number")]
    pub picture: u64,
    /// The exe's name, without its extension.
    pub name: String,
    pub path: String,
    /// As text a `Date` reads.
    #[ts(type = "string")]
    pub patched_at: Timestamp,
    /// The size of the full copy kept, in bytes. None when only the original icon was.
    #[ts(type = "number | null")]
    pub full_copy_size: Option<u64>,
    pub state: PatchedAppState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum PatchedAppChange {
    /// Puts the original back.
    Restore,
    /// Gives it the patched icon again, after an update.
    Reapply,
}

/// The exes of the open folder, starting with the one the icon comes from. None when the folder was replaced.
#[tauri::command]
pub async fn patch_choices(
    app: AppHandle,
    picker: u64,
    icon: u64,
) -> Result<Option<PatchChoices>, String> {
    in_background(move || {
        let session = app.state::<Session>();
        let folder = session.picker_folder(picker)?;
        let source = session.icon_source(picker, icon)?;
        let mut exes = session.exes();
        // Stable, so the others keep their order.
        exes.sort_by_key(|exe| !exe.path.as_os_str().eq_ignore_ascii_case(&source.path));
        let exes = exes.into_iter().map(|exe| ExeChoice {
            id: exe.id,
            path: text_of(exe.path.strip_prefix(&folder).unwrap_or(&exe.path)),
        });
        Some(PatchChoices {
            exes: exes.collect(),
            anti_cheat: detect_anti_cheat(&folder).map(str::to_owned),
        })
    })
    .await
}

/// Looks at one of the open folder's exes. None when the folder was replaced.
#[tauri::command]
pub async fn inspect_patchable_exe(
    app: AppHandle,
    exe: u64,
) -> Result<Option<InspectedExe>, String> {
    in_background(move || {
        let exes = app.state::<Session>().exes();
        let path = exes.into_iter().find(|own| own.id == exe)?.path;
        let patched = app.state::<AppData>().patched_apps.store.find(&path);
        Some(InspectedExe {
            inspection: inspect_exe(&path),
            is_patched: patched.is_some_and(|app| app.state() == PatchedAppState::Patched),
        })
    })
    .await
}

/// Gives one of the open folder's exes an icon. Gives the folder as it is afterwards.
#[tauri::command]
pub async fn patch_exe(
    app: AppHandle,
    picker: u64,
    icon: u64,
    exe: u64,
    keeps_full_copy: bool,
) -> View {
    in_background(move || {
        let session = app.state::<Session>();
        if let Some((source, exe)) = session.start_exe_change(picker, icon, exe) {
            folder::publish(&app);
            let report = change_exe(&app, &exe, false, |data, elevate| {
                match create_icon_file(&source) {
                    Ok(icon_file) => patching::patch_exe(
                        &data.patched_apps.store,
                        &exe,
                        &icon_file,
                        keeps_full_copy,
                        elevate,
                    ),
                    Err(error) => ExeIconOutcome::Failed(error.to_string()),
                }
            });
            session.finish_exe_change(picker, report);
        }
        folder::view(&app)
    })
    .await
}

/// The exes whose icon was changed.
#[tauri::command]
pub async fn patched_apps(app: AppHandle) -> Result<Vec<PatchedAppView>, String> {
    in_background(move || {
        let patched_apps = &app.state::<AppData>().patched_apps;
        let apps = patched_apps.store.list().into_iter();
        let views = apps.map(|app| PatchedAppView {
            picture: patched_apps.picture_of(&app),
            name: name_of(&app.exe_path),
            path: text_of(&app.exe_path),
            patched_at: app.patched_at,
            full_copy_size: app.has_full_copy.then_some(app.original_size),
            state: app.state(),
            id: app.id,
        });
        views.collect()
    })
    .await
}

/// Restores an exe or applies its icon again. Gives none when it is no longer listed.
#[tauri::command]
pub async fn change_patched_app(
    app: AppHandle,
    id: String,
    change: PatchedAppChange,
) -> Result<Option<ExeReport>, String> {
    in_background(move || {
        let patched = find(&app, &id)?;
        let is_restored = change == PatchedAppChange::Restore;
        let report = change_exe(&app, &patched.exe_path, is_restored, |data, elevate| {
            let store = &data.patched_apps.store;
            match change {
                PatchedAppChange::Restore => patching::restore_exe(store, &patched, elevate),
                PatchedAppChange::Reapply => patching::reapply_icon(store, &patched, elevate),
            }
        });
        folder::publish(&app);
        Some(report)
    })
    .await
}

/// Takes an exe off the list, with what was saved for it. The exe stays as it is.
#[tauri::command]
pub async fn forget_patched_app(app: AppHandle, id: String) -> Result<(), String> {
    in_background(move || {
        let patched_apps = &app.state::<AppData>().patched_apps;
        let _changing = patched_apps.start_change();
        let result = patched_apps.store.forget(&id);
        tell_page(&app);
        result.map_err(|error| error.to_string())
    })
    .await?
}

#[tauri::command]
pub async fn open_patched_app_folder(app: AppHandle, id: String) -> Result<(), String> {
    in_background(move || {
        let patched = find(&app, &id);
        let folder = patched.as_ref().and_then(|app| app.exe_path.parent());
        folder.map_or(Ok(()), shell::open_folder)
    })
    .await?
    .map_err(|error| error.to_string())
}

fn find(app: &AppHandle, id: &str) -> Option<PatchedApp> {
    app.state::<AppData>().patched_apps.store.with_id(id)
}

/// Makes one change at a time, then has Windows and the app draw the exe's icon again.
fn change_exe(
    app: &AppHandle,
    exe: &Path,
    is_restored: bool,
    change: impl FnOnce(&AppData, &dyn Fn(&ExeIconOperation) -> ExeIconOutcome) -> ExeIconOutcome,
) -> ExeReport {
    let data = app.state::<AppData>();
    let changing = data.patched_apps.start_change();
    let elevate =
        |operation: &ExeIconOperation| change_exe_as_admin(operation, &data.jobs_folder());
    let outcome = change(&data, &elevate);
    drop(changing);
    if let ExeIconOutcome::Failed(message) | ExeIconOutcome::NotRecorded(message) = &outcome {
        data.log.write(&format!("An exe's icon change: {message}"));
    }
    if matches!(
        outcome,
        ExeIconOutcome::Applied | ExeIconOutcome::NotRecorded(_)
    ) {
        app.state::<Session>().redraw(exe);
        shell::refresh_exe_icon(exe);
    }
    // Whatever came of it: an app whose exe changed since the page listed it shows that.
    tell_page(app);
    ExeReport {
        name: name_of(exe),
        is_restored,
        outcome,
    }
}

fn tell_page(app: &AppHandle) {
    // The page is gone only when the app is closing.
    let _ = app.emit(PATCHED_APPS_CHANGED, ());
}

fn name_of(exe: &Path) -> String {
    text_of(Path::new(exe.file_stem().unwrap_or_default()))
}

fn text_of(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}
