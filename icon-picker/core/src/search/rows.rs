//! The mode a folder opens in, and the folders batch mode works on.

use std::path::{Path, PathBuf};

use super::apps::{find_app_folders, is_app_folder};
use super::collation::sort_key;
use super::listing::{FolderEntry, FolderListing, folder_name};
use super::names::split_file_name;
use super::rules::{folders_to_search, is_drive_root};
use crate::progress::{Cancelled, TaskProgress};
use crate::shell::read_folder_target;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FolderMode {
    /// Pick an icon for the folder itself.
    Single,
    /// Pick an icon for each of its subfolders.
    Batch {
        /// Look for app folders at any depth instead of taking the direct subfolders.
        is_deep: bool,
    },
}

/// The mode a folder opens in.
pub fn detect_mode(folder: &Path) -> FolderMode {
    // A drive itself can't take a folder icon, and its games sit deeper than its direct folders.
    if is_drive_root(folder) {
        FolderMode::Batch { is_deep: true }
    } else if is_app_folder(folder) {
        FolderMode::Single
    } else {
        FolderMode::Batch { is_deep: false }
    }
}

/// A folder that gets a row in batch mode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchRow {
    /// The folder to give an icon.
    pub folder: PathBuf,
    /// The names an icon file named like the folder may carry: its own, plus its app folder's or outer folder's in the deep
    /// search.
    pub search_names: Vec<String>,
    /// For a shortcut to a folder, the shortcut, which shows the icon too. `folder` is then the folder it opens.
    pub shortcut: Option<PathBuf>,
}

impl BatchRow {
    /// The shortcut's name, without its extension, or the folder's.
    pub fn name(&self) -> String {
        match &self.shortcut {
            Some(shortcut) => split_file_name(shortcut).0,
            None => folder_name(&self.folder),
        }
    }
}

/// One row per direct subfolder worth searching (Games → Game 1, Game 2…), and per shortcut to a folder (Games → Steam.lnk,
/// searched in the folder it opens), sorted by name. Hidden folders and shortcuts get none.
pub fn direct_rows(folder: &Path) -> Vec<BatchRow> {
    let listing = FolderListing::read(folder);
    let subfolders = folders_to_search(folder, listing.folders)
        .into_iter()
        .filter(|subfolder| !subfolder.is_hidden())
        .map(|subfolder| BatchRow {
            folder: subfolder.path,
            search_names: vec![subfolder.name],
            shortcut: None,
        });
    let shortcuts = listing.files.into_iter().filter_map(shortcut_row);
    let mut rows: Vec<_> = subfolders.chain(shortcuts).collect();
    rows.sort_by_cached_key(|row| sort_key(&row.name()));
    rows
}

fn shortcut_row(file: FolderEntry) -> Option<BatchRow> {
    if file.is_hidden() || file.is_cloud_placeholder() {
        return None;
    }
    let folder = read_folder_target(&file.path)?;
    let (shortcut_name, target_name) = (split_file_name(&file.path).0, folder_name(&folder));
    let is_same = shortcut_name.to_lowercase() == target_name.to_lowercase();
    let mut search_names = vec![shortcut_name];
    search_names.extend((!is_same).then_some(target_name));
    Some(BatchRow {
        folder,
        search_names,
        shortcut: Some(file.path),
    })
}

/// One row per app folder at any depth, plus a row for each outer folder whose only app it is. The search walks through
/// hidden folders, since apps can sit under them (`AppData\Local\Programs`), but they get no row themselves.
pub fn deep_rows(folder: &Path, progress: &TaskProgress) -> Result<Vec<BatchRow>, Cancelled> {
    let row = |folder: PathBuf, search_names| BatchRow {
        folder,
        search_names,
        shortcut: None,
    };
    let mut rows = Vec::new();
    for app in find_app_folders(folder, progress)? {
        let name = folder_name(&app.folder);
        if let Some(outer_folder) = app.outer_folder {
            let outer_name = folder_name(&outer_folder);
            rows.push(row(outer_folder, vec![outer_name.clone(), name.clone()]));
            rows.push(row(app.folder, vec![name, outer_name]));
        } else {
            rows.push(row(app.folder, vec![name]));
        }
    }
    rows.retain(|row| !FolderEntry::read(row.folder.clone()).is_ok_and(|entry| entry.is_hidden()));
    // Puts each outer folder right above its app folder.
    rows.sort_by_cached_key(|row| sort_key(&row.folder.to_string_lossy()));
    Ok(rows)
}
