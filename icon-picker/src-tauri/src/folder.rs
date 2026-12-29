//! The commands behind the open folder's page. Each one that changes something gives the folder as it is afterwards, and work
//! that goes on by itself sends it with `folder-changed`.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use icon_picker_core::applying::ChangeOutcome;
use icon_picker_core::batch::{Batch, RowFilters};
use icon_picker_core::builder::{BuilderView, GlyphFile, read_glyph_file};
use icon_picker_core::folders::FolderIconState;
use icon_picker_core::icons::{IconSourceKind, SUPPORTED_EXTENSIONS};
use icon_picker_core::picker::{IconPicker, PickerIcon};
use icon_picker_core::progress::TaskProgress;
use icon_picker_core::search::{
    BatchRow, FolderMode, deep_rows, detect_mode, direct_rows, find_candidates, inspect_file,
    is_drive_root, patchable_exes,
};
use icon_picker_core::shell::read_folder_target;
use rfd::FileDialog;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};
use ts_rs::TS;

use crate::data::AppData;
use crate::session::{Change, FolderView, OpenMode, Opened, Search, Session};
use crate::{builder, changes, in_background};

const FOLDER_CHANGED: &str = "folder-changed";

/// How many of Batch's folders are searched at once.
const PARALLEL_SEARCHES: usize = 4;

/// Batch's rows fill in together this often, rather than one by one: each time sends them all.
const FILL_INTERVAL: Duration = Duration::from_millis(100);

/// None when no folder is open.
pub type View = Result<Option<FolderView>, String>;

pub fn view(app: &AppHandle) -> Option<FolderView> {
    let data = app.state::<AppData>();
    let target = data.settings().current().icon_target;
    let mut view = app.state::<Session>().view(target)?;
    if let [folder] = view.folders.as_slice() {
        view.is_library = data.settings().is_library(folder);
    }
    Some(view)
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
        let opened = app.state::<Session>().open(path)?;
        let worker = app.clone();
        thread::spawn(move || find_mode(&worker, &opened));
        view(&app)
    })
    .await
}

/// Opens libraries in Batch, as one list, without those that aren't there. Gives none when that leaves none.
#[tauri::command]
pub async fn open_libraries(app: AppHandle, libraries: Vec<PathBuf>) -> View {
    in_background(move || {
        let Opened { id, folder, .. } = app.state::<Session>().open_libraries(libraries)?;
        let is_deep = is_drive_root(&folder);
        let worker = app.clone();
        thread::spawn(move || show_mode(&worker, id, OpenMode::Batch, Some(is_deep)));
        view(&app)
    })
    .await
}

fn find_mode(app: &AppHandle, opened: &Opened) {
    // A shortcut is for one folder's icon.
    let mode = if opened.is_from_shortcut {
        FolderMode::Single
    } else {
        detect_mode(&opened.folder)
    };
    let (mode, is_deep) = match mode {
        FolderMode::Single => (OpenMode::Single, false),
        FolderMode::Batch { is_deep } => (OpenMode::Batch, is_deep),
    };
    show_mode(app, opened.id, mode, Some(is_deep));
}

/// Shows the open folder in a mode, and searches it.
fn show_mode(app: &AppHandle, id: u64, mode: OpenMode, is_deep: Option<bool>) {
    let includes_shortcuts = includes_shortcuts(app);
    let filters = app.state::<AppData>().settings().current().batch_filters;
    let session = app.state::<Session>();
    let search = session.show_mode(id, mode, is_deep, includes_shortcuts, filters);
    publish(app);
    match search {
        Some(Search::Single {
            picker,
            folder,
            shortcut,
            progress,
        }) => search_single(app, picker, &folder, shortcut.as_deref(), &progress),
        Some(Search::Batch {
            batch,
            folders,
            is_deep,
            progress,
        }) => search_batch(app, batch, folders, is_deep, &progress),
        None => {}
    }
}

fn includes_shortcuts(app: &AppHandle) -> bool {
    let data = app.state::<AppData>();
    data.settings().current().include_shortcuts
}

fn search_single(
    app: &AppHandle,
    picker: u64,
    folder: &Path,
    shortcut: Option<&Path>,
    progress: &TaskProgress,
) {
    let session = app.state::<Session>();
    session.set_icon(picker, read_icon(app, folder, shortcut));
    refresh_recent_icons(app);
    publish(app);
    thread::scope(|scope| {
        scope.spawn(|| {
            session.set_exes(picker, patchable_exes(folder));
            publish(app);
        });
        let name = folder.file_name().unwrap_or_default().to_string_lossy();
        let found = find_candidates(folder, &[name.into_owned()], progress);
        session.finish_search(picker, found);
        publish(app);
    });
}

