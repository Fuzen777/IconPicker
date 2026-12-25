//! Every change to an exe is made on a copy beside it, then swapped in with `ReplaceFile`, which keeps the exe's
//! permissions and attributes, so an exe is never left half-written.

use std::ffi::OsString;
use std::fs;
use std::io;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::ptr;

use serde::{Deserialize, Serialize};
use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_LOCK_VIOLATION, ERROR_SHARING_VIOLATION, INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::Storage::FileSystem::{
    REPLACEFILE_IGNORE_MERGE_ERRORS, REPLACEFILE_WRITE_THROUGH, ReplaceFileW,
};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};

use super::exe_resources::{self, IconResourceBackup};
use super::pe_layout::PeLayout;
use crate::icons::{count_icons, read_ico_images};
use crate::win32;

const TEMPORARY_SUFFIX: &str = ".iconpicker.tmp";

/// One change to an exe, run by the app or, when Windows refuses it, by its elevated copy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "kind"
)]
pub enum ExeIconOperation {
    /// Give the exe the icon of an .ico file.
    Patch { exe: PathBuf, icon_file: PathBuf },
    /// Put back a saved main icon (`write_backup`).
    RestoreIcon { exe: PathBuf, backup: PathBuf },
    /// Put back a full copy of the original exe.
    RestoreCopy { exe: PathBuf, copy: PathBuf },
}

impl ExeIconOperation {
    /// The exe, and the file it is changed from.
    pub fn paths(&self) -> (&Path, &Path) {
        match self {
            Self::Patch { exe, icon_file } => (exe, icon_file),
            Self::RestoreIcon { exe, backup } => (exe, backup),
            Self::RestoreCopy { exe, copy } => (exe, copy),
        }
    }
}

/// What happened to one exe.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "result", content = "message")]
pub enum ExeIconOutcome {
    Applied,
    /// The app is running; it has to be closed first.
    Running,
    /// Windows refused access; an elevated copy may manage.
    Refused,
    /// The exe has no icon to replace.
    NoIcon,
    /// The exe carries data after its code, which Windows' resource editor would drop.
    AppendedData,
    /// The exe, or the file to change it from, is gone.
    Missing,
    /// With Windows' own message.
    Failed(String),
}

/// What there is to know before an exe is changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExeInspection {
    /// The exe's size in bytes, which a full copy takes.
    pub size: u64,
    pub has_icon: bool,
    /// It carries a signature, which a patch breaks.
    pub is_signed: bool,
    pub has_appended_data: bool,
    pub is_running: bool,
}

impl ExeInspection {
    pub fn can_patch(&self) -> bool {
        self.has_icon && !self.has_appended_data
    }
}

pub fn inspect_exe(exe: &Path) -> ExeInspection {
    let layout = PeLayout::read(exe);
    ExeInspection {
        size: fs::metadata(exe).map_or(0, |metadata| metadata.len()),
        has_icon: count_icons(exe) > 0,
        is_signed: layout.is_some_and(|layout| layout.is_signed()),
        has_appended_data: layout.is_some_and(|layout| layout.has_appended_data),
        is_running: is_exe_running(exe),
    }
}

/// The exe's main icon as it is now, to keep before patching, or none when it has none.
pub fn read_main_icon(exe: &Path) -> Option<IconResourceBackup> {
    exe_resources::read_main_icon(exe)
}

pub fn read_backup(path: &Path) -> io::Result<IconResourceBackup> {
    Ok(serde_json::from_slice(&fs::read(path)?)?)
}

pub fn write_backup(path: &Path, backup: &IconResourceBackup) -> io::Result<()> {
    fs::write(path, serde_json::to_vec(backup)?)
}

/// Runs one operation and reports how it went.
pub fn run_operation(operation: &ExeIconOperation) -> ExeIconOutcome {
    let (exe, input) = operation.paths();
    if !exe.is_file() || !input.is_file() {
        return ExeIconOutcome::Missing;
    }
    if is_exe_running(exe) {
        return ExeIconOutcome::Running;
    }
    let result = match operation {
        ExeIconOperation::Patch { exe, icon_file } => patch(exe, icon_file),
        ExeIconOperation::RestoreIcon { exe, backup } => read_backup(backup).and_then(|original| {
            rewrite(exe, |temporary, current| {
                exe_resources::rewrite_main_icon(temporary, current, &original)
            })
        }),
        ExeIconOperation::RestoreCopy { exe, copy } => {
            replace(exe, |temporary| fs::copy(copy, temporary).map(drop))
        }
    };
    result.unwrap_or_else(|error| match error.raw_os_error().map(i32::cast_unsigned) {
        Some(ERROR_SHARING_VIOLATION | ERROR_LOCK_VIOLATION) => ExeIconOutcome::Running,
        _ if error.kind() == io::ErrorKind::PermissionDenied => ExeIconOutcome::Refused,
        _ => ExeIconOutcome::Failed(error.to_string()),
    })
}

