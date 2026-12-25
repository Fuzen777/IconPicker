//! The icons offered for a folder and which one is picked. The WinUI app has no tests for this part.

mod common;

use std::path::{Path, PathBuf};

use common::{copy_icon_exe, create_folder, create_shortcut, icon_file, write_file, write_picture};
use icon_picker_core::picker::{
    FIRST_PAGE_LENGTH, IconBadge, IconDetail, IconOrigin, IconPicker, PickerIcon,
};
use icon_picker_core::progress::TaskProgress;
use icon_picker_core::search::{IconCandidate, find_candidates, inspect_file};
use icon_picker_core::storage::RecentIconStore;

fn search(folder: &Path) -> Vec<IconCandidate> {
    let name = folder.file_name().unwrap().to_string_lossy().into_owned();
    find_candidates(folder, &[name], &TaskProgress::default()).unwrap()
}

fn searched_picker(folder: &Path) -> IconPicker {
    let mut picker = IconPicker::new(folder.to_path_buf(), true);
    picker.finish_search(search(folder));
    picker
}

fn inspected(path: &Path, folder: &Path) -> (PathBuf, Vec<IconCandidate>) {
    (path.to_path_buf(), inspect_file(path, folder))
}

fn names(picker: &IconPicker) -> Vec<String> {
    let icons = picker.view().icons.into_iter();
    icons.map(|icon| icon.name).collect()
}

fn choice(picker: &IconPicker) -> Option<String> {
    picker.choice().map(PickerIcon::name)
}

/// A game with three pictures, `Game.png` ranked first, and one more picture elsewhere.
fn game() -> (tempfile::TempDir, PathBuf, PathBuf) {
    let root = tempfile::tempdir().unwrap();
    let game = create_folder(root.path(), "Game");
    for name in ["Game.png", "first.png", "second.png"] {
        write_picture(&game, name, 64, 64);
    }
    let outside = write_picture(root.path(), "outside.png", 32, 32);
    (root, game, outside)
}

#[test]
fn best_icon_is_predicted_and_a_pick_is_by_hand() {
    let (_root, game, _) = game();
    let mut picker = searched_picker(&game);

    assert_eq!(choice(&picker).as_deref(), Some("Game.png"));
    assert!(!picker.has_user_choice());
    // The icon already predicted isn't a pick.
    assert!(!picker.pick(picker.choice().unwrap().id));
    assert!(!picker.has_user_choice());

    let other = picker.view().icons[1].id;
    assert!(picker.pick(other));
    assert!(picker.has_user_choice());
    assert_eq!(picker.view().choice, Some(other));
    assert!(!picker.pick(1), "an unknown ID picks nothing");
}

#[test]
fn pick_made_during_the_search_wins() {
    let (_root, game, outside) = game();
    let mut picker = IconPicker::new(game.clone(), true);
    let own = game.join("second.png");
    let files = vec![inspected(&outside, &game), inspected(&own, &game)];
    assert!(picker.add_files(files));

    // The results arrive at the same moment.
    picker.finish_search(search(&game));

    assert_eq!(choice(&picker).as_deref(), Some("outside.png"));
    let expected = ["outside.png", "second.png", "Game.png", "first.png"];
    assert_eq!(names(&picker), expected);
}

#[test]
fn stopped_search_keeps_what_was_added() {
    let (_root, game, outside) = game();
    let mut picker = IconPicker::new(game.clone(), true);
    assert!(picker.view().is_searching);

    picker.add_files(vec![inspected(&outside, &game)]);
    picker.stop_search();

    let view = picker.view();
    assert!(view.is_search_stopped && !view.is_searching);
    assert_eq!(names(&picker), ["outside.png"]);
}

#[test]
fn added_files_come_first_in_order_and_unusable_ones_are_named() {
    let (root, game, outside) = game();
    let mut picker = searched_picker(&game);
    let broken = write_file(root.path(), "broken.ico", "x");
    let icon = write_file(root.path(), "icon.ico", icon_file([1, 2, 3]));

    let files = [&outside, &broken, &icon, &game.join("second.png")];
    assert!(picker.add_files(files.map(|path| inspected(path, &game)).into()));

    let expected = [
        "outside.png",
        "icon.ico",
        "second.png",
        "Game.png",
        "first.png",
    ];
    assert_eq!(names(&picker), expected);
    assert_eq!(choice(&picker).as_deref(), Some("outside.png"));
    assert_eq!(picker.view().files_without_icon, ["broken.ico"]);

    // Nothing usable leaves the pick alone.
    assert!(!picker.add_files(vec![inspected(&broken, &game)]));
    assert_eq!(choice(&picker).as_deref(), Some("outside.png"));
    picker.forget_files_without_icon();
    assert!(picker.view().files_without_icon.is_empty());
}

#[test]
fn file_with_several_icons_shows_them_to_pick_from() {
    let root = tempfile::tempdir().unwrap();
    let game = create_folder(root.path(), "Game");
    write_picture(&game, "Game.png", 64, 64);
    let mut picker = searched_picker(&game);
    let library =
        PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join(r"System32\imageres.dll");
    let (path, icons) = inspected(&library, &game);
    let count = icons.len();
    assert!(count > FIRST_PAGE_LENGTH);

    assert!(!picker.browse(path, icons));

    let view = picker.view();
    assert_eq!(view.module.as_deref(), Some("imageres.dll"));
    // A file's own icons all show at once.
    assert_eq!((view.count, view.icons.len()), (count, count));
    assert_eq!(view.icons[0].badge, IconBadge::Dll);
    assert!(matches!(
        view.icons[1].detail,
        IconDetail::Icon {
            number: Some(2),
            ..
        }
    ));
    assert_eq!(choice(&picker).as_deref(), Some("Game.png"));

    assert!(picker.pick(view.icons[4].id));
    assert!(picker.view().module.is_some(), "the file's icons stay");
    picker.leave_module();
    let view = picker.view();
    assert_eq!(view.count, 2);
    assert_eq!(view.choice, Some(view.icons[0].id));
}

