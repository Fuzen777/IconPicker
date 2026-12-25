//! Tells Explorer that icons changed.

use std::path::Path;
use std::ptr;

use windows_sys::Win32::UI::Shell::{
    SHCNE_ASSOCCHANGED, SHCNE_UPDATEITEM, SHCNF_IDLIST, SHCNF_PATHW, SHChangeNotify,
};

use crate::win32;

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
