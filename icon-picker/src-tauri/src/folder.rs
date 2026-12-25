//! The commands behind the open folder's page. Each one that changes something gives the folder as it is afterwards, and work
//! that goes on by itself sends it with `folder-changed`.

use std::path::{Path, PathBuf};
use std::thread;

use icon_picker_core::applying::ChangeOutcome;
use icon_picker_core::folders::FolderIconState;
use icon_picker_core::icons::SUPPORTED_EXTENSIONS;
use icon_picker_core::picker::{IconPicker, PickerIcon};
use icon_picker_core::search::{
    FolderMode, detect_mode, find_candidates, inspect_file, is_app_folder,
};
use icon_picker_core::shell::read_folder_target;
use rfd::FileDialog;
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

use crate::data::AppData;
use crate::session::{Change, FolderView, OpenMode, Search, Session};
use crate::{changes, in_background};

const FOLDER_CHANGED: &str = "folder-changed";

/// None when no folder is open.
type View = Result<Option<FolderView>, String>;

fn view(app: &AppHandle) -> Option<FolderView> {
    let target = app.state::<AppData>().settings().current().icon_target;
    app.state::<Session>().view(target)
}

/// Sends the open folder to the page.
pub fn publish(app: &AppHandle) {
    if let Some(view) = view(app) {
        // The page is gone only when the app is closing.
        let _ = app.emit(FOLDER_CHANGED, view);
    }
}

/// Runs a change of the session away from the window's thread, and gives the folder as it is afterwards.
async fn change(app: AppHandle, change: impl FnOnce(&AppHandle) + Send + 'static) -> View {
    in_background(move || {
        change(&app);
        view(&app)
    })
    .await
}

async fn change_picker(
    app: AppHandle,
    picker: u64,
    work: impl FnOnce(&mut IconPicker) -> bool + Send + 'static,
) -> View {
    change(app, move |app| {
        app.state::<Session>().change_picker(picker, work);
    })
    .await
}

/// What is open now, for a page that was loaded again.
#[tauri::command]
pub async fn current_folder(app: AppHandle) -> View {
    change(app, |_| ()).await
}

/// Whether a path is a folder, or a shortcut to one.
#[tauri::command]
pub async fn is_folder(path: PathBuf) -> Result<bool, String> {
    in_background(move || path.is_dir() || read_folder_target(&path).is_some()).await
}

/// Opens a folder, whose icons then come as they are found. Gives none when it isn't there.
#[tauri::command]
pub async fn open_folder(app: AppHandle, path: PathBuf) -> View {
    in_background(move || {
        if !app.state::<Session>().open(path) {
            return None;
        }
        let worker = app.clone();
        thread::spawn(move || find_mode(&worker));
        view(&app)
    })
    .await
}

fn find_mode(app: &AppHandle) {
    let session = app.state::<Session>();
    let Some((folder, is_from_shortcut)) = session.folder() else {
        return;
    };
    let is_single = is_from_shortcut || detect_mode(&folder) == FolderMode::Single;
    let mode = if is_single {
        OpenMode::Single
    } else {
        OpenMode::Batch
    };
    show_mode(app, &folder, mode);
}

/// Shows the folder in a mode, and searches it for Single.
fn show_mode(app: &AppHandle, folder: &PathBuf, mode: OpenMode) {
    let includes_shortcuts = app
        .state::<AppData>()
        .settings()
        .current()
        .include_shortcuts;
    let search = app
        .state::<Session>()
        .show_mode(folder, mode, includes_shortcuts);
    publish(app);
    if let Some(search) = search {
        run_search(app, &search);
    }
}

fn run_search(app: &AppHandle, search: &Search) {
    let session = app.state::<Session>();
    let (picker, folder) = (search.picker, &search.folder);
    refresh_icon(app, picker, folder, search.shortcut.as_deref());
    refresh_recent_icons(app);
    publish(app);
    session.set_has_patchable_exe(picker, is_app_folder(folder));
    let name = folder.file_name().unwrap_or_default().to_string_lossy();
    let found = find_candidates(folder, &[name.into_owned()], &search.progress);
    session.finish_search(picker, found);
    publish(app);
}

fn refresh_icon(app: &AppHandle, picker: u64, folder: &Path, shortcut: Option<&Path>) {
    let state = match shortcut {
        Some(shortcut) => FolderIconState::read_through_shortcut(folder, shortcut),
        None => FolderIconState::read(folder),
    };
    let state = state.unwrap_or_else(|error| {
        let log = &app.state::<AppData>().log;
        log.write(&format!("A folder's icon couldn't be read: {error}"));
        FolderIconState::NO_ICON
    });
    app.state::<Session>().set_icon(picker, state);
}

fn refresh_recent_icons(app: &AppHandle) {
    let session = app.state::<Session>();
    let known = session.recent_icons();
    let store = &app.state::<AppData>().recent_icons;
    session.set_recent_icons(PickerIcon::list_recent(store, &known));
}

#[tauri::command]
pub async fn switch_mode(app: AppHandle, mode: OpenMode) -> View {
    in_background(move || {
        let (folder, _) = app.state::<Session>().folder()?;
        let worker = app.clone();
        thread::spawn(move || show_mode(&worker, &folder, mode));
        view(&app)
    })
    .await
}

#[tauri::command]
pub async fn pick_icon(app: AppHandle, picker: u64, icon: u64) -> View {
    change_picker(app, picker, move |picker| picker.pick(icon)).await
}