/// Finds a batch's rows, then searches them a few at a time.
fn search_batch(
    app: &AppHandle,
    batch: u64,
    folders: Vec<PathBuf>,
    is_deep: bool,
    progress: &TaskProgress,
) {
    let session = app.state::<Session>();
    let rows_of = |folder: PathBuf| -> Option<(PathBuf, Vec<BatchRow>)> {
        let rows = if is_deep {
            deep_rows(&folder, progress).ok()?
        } else {
            direct_rows(&folder)
        };
        Some((folder, rows))
    };
    // Cancelled otherwise, or replaced by another folder.
    let Some(found) = folders.into_iter().map(rows_of).collect() else {
        return;
    };
    session.set_rows(batch, found, includes_shortcuts(app));
    publish(app);
    let is_fill_waiting = Arc::new(AtomicBool::new(false));
    thread::scope(|scope| {
        for _ in 0..PARALLEL_SEARCHES {
            scope.spawn(|| search_rows(app, batch, &is_fill_waiting));
        }
    });
    session.change_batch(batch, Batch::finish_searches);
    publish(app);
}

/// Searches a batch's rows one after the other, until none is left to start.
fn search_rows(app: &AppHandle, batch: u64, is_fill_waiting: &Arc<AtomicBool>) {
    let session = app.state::<Session>();
    while let Some(search) = session.start_next_search(batch) {
        let row = &search.row;
        let icon = read_icon(app, &row.folder, row.shortcut.as_deref());
        session.change_batch(batch, |batch| batch.set_icon(search.id, icon));
        let found = find_candidates(&row.folder, &row.search_names, &search.progress);
        session.change_batch(batch, |batch| batch.finish_search(search.id, found));
        publish_soon(app, is_fill_waiting);
    }
}

/// Sends the open folder to the page in a moment, along with what else is found until then.
fn publish_soon(app: &AppHandle, is_waiting: &Arc<AtomicBool>) {
    if is_waiting.swap(true, Ordering::Relaxed) {
        return;
    }
    let (app, is_waiting) = (app.clone(), Arc::clone(is_waiting));
    thread::spawn(move || {
        thread::sleep(FILL_INTERVAL);
        is_waiting.store(false, Ordering::Relaxed);
        publish(&app);
    });
}

/// The icon a folder has, or a shortcut to it shows.
fn read_icon(app: &AppHandle, folder: &Path, shortcut: Option<&Path>) -> FolderIconState {
    let state = match shortcut {
        Some(shortcut) => FolderIconState::read_through_shortcut(folder, shortcut),
        None => FolderIconState::read(folder),
    };
    state.unwrap_or_else(|error| {
        let log = &app.state::<AppData>().log;
        log.write(&format!("A folder's icon couldn't be read: {error}"));
        FolderIconState::NO_ICON
    })
}

fn refresh_recent_icons(app: &AppHandle) {
    let session = app.state::<Session>();
    let known = session.recent_icons();
    let store = &app.state::<AppData>().recent_icons;
    session.set_recent_icons(PickerIcon::list_recent(store, &known));
}

#[tauri::command]
pub async fn switch_mode(app: AppHandle, mode: OpenMode) -> View {
    show_mode_soon(app, mode, None).await
}

/// Turns Batch's search at any depth on or off, and starts over.
#[tauri::command]
pub async fn search_deep(app: AppHandle, is_deep: bool) -> View {
    show_mode_soon(app, OpenMode::Batch, Some(is_deep)).await
}

async fn show_mode_soon(app: AppHandle, mode: OpenMode, is_deep: Option<bool>) -> View {
    in_background(move || {
        let id = app.state::<Session>().open_id()?;
        let worker = app.clone();
        thread::spawn(move || show_mode(&worker, id, mode, is_deep));
        view(&app)
    })
    .await
}

/// Keeps the open folder in the libraries, or takes it out.
#[tauri::command]
pub async fn set_library(app: AppHandle, is_library: bool) -> View {
    in_background(move || {
        if let Some(folder) = app.state::<Session>().folder() {
            let data = app.state::<AppData>();
            let mut settings = data.settings();
            let result = if is_library {
                settings.add_library(&folder)
            } else {
                settings.remove_library(&folder)
            };
            result.map_err(|error| error.to_string())?;
        }
        Ok(view(&app))
    })
    .await?
}

async fn change_batch(app: AppHandle, work: impl FnOnce(&mut Batch) + Send + 'static) -> View {
    change(app, |app| app.state::<Session>().change_open_batch(work)).await
}

/// Stops Batch's search, and keeps what it found so far.
#[tauri::command]
pub async fn cancel_search(app: AppHandle) -> View {
    change_batch(app, Batch::cancel).await
}

#[tauri::command]
pub async fn select_row(app: AppHandle, row: Option<u64>) -> View {
    change_batch(app, move |batch| batch.select(row)).await
}