#[test]
fn browsing_a_file_with_one_icon_picks_it() {
    let (_root, game, outside) = game();
    let mut picker = searched_picker(&game);

    let (path, icons) = inspected(&outside, &game);
    assert!(picker.browse(path, icons));

    assert_eq!(names(&picker)[0], "outside.png");
    assert_eq!(choice(&picker).as_deref(), Some("outside.png"));
    assert!(picker.view().module.is_none());
}

#[test]
fn shortcuts_can_be_hidden_unless_picked_or_added() {
    let root = tempfile::tempdir().unwrap();
    let game = create_folder(root.path(), "Game");
    let app = copy_icon_exe(root.path(), r"Elsewhere\App.exe");
    create_shortcut(&game, "Game.lnk", &app, None);
    write_picture(&game, "cover.png", 64, 64);
    let mut picker = searched_picker(&game);
    let shortcut = picker.view().icons[0].clone();
    assert_eq!(
        (shortcut.name.as_str(), shortcut.badge),
        ("Game.lnk", IconBadge::Lnk)
    );
    let expected = IconOrigin::Shortcut {
        path: "Game.lnk".into(),
        icon_file: app.clone(),
    };
    assert_eq!(shortcut.origin, expected);

    // The prediction follows the filter.
    picker.include_shortcuts(false);
    assert_eq!(names(&picker), ["cover.png"]);
    assert_eq!(choice(&picker).as_deref(), Some("cover.png"));
    picker.include_shortcuts(true);
    assert_eq!(choice(&picker).as_deref(), Some("Game.lnk"));

    // A pick stays, and so does a shortcut from elsewhere.
    assert!(picker.pick(picker.view().icons[1].id));
    assert!(picker.pick(shortcut.id));
    picker.include_shortcuts(false);
    assert_eq!(names(&picker), ["Game.lnk", "cover.png"]);
    let other = create_shortcut(
        root.path(),
        "Other.lnk",
        &copy_icon_exe(root.path(), "B.exe"),
        None,
    );
    assert!(picker.add_files(vec![inspected(&other, &game)]));
    assert_eq!(names(&picker), ["Other.lnk", "cover.png"]);
}

#[test]
fn only_the_first_page_shows_until_all_are_asked_for() {
    let root = tempfile::tempdir().unwrap();
    let game = create_folder(root.path(), "Game");
    for number in 0..FIRST_PAGE_LENGTH + 5 {
        write_picture(&game, &format!("{number}.png"), 16, 16);
    }
    let mut picker = searched_picker(&game);

    let view = picker.view();
    assert_eq!(view.count, FIRST_PAGE_LENGTH + 5);
    assert_eq!(view.icons.len(), FIRST_PAGE_LENGTH);
    picker.show_all();
    assert_eq!(picker.view().icons.len(), FIRST_PAGE_LENGTH + 5);
}

#[test]
fn applied_icon_is_kept_among_the_recent_ones_as_it_was_called() {
    let (root, game, outside) = game();
    let store = RecentIconStore::new(root.path());
    let mut picker = searched_picker(&game);
    picker.choice().unwrap().remember(&store).unwrap();
    picker.add_files(vec![inspected(&outside, &game)]);
    picker.choice().unwrap().remember(&store).unwrap();
    std::fs::remove_file(&outside).unwrap();

    let recent = PickerIcon::list_recent(&store, &[]);

    // Both pictures are the same red square, so they give the same finished icon.
    assert_eq!(recent.len(), 1);
    let view = recent[0].view();
    assert_eq!(
        (view.name.as_str(), view.badge),
        ("outside.png", IconBadge::Image)
    );
    assert_eq!(
        view.origin,
        IconOrigin::Recent {
            path: outside.clone()
        }
    );
    assert_eq!(
        view.detail,
        IconDetail::Icon {
            size: 256,
            number: None
        }
    );
    assert!(recent[0].source().is_app_data);

    // Picked and applied again, it keeps its name and source though its file is gone.
    let mut other = IconPicker::new(root.path().join("Other"), true);
    assert!(other.pick_from_elsewhere(recent[0].clone()));
    other.choice().unwrap().remember(&store).unwrap();
    let again = PickerIcon::list_recent(&store, &recent);
    assert_eq!(again[0].id, recent[0].id);
    assert_eq!(again[0].view(), view);

    // One built in the app has no source.
    store.add(&icon_file([9, 9, 9]), "Star", None).unwrap();
    let built = PickerIcon::list_recent(&store, &again)[0].view();
    assert_eq!(
        (built.name.as_str(), built.badge),
        ("Star", IconBadge::Mine)
    );
}

#[test]
fn icons_of_a_changed_file_are_drawn_again() {
    let (_root, game, _) = game();
    let mut picker = searched_picker(&game);
    let before = picker.view();
    assert_eq!(before.choice, Some(before.icons[0].id));

    picker.redraw(&game.join("GAME.PNG"));

    let after = picker.view();
    assert_ne!(after.icons[0].id, before.icons[0].id);
    assert_eq!(after.choice, Some(after.icons[0].id));
    assert_eq!(after.icons[1..], before.icons[1..]);
    assert!(!picker.has_user_choice());
}