#[tauri::command]
pub async fn pick_recent_icon(app: AppHandle, picker: u64, icon: u64) -> View {
    change(app, move |app| {
        let session = app.state::<Session>();
        let mut recent_icons = session.recent_icons().into_iter();
        if let Some(icon) = recent_icons.find(|recent| recent.id == icon) {
            session.change_picker(picker, |picker| picker.pick_from_elsewhere(icon));
        }
    })
    .await
}

/// Takes an icon off the recent ones. It can still be applied where it is picked.
#[tauri::command]
pub async fn remove_recent_icon(app: AppHandle, icon: u64) -> View {
    change(app, move |app| {
        let data = app.state::<AppData>();
        let mut recent_icons = app.state::<Session>().recent_icons().into_iter();
        let recent = recent_icons.find(|recent| recent.id == icon);
        if let Some(recent) = recent.and_then(|icon| icon.recent)
            && let Err(error) = data.recent_icons.remove(&recent.id)
        {
            data.log
                .write(&format!("A recent icon wasn't removed: {error}"));
        }
        refresh_recent_icons(app);
    })
    .await
}

/// Adds dropped or pasted files' icons, and picks the first.
#[tauri::command]
pub async fn add_icon_files(app: AppHandle, picker: u64, files: Vec<PathBuf>) -> View {
    change(app, move |app| {
        let session = app.state::<Session>();
        if let Some(folder) = session.picker_folder(picker) {
            // Opened before the session is held: a large file takes a moment.
            let inspect = |file: PathBuf| {
                let icons = inspect_file(&file, &folder);
                (file, icons)
            };
            let files = files.into_iter().map(inspect).collect();
            session.change_picker(picker, |picker| picker.add_files(files));
        }
    })
    .await
}

/// Asks for a file with Windows' own window, and picks its icon or shows those it holds. Gives none when it is cancelled.
/// `kind_name` is what that window calls the files it shows.
#[tauri::command]
pub async fn browse_for_icon(
    app: AppHandle,
    window: WebviewWindow,
    picker: u64,
    kind_name: String,
) -> View {
    let dialog = FileDialog::new()
        .set_parent(&window)
        .add_filter(kind_name, &SUPPORTED_EXTENSIONS);
    in_background(move || {
        let file = dialog.pick_file()?;
        let session = app.state::<Session>();
        let icons = inspect_file(&file, &session.picker_folder(picker)?);
        session.change_picker(picker, |picker| picker.browse(file, icons));
        view(&app)
    })
    .await
}

#[tauri::command]
pub async fn leave_module(app: AppHandle, picker: u64) -> View {
    change_picker(app, picker, |picker| {
        picker.leave_module();
        false
    })
    .await
}

#[tauri::command]
pub async fn show_all_icons(app: AppHandle, picker: u64) -> View {
    change_picker(app, picker, |picker| {
        picker.show_all();
        false
    })
    .await
}

#[tauri::command]
pub async fn dismiss_files_without_icon(app: AppHandle, picker: u64) -> View {
    change_picker(app, picker, |picker| {
        picker.forget_files_without_icon();
        false
    })
    .await
}

/// Lists the icons shortcuts show, or hides them, in every folder from now on.
#[tauri::command]
pub async fn include_shortcuts(app: AppHandle, picker: u64, includes_shortcuts: bool) -> View {
    change(app, move |app| {
        let data = app.state::<AppData>();
        let result = data
            .settings()
            .update(|settings| settings.include_shortcuts = includes_shortcuts);
        if let Err(error) = result {
            data.log
                .write(&format!("Include Shortcuts wasn't saved: {error}"));
        }
        app.state::<Session>().change_picker(picker, |picker| {
            picker.include_shortcuts(includes_shortcuts);
            false
        });
    })
    .await
}

#[tauri::command]
pub async fn apply_icon(app: AppHandle) -> View {
    change(app, |app| make_change(app, Change::Apply)).await
}

#[tauri::command]
pub async fn remove_icon(app: AppHandle) -> View {
    change(app, |app| make_change(app, Change::Remove)).await
}

/// Makes the changes Windows refused in a short-lived elevated copy of the app.
#[tauri::command]
pub async fn retry_as_admin(app: AppHandle) -> View {
    change(app, |app| make_change(app, Change::Retry)).await
}

#[tauri::command]
pub async fn dismiss_report(app: AppHandle, picker: u64) -> View {
    change(app, move |app| {
        app.state::<Session>().dismiss_report(picker);
    })
    .await
}

fn make_change(app: &AppHandle, change: Change) {
    let session = app.state::<Session>();
    let Some(attempt) = session.start_change(change) else {
        return;
    };
    publish(app);
    let data = app.state::<AppData>();
    let target = data.settings().current().icon_target;
    let outcomes = changes::make(
        &attempt.changes,
        target,
        attempt.is_elevated,
        &data.jobs_folder(),
    );
    let outcomes = outcomes.as_deref();
    let is_set = outcomes
        .unwrap_or_default()
        .iter()
        .any(|outcome| matches!(outcome, ChangeOutcome::Applied | ChangeOutcome::Unchanged));
    if let Some(icon) = attempt.icon.as_ref().filter(|_| is_set)
        && let Err(error) = icon.remember(&data.recent_icons)
    {
        // The folder has its icon all the same.
        data.log
            .write(&format!("An icon didn't join the recent ones: {error}"));
    }
    let shortcut = attempt.shortcut.as_deref();
    refresh_icon(app, attempt.picker, &attempt.folder, shortcut);
    refresh_recent_icons(app);
    session.finish_change(&attempt, outcomes);
}
