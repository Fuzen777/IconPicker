//! The icons offered for one folder and which one is picked: what its search found, best first, under the icons added by
//! hand. Single has one picker, and each row of Batch one of its own.
//!
//! Whoever holds a picker runs its folder's search, and stops it once an icon is picked by hand.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, LazyLock};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;
use ts_rs::TS;

use crate::builder::BuiltOrigin;
use crate::folders::{FolderIconState, path_inside_folder};
use crate::icons::{
    IconSource, IconSourceError, IconSourceKind, create_icon_file, read_icon_sizes,
};
use crate::search::IconCandidate;
use crate::storage::{RecentIcon, RecentIconStore};

/// How many icons show before Show All.
pub const FIRST_PAGE_LENGTH: usize = 50;

/// The largest size in a built icon.
const BUILT_ICON_SIZE: u32 = 256;

/// A number nothing else has, not even in an earlier run of the app: pictures are addressed by it, and the web view keeps
/// those it drew.
pub fn next_id() -> u64 {
    // Microseconds since 1970, which JavaScript's numbers hold exactly until the year 2255.
    static NEXT: LazyLock<AtomicU64> = LazyLock::new(|| {
        let now = SystemTime::now().duration_since(UNIX_EPOCH);
        AtomicU64::new(now.map_or(1, |elapsed| elapsed.as_micros() as u64))
    });
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// The icon a folder has, whose picture is addressed by its ID.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CurrentIcon {
    #[ts(type = "number")]
    pub id: u64,
    pub state: FolderIconState,
}

impl CurrentIcon {
    pub fn new(state: FolderIconState) -> Self {
        Self {
            id: next_id(),
            state,
        }
    }

    /// Has the picture drawn again when it comes from a file that changed.
    pub fn redraw(&mut self, file: &Path) {
        let is_from_file = |path: &PathBuf| path.as_os_str().eq_ignore_ascii_case(file);
        if self.state.icon_path.as_ref().is_some_and(is_from_file) {
            self.id = next_id();
        }
    }
}

/// An icon that can be picked. The UI names it by its ID, never by path.
#[derive(Clone)]
pub struct PickerIcon {
    pub id: u64,
    pub candidate: IconCandidate,
    /// For one of the recent icons, what the list says about it.
    pub recent: Option<RecentIcon>,
    /// For an icon built in the app, what it was made from.
    pub built: Option<Arc<BuiltOrigin>>,
}

impl PickerIcon {
    pub fn new(candidate: IconCandidate) -> Self {
        Self {
            id: next_id(),
            candidate,
            recent: None,
            built: None,
        }
    }

    /// An icon built in the app, or saved in My Icons, whose finished .ico is among the app's data.
    pub fn from_built(path: PathBuf, origin: BuiltOrigin) -> Self {
        let source = IconSource {
            is_app_data: true,
            ..IconSource::new(path, IconSourceKind::IconFile)
        };
        let candidate = Self::app_data_candidate(source, BUILT_ICON_SIZE);
        Self {
            built: Some(Arc::new(origin)),
            ..Self::new(candidate)
        }
    }

    fn app_data_candidate(source: IconSource, size: u32) -> IconCandidate {
        let path = source.path.clone();
        IconCandidate {
            source,
            file_size: path.metadata().map_or(0, |file| file.len()),
            relative_path: path,
            depth: 0,
            width: size,
            height: size,
            product_name: None,
            shortcut: None,
        }
    }

    pub fn source(&self) -> &IconSource {
        &self.candidate.source
    }

    /// The file's name, a built icon's own, or the one a recent icon had when it was applied.
    pub fn name(&self) -> String {
        match (&self.built, &self.recent) {
            (Some(built), _) => built.name.clone(),
            (None, Some(recent)) => recent.name.clone(),
            (None, None) => file_name(&self.candidate.relative_path),
        }
    }

    /// What the builder calls an icon made from it. A recent icon's own file is named after what it holds.
    pub fn name_without_extension(&self) -> String {
        let name = self.name();
        let is_built = matches!(&self.recent, Some(recent) if recent.source_path.is_none());
        if is_built || self.built.is_some() {
            return name;
        }
        let stem = Path::new(&name).file_stem().unwrap_or_default();
        stem.to_string_lossy().into_owned()
    }

