//! The open folder: its mode, its icon and the icons it can take, or a row for each folder below it, and what became of the
//! last change. It belongs to the app rather than to the page, so visiting another page leaves it as it was, searching
//! included. Rescan All opens several folders as one.
//!
//! The UI names an icon by its ID, never by path, so the page can't make the app read a file it wasn't offered. A row of Batch
//! goes by the ID of its picker.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use icon_picker_core::applying::{
    ChangeOutcome, IconChange, IconTarget, link_path, links_into_version_folder,
};
use icon_picker_core::batch::{Batch, BatchView, PlannedChange, RowFilters, RowToSearch};
use icon_picker_core::folders::FolderIconState;
use icon_picker_core::icons::IconSource;
use icon_picker_core::picker::{
    CurrentIcon, IconPicker, IconView, PickerIcon, PickerView, next_id,
};
use icon_picker_core::progress::{Cancelled, TaskProgress};
use icon_picker_core::search::{BatchRow, IconCandidate, is_drive_root};
use icon_picker_core::shell::read_folder_target;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::changes::{self, ChangeReport, ExeReport};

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
    /// The folder, or every library for Rescan All.
    pub folders: Vec<PathBuf>,
    /// The shortcut the folder was opened through, which shows its icon too.
    pub shortcut: Option<PathBuf>,
    /// Whether the folder is one of the libraries.
    pub is_library: bool,
    /// None while the app looks at the folder to choose.
    pub mode: Option<OpenMode>,
    /// False for a drive, which can't take a folder icon, and for several folders.
    pub can_be_single: bool,
    /// Batch looks for app folders at any depth, instead of taking the direct subfolders.
    pub is_deep: bool,
    /// Whether opening another folder or changing mode loses something done by hand.
    pub has_unapplied_changes: bool,
    /// Set in Single.
    pub single: Option<SingleView>,
    /// Set in Batch.
    pub batch: Option<BatchView>,
    /// Whether icons are being set or removed.
    pub is_busy: bool,
    pub report: Option<ChangeReport>,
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
    /// Tells it apart from the same folder opened again.
    id: u64,
    /// Never empty.
    folders: Vec<PathBuf>,
    shortcut: Option<PathBuf>,
    is_deep: bool,
    /// None while the app looks at the folder to choose.
    shown: Option<Shown>,
    is_busy: bool,
    report: Option<ChangeReport>,
    /// What Windows refused, to make again as administrator.
    refused: Vec<PlannedChange>,
}

/// The mode the folder is in, and what it holds.
enum Shown {
    Single(Box<Single>),
    Batch(Batch),
}

struct Single {
    picker: IconPicker,
    icon: Option<CurrentIcon>,
    recent_icons: Vec<PickerIcon>,
    /// The folder's exes whose own icon can be patched, the likeliest first.
    exes: Vec<PatchableExe>,
    search: Arc<TaskProgress>,
    has_unapplied_pick: bool,
}

impl Drop for Single {
    /// Another folder or mode was opened: nobody waits for the search any more.
    fn drop(&mut self) {
        self.search.cancel();
    }
}

/// An exe whose own icon can be patched. The UI names it by its ID, never by path.
#[derive(Clone)]
pub struct PatchableExe {
    pub id: u64,
    pub path: PathBuf,
}

/// A folder just opened, whose mode is still to be found.
pub struct Opened {
    pub id: u64,
    pub folder: PathBuf,
    pub is_from_shortcut: bool,
}

/// What a mode's search needs, away from the session.
pub enum Search {
    Single {
        /// Names the Single it is for.
        picker: u64,
        folder: PathBuf,
        shortcut: Option<PathBuf>,
        progress: Arc<TaskProgress>,
    },
    Batch {
        /// Names the Batch it is for.
        batch: u64,
        folders: Vec<PathBuf>,
        is_deep: bool,
        /// Of the search for the rows. Each row has its own.
        progress: Arc<TaskProgress>,
    },
}

/// Changes to make.
pub struct Attempt {
    /// Names the Single or Batch they are for.
    shown: u64,
    pub changes: Vec<PlannedChange>,
    pub is_elevated: bool,
}

