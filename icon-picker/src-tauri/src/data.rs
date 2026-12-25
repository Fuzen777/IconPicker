//! The app's data while it runs: where it is, the settings and the error log.

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::SystemTime;

use icon_picker_core::builder::{BuiltInLibrary, MyIconsStore, SavedIcon};
use icon_picker_core::icons::{IconSource, IconSourceKind};
use icon_picker_core::launch::DataMoveRequest;
use icon_picker_core::patching::{PatchedApp, PatchedAppStore};
use icon_picker_core::picker::next_id;
use icon_picker_core::storage::{
    BuiltIconCache, DataLocation, DataMoveError, ErrorLog, JOBS_FOLDER_NAME, RecentIconStore,
    SettingsStore, WEB_VIEW_FOLDER_NAME,
};
use serde::Serialize;
use ts_rs::TS;

/// Microsoft's Fluent icons, which the app holds in itself.
static BUILT_IN_ICONS: &[u8] = include_bytes!("../../../src/IconPicker.App/Assets/FluentIcons.zip");

/// What the page knows the pictures of a list by.
#[derive(Default)]
struct PictureIds(Mutex<HashMap<String, (u64, Option<SystemTime>)>>);

impl PictureIds {
    fn lock(&self) -> MutexGuard<'_, HashMap<String, (u64, Option<SystemTime>)>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The ID of an entry's picture: another one once the file it shows was written again, since the web view keeps those it
    /// drew.
    fn of(&self, entry: &str, file: &Path) -> u64 {
        let written = file.metadata().and_then(|file| file.modified()).ok();
        let mut pictures = self.lock();
        match pictures.get(entry) {
            Some((picture, own)) if *own == written => *picture,
            _ => {
                let picture = next_id();
                pictures.insert(entry.to_owned(), (picture, written));
                picture
            }
        }
    }

    /// The entry a picture shows.
    fn entry(&self, picture: u64) -> Option<String> {
        let pictures = self.lock();
        let (entry, _) = pictures.iter().find(|(_, (own, _))| *own == picture)?;
        Some(entry.clone())
    }
}

/// The saved icons, and what the page knows their pictures by.
pub struct MyIcons {
    store: Mutex<MyIconsStore>,
    /// By the icon's ID.
    pictures: PictureIds,
}

impl MyIcons {
    pub fn store(&self) -> MutexGuard<'_, MyIconsStore> {
        // Each change is made on disk, so a panic elsewhere spoils nothing here.
        self.store.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The ID of an icon's picture.
    pub fn picture_of(&self, icon: &SavedIcon) -> u64 {
        self.pictures.of(&icon.id, &icon.preview_path())
    }

    /// The saved icon a picture shows.
    pub fn with_picture(&self, picture: u64) -> Option<SavedIcon> {
        self.store().find(&self.pictures.entry(picture)?)
    }
}

/// The exes whose own icon was changed, and what the page knows their pictures by.
pub struct PatchedApps {
    pub store: PatchedAppStore,
    /// By the app's ID.
    pictures: PictureIds,
    changing: Mutex<()>,
}

impl PatchedApps {
    /// Held while an exe is changed or forgotten, so what is saved for it stays that of one change.
    pub fn start_change(&self) -> MutexGuard<'_, ()> {
        self.changing.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The ID of an app's picture.
    pub fn picture_of(&self, app: &PatchedApp) -> u64 {
        self.pictures.of(&app.id, &self.shown_icon(app).path)
    }

    /// The icon a picture shows.
    pub fn with_picture(&self, picture: u64) -> Option<IconSource> {
        let app = self.store.with_id(&self.pictures.entry(picture)?)?;
        Some(self.shown_icon(&app))
    }

    /// The exe's icon as it is now, or the original saved for it once the exe is gone.
    fn shown_icon(&self, app: &PatchedApp) -> IconSource {
        if app.exe_path.is_file() {
            IconSource::new(app.exe_path.clone(), IconSourceKind::Module)
        } else {
            IconSource::new(self.store.original_icon_path(app), IconSourceKind::IconFile)
        }
    }
}

pub struct AppData {
    pub location: DataLocation,
    pub log: ErrorLog,
    pub recent_icons: RecentIconStore,
    pub my_icons: MyIcons,
    pub patched_apps: PatchedApps,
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
                pictures: PictureIds::default(),
            },
            patched_apps: PatchedApps {
                store: PatchedAppStore::new(&folder),
                pictures: PictureIds::default(),
                changing: Mutex::default(),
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
