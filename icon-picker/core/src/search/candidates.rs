//! Finds and ranks every icon a folder could take from the files inside it.

use std::collections::HashSet;
use std::path::Path;

use super::candidate::IconCandidate;
use super::listing::{FolderEntry, FolderListing};
use super::names::{FolderNames, NameHints, split_file_name};
use super::ranking::{ListingDetails, rank, sort_by_listing};
use super::rules::{is_ignored_exe, is_skipped_candidate_folder};
use super::version_info::read_product_name;
use crate::folders::path_inside_folder;
use crate::icons::{
    IconSource, IconSourceKind, SvgFile, has_visible_pixels, list_icons, read_icon_sizes,
    read_picture_size,
};
use crate::progress::{Cancelled, TaskProgress};
use crate::shell::{is_shortcut, read_shortcut_icon};

/// Only the best files by name, type and depth are opened; game asset folders can hold thousands of images.
const OPENED_FILE_LIMIT: usize = 500;

/// Apps hold hundreds of interface SVGs, so fewer of them are opened.
pub const OPENED_VECTOR_LIMIT: usize = 100;

/// A vector is sharp at any size, so it reports its box scaled to this many pixels on its longest side: a square SVG ranks
/// with the sharpest square pictures.
pub const VECTOR_SIZE: u32 = 1024;

/// The vectors among this many first candidates (the picker's first page) are drawn once, to drop those that show nothing.
const CHECKED_CANDIDATE_COUNT: usize = 50;

/// Larger SVGs are left out: icons are small, and big drawings are slow to render.
pub const MAXIMUM_SEARCHED_SVG_SIZE: u64 = 1024 * 1024;

const MAXIMUM_ICONS_PER_MODULE: usize = 20;
const MINIMUM_IMAGE_SIZE: u32 = 16;

/// The folder's candidates from everything below it, best first. `folder_names` are the names a file named like the folder
/// may carry.
pub fn find_candidates(
    folder: &Path,
    folder_names: &[String],
    progress: &TaskProgress,
) -> Result<Vec<IconCandidate>, Cancelled> {
    let names = FolderNames::new(folder_names);
    let mut files = Vec::new();
    progress.step()?;
    list_files(FolderListing::read(folder), 0, &names, progress, &mut files)?;
    sort_by_listing(&mut files, &names, |file| ListingDetails {
        path: &file.entry.path,
        kind: file.kind,
        depth: file.depth,
        size: file.entry.size,
    });
    let mut vector_count = 0;
    files.retain(|file| {
        let is_vector = file.kind == IconSourceKind::Vector;
        vector_count += usize::from(is_vector);
        !is_vector || vector_count <= OPENED_VECTOR_LIMIT
    });
    files.truncate(OPENED_FILE_LIMIT);

    let mut candidates = Vec::new();
    for file in &files {
        progress.step()?;
        candidates.extend(open_file(file, folder, MAXIMUM_ICONS_PER_MODULE));
    }
    let ranked = remove_repeated_shortcuts(rank(candidates, &names));
    remove_empty_vectors(ranked, progress)
}

/// The candidates one file offers: each icon of an executable, the icon a shortcut shows, or the file itself. Empty when it
/// can't be read.
pub fn inspect_file(path: &Path, folder: &Path) -> Vec<IconCandidate> {
    let kind = if is_shortcut(path) {
        Some(IconSourceKind::Module)
    } else {
        IconSourceKind::of_file(path)
    };
    let (Some(kind), true, Ok(entry)) =
        (kind, path.is_file(), FolderEntry::read(path.to_path_buf()))
    else {
        return Vec::new();
    };
    let depth =
        path_inside_folder(path, folder).map_or(0, |inside| inside.components().count() - 1);
    open_file(&ListedFile { entry, kind, depth }, folder, usize::MAX)
}

struct ListedFile {
    entry: FolderEntry,
    /// A shortcut is listed as an executable, the kind most lead to: what it really shows is only known once it is read.
    kind: IconSourceKind,
    depth: usize,
}

