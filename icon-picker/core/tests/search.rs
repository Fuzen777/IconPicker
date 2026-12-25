//! Finding app folders and icon candidates, ported from the WinUI app's DetectionTests, CandidateTests, SvgCandidateTests
//! and ShortcutTests. Ranking and name rules have their own tests beside the code.

mod common;

use std::path::{Path, PathBuf};

use common::{
    copy_icon_exe, create_folder, create_shortcut, hide, icon_exe, icon_file, write_file,
    write_picture,
};
use icon_picker_core::folders::{IconWritePlan, set_icon};
use icon_picker_core::icons::{IconSource, IconSourceKind};
use icon_picker_core::progress::{Cancelled, TaskProgress};
use icon_picker_core::search::{
    BatchRow, FolderMode, IconCandidate, MAXIMUM_SEARCHED_SVG_SIZE, OPENED_VECTOR_LIMIT,
    VECTOR_SIZE, deep_rows, detect_mode, direct_rows, find_candidates, inspect_file,
};
use tempfile::TempDir;

const SQUARE_LOGO: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><circle cx="12" cy="12" r="10" fill="#3366cc"/></svg>"##;

fn find(folder: &Path) -> Vec<IconCandidate> {
    let name = folder.file_name().unwrap().to_string_lossy().into_owned();
    find_candidates(folder, &[name], &TaskProgress::default()).unwrap()
}

/// Each candidate file once, in order.
fn names(candidates: &[IconCandidate]) -> Vec<String> {
    let mut names: Vec<String> = candidates
        .iter()
        .map(|candidate| candidate.relative_path.to_string_lossy().into_owned())
        .collect();
    names.dedup();
    names
}

fn deep(root: &Path) -> Vec<BatchRow> {
    deep_rows(root, &TaskProgress::default()).unwrap()
}

fn relative_folders(rows: &[BatchRow], root: &Path) -> Vec<String> {
    rows.iter()
        .map(|row| {
            let relative = row.folder.strip_prefix(root).unwrap();
            relative.to_string_lossy().into_owned()
        })
        .collect()
}

fn library() -> TempDir {
    let root = tempfile::tempdir().unwrap();
    for exe in [
        r"GameA\GameA.exe",
        r"Tools\Release\tool.exe",
        r"Steam\steam.exe",
        r"Steam\steamapps\common\GameE\GameE.exe",
        r"node_modules\package\cli.exe",
    ] {
        copy_icon_exe(root.path(), exe);
    }
    root
}

#[test]
fn mode_follows_from_the_folder() {
    let root = library();
    // Not named "Game": a subfolder called Game is bin-style, so its .exe would count for the folder above it.
    write_file(root.path(), r"Broken\Broken.exe", "not an executable");

    let mode = |name: &str| detect_mode(&root.path().join(name));

    assert_eq!(mode("GameA"), FolderMode::Single);
    assert_eq!(mode("Broken"), FolderMode::Batch { is_deep: false });
    assert_eq!(
        detect_mode(root.path()),
        FolderMode::Batch { is_deep: false }
    );
    let drive = root.path().ancestors().last().unwrap();
    assert_eq!(detect_mode(drive), FolderMode::Batch { is_deep: true });
}

#[test]
fn direct_rows_are_the_subfolders_worth_searching() {
    let root = library();
    // A downloaded tool is often a git clone, so repositories are listed like any folder.
    copy_icon_exe(root.path(), r"IvyOak Arranger\ArrangeTilesUI.exe");
    create_folder(root.path(), r"IvyOak Arranger\.git");
    // Google Drive keeps hidden folders at its top.
    hide(&create_folder(root.path(), ".tmp.drivedownload"));

    let rows = direct_rows(root.path());

    assert_eq!(
        relative_folders(&rows, root.path()),
        ["GameA", "IvyOak Arranger", "Steam", "Tools"]
    );
}

#[test]
fn direct_rows_list_shortcuts_to_folders_among_the_subfolders() {
    let root = tempfile::tempdir().unwrap();
    let games = create_folder(root.path(), "Games");
    create_folder(&games, "Bluecrates");
    create_folder(&games, "Zorva");
    let steam_library = create_folder(root.path(), r"SteamLibrary\common");
    let shortcut = create_shortcut(&games, "Steam.lnk", &steam_library, None);
    create_shortcut(&games, "Game.lnk", &icon_exe(), None);
    hide(&create_shortcut(&games, "Hidden.lnk", &steam_library, None));

    let rows = direct_rows(&games);

    let row_names: Vec<String> = rows.iter().map(BatchRow::name).collect();
    assert_eq!(row_names, ["Bluecrates", "Steam", "Zorva"]);
    assert_eq!(rows[1].folder, steam_library);
    assert_eq!(rows[1].shortcut, Some(shortcut));
    assert_eq!(rows[1].search_names, ["Steam", "common"]);
}

