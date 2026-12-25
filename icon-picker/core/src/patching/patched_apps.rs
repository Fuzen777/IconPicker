//! The exes the app patched: `patched.json` listing them, and a folder per exe holding its original main icon
//! (`original-icon.json`, and `original.ico` to show it), the icon it was given (`icon.ico`, to apply it again after an update)
//! and, when asked for, a full copy of the original exe (`original.exe`).

use std::cmp::Reverse;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use thiserror::Error;
use ts_rs::TS;

use super::exe_resources::IconResourceBackup;
use super::patcher::{inspect_exe, read_main_icon, write_backup};
use crate::folders::delete_hidden_file;
use crate::storage::{Timestamp, delete_folder, file_time, new_id, read_json_list, write_json};
use crate::win32;

const INDEX_FILE_NAME: &str = "patched.json";
const BACKUP_FILE_NAME: &str = "original-icon.json";
const ORIGINAL_ICON_FILE_NAME: &str = "original.ico";
const ICON_FILE_NAME: &str = "icon.ico";
const PENDING_ICON_FILE_NAME: &str = "icon.pending.ico";
const FULL_COPY_FILE_NAME: &str = "original.exe";
const ID_LENGTH: usize = 12;

/// An exe whose icon the app replaced.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct PatchedApp {
    /// Names its folder of saved files.
    pub id: String,
    pub exe_path: PathBuf,
    /// When it was last patched.
    #[serde(default)]
    pub patched_at: Timestamp,
    /// In bytes.
    #[serde(default)]
    pub original_size: u64,
    /// A full copy of the original exe was kept, so restoring gives back the exact file.
    #[serde(default)]
    pub has_full_copy: bool,
    /// The original exe was signed.
    #[serde(default)]
    pub was_signed: bool,
    /// The exe's size right after the patch, to tell when an update replaced it.
    #[serde(default)]
    pub patched_size: u64,
    /// The exe's last write time right after the patch, for the same.
    #[serde(default)]
    pub patched_write_time: Timestamp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum PatchedAppState {
    /// The exe is as the patch left it.
    Patched,
    /// The exe changed since: usually an update that brought its own icon back.
    Changed,
    /// The exe is gone.
    Missing,
}

impl PatchedApp {
    pub fn state(&self) -> PatchedAppState {
        let Ok(metadata) = fs::metadata(&self.exe_path) else {
            return PatchedAppState::Missing;
        };
        let is_same = metadata.len() == self.patched_size
            && file_time(&self.exe_path).is_ok_and(|written| written == self.patched_write_time);
        if is_same {
            PatchedAppState::Patched
        } else {
            PatchedAppState::Changed
        }
    }
}

/// A patch being made: its saved files are written, and it is recorded once the exe is changed, or dropped if it isn't.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatchDraft {
    pub exe_path: PathBuf,
    /// The new icon, waiting to be applied.
    pub icon_path: PathBuf,
    id: String,
    has_full_copy: bool,
    original_size: u64,
    was_signed: bool,
    /// The original was saved now, rather than kept from an earlier patch.
    is_backup_new: bool,
    /// The exe isn't on the list yet.
    is_first: bool,
}

/// The exe can't be patched, so nothing was saved for it.
#[derive(Debug, Error)]
pub enum PatchPreparationError {
    #[error("the exe has no icon to replace")]
    NoIcon,
    #[error(transparent)]
    Io(#[from] io::Error),
}

#[derive(Debug)]
pub struct PatchedAppStore {
    folder: PathBuf,
    /// Held while the list changes.
    writing: Mutex<()>,
}

impl PatchedAppStore {
    pub fn new(data_folder: &Path) -> Self {
        Self {
            folder: data_folder.join("Patched apps"),
            writing: Mutex::new(()),
        }
    }

    pub fn backup_path(&self, app: &PatchedApp) -> PathBuf {
        self.app_folder(&app.id).join(BACKUP_FILE_NAME)
    }

    pub fn original_icon_path(&self, app: &PatchedApp) -> PathBuf {
        self.app_folder(&app.id).join(ORIGINAL_ICON_FILE_NAME)
    }

    pub fn icon_path(&self, app: &PatchedApp) -> PathBuf {
        self.app_folder(&app.id).join(ICON_FILE_NAME)
    }

    pub fn full_copy_path(&self, app: &PatchedApp) -> PathBuf {
        self.app_folder(&app.id).join(FULL_COPY_FILE_NAME)
    }

    /// The patched exes, most recently patched first.
    pub fn list(&self) -> Vec<PatchedApp> {
        let mut apps = self.read_index();
        apps.sort_by_key(|app| Reverse(app.patched_at));
        apps
    }

    pub fn find(&self, exe: &Path) -> Option<PatchedApp> {
        let lowercase = |path: &Path| path.to_string_lossy().to_lowercase();
        let exe = lowercase(&std::path::absolute(exe).ok()?);
        let mut apps = self.read_index().into_iter();
        apps.find(|app| lowercase(&app.exe_path) == exe)
    }

    pub fn with_id(&self, id: &str) -> Option<PatchedApp> {
        self.read_index().into_iter().find(|app| app.id == id)
    }

