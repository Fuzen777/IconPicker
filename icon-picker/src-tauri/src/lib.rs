//! The Tauri app: the window, and the commands that expose `icon_picker_core` to the UI.

mod builder;
mod changes;
mod data;
mod exes;
mod failure;
mod folder;
mod session;
mod settings;
mod thumbnails;
mod window;

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

use fuzen_launch::{DeelevateOptions, DeelevateOutcome, try_deelevate_current_process};
use icon_picker_core::applying::{IconFileSelection, run_job_file};
use icon_picker_core::copy_kind::CopyKind;
use icon_picker_core::folders::remove_icon;
use icon_picker_core::launch::{LaunchRequest, path_of_second_launch};
use icon_picker_core::shell::{
    ClipboardPaths, FileTypes, RightClickEntry, is_elevated, read_clipboard_paths,
};
use icon_picker_core::storage::{DataLocation, UpdateMode as CoreUpdateMode};
use rfd::FileDialog;
use tauri::{AppHandle, Config, Context, Emitter, Manager, State, WebviewWindow};
use tauri_plugin_fuzen_updater::{
    DEFAULT_PORTABLE_MARKER, PortableSwapConfig, UpdateMode as PluginUpdateMode,
    apply_staged_on_startup, cleanup_stale_files, detect_copy_kind, handle_startup_args,
};

use builder::Builders;
use data::{AppData, DataMoveReport};
use session::Session;
use thumbnails::ThumbnailQueue;
use window::WindowState;

/// Whether this is Icon Picker Dev, which runs beside the daily app with its own data and right-click entry.
pub const IS_DEV_BUILD: bool = tauri_plugin_fuzen_dev::is_dev_build!();

/// Tells the page that a launch asked for a folder or a file, which it then takes with `take_requested_path`.
const PATH_REQUESTED: &str = "path-requested";

/// What `--before-uninstall` answers when it took a right-click entry away. The installer's hooks know it too.
const ENTRY_WAS_ON: u8 = 10;

/// The folder or the file the command line asked for, this launch's or a later one's, until the page takes it.
#[derive(Default)]
struct RequestedPath(Mutex<Option<PathBuf>>);

/// How the restart that moved the data went, when this is that restart.
struct DataMove(Option<DataMoveReport>);

/// Tracks whether the UI currently has unsaved icons, unapplied folder picks, or an open builder dialog.
struct UnsavedWork(Arc<AtomicBool>);

fn map_update_mode(mode: CoreUpdateMode) -> PluginUpdateMode {
    match mode {
        CoreUpdateMode::Manual => PluginUpdateMode::Manual,
        CoreUpdateMode::Notify => PluginUpdateMode::Notify,
        CoreUpdateMode::Download => PluginUpdateMode::Download,
        CoreUpdateMode::Auto => PluginUpdateMode::Auto,
    }
}

#[tauri::command]
fn set_unsaved_work(state: State<'_, UnsavedWork>, has_unsaved: bool) {
    state.0.store(has_unsaved, Ordering::SeqCst);
}

