//! Where the app keeps its data. Found once at startup, since everything that stores data fixes its paths then; changing it
//! restarts the app.

use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use thiserror::Error;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{FOLDERID_LocalAppData, KF_FLAG_DEFAULT, SHGetKnownFolderPath};

use super::mover::{WEB_VIEW_FOLDER_NAME, delete_folder, move_data};
use crate::launch::DataMoveRequest;
use crate::processes;

/// Names a folder to use instead, so a test never touches the data of whoever runs it.
const APP_DATA_VARIABLE: &str = "ICON_PICKER_APP_DATA";

const PORTABLE_FOLDER_NAME: &str = fuzen_launch::DATA_FOLDER_NAME;
const LEGACY_PORTABLE_FOLDER_NAME: &str = "Data";
const LAUNCHER_NAME: &str = "IconPicker.exe";

/// How long the restarted copy waits for the one that asked for the restart to exit.
const PREVIOUS_COPY_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Debug, Error)]
pub enum DataMoveError {
    #[error("the previous window never closed")]
    PreviousCopyStillOpen,
    #[error(transparent)]
    Io(#[from] io::Error),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataLocation {
    app_data_folder: PathBuf,
    app_root: PathBuf,
    is_portable: bool,
}

impl DataLocation {
    /// The location the app called `app_name` uses. A development build has another name than the released app, whose data it
    /// must leave alone.
    pub fn of_this_app(app_name: &str) -> io::Result<Self> {
        let program = std::env::current_exe()?;
        let program_folder = program.parent().unwrap_or(&program);
        let app_data_folder = match std::env::var_os(APP_DATA_VARIABLE) {
            Some(folder) => folder.into(),
            None => local_app_data()?.join(app_name),
        };
        Ok(Self::new(app_data_folder, find_app_root(program_folder)))
    }

    /// `app_root` is the folder the app was unzipped or installed to. `.meta.json` `dataLocation` takes precedence,
    /// falling back to a `data` folder or legacy portable marker in `app_root`.
    pub fn new(app_data_folder: PathBuf, app_root: PathBuf) -> Self {
        let resolved = fuzen_launch::resolve_data_location(&app_root, &app_data_folder, &[]);
        Self {
            is_portable: resolved.data_location == fuzen_launch::DataLocationKind::Local,
            app_data_folder,
            app_root,
        }
    }

    /// Migrates legacy `.portable.txt` / `Portable.txt` markers into `.meta.json` and normalizes `Data\` → `data\`.
    pub fn migrate_legacy_layout(app_root: &Path) -> io::Result<()> {
        let _ = fuzen_launch::migrate_legacy_portable_markers(app_root)?;
        let _ = fuzen_launch::migrate_legacy_data_folder(
            app_root,
            &[LEGACY_PORTABLE_FOLDER_NAME],
            &fuzen_launch::DataMoveOptions::default(),
        )?;
        Ok(())
    }

    pub fn is_portable(&self) -> bool {
        self.is_portable
    }

    /// The folder the app was unzipped or installed to.
    pub fn app_root(&self) -> &Path {
        &self.app_root
    }

    /// The folder holding the data.
    pub fn folder(&self) -> PathBuf {
        if self.is_portable {
            self.portable_folder()
        } else {
            self.app_data_folder.clone()
        }
    }

    /// The folder the data goes to when the portable setting changes.
    pub fn other_folder(&self) -> PathBuf {
        if self.is_portable {
            self.app_data_folder.clone()
        } else {
            self.portable_folder()
        }
    }

    pub fn portable_folder(&self) -> PathBuf {
        self.app_root.join(PORTABLE_FOLDER_NAME)
    }

    /// Whether a `data` folder can be made next to the app: not in a folder only administrators may write to, such as
    /// Program Files.
    pub fn can_be_portable(&self) -> bool {
        self.is_portable || fuzen_launch::probe_writable(&self.app_root).is_ok()
    }

    /// Starts a new copy of the app that moves the data once this one has exited. The caller then exits.
    pub fn restart_to_move(to_portable: bool) -> io::Result<()> {
        let request = DataMoveRequest {
            to_portable,
            previous_process_id: std::process::id(),
        };
        let mut command = Command::new(std::env::current_exe()?);
        command.args(request.to_arguments().split(' ')).spawn()?;
        Ok(())
    }