#[test]
fn deep_rows_put_outer_folders_above_their_app() {
    let root = library();

    let rows = deep(root.path());

    assert_eq!(
        relative_folders(&rows, root.path()),
        [
            "GameA",
            "Steam",
            r"Steam\steamapps\common\GameE",
            "Tools",
            r"Tools\Release"
        ]
    );
    assert_eq!(rows[3].search_names, ["Tools", "Release"]);
    assert_eq!(rows[4].search_names, ["Release", "Tools"]);
}

#[test]
fn repository_counts_in_a_deep_search_only_with_an_exe_at_its_top() {
    let root = tempfile::tempdir().unwrap();
    // A second app at the top, so the library itself doesn't become the outer folder of the only app.
    copy_icon_exe(root.path(), r"GameA\GameA.exe");
    copy_icon_exe(root.path(), r"Tools\IvyOak Arranger\ArrangeTilesUI.exe");
    create_folder(root.path(), r"Tools\IvyOak Arranger\.git");
    // A code project: its .exe is a build output deep inside.
    copy_icon_exe(root.path(), r"Tools\Project\build\Debug\Project.exe");
    create_folder(root.path(), r"Tools\Project\.git");

    let rows = deep(root.path());

    assert_eq!(
        relative_folders(&rows, root.path()),
        ["GameA", "Tools", r"Tools\IvyOak Arranger"]
    );
}

#[test]
fn deep_rows_walk_through_hidden_folders_without_listing_them() {
    let root = tempfile::tempdir().unwrap();
    copy_icon_exe(root.path(), r"AppData\Local\Programs\Tool\Tool.exe");
    copy_icon_exe(root.path(), r"AppData\Local\Programs\Other\Other.exe");
    copy_icon_exe(root.path(), r".cache\Helper.exe");
    hide(&root.path().join("AppData"));
    hide(&root.path().join(".cache"));

    let rows = deep(root.path());

    assert_eq!(
        relative_folders(&rows, root.path()),
        [
            r"AppData\Local\Programs\Other",
            r"AppData\Local\Programs\Tool"
        ]
    );
}

#[test]
fn searches_count_their_steps_and_can_be_cancelled() {
    let root = library();
    let progress = TaskProgress::default();
    deep_rows(root.path(), &progress).unwrap();
    assert!(progress.steps() >= 5);

    progress.cancel();

    assert_eq!(deep_rows(root.path(), &progress), Err(Cancelled));
    let found = find_candidates(&root.path().join("GameA"), &[], &progress);
    assert_eq!(found, Err(Cancelled));
}

#[test]
fn folder_candidates_are_found_and_ranked() {
    let root = tempfile::tempdir().unwrap();
    let halda = create_folder(root.path(), "Halda");
    for exe in ["Halda.exe", "unins000.exe", r"Tools\Editor.exe"] {
        copy_icon_exe(&halda, exe);
    }
    write_picture(&halda, "cover.png", 300, 150);
    write_picture(&halda, "icon.png", 256, 256);
    write_picture(&halda, "tiny.png", 8, 8);
    write_file(&halda, "logo.ico", icon_file([0, 0, 255]));
    write_picture(&halda, r"node_modules\skipped.png", 64, 64);
    write_picture(&halda, r"Modkit\skipped.png", 64, 64);
    create_folder(&halda, r"Modkit\.git");
    write_picture(&halda, r"steamapps\skipped.png", 64, 64);
    write_file(&halda, "readme.txt", "not an icon");
    set_icon(&halda, &IconWritePlan::Copy(icon_file([0, 255, 0]))).unwrap();

    let candidates = find(&halda);

    assert_eq!(
        names(&candidates),
        [
            "Halda.exe",
            "logo.ico",
            r"Tools\Editor.exe",
            "icon.png",
            "cover.png"
        ]
    );
    let cover = candidates.last().unwrap();
    assert_eq!((cover.width, cover.height), (300, 150));
    assert_eq!(cover.source.kind, IconSourceKind::Image);
}

#[test]
fn size_variants_of_one_icon_come_largest_first() {
    // The layout reported in kMapViewer: the unsuffixed copy is 32 px, the middle size.
    let root = tempfile::tempdir().unwrap();
    let folder = create_folder(root.path(), "kMapViewer");
    for (name, size) in [("", 32), ("16", 16), ("24", 24), ("48", 48), ("256", 256)] {
        let path = format!(r"Libraries\Native\kMapViewer{name}.bmp");
        write_picture(&folder, &path, size, size);
    }

    let sizes: Vec<u32> = find(&folder).iter().map(|found| found.width).collect();

    assert_eq!(sizes, [256, 48, 32, 24, 16]);
}

