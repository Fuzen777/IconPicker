//! Paths handed to the app by a drop or a paste.

use std::path::PathBuf;

use serde::Serialize;
use ts_rs::TS;

use crate::icons::IconSourceKind;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct IconFileSelection {
    /// The first folder; it opens when nothing takes the icon files.
    pub folder: Option<PathBuf>,
    /// Files an icon can come from, in order.
    pub icon_files: Vec<PathBuf>,
}

impl IconFileSelection {
    /// Sorts paths into a folder and icon files; anything else (missing files, other kinds) is left out.
    pub fn from_paths(paths: Vec<PathBuf>) -> Self {
        let folder = paths.iter().find(|path| path.is_dir()).cloned();
        let icon_files = paths
            .into_iter()
            .filter(|path| path.is_file() && IconSourceKind::of_file(path).is_some())
            .collect();
        Self { folder, icon_files }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_are_sorted_into_a_folder_and_icon_files() {
        let folder = tempfile::tempdir().unwrap();
        let file = |name: &str| {
            let path = folder.path().join(name);
            std::fs::write(&path, "x").unwrap();
            path
        };
        let (icon, picture, text) = (file("a.ICO"), file("b.png"), file("c.txt"));
        let missing = folder.path().join("gone.svg");

        let selection = IconFileSelection::from_paths(vec![
            icon.clone(),
            text,
            missing,
            folder.path().to_path_buf(),
            picture.clone(),
        ]);

        assert_eq!(selection.folder.as_deref(), Some(folder.path()));
        assert_eq!(selection.icon_files, [icon, picture]);
    }
}
