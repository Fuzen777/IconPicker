//! Orders icon candidates by relevance:
//!
//! 1. Icons inside executables and .ico files before pictures and SVGs, unless their largest size is under 48 px: those are
//!    too blurry as a folder icon and rank with the pictures.
//! 2. An executable's main icon before its secondary icons, which come after every other main icon of their group and never
//!    above their own main icon.
//! 3. Files named like the folder (exactly, then partly, or an executable whose product name is the folder's) or ending with
//!    a generic icon word before other names.
//! 4. Files closer to the folder before deeper ones, except among files named exactly like the folder, where the best copy
//!    wins wherever it sits.
//! 5. Square icons and pictures of 256 px or more first, then other square ones, then the rest; executables before a .dll
//!    before .ico files before pictures and SVGs; then sharper before blurrier; then closer, and larger executables before
//!    smaller ones.

use std::cmp::Reverse;
use std::collections::HashMap;
use std::path::Path;

use super::candidate::IconCandidate;
use super::collation::sort_key;
use super::names::{FolderNames, NameHints, split_file_name};
use crate::icons::IconSourceKind;

const LARGE_ICON_SIZE: u32 = 256;

/// Below this, an icon is too blurry as a folder icon to rank above a good picture.
const LOW_RESOLUTION_SIZE: u32 = 48;

/// The candidates, best first.
pub(super) fn rank(
    mut candidates: Vec<IconCandidate>,
    folder_names: &FolderNames,
) -> Vec<IconCandidate> {
    let main_icons = MainIcons::of(&candidates);
    candidates.sort_by_cached_key(|candidate| {
        let is_module = candidate.source.kind == IconSourceKind::Module;
        let secondary_tier = main_icons.tier_above(candidate);
        let name_rank = name_rank(candidate, folder_names);
        (
            // A sharp document or engine icon can't jump ahead of its executable's blurry main icon.
            tier(candidate).max(secondary_tier.unwrap_or(0)),
            secondary_tier.is_some(),
            name_rank,
            nearness(name_rank, candidate.depth),
            quality_rank(candidate),
            kind_order(&candidate.source.path, candidate.source.kind),
            Reverse(candidate.smallest_side()),
            // Equally sharp copies: the closer one (Pale Fern.exe over compat\Pale Fern.exe), then the larger executable.
            candidate.depth,
            Reverse(if is_module { candidate.file_size } else { 0 }),
            candidate.source.icon_index,
            sort_key(&candidate.relative_path.to_string_lossy()),
        )
    });
    candidates
}

/// What a folder listing tells about a file.
pub(super) struct ListingDetails<'a> {
    pub path: &'a Path,
    pub kind: IconSourceKind,
    pub depth: usize,
    pub size: u64,
}

/// Puts files in the order they are worth opening. Files named exactly like the folder come first whatever their type, so
/// the limit on opened files never drops them: whether an icon is too blurry to beat a picture is only known once it is
/// opened. SVGs come after pictures of the same name rank, so an app's thousands of interface SVGs don't take
/// the pictures' places.
pub(super) fn sort_by_listing<T>(
    files: &mut [T],
    folder_names: &FolderNames,
    details: impl Fn(&T) -> ListingDetails<'_>,
) {
    files.sort_by_cached_key(|file| {
        let file = details(file);
        let hints = NameHints {
            trust_size_marker: true,
            product_name: None,
        };
        let name_rank = folder_names.rank(file.path, hints);
        (
            name_rank != 0,
            file.kind.is_converted(),
            name_rank,
            file.kind == IconSourceKind::Vector,
            nearness(name_rank, file.depth),
            kind_order(file.path, file.kind),
            Reverse(file.size),
        )
    });
}

/// Each executable's first readable icon: index 0, unless that was a placeholder or damaged. A shortcut's icon is always a
/// main icon, since it was picked to stand for the app.
struct MainIcons(HashMap<String, (i32, u8)>);