    /// The recent icons, most recent first. One already in `known` keeps its ID, so its picture isn't drawn again.
    pub fn list_recent(store: &RecentIconStore, known: &[Self]) -> Vec<Self> {
        let is_known = |icon: &Self, id: &str| icon.recent.as_ref().is_some_and(|own| own.id == id);
        let icons = store.list().into_iter().map(|recent| {
            let path = store.icon_path(&recent.id);
            let source = IconSource {
                is_app_data: true,
                ..IconSource::new(path, IconSourceKind::IconFile)
            };
            let sizes = read_icon_sizes(&source).unwrap_or_default();
            let largest = sizes.iter().map(|size| size.0.max(size.1)).max();
            let known = known.iter().find(|icon| is_known(icon, &recent.id));
            Self {
                id: known.map_or_else(next_id, |icon| icon.id),
                candidate: Self::app_data_candidate(source, largest.unwrap_or(0)),
                recent: Some(recent),
                built: None,
            }
        });
        icons.collect()
    }

    /// Puts the icon first among the recent ones, as the finished .ico a folder got.
    pub fn remember(&self, store: &RecentIconStore) -> Result<(), IconSourceError> {
        let icon_file = create_icon_file(self.source())?;
        let source_path = match (&self.built, &self.recent) {
            (Some(_), _) => None,
            (None, Some(recent)) => recent.source_path.as_deref(),
            (None, None) => Some(self.origin()),
        };
        store.add(&icon_file, &self.name(), source_path)?;
        Ok(())
    }

    /// The file it was found as: the shortcut, for an icon a shortcut shows.
    fn origin(&self) -> &Path {
        let shortcut = self.candidate.shortcut.as_deref();
        shortcut.unwrap_or(&self.source().path)
    }

    pub fn view(&self) -> IconView {
        let candidate = &self.candidate;
        let source = &candidate.source;
        let (badge, origin) = match (&self.built, &self.recent) {
            (Some(built), _) => {
                let is_saved = built.saved_icon.is_some();
                (IconBadge::Mine, IconOrigin::Built { is_saved })
            }
            (None, Some(recent)) => {
                let badge = match &recent.source_path {
                    Some(path) => IconBadge::of(path, IconSourceKind::of_file(path)),
                    None => IconBadge::Mine,
                };
                let path = recent.source_path.clone();
                let path = path.unwrap_or_else(|| PathBuf::from(&recent.name));
                (badge, IconOrigin::Recent { path })
            }
            (None, None) => {
                let path = candidate.relative_path.clone();
                let origin = match &candidate.shortcut {
                    Some(_) => IconOrigin::Shortcut {
                        path,
                        icon_file: source.path.clone(),
                    },
                    None => IconOrigin::File { path },
                };
                (IconBadge::of(self.origin(), Some(source.kind)), origin)
            }
        };
        IconView {
            id: self.id,
            name: self.name(),
            badge,
            origin,
            detail: match source.kind {
                IconSourceKind::Image => IconDetail::Picture {
                    width: candidate.width,
                    height: candidate.height,
                },
                IconSourceKind::Vector => IconDetail::Scalable,
                IconSourceKind::Module | IconSourceKind::IconFile => IconDetail::Icon {
                    size: candidate.width,
                    number: (source.icon_index > 0).then_some(source.icon_index + 1),
                },
            },
        }
    }
}

fn file_name(path: &Path) -> String {
    let name = path.file_name().unwrap_or(path.as_os_str());
    name.to_string_lossy().into_owned()
}

/// What an icon was found in, as its tile says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum IconBadge {
    Exe,
    Dll,
    Ico,
    Image,
    Svg,
    Lnk,
    Url,
    /// Built in the app.
    Mine,
}

impl IconBadge {
    fn of(path: &Path, kind: Option<IconSourceKind>) -> Self {
        let extension = path.extension().unwrap_or_default().to_ascii_lowercase();
        match (extension.to_str(), kind) {
            (Some("url"), _) => Self::Url,
            (Some("lnk"), _) => Self::Lnk,
            (Some("dll"), Some(IconSourceKind::Module)) => Self::Dll,
            (_, Some(IconSourceKind::Module)) => Self::Exe,
            (_, Some(IconSourceKind::IconFile)) => Self::Ico,
            (_, Some(IconSourceKind::Vector)) => Self::Svg,
            _ => Self::Image,
        }
    }
}

/// The line under an icon's name. Sizes are in pixels.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase", tag = "type")]
#[ts(export)]
pub enum IconDetail {
    Picture {
        width: u32,
        height: u32,
    },
    /// An SVG.
    Scalable,
    Icon {
        size: u32,
        /// Which of an executable's icons it is, from the second on.
        number: Option<i32>,
    },
}

/// Where an icon comes from. Paths start at the folder for files inside it, and are full otherwise.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "type"
)]
#[ts(export)]
pub enum IconOrigin {
    File {
        path: PathBuf,
    },
    Shortcut {
        path: PathBuf,
        icon_file: PathBuf,
    },
    /// Built in the app, and in My Icons too when `is_saved`.
    Built {
        is_saved: bool,
    },
    /// The file it was applied from, which may be gone since, or its name when it was built in the app.
    Recent {
        path: PathBuf,
    },
}

