//! Moves the app's data between `%LocalAppData%` and a portable `Data` folder. Everything is copied first and the old folder
//! removed last, so a failure never leaves the data split: the folder the app reads from is either untouched or complete.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use windows_sys::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_READONLY, FILE_ATTRIBUTE_SYSTEM,
};

use crate::win32;

/// The elevated helper's job files: only needed while it runs, so they are never moved.
pub const JOBS_FOLDER_NAME: &str = "jobs";
/// What the window's web view keeps for itself: only caches, so they are never moved either.
pub const WEB_VIEW_FOLDER_NAME: &str = "WebView";
pub const ERROR_LOG_FILE_NAME: &str = "error.log";

/// Moves the contents of `source` into `destination`, then deletes `source`.
///
/// A missing destination only appears once complete, which matters when its existence is what the app looks for (the portable
/// `Data` folder). An existing one is merged into: moved files replace files of the same name, and the error logs are joined.
pub fn move_data(source: &Path, destination: &Path) -> io::Result<()> {
    if destination.is_dir() {
        copy_contents(source, destination, true)?;
    } else {
        let partial = with_suffix(destination, ".partial");
        delete_folder(&partial)?;
        fs::create_dir_all(&partial)?;
        let result =
            copy_contents(source, &partial, true).and_then(|()| fs::rename(&partial, destination));
        if let Err(error) = result {
            // The failure matters more than a leftover, which the next move clears.
            let _ = delete_folder(&partial);
            return Err(error);
        }
    }
    remove_folder(source)
}

fn with_suffix(folder: &Path, suffix: &str) -> PathBuf {
    let mut folder = folder.as_os_str().to_owned();
    folder.push(suffix);
    folder.into()
}

fn copy_contents(source: &Path, destination: &Path, is_top_level: bool) -> io::Result<()> {
    if !source.is_dir() {
        return Ok(());
    }
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let (path, name) = (entry.path(), entry.file_name());
        let target = destination.join(&name);
        if path.is_dir() {
            let is_left_behind = [JOBS_FOLDER_NAME, WEB_VIEW_FOLDER_NAME]
                .iter()
                .any(|left_behind| name.eq_ignore_ascii_case(left_behind));
            if !(is_top_level && is_left_behind) {
                copy_folder(&path, &target)?;
            }
            continue;
        }
        // Files are written beside the real one and swapped in: a leftover is a write that never finished.
        if name.to_string_lossy().to_lowercase().ends_with(".tmp") {
            continue;
        }
        if target.is_file() {
            if is_top_level && name.eq_ignore_ascii_case(ERROR_LOG_FILE_NAME) {
                let mut log = OpenOptions::new().append(true).open(&target)?;
                log.write_all(&fs::read(&path)?)?;
                continue;
            }
            // A hidden or read-only file (a saved icon's desktop.ini) can't be overwritten until its attributes are cleared;
            // the copy brings them back.
            win32::clear_attributes(&target)?;
        }
        fs::copy(&path, &target)?;
    }
    Ok(())
}

fn copy_folder(source: &Path, destination: &Path) -> io::Result<()> {
    fs::create_dir_all(destination)?;
    copy_contents(source, destination, false)?;
    // Explorer only reads a folder's desktop.ini (a saved icon's own icon) when the folder is read-only or system.
    let shell_attributes =
        win32::attributes(source)? & (FILE_ATTRIBUTE_READONLY | FILE_ATTRIBUTE_SYSTEM);
    if shell_attributes != 0 {
        let attributes = win32::attributes(destination)?;
        win32::set_attributes(destination, attributes | shell_attributes)?;
    }
    Ok(())
}

/// Renamed first, so a deletion that fails halfway leaves no folder under the old name for the app to read from.
pub(crate) fn remove_folder(folder: &Path) -> io::Result<()> {
    if !folder.is_dir() {
        return Ok(());
    }
    let removing = with_suffix(folder, ".removing");
    delete_folder(&removing)?;
    fs::rename(folder, &removing)?;
    // What replaces it is already in place; a leftover is cleared the next time this runs.
    let _ = delete_folder(&removing);
    Ok(())
}

/// Deletes a folder and everything in it, read-only files and folders included.
pub(crate) fn delete_folder(folder: &Path) -> io::Result<()> {
    if !folder.is_dir() {
        return Ok(());
    }
    make_deletable(folder)?;
    fs::remove_dir_all(folder)
}

fn make_deletable(folder: &Path) -> io::Result<()> {
    win32::set_attributes(folder, FILE_ATTRIBUTE_DIRECTORY)?;
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        // What a link leads to is somebody else's, and stays as it is.
        if kind.is_dir() {
            make_deletable(&entry.path())?;
        } else if kind.is_file() {
            win32::clear_attributes(&entry.path())?;
        }
    }
    Ok(())
}
