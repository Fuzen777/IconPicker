//! The open folder: its mode, its icon, the icons it can take and what became of the last change. It belongs to the app
//! rather than to the page, so visiting another page leaves it as it was, searching included.
//!
//! The UI names an icon by its ID, never by path, so the page can't make the app read a file it wasn't offered.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use icon_picker_core::applying::{
    ChangeOutcome, IconChange, IconTarget, link_path, links_into_version_folder,
};
use icon_picker_core::folders::FolderIconState;
use icon_picker_core::icons::IconSource;
use icon_picker_core::picker::{IconPicker, IconView, PickerIcon, PickerView, next_id};
use icon_picker_core::progress::{Cancelled, TaskProgress};
use icon_picker_core::search::{IconCandidate, is_drive_root};
use icon_picker_core::shell::read_folder_target;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::changes::{self, ChangeReport};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum OpenMode {
    /// An icon for the folder itself.
    Single,
    /// An icon for each of its subfolders.
    Batch,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FolderView {
    /// Grows with every view, so the page can tell the newest when two cross on their way.
    #[ts(type = "number")]
    pub version: u64,
    pub folder: PathBuf,
    /// The shortcut the folder was opened through, which shows its icon too.
    pub shortcut: Option<PathBuf>,
    /// None while the app looks at the folder to choose.
    pub mode: Option<OpenMode>,
    /// False for a drive, which can't take a folder icon.
    pub can_be_single: bool,
    /// Whether opening another folder or changing mode loses an icon picked by hand.
    pub has_unapplied_pick: bool,
    /// Set in Single.
    pub single: Option<SingleView>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SingleView {
    /// None until the folder's icon was read.
    pub icon: Option<CurrentIcon>,
    pub new_icon: Option<NewIcon>,
    pub picker: PickerView,
    pub recent_icons: Vec<IconView>,
    /// Whether the folder has an exe whose own icon could be patched.
    pub has_patchable_exe: bool,
    /// Whether an icon is being set or removed.
    pub is_busy: bool,
    pub report: Option<ChangeReport>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CurrentIcon {
    #[ts(type = "number")]
    pub id: u64,
    pub state: FolderIconState,
}

/// The icon picked, and what applying it does.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct NewIcon {
    #[ts(type = "number")]
    pub id: u64,
    pub is_converted: bool,
    /// For an icon that will be linked, its file's path inside the folder.
    pub link: Option<PathBuf>,
    /// The link leads into a version folder, which the app's next update replaces.
    pub breaks_at_update: bool,
}

/// What an ID's picture is drawn from.
pub enum Picture {
    Icon(IconSource),
    Folder(FolderIconState),
}

struct OpenFolder {
    folder: PathBuf,
    shortcut: Option<PathBuf>,
    mode: Option<OpenMode>,
    single: Option<Single>,
}

struct Single {
    picker: IconPicker,
    icon: Option<CurrentIcon>,
    recent_icons: Vec<PickerIcon>,
    has_patchable_exe: bool,
    search: Arc<TaskProgress>,
    has_unapplied_pick: bool,
    is_busy: bool,
    report: Option<ChangeReport>,
    /// What Windows refused, to make again as administrator.
    refused: Option<Attempt>,
}

impl Drop for Single {
    /// Another folder or mode was opened: nobody waits for the search any more.
    fn drop(&mut self) {
        self.search.cancel();
    }
}

/// What a folder's search needs, away from the session.
pub struct Search {
    /// Names the Single it is for.
    pub picker: u64,
    pub folder: PathBuf,
    pub shortcut: Option<PathBuf>,
    pub progress: Arc<TaskProgress>,
}

/// Changes to make.
#[derive(Clone)]
pub struct Attempt {
    pub picker: u64,
    pub folder: PathBuf,
    pub shortcut: Option<PathBuf>,
    pub changes: Vec<IconChange>,
    /// The icon set, which joins the recent ones.
    pub icon: Option<PickerIcon>,
    pub is_elevated: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Change {
    Apply,
    Remove,
    /// Makes the refused changes again, as administrator.
    Retry,
}

#[derive(Default)]
pub struct Session(Mutex<Option<OpenFolder>>);

impl Session {
    fn lock(&self) -> MutexGuard<'_, Option<OpenFolder>> {
        // Nothing leaves the folder half-changed, so a panic elsewhere doesn't spoil it.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Changes the Single holding a picker. None when it was replaced since.
    fn change<T>(&self, picker: u64, change: impl FnOnce(&mut Single) -> T) -> Option<T> {
        let mut open = self.lock();
        let single = open.as_mut()?.single.as_mut()?;
        (single.picker.id() == picker).then(|| change(single))
    }

    /// Opens a folder, or the one a shortcut leads to, in place of the one open. Gives whether it is there. Its mode is still
    /// to be found, except through a shortcut: that is for one folder's icon.
    pub fn open(&self, path: PathBuf) -> bool {
        let target = read_folder_target(&path);
        let (folder, shortcut) = match target {
            Some(folder) => (folder, Some(path)),
            None => (path, None),
        };
        if !folder.is_dir() {
            return false;
        }
        *self.lock() = Some(OpenFolder {
            // Rebuilt from its parts, which leaves out a separator at the end.
            folder: folder.components().collect(),
            shortcut,
            mode: None,
            single: None,
        });
        true
    }

    /// The open folder, and whether it was opened through a shortcut.
    pub fn folder(&self) -> Option<(PathBuf, bool)> {
        let open = self.lock();
        let open = open.as_ref()?;
        Some((open.folder.clone(), open.shortcut.is_some()))
    }

    /// Shows `folder` in a mode, unless another one was opened since. Single starts afresh, with a search to run.
    pub fn show_mode(
        &self,
        folder: &PathBuf,
        mode: OpenMode,
        includes_shortcuts: bool,
    ) -> Option<Search> {
        let mut open = self.lock();
        let open = open.as_mut().filter(|open| open.folder == *folder)?;
        let mode = if is_drive_root(folder) {
            OpenMode::Batch
        } else {
            mode
        };
        if open.mode == Some(mode) {
            return None;
        }
        open.mode = Some(mode);
        open.single = (mode == OpenMode::Single).then(|| Single {
            picker: IconPicker::new(folder.clone(), includes_shortcuts),
            icon: None,
            recent_icons: Vec::new(),
            has_patchable_exe: false,
            search: Arc::default(),
            has_unapplied_pick: false,
            is_busy: false,
            report: None,
            refused: None,
        });
        open.single.as_ref().map(|single| Search {
            picker: single.picker.id(),
            folder: folder.clone(),
            shortcut: open.shortcut.clone(),
            progress: Arc::clone(&single.search),
        })
    }

    pub fn set_icon(&self, picker: u64, state: FolderIconState) {
        self.change(picker, |single| {
            let id = next_id();
            single.icon = Some(CurrentIcon { id, state });
        });
    }

    pub fn set_has_patchable_exe(&self, picker: u64, has_patchable_exe: bool) {
        self.change(picker, |single| {
            single.has_patchable_exe = has_patchable_exe;
        });
    }

    pub fn finish_search(&self, picker: u64, found: Result<Vec<IconCandidate>, Cancelled>) {
        self.change(picker, |single| match found {
            Ok(found) => single.picker.finish_search(found),
            Err(Cancelled) => single.picker.stop_search(),
        });
    }

    /// Changes a picker, with `change` telling whether an icon was picked by hand. That ends the folder's search, whose results
    /// would only have replaced it.
    pub fn change_picker(&self, picker: u64, change: impl FnOnce(&mut IconPicker) -> bool) {
        self.change(picker, |single| {
            if change(&mut single.picker) {
                single.has_unapplied_pick = true;
                single.search.cancel();
            }
        });
    }

    /// The folder whose picker it is.
    pub fn picker_folder(&self, picker: u64) -> Option<PathBuf> {
        self.change(picker, |single| single.picker.folder().to_path_buf())
    }

    /// The recent icons as listed last.
    pub fn recent_icons(&self) -> Vec<PickerIcon> {
        let open = self.lock();
        let single = open.as_ref().and_then(|open| open.single.as_ref());
        single.map_or_else(Vec::new, |single| single.recent_icons.clone())
    }

    pub fn set_recent_icons(&self, recent_icons: Vec<PickerIcon>) {
        let mut open = self.lock();
        if let Some(single) = open.as_mut().and_then(|open| open.single.as_mut()) {
            single.recent_icons = recent_icons;
        }
    }

    /// Starts a change of the open folder's icon. None when there is nothing to do, or one is being made.
    pub fn start_change(&self, change: Change) -> Option<Attempt> {
        let mut open = self.lock();
        let open = open.as_mut()?;
        let single = open.single.as_mut().filter(|single| !single.is_busy)?;
        let (folder, shortcut) = (open.folder.clone(), open.shortcut.clone());
        let attempt = |change, icon| Attempt {
            picker: single.picker.id(),
            folder: open.folder.clone(),
            shortcut: open.shortcut.clone(),
            changes: vec![change],
            icon,
            is_elevated: false,
        };
        let attempt = match change {
            Change::Apply => {
                let icon = single.picker.choice()?.clone();
                let source = icon.source().clone();
                let change = IconChange::SetFolderIcon {
                    folder,
                    source,
                    shortcut,
                };
                attempt(change, Some(icon))
            }
            Change::Remove => attempt(IconChange::RemoveFolderIcon { folder, shortcut }, None),
            Change::Retry => Attempt {
                is_elevated: true,
                ..single.refused.take()?
            },
        };
        single.is_busy = true;
        single.report = None;
        Some(attempt)
    }

    /// Notes what became of a change, or none when Windows' prompt was declined.
    pub fn finish_change(&self, attempt: &Attempt, outcomes: Option<&[ChangeOutcome]>) {
        self.change(attempt.picker, |single| {
            single.is_busy = false;
            single.report = Some(changes::report(
                &attempt.changes,
                outcomes,
                attempt.is_elevated,
            ));
            let outcomes = outcomes.unwrap_or_default();
            let changes = attempt.changes.iter().zip(outcomes);
            let refused: Vec<_> = changes
                .filter(|(_, outcome)| **outcome == ChangeOutcome::Refused)
                .map(|(change, _)| change.clone())
                .collect();
            single.refused = (!refused.is_empty()).then(|| Attempt {
                changes: refused,
                ..attempt.clone()
            });
            // Another icon picked while this one was being set still has to be applied.
            let choice = single.picker.choice().map(|icon| icon.id);
            let is_same_pick = attempt
                .icon
                .as_ref()
                .is_none_or(|icon| Some(icon.id) == choice);
            if outcomes.contains(&ChangeOutcome::Applied) && is_same_pick {
                single.has_unapplied_pick = false;
            }
        });
    }

    pub fn dismiss_report(&self, picker: u64) {
        self.change(picker, |single| single.report = None);
    }

    pub fn picture(&self, id: u64) -> Option<Picture> {
        let open = self.lock();
        let single = open.as_ref()?.single.as_ref()?;
        if let Some(icon) = single.icon.as_ref().filter(|icon| icon.id == id) {
            return Some(Picture::Folder(icon.state.clone()));
        }
        let icon = single
            .picker
            .icon(id)
            .or_else(|| single.recent_icons.iter().find(|icon| icon.id == id))?;
        Some(Picture::Icon(icon.source().clone()))
    }

    pub fn view(&self, target: IconTarget) -> Option<FolderView> {
        let open = self.lock();
        let open = open.as_ref()?;
        Some(FolderView {
            version: next_id(),
            folder: open.folder.clone(),
            shortcut: open.shortcut.clone(),
            mode: open.mode,
            can_be_single: !is_drive_root(&open.folder),
            has_unapplied_pick: open
                .single
                .as_ref()
                .is_some_and(|single| single.has_unapplied_pick),
            single: open.single.as_ref().map(|single| single.view(target)),
        })
    }
}

impl Single {
    fn view(&self, target: IconTarget) -> SingleView {
        let folder = self.picker.folder();
        let new_icon = self.picker.choice().map(|icon| {
            let source = icon.source();
            let link = link_path(folder, source, target);
            NewIcon {
                id: icon.id,
                is_converted: source.kind.is_converted(),
                breaks_at_update: link.is_some()
                    && links_into_version_folder(folder, source, target),
                link,
            }
        });
        SingleView {
            icon: self.icon.clone(),
            new_icon,
            picker: self.picker.view(),
            recent_icons: self.recent_icons.iter().map(PickerIcon::view).collect(),
            has_patchable_exe: self.has_patchable_exe,
            is_busy: self.is_busy,
            report: self.report.clone(),
        }
    }
}