/// A tile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct IconView {
    #[ts(type = "number")]
    pub id: u64,
    pub name: String,
    pub badge: IconBadge,
    pub detail: IconDetail,
    pub origin: IconOrigin,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PickerView {
    #[ts(type = "number")]
    pub id: u64,
    /// The icons to show, which can be fewer than there are.
    pub icons: Vec<IconView>,
    pub count: usize,
    #[ts(type = "number | null")]
    pub choice: Option<u64>,
    pub is_searching: bool,
    /// The search stopped before its end, for an icon picked by hand.
    pub is_search_stopped: bool,
    /// The folder wasn't searched to the end, for a search of several folders that was cancelled.
    pub is_search_cancelled: bool,
    pub includes_shortcuts: bool,
    /// The file whose own icons show, instead of the folder's.
    pub module: Option<String>,
    /// The files last added that gave no icon.
    pub files_without_icon: Vec<String>,
}

struct Module {
    name: String,
    icons: Vec<PickerIcon>,
}

pub struct IconPicker {
    id: u64,
    folder: PathBuf,
    icons: Vec<PickerIcon>,
    module: Option<Module>,
    choice: Option<PickerIcon>,
    /// Picked by hand, so no longer a prediction.
    has_user_choice: bool,
    is_searching: bool,
    is_search_stopped: bool,
    is_search_cancelled: bool,
    includes_shortcuts: bool,
    shows_all: bool,
    files_without_icon: Vec<String>,
}

impl IconPicker {
    /// A picker whose folder is being searched.
    pub fn new(folder: PathBuf, includes_shortcuts: bool) -> Self {
        Self {
            id: next_id(),
            folder,
            icons: Vec::new(),
            module: None,
            choice: None,
            has_user_choice: false,
            is_searching: true,
            is_search_stopped: false,
            is_search_cancelled: false,
            includes_shortcuts,
            shows_all: false,
            files_without_icon: Vec::new(),
        }
    }

