//! Applying icons, ported from the WinUI app's ApplyingTests, FolderShortcutTests, SmallIconEnlargerTests and the
//! conversion parts of IconImageTests and SvgCandidateTests.

mod common;

use std::path::{Path, PathBuf};

use common::{
    copy_icon_exe, create_folder, create_shortcut, icon_file, png, write_file, write_picture,
};
use icon_picker_core::applying::{
    ApplyJob, ChangeOutcome, IconChange, IconTarget, apply_changes, links_into_version_folder,
    plan_icon, will_link,
};
use icon_picker_core::folders::{FolderIconKind, FolderIconState, ICON_FILE_NAME, IconWritePlan};
use icon_picker_core::icons::{
    ICON_SIZES, IcoImage, IconSource, IconSourceError, IconSourceKind, IconSourceProblem,
    build_ico, create_icon_file, read_ico_images, render_thumbnail,
};
use icon_picker_core::progress::TaskProgress;
use icon_picker_core::shell::{ShortcutIcon, read_folder_target, read_own_icon};

fn source(path: &Path) -> IconSource {
    IconSource::new(path.to_path_buf(), IconSourceKind::of_file(path).unwrap())
}

fn set(folder: &Path, icon: &Path, shortcut: Option<&PathBuf>) -> IconChange {
    IconChange::SetFolderIcon {
        folder: folder.to_path_buf(),
        source: source(icon),
        shortcut: shortcut.cloned(),
    }
}

fn remove(folder: &Path, shortcut: Option<&PathBuf>) -> IconChange {
    IconChange::RemoveFolderIcon {
        folder: folder.to_path_buf(),
        shortcut: shortcut.cloned(),
    }
}

fn apply(changes: Vec<IconChange>) -> Vec<ChangeOutcome> {
    let target = IconTarget::Copy;
    apply_changes(&ApplyJob { target, changes }, &TaskProgress::default())
}

fn copied_sizes(plan: IconWritePlan) -> Vec<u32> {
    let IconWritePlan::Copy(icon) = plan else {
        panic!("the icon is linked");
    };
    let images = read_ico_images(&icon).unwrap();
    images.iter().map(|image| image.size().0).collect()
}

#[test]
fn link_setting_links_files_inside_the_folder() {
    let root = tempfile::tempdir().unwrap();
    let game = create_folder(root.path(), "Game");
    let exe = copy_icon_exe(&game, r"bin\Game.exe");

    let plan = plan_icon(&game, &source(&exe), IconTarget::Link).unwrap();

    let expected = IconWritePlan::Link {
        relative_path: r"bin\Game.exe".into(),
        icon_index: 0,
    };
    assert_eq!(plan, expected);
}

#[test]
fn icon_is_copied_when_a_link_isnt_possible() {
    let root = tempfile::tempdir().unwrap();
    let game = create_folder(root.path(), "Game");
    let exe = copy_icon_exe(&game, "Game.exe");
    let picture = write_picture(&game, "cover.png", 64, 64);
    let outside = copy_icon_exe(root.path(), r"Elsewhere\Other.exe");
    let vector = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 9 9"><rect width="9" height="9"/></svg>"#;
    let vector = write_file(&game, "logo.svg", vector);
    let own_copy = write_file(&game, ICON_FILE_NAME, icon_file([1, 2, 3]));
    let small = build_ico(&[IcoImage::from_png(32, png(32, [255, 0, 0]))]);
    let small = write_file(&game, "small.ico", small);
    // An icon made in the builder, when the folder happens to hold the app's data.
    let built = write_file(&game, r"Icon Picker\Built\icon.ico", icon_file([4, 5, 6]));
    let built = IconSource {
        is_app_data: true,
        ..source(&built)
    };

    let links = [&picture, &outside, &vector, &own_copy, &small].map(|path| source(path));
    let links = links.into_iter().chain([built]);
    let cases = links.map(|source| (source, IconTarget::Link));
    for (source, target) in cases.chain([(source(&exe), IconTarget::Copy)]) {
        assert!(!will_link(&game, &source, target), "{source:?}");
        let sizes = copied_sizes(plan_icon(&game, &source, target).unwrap());
        assert!(sizes.contains(&256), "{source:?}");
    }
}

#[test]
fn only_links_through_a_version_folder_are_told() {
    let root = tempfile::tempdir().unwrap();
    let updater = create_folder(root.path(), "Updater");
    let versioned = source(&copy_icon_exe(&updater, r"app-1.2.3\Updater.exe"));
    let plain = source(&copy_icon_exe(&updater, "Updater.exe"));

    for (source, target, expected) in [
        (&versioned, IconTarget::Link, true),
        (&versioned, IconTarget::Copy, false),
        (&plain, IconTarget::Link, false),
    ] {
        let is_told = links_into_version_folder(&updater, source, target);
        assert_eq!(is_told, expected, "{source:?} {target:?}");
    }
}

#[test]
fn files_that_give_no_icon_say_why() {
    let root = tempfile::tempdir().unwrap();
    let empty = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"/>"#;
    for (name, content, expected) in [
        ("fake.exe", "x", IconSourceProblem::NoIcon),
        ("fake.ico", "x", IconSourceProblem::InvalidIconFile),
        ("fake.png", "x", IconSourceProblem::UnreadableImage),
        ("empty.svg", empty, IconSourceProblem::UnreadableVector),
    ] {
        let path = write_file(root.path(), name, content);
        let error = create_icon_file(&source(&path)).unwrap_err();
        assert_eq!(error.problem(), Some(expected), "{name}");
    }
    let gone = create_icon_file(&source(&root.path().join("gone.png"))).unwrap_err();
    assert!(matches!(gone, IconSourceError::Io(_)));
}

