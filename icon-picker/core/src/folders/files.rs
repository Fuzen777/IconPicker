//! Small file helpers.

use std::ffi::OsStr;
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

/// The path from a folder to something inside it (not the folder itself), ignoring case as Windows does. None when it lies
/// elsewhere.
pub fn path_inside_folder(path: &Path, folder: &Path) -> Option<PathBuf> {
    let same_name = |first: &OsStr, second: &OsStr| {
        first == second
            || first.to_string_lossy().to_lowercase() == second.to_string_lossy().to_lowercase()
    };
    let mut path_parts = path.components();
    for folder_part in folder.components() {
        let part = path_parts.next()?;
        if !same_name(part.as_os_str(), folder_part.as_os_str()) {
            return None;
        }
    }
    let inside = path_parts.as_path();
    (!inside.as_os_str().is_empty()).then(|| inside.to_path_buf())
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

/// The full path of `path`, taken from `folder` when it is relative, with short names (`PROGRA~1`) written out. None when it
/// isn't a usable path.
pub fn full_path_from(folder: &Path, path: &str) -> Option<PathBuf> {
    if path.is_empty() || path.contains('\0') {
        return None;
    }
    let path = std::path::absolute(folder.join(path)).ok()?;
    Some(write_out_short_names(path))
}

fn write_out_short_names(path: PathBuf) -> PathBuf {
    if !path.to_string_lossy().contains('~') {
        return path;
    }
    // Only existing files have a long name, so the end of a path to a missing one stays as it is.
    let long_path = path.ancestors().find_map(|existing| {
        let long_path = win32::long_path(existing)?;
        let missing = path.strip_prefix(existing).ok()?;
        Some(if missing.as_os_str().is_empty() {
            long_path
        } else {
            long_path.join(missing)
        })
    });
    long_path.unwrap_or(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_names_are_written_out() {
        // Every Windows drive with the system on it has this short name, unless short names are turned off there.
        let windows = std::env::var("SystemDrive").unwrap() + r"\";
        let short = format!(r"{windows}PROGRA~1\gone\Some~1.ico");
        let expected = if Path::new(&windows).join("PROGRA~1").exists() {
            format!(r"{windows}Program Files\gone\Some~1.ico")
        } else {
            short.clone()
        };
        let full = full_path_from(Path::new(&windows), &short).unwrap();
        assert_eq!(full, Path::new(&expected));
    }
}