fn list_files(
    listing: FolderListing,
    depth: usize,
    folder_names: &FolderNames,
    progress: &TaskProgress,
    found: &mut Vec<ListedFile>,
) -> Result<(), Cancelled> {
    found.extend(listing.files.into_iter().filter_map(|entry| {
        let kind = candidate_kind(&entry, folder_names)?;
        Some(ListedFile { entry, kind, depth })
    }));
    for subfolder in listing.folders {
        if is_skipped_candidate_folder(&subfolder) {
            continue;
        }
        progress.step()?;
        let listing = FolderListing::read(&subfolder.path);
        if !listing.is_repository() {
            list_files(listing, depth + 1, folder_names, progress, found)?;
        }
    }
    Ok(())
}

/// None for a file that can't be a candidate, by what its folder's listing says.
fn candidate_kind(file: &FolderEntry, folder_names: &FolderNames) -> Option<IconSourceKind> {
    let is_shortcut = is_shortcut(&file.path);
    let kind = if is_shortcut {
        IconSourceKind::Module
    } else {
        IconSourceKind::of_file(&file.path)?
    };
    // A cloud file would be downloaded just to be looked at.
    if file.is_cloud_placeholder() || file.is_hidden_system() {
        return None;
    }
    let is_kept = match kind {
        IconSourceKind::Vector => file.size <= MAXIMUM_SEARCHED_SVG_SIZE,
        // Shortcuts to uninstallers, setups and other helpers are left out, like the helpers themselves.
        IconSourceKind::Module if is_ignored_exe(&file.name) => false,
        // Libraries hold icons too, but a game folder has hundreds of them. Only one named exactly like the folder is
        // searched: apps started through dotnet keep their icon there (kMapViewer.dll).
        IconSourceKind::Module => {
            is_shortcut
                || split_file_name(&file.path).1.eq_ignore_ascii_case("exe")
                || folder_names.rank(&file.path, NameHints::default()) == 0
        }
        IconSourceKind::IconFile | IconSourceKind::Image => true,
    };
    is_kept.then_some(kind)
}

fn open_file(file: &ListedFile, folder: &Path, maximum_icons: usize) -> Vec<IconCandidate> {
    let path = &file.entry.path;
    let relative_path = path_inside_folder(path, folder).unwrap_or_else(|| path.clone());
    let candidate = |source, file_size, (width, height)| IconCandidate {
        source,
        relative_path: relative_path.clone(),
        depth: file.depth,
        file_size,
        width,
        height,
        product_name: None,
        shortcut: None,
    };
    if is_shortcut(path) {
        let Some((source, file_size, size)) = open_shortcut(path) else {
            return Vec::new();
        };
        let product_name = module_product_name(&source);
        return vec![IconCandidate {
            product_name,
            shortcut: Some(path.clone()),
            ..candidate(source, file_size, size)
        }];
    }
    let source = IconSource::new(path.clone(), file.kind);
    if file.kind != IconSourceKind::Module {
        let size = read_size(&source);
        return size
            .map(|size| candidate(source, file.entry.size, size))
            .into_iter()
            .collect();
    }
    let icons = list_icons(path, maximum_icons);
    if icons.is_empty() {
        return Vec::new();
    }
    let product_name = module_product_name(&source);
    icons
        .into_iter()
        // Some executables carry 1 px placeholder icons, which would only show as empty tiles.
        .filter(|icon| icon.largest_size >= MINIMUM_IMAGE_SIZE)
        .map(|icon| IconCandidate {
            product_name: product_name.clone(),
            ..candidate(
                IconSource {
                    icon_index: icon.index,
                    ..source.clone()
                },
                file.entry.size,
                (icon.largest_size, icon.largest_size),
            )
        })
        .collect()
}

