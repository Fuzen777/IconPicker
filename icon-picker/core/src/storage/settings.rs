//! The app's settings, kept in `settings.json`.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::files::{read_json, write_json};
use crate::applying::IconTarget;
use crate::batch::RowFilters;
use crate::builder::IconStyle;
use crate::search::sort_key;

const FILE_NAME: &str = "settings.json";

/// The last version that didn't save which one it was.
const LAST_UNNAMED_VERSION: &str = "0.4.0";

/// Where and how big the window was, in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct WindowPlacement {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub is_maximized: bool,
}

/// How much of a window has to be on a screen, across and down, to be found and dragged back.
const VISIBLE_PART: i64 = 48;

impl WindowPlacement {
    /// Whether the window would be on one of the screens, given as x, y, width and height: one unplugged since would leave it
    /// out of sight.
    pub fn is_on_screen(&self, screens: &[(i32, i32, u32, u32)]) -> bool {
        let overlap = |start: i32, length: i64, other_start: i32, other_length: u32| {
            let end =
                (i64::from(start) + length).min(i64::from(other_start) + i64::from(other_length));
            end - i64::from(start.max(other_start))
        };
        screens.iter().any(|&(x, y, width, height)| {
            overlap(self.x, self.width.into(), x, width) >= VISIBLE_PART
                && overlap(self.y, self.height.into(), y, height) >= VISIBLE_PART
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum AppTheme {
    /// Follows Windows' own app mode.
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum UpdateMode {
    Manual,
    #[default]
    Notify,
    Download,
    Auto,
}

/// How the settings file spells `IconTarget`.
#[derive(Serialize, Deserialize)]
#[serde(remote = "IconTarget")]
enum SavedIconTarget {
    Copy,
    Link,
}

/// How the settings file spells `RowFilters`.
#[derive(Serialize, Deserialize)]
#[serde(remote = "RowFilters", rename_all = "PascalCase")]
struct SavedRowFilters {
    #[serde(default = "is_listed")]
    already_set: bool,
    #[serde(default = "is_listed")]
    only_pictures: bool,
    #[serde(default = "is_listed")]
    no_match: bool,
}

/// A kind of folder the file doesn't mention is listed.
fn is_listed() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct AppSettings {
    pub theme: AppTheme,
    #[serde(with = "SavedIconTarget")]
    pub icon_target: IconTarget,
    /// Whether icons shown by shortcuts (.lnk, .url) inside a folder are listed and predicted.
    pub include_shortcuts: bool,
    /// Which kinds of folders Batch lists, in every folder.
    #[serde(with = "SavedRowFilters")]
    pub batch_filters: RowFilters,
    pub libraries: Vec<PathBuf>,
    /// The width of My Icons' list of saved icons, in effective pixels, like the other widths.
    pub my_icons_list_width: f64,
    /// The width of the picker beside the rows of Batch.
    pub picker_panel_width: f64,
    /// The width of the column beside the picker of Single.
    pub single_mode_column_width: f64,
    /// The app folder that was given the app's icon, so it happens once per location.
    pub app_folder_icon_path: Option<PathBuf>,
    /// The file types ticked to open with this app, by extension.
    pub file_types: Vec<String>,
    /// The look new icons start with in the builder, once one was chosen.
    pub default_icon_style: Option<IconStyle>,
    /// The last colors used on built icons (#RRGGBB), newest first.
    pub recent_colors: Vec<String>,
    pub window_placement: Option<WindowPlacement>,
    /// The version whose changes were last seen in What's New. The WinUI app doesn't know it, and drops it.
    pub last_seen_version: Option<String>,
    /// Whether What's New opens by itself after an update.
    pub shows_whats_new: bool,
    /// Preferred in-app updater automation level.
    pub update_mode: UpdateMode,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: AppTheme::System,
            icon_target: IconTarget::Copy,
            include_shortcuts: true,
            batch_filters: RowFilters::default(),
            libraries: Vec::new(),
            my_icons_list_width: 360.0,
            picker_panel_width: 440.0,
            single_mode_column_width: 340.0,
            app_folder_icon_path: None,
            file_types: Vec::new(),
            default_icon_style: None,
            recent_colors: Vec::new(),
            window_placement: None,
            last_seen_version: None,
            shows_whats_new: true,
            update_mode: UpdateMode::Notify,
        }
    }
}

/// The settings as they are, and the file they are saved in.
#[derive(Debug)]
pub struct SettingsStore {
    path: PathBuf,
    current: AppSettings,
    /// There were no settings yet, so the app was never used here.
    is_new: bool,
}

impl SettingsStore {
    /// The settings saved in a data folder, or the defaults when there are none. A damaged file is kept aside as `.bak` and
    /// the defaults are used.
    pub fn load(data_folder: &Path) -> io::Result<Self> {
        let path = data_folder.join(FILE_NAME);
        let mut is_new = false;
        let current = match read_json(&path) {
            Ok(settings) => settings,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                is_new = true;
                AppSettings::default()
            }
            Err(error) if error.kind() == io::ErrorKind::InvalidData => {
                fs::copy(&path, data_folder.join(format!("{FILE_NAME}.bak")))?;
                AppSettings::default()
            }
            Err(error) => return Err(error),
        };
        Ok(Self {
            path,
            current,
            is_new,
        })
    }

    pub fn current(&self) -> &AppSettings {
        &self.current
    }

    /// Makes a change and saves it. The change stays for this run even when it can't be saved.
    pub fn update(&mut self, change: impl FnOnce(&mut AppSettings)) -> io::Result<()> {
        change(&mut self.current);
        if let Some(folder) = self.path.parent() {
            fs::create_dir_all(folder)?;
        }
        write_json(&self.path, &self.current)
    }

    /// Has the first run count its own version as seen, since there is nothing it updated from. To be called before any change:
    /// settings saved without a version look like those of an older app.
    pub fn note_first_run(&mut self, own_version: &str) {
        if self.is_new {
            // Saved with the next change: starting alone leaves no file.
            self.current.last_seen_version = Some(own_version.to_owned());
        }
    }

    /// The version updated from, while its successor's changes haven't been seen. None the first time the app runs.
    pub fn version_updated_from(&self, own_version: &str) -> Option<String> {
        let last = self.current.last_seen_version.as_deref();
        let last = last.unwrap_or(LAST_UNNAMED_VERSION);
        (last != own_version).then(|| last.to_owned())
    }

    /// The libraries by path, in the order they are listed.
    pub fn sorted_libraries(&self) -> Vec<PathBuf> {
        let mut libraries = self.current.libraries.clone();
        libraries.sort_by_cached_key(|library| sort_key(&library.to_string_lossy()));
        libraries
    }

    pub fn is_library(&self, folder: &Path) -> bool {
        let mut libraries = self.current.libraries.iter();
        libraries.any(|library| is_same_folder(library, folder))
    }

    pub fn add_library(&mut self, folder: &Path) -> io::Result<()> {
        if self.is_library(folder) {
            return Ok(());
        }
        // Rebuilt from its parts, which leaves out a separator at the end.
        let folder = folder.components().collect();
        self.update(|settings| settings.libraries.push(folder))
    }

    pub fn remove_library(&mut self, folder: &Path) -> io::Result<()> {
        self.update(|settings| {
            settings
                .libraries
                .retain(|library| !is_same_folder(library, folder));
        })
    }
}

fn is_same_folder(first: &Path, second: &Path) -> bool {
    let name = |folder: &Path| {
        let folder: PathBuf = folder.components().collect();
        folder.to_string_lossy().to_lowercase()
    };
    name(first) == name(second)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_updated_from_is_known_until_its_changes_are_seen() {
        let folder = tempfile::tempdir().unwrap();
        let load = || SettingsStore::load(folder.path()).unwrap();
        // The first run ever has nothing to tell.
        let mut settings = load();
        settings.note_first_run("0.5.0");
        assert_eq!(settings.version_updated_from("0.5.0"), None);
        settings.update(|_| {}).unwrap();
        assert_eq!(load().version_updated_from("0.5.0"), None);

        let mut settings = load();
        settings.note_first_run("0.6.0");
        let previous = Some("0.5.0".to_owned());
        assert_eq!(settings.version_updated_from("0.6.0"), previous);
        settings.update(|_| {}).unwrap();
        assert_eq!(load().version_updated_from("0.6.0"), previous);
        settings
            .update(|settings| settings.last_seen_version = Some("0.6.0".to_owned()))
            .unwrap();
        assert_eq!(load().version_updated_from("0.6.0"), None);

        // The WinUI app's settings say no version.
        fs::write(folder.path().join(FILE_NAME), "{}").unwrap();
        let previous = load().version_updated_from("0.6.0");
        assert_eq!(previous.as_deref(), Some("0.4.0"));
    }

    #[test]
    fn window_on_an_unplugged_screen_is_noticed() {
        let screens = [(0, 0, 3840, 2160), (3840, 200, 1920, 1080)];
        let at = |x, y| WindowPlacement {
            x,
            y,
            width: 1680,
            height: 1170,
            is_maximized: false,
        };
        // On either screen, across both, and partly past an edge.
        for (x, y) in [(1080, 459), (4000, 300), (3000, 300), (-1500, 1900)] {
            assert!(at(x, y).is_on_screen(&screens), "{x}, {y}");
        }
        // Elsewhere, or with only a sliver showing.
        for (x, y) in [(-4000, 300), (6000, 300), (-1670, 300), (100, 2150)] {
            assert!(!at(x, y).is_on_screen(&screens), "{x}, {y}");
        }
        assert!(!at(0, 0).is_on_screen(&[]));
    }
}
