//! The app's settings, kept in `settings.json`.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::files::{read_json, write_json};
use crate::applying::IconTarget;

const FILE_NAME: &str = "settings.json";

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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum AppTheme {
    /// Follows Windows' own app mode.
    #[default]
    System,
    Light,
    Dark,
}

/// How the settings file spells `IconTarget`.
#[derive(Serialize, Deserialize)]
#[serde(remote = "IconTarget")]
enum SavedIconTarget {
    Copy,
    Link,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct AppSettings {
    pub theme: AppTheme,
    #[serde(with = "SavedIconTarget")]
    pub icon_target: IconTarget,
    /// Whether icons shown by shortcuts (.lnk, .url) inside a folder are listed and predicted.
    pub include_shortcuts: bool,
    pub libraries: Vec<PathBuf>,
    /// The width of My Icons' list of saved icons, in effective pixels, like the other widths.
    pub my_icons_list_width: f64,
    /// The width of the picker beside the rows of Batch.
    pub picker_panel_width: f64,
    /// The width of the column beside the picker of Single.
    pub single_mode_column_width: f64,
    /// The app folder that was given the app's icon, so it happens once per location.
    pub app_folder_icon_path: Option<PathBuf>,
    /// The last colors used on built icons (#RRGGBB), newest first.
    pub recent_colors: Vec<String>,
    pub window_placement: Option<WindowPlacement>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: AppTheme::System,
            icon_target: IconTarget::Copy,
            include_shortcuts: true,
            libraries: Vec::new(),
            my_icons_list_width: 360.0,
            picker_panel_width: 440.0,
            single_mode_column_width: 340.0,
            app_folder_icon_path: None,
            recent_colors: Vec::new(),
            window_placement: None,
        }
    }
}

/// The settings as they are, and the file they are saved in.
#[derive(Debug)]
pub struct SettingsStore {
    path: PathBuf,
    current: AppSettings,
}

impl SettingsStore {
    /// The settings saved in a data folder, or the defaults when there are none. A damaged file is kept aside as `.bak` and
    /// the defaults are used.
    pub fn load(data_folder: &Path) -> io::Result<Self> {
        let path = data_folder.join(FILE_NAME);
        let current = match read_json(&path) {
            Ok(settings) => settings,
            Err(error) if error.kind() == io::ErrorKind::NotFound => AppSettings::default(),
            Err(error) if error.kind() == io::ErrorKind::InvalidData => {
                fs::copy(&path, data_folder.join(format!("{FILE_NAME}.bak")))?;
                AppSettings::default()
            }
            Err(error) => return Err(error),
        };
        Ok(Self { path, current })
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
