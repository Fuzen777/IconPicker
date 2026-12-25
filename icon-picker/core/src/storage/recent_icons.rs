//! The last icons applied by hand: each one's finished .ico, named after its hash, and `recent.json` listing them, most recent
//! first. The copies stay usable after their source moves or goes.

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::files::{read_json_list, write_json, write_replacing};
use super::timestamp::Timestamp;

pub const RECENT_ICON_CAPACITY: usize = 10;

const INDEX_FILE_NAME: &str = "recent.json";
const ID_LENGTH: usize = 16;

/// An icon applied to a folder lately, kept as the finished .ico the folder got.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct RecentIcon {
    /// The hash of its .ico, which also names its file: the same icon reached from two files is kept once.
    pub id: String,
    /// What its tile was called when it was applied: the file's name, a shortcut's, or a built icon's own name.
    pub name: String,
    /// The file it was taken from (the shortcut, for an icon a shortcut showed), or none for an icon built in the app.
    pub source_path: Option<PathBuf>,
    /// When it was last applied.
    #[serde(default)]
    pub last_used: Timestamp,
}

impl RecentIcon {
    pub fn is_built(&self) -> bool {
        self.source_path.is_none()
    }
}

/// A file dropped from the list stays until `delete_unlisted` runs at startup, so an icon already picked can still be applied.
#[derive(Debug)]
pub struct RecentIconStore {
    folder: PathBuf,
    /// Held while the list changes.
    writing: Mutex<()>,
}

impl RecentIconStore {
    pub fn new(data_folder: &Path) -> Self {
        Self {
            folder: data_folder.join("Recent icons"),
            writing: Mutex::new(()),
        }
    }

    pub fn icon_path(&self, id: &str) -> PathBuf {
        self.folder.join(format!("{id}.ico"))
    }

    /// The recent icons, most recent first, leaving out any whose file is gone.
    pub fn list(&self) -> Vec<RecentIcon> {
        let mut index = self.read_index();
        index.retain(|icon| self.icon_path(&icon.id).is_file());
        index
    }

    /// Keeps a finished .ico as the most recent icon, moving it to the top when it is already listed, and drops the oldest past
    /// the capacity. A recent icon applied again passes the name and source it already has.
    pub fn add(
        &self,
        icon_file: &[u8],
        name: &str,
        source_path: Option<&Path>,
    ) -> io::Result<RecentIcon> {
        let hash = format!("{:x}", Sha256::digest(icon_file));
        let icon = RecentIcon {
            id: hash[..ID_LENGTH].to_owned(),
            name: name.to_owned(),
            source_path: source_path.map(Path::to_path_buf),
            last_used: Timestamp::now(),
        };
        let _writing = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        fs::create_dir_all(&self.folder)?;
        let path = self.icon_path(&icon.id);
        if !path.is_file() {
            write_replacing(&path, icon_file)?;
        }
        let mut index = self.read_index();
        index.retain(|other| other.id != icon.id);
        index.insert(0, icon.clone());
        index.truncate(RECENT_ICON_CAPACITY);
        write_json(&self.index_path(), &index)?;
        Ok(icon)
    }

    /// Takes the icon off the list. Its file stays until the next start, in case it is picked somewhere.
    pub fn remove(&self, id: &str) -> io::Result<()> {
        let _writing = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        let mut index = self.read_index();
        let count = index.len();
        index.retain(|icon| icon.id != id);
        if index.len() < count {
            write_json(&self.index_path(), &index)?;
        }
        Ok(())
    }

    /// Deletes the files the list no longer names. Run at startup, before any of them can be picked.
    pub fn delete_unlisted(&self) {
        let Ok(entries) = fs::read_dir(&self.folder) else {
            return;
        };
        let mut listed: HashSet<String> = self
            .read_index()
            .into_iter()
            .map(|icon| icon.id + ".ico")
            .collect();
        listed.insert(INDEX_FILE_NAME.to_owned());
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_lowercase();
            if !listed.contains(&name) && entry.path().is_file() {
                // One still open somewhere goes next time.
                let _ = fs::remove_file(entry.path());
            }
        }
    }

    fn index_path(&self) -> PathBuf {
        self.folder.join(INDEX_FILE_NAME)
    }

    /// The list as saved, without entries that don't name a file of their own.
    fn read_index(&self) -> Vec<RecentIcon> {
        let mut index: Vec<RecentIcon> = read_json_list(&self.index_path());
        index.retain(|icon| is_valid_id(&icon.id) && !icon.name.trim().is_empty());
        index
    }
}

fn is_valid_id(id: &str) -> bool {
    id.len() == ID_LENGTH
        && id
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}
