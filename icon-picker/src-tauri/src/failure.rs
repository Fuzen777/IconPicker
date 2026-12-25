//! Unexpected errors: every panic goes to the error log, and one that keeps the app from starting shows in Windows' own
//! error box, since there is no window yet to say it in.

use std::panic;
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};

use icon_picker_core::shell::show_error_box;
use icon_picker_core::storage::ErrorLog;

/// The UI's texts are in strings.ts; these show outside it.
mod text {
    pub const TITLE: &str = "Icon Picker Couldn't Start";

    pub fn message(reason: &str) -> String {
        format!("{reason}\n\nPress Ctrl+C to copy this message.")
    }
}

static HAS_STARTED: AtomicBool = AtomicBool::new(false);

/// Called once the window is there: a panic from now on isn't a failed start.
pub fn started() {
    HAS_STARTED.store(true, Ordering::Relaxed);
}

pub fn watch_panics(log: ErrorLog) {
    let default_hook = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        default_hook(info);
        log.write(&info.to_string());
        if !HAS_STARTED.swap(true, Ordering::Relaxed) {
            show_error_box(text::TITLE, &text::message(&info.to_string()));
        }
    }));
}

/// Says why the app can't start.
pub fn fail(reason: &str) -> ExitCode {
    show_error_box(text::TITLE, &text::message(reason));
    ExitCode::FAILURE
}
