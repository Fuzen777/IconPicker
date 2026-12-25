//! Windows' own error box, for when the app has no window to say something in.

use std::ptr;

use windows_sys::Win32::UI::WindowsAndMessaging::{
    MB_ICONERROR, MB_OK, MB_SETFOREGROUND, MessageBoxW,
};

use crate::win32;

/// Blocks until the box is closed.
pub fn show_error_box(title: &str, message: &str) {
    let (title, message) = (win32::wide_text(title), win32::wide_text(message));
    // SAFETY: both texts are NUL-terminated and outlive the call; the box has no owner.
    unsafe {
        MessageBoxW(
            ptr::null_mut(),
            message.as_ptr(),
            title.as_ptr(),
            MB_OK | MB_ICONERROR | MB_SETFOREGROUND,
        );
    }
}