#[tauri::command]
pub async fn tick_row(app: AppHandle, row: u64, is_ticked: bool) -> View {
    change_batch(app, move |batch| batch.tick(row, is_ticked)).await
}

#[tauri::command]
pub async fn toggle_all_rows(app: AppHandle) -> View {
    change_batch(app, Batch::toggle_all).await
}

/// Changes which kinds of folders are listed, in every folder from now on.
#[tauri::command]
pub async fn filter_rows(app: AppHandle, filters: RowFilters) -> View {
    change(app, move |app| {
        let data = app.state::<AppData>();
        let result = data
            .settings()
            .update(|settings| settings.batch_filters = filters);
        if let Err(error) = result {
            data.log
                .write(&format!("Batch's filters weren't saved: {error}"));
        }
        let session = app.state::<Session>();
        session.change_open_batch(|batch| batch.set_filters(filters));
    })
    .await
}

/// Lists the rows the filters leave out too, until a filter changes.
#[tauri::command]
pub async fn show_hidden_rows(app: AppHandle) -> View {
    change_batch(app, Batch::show_hidden).await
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

/// What became of Browse.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase", tag = "type", content = "view")]
#[ts(export)]
pub enum BrowseResult {
    Cancelled,
    Picked(Box<Option<FolderView>>),
    /// An SVG, which waits in the folder's builder to be given a look.
    Building(Box<BuilderView>),
}

/// Asks for a file with Windows' own window, and picks its icon or shows those it holds. An SVG goes to the builder. `kind_name`
/// is what that window calls the files it shows.
#[tauri::command]
pub async fn browse_for_icon(
    app: AppHandle,
    window: WebviewWindow,
    picker: u64,
    kind_name: String,
) -> Result<BrowseResult, String> {
    let dialog = FileDialog::new()
        .set_parent(&window)
        .add_filter(kind_name, &SUPPORTED_EXTENSIONS);
    in_background(move || {
        let session = app.state::<Session>();
        let picked = dialog.pick_file().zip(session.picker_folder(picker));
        let Some((file, folder)) = picked else {
            return BrowseResult::Cancelled;
        };
        if IconSourceKind::of_file(&file) == Some(IconSourceKind::Vector)
            && let glyph @ GlyphFile::Glyph(_) = read_glyph_file(&file)
        {
            return BrowseResult::Building(Box::new(builder::open_from_folder(&app, glyph)));
        }
        let icons = inspect_file(&file, &folder);
        session.change_picker(picker, |picker| picker.browse(file, icons));
        BrowseResult::Picked(Box::new(view(&app)))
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
pub async fn include_shortcuts(app: AppHandle, includes_shortcuts: bool) -> View {
    change(app, move |app| {
        let data = app.state::<AppData>();
        let result = data
            .settings()
            .update(|settings| settings.include_shortcuts = includes_shortcuts);
        if let Err(error) = result {
            data.log
                .write(&format!("Include Shortcuts wasn't saved: {error}"));
        }
        app.state::<Session>().include_shortcuts(includes_shortcuts);
    })
    .await
}

/// Gives the folder the icon picked, or every ticked row its own.
#[tauri::command]
pub async fn apply_icons(app: AppHandle) -> View {
    change(app, |app| make_change(app, Change::Apply)).await
}

#[tauri::command]
pub async fn remove_icon(app: AppHandle) -> View {
    change(app, |app| make_change(app, Change::Remove)).await
}

/// Takes off the icons of these rows, those still ticked.
#[tauri::command]
pub async fn remove_row_icons(app: AppHandle, rows: Vec<u64>) -> View {
    change(app, |app| make_change(app, Change::RemoveFrom(rows))).await
}

/// Makes the changes Windows refused in a short-lived elevated copy of the app.
#[tauri::command]
pub async fn retry_as_admin(app: AppHandle) -> View {
    change(app, |app| make_change(app, Change::Retry)).await
}

#[tauri::command]
pub async fn dismiss_report(app: AppHandle) -> View {
    change(app, |app| app.state::<Session>().dismiss_report()).await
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
    let results = outcomes.map(|outcomes| {
        let changes = attempt.changes.iter().zip(outcomes);
        let results = changes.map(|(planned, outcome)| {
            let is_set = matches!(outcome, ChangeOutcome::Applied | ChangeOutcome::Unchanged);
            if let Some(icon) = &planned.icon
                && is_set
                && planned.joins_recent_icons
                && let Err(error) = icon.remember(&data.recent_icons)
            {
                // The folder has its icon all the same.
                data.log
                    .write(&format!("An icon didn't join the recent ones: {error}"));
            }
            let (folder, shortcut) = planned.change.folder();
            (outcome, read_icon(app, folder, shortcut))
        });
        results.collect()
    });
    refresh_recent_icons(app);
    session.finish_change(&attempt, results);
}