    pub fn id(&self) -> u64 {
        self.id
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    pub fn choice(&self) -> Option<&PickerIcon> {
        self.choice.as_ref()
    }

    /// Has the pictures of a file's icons drawn again, once it changed.
    pub fn redraw(&mut self, file: &Path) {
        let mut new_ids = HashMap::new();
        let module_icons = self.module.iter_mut().flat_map(|module| &mut module.icons);
        let icons = self.icons.iter_mut().chain(module_icons);
        for icon in icons.chain(&mut self.choice) {
            if icon.source().path.as_os_str().eq_ignore_ascii_case(file) {
                // The choice is also in the list, under the same ID.
                icon.id = *new_ids.entry(icon.id).or_insert_with(next_id);
            }
        }
    }

    pub fn has_user_choice(&self) -> bool {
        self.has_user_choice
    }

    /// The icon with an ID, among all those offered.
    pub fn icon(&self, id: u64) -> Option<&PickerIcon> {
        let module_icons = self.module.iter().flat_map(|module| &module.icons);
        let mut icons = self.icons.iter().chain(module_icons).chain(&self.choice);
        icons.find(|icon| icon.id == id)
    }

    /// Takes what the search found, and picks the best as a prediction. A search can end just as an icon is picked by hand:
    /// the pick wins, and what was added by hand stays on top.
    pub fn finish_search(&mut self, found: Vec<IconCandidate>) {
        self.is_searching = false;
        for candidate in found {
            if !self
                .icons
                .iter()
                .any(|icon| *icon.source() == candidate.source)
            {
                self.icons.push(PickerIcon::new(candidate));
            }
        }
        self.predict();
    }

    /// The search was stopped, and the picker keeps what was added by hand.
    pub fn stop_search(&mut self) {
        self.is_searching = false;
        self.is_search_stopped = true;
    }

    /// The search was cancelled along with others, and not for this folder's sake.
    pub fn cancel_search(&mut self) {
        self.is_searching = false;
        self.is_search_cancelled = true;
    }

    /// Whether anything can be predicted: an icon hidden with the shortcuts doesn't count.
    pub fn has_icons(&self) -> bool {
        self.icons.iter().any(|icon| self.passes_filter(icon))
    }

    /// Whether every icon that can be predicted is a picture or an SVG, which usually means no app inside.
    pub fn has_only_pictures(&self) -> bool {
        let mut icons = self.icons.iter().filter(|icon| self.passes_filter(icon));
        self.has_icons() && icons.all(|icon| icon.source().kind.is_converted())
    }

    /// Picks an icon by hand. Gives whether the pick changed.
    pub fn pick(&mut self, id: u64) -> bool {
        let Some(icon) = self.icon(id).cloned() else {
            return false;
        };
        if self.module.is_some() {
            self.keep_on_top(icon.clone());
        }
        self.choose(icon)
    }

    /// Adds every icon the files offer on top, in order, and picks the first. Each file comes with its icons, as
    /// `inspect_file` gives them. Gives whether the pick changed.
    pub fn add_files(&mut self, files: Vec<(PathBuf, Vec<IconCandidate>)>) -> bool {
        self.files_without_icon.clear();
        let mut added = Vec::new();
        for (path, candidates) in files {
            if candidates.is_empty() {
                self.files_without_icon.push(file_name(&path));
            }
            added.extend(candidates.into_iter().map(PickerIcon::new));
        }
        let Some(first) = added.first().cloned() else {
            return false;
        };
        for icon in added.into_iter().rev() {
            self.keep_on_top(icon);
        }
        self.module = None;
        self.choose(first)
    }

    /// Takes a file chosen with Browse: its icon is picked, or shown to pick from when it holds several. Gives whether the
    /// pick changed.
    pub fn browse(&mut self, path: PathBuf, candidates: Vec<IconCandidate>) -> bool {
        if candidates.len() < 2 {
            return self.add_files(vec![(path, candidates)]);
        }
        self.files_without_icon.clear();
        self.module = Some(Module {
            name: file_name(&path),
            icons: candidates.into_iter().map(PickerIcon::new).collect(),
        });
        false
    }

    /// Picks an icon from elsewhere in the app, such as a recent one, and keeps it on top. Gives whether the pick changed.
    pub fn pick_from_elsewhere(&mut self, icon: PickerIcon) -> bool {
        self.files_without_icon.clear();
        self.keep_on_top(icon.clone());
        self.module = None;
        self.choose(icon)
    }

    /// Goes back from a file's icons to the folder's.
    pub fn leave_module(&mut self) {
        self.module = None;
    }

    pub fn show_all(&mut self) {
        self.shows_all = true;
    }

    pub fn forget_files_without_icon(&mut self) {
        self.files_without_icon.clear();
    }

    /// Lists the icons shortcuts show, or hides them. The prediction follows; an icon picked by hand stays.
    pub fn include_shortcuts(&mut self, includes_shortcuts: bool) {
        self.includes_shortcuts = includes_shortcuts;
        self.predict();
    }

    pub fn view(&self) -> PickerView {
        let icons: Vec<&PickerIcon> = match &self.module {
            Some(module) => module.icons.iter().collect(),
            None => self
                .icons
                .iter()
                .filter(|icon| self.is_listed(icon))
                .collect(),
        };
        let shows_all = self.shows_all || self.module.is_some();
        let shown_count = if shows_all {
            icons.len()
        } else {
            FIRST_PAGE_LENGTH
        };
        PickerView {
            id: self.id,
            count: icons.len(),
            icons: icons
                .into_iter()
                .take(shown_count)
                .map(PickerIcon::view)
                .collect(),
            choice: self.choice.as_ref().map(|icon| icon.id),
            is_searching: self.is_searching,
            is_search_stopped: self.is_search_stopped,
            is_search_cancelled: self.is_search_cancelled,
            includes_shortcuts: self.includes_shortcuts,
            module: self.module.as_ref().map(|module| module.name.clone()),
            files_without_icon: self.files_without_icon.clone(),
        }
    }

    fn predict(&mut self) {
        if !self.has_user_choice {
            let best = self.icons.iter().find(|icon| self.passes_filter(icon));
            self.choice = best.cloned();
        }
    }

    fn choose(&mut self, icon: PickerIcon) -> bool {
        if self.choice.as_ref().is_some_and(|own| own.id == icon.id) {
            return false;
        }
        self.choice = Some(icon);
        self.has_user_choice = true;
        true
    }

    fn keep_on_top(&mut self, icon: PickerIcon) {
        self.icons.retain(|other| other.source() != icon.source());
        self.icons.insert(0, icon);
    }

    fn is_listed(&self, icon: &PickerIcon) -> bool {
        let is_picked = || self.choice.as_ref().is_some_and(|own| own.id == icon.id);
        self.passes_filter(icon) || (self.has_user_choice && is_picked())
    }

    /// A shortcut from outside the folder was added on purpose, so it always shows.
    fn passes_filter(&self, icon: &PickerIcon) -> bool {
        let shortcut = icon.candidate.shortcut.as_deref();
        self.includes_shortcuts
            || shortcut.is_none_or(|path| path_inside_folder(path, &self.folder).is_none())
    }
}
