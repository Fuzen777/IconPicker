//! Batch: a row for each folder that can take an icon, with the icon it has, the one predicted for it, and whether it is
//! ticked. Several libraries can share one list.
//!
//! Whoever holds a batch finds its rows, runs their searches (`start_next_search`) and makes their changes. A row goes by the
//! ID of its picker.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::applying::{ChangeOutcome, IconChange, IconTarget, links_into_version_folder};
use crate::folders::{FolderIconKind, FolderIconState};
use crate::picker::{CurrentIcon, IconPicker, PickerIcon, PickerView, next_id};
use crate::progress::{Cancelled, TaskProgress};
use crate::search::{BatchRow, IconCandidate};

/// Which kinds of folders are listed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RowFilters {
    /// Folders that already have a working icon.
    pub already_set: bool,
    /// Folders where every icon found is a picture or an SVG.
    pub only_pictures: bool,
    /// Folders where no icon was found.
    pub no_match: bool,
}

impl Default for RowFilters {
    /// Every folder is listed.
    fn default() -> Self {
        Self {
            already_set: true,
            only_pictures: true,
            no_match: true,
        }
    }
}

/// How many rows are of each kind the filters know, hidden ones included. A row can be of two kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FilterCounts {
    pub already_set: usize,
    pub only_pictures: usize,
    pub no_match: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    FindingRows,
    Searching,
    Done,
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum RowSearch {
    /// Searched, or about to be.
    Searching,
    Searched,
    /// The search was cancelled before this row's end.
    NotSearched,
}

/// What became of a row's last change.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RowOutcome {
    pub is_removal: bool,
    pub outcome: ChangeOutcome,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RowView {
    /// Its picker's ID.
    #[ts(type = "number")]
    pub id: u64,
    /// Its library's place among the batch's folders.
    pub library: usize,
    /// The folder's path from the batch's folder, or the shortcut's name.
    pub name: String,
    pub folder: PathBuf,
    /// The row is a shortcut to the folder, which gets the icon too.
    pub is_shortcut: bool,
    /// None until the folder's icon was read.
    pub icon: Option<CurrentIcon>,
    /// The folder has a working icon, which it keeps unless it is ticked.
    pub has_working_icon: bool,
    pub new_icon: Option<RowIcon>,
    pub search: RowSearch,
    pub is_ticked: bool,
    pub can_tick: bool,
    /// The new icon would be linked into a version folder, which the app's next update replaces.
    pub breaks_at_update: bool,
    pub outcome: Option<RowOutcome>,
}

/// The icon picked or predicted for a row.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RowIcon {
    #[ts(type = "number")]
    pub id: u64,
    /// The file it was found as, from the folder for one inside it, or a recent icon's name.
    pub origin: String,
}

/// How many of the shown rows that can be ticked are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum TickedRows {
    None,
    Some,
    All,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BatchView {
    #[ts(type = "number")]
    pub id: u64,
    /// The rows the filters let through.
    pub rows: Vec<RowView>,
    /// How many rows there are, hidden ones included.
    pub count: usize,
    /// How many of them already have an icon, working or not.
    pub with_icon_count: usize,
    pub filters: RowFilters,
    pub filter_counts: FilterCounts,
    /// Looking for the folders that get a row.
    pub is_finding_rows: bool,
    pub is_searching: bool,
    pub is_cancelled: bool,
    pub searched_count: usize,
    pub ticked_rows: TickedRows,
    pub can_tick_any: bool,
    pub apply_count: usize,
    pub remove_count: usize,
    /// The selected row's picker.
    pub selected: Option<PickerView>,
}

struct Row {
    row: BatchRow,
    library: usize,
    name: String,
    picker: IconPicker,
    progress: Arc<TaskProgress>,
    search: RowSearch,
    is_search_started: bool,
    icon: Option<CurrentIcon>,
    is_ticked: bool,
    /// Ticked, unticked or given an icon by hand, and not applied since.
    is_changed_by_hand: bool,
    /// Applied or removed: the row keeps the tick it was left with, even when its search ends afterwards.
    is_settled: bool,
    outcome: Option<RowOutcome>,
    is_shown: bool,
    /// The last answer to whether an icon's link breaks at an update, since it takes opening the file.
    link_check: Option<(u64, IconTarget, bool)>,
}