    /// Runs first in the restarted copy, before anything reads the data: waits for the previous copy to exit (it saves the
    /// window's placement as it closes), then moves the data. The location has to be found again afterwards.
    pub fn move_for_restart(&self, request: DataMoveRequest) -> Result<(), DataMoveError> {
        if !wait_for_exit(request.previous_process_id) {
            return Err(DataMoveError::PreviousCopyStillOpen);
        }
        let portable_folder = self.portable_folder();
        let (source, destination) = if request.to_portable {
            (&self.app_data_folder, &portable_folder)
        } else {
            (&portable_folder, &self.app_data_folder)
        };
        delete_web_view_files(source)?;
        move_data(source, destination)?;
        let mut meta = fuzen_launch::read_meta(&self.app_root)
            .ok()
            .flatten()
            .unwrap_or_default();
        meta.data_location = Some(if request.to_portable {
            fuzen_launch::DataLocationKind::Local
        } else {
            fuzen_launch::DataLocationKind::AppData
        });
        fuzen_launch::write_meta_atomic(&self.app_root, &meta)?;
        Ok(())
    }
}

/// In the release layout, the program sits in `lib` and its parent holds the launcher; otherwise (a build) the program's own
/// folder is the app's.
fn find_app_root(program_folder: &Path) -> PathBuf {
    let options = fuzen_launch::AppRootOptions {
        launcher_names: vec![LAUNCHER_NAME.to_owned()],
        nested_subdirs: vec!["lib".to_owned()],
    };
    fuzen_launch::find_app_root(program_folder, &options)
}

fn local_app_data() -> io::Result<PathBuf> {
    // SAFETY: Windows gives a NUL-terminated string to free once read.
    unsafe {
        let path = SHGetKnownFolderPath(&FOLDERID_LocalAppData, KF_FLAG_DEFAULT, None)
            .map_err(io::Error::other)?;
        let folder = path.to_string().map_err(io::Error::other);
        CoTaskMemFree(Some(path.0.cast()));
        folder.map(PathBuf::from)
    }
}

/// The web view's own processes keep their files open for a moment after the app has exited, and the folder can't be moved
/// away until they let go.
fn delete_web_view_files(data_folder: &Path) -> io::Result<()> {
    let folder = data_folder.join(WEB_VIEW_FOLDER_NAME);
    let deadline = Instant::now() + PREVIOUS_COPY_TIMEOUT;
    loop {
        match delete_folder(&folder) {
            Err(_) if Instant::now() < deadline => thread::sleep(Duration::from_millis(100)),
            result => return result,
        }
    }
}

/// Whether the previous copy has exited within the timeout.
fn wait_for_exit(process_id: u32) -> bool {
    let own_name = std::env::current_exe()
        .ok()
        .and_then(|program| Some(program.file_name()?.to_owned()));
    let deadline = Instant::now() + PREVIOUS_COPY_TIMEOUT;
    loop {
        // The number may already belong to another program.
        let is_open = processes::list()
            .into_iter()
            .any(|(id, name)| id == process_id && Some(&name) == own_name.as_ref());
        if !is_open {
            return true;
        }
        if Instant::now() > deadline {
            return false;
        }
        thread::sleep(Duration::from_millis(50));
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::fs::OpenOptions;
    use std::os::windows::fs::OpenOptionsExt;

    use super::*;

    #[test]
    fn release_layout_keeps_its_data_beside_the_launcher() {
        let root = tempfile::tempdir().unwrap();
        let lib = root.path().join("lib");
        fs::create_dir(&lib).unwrap();

        assert_eq!(find_app_root(&lib), lib);
        fs::write(root.path().join(LAUNCHER_NAME), "").unwrap();
        assert_eq!(find_app_root(&lib), root.path());
        assert_eq!(find_app_root(root.path()), root.path());
    }

    #[test]
    fn exited_process_isnt_waited_for() {
        let mut process = Command::new("cmd").args(["/c", "exit"]).spawn().unwrap();
        process.wait().unwrap();
        assert!(wait_for_exit(process.id()));
    }

    #[test]
    fn web_view_files_still_open_are_waited_for() {
        let root = tempfile::tempdir().unwrap();
        let web_view = root.path().join(WEB_VIEW_FOLDER_NAME);
        fs::create_dir(&web_view).unwrap();
        let file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .share_mode(0)
            .open(web_view.join("lockfile"))
            .unwrap();
        let closing = thread::spawn(move || {
            thread::sleep(Duration::from_millis(300));
            drop(file);
        });

        delete_web_view_files(root.path()).unwrap();

        closing.join().unwrap();
        assert!(!web_view.exists());
        delete_web_view_files(root.path()).unwrap();
    }

    #[test]
    fn local_app_data_is_found() {
        assert!(local_app_data().unwrap().is_dir());
    }
}
