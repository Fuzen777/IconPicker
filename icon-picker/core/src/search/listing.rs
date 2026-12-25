//! What a folder holds, read in one pass with everything the search needs to know about each entry.

use std::fs;
use std::io;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};

use windows_sys::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_OFFLINE,
    FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS, FILE_ATTRIBUTE_RECALL_ON_OPEN,
    FILE_ATTRIBUTE_REPARSE_POINT, FILE_ATTRIBUTE_SYSTEM,
};

use super::collation::sort_key;

/// A file or folder, with what its parent's listing says about it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct FolderEntry {
    pub path: PathBuf,
    pub name: String,
    pub attributes: u32,
    pub size: u64,
}

impl FolderEntry {
    pub fn read(path: PathBuf) -> io::Result<Self> {
        let metadata = fs::symlink_metadata(&path)?;
        Ok(Self::new(path, &metadata))
    }

    fn new(path: PathBuf, metadata: &fs::Metadata) -> Self {
        Self {
            name: folder_name(&path),
            path,
            attributes: metadata.file_attributes(),
            size: metadata.file_size(),
        }
    }

    pub fn is_hidden(&self) -> bool {
        self.attributes & FILE_ATTRIBUTE_HIDDEN != 0
    }

    /// Windows' own: `desktop.ini`, the folder's `folder-icon.ico`, `$Recycle.Bin`.
    pub fn is_hidden_system(&self) -> bool {
        self.is_hidden() && self.attributes & FILE_ATTRIBUTE_SYSTEM != 0
    }

    /// A link or junction, which can point back up the tree.
    pub fn is_link(&self) -> bool {
        self.attributes & FILE_ATTRIBUTE_REPARSE_POINT != 0
    }

    /// A cloud file (Google Drive, OneDrive) that isn't on this PC. Reading it would start a download.
    pub fn is_cloud_placeholder(&self) -> bool {
        let not_here = FILE_ATTRIBUTE_OFFLINE
            | FILE_ATTRIBUTE_RECALL_ON_OPEN
            | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS;
        self.attributes & not_here != 0
    }
}

/// The path's last part, or the whole path for a drive.
pub(super) fn folder_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

#[derive(Debug, Default)]
pub(super) struct FolderListing {
    /// In the order Windows lists them.
    pub files: Vec<FolderEntry>,
    /// Sorted by name.
    pub folders: Vec<FolderEntry>,
}

impl FolderListing {
    /// Empty for a folder that can't be listed: it is simply not searched.
    pub fn read(folder: &Path) -> Self {
        let entries = || -> io::Result<Vec<FolderEntry>> {
            fs::read_dir(folder)?
                .map(|entry| {
                    let entry = entry?;
                    Ok(FolderEntry::new(entry.path(), &entry.metadata()?))
                })
                .collect()
        };
        // By attribute: a junction is a folder too, though Rust's file type calls it a link.
        let (mut folders, files): (Vec<_>, Vec<_>) = entries()
            .unwrap_or_default()
            .into_iter()
            .partition(|entry| entry.attributes & FILE_ATTRIBUTE_DIRECTORY != 0);
        folders.sort_by_cached_key(|folder| sort_key(&folder.name));
        Self { files, folders }
    }

    /// A git repository. The .exe files deep in a code project are build outputs.
    pub fn is_repository(&self) -> bool {
        let mut entries = self.folders.iter().chain(&self.files);
        entries.any(|entry| entry.name.eq_ignore_ascii_case(".git"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cloud_placeholders_are_files_that_arent_on_this_pc() {
        let is_placeholder = |attributes| {
            let entry = FolderEntry {
                path: "a.png".into(),
                name: "a.png".into(),
                attributes,
                size: 0,
            };
            entry.is_cloud_placeholder()
        };

        assert!(!is_placeholder(0x20));
        assert!(is_placeholder(0x1000));
        assert!(is_placeholder(0x20 | 0x0040_0000));
        assert!(is_placeholder(0x0004_0000));
    }
}
