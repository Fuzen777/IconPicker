//! How this copy of the app got where it is, and the older version it may have replaced there.

use std::io;
use std::path::Path;

use crate::storage::remove_folder;

/// The WinUI app's folder below the one it was unzipped to, and two of its files.
const PREVIOUS_FOLDER: &str = "lib";
const PREVIOUS_FILES: [&str; 2] = ["IconPicker.exe", "IconPicker.Core.dll"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopyKind {
    Installed,
    Portable,
    /// `uninstall.exe` exists beside the app, but Windows has no matching Uninstall registry entry.
    OrphanedInstall,
    /// A build, or a program copied by hand.
    Other,
}

impl CopyKind {
    /// The kind of the copy in `app_root`, verified against Windows' Uninstall registry.
    pub fn of(app_root: &Path) -> Self {
        Self::from_status(fuzen_launch::detect_install_status(app_root, &[]))
    }

    /// Testable variant accepting an injectable registry check.
    pub fn of_with_registry(app_root: &Path, is_registered: impl FnOnce(&Path) -> bool) -> Self {
        Self::from_status(fuzen_launch::detect_install_status_with_registry(
            app_root,
            &[],
            is_registered,
        ))
    }

    fn from_status(status: fuzen_launch::InstallStatus) -> Self {
        match status {
            fuzen_launch::InstallStatus::Installed => Self::Installed,
            fuzen_launch::InstallStatus::Portable => Self::Portable,
            fuzen_launch::InstallStatus::OrphanedInstall => Self::OrphanedInstall,
            fuzen_launch::InstallStatus::Other => Self::Other,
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
        fs::create_dir(root.path().join("data")).unwrap();
        assert_eq!(
            CopyKind::of_with_registry(root.path(), |_| false),
            CopyKind::Other
        );
        fs::write(root.path().join(".portable.txt"), "").unwrap();
        assert_eq!(
            CopyKind::of_with_registry(root.path(), |_| false),
            CopyKind::Portable
        );
        fs::remove_file(root.path().join(".portable.txt")).unwrap();
        fs::write(
            root.path().join(fuzen_launch::META_FILE_NAME),
            r#"{"schemaVersion":1,"installKind":"portable","dataLocation":"local"}"#,
        )
        .unwrap();
        assert_eq!(
            CopyKind::of_with_registry(root.path(), |_| false),
            CopyKind::Portable
        );
        fs::write(root.path().join(fuzen_launch::UNINSTALLER_NAME), "").unwrap();
        assert_eq!(
            CopyKind::of_with_registry(root.path(), |_| false),
            CopyKind::Portable
        );
        assert_eq!(
            CopyKind::of_with_registry(root.path(), |_| true),
            CopyKind::Installed
        );
        fs::remove_file(root.path().join(fuzen_launch::META_FILE_NAME)).unwrap();
        assert_eq!(
            CopyKind::of_with_registry(root.path(), |_| false),
            CopyKind::OrphanedInstall
        );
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