#[test]
fn picture_that_isnt_square_is_padded_and_not_cropped() {
    let root = tempfile::tempdir().unwrap();
    let cover = write_picture(root.path(), "cover.png", 300, 150);

    let icon = create_icon_file(&source(&cover)).unwrap();

    let images = read_ico_images(&icon).unwrap();
    let sizes: Vec<_> = images.iter().map(|image| image.size().0).collect();
    assert_eq!(sizes, ICON_SIZES);
    // Scaled to 256 × 128 and centered, so the top quarter is transparent.
    let largest = image::load_from_memory(&images[0].data).unwrap();
    let largest = largest.into_rgba8();
    assert_eq!(largest.get_pixel(128, 10).0[3], 0);
    assert_eq!(largest.get_pixel(128, 128).0, [255, 0, 0, 255]);
}

#[test]
fn each_change_has_its_outcome() {
    let root = tempfile::tempdir().unwrap();
    let game = create_folder(root.path(), "Game");
    let empty = create_folder(root.path(), "Empty");
    let exe = copy_icon_exe(&game, "Game.exe");
    let fake = write_file(&game, "fake.exe", "not an executable");

    let outcomes = apply(vec![
        set(&game, &exe, None),
        set(&game, &fake, None),
        remove(&empty, None),
    ]);

    assert_eq!(outcomes[0], ChangeOutcome::Applied);
    let ChangeOutcome::Failed { problem, .. } = &outcomes[1] else {
        panic!("{:?}", outcomes[1]);
    };
    assert_eq!(*problem, Some(IconSourceProblem::NoIcon));
    assert_eq!(outcomes[2], ChangeOutcome::Unchanged);
    let state = FolderIconState::read(&game).unwrap();
    assert_eq!(state.kind, FolderIconKind::Copied);
}

#[test]
fn cancelling_stops_before_the_next_change() {
    let root = tempfile::tempdir().unwrap();
    let game = create_folder(root.path(), "Game");
    let exe = copy_icon_exe(&game, "Game.exe");
    let job = ApplyJob {
        target: IconTarget::Copy,
        changes: vec![set(&game, &exe, None)],
    };
    let progress = TaskProgress::default();
    progress.cancel();

    assert_eq!(apply_changes(&job, &progress), []);
    assert!(!game.join(ICON_FILE_NAME).exists());
}

#[test]
fn shortcut_is_pointed_at_the_icon_its_folder_gets() {
    let root = tempfile::tempdir().unwrap();
    let library = create_folder(root.path(), r"SteamLibrary\common");
    let exe = copy_icon_exe(root.path(), r"Apps\Steam.exe");
    let shortcut = create_shortcut(root.path(), r"Games\Steam.lnk", &library, None);
    let state = || FolderIconState::read_through_shortcut(&library, &shortcut).unwrap();
    // The folder got its icon on its own first: the shortcut doesn't point at it yet.
    apply(vec![set(&library, &exe, None)]);
    assert!(state().is_missing_from_shortcut && state().needs_icon());

    let outcomes = apply(vec![set(&library, &exe, Some(&shortcut))]);

    assert_eq!(outcomes, [ChangeOutcome::Applied]);
    assert_eq!(state().kind, FolderIconKind::Copied);
    assert!(!state().needs_icon());
    let expected = ShortcutIcon {
        path: library.join(ICON_FILE_NAME),
        icon_index: 0,
    };
    assert_eq!(read_own_icon(&shortcut), Some(expected));
    assert_eq!(read_folder_target(&shortcut), Some(library));
}

#[test]
fn removing_through_a_shortcut_takes_off_only_the_folders_icon() {
    let root = tempfile::tempdir().unwrap();
    let library = create_folder(root.path(), r"SteamLibrary\common");
    let other = create_folder(root.path(), "Other");
    let exe = copy_icon_exe(root.path(), r"Apps\Steam.exe");
    let shortcut = create_shortcut(root.path(), r"Games\Steam.lnk", &library, None);
    let by_hand = create_shortcut(root.path(), r"Games\Other.lnk", &other, Some((&exe, 0)));
    apply(vec![
        set(&library, &exe, Some(&shortcut)),
        set(&other, &exe, None),
    ]);

    let outcomes = apply(vec![
        remove(&library, Some(&shortcut)),
        remove(&other, Some(&by_hand)),
    ]);

    assert_eq!(outcomes, [ChangeOutcome::Applied, ChangeOutcome::Applied]);
    let state = FolderIconState::read(&library).unwrap();
    assert_eq!(state, FolderIconState::NO_ICON);
    assert_eq!(read_own_icon(&shortcut), None);
    // An icon given to the shortcut by hand, from outside the folder, stays.
    let expected = ShortcutIcon {
        path: exe,
        icon_index: 0,
    };
    assert_eq!(read_own_icon(&by_hand), Some(expected));
}

#[test]
fn thumbnail_fits_within_its_size_and_isnt_enlarged() {
    let root = tempfile::tempdir().unwrap();
    let size = |path: &Path| {
        let thumbnail = render_thumbnail(&source(path), 96).unwrap();
        let thumbnail = image::load_from_memory(&thumbnail).unwrap();
        (thumbnail.width(), thumbnail.height())
    };
    let vector = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 9 9"><rect width="9" height="9"/></svg>"#;

    assert_eq!(
        size(&write_picture(root.path(), "cover.png", 300, 150)),
        (96, 48)
    );
    assert_eq!(
        size(&write_picture(root.path(), "small.png", 40, 40)),
        (40, 40)
    );
    // An SVG has no size of its own, so it fills the square.
    assert_eq!(size(&write_file(root.path(), "logo.svg", vector)), (96, 96));
    let fake = write_file(root.path(), "fake.png", "x");
    assert!(render_thumbnail(&source(&fake), 96).is_err());
}
