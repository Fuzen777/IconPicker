//! The Tauri app: the window, and the commands that expose `icon_picker_core` to the UI.

mod session;
mod thumbnails;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use icon_picker_core::applying::{
    ApplyJob, ChangeOutcome, ElevatedRunError, IconChange, IconFileSelection, IconTarget,
    apply_changes, apply_changes_elevated, run_job_file,
};
use icon_picker_core::launch::LaunchRequest;
use icon_picker_core::progress::TaskProgress;
use icon_picker_core::shell::{ClipboardPaths, ElevationError, is_elevated, read_clipboard_paths};
use tauri::{AppHandle, Manager, State};

use session::{Session, SessionView};
use thumbnails::ThumbnailQueue;

/// Runs a blocking piece of work away from the window's thread.
async fn in_background<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|error| error.to_string())
}

/// Opens the folder among the paths, or offers the icon files among them for the open folder. Gives none when neither is
/// there.
async fn open_selection(
    app: AppHandle,
    paths: Vec<PathBuf>,
) -> Result<Option<SessionView>, String> {
    in_background(move || {
        let selection = IconFileSelection::from_paths(paths);
        app.state::<Session>().open(selection)
    })
    .await
}

/// Opens what was dropped on the window.
#[tauri::command]
async fn open_paths(app: AppHandle, paths: Vec<PathBuf>) -> Result<Option<SessionView>, String> {
    open_selection(app, paths).await
}

/// Opens what was copied in Explorer, or the paths in copied text.
#[tauri::command]
async fn paste(app: AppHandle) -> Result<Option<SessionView>, String> {
    let paths = in_background(read_clipboard_paths).await?;
    match paths {
        ClipboardPaths::Files(paths) | ClipboardPaths::Text(paths) => {
            open_selection(app, paths).await
        }
        ClipboardPaths::None => Ok(None),
    }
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
    let jobs_folder = app
        .path()
        .app_local_data_dir()
        .map_err(|error| error.to_string())?
        .join("jobs");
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
            target: IconTarget::Copy,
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

/// Opens the window, or does an elevated copy's one job and exits without any window or web view.
pub fn run() -> ExitCode {
    if let LaunchRequest::RunElevatedJob(job) = LaunchRequest::of_this_process() {
        return match run_job_file(&job) {
            Ok(()) => ExitCode::SUCCESS,
            Err(_) => ExitCode::FAILURE,
        };
    }
    let result = tauri::Builder::default()
        .plugin(tauri_plugin_fuzen_title_bar::init())
        .manage(Session::default())
        .setup(|app| {
            app.manage(ThumbnailQueue::start(app.handle()));
            Ok(())
        })
        .register_asynchronous_uri_scheme_protocol("thumbnail", |context, request, responder| {
            let queue = context.app_handle().state::<ThumbnailQueue>();
            queue.request(request.uri(), responder);
        })
        .invoke_handler(tauri::generate_handler![
            change_icon,
            current_view,
            is_window_elevated,
            open_paths,
            paste,
        ])
        .run(tauri::generate_context!());
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    }
}
