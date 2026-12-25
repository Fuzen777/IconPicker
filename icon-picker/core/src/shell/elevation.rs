//! Runs a copy of the app with administrator rights, through Windows' own prompt. The window itself never runs elevated,
//! since Windows blocks drag and drop from Explorer into elevated windows.

use std::io;
use std::path::Path;
use std::ptr;

use thiserror::Error;
use windows_sys::Win32::Foundation::{CloseHandle, ERROR_CANCELLED, HANDLE};
use windows_sys::Win32::Security::{
    GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetExitCodeProcess, INFINITE, OpenProcessToken, WaitForSingleObject,
};
use windows_sys::Win32::UI::Shell::{
    SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE;

use crate::win32;

#[derive(Debug, Error)]
pub enum ElevationError {
    /// The prompt was declined.
    #[error("administrator rights weren't granted")]
    Declined,
    #[error(transparent)]
    Failed(#[from] io::Error),
}

/// Starts `program` elevated with a switch and a quoted path, waits for it to end and gives its exit code. Blocks while
/// Windows' prompt is open.
pub fn run_elevated(program: &Path, switch: &str, path: &Path) -> Result<u32, ElevationError> {
    let verb = win32::wide_text("runas");
    let program = win32::wide_path(program);
    let parameters = win32::wide_text(&format!("{switch} \"{}\"", path.display()));
    // SAFETY: an all-zero SHELLEXECUTEINFOW is valid: null strings and handles, no flags.
    let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    info.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
    info.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC;
    info.lpVerb = verb.as_ptr();
    info.lpFile = program.as_ptr();
    info.lpParameters = parameters.as_ptr();
    info.nShow = SW_HIDE;
    // SAFETY: every string is NUL-terminated and outlives the call.
    if unsafe { ShellExecuteExW(&mut info) } == 0 {
        let error = io::Error::last_os_error();
        return Err(if error.raw_os_error() == Some(ERROR_CANCELLED as i32) {
            ElevationError::Declined
        } else {
            ElevationError::Failed(error)
        });
    }
    if info.hProcess.is_null() {
        return Err(io::Error::other("Windows gave no process").into());
    }
    let mut exit_code = 0;
    // SAFETY: the process handle is owned here and closed once.
    let is_read = unsafe {
        WaitForSingleObject(info.hProcess, INFINITE);
        let is_read = GetExitCodeProcess(info.hProcess, &mut exit_code) != 0;
        CloseHandle(info.hProcess);
        is_read
    };
    if is_read {
        Ok(exit_code)
    } else {
        Err(io::Error::other("the elevated copy's exit code can't be read").into())
    }
}

/// Whether this process has administrator rights.
pub fn is_elevated() -> bool {
    let mut token: HANDLE = ptr::null_mut();
    let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
    let mut written = 0;
    // SAFETY: the token is closed once; the buffer is a TOKEN_ELEVATION of the size given.
    unsafe {
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let is_read = GetTokenInformation(
            token,
            TokenElevation,
            ptr::from_mut(&mut elevation).cast(),
            size_of::<TOKEN_ELEVATION>() as u32,
            &mut written,
        );
        CloseHandle(token);
        is_read != 0 && elevation.TokenIsElevated != 0
    }
}