pub enum Change {
    Apply,
    /// Takes off the icon of Single's folder.
    Remove,
    /// Takes off the icons of these rows, those still ticked.
    RemoveFrom(Vec<u64>),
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
        match self.lock().as_mut()?.shown.as_mut()? {
            Shown::Single(single) if single.picker.id() == picker => Some(change(single)),
            _ => None,
        }
    }

    /// Changes the Batch with an ID. None when it was replaced since.
    pub fn change_batch<T>(&self, batch: u64, change: impl FnOnce(&mut Batch) -> T) -> Option<T> {
        match self.lock().as_mut()?.shown.as_mut()? {
            Shown::Batch(own) if own.id() == batch => Some(change(own)),
            _ => None,
        }
    }

    fn replace(&self, folders: Vec<PathBuf>, shortcut: Option<PathBuf>) -> u64 {
        let id = next_id();
        *self.lock() = Some(OpenFolder {
            id,
            folders,
            shortcut,
            is_deep: false,
            shown: None,
            is_busy: false,
            report: None,
            refused: Vec::new(),
        });
        id
    }

    /// Opens a folder, or the one a shortcut leads to, in place of the one open. None when it isn't there.
    pub fn open(&self, path: PathBuf) -> Option<Opened> {
        let (folder, shortcut) = match read_folder_target(&path) {
            Some(folder) => (folder, Some(path)),
            None => (path, None),
        };
        if !folder.is_dir() {
            return None;
        }
        // Rebuilt from its parts, which leaves out a separator at the end.
        let folder: PathBuf = folder.components().collect();
        let is_from_shortcut = shortcut.is_some();
        Some(Opened {
            id: self.replace(vec![folder.clone()], shortcut),
            folder,
            is_from_shortcut,
        })
    }

    /// Opens libraries as one list, in place of the folder open. None when none of them is there.
    pub fn open_libraries(&self, libraries: Vec<PathBuf>) -> Option<Opened> {
        let mut folders = libraries;
        folders.retain(|folder| folder.is_dir());
        let folder = folders.first()?.clone();
        Some(Opened {
            id: self.replace(folders, None),
            folder,
            is_from_shortcut: false,
        })
    }

    /// The ID of what is open.
    pub fn open_id(&self) -> Option<u64> {
        self.lock().as_ref().map(|open| open.id)
    }

    /// The open folder, unless there are several.
    pub fn folder(&self) -> Option<PathBuf> {
        match self.lock().as_ref()?.folders.as_slice() {
            [folder] => Some(folder.clone()),
            _ => None,
        }
    }

    /// Shows a folder in a mode, unless another one was opened since. The mode starts afresh, with a search to run. `is_deep`
    /// keeps Batch's search as it was when it is none.
    pub fn show_mode(
        &self,
        id: u64,
        mode: OpenMode,
        is_deep: Option<bool>,
        includes_shortcuts: bool,
        filters: RowFilters,
    ) -> Option<Search> {
        let mut open = self.lock();
        let open = open.as_mut().filter(|open| open.id == id)?;
        let mode = if open.can_be_single() {
            mode
        } else {
            OpenMode::Batch
        };
        let is_deep = is_deep.unwrap_or(open.is_deep);
        if open.mode() == Some(mode) && open.is_deep == is_deep {
            return None;
        }
        open.is_deep = is_deep;
        open.is_busy = false;
        open.report = None;
        open.refused.clear();
        if mode == OpenMode::Batch {
            let batch = Batch::new(filters);
            let search = Search::Batch {
                batch: batch.id(),
                folders: open.folders.clone(),
                is_deep,
                progress: batch.progress(),
            };
            open.shown = Some(Shown::Batch(batch));
            return Some(search);
        }
        let folder = open.folders[0].clone();
        let single = Single {
            picker: IconPicker::new(folder.clone(), includes_shortcuts),
            icon: None,
            recent_icons: Vec::new(),
            exes: Vec::new(),
            search: Arc::default(),
            has_unapplied_pick: false,
        };
        let search = Search::Single {
            picker: single.picker.id(),
            folder,
            shortcut: open.shortcut.clone(),
            progress: Arc::clone(&single.search),
        };
        open.shown = Some(Shown::Single(Box::new(single)));
        Some(search)
    }

    /// Takes the icon Single's folder has.
    pub fn set_icon(&self, picker: u64, state: FolderIconState) {
        self.change(picker, |single| {
            single.icon = Some(CurrentIcon::new(state));
        });
    }

    pub fn set_exes(&self, picker: u64, exes: Vec<PathBuf>) {
        let exes = exes.into_iter().map(|path| PatchableExe {
            id: next_id(),
            path,
        });
        self.change(picker, |single| single.exes = exes.collect());
    }

    /// The exes of Single's folder.
    pub fn exes(&self) -> Vec<PatchableExe> {
        match self.lock().as_ref().and_then(|open| open.shown.as_ref()) {
            Some(Shown::Single(single)) => single.exes.clone(),
            _ => Vec::new(),
        }
    }

    /// Starts giving one of the folder's exes an icon. None when either is gone, or another change is being made.
    pub fn start_exe_change(
        &self,
        picker: u64,
        icon: u64,
        exe: u64,
    ) -> Option<(IconSource, PathBuf)> {
        let mut open = self.lock();
        let open = open.as_mut().filter(|open| !open.is_busy)?;
        let Some(Shown::Single(single)) = &open.shown else {
            return None;
        };
        let picker = Some(&single.picker).filter(|own| own.id() == picker)?;
        let icon = picker.icon(icon)?.source().clone();
        let exe = single.exes.iter().find(|own| own.id == exe)?.path.clone();
        open.refused.clear();
        open.is_busy = true;
        open.report = None;
        Some((icon, exe))
    }

    pub fn finish_exe_change(&self, picker: u64, report: ExeReport) {
        if let Some(open) = self.lock().as_mut()
            && open
                .shown
                .as_ref()
                .is_some_and(|shown| shown.id() == picker)
        {
            open.is_busy = false;
            open.report = Some(ChangeReport::Exe { report });
        }
    }

    /// Has the pictures of a file's icons drawn again, once it changed.
    pub fn redraw(&self, file: &Path) {
        match self.lock().as_mut().and_then(|open| open.shown.as_mut()) {
            Some(Shown::Single(single)) => {
                single.picker.redraw(file);
                if let Some(icon) = &mut single.icon {
                    icon.redraw(file);
                }
            }
            Some(Shown::Batch(batch)) => batch.redraw(file),
            None => {}
        }
    }

    /// Ends Single's search.
    pub fn finish_search(&self, picker: u64, found: Result<Vec<IconCandidate>, Cancelled>) {
        self.change(picker, |single| match found {
            Ok(found) => single.picker.finish_search(found),
            Err(Cancelled) => single.picker.stop_search(),
        });
    }

    /// Takes the rows found for a batch.
    pub fn set_rows(
        &self,
        batch: u64,
        found: Vec<(PathBuf, Vec<BatchRow>)>,
        includes_shortcuts: bool,
    ) {
        self.change_batch(batch, |batch| batch.set_rows(found, includes_shortcuts));
    }

    pub fn start_next_search(&self, batch: u64) -> Option<RowToSearch> {
        self.change_batch(batch, Batch::start_next_search).flatten()
    }

    /// Changes the open batch. Does nothing in Single.
    pub fn change_open_batch(&self, change: impl FnOnce(&mut Batch)) {
        if let Some(Shown::Batch(batch)) = self.lock().as_mut().and_then(|open| open.shown.as_mut())
        {
            change(batch);
        }
    }

    /// Changes a picker, with `change` telling whether an icon was picked by hand. That ends the folder's search, whose results
    /// would only have replaced it.
    pub fn change_picker(&self, picker: u64, change: impl FnOnce(&mut IconPicker) -> bool) {
        let mut open = self.lock();
        match open.as_mut().and_then(|open| open.shown.as_mut()) {
            Some(Shown::Single(single)) if single.picker.id() == picker => {
                if change(&mut single.picker) {
                    single.has_unapplied_pick = true;
                    single.search.cancel();
                }
            }
            Some(Shown::Batch(batch)) => batch.change_picker(picker, change),
            _ => {}
        }
    }

    /// Lists the icons shortcuts show, or hides them, in every picker.
    pub fn include_shortcuts(&self, includes_shortcuts: bool) {
        match self.lock().as_mut().and_then(|open| open.shown.as_mut()) {
            Some(Shown::Single(single)) => single.picker.include_shortcuts(includes_shortcuts),
            Some(Shown::Batch(batch)) => batch.include_shortcuts(includes_shortcuts),
            None => {}
        }
    }

    /// The folder whose picker it is.
    pub fn picker_folder(&self, picker: u64) -> Option<PathBuf> {
        match self.lock().as_ref()?.shown.as_ref()? {
            Shown::Single(single) => {
                (single.picker.id() == picker).then(|| single.picker.folder().to_path_buf())
            }
            Shown::Batch(batch) => batch.picker_folder(picker),
        }
    }

    /// The icon a picker has picked or predicted.
    pub fn chosen_icon(&self, picker: u64) -> Option<PickerIcon> {
        match self.lock().as_ref()?.shown.as_ref()? {
            Shown::Single(single) if single.picker.id() == picker => {
                single.picker.choice().cloned()
            }
            Shown::Single(_) => None,
            Shown::Batch(batch) => batch.chosen_icon(picker).cloned(),
        }
    }

    /// The file of an icon Single offers.
    pub fn icon_source(&self, picker: u64, icon: u64) -> Option<IconSource> {
        let own = |single: &mut Single| single.picker.icon(icon).map(|icon| icon.source().clone());
        self.change(picker, own).flatten()
    }

    /// The recent icons as listed last.
    pub fn recent_icons(&self) -> Vec<PickerIcon> {
        match self.lock().as_ref().and_then(|open| open.shown.as_ref()) {
            Some(Shown::Single(single)) => single.recent_icons.clone(),
            _ => Vec::new(),
        }
    }

    pub fn set_recent_icons(&self, recent_icons: Vec<PickerIcon>) {
        if let Some(Shown::Single(single)) =
            self.lock().as_mut().and_then(|open| open.shown.as_mut())
        {
            single.recent_icons = recent_icons;
        }
    }

    /// Starts a change of the open folder's icon, or its rows'. None when there is nothing to do, or one is being made.
    pub fn start_change(&self, change: Change) -> Option<Attempt> {
        let mut open = self.lock();
        let open = open.as_mut().filter(|open| !open.is_busy)?;
        let is_elevated = matches!(change, Change::Retry);
        let shown = open.shown.as_ref()?;
        let changes = match (change, shown) {
            (Change::Retry, _) => open.refused.clone(),
            (Change::Apply, Shown::Batch(batch)) => batch.changes_to_apply(),
            (Change::RemoveFrom(rows), Shown::Batch(batch)) => batch.changes_to_remove(&rows),
            (Change::Apply, Shown::Single(single)) => {
                let icon = single.picker.choice()?.clone();
                vec![PlannedChange {
                    picker: single.picker.id(),
                    change: IconChange::SetFolderIcon {
                        folder: open.folders[0].clone(),
                        source: icon.source().clone(),
                        shortcut: open.shortcut.clone(),
                    },
                    icon: Some(icon),
                    joins_recent_icons: true,
                }]
            }
            (Change::Remove, Shown::Single(single)) => vec![PlannedChange {
                picker: single.picker.id(),
                change: IconChange::RemoveFolderIcon {
                    folder: open.folders[0].clone(),
                    shortcut: open.shortcut.clone(),
                },
                icon: None,
                joins_recent_icons: false,
            }],
            (Change::Remove, Shown::Batch(_)) | (Change::RemoveFrom(_), Shown::Single(_)) => {
                return None;
            }
        };
        if changes.is_empty() {
            return None;
        }
        let shown = shown.id();
        open.refused.clear();
        open.is_busy = true;
        open.report = None;
        Some(Attempt {
            shown,
            changes,
            is_elevated,
        })
    }

    /// Notes what became of each change and the icon its folder has since, or none when Windows' prompt was declined.
    pub fn finish_change(
        &self,
        attempt: &Attempt,
        results: Option<Vec<(ChangeOutcome, FolderIconState)>>,
    ) {
        let mut open = self.lock();
        let Some(open) = open.as_mut() else {
            return;
        };
        let Some(shown) = open.shown.as_mut().filter(|own| own.id() == attempt.shown) else {
            return;
        };
        open.is_busy = false;
        let changes = &attempt.changes;
        let outcomes = results.as_ref().map(|results| {
            let outcomes = results.iter().map(|(outcome, _)| outcome.clone());
            outcomes.collect::<Vec<_>>()
        });
        open.report = Some(changes::report(
            changes,
            outcomes.as_deref(),
            attempt.is_elevated,
        ));
        for (planned, (outcome, state)) in changes.iter().zip(results.unwrap_or_default()) {
            if outcome == ChangeOutcome::Refused {
                open.refused.push(planned.clone());
            }
            match shown {
                Shown::Single(single) => single.finish_change(planned, &outcome, state),
                Shown::Batch(batch) => batch.finish_change(planned, &outcome, state),
            }
        }
        if let Shown::Batch(batch) = shown {
            batch.finish_changes();
        }
    }

    pub fn dismiss_report(&self) {
        if let Some(open) = self.lock().as_mut() {
            open.report = None;
        }
    }

    pub fn picture(&self, id: u64) -> Option<Picture> {
        let open = self.lock();
        let (state, icon) = match open.as_ref()?.shown.as_ref()? {
            Shown::Single(single) => {
                let own = single.icon.as_ref().filter(|icon| icon.id == id);
                let mut recent = single.recent_icons.iter();
                let icon = single
                    .picker
                    .icon(id)
                    .or_else(|| recent.find(|icon| icon.id == id));
                (own.map(|icon| &icon.state), icon)
            }
            Shown::Batch(batch) => (batch.current_icon(id), batch.icon(id)),
        };
        match state {
            Some(state) => Some(Picture::Folder(state.clone())),
            None => icon.map(|icon| Picture::Icon(icon.source().clone())),
        }
    }

    pub fn view(&self, target: IconTarget) -> Option<FolderView> {
        let mut open = self.lock();
        let open = open.as_mut()?;
        let (mode, can_be_single) = (open.mode(), open.can_be_single());
        let mut view = FolderView {
            version: next_id(),
            folders: open.folders.clone(),
            shortcut: open.shortcut.clone(),
            is_library: false,
            mode,
            can_be_single,
            is_deep: open.is_deep,
            has_unapplied_changes: false,
            single: None,
            batch: None,
            is_busy: open.is_busy,
            report: open.report.clone(),
        };
        match &mut open.shown {
            Some(Shown::Single(single)) => {
                view.has_unapplied_changes = single.has_unapplied_pick;
                view.single = Some(single.view(target));
            }
            Some(Shown::Batch(batch)) => {
                view.has_unapplied_changes = batch.has_unapplied_changes();
                view.batch = Some(batch.view(target));
            }
            None => {}
        }
        Some(view)
    }
}

