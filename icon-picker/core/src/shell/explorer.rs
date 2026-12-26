//! Restarts Explorer, so it redraws icons it has cached, and opens folders and web pages.

use std::io;
use std::path::Path;
use std::process::Command;
use std::ptr;
use std::thread;
use std::time::{Duration, Instant};

use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

use crate::processes;
use crate::win32::{wide_path, wide_text};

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
    open(&wide_path(folder))
}

/// Opens a page in the user's browser. Anything but an `https` address is refused: Windows would run a program's path.
pub fn open_web_page(address: &str) -> io::Result<()> {
    if !address.starts_with("https://") {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    open(&wide_text(address))
}

/// `target` is NUL-terminated.
fn open(target: &[u16]) -> io::Result<()> {
    // SAFETY: the texts are NUL-terminated and outlive the call.
    let result = unsafe {
        ShellExecuteW(
            ptr::null_mut(),
            ptr::null(),
            target.as_ptr(),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_web_addresses_open_as_pages() {
        for address in [
            r"C:\Windows\notepad.exe",
            "file:///C:/",
            "http://example.com",
            "",
        ] {
            assert!(open_web_page(address).is_err(), "{address}");
        }
    }
}
