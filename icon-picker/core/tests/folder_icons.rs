//! Setting and removing folder icons, ported from the WinUI app's FolderIconWriterTests.

mod common;

use std::fs;
use std::path::PathBuf;
use std::process::Command;

use common::{HIDDEN_SYSTEM, READ_ONLY, attributes, copy_icon_exe, icon_file};
use icon_picker_core::folders::{
    COPIED_ICON_SETTING, DesktopIni, FolderIconKind, FolderIconState, ICON_FILE_NAME,
    IconWritePlan, remove_icon, set_icon,
};
use tempfile::TempDir;

struct Game {
    root: TempDir,
    folder: PathBuf,
}

impl Game {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().join("Game");
        fs::create_dir(&folder).unwrap();
        Self { root, folder }
    }

    fn with_copied_icon() -> Self {
        let game = Self::new();
        set_icon(&game.folder, &copy_plan()).unwrap();
        game
    }

    fn icon_path(&self) -> PathBuf {
        self.folder.join(ICON_FILE_NAME)
    }

    fn write_ini(&self, content: &str) {
        fs::write(self.folder.join(DesktopIni::FILE_NAME), content).unwrap();
    }

    fn mark_read_only(&self) {
        let status = Command::new("attrib").arg("+R").arg(&self.folder).status();
        assert!(status.unwrap().success());
    }

    fn state(&self) -> FolderIconState {
        FolderIconState::read(&self.folder).unwrap()
    }
}

fn copy_plan() -> IconWritePlan {
    IconWritePlan::Copy(icon_file([255, 128, 0]))
}

#[test]
fn copy_writes_a_hidden_icon_and_desktop_ini_and_marks_the_folder() {
    let game = Game::with_copied_icon();

    assert_eq!(
        fs::read(game.icon_path()).unwrap(),
        icon_file([255, 128, 0])
    );
    assert_eq!(attributes(&game.icon_path()) & HIDDEN_SYSTEM, HIDDEN_SYSTEM);
    assert_eq!(attributes(&game.folder) & READ_ONLY, READ_ONLY);
    let state = game.state();
    assert_eq!(state.kind, FolderIconKind::Copied);
    assert!(!state.is_broken);
    assert_eq!(state.icon_setting.as_deref(), Some(COPIED_ICON_SETTING));
}

#[test]
fn desktop_ini_has_the_same_bytes_as_the_winui_apps() {
    let game = Game::with_copied_icon();

    let expected: Vec<u8> = "\u{FEFF}[.ShellClassInfo]\r\nIconResource=folder-icon.ico,0\r\n"
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    let path = game.folder.join(DesktopIni::FILE_NAME);
    assert_eq!(fs::read(&path).unwrap(), expected);
    assert_eq!(attributes(&path) & HIDDEN_SYSTEM, HIDDEN_SYSTEM);
}

#[test]
fn copy_replaces_an_earlier_copy() {
    let game = Game::with_copied_icon();

    set_icon(&game.folder, &IconWritePlan::Copy(icon_file([0, 0, 255]))).unwrap();

    assert_eq!(fs::read(game.icon_path()).unwrap(), icon_file([0, 0, 255]));
    assert!(!game.state().is_broken);
}

#[test]
fn link_after_copy_deletes_the_copy() {
    let game = Game::with_copied_icon();
    let exe = copy_icon_exe(&game.folder, r"bin\Game.exe");

    let plan = IconWritePlan::Link {
        relative_path: r"bin\Game.exe".into(),
        icon_index: 0,
    };
    set_icon(&game.folder, &plan).unwrap();

    assert!(!game.icon_path().exists());
    let state = game.state();
    assert_eq!(state.kind, FolderIconKind::Linked);
    assert_eq!(state.icon_path.as_deref(), Some(exe.as_path()));
    assert_eq!(state.icon_index, 0);
    assert!(!state.is_broken);
}

#[test]
fn removing_a_copy_deletes_everything_it_added() {
    let game = Game::with_copied_icon();

    assert!(remove_icon(&game.folder).unwrap());

    assert!(!game.icon_path().exists());
    assert!(!game.folder.join(DesktopIni::FILE_NAME).exists());
    assert_eq!(attributes(&game.folder) & READ_ONLY, 0);
    assert_eq!(game.state(), FolderIconState::NO_ICON);
}

#[test]
fn removing_keeps_other_settings_and_the_folder_attribute() {
    let game = Game::new();
    game.write_ini("[.ShellClassInfo]\r\nLocalizedResourceName=Jeu\r\n");
    set_icon(&game.folder, &copy_plan()).unwrap();

    remove_icon(&game.folder).unwrap();

    let ini = DesktopIni::read(&game.folder).unwrap();
    assert_eq!(ini.value("LocalizedResourceName"), Some("Jeu"));
    assert_eq!(ini.icon_setting(), None);
    assert_eq!(attributes(&game.folder) & READ_ONLY, READ_ONLY);
}

#[test]
fn removing_an_external_icon_keeps_its_file() {
    let game = Game::new();
    let external = game.root.path().join("game.ico");
    fs::write(&external, icon_file([255, 0, 0])).unwrap();
    game.write_ini(&format!(
        "[.ShellClassInfo]\r\nIconResource={},0\r\n",
        external.display()
    ));
    game.mark_read_only();
    assert_eq!(game.state().kind, FolderIconKind::External);

    remove_icon(&game.folder).unwrap();

    assert!(external.is_file());
    assert_eq!(game.state(), FolderIconState::NO_ICON);
}

#[test]
fn copy_with_a_missing_file_is_broken() {
    let game = Game::with_copied_icon();
    let status = Command::new("attrib")
        .args(["-H", "-S"])
        .arg(game.icon_path())
        .status();
    assert!(status.unwrap().success());
    fs::remove_file(game.icon_path()).unwrap();

    let state = game.state();

    assert_eq!(state.kind, FolderIconKind::Copied);
    assert!(state.is_broken);
    assert!(state.needs_icon());
}

#[test]
fn failure_leaves_no_half_made_icon() {
    let game = Game::new();
    // A folder named desktop.ini can't be written as a file, so the change fails after the icon file was written.
    fs::create_dir(game.folder.join(DesktopIni::FILE_NAME)).unwrap();

    let error = set_icon(&game.folder, &copy_plan()).unwrap_err();

    assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
    assert!(!game.icon_path().exists());
    assert_eq!(attributes(&game.folder) & READ_ONLY, 0);
}

#[test]
fn older_icon_file_setting_reads_its_index_and_variables() {
    let game = Game::new();
    game.write_ini("[.ShellClassInfo]\r\nIconFile=%SystemRoot%\\explorer.exe\r\nIconIndex=2\r\n");
    game.mark_read_only();

    let state = game.state();

    assert_eq!(state.kind, FolderIconKind::External);
    assert_eq!(state.icon_index, 2);
    assert!(!state.is_broken);
}

#[test]
fn folder_past_the_old_path_limit_gets_its_icon() {
    let root = tempfile::tempdir().unwrap();
    let folder = root.path().join("a".repeat(120)).join("b".repeat(120));
    fs::create_dir_all(&folder).unwrap();

    set_icon(&folder, &copy_plan()).unwrap();

    assert!(!FolderIconState::read(&folder).unwrap().is_broken);
    assert!(remove_icon(&folder).unwrap());
}