/// One row to search, away from the batch.
pub struct RowToSearch {
    pub id: u64,
    pub row: BatchRow,
    /// Already cancelled when an icon was picked by hand before the search's turn came.
    pub progress: Arc<TaskProgress>,
}

/// A change to make for one row, or for Single's folder.
#[derive(Clone)]
pub struct PlannedChange {
    /// The picker it was planned from.
    pub picker: u64,
    pub change: IconChange,
    /// The icon being set.
    pub icon: Option<PickerIcon>,
    /// An icon picked by hand joins the recent ones. Predictions applied by the hundred would only crowd them out.
    pub joins_recent_icons: bool,
}

pub struct Batch {
    id: u64,
    rows: Vec<Row>,
    filters: RowFilters,
    /// The rows the filters leave out are listed too, until a filter changes.
    shows_hidden: bool,
    stage: Stage,
    /// The search for the rows themselves.
    progress: Arc<TaskProgress>,
    selected: Option<u64>,
}

impl Drop for Batch {
    /// Another folder or mode was opened: nobody waits for the searches any more.
    fn drop(&mut self) {
        self.stop_searches();
    }
}

impl Default for Batch {
    fn default() -> Self {
        Self::new(RowFilters::default())
    }
}

impl Batch {
    pub fn new(filters: RowFilters) -> Self {
        Self {
            id: next_id(),
            rows: Vec::new(),
            filters,
            shows_hidden: false,
            stage: Stage::FindingRows,
            progress: Arc::default(),
            selected: None,
        }
    }

    pub fn id(&self) -> u64 {
        self.id
    }

    /// Stops the search for the rows.
    pub fn progress(&self) -> Arc<TaskProgress> {
        Arc::clone(&self.progress)
    }

    /// Takes the rows found below each folder, which then wait for their search.
    pub fn set_rows(&mut self, found: Vec<(PathBuf, Vec<BatchRow>)>, includes_shortcuts: bool) {
        if self.stage != Stage::FindingRows {
            return;
        }
        self.stage = Stage::Searching;
        for (library, (root, rows)) in found.into_iter().enumerate() {
            let rows = rows
                .into_iter()
                .map(|row| Row::new(row, library, &root, includes_shortcuts));
            self.rows.extend(rows);
        }
    }

    /// The next row to search. None when every search was started, or they were cancelled.
    pub fn start_next_search(&mut self) -> Option<RowToSearch> {
        if self.stage != Stage::Searching {
            return None;
        }
        let row = self.rows.iter_mut().find(|row| !row.is_search_started)?;
        row.is_search_started = true;
        Some(RowToSearch {
            id: row.picker.id(),
            row: row.row.clone(),
            progress: Arc::clone(&row.progress),
        })
    }

    /// Takes the icon a row's folder has, as read by its search.
    pub fn set_icon(&mut self, row: u64, state: FolderIconState) {
        // One read before a change was made says less than the one read after it.
        if let Some(row) = self.row_mut(row).filter(|row| !row.is_settled) {
            row.icon = Some(CurrentIcon::new(state));
        }
    }

    pub fn finish_search(&mut self, row: u64, found: Result<Vec<IconCandidate>, Cancelled>) {
        let Some(row) = self.row_mut(row) else {
            return;
        };
        if row.search != RowSearch::Searching {
            return;
        }
        match found {
            Ok(found) => row.picker.finish_search(found),
            Err(Cancelled) => row.picker.stop_search(),
        }
        row.search = RowSearch::Searched;
        row.tick_as_predicted();
    }

    /// Every row was searched. The filters take the rows found meanwhile.
    pub fn finish_searches(&mut self) {
        if self.stage == Stage::Searching {
            self.stage = Stage::Done;
            self.filter_rows();
        }
    }

    /// Stops the searches, and keeps what they found so far.
    pub fn cancel(&mut self) {
        if !matches!(self.stage, Stage::FindingRows | Stage::Searching) {
            return;
        }
        self.stage = Stage::Cancelled;
        self.stop_searches();
        for row in &mut self.rows {
            if row.search == RowSearch::Searching {
                row.search = RowSearch::NotSearched;
                if !row.picker.has_user_choice() {
                    row.picker.cancel_search();
                }
            }
        }
        self.filter_rows();
    }

