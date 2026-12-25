//! What the app asks of Explorer and Windows' shell.

mod clipboard;
mod elevation;
mod notify;

pub use clipboard::{ClipboardPaths, parse_path_text, read_clipboard_paths};
pub use elevation::{ElevationError, is_elevated, run_elevated};
pub use notify::notify_item_changed;
