//! The few Windows calls several modules need, wrapped once.

use std::io;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;

use windows_sys::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_NORMAL, GetFileAttributesW, INVALID_FILE_ATTRIBUTES, SetFileAttributesW,
};

/// Paths from this length on need the `\\?\` prefix; directories hit the limit a little before files do.
const LONG_PATH_LENGTH: usize = 240;

/// The path as Windows' own functions take it: NUL-terminated, and with the `\\?\` prefix when it is long.
pub fn wide_path(path: &Path) -> Vec<u16> {
    let absolute = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let units: Vec<u16> = absolute.as_os_str().encode_wide().collect();
    let is_verbatim = units.starts_with(&wide_units(r"\\?\"));
    let prefixed = if units.len() < LONG_PATH_LENGTH || is_verbatim {
        units
    } else if units.starts_with(&wide_units(r"\\")) {
        [wide_units(r"\\?\UNC\"), units[2..].to_vec()].concat()
    } else {
        [wide_units(r"\\?\"), units].concat()
    };
    prefixed.into_iter().chain([0]).collect()
}

/// NUL-terminated UTF-16 text.
pub fn wide_text(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn wide_units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

pub fn attributes(path: &Path) -> io::Result<u32> {
    // SAFETY: the path is NUL-terminated and outlives the call.
    let attributes = unsafe { GetFileAttributesW(wide_path(path).as_ptr()) };
    if attributes == INVALID_FILE_ATTRIBUTES {
        return Err(io::Error::last_os_error());
    }
    Ok(attributes)
}

pub fn set_attributes(path: &Path, attributes: u32) -> io::Result<()> {
    // SAFETY: as above.
    if unsafe { SetFileAttributesW(wide_path(path).as_ptr(), attributes) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Clears hidden, system and read-only, which all keep a file from being overwritten or deleted.
pub fn clear_attributes(path: &Path) -> io::Result<()> {
    set_attributes(path, FILE_ATTRIBUTE_NORMAL)
}