    fn stop_searches(&self) {
        self.progress.cancel();
        for row in &self.rows {
            row.progress.cancel();
        }
    }

    /// Changes a row's picker, with `change` telling whether an icon was picked by hand. That ticks the row, since picking an
    /// icon means wanting it, and ends its search, whose results would only have replaced it.
    pub fn change_picker(&mut self, row: u64, change: impl FnOnce(&mut IconPicker) -> bool) {
        let Some(row) = self.row_mut(row) else {
            return;
        };
        if change(&mut row.picker) {
            if row.search == RowSearch::Searching {
                row.progress.cancel();
                row.picker.stop_search();
            }
            row.is_ticked = true;
            row.is_changed_by_hand = true;
            row.outcome = None;
        }
    }

    /// Lists the icons shortcuts show, or hides them. Rows not changed by hand get their prediction and their tick again.
    pub fn include_shortcuts(&mut self, includes_shortcuts: bool) {
        for row in &mut self.rows {
            row.picker.include_shortcuts(includes_shortcuts);
            if row.search == RowSearch::Searched {
                row.tick_as_predicted();
            }
        }
        // A folder whose only icon besides pictures came from a shortcut may now count as one with only pictures, or none.
        if self.stage != Stage::Searching {
            self.filter_rows();
        }
    }

    pub fn set_filters(&mut self, filters: RowFilters) {
        self.filters = filters;
        self.shows_hidden = false;
        self.filter_rows();
    }

    /// Lists the rows the filters leave out too, until a filter changes.
    pub fn show_hidden(&mut self) {
        self.shows_hidden = true;
        self.filter_rows();
    }

    /// Selects a shown row, or none.
    pub fn select(&mut self, row: Option<u64>) {
        self.selected = row.filter(|id| self.shown_rows().any(|row| row.picker.id() == *id));
    }

    pub fn tick(&mut self, row: u64, is_ticked: bool) {
        if let Some(row) = self.row_mut(row) {
            row.tick(is_ticked);
        }
    }

    /// Unticks every shown row when any is ticked, and otherwise ticks every one that can be.
    pub fn toggle_all(&mut self) {
        let is_ticked = !self.shown_rows().any(|row| row.is_ticked);
        for row in self.rows.iter_mut().filter(|row| row.is_shown) {
            row.tick(is_ticked);
        }
    }

    /// Whether leaving loses something done by hand that Apply or Remove would act on. Unticking alone loses nothing.
    pub fn has_unapplied_changes(&self) -> bool {
        let mut rows = self.rows.iter();
        rows.any(|row| row.is_changed_by_hand && row.is_ticked && row.can_tick())
    }

    /// What Apply does: sets the icon of every shown row that is ticked.
    pub fn changes_to_apply(&self) -> Vec<PlannedChange> {
        let rows = self.shown_rows().filter(|row| row.is_ticked);
        rows.filter_map(Row::plan_set).collect()
    }

    /// What Remove Icons does, for the rows it was confirmed for: a search may have ticked others since.
    pub fn changes_to_remove(&self, confirmed: &[u64]) -> Vec<PlannedChange> {
        let rows = self
            .shown_rows()
            .filter(|row| row.can_remove() && confirmed.contains(&row.picker.id()));
        rows.map(Row::plan_removal).collect()
    }

    /// Notes what became of a row's change, and the icon its folder has since.
    pub fn finish_change(
        &mut self,
        planned: &PlannedChange,
        outcome: &ChangeOutcome,
        state: FolderIconState,
    ) {
        let Some(row) = self.row_mut(planned.picker) else {
            return;
        };
        row.icon = Some(CurrentIcon::new(state));
        // Another icon picked while this one was being set still has to be applied.
        let has_new_pick = planned
            .icon
            .as_ref()
            .is_some_and(|icon| row.choice().is_none_or(|choice| choice.id != icon.id));
        if has_new_pick {
            return;
        }
        let is_done = matches!(outcome, ChangeOutcome::Applied | ChangeOutcome::Unchanged);
        if is_done {
            row.is_changed_by_hand = false;
            row.is_ticked = false;
            row.is_settled = true;
        }
        row.outcome = (*outcome != ChangeOutcome::Unchanged).then(|| RowOutcome {
            is_removal: matches!(planned.change, IconChange::RemoveFolderIcon { .. }),
            outcome: outcome.clone(),
        });
    }

