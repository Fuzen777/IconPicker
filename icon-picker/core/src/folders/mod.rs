//! A folder's custom icon: `desktop.ini`, the copied `folder-icon.ico`, and what Explorer makes of them.

mod desktop_ini;
mod files;
mod icon_state;
mod icon_writer;

pub(crate) use desktop_ini::decode_text;
pub use desktop_ini::{DesktopIni, IconSetting, TextEncoding};
pub(crate) use files::{
    delete_hidden_file, expand_environment_variables, full_path_from, path_inside_folder,
};
pub use icon_state::{FolderIconKind, FolderIconState};
pub use icon_writer::{COPIED_ICON_SETTING, ICON_FILE_NAME, IconWritePlan, remove_icon, set_icon};