#[test]
fn every_picture_format_is_read() {
    let root = tempfile::tempdir().unwrap();
    let folder = create_folder(root.path(), "Pictures");
    let extensions = ["bmp", "gif", "jpg", "png", "tif", "tiff", "webp"];
    for extension in extensions {
        write_picture(&folder, &format!("{extension}.{extension}"), 40, 30);
    }
    write_file(&folder, "fake.png", "not a picture");

    let mut candidates = find(&folder);
    candidates.sort_by(|first, second| first.relative_path.cmp(&second.relative_path));

    let found: Vec<_> = candidates
        .iter()
        .map(|candidate| candidate.relative_path.extension().unwrap())
        .collect();
    assert_eq!(found, extensions);
    assert!(
        candidates
            .iter()
            .all(|found| (found.width, found.height) == (40, 30))
    );
}

#[test]
fn dll_is_searched_only_when_named_like_the_folder() {
    // Apps started through dotnet keep their icon in their main .dll (kMapViewer.dll).
    let root = tempfile::tempdir().unwrap();
    let game = create_folder(root.path(), "Game");
    for dll in ["Game.dll", "Other.dll", "Game64.dll"] {
        copy_icon_exe(&game, dll);
    }
    // Names under 3 characters never count as named like the folder.
    copy_icon_exe(root.path(), r"Qt\Qt.dll");

    assert_eq!(names(&find(&game)), ["Game.dll"]);
    assert_eq!(find(&root.path().join("Qt")), []);
}

#[test]
fn executables_give_their_product_name() {
    let root = tempfile::tempdir().unwrap();
    copy_icon_exe(root.path(), r"Tools\host.exe");

    let candidates = find(&root.path().join("Tools"));

    let product_name = candidates[0].product_name.as_deref().unwrap();
    assert_eq!(product_name, ".NET");
}

#[test]
fn inspecting_a_file_outside_the_folder_keeps_its_full_path() {
    let root = tempfile::tempdir().unwrap();
    let halda = create_folder(root.path(), "Halda");
    let outside = write_file(root.path(), r"Icons\halda.ico", icon_file([0, 0, 255]));
    let inside = write_file(&halda, r"art\halda.ico", icon_file([0, 0, 255]));

    let candidates = inspect_file(&outside, &halda);
    assert_eq!(candidates.len(), 1);
    assert_eq!(
        (&candidates[0].relative_path, candidates[0].depth),
        (&outside, 0)
    );

    let candidates = inspect_file(&inside, &halda);
    let relative_path = PathBuf::from(r"art\halda.ico");
    assert_eq!(
        (&candidates[0].relative_path, candidates[0].depth),
        (&relative_path, 1)
    );

    assert_eq!(inspect_file(&halda.join("gone.ico"), &halda), []);
}

#[test]
fn inspecting_a_shortcut_offers_the_icon_it_shows() {
    let root = tempfile::tempdir().unwrap();
    let halda = create_folder(root.path(), "Halda");
    let exe = copy_icon_exe(root.path(), r"Elsewhere\Game.exe");
    let shortcut = create_shortcut(root.path(), r"Desktop\Game.lnk", &exe, None);

    let candidates = inspect_file(&shortcut, &halda);

    assert_eq!(candidates.len(), 1);
    assert_eq!(candidates[0].source.path, exe);
    assert_eq!(candidates[0].shortcut, Some(shortcut));
}

fn write_internet_shortcut(folder: &Path, name: &str, icon: &Path) -> PathBuf {
    let icon = icon.display();
    let content =
        format!("[InternetShortcut]\r\nURL=steam://rungameid/1145360\r\nIconFile={icon}\r\n");
    write_file(folder, name, content)
}

#[test]
fn shortcut_is_a_candidate_named_after_it() {
    let root = tempfile::tempdir().unwrap();
    let halda = create_folder(root.path(), "Halda");
    let icon = write_file(root.path(), r"Steam\games\5f3a.ico", icon_file([255, 0, 0]));
    let shortcut = write_internet_shortcut(&halda, "Halda.url", &icon);

    let candidates = find(&halda);

    assert_eq!(names(&candidates), ["Halda.url"]);
    assert_eq!(candidates[0].shortcut, Some(shortcut));
    assert_eq!(
        candidates[0].source,
        IconSource::new(icon, IconSourceKind::IconFile)
    );
}