    /// Saves what a patch needs before the exe changes: the new icon, and the original main icon (with a full copy of the exe
    /// when asked for). An exe already patched and unchanged keeps the original saved the first time, since its icon now is the
    /// patched one.
    pub fn prepare(
        &self,
        exe: &Path,
        icon_file: &[u8],
        keep_full_copy: bool,
    ) -> Result<PatchDraft, PatchPreparationError> {
        let exe_path = std::path::absolute(exe)?;
        let previous = self.find(&exe_path);
        let id = previous.as_ref().map_or_else(new_id, |app| app.id.clone());
        let folder = self.app_folder(&id);
        let icon_path = folder.join(PENDING_ICON_FILE_NAME);
        let unchanged = previous
            .as_ref()
            .filter(|app| app.state() == PatchedAppState::Patched);
        if let Some(app) = unchanged {
            fs::write(&icon_path, icon_file)?;
            return Ok(PatchDraft {
                exe_path,
                icon_path,
                id,
                has_full_copy: app.has_full_copy,
                original_size: app.original_size,
                was_signed: app.was_signed,
                is_backup_new: false,
                is_first: false,
            });
        }
        let backup = read_main_icon(&exe_path).ok_or(PatchPreparationError::NoIcon)?;
        let inspection = inspect_exe(&exe_path);
        let draft = PatchDraft {
            exe_path,
            icon_path,
            id,
            has_full_copy: keep_full_copy,
            original_size: inspection.size,
            was_signed: inspection.is_signed,
            is_backup_new: true,
            is_first: previous.is_none(),
        };
        if let Err(error) = self.save_original(&draft, icon_file, &backup) {
            // Such as a full disk, which half a copy would keep full.
            let _ = self.discard(&draft);
            return Err(error.into());
        }
        Ok(draft)
    }

    fn save_original(
        &self,
        draft: &PatchDraft,
        icon_file: &[u8],
        backup: &IconResourceBackup,
    ) -> io::Result<()> {
        let folder = self.app_folder(&draft.id);
        fs::create_dir_all(&folder)?;
        fs::write(&draft.icon_path, icon_file)?;
        write_backup(&folder.join(BACKUP_FILE_NAME), backup)?;
        fs::write(folder.join(ORIGINAL_ICON_FILE_NAME), backup.to_icon_file())?;
        // A copy from before an update is of the old version, which restoring must never bring back.
        let full_copy = folder.join(FULL_COPY_FILE_NAME);
        delete_hidden_file(&full_copy)?;
        if draft.has_full_copy {
            fs::copy(&draft.exe_path, &full_copy)?;
            win32::clear_attributes(&full_copy)?;
        }
        Ok(())
    }

    /// Records the patch once the exe has changed.
    pub fn commit(&self, draft: PatchDraft) -> io::Result<PatchedApp> {
        fs::rename(
            &draft.icon_path,
            self.app_folder(&draft.id).join(ICON_FILE_NAME),
        )?;
        let app = PatchedApp {
            patched_at: Timestamp::now(),
            original_size: draft.original_size,
            has_full_copy: draft.has_full_copy,
            was_signed: draft.was_signed,
            patched_size: fs::metadata(&draft.exe_path)?.len(),
            patched_write_time: file_time(&draft.exe_path)?,
            id: draft.id,
            exe_path: draft.exe_path,
        };
        self.update_index(|index| {
            index.retain(|other| other.id != app.id);
            index.push(app.clone());
        })?;
        Ok(app)
    }

    /// Drops a patch that didn't happen. An exe an update replaced stays on the list with the icon it was given, so it can be
    /// tried again; only the full copy of its old version is gone.
    pub fn discard(&self, draft: &PatchDraft) -> io::Result<()> {
        delete_hidden_file(&draft.icon_path)?;
        if draft.is_first {
            return self.forget(&draft.id);
        }
        if !draft.is_backup_new {
            return Ok(());
        }
        delete_hidden_file(&self.app_folder(&draft.id).join(FULL_COPY_FILE_NAME))?;
        self.update_index(|index| {
            if let Some(app) = index.iter_mut().find(|app| app.id == draft.id) {
                app.has_full_copy = false;
            }
        })
    }

    /// Takes an exe off the list and deletes what was saved for it.
    pub fn forget(&self, id: &str) -> io::Result<()> {
        if !is_valid_id(id) {
            return Ok(());
        }
        self.update_index(|index| index.retain(|app| app.id != id))?;
        delete_folder(&self.app_folder(id))
    }

    fn app_folder(&self, id: &str) -> PathBuf {
        self.folder.join(id)
    }

    fn index_path(&self) -> PathBuf {
        self.folder.join(INDEX_FILE_NAME)
    }

    fn update_index(&self, change: impl FnOnce(&mut Vec<PatchedApp>)) -> io::Result<()> {
        let _writing = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        fs::create_dir_all(&self.folder)?;
        let mut index = self.read_index();
        change(&mut index);
        write_json(&self.index_path(), &index)
    }

    /// The list as saved, without entries whose saved original is gone.
    fn read_index(&self) -> Vec<PatchedApp> {
        let mut index: Vec<PatchedApp> = read_json_list(&self.index_path());
        index.retain(|app| {
            is_valid_id(&app.id) && app.exe_path.is_absolute() && self.backup_path(app).is_file()
        });
        index
    }
}

fn is_valid_id(id: &str) -> bool {
    id.len() == ID_LENGTH
        && id
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}
