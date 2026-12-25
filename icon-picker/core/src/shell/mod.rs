//! What the app asks of Explorer and Windows' shell.

mod clipboard;
mod elevation;
mod notify;
mod shortcut;

pub use clipboard::{ClipboardPaths, parse_path_text, read_clipboard_paths};
pub use elevation::{ElevationError, is_elevated, run_elevated};
pub use notify::{notify_icons_changed, notify_item_changed};
pub use shortcut::{
    ShortcutIcon, is_shortcut, read_folder_target, read_own_icon, read_shortcut_icon,
};
pub(crate) use shortcut::{remove_folder_icon, show_folder_icon};
