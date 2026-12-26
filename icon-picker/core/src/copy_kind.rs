//! How this copy of the app got where it is, and the older version it may have replaced there.

use std::io;
use std::path::Path;

use crate::storage::remove_folder;

/// In the release's zip, beside the program. A `Data` folder doesn't tell: a portable copy can keep its data in AppData.
const PORTABLE_MARKER: &str = ".portable.txt";
const UNINSTALLER: &str = "uninstall.exe";

/// The WinUI app's folder below the one it was unzipped to, and two of its files.
const PREVIOUS_FOLDER: &str = "lib";
const PREVIOUS_FILES: [&str; 2] = ["IconPicker.exe", "IconPicker.Core.dll"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopyKind {
    Installed,
    Portable,
    /// A build, or a program copied by hand.
    Other,
}

impl CopyKind {
    /// The kind of the copy in `app_root`. A portable copy the installer was pointed at counts as installed.
    pub fn of(app_root: &Path) -> Self {
        if app_root.join(UNINSTALLER).is_file() {
            Self::Installed
        } else if app_root.join(PORTABLE_MARKER).is_file() {
            Self::Portable
        } else {
            Self::Other
        }
    }
}

/// Clears away the WinUI app this copy was extracted or installed over. Files still in use stay until a later start.
pub fn delete_previous_version(program: &Path, app_root: &Path) -> io::Result<()> {
    let previous = app_root.join(PREVIOUS_FOLDER);
    let is_previous = PREVIOUS_FILES
        .iter()
        .all(|file| previous.join(file).is_file());
    if is_previous && !program.starts_with(&previous) {
        remove_folder(&previous)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn copy_is_told_by_the_files_beside_it() {
        let root = tempfile::tempdir().unwrap();
        fs::create_dir(root.path().join("Data")).unwrap();
        assert_eq!(CopyKind::of(root.path()), CopyKind::Other);
        fs::write(root.path().join(PORTABLE_MARKER), "").unwrap();
        assert_eq!(CopyKind::of(root.path()), CopyKind::Portable);
        fs::write(root.path().join(UNINSTALLER), "").unwrap();
        assert_eq!(CopyKind::of(root.path()), CopyKind::Installed);
    }

    #[test]
    fn winui_app_is_cleared_away_with_its_data_left_alone() {
        let root = tempfile::tempdir().unwrap();
        let program = root.path().join("IconPicker.exe");
        let previous = root.path().join(PREVIOUS_FOLDER);
        let settings = root.path().join(r"Data\settings.json");
        fs::create_dir_all(previous.join("en-US")).unwrap();
        fs::create_dir(root.path().join("Data")).unwrap();
        for file in [&program, &settings, &previous.join("IconPicker.exe")] {
            fs::write(file, "mine").unwrap();
        }
        // Not surely the WinUI app yet.
        delete_previous_version(&program, root.path()).unwrap();
        assert!(previous.is_dir());

        fs::write(previous.join("IconPicker.Core.dll"), "").unwrap();
        // Never from inside it.
        delete_previous_version(&previous.join("IconPicker.exe"), root.path()).unwrap();
        assert!(previous.is_dir());
        delete_previous_version(&program, root.path()).unwrap();

        assert_eq!(fs::read_dir(root.path()).unwrap().count(), 2);
        assert_eq!(fs::read_to_string(settings).unwrap(), "mine");
    }
}
