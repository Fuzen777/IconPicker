//! The app's data folder: `%LocalAppData%\Icon Picker`, or a `Data` folder next to the app when it is portable. Its files keep
//! the WinUI app's formats exactly, so the data of 0.4.0 and earlier opens as it is.

mod built_icons;
mod error_log;
mod files;
mod location;
mod mover;
mod recent_icons;
mod settings;
mod timestamp;

pub use built_icons::BuiltIconCache;
pub use error_log::ErrorLog;
pub(crate) use files::{file_time, new_id, read_json, read_json_list, write_json, write_replacing};
pub use location::{DataLocation, DataMoveError};
pub use mover::{ERROR_LOG_FILE_NAME, JOBS_FOLDER_NAME, WEB_VIEW_FOLDER_NAME, move_data};
pub(crate) use mover::{delete_folder, remove_folder};
pub use recent_icons::{RECENT_ICON_CAPACITY, RecentIcon, RecentIconStore};
pub use settings::{AppSettings, AppTheme, SettingsStore, UpdateMode, WindowPlacement};
pub use timestamp::Timestamp;
