//! Tells Explorer that icons changed.

use std::path::Path;
use std::ptr;

use windows_sys::Win32::UI::Shell::{SHCNE_UPDATEITEM, SHCNF_PATHW, SHChangeNotify};

use crate::win32;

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
