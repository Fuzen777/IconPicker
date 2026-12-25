//! The app's data while it runs: where it is, the settings and the error log.

use std::io;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};

use icon_picker_core::launch::DataMoveRequest;
use icon_picker_core::storage::{
    DataLocation, DataMoveError, ErrorLog, JOBS_FOLDER_NAME, RecentIconStore, SettingsStore,
    WEB_VIEW_FOLDER_NAME,
};
use serde::Serialize;
use ts_rs::TS;

pub struct AppData {
    pub location: DataLocation,
    pub log: ErrorLog,
    pub recent_icons: RecentIconStore,
    settings: Mutex<SettingsStore>,
}

impl AppData {
    pub fn open(location: DataLocation) -> io::Result<Self> {
        let folder = location.folder();
        let recent_icons = RecentIconStore::new(&folder);
        // Now, while none of them can be picked yet.
        recent_icons.delete_unlisted();
        Ok(Self {
            recent_icons,
            log: ErrorLog::new(&folder),
            settings: Mutex::new(SettingsStore::load(&folder)?),
            location,
        })
    }

    pub fn settings(&self) -> MutexGuard<'_, SettingsStore> {
        // A change is made whole before it is saved, so a panic elsewhere doesn't spoil the settings.
        self.settings.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn jobs_folder(&self) -> PathBuf {
        self.location.folder().join(JOBS_FOLDER_NAME)
    }

    pub fn web_view_folder(&self) -> PathBuf {
        self.location.folder().join(WEB_VIEW_FOLDER_NAME)
    }
}

/// How the restart that moves the data went.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase", tag = "result")]
#[ts(export)]
pub enum DataMoveReport {
    Moved,
    /// The previous window never closed.
    TimedOut,
    Failed {
        /// Windows' own message.
        message: String,
    },
}

/// Moves the data for the restart that asked for it, before anything reads it, and finds where it is now.
pub fn move_for_restart(
    location: DataLocation,
    request: DataMoveRequest,
) -> io::Result<(DataLocation, DataMoveReport)> {
    let result = location.move_for_restart(request);
    let location = DataLocation::of_this_app()?;
    let report = match result {
        Ok(()) => DataMoveReport::Moved,
        Err(error) => {
            ErrorLog::new(&location.folder()).write(&format!("The data wasn't moved: {error}"));
            match error {
                DataMoveError::PreviousCopyStillOpen => DataMoveReport::TimedOut,
                DataMoveError::Io(error) => DataMoveReport::Failed {
                    message: error.to_string(),
                },
            }
        }
    };
    Ok((location, report))
}