    /// Every change made was noted, so the filters see what the folders have now.
    pub fn finish_changes(&mut self) {
        self.filter_rows();
    }

    /// The folder whose picker it is.
    pub fn picker_folder(&self, row: u64) -> Option<PathBuf> {
        let row = self.rows.iter().find(|own| own.picker.id() == row)?;
        Some(row.row.folder.clone())
    }

    /// The icon a row's picker has picked or predicted.
    pub fn chosen_icon(&self, picker: u64) -> Option<&PickerIcon> {
        let row = self.rows.iter().find(|row| row.picker.id() == picker)?;
        row.choice()
    }

    /// The icon with an ID, among those the rows have and offer.
    pub fn icon(&self, id: u64) -> Option<&PickerIcon> {
        self.rows.iter().find_map(|row| row.picker.icon(id))
    }

    /// Has the pictures of a file's icons drawn again, once it changed.
    pub fn redraw(&mut self, file: &Path) {
        for row in &mut self.rows {
            row.picker.redraw(file);
            if let Some(icon) = &mut row.icon {
                icon.redraw(file);
            }
        }
    }

    /// The folder's own icon with an ID.
    pub fn current_icon(&self, id: u64) -> Option<&FolderIconState> {
        let mut icons = self.rows.iter().filter_map(|row| row.icon.as_ref());
        icons.find(|icon| icon.id == id).map(|icon| &icon.state)
    }

    pub fn view(&mut self, target: IconTarget) -> BatchView {
        let shown = self.rows.iter_mut().filter(|row| row.is_shown);
        let rows: Vec<RowView> = shown.map(|row| row.view(target)).collect();
        let is_searched = |row: &&Row| row.search == RowSearch::Searched;
        let tickable = || self.shown_rows().filter(|row| row.can_tick());
        let ticked_count = tickable().filter(|row| row.is_ticked).count();
        let selected = self.selected.and_then(|id| {
            let row = self.rows.iter().find(|row| row.picker.id() == id)?;
            Some(row.picker.view())
        });
        BatchView {
            id: self.id,
            rows,
            count: self.rows.len(),
            with_icon_count: self.rows.iter().filter(|row| row.has_icon()).count(),
            filters: self.filters,
            filter_counts: self.filter_counts(),
            is_finding_rows: self.stage == Stage::FindingRows,
            is_searching: self.stage == Stage::Searching,
            is_cancelled: self.stage == Stage::Cancelled,
            searched_count: self.rows.iter().filter(is_searched).count(),
            ticked_rows: match ticked_count {
                0 => TickedRows::None,
                count if count == tickable().count() => TickedRows::All,
                _ => TickedRows::Some,
            },
            can_tick_any: tickable().next().is_some(),
            apply_count: self
                .shown_rows()
                .filter(|row| row.is_ticked && row.choice().is_some())
                .count(),
            remove_count: self.shown_rows().filter(|row| row.can_remove()).count(),
            selected,
        }
    }

    fn filter_counts(&self) -> FilterCounts {
        let count = |is_of_kind: fn(&Row) -> bool| {
            let rows = self.rows.iter().filter(|row| is_of_kind(row));
            rows.count()
        };
        FilterCounts {
            already_set: count(Row::has_working_icon),
            only_pictures: count(Row::has_only_pictures),
            no_match: count(Row::has_no_match),
        }
    }

    fn shown_rows(&self) -> impl Iterator<Item = &Row> {
        self.rows.iter().filter(|row| row.is_shown)
    }

    fn row_mut(&mut self, id: u64) -> Option<&mut Row> {
        self.rows.iter_mut().find(|row| row.picker.id() == id)
    }

    /// Hides the rows the filters leave out, with the selection when it was on one.
    fn filter_rows(&mut self) {
        for row in &mut self.rows {
            row.is_shown = self.shows_hidden || row.passes(self.filters);
        }
        self.select(self.selected);
    }
}

