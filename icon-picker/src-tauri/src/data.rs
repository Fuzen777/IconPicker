//! The app's data while it runs: where it is, the settings and the error log.

use std::collections::HashMap;
use std::io;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::SystemTime;

use icon_picker_core::builder::{BuiltInLibrary, MyIconsStore, SavedIcon};
use icon_picker_core::launch::DataMoveRequest;
use icon_picker_core::picker::next_id;
use icon_picker_core::storage::{
    BuiltIconCache, DataLocation, DataMoveError, ErrorLog, JOBS_FOLDER_NAME, RecentIconStore,
    SettingsStore, WEB_VIEW_FOLDER_NAME,
};
use serde::Serialize;
use ts_rs::TS;

/// Microsoft's Fluent icons, which the app holds in itself.
static BUILT_IN_ICONS: &[u8] = include_bytes!("../../../src/IconPicker.App/Assets/FluentIcons.zip");

/// The saved icons, and what the page knows their pictures by.
pub struct MyIcons {
    store: Mutex<MyIconsStore>,
    /// By the icon's ID: the picture's own ID, and when the file it shows was written.
    pictures: Mutex<HashMap<String, (u64, Option<SystemTime>)>>,
}

impl MyIcons {
    pub fn store(&self) -> MutexGuard<'_, MyIconsStore> {
        // Each change is made on disk, so a panic elsewhere spoils nothing here.
        self.store.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn pictures(&self) -> MutexGuard<'_, HashMap<String, (u64, Option<SystemTime>)>> {
        self.pictures.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The ID of an icon's picture: another one once the icon was saved again, since the web view keeps those it drew.
    pub fn picture_of(&self, icon: &SavedIcon) -> u64 {
        let preview = icon.preview_path().metadata();
        let written = preview.and_then(|preview| preview.modified()).ok();
        let mut pictures = self.pictures();
        match pictures.get(&icon.id) {
            Some((picture, own)) if *own == written => *picture,
            _ => {
                let picture = next_id();
                pictures.insert(icon.id.clone(), (picture, written));
                picture
            }
        }
    }

    /// The saved icon a picture shows.
    pub fn with_picture(&self, picture: u64) -> Option<SavedIcon> {
        let pictures = self.pictures();
        let (id, _) = pictures.iter().find(|(_, (own, _))| *own == picture)?;
        let id = id.clone();
        drop(pictures);
        self.store().find(&id)
    }
}

pub struct AppData {
    pub location: DataLocation,
    pub log: ErrorLog,
    pub recent_icons: RecentIconStore,
    pub my_icons: MyIcons,
    pub built_icons: BuiltIconCache,
    pub built_in_icons: BuiltInLibrary,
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
            my_icons: MyIcons {
                store: Mutex::new(MyIconsStore::new(&folder)),
                pictures: Mutex::default(),
            },
            built_icons: BuiltIconCache::new(&folder),
            built_in_icons: BuiltInLibrary::new(BUILT_IN_ICONS),
            log: ErrorLog::new(&folder),
            settings: Mutex::new(SettingsStore::load(&folder)?),
            location,
        })
    }

    pub fn settings(&self) -> MutexGuard<'_, SettingsStore> {
        // A change is made whole before it is saved, so a panic elsewhere doesn't spoil the settings.
        self.settings.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Deletes the built icons nobody waits for any more, and gives each saved icon's folder its own icon in Explorer. It can take
    /// a moment, and nothing depends on it.
    pub fn tidy(&self) {
        self.built_icons.delete_old_icons();
        self.my_icons.store().ensure_own_folder_icons();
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
