//! The Tauri app: the window, and the commands that expose `icon_picker_core` to the UI.

mod data;
mod failure;
mod session;
mod settings;
mod thumbnails;
mod window;

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::{Mutex, PoisonError};

use icon_picker_core::applying::{
    ApplyJob, ChangeOutcome, ElevatedRunError, IconChange, IconFileSelection, apply_changes,
    apply_changes_elevated, run_job_file,
};
use icon_picker_core::launch::{LaunchRequest, folder_of_second_launch};
use icon_picker_core::progress::TaskProgress;
use icon_picker_core::shell::{ClipboardPaths, ElevationError, is_elevated, read_clipboard_paths};
use icon_picker_core::storage::DataLocation;
use rfd::FileDialog;
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow};

use data::{AppData, DataMoveReport};
use session::{Session, SessionView};
use thumbnails::ThumbnailQueue;
use window::WindowState;

/// Tells the page that a launch asked for a folder, which it then takes with `take_requested_folder`.
const FOLDER_REQUESTED: &str = "folder-requested";

/// The folder the command line asked for, this launch's or a later one's, until the page takes it.
#[derive(Default)]
struct RequestedFolder(Mutex<Option<PathBuf>>);

/// How the restart that moved the data went, when this is that restart.
struct DataMove(Option<DataMoveReport>);

/// Runs a blocking piece of work away from the window's thread.
async fn in_background<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|error| error.to_string())
}

/// The page is drawn, so the window can show.
#[tauri::command]
fn show_window(app: AppHandle) {
    window::show(&app);
}

#[tauri::command]
fn data_move_report(data_move: State<'_, DataMove>) -> Option<DataMoveReport> {
    data_move.0.clone()
}

/// Notes an unexpected error of the page's, and gives the log's path.
#[tauri::command]
fn log_error(data: State<'_, AppData>, message: String) -> PathBuf {
    data.log.write(&message);
    data.log.path().to_path_buf()
}

#[tauri::command]
fn take_requested_folder(requested: State<'_, RequestedFolder>) -> Option<PathBuf> {
    let mut requested = requested.0.lock().unwrap_or_else(PoisonError::into_inner);
    requested.take()
}

/// Asks for a folder with Windows' own window. Gives none when it is cancelled.
#[tauri::command]
async fn choose_folder(window: WebviewWindow) -> Result<Option<PathBuf>, String> {
    let dialog = FileDialog::new().set_parent(&window);
    in_background(move || dialog.pick_folder()).await
}

/// Sorts what is dragged over the window into a folder and icon files.
#[tauri::command]
async fn sort_paths(paths: Vec<PathBuf>) -> Result<IconFileSelection, String> {
    in_background(move || IconFileSelection::from_paths(paths)).await
}

/// Sorts what was copied in Explorer, or the paths in copied text.
#[tauri::command]
async fn read_clipboard() -> Result<IconFileSelection, String> {
    in_background(|| match read_clipboard_paths() {
        ClipboardPaths::Files(paths) | ClipboardPaths::Text(paths) => {
            IconFileSelection::from_paths(paths)
        }
        ClipboardPaths::None => IconFileSelection::default(),
    })
    .await
}

/// Opens a folder. Gives none when it isn't there.
#[tauri::command]
async fn open_folder(app: AppHandle, path: PathBuf) -> Result<Option<SessionView>, String> {
    in_background(move || app.state::<Session>().open_folder(path)).await
}

/// Offers icon files for the open folder. Gives none when no file holds an icon.
#[tauri::command]
async fn add_icon_files(
    app: AppHandle,
    files: Vec<PathBuf>,
) -> Result<Option<SessionView>, String> {
    in_background(move || app.state::<Session>().add_files(files)).await
}

/// Gives the open folder a candidate as its icon, or removes its icon. `elevated` makes the change in a short-lived
/// elevated copy of the app instead of here.
#[tauri::command]
async fn change_icon(
    app: AppHandle,
    candidate: Option<usize>,
    elevated: bool,
) -> Result<ChangeOutcome, String> {
    let (folder, source) = app.state::<Session>().target(candidate)?;
    let data = app.state::<AppData>();
    let (jobs_folder, target) = (data.jobs_folder(), data.settings().current().icon_target);
    in_background(move || {
        let change = match source {
            Some(source) => IconChange::SetFolderIcon {
                folder,
                source,
                shortcut: None,
            },
            None => IconChange::RemoveFolderIcon {
                folder,
                shortcut: None,
            },
        };
        let job = ApplyJob {
            target,
            changes: vec![change],
        };
        let outcomes = if elevated {
            elevate(&jobs_folder, &job)?
        } else {
            apply_changes(&job, &TaskProgress::default())
        };
        let outcome = outcomes.into_iter().next();
        outcome.ok_or_else(|| "The change left no outcome.".to_owned())
    })
    .await?
}

