//! Tells Explorer that icons changed.

use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::ptr;
use std::thread;
use std::time::{Duration, Instant};

use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;
use windows_sys::Win32::UI::Shell::{
    SHCNE_ASSOCCHANGED, SHCNE_UPDATEITEM, SHCNF_IDLIST, SHCNF_PATHW, SHChangeNotify,
};

use crate::win32;

const REFRESHER_TIMEOUT: Duration = Duration::from_secs(10);

/// Makes Explorer redraw icons it has already cached.
pub fn notify_icons_changed() {
    // SAFETY: this event takes no items.
    unsafe {
        SHChangeNotify(
            SHCNE_ASSOCCHANGED as i32,
            SHCNF_IDLIST,
            ptr::null(),
            ptr::null(),
        );
    }
}

pub fn notify_item_changed(path: &Path) {
    let path = win32::wide_path(path);
    // SAFETY: with SHCNF_PATHW the item is a NUL-terminated path, which outlives the call.
    unsafe {
        SHChangeNotify(
            SHCNE_UPDATEITEM as i32,
            SHCNF_PATHW,
            path.as_ptr().cast(),
            ptr::null(),
        );
    }
}

/// After an exe's own icon changed: Explorer redraws it, and `ie4uinit` refreshes Windows' icon cache, which shortcuts and
/// the taskbar draw from. The cache can still hold the old icon until Explorer restarts. Blocks for up to ten seconds.
pub fn refresh_exe_icon(exe: &Path) {
    notify_item_changed(exe);
    notify_icons_changed();
    let system_folder = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_default());
    let refresher = Command::new(system_folder.join(r"System32\ie4uinit.exe"))
        .arg("-show")
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
    // Best effort: Explorer already got the notification.
    let Ok(mut refresher) = refresher else {
        return;
    };
    let deadline = Instant::now() + REFRESHER_TIMEOUT;
    while matches!(refresher.try_wait(), Ok(None)) && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(50));
    }
}
