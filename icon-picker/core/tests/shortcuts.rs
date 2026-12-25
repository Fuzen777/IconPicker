//! Reading shortcuts, ported from the WinUI app's ShortcutTests, FolderShortcutTests and IconFileSelectionTests.

mod common;

use std::fs;
use std::path::Path;

use common::{
    copy_icon_exe, create_folder, create_shortcut, icon_exe, icon_file, write_file, write_picture,
};
use icon_picker_core::applying::IconFileSelection;
use icon_picker_core::shell::{ShortcutIcon, read_folder_target, read_shortcut_icon};

#[test]
fn shortcut_with_its_own_icon_gives_that_icon() {
    let root = tempfile::tempdir().unwrap();
    let icon = write_file(root.path(), r"Icons\game.ico", icon_file([255, 0, 0]));
    let shortcut = create_shortcut(root.path(), "Game.lnk", &icon_exe(), Some((&icon, 0)));

    let expected = ShortcutIcon {
        path: icon,
        icon_index: 0,
    };
    assert_eq!(read_shortcut_icon(&shortcut), Some(expected));
}

#[test]
fn shortcut_to_an_executable_gives_its_first_icon() {
    let root = tempfile::tempdir().unwrap();
    let exe = copy_icon_exe(root.path(), r"Apps\Game.exe");
    let shortcut = create_shortcut(root.path(), "Game.lnk", &exe, None);

    let expected = ShortcutIcon {
        path: exe,
        icon_index: 0,
    };
    assert_eq!(read_shortcut_icon(&shortcut), Some(expected));
}

#[test]
fn shortcut_to_a_document_gives_nothing() {
    // Its icon is the file type's, which says nothing about the app.
    let root = tempfile::tempdir().unwrap();
    let document = write_file(root.path(), "readme.txt", "text");
    let shortcut = create_shortcut(root.path(), "Readme.lnk", &document, None);
    let fake = write_file(root.path(), "Fake.lnk", "not a shortcut");

    assert_eq!(read_shortcut_icon(&shortcut), None);
    assert_eq!(read_shortcut_icon(&fake), None);
}

#[test]
fn internet_shortcut_gives_its_icon_file() {
    // As Steam writes them: the icon is the game's .ico in Steam's folder.
    let root = tempfile::tempdir().unwrap();
    let icon = write_file(root.path(), r"Steam\games\5f3a.ico", icon_file([255, 0, 0]));
    let content = format!(
        "[{{000214A0-0000-0000-C000-000000000046}}]\r\nProp3=19,0\r\nIconIndex=7\r\n[InternetShortcut]\r\nIDList=\r\nIconIndex=2\r\nURL=steam://rungameid/1145360\r\nIconFile={}\r\n",
        icon.display()
    );
    let shortcut = write_file(root.path(), "Halda.url", content);

    let expected = ShortcutIcon {
        path: icon,
        icon_index: 2,
    };
    assert_eq!(read_shortcut_icon(&shortcut), Some(expected));
}

#[test]
fn internet_shortcut_without_a_local_icon_gives_nothing() {
    let root = tempfile::tempdir().unwrap();
    for icon in [
        "https://example.com/favicon.ico",
        r"C:\Nowhere\missing.ico",
        "",
    ] {
        let content = format!("[InternetShortcut]\r\nURL=steam://1\r\nIconFile={icon}\r\n");
        let shortcut = write_file(root.path(), "Site.url", content);
        assert_eq!(read_shortcut_icon(&shortcut), None, "{icon}");
    }
}

#[test]
fn folder_target_is_only_for_shortcuts_to_existing_folders() {
    let root = tempfile::tempdir().unwrap();
    let library = create_folder(root.path(), r"Library\common");
    let drive = root.path().ancestors().last().unwrap();
    let gone = create_folder(root.path(), "Gone");
    let shortcut = |name: &str, target: &Path| create_shortcut(root.path(), name, target, None);
    let to_folder = shortcut("Steam.lnk", &library);
    let others = [
        shortcut("Game.lnk", &icon_exe()),
        // A drive can't take a folder icon.
        shortcut("Drive.lnk", drive),
        shortcut("Deleted.lnk", &gone),
    ];
    fs::remove_dir(&gone).unwrap();

    assert_eq!(read_folder_target(&to_folder), Some(library));
    for other in others {
        assert_eq!(read_folder_target(&other), None, "{}", other.display());
    }
}

#[test]
fn dropped_paths_are_sorted_into_a_folder_and_icon_files() {
    let root = tempfile::tempdir().unwrap();
    let games = create_folder(root.path(), "Games");
    let exe = copy_icon_exe(&games, "Game.exe");
    let picture = write_picture(&games, "cover.png", 16, 16);
    let text = write_file(&games, "readme.txt", "Read me");
    let folder_shortcut = create_shortcut(root.path(), "Games.lnk", &games, None);
    let exe_shortcut = create_shortcut(root.path(), "Game.lnk", &exe, None);

    let selection = IconFileSelection::from_paths(vec![
        text,
        folder_shortcut.clone(),
        exe.clone(),
        games.join("missing.ico"),
        picture.clone(),
        exe_shortcut.clone(),
        games,
    ]);

    assert_eq!(selection.folder, Some(folder_shortcut));
    assert_eq!(selection.icon_files, [exe, picture, exe_shortcut]);
}