/// The file a shortcut's icon comes from, with its size in bytes and the icon's in pixels.
fn open_shortcut(shortcut: &Path) -> Option<(IconSource, u64, (u32, u32))> {
    let icon = read_shortcut_icon(shortcut)?;
    let file = FolderEntry::read(icon.path).ok()?;
    // A shortcut can't point at a picture, so any other file is read as an .exe or .dll (including .icl icon libraries).
    let kind = IconSourceKind::of_file(&file.path).unwrap_or(IconSourceKind::Module);
    let is_module = kind == IconSourceKind::Module;
    if file.is_cloud_placeholder() || (is_module && is_ignored_exe(&file.name)) {
        return None;
    }
    let source = IconSource {
        icon_index: if is_module { icon.icon_index } else { 0 },
        ..IconSource::new(file.path, kind)
    };
    let size = read_size(&source)?;
    Some((source, file.size, size))
}

fn module_product_name(source: &IconSource) -> Option<String> {
    (source.kind == IconSourceKind::Module)
        .then(|| read_product_name(&source.path))
        .flatten()
}

/// The size a file is ranked by, or none when it can't be read or is too small to be an icon.
fn read_size(source: &IconSource) -> Option<(u32, u32)> {
    match source.kind {
        IconSourceKind::Module => {
            let sizes = read_icon_sizes(source)?;
            let largest = sizes.iter().map(|size| size.0.max(size.1)).max()?;
            (largest >= MINIMUM_IMAGE_SIZE).then_some((largest, largest))
        }
        IconSourceKind::IconFile => {
            let sizes = read_icon_sizes(source)?;
            let width = sizes.iter().map(|size| size.0).max()?;
            let height = sizes.iter().map(|size| size.1).max()?;
            Some((width, height))
        }
        IconSourceKind::Vector => {
            let vector = SvgFile::read_box(&source.path)?;
            let scale = f64::from(VECTOR_SIZE) / f64::from(vector.width.max(vector.height));
            let scaled = |side: f32| ((f64::from(side) * scale).round_ties_even() as u32).max(1);
            Some((scaled(vector.width), scaled(vector.height)))
        }
        IconSourceKind::Image => read_picture_size(&source.path)
            .filter(|(width, height)| *width.min(height) >= MINIMUM_IMAGE_SIZE),
    }
}

/// A shortcut to an icon the search found anyway only repeats its tile, so the file's own tile is kept. Among shortcuts
/// showing the same icon, the best ranked is kept.
fn remove_repeated_shortcuts(mut ranked: Vec<IconCandidate>) -> Vec<IconCandidate> {
    let icon_key = |candidate: &IconCandidate| {
        let path = candidate.source.path.to_string_lossy().to_lowercase();
        (path, candidate.source.icon_index)
    };
    let mut shown: HashSet<_> = ranked
        .iter()
        .filter(|candidate| candidate.shortcut.is_none())
        .map(icon_key)
        .collect();
    ranked.retain(|candidate| candidate.shortcut.is_none() || shown.insert(icon_key(candidate)));
    ranked
}

/// An SVG's size, read from its first element, doesn't tell whether it draws anything (sprite sheets, SVG fonts, templates
/// waiting for a color), so those on the first page are drawn once and dropped when nothing shows. Further down they stay
/// unchecked: drawing them all would slow the search, and applying one that shows nothing fails with a reason.
fn remove_empty_vectors(
    ranked: Vec<IconCandidate>,
    progress: &TaskProgress,
) -> Result<Vec<IconCandidate>, Cancelled> {
    let mut kept = Vec::with_capacity(ranked.len());
    for candidate in ranked {
        if kept.len() < CHECKED_CANDIDATE_COUNT && candidate.source.kind == IconSourceKind::Vector {
            progress.step()?;
            let svg = SvgFile::load(&candidate.source.path);
            if !svg.is_some_and(|svg| has_visible_pixels(&svg)) {
                continue;
            }
        }
        kept.push(candidate);
    }
    Ok(kept)
}