impl MainIcons {
    fn of(candidates: &[IconCandidate]) -> Self {
        let mut main_icons = HashMap::new();
        for candidate in candidates {
            if candidate.source.kind == IconSourceKind::Module {
                let icon = (candidate.source.icon_index, tier(candidate));
                main_icons
                    .entry(Self::key(candidate))
                    .and_modify(|main: &mut (i32, u8)| {
                        if icon.0 < main.0 {
                            *main = icon;
                        }
                    })
                    .or_insert(icon);
            }
        }
        Self(main_icons)
    }

    fn key(candidate: &IconCandidate) -> String {
        let path = candidate
            .shortcut
            .as_ref()
            .unwrap_or(&candidate.source.path);
        path.to_string_lossy().to_lowercase()
    }

    /// For a secondary icon, its main icon's tier.
    fn tier_above(&self, candidate: &IconCandidate) -> Option<u8> {
        if candidate.source.kind != IconSourceKind::Module {
            return None;
        }
        let (main_index, main_tier) = self.0.get(&Self::key(candidate))?;
        (candidate.source.icon_index > *main_index).then_some(*main_tier)
    }
}

fn name_rank(candidate: &IconCandidate, folder_names: &FolderNames) -> u8 {
    let hints = NameHints {
        // A wide picture's number is rarely an icon size: Cerulyn_1024.jpg is a 1024 × 576 wallpaper.
        trust_size_marker: !candidate.source.kind.is_converted() || candidate.is_nearly_square(),
        product_name: candidate.product_name.as_deref(),
    };
    let source_rank = folder_names.rank(&candidate.source.path, hints);
    // A shortcut is named for what it opens (Halda.lnk), while its icon file often isn't (Steam's games\5f3a….ico).
    candidate.shortcut.as_ref().map_or(source_rank, |shortcut| {
        source_rank.min(folder_names.rank(shortcut, NameHints::default()))
    })
}

fn tier(candidate: &IconCandidate) -> u8 {
    let is_sharp_icon =
        !candidate.source.kind.is_converted() && candidate.largest_side() >= LOW_RESOLUTION_SIZE;
    u8::from(!is_sharp_icon)
}

/// Copies named exactly like the folder are judged on quality wherever they sit (a 256 px `icons\default\Game.ico` over a
/// 48 px `shellicons\game.ico`); depth only breaks the tie.
fn nearness(name_rank: u8, depth: usize) -> usize {
    if name_rank == 0 { 0 } else { depth }
}

fn quality_rank(candidate: &IconCandidate) -> u8 {
    match candidate.largest_side() {
        _ if !candidate.is_nearly_square() => 3,
        LARGE_ICON_SIZE.. => 0,
        LOW_RESOLUTION_SIZE.. => 1,
        _ => 2,
    }
}

