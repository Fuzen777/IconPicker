//! The open folder and its candidates. The UI names a candidate by its place in the list, never by path, so the page can't
//! make the app read a file it wasn't offered.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use icon_picker_core::folders::FolderIconState;
use icon_picker_core::icons::{IconSource, IconSourceKind, count_icons};
use icon_picker_core::shell::read_folder_target;
use serde::Serialize;
use ts_rs::TS;

/// Listing is only here to fill the grid: the real search ranks candidates and stops far sooner.
const MAXIMUM_CANDIDATES: usize = 20_000;
const MAXIMUM_DEPTH: usize = 6;

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CandidateView {
    pub name: String,
    pub kind: IconSourceKind,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SessionView {
    /// Changes with the list, so a thumbnail's address never means two pictures.
    pub generation: u32,
    pub folder: Option<PathBuf>,
    /// The folder's icon now, or none when the folder can't be read.
    pub icon: Option<FolderIconState>,
    pub candidates: Vec<CandidateView>,
}

#[derive(Default)]
struct Content {
    generation: u32,
    folder: Option<PathBuf>,
    candidates: Vec<IconSource>,
}

#[derive(Default)]
pub struct Session(Mutex<Content>);

impl Session {
    fn lock(&self) -> MutexGuard<'_, Content> {
        // Nothing leaves the content half-changed, so a panic elsewhere doesn't spoil it.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Opens a folder, or the one a shortcut leads to. Gives none when it isn't there.
    pub fn open_folder(&self, path: PathBuf) -> Option<SessionView> {
        let folder = read_folder_target(&path).unwrap_or(path);
        if !folder.is_dir() {
            return None;
        }
        let mut candidates = Vec::new();
        list_candidates(&folder, 1, &mut candidates);
        let mut content = self.lock();
        content.generation += 1;
        content.folder = Some(folder);
        content.candidates = candidates;
        drop(content);
        Some(self.view())
    }

    /// Puts icon files first among the open folder's candidates. Gives none when no file holds an icon.
    pub fn add_files(&self, files: Vec<PathBuf>) -> Option<SessionView> {
        let mut candidates: Vec<_> = files.into_iter().filter_map(to_source).collect();
        if candidates.is_empty() {
            return None;
        }
        let mut content = self.lock();
        content.generation += 1;
        candidates.append(&mut content.candidates);
        content.candidates = candidates;
        drop(content);
        Some(self.view())
    }

    pub fn view(&self) -> SessionView {
        let content = self.lock();
        let candidates = content.candidates.iter().map(|source| CandidateView {
            name: source
                .path
                .file_name()
                .map_or_else(String::new, |name| name.to_string_lossy().into_owned()),
            kind: source.kind,
        });
        SessionView {
            generation: content.generation,
            folder: content.folder.clone(),
            icon: content
                .folder
                .as_deref()
                .and_then(|folder| FolderIconState::read(folder).ok()),
            candidates: candidates.collect(),
        }
    }

    /// The candidate at an index, if the list is still the one the UI knows.
    pub fn candidate(&self, generation: u32, index: usize) -> Option<IconSource> {
        let content = self.lock();
        (content.generation == generation)
            .then(|| content.candidates.get(index).cloned())
            .flatten()
    }

    /// The open folder, and the candidate to give it.
    pub fn target(
        &self,
        candidate: Option<usize>,
    ) -> Result<(PathBuf, Option<IconSource>), String> {
        let content = self.lock();
        let folder = content.folder.clone().ok_or("No folder is open.")?;
        let source = match candidate {
            Some(index) => Some(
                content
                    .candidates
                    .get(index)
                    .cloned()
                    .ok_or("No such icon.")?,
            ),
            None => None,
        };
        Ok((folder, source))
    }
}

/// None for a file that can't hold an icon, or a program or library that holds none.
fn to_source(path: PathBuf) -> Option<IconSource> {
    let kind = IconSourceKind::of_file(&path)?;
    let has_icon = kind != IconSourceKind::Module || count_icons(&path) > 0;
    has_icon.then(|| IconSource::new(path, kind))
}

fn list_candidates(folder: &Path, depth: usize, candidates: &mut Vec<IconSource>) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    let mut folders = Vec::new();
    for entry in entries.flatten() {
        // Links aren't followed: one could lead back here.
        match entry.file_type() {
            Ok(kind) if kind.is_dir() => folders.push(entry.path()),
            Ok(kind) if kind.is_file() => candidates.extend(to_source(entry.path())),
            _ => {}
        }
        if candidates.len() >= MAXIMUM_CANDIDATES {
            return;
        }
    }
    if depth < MAXIMUM_DEPTH {
        for folder in folders {
            list_candidates(&folder, depth + 1, candidates);
        }
    }
}