impl Row {
    fn new(row: BatchRow, library: usize, root: &Path, includes_shortcuts: bool) -> Self {
        let name = if row.shortcut.is_some() {
            row.name()
        } else {
            let path = row.folder.strip_prefix(root).unwrap_or(&row.folder);
            path.to_string_lossy().into_owned()
        };
        Self {
            picker: IconPicker::new(row.folder.clone(), includes_shortcuts),
            row,
            library,
            name,
            progress: Arc::default(),
            search: RowSearch::Searching,
            is_search_started: false,
            icon: None,
            is_ticked: false,
            is_changed_by_hand: false,
            is_settled: false,
            outcome: None,
            is_shown: true,
            link_check: None,
        }
    }

    fn choice(&self) -> Option<&PickerIcon> {
        self.picker.choice()
    }

    /// Whether the folder has an icon of its own, working or not.
    fn has_icon(&self) -> bool {
        let kind = self.icon.as_ref().map(|icon| icon.state.kind);
        kind.is_some_and(|kind| kind != FolderIconKind::None)
    }

    fn has_working_icon(&self) -> bool {
        self.icon
            .as_ref()
            .is_some_and(|icon| !icon.state.needs_icon())
    }

    /// Ticking needs something to do: an icon to set, or one to remove.
    fn can_tick(&self) -> bool {
        self.choice().is_some() || self.has_icon()
    }

    fn can_remove(&self) -> bool {
        self.is_ticked && self.has_icon()
    }

    fn tick(&mut self, is_ticked: bool) {
        if self.can_tick() && self.is_ticked != is_ticked {
            self.is_ticked = is_ticked;
            self.is_changed_by_hand = true;
        }
    }

    /// Folders without a working icon are proposed, and those keeping their own only shown. A tick changed by hand stays.
    fn tick_as_predicted(&mut self) {
        if !self.is_changed_by_hand && !self.is_settled {
            self.is_ticked = !self.has_working_icon() && self.picker.has_icons();
        }
    }

    fn has_only_pictures(&self) -> bool {
        self.search == RowSearch::Searched
            && !self.picker.has_user_choice()
            && self.picker.has_only_pictures()
    }

    fn has_no_match(&self) -> bool {
        self.search == RowSearch::Searched && self.choice().is_none()
    }

    fn passes(&self, filters: RowFilters) -> bool {
        (filters.already_set || !self.has_working_icon())
            && (filters.only_pictures || !self.has_only_pictures())
            && (filters.no_match || !self.has_no_match())
    }

    fn plan_set(&self) -> Option<PlannedChange> {
        let icon = self.choice()?.clone();
        Some(PlannedChange {
            picker: self.picker.id(),
            change: IconChange::SetFolderIcon {
                folder: self.row.folder.clone(),
                source: icon.source().clone(),
                shortcut: self.row.shortcut.clone(),
            },
            icon: Some(icon),
            joins_recent_icons: self.picker.has_user_choice(),
        })
    }

    fn plan_removal(&self) -> PlannedChange {
        PlannedChange {
            picker: self.picker.id(),
            change: IconChange::RemoveFolderIcon {
                folder: self.row.folder.clone(),
                shortcut: self.row.shortcut.clone(),
            },
            icon: None,
            joins_recent_icons: false,
        }
    }

    fn breaks_at_update(&mut self, target: IconTarget) -> bool {
        let Some(icon) = self.picker.choice() else {
            return false;
        };
        let source = icon.source();
        match self.link_check {
            Some((id, checked, breaks)) if id == icon.id && checked == target => breaks,
            _ => {
                let breaks = links_into_version_folder(&self.row.folder, source, target);
                self.link_check = Some((icon.id, target, breaks));
                breaks
            }
        }
    }

    fn view(&mut self, target: IconTarget) -> RowView {
        let breaks_at_update = self.breaks_at_update(target);
        RowView {
            id: self.picker.id(),
            library: self.library,
            name: self.name.clone(),
            folder: self.row.folder.clone(),
            is_shortcut: self.row.shortcut.is_some(),
            icon: self.icon.clone(),
            has_working_icon: self.has_working_icon(),
            new_icon: self.choice().map(|icon| RowIcon {
                id: icon.id,
                origin: if icon.recent.is_some() || icon.built.is_some() {
                    icon.name()
                } else {
                    icon.candidate.relative_path.to_string_lossy().into_owned()
                },
            }),
            search: self.search,
            is_ticked: self.is_ticked,
            can_tick: self.can_tick(),
            breaks_at_update,
            outcome: self.outcome.clone(),
        }
    }
}