/// The .dll is only there for apps without an executable of their own: when both exist the executable is the natural pick,
/// and the .dll often sits in a version folder.
fn kind_order(path: &Path, kind: IconSourceKind) -> u8 {
    match kind {
        IconSourceKind::Module => u8::from(split_file_name(path).1.eq_ignore_ascii_case("dll")),
        IconSourceKind::IconFile => 2,
        IconSourceKind::Image | IconSourceKind::Vector => 3,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::icons::IconSource;
    use IconSourceKind::{IconFile, Image, Module, Vector};

    fn candidate(
        relative_path: &str,
        kind: IconSourceKind,
        depth: usize,
        file_size: u64,
        size: (u32, u32),
    ) -> IconCandidate {
        IconCandidate {
            source: IconSource::new(Path::new(r"C:\Games\Folder").join(relative_path), kind),
            relative_path: relative_path.into(),
            depth,
            file_size,
            width: size.0,
            height: size.1,
            product_name: None,
            shortcut: None,
        }
    }

    fn with_index(mut candidate: IconCandidate, icon_index: i32) -> IconCandidate {
        candidate.source.icon_index = icon_index;
        candidate
    }

    fn ranked(candidates: &[&IconCandidate], folder: &str) -> Vec<IconCandidate> {
        let candidates = candidates.iter().copied().cloned().collect();
        rank(candidates, &FolderNames::new(&[folder.to_owned()]))
    }

    /// The first candidate wins, whichever order they are found in.
    fn assert_beats(winner: &IconCandidate, loser: &IconCandidate, folder: &str) {
        assert_eq!(ranked(&[loser, winner], folder)[0], *winner);
        assert_eq!(ranked(&[winner, loser], folder)[0], *winner);
    }

    #[test]
    fn candidates_follow_the_documented_order() {
        let exe = candidate("Halda.exe", Module, 0, 1_000, (256, 256));
        let candidates = [
            candidate("cover.png", Image, 0, 500_000, (600, 300)),
            candidate("square.png", Image, 0, 50_000, (128, 128)),
            candidate("big.png", Image, 0, 90_000, (512, 512)),
            candidate(r"Tools\Editor.exe", Module, 1, 9_000_000, (256, 256)),
            candidate("Engine.exe", Module, 0, 1_000, (256, 256)),
            candidate("Engine2.exe", Module, 0, 2_000, (256, 256)),
            candidate("logo.ico", IconFile, 0, 10_000, (256, 256)),
            with_index(exe.clone(), 1),
            exe,
        ];

        let ranked = ranked(&candidates.iter().collect::<Vec<_>>(), "Halda");

        let names = ranked.iter().map(|candidate| {
            let path = candidate.relative_path.display();
            format!("{path}#{}", candidate.source.icon_index)
        });
        assert_eq!(
            names.collect::<Vec<_>>(),
            [
                "Halda.exe#0",
                "logo.ico#0",
                "Engine2.exe#0",
                "Engine.exe#0",
                r"Tools\Editor.exe#0",
                "Halda.exe#1",
                "big.png#0",
                "square.png#0",
                "cover.png#0"
            ]
        );
    }

    #[test]
    fn wide_picture_with_a_size_number_stays_below_a_square_icon() {
        let wallpaper = candidate("Cerulyn_1024.jpg", Image, 0, 300_000, (1024, 576));
        let icon = candidate("cerulyn_icon.png", Image, 0, 40_000, (256, 256));
        assert_beats(&icon, &wallpaper, "Cerulyn");
    }

    #[test]
    fn low_resolution_icons_rank_with_pictures() {
        let small_exe = candidate("Game.exe", Module, 0, 5_000_000, (32, 32));
        let medium_exe = candidate("Game.exe", Module, 0, 5_000_000, (48, 48));
        let large_icon = candidate("Game.ico", IconFile, 0, 100_000, (256, 256));
        let large_picture = candidate("Game_256.png", Image, 0, 60_000, (256, 256));
        let wide_picture = candidate("cover.png", Image, 0, 300_000, (600, 300));

        assert_beats(&large_picture, &small_exe, "Game");
        assert_beats(&small_exe, &wide_picture, "Game");
        assert_beats(&large_icon, &medium_exe, "Game");
    }

    #[test]
    fn blurry_icon_loses_to_a_sharp_enough_picture() {
        let blurry_exe = candidate("Game.exe", Module, 0, 5_000_000, (47, 47));
        let blurry_icon = candidate("Game.ico", IconFile, 0, 5_000, (32, 32));
        let medium_picture = candidate("Game.png", Image, 0, 30_000, (128, 128));
        let small_picture = candidate("Game64.png", Image, 0, 9_000, (64, 64));
        let sharp_enough_exe = candidate("Game.exe", Module, 0, 5_000_000, (48, 48));
        let large_picture = candidate("Game_256.png", Image, 0, 60_000, (256, 256));

        assert_beats(&medium_picture, &blurry_exe, "Game");
        assert_beats(&medium_picture, &blurry_icon, "Game");
        assert_beats(&small_picture, &blurry_exe, "Game");
        assert_beats(&sharp_enough_exe, &large_picture, "Game");
    }

    #[test]
    fn sharp_secondary_icon_never_beats_its_own_blurry_main_icon() {
        // Project Moonleaf: the Unreal bootstrap exe's main icon is the 32 px game icon, its secondary icon the engine logo.
        let main_icon = candidate("Untitled_Cloud_Game.exe", Module, 0, 174_080, (32, 32));
        let engine_logo = candidate("Untitled_Cloud_Game.exe", Module, 0, 174_080, (256, 256));
        let engine_logo = with_index(engine_logo, 1);
        let shipping_exe = r"Untitled_Cloud_Game\Binaries\Win64\Untitled_Cloud_Game-Shipping.exe";
        let shipping_exe = candidate(shipping_exe, Module, 3, 196_000_000, (32, 32));

        let ranked = ranked(
            &[&engine_logo, &shipping_exe, &main_icon],
            "Project Moonleaf",
        );

        assert_eq!(ranked, [main_icon, shipping_exe, engine_logo]);
    }

    #[test]
    fn main_app_by_product_name_beats_sharper_helpers() {
        let named = |file: &str, file_size, side, product: &str| IconCandidate {
            product_name: Some(product.to_owned()),
            ..candidate(file, Module, 0, file_size, (side, side))
        };
        let start = named("Start.exe", 368_552, 256, "Mossworks");
        let mini_dump = named("MiniDump.exe", 111_016, 256, "Velmorra Crash Dump Utility");
        let moss_man = named("MossMan.exe", 4_498_856, 96, "Mossworks-Plus");

        let ranked = ranked(&[&start, &mini_dump, &moss_man], "Mossworks-Plus");

        assert_eq!(ranked[0], moss_man);
    }

    #[test]
    fn first_readable_icon_is_the_main_one() {
        // Icon 0 was a placeholder and left out, so icon 1 isn't a secondary one.
        let game_icon = candidate("Game.exe", Module, 0, 3_000_000, (256, 256));
        let game_icon = with_index(game_icon, 1);
        let editor = candidate(r"Tools\Editor.exe", Module, 1, 9_000_000, (256, 256));
        assert_beats(&game_icon, &editor, "Game");
    }

    #[test]
    fn best_copy_named_like_the_folder_wins_whatever_its_depth() {
        let shell_icon = candidate(r"shellicons\pressbox.ico", IconFile, 1, 20_000, (48, 48));
        let default_icon = candidate(r"icons\default\Pressbox.ico", IconFile, 2, 9, (256, 256));
        // Generic names keep "closer first": each mod of a game can ship its own icon.png.
        let game_icon = candidate("icon.png", Image, 0, 9_000, (128, 128));
        let mod_icon = candidate(r"Mods\Some Mod\icon.png", Image, 2, 50_000, (256, 256));

        assert_beats(&default_icon, &shell_icon, "Pressbox");
        assert_beats(&game_icon, &mod_icon, "Game");
    }

    #[test]
    fn closer_of_equally_sharp_executables_wins() {
        let root_exe = candidate("Pale Fern.exe", Module, 0, 3_000_000, (256, 256));
        let compat_exe = candidate(r"compat\Pale Fern.exe", Module, 1, 9_000_000, (256, 256));
        assert_beats(&root_exe, &compat_exe, "Pale Fern");
    }

    #[test]
    fn executable_named_like_the_folder_beats_the_dll_named_like_it() {
        let exe = candidate(r"Application\corvane.exe", Module, 1, 3_000_000, (256, 256));
        let deep_dll = r"Application\1.2.3456.78\corvane.dll";
        for (path, depth) in [(deep_dll, 2), (r"Application\corvane.dll", 1)] {
            let dll = candidate(path, Module, depth, 300_000_000, (256, 256));
            assert_beats(&exe, &dll, "Corvane");
        }
    }

    #[test]
    fn nearly_square_allows_five_percent() {
        assert!(candidate("a.png", Image, 0, 1, (100, 95)).is_nearly_square());
        assert!(!candidate("a.png", Image, 0, 1, (100, 94)).is_nearly_square());

        let nearly_square = candidate("Game.png", Image, 0, 200_000, (512, 511));
        let tiny = candidate("Game16.png", Image, 0, 1_000, (16, 16));
        assert_beats(&nearly_square, &tiny, "Game");
    }

    #[test]
    fn secondary_icons_come_after_other_main_icons() {
        let main_icon = candidate("Halda.exe", Module, 0, 1_000, (256, 256));
        let document_icon = with_index(main_icon.clone(), 1);
        let logo = candidate("logo.ico", IconFile, 0, 10_000, (256, 256));
        let other_exe = candidate(r"Tools\Editor.exe", Module, 1, 9_000, (256, 256));
        let picture = candidate("Halda.png", Image, 0, 90_000, (512, 512));

        let ranked = ranked(
            &[&document_icon, &other_exe, &picture, &logo, &main_icon],
            "Halda",
        );

        assert_eq!(ranked, [main_icon, logo, other_exe, document_icon, picture]);
    }

    #[test]
    fn shortcut_is_ranked_by_its_own_name() {
        // Its icon file has an unrelated name, as Steam's do.
        let mut shortcut = candidate("Halda.url", IconFile, 0, 50_000, (256, 256));
        shortcut.source.path = r"C:\Steam\steam\games\5f3a.ico".into();
        shortcut.shortcut = Some(r"C:\Games\Halda\Halda.url".into());
        let engine = candidate("Engine.exe", Module, 0, 5_000_000, (256, 256));
        assert_beats(&shortcut, &engine, "Halda");
    }

    #[test]
    fn shortcut_to_a_secondary_icon_counts_as_a_main_icon() {
        // It isn't held behind the executable's blurry main icon, as a secondary icon would be.
        let main_icon = candidate("tool.exe", Module, 0, 1_000_000, (32, 32));
        let mut shortcut = candidate("tool.exe", Module, 0, 1_000_000, (256, 256));
        shortcut.source.icon_index = 3;
        shortcut.relative_path = "Tool.lnk".into();
        shortcut.shortcut = Some(r"C:\Games\Folder\Tool.lnk".into());
        assert_beats(&shortcut, &main_icon, "Tool");
    }

    fn sorted_by_listing(
        files: &[(&'static str, IconSourceKind, usize, u64)],
        folder: &str,
    ) -> Vec<&'static str> {
        let mut files = files.to_vec();
        let names = FolderNames::new(&[folder.to_owned()]);
        sort_by_listing(&mut files, &names, |(path, kind, depth, size)| {
            ListingDetails {
                path: Path::new(path),
                kind: *kind,
                depth: *depth,
                size: *size,
            }
        });
        files.into_iter().map(|file| file.0).collect()
    }

    #[test]
    fn listing_order_keeps_files_named_like_the_folder_first() {
        // Before files are opened their resolution is unknown, so a deep picture or .dll named like the folder must not fall
        // behind hundreds of unrelated icons.
        let files = [
            (r"C:\Pack\Toolbar\tool1.ico", IconFile, 1, 900),
            (r"C:\Pack\Toolbar\tool2.exe", Module, 1, 90_000),
            (r"C:\Pack\Art\Icons\Pack.png", Image, 2, 40_000),
            (r"C:\Pack\Bin\Pack.dll", Module, 1, 9_000_000),
        ];
        let sorted = sorted_by_listing(&files, "Pack");
        assert_eq!(
            sorted[..2],
            [r"C:\Pack\Bin\Pack.dll", r"C:\Pack\Art\Icons\Pack.png"]
        );
    }

    #[test]
    fn listing_order_puts_svgs_after_pictures_of_the_same_name_rank() {
        let files = [
            (r"C:\Game\ui\arrow.svg", Vector, 0, 0),
            (r"C:\Game\ui\arrow.png", Image, 0, 0),
            (r"C:\Game\Game.svg", Vector, 0, 0),
            (r"C:\Game\Game.exe", Module, 0, 0),
        ];
        assert_eq!(
            sorted_by_listing(&files, "Game"),
            [
                r"C:\Game\Game.exe",
                r"C:\Game\Game.svg",
                r"C:\Game\ui\arrow.png",
                r"C:\Game\ui\arrow.svg"
            ]
        );
    }
}
