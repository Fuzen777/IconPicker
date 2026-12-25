//! Finds game and app folders.

use std::ops::ControlFlow;
use std::path::{Path, PathBuf};

use super::listing::{FolderEntry, FolderListing, folder_name};
use super::names::split_file_name;
use super::rules::{folders_to_search, is_bin_style_folder, is_drive_root, is_ignored_exe};
use crate::icons::count_icons;
use crate::progress::{Cancelled, TaskProgress};

/// A game or app folder found by the deep search.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct AppFolder {
    /// Holds the executable, directly or in bin-style subfolders.
    pub folder: PathBuf,
    /// A folder above it whose only app this is: `Game\Release\game.exe` gives Game its icon too.
    pub outer_folder: Option<PathBuf>,
}

/// Whether the folder holds an .exe with an icon, directly or in a bin-style subfolder.
pub(super) fn is_app_folder(folder: &Path) -> bool {
    visit_exes(folder, &FolderListing::read(folder), &mut |exe| {
        if count_icons(&exe.path) > 0 {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    })
    .is_break()
}

/// The .exe files with an icon in the folder and its bin-style subfolders: the least deep first, and among those the one named
/// like the folder.
pub fn patchable_exes(folder: &Path) -> Vec<PathBuf> {
    let mut exes = Vec::new();
    let _ = visit_exes(folder, &FolderListing::read(folder), &mut |exe| {
        if count_icons(&exe.path) > 0 {
            exes.push(exe.path.clone());
        }
        ControlFlow::Continue(())
    });
    let name = folder_name(folder).to_lowercase();
    exes.sort_by_cached_key(|exe| {
        let stem = exe.file_stem().unwrap_or_default().to_string_lossy();
        (exe.components().count(), stem.to_lowercase() != name)
    });
    exes
}

/// Walks down from a folder and stops at each game or app folder: one with an .exe. Other folders are only searched deeper.
pub(super) fn find_app_folders(
    folder: &Path,
    progress: &TaskProgress,
) -> Result<Vec<AppFolder>, Cancelled> {
    let mut found = Vec::new();
    progress.step()?;
    let listing = FolderListing::read(folder);
    search(folder, listing, true, progress, &mut found)?;
    Ok(found)
}

fn search(
    folder: &Path,
    listing: FolderListing,
    can_be_outer_folder: bool,
    progress: &TaskProgress,
    found: &mut Vec<AppFolder>,
) -> Result<(), Cancelled> {
    if has_exe(folder, &listing) {
        found.push(AppFolder {
            folder: folder.to_path_buf(),
            outer_folder: None,
        });
        // Steam is an app holding games, so its library is still searched. The library folder itself never takes a game's
        // icon, even when it holds a single game.
        let steam_library = folder.join(r"steamapps\common");
        if steam_library.is_dir() {
            progress.step()?;
            let listing = FolderListing::read(&steam_library);
            search(&steam_library, listing, false, progress, found)?;
        }
        return Ok(());
    }
    let first_found = found.len();
    for subfolder in folders_to_search(folder, listing.folders) {
        progress.step()?;
        let listing = FolderListing::read(&subfolder.path);
        // A repository counts when its app sits at its top (a downloaded tool); deeper .exe files are build outputs, so it
        // isn't searched further.
        if !listing.is_repository() || has_exe(&subfolder.path, &listing) {
            search(&subfolder.path, listing, true, progress, found)?;
        }
    }
    // This runs on the way back up, so the outermost folder holding a single app wins. Drives can't take a folder icon.
    if can_be_outer_folder
        && !is_drive_root(folder)
        && let [only_app] = &mut found[first_found..]
    {
        only_app.outer_folder = Some(folder.to_path_buf());
    }
    Ok(())
}

fn has_exe(folder: &Path, listing: &FolderListing) -> bool {
    visit_exes(folder, listing, &mut |_| ControlFlow::Break(())).is_break()
}

/// Calls `visit` for each .exe that can give the folder its icon: directly in it, then in its bin-style subfolders.
fn visit_exes(
    folder: &Path,
    listing: &FolderListing,
    visit: &mut impl FnMut(&FolderEntry) -> ControlFlow<()>,
) -> ControlFlow<()> {
    let exes = listing.files.iter().filter(|file| {
        split_file_name(&file.path).1.eq_ignore_ascii_case("exe")
            && !is_ignored_exe(&file.name)
            // It would be downloaded just to read its icon.
            && !file.is_cloud_placeholder()
    });
    for exe in exes {
        visit(exe)?;
    }
    let name = folder_name(folder);
    for subfolder in &listing.folders {
        if !subfolder.is_link() && is_bin_style_folder(&subfolder.name, &name) {
            visit_exes(
                &subfolder.path,
                &FolderListing::read(&subfolder.path),
                visit,
            )?;
        }
    }
    ControlFlow::Continue(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn exes_come_from_the_folder_and_its_bin_folders() {
        let root = tempfile::tempdir().unwrap();
        let game = root.path().join("Game");
        for file in [
            "Game.exe",
            "Game.exe1",
            "unins000.exe",
            r"bin\x64\GameServer.exe",
            r"Tools\Editor.exe",
        ] {
            let path = game.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "x").unwrap();
        }

        let mut names = Vec::new();
        let result = visit_exes(&game, &FolderListing::read(&game), &mut |exe| {
            names.push(exe.name.clone());
            ControlFlow::Continue(())
        });

        assert!(result.is_continue());
        assert_eq!(names, ["Game.exe", "GameServer.exe"]);
    }

    #[test]
    fn patchable_exes_are_listed_likeliest_first() {
        let root = tempfile::tempdir().unwrap();
        let game = root.path().join("Game");
        let programs = std::env::var_os("ProgramFiles").unwrap();
        let icon_exe = Path::new(&programs).join(r"dotnet\dotnet.exe");
        for file in ["Another.exe", "game.exe", "Zero.exe", r"bin\Game.exe"] {
            let path = game.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::copy(&icon_exe, path).unwrap();
        }
        fs::write(game.join("Plain.exe"), "x").unwrap();

        let exes = patchable_exes(&game);

        let names = exes.iter().map(|exe| exe.strip_prefix(&game).unwrap());
        let names: Vec<_> = names.map(|name| name.to_str().unwrap()).collect();
        assert_eq!(
            names,
            ["game.exe", "Another.exe", "Zero.exe", r"bin\Game.exe"]
        );
        assert!(is_app_folder(&game));
    }
}