#[test]
fn shortcuts_that_repeat_an_icon_are_left_out() {
    let root = tempfile::tempdir().unwrap();
    let game = create_folder(root.path(), "Game");
    let exe = copy_icon_exe(&game, r"bin\Game.exe");
    create_shortcut(&game, "Game.lnk", &exe, None);
    create_shortcut(&game, "Play.lnk", &exe, None);
    let linked = create_folder(root.path(), "Linked");
    let launcher = copy_icon_exe(root.path(), r"Elsewhere\launcher.exe");
    create_shortcut(&linked, "Play.lnk", &launcher, None);
    create_shortcut(&linked, "Linked.lnk", &launcher, None);

    // The file's own tile is kept.
    assert_eq!(names(&find(&game)), [r"bin\Game.exe"]);
    // Among shortcuts, the best named is.
    assert_eq!(names(&find(&linked)), ["Linked.lnk"]);
}

#[test]
fn shortcuts_to_helpers_are_left_out() {
    let root = tempfile::tempdir().unwrap();
    let game = create_folder(root.path(), "Game");
    let exe = copy_icon_exe(root.path(), r"Elsewhere\Game.exe");
    let uninstaller = copy_icon_exe(root.path(), r"Elsewhere\unins000.exe");
    create_shortcut(&game, "Uninstall Game.lnk", &exe, None);
    create_shortcut(&game, "Remove.lnk", &uninstaller, None);

    assert_eq!(find(&game), []);
}

#[test]
fn square_svg_ranks_with_pictures_below_executables() {
    let root = tempfile::tempdir().unwrap();
    let game = create_folder(root.path(), "Game");
    copy_icon_exe(&game, "Game.exe");
    write_file(&game, "logo.svg", SQUARE_LOGO);
    write_picture(&game, "logo.png", 64, 64);

    let candidates = find(&game);

    // A square SVG is sharp at any size, so it beats a 64 px picture of the same name.
    assert_eq!(names(&candidates), ["Game.exe", "logo.svg", "logo.png"]);
    let vector = &candidates[candidates.len() - 2];
    assert_eq!((vector.width, vector.height), (VECTOR_SIZE, VECTOR_SIZE));
}

#[test]
fn svgs_that_draw_nothing_or_cant_be_read_are_left_out() {
    let root = tempfile::tempdir().unwrap();
    let folder = create_folder(root.path(), "Icons");
    let svg = |attributes: &str, content: &str| {
        format!(r#"<svg xmlns="http://www.w3.org/2000/svg" {attributes}>{content}</svg>"#)
    };
    let boxed = |content: &str| svg(r#"viewBox="0 0 10 10""#, content);
    let rectangle = r#"<rect width="10" height="10"/>"#;
    for (name, content) in [
        (
            "sprites.svg",
            boxed(&format!(
                r#"<defs><symbol id="a">{rectangle}</symbol></defs>"#
            )),
        ),
        (
            "template.svg",
            boxed(r#"<rect width="10" height="10" fill="context-fill"/>"#),
        ),
        ("broken.svg", boxed(rectangle).replace("/></svg>", "")),
        ("nobox.svg", svg(r#"width="100%""#, rectangle)),
        (
            "odd.svg",
            boxed(r#"<path d="M 0 0 L x y Z" stroke-width="NaN" transform="rotate(nope)"/>"#),
        ),
        ("good.svg", SQUARE_LOGO.to_owned()),
    ] {
        write_file(&folder, name, content);
    }

    assert_eq!(names(&find(&folder)), ["good.svg"]);
}

#[test]
fn large_svgs_are_left_out() {
    let root = tempfile::tempdir().unwrap();
    let folder = create_folder(root.path(), "Art");
    let padding = " ".repeat(usize::try_from(MAXIMUM_SEARCHED_SVG_SIZE).unwrap());
    let poster = SQUARE_LOGO.replace("</svg>", &format!("{padding}</svg>"));
    write_file(&folder, "poster.svg", poster);

    assert_eq!(find(&folder), []);
}

#[test]
fn only_the_best_of_many_svgs_are_opened() {
    let root = tempfile::tempdir().unwrap();
    let app = create_folder(root.path(), "App");
    for index in 0..OPENED_VECTOR_LIMIT + 20 {
        write_file(&app, &format!(r"ui\glyph{index:03}.svg"), SQUARE_LOGO);
    }
    write_file(&app, r"ui\deeper\App.svg", SQUARE_LOGO);

    let candidates = find(&app);

    assert_eq!(candidates.len(), OPENED_VECTOR_LIMIT);
    // One named like the folder is always among them.
    assert_eq!(names(&candidates)[0], r"ui\deeper\App.svg");
}