impl OpenFolder {
    fn mode(&self) -> Option<OpenMode> {
        self.shown.as_ref().map(|shown| match shown {
            Shown::Single(_) => OpenMode::Single,
            Shown::Batch(_) => OpenMode::Batch,
        })
    }

    fn can_be_single(&self) -> bool {
        self.folders.len() == 1 && !is_drive_root(&self.folders[0])
    }
}

impl Shown {
    fn id(&self) -> u64 {
        match self {
            Self::Single(single) => single.picker.id(),
            Self::Batch(batch) => batch.id(),
        }
    }
}

impl Single {
    fn finish_change(
        &mut self,
        planned: &PlannedChange,
        outcome: &ChangeOutcome,
        state: FolderIconState,
    ) {
        self.icon = Some(CurrentIcon::new(state));
        // Another icon picked while this one was being set still has to be applied.
        let choice = self.picker.choice().map(|icon| icon.id);
        let is_same_pick = planned
            .icon
            .as_ref()
            .is_none_or(|icon| Some(icon.id) == choice);
        if *outcome == ChangeOutcome::Applied && is_same_pick {
            self.has_unapplied_pick = false;
        }
    }

    fn view(&self, target: IconTarget) -> SingleView {
        let folder = self.picker.folder();
        let new_icon = self.picker.choice().map(|icon| {
            let source = icon.source();
            NewIcon {
                id: icon.id,
                is_converted: source.kind.is_converted(),
                breaks_at_update: links_into_version_folder(folder, source, target),
                link: link_path(folder, source, target),
            }
        });
        SingleView {
            icon: self.icon.clone(),
            new_icon,
            picker: self.picker.view(),
            recent_icons: self.recent_icons.iter().map(PickerIcon::view).collect(),
            has_patchable_exe: !self.exes.is_empty(),
        }
    }
}