fn patch(exe: &Path, icon_file: &Path) -> io::Result<ExeIconOutcome> {
    let images = read_ico_images(&fs::read(icon_file)?).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            "The new icon is not a valid .ico file.",
        )
    })?;
    rewrite(exe, |temporary, current| {
        exe_resources::replace_main_icon(temporary, current, images)
    })
}

/// Changes the main icon of a copy of the exe, with its signature taken off, then swaps the copy in.
fn rewrite(
    exe: &Path,
    change: impl FnOnce(&Path, &IconResourceBackup) -> io::Result<()>,
) -> io::Result<ExeIconOutcome> {
    let layout = PeLayout::read(exe).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            "The file is not a Windows executable.",
        )
    })?;
    if layout.has_appended_data {
        return Ok(ExeIconOutcome::AppendedData);
    }
    let Some(current) = exe_resources::read_main_icon(exe) else {
        return Ok(ExeIconOutcome::NoIcon);
    };
    replace(exe, |temporary| {
        fs::copy(exe, temporary)?;
        win32::clear_attributes(temporary)?;
        layout.remove_signature(temporary)?;
        change(temporary, &current)
    })
}

/// Writes the new exe beside the old one, then swaps it in. `ReplaceFile` gives it the old one's permissions, attributes
/// and creation time.
fn replace(
    exe: &Path,
    write_replacement: impl FnOnce(&Path) -> io::Result<()>,
) -> io::Result<ExeIconOutcome> {
    let mut temporary = exe.as_os_str().to_owned();
    temporary.push(TEMPORARY_SUFFIX);
    let temporary = PathBuf::from(temporary);
    let result = write_replacement(&temporary).and_then(|()| swap_in(exe, &temporary));
    if temporary.is_file() {
        // A copy that can't be deleted stays beside the exe: harmless, and replaced by the next attempt.
        let _ = win32::clear_attributes(&temporary).and_then(|()| fs::remove_file(&temporary));
    }
    result.map(|()| ExeIconOutcome::Applied)
}

fn swap_in(exe: &Path, replacement: &Path) -> io::Result<()> {
    // SAFETY: both paths are NUL-terminated and outlive the call; the other pointers may be null.
    let is_replaced = unsafe {
        ReplaceFileW(
            win32::wide_path(exe).as_ptr(),
            win32::wide_path(replacement).as_ptr(),
            ptr::null(),
            REPLACEFILE_WRITE_THROUGH | REPLACEFILE_IGNORE_MERGE_ERRORS,
            ptr::null(),
            ptr::null(),
        )
    };
    if is_replaced == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Whether a running process was started from the exe. Uses limited query rights, which also work on elevated processes.
pub fn is_exe_running(exe: &Path) -> bool {
    let Ok(exe) = std::path::absolute(exe) else {
        return false;
    };
    let lowercase = |text: &std::ffi::OsStr| text.to_string_lossy().to_lowercase();
    let Some(file_name) = exe.file_name().map(lowercase) else {
        return false;
    };
    let full_path = lowercase(exe.as_os_str());
    // Only processes named like the exe can have been started from it, which spares opening every other one.
    processes().into_iter().any(|(id, name)| {
        lowercase(&name) == file_name
            && process_path(id).is_some_and(|path| lowercase(&path) == full_path)
    })
}

/// The id and exe name of every process.
fn processes() -> Vec<(u32, OsString)> {
    let mut processes = Vec::new();
    // SAFETY: an all-zero PROCESSENTRY32W is valid once its size is set; the snapshot is closed once.
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return processes;
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut has_entry = Process32FirstW(snapshot, &mut entry) != 0;
        while has_entry {
            let name = entry.szExeFile;
            let length = name.iter().position(|unit| *unit == 0);
            processes.push((
                entry.th32ProcessID,
                OsString::from_wide(&name[..length.unwrap_or(name.len())]),
            ));
            has_entry = Process32NextW(snapshot, &mut entry) != 0;
        }
        CloseHandle(snapshot);
    }
    processes
}

fn process_path(id: u32) -> Option<OsString> {
    let mut path = vec![0u16; 32 * 1024];
    let mut length = path.len() as u32;
    // SAFETY: the buffer holds `length` units; the process handle is closed once.
    let is_read = unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, id);
        if process.is_null() {
            return None;
        }
        let is_read =
            QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, path.as_mut_ptr(), &mut length)
                != 0;
        CloseHandle(process);
        is_read
    };
    is_read.then(|| OsString::from_wide(&path[..length as usize]))
}
