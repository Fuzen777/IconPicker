//! What the app asks of Explorer and Windows' shell.

mod clipboard;
mod elevation;
mod explorer;
mod message_box;
mod notify;
mod shortcut;

pub use clipboard::{
    ClipboardPaths, copy_picture_and_file, copy_text, parse_path_text, read_clipboard_paths,
};
pub use elevation::{ElevationError, is_elevated, run_elevated};
pub use explorer::{open_folder, restart_explorer};
pub use message_box::show_error_box;
pub use notify::{notify_icons_changed, notify_item_changed, refresh_exe_icon};
pub use shortcut::{
    ShortcutIcon, is_shortcut, read_folder_target, read_own_icon, read_shortcut_icon,
};
pub(crate) use shortcut::{remove_folder_icon, show_folder_icon};
