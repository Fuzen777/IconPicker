//! Small file helpers.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::win32;

/// Deletes a file even when it is hidden, system or read-only. Does nothing when there is none.
pub fn delete_hidden_file(path: &Path) -> io::Result<()> {
    if path.is_file() {
        win32::clear_attributes(path)?;
        fs::remove_file(path)?;
    }
    Ok(())
}

/// Whether a path lies inside a folder (not the folder itself), ignoring case as Windows does.
pub fn is_inside_folder(path: &Path, folder: &Path) -> bool {
    let mut path_parts = path.components();
    let folder_matches = folder.components().all(|folder_part| {
        path_parts.next().is_some_and(|part| {
            let (part, folder_part) = (part.as_os_str(), folder_part.as_os_str());
            part.to_string_lossy().to_lowercase() == folder_part.to_string_lossy().to_lowercase()
        })
    });
    folder_matches && path_parts.next().is_some()
}

/// `path` with `%NAME%` replaced by the environment variable of that name; unknown names stay as written.
pub fn expand_environment_variables(path: &str) -> String {
    let mut expanded = String::with_capacity(path.len());
    let mut rest = path;
    while let Some(start) = rest.find('%') {
        expanded.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let variable = after
            .find('%')
            .and_then(|end| Some((std::env::var(&after[..end]).ok()?, end)));
        if let Some((value, end)) = variable {
            expanded.push_str(&value);
            rest = &after[end + 1..];
        } else {
            expanded.push('%');
            rest = after;
        }
    }
    expanded.push_str(rest);
    expanded
}

/// The full path of `path`, taken from `folder` when it is relative. None when it isn't a usable path.
pub fn full_path_from(folder: &Path, path: &str) -> Option<PathBuf> {
    if path.is_empty() || path.contains('\0') {
        return None;
    }
    std::path::absolute(folder.join(path)).ok()
}