fn elevate(jobs_folder: &Path, job: &ApplyJob) -> Result<Vec<ChangeOutcome>, String> {
    let program = std::env::current_exe().map_err(|error| error.to_string())?;
    match apply_changes_elevated(&program, jobs_folder, job) {
        Ok(outcomes) => Ok(outcomes),
        // Declining Windows' prompt is a choice, and leaves the changes as refused as they were.
        Err(ElevatedRunError::Elevation(ElevationError::Declined)) => {
            Ok(vec![ChangeOutcome::Refused; job.changes.len()])
        }
        Err(error) => Err(error.to_string()),
    }
}

/// Whether the window's own process has administrator rights. It never should: Windows then blocks drops from Explorer.
#[tauri::command]
fn is_window_elevated() -> bool {
    is_elevated()
}

/// What is open now, for a UI that was reloaded.
#[tauri::command]
fn current_view(session: State<'_, Session>) -> SessionView {
    session.view()
}

/// A second launch: its folder goes to this window, which comes to the front.
fn on_second_launch(app: &AppHandle, arguments: &[String], started_in: &str) {
    window::bring_to_front(app);
    let Some(folder) = folder_of_second_launch(arguments, Path::new(started_in)) else {
        return;
    };
    let requested = app.state::<RequestedFolder>();
    *requested.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(folder);
    // A page that isn't listening yet looks for the folder once it is.
    let _ = app.emit(FOLDER_REQUESTED, ());
}

/// Opens the window, or does an elevated copy's one job and exits without any window or web view.
pub fn run() -> ExitCode {
    let request = LaunchRequest::of_this_process();
    if let LaunchRequest::RunElevatedJob(job) = request {
        return match run_job_file(&job) {
            Ok(()) => ExitCode::SUCCESS,
            Err(_) => ExitCode::FAILURE,
        };
    }
    open_window(request).unwrap_or_else(|error| failure::fail(&error.to_string()))
}

fn open_window(request: LaunchRequest) -> Result<ExitCode, Box<dyn std::error::Error>> {
    let mut location = DataLocation::of_this_app()?;
    let mut data_move = None;
    let mut folder = None;
    match request {
        LaunchRequest::MoveData(request) => {
            let (moved, report) = data::move_for_restart(location, request)?;
            location = moved;
            data_move = Some(report);
        }
        LaunchRequest::OpenFolder(path) => folder = Some(path),
        LaunchRequest::Home | LaunchRequest::RunElevatedJob(_) => {}
    }
    let data = AppData::open(location)?;
    failure::watch_panics(data.log.clone());

    tauri::Builder::default()
        // First, so a second launch goes no further than handing its folder over.
        .plugin(tauri_plugin_single_instance::init(
            |app, arguments, started_in| on_second_launch(app, &arguments, &started_in),
        ))
        .plugin(tauri_plugin_fuzen_title_bar::init())
        .manage(data)
        .manage(DataMove(data_move))
        .manage(RequestedFolder(Mutex::new(folder)))
        .manage(Session::default())
        .manage(WindowState::default())
        .setup(|app| {
            app.manage(ThumbnailQueue::start(app.handle()));
            window::create(app.handle())?;
            failure::started();
            Ok(())
        })
        .on_window_event(window::on_event)
        .register_asynchronous_uri_scheme_protocol("thumbnail", |context, request, responder| {
            let queue = context.app_handle().state::<ThumbnailQueue>();
            queue.request(request.uri(), responder);
        })
        .invoke_handler(tauri::generate_handler![
            add_icon_files,
            change_icon,
            choose_folder,
            current_view,
            data_move_report,
            is_window_elevated,
            log_error,
            open_folder,
            read_clipboard,
            settings::move_data,
            settings::restart_explorer,
            settings::save_icon_target,
            settings::save_theme,
            settings::settings,
            show_window,
            sort_paths,
            take_requested_folder,
        ])
        .run(tauri::generate_context!())?;
    Ok(ExitCode::SUCCESS)
}
