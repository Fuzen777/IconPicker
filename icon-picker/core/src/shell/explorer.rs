//! Restarts Explorer, so it redraws icons it has cached, and opens folders in it.

use std::io;
use std::path::Path;
use std::process::Command;
use std::ptr;
use std::thread;
use std::time::{Duration, Instant};

use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

use crate::processes;
use crate::win32::wide_path;

const EXE_NAME: &str = "explorer.exe";
const EXIT_TIMEOUT: Duration = Duration::from_secs(10);

/// Windows usually brings the shell back on its own. Starting a second one on top of it would only open a stray window, so
/// Windows gets a moment first.
const RETURN_GRACE_PERIOD: Duration = Duration::from_secs(3);

/// Ends this session's Explorer, closing its windows, and makes sure it comes back. Blocks for a few seconds.
pub fn restart_explorer() -> io::Result<()> {
    for id in processes::in_this_session(EXE_NAME) {
        // Already gone, or not ours to stop: what matters is that Explorer runs afterwards.
        let _ = processes::terminate(id, EXIT_TIMEOUT);
    }
    let deadline = Instant::now() + RETURN_GRACE_PERIOD;
    while processes::in_this_session(EXE_NAME).is_empty() {
        if Instant::now() > deadline {
            Command::new(EXE_NAME).spawn()?;
            break;
        }
        thread::sleep(Duration::from_millis(250));
    }
    Ok(())
}

/// Opens a folder in Explorer, or in the file manager that replaces it.
pub fn open_folder(folder: &Path) -> io::Result<()> {
    // SAFETY: the texts are NUL-terminated and outlive the call.
    let result = unsafe {
        ShellExecuteW(
            ptr::null_mut(),
            ptr::null(),
            wide_path(folder).as_ptr(),
            ptr::null(),
            ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    // Anything up to 32 is an error.
    if result as isize <= 32 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}
