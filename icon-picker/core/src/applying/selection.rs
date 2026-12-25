//! Paths handed to the app by a drop or a paste.

use std::path::{Path, PathBuf};

use serde::Serialize;
use ts_rs::TS;

use crate::icons::IconSourceKind;
use crate::shell::{is_shortcut, read_folder_target};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct IconFileSelection {
    /// The first folder, or shortcut to one; it opens when nothing takes the icon files.
    pub folder: Option<PathBuf>,
    /// Files an icon can come from, and shortcuts that aren't to a folder (their icon is used), in order.
    pub icon_files: Vec<PathBuf>,
}

impl IconFileSelection {
    /// Sorts paths into a folder and icon files; anything else (missing files, other kinds) is left out.
    pub fn from_paths(paths: Vec<PathBuf>) -> Self {
        let mut selection = Self::default();
        for path in paths {
            if path.is_dir() || read_folder_target(&path).is_some() {
                selection.folder.get_or_insert(path);
            } else if is_icon_file(&path) {
                selection.icon_files.push(path);
            }
        }
        selection
    }
}

fn is_icon_file(path: &Path) -> bool {
    path.is_file() && (IconSourceKind::of_file(path).is_some() || is_shortcut(path))
}