/// The app's own name, which also names its data folder and its right-click entry. Icon Picker Dev has another.
fn app_name(config: &Config) -> &str {
    let name = config.product_name.as_deref();
    name.expect("tauri.conf.json names the app")
}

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
fn take_requested_path(requested: State<'_, RequestedPath>) -> Option<PathBuf> {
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

/// Whether the window's own process has administrator rights. It never should: Windows then blocks drops from Explorer.
#[tauri::command]
fn is_window_elevated() -> bool {
    is_elevated()
}

/// A second launch: its folder or its file goes to this window, which comes to the front.
fn on_second_launch(app: &AppHandle, arguments: &[String], started_in: &str) {
    window::bring_to_front(app);
    let Some(path) = path_of_second_launch(arguments, Path::new(started_in)) else {
        return;
    };
    let requested = app.state::<RequestedPath>();
    *requested.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(path);
    // A page that isn't listening yet looks for the path once it is.
    let _ = app.emit(PATH_REQUESTED, ());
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
    let mut context = tauri::generate_context!();
    tauri_plugin_fuzen_dev::apply_channel(&mut context, IS_DEV_BUILD);
    let result = match request {
        LaunchRequest::BeforeUninstall => clean_up_outside(app_name(context.config())),
        LaunchRequest::TurnOnRightClickEntry => {
            turn_on_right_click_entry(app_name(context.config()))
        }
        request => open_window(request, context),
    };
    result.unwrap_or_else(|error| failure::fail(&error.to_string()))
}

/// Takes away the right-click entry and the file types, and the icon the app gave its own folder, which would keep the folder there.
fn clean_up_outside(app_name: &str) -> Result<ExitCode, Box<dyn std::error::Error>> {
    let location = DataLocation::of_this_app(app_name)?;
    let app_root = location.app_root();
    if CopyKind::of(app_root) == CopyKind::Installed {
        remove_icon(app_root)?;
    }
    FileTypes::of_this_app(app_name)?.turn_off_own()?;
    let was_on = RightClickEntry::of_this_app(app_name, app_root)?.turn_off_own()?;
    Ok(if was_on {
        ENTRY_WAS_ON.into()
    } else {
        ExitCode::SUCCESS
    })
}

fn turn_on_right_click_entry(app_name: &str) -> Result<ExitCode, Box<dyn std::error::Error>> {
    let location = DataLocation::of_this_app(app_name)?;
    RightClickEntry::of_this_app(app_name, location.app_root())?.turn_on()?;
    Ok(ExitCode::SUCCESS)
}

fn open_window(
    request: LaunchRequest,
    context: Context,
) -> Result<ExitCode, Box<dyn std::error::Error>> {
    let deelevate_options = DeelevateOptions::new()
        .with_opt_out_flag("--apply-elevated")
        .with_opt_out_flag("--before-uninstall")
        .with_opt_out_flag("--turn-on-right-click-entry");
    if matches!(
        try_deelevate_current_process(&deelevate_options),
        DeelevateOutcome::Relaunched
    ) {
        return Ok(ExitCode::SUCCESS);
    }

    let app_name = app_name(context.config());
    if !IS_DEV_BUILD && let Ok(initial_loc) = DataLocation::of_this_app(app_name) {
        let _ = DataLocation::migrate_legacy_layout(initial_loc.app_root());
    }

    let mut location = DataLocation::of_this_app(app_name)?;
    let mut data_move = None;
    let mut requested = None;
    match request {
        LaunchRequest::MoveData(request) => {
            let (moved, report) = data::move_for_restart(location, request, app_name)?;
            location = moved;
            data_move = Some(report);
        }
        LaunchRequest::Open(path) => requested = Some(path),
        LaunchRequest::Home
        | LaunchRequest::RunElevatedJob(_)
        | LaunchRequest::BeforeUninstall
        | LaunchRequest::TurnOnRightClickEntry => {}
    }

    handle_startup_args();
    let companion_paths = vec![
        "LICENSE.txt".to_owned(),
        "THIRD-PARTY-NOTICES.md".to_owned(),
    ];
    let swap_config = PortableSwapConfig {
        companion_paths: companion_paths.clone(),
        ..PortableSwapConfig::default()
    };
    if !IS_DEV_BUILD && let Ok(exe_path) = std::env::current_exe() {
        let updates_dir = location.folder().join("updates");
        let copy_kind =
            detect_copy_kind(location.app_root(), &[DEFAULT_PORTABLE_MARKER.to_string()]);
        let exe_name = exe_path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("IconPicker.exe");
        cleanup_stale_files(location.app_root(), exe_name, &swap_config.companion_paths);
        if apply_staged_on_startup(
            &updates_dir,
            &exe_path,
            &context.package_info().version.to_string(),
            copy_kind,
            &swap_config,
        ) {
            return Ok(ExitCode::SUCCESS);
        }
    }

    let data = AppData::open(
        location,
        app_name,
        &context.package_info().version.to_string(),
    )?;
    let initial_mode = map_update_mode(data.settings().current().update_mode);
    failure::watch_panics(data.log.clone());
    data.repair_right_click_entry();
    data.repair_file_types();
    if IS_DEV_BUILD {
        // What Icon Picker Dev was called before. Its entry would open a program that is no longer built.
        let _ = RightClickEntry::of_this_app("Icon Picker Development", data.location.app_root())
            .and_then(|entry| entry.turn_off());
    }

    let busy_flag = Arc::new(AtomicBool::new(false));
    let busy_check_flag = Arc::clone(&busy_flag);
    let exit_app_handle: Arc<Mutex<Option<AppHandle>>> = Arc::new(Mutex::new(None));
    let exit_app_handle_setup = Arc::clone(&exit_app_handle);

    let mut builder = tauri::Builder::default()
        // First, so a second launch goes no further than handing its folder over.
        .plugin(tauri_plugin_single_instance::init(
            |app, arguments, started_in| on_second_launch(app, &arguments, &started_in),
        ))
        .plugin(tauri_plugin_fuzen_title_bar::init())
        .manage(data)
        .manage(DataMove(data_move))
        .manage(UnsavedWork(busy_flag))
        .manage(RequestedPath(Mutex::new(requested)))
        .manage(Session::default())
        .manage(Builders::default())
        .manage(WindowState::default())
        .setup(move |app| {
            *exit_app_handle_setup
                .lock()
                .unwrap_or_else(PoisonError::into_inner) = Some(app.handle().clone());
            app.manage(ThumbnailQueue::start(app.handle()));
            window::create(app.handle())?;
            failure::started();
            let handle = app.handle().clone();
            thread::spawn(move || handle.state::<AppData>().tidy());
            Ok(())
        })
        .on_window_event(window::on_event)
        .register_asynchronous_uri_scheme_protocol("thumbnail", |context, request, responder| {
            let queue = context.app_handle().state::<ThumbnailQueue>();
            queue.request(request.uri(), responder);
        })
        .invoke_handler(tauri::generate_handler![
            builder::browse_for_glyph,
            builder::builder,
            builder::change_builder,
            builder::copy_saved_icon,
            builder::customize_icon,
            builder::delete_saved_icon,
            builder::draw_previews,
            builder::draw_quick_preview,
            builder::duplicate_saved_icon,
            builder::edit_saved_icon,
            builder::find_built_in_icons,
            builder::leave_builder_module,
            builder::my_icons,
            builder::open_builder_file,
            builder::open_saved_icon_folder,
            builder::pick_built_in_icon,
            builder::pick_module_icon,
            builder::rename_saved_icon,
            builder::reset_default_style,
            builder::save_icon,
            builder::set_default_style,
            builder::start_icon,
            builder::use_built_icon,
            builder::use_saved_icon,
            thumbnails::icon_backdrops,
            choose_folder,
            data_move_report,
            exes::change_patched_app,
            exes::forget_patched_app,
            exes::inspect_patchable_exe,
            exes::open_patched_app_folder,
            exes::patch_choices,
            exes::patch_exe,
            exes::patched_apps,
            folder::add_icon_files,
            folder::apply_icons,
            folder::browse_for_icon,
            folder::cancel_search,
            folder::current_folder,
            folder::dismiss_files_without_icon,
            folder::dismiss_report,
            folder::filter_rows,
            folder::include_shortcuts,
            folder::is_folder,
            folder::leave_module,
            folder::open_folder,
            folder::open_libraries,
            folder::pick_icon,
            folder::pick_recent_icon,
            folder::remove_icon,
            folder::remove_recent_icon,
            folder::remove_row_icons,
            folder::retry_as_admin,
            folder::search_deep,
            folder::select_row,
            folder::set_library,
            folder::show_all_icons,
            folder::show_hidden_rows,
            folder::switch_mode,
            folder::tick_row,
            folder::toggle_all_rows,
            is_window_elevated,
            log_error,
            read_clipboard,
            settings::add_library,
            settings::file_types,
            settings::libraries,
            settings::move_data,
            settings::open_data_folder,
            settings::open_default_apps,
            settings::open_web_page,
            settings::remove_library,
            settings::restart_explorer,
            settings::save_file_types,
            settings::save_icon_target,
            settings::save_my_icons_list_width,
            settings::save_picker_panel_width,
            settings::save_right_click_entry,
            settings::save_shows_whats_new,
            settings::save_single_column_width,
            settings::save_theme,
            settings::save_update_mode,
            settings::see_whats_new,
            settings::settings,
            set_unsaved_work,
            show_window,
            sort_paths,
            take_requested_path,
        ]);

    if IS_DEV_BUILD {
        builder = builder.plugin(tauri_plugin_fuzen_dev::init());
    }

    tauri_plugin_fuzen_updater::Builder::new()
        .dev_build(IS_DEV_BUILD)
        .companion_paths(companion_paths)
        .initial_mode(initial_mode)
        .is_busy(move || busy_check_flag.load(Ordering::SeqCst))
        .on_before_exit(move || {
            let guard = exit_app_handle
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            if let Some(handle) = guard.as_ref() {
                window::save_placement(handle);
            }
        })
        .register(builder)
        .run(context)?;
    Ok(ExitCode::SUCCESS)
}
