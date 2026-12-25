//! A folder's custom icon: `desktop.ini`, the copied `folder-icon.ico`, and what Explorer makes of them.

mod desktop_ini;
mod files;
mod icon_state;
mod icon_writer;

pub use desktop_ini::{DesktopIni, IconSetting, TextEncoding};
pub(crate) use files::expand_environment_variables;
pub use icon_state::{FolderIconKind, FolderIconState};
pub use icon_writer::{COPIED_ICON_SETTING, ICON_FILE_NAME, IconWritePlan, remove_icon, set_icon};
