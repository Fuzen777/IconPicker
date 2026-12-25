//! What the app keeps of the exes it patched, ported from the WinUI app's PatchedAppStoreTests. Only copies in temporary
//! folders are changed.

mod common;

use std::fs::{self, OpenOptions};
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use common::{copy_icon_exe, create_folder, icon_exe, icon_file, write_file};
use icon_picker_core::icons::extract_icon_file;
use icon_picker_core::patching::{
    ExeIconOperation, ExeIconOutcome, PatchPreparationError, PatchedApp, PatchedAppState,
    PatchedAppStore, detect_anti_cheat, run_operation,
};
use tempfile::TempDir;

struct TestApp {
    data: TempDir,
    exe: PathBuf,
    store: PatchedAppStore,
}

impl TestApp {
    fn new() -> Self {
        let data = tempfile::tempdir().unwrap();
        Self {
            exe: copy_icon_exe(data.path(), r"App\app.exe"),
            store: PatchedAppStore::new(data.path()),
            data,
        }
    }

    fn patch(&self, keep_full_copy: bool, color: [u8; 3]) -> PatchedApp {
        let draft = self
            .store
            .prepare(&self.exe, &icon_file(color), keep_full_copy)
            .unwrap();
        let outcome = run_operation(&ExeIconOperation::Patch {
            exe: self.exe.clone(),
            icon_file: draft.icon_path.clone(),
        });
        assert_eq!(outcome, ExeIconOutcome::Applied);
        self.store.commit(draft).unwrap()
    }

    fn original_icon(&self, app: &PatchedApp) -> Vec<u8> {
        fs::read(self.store.original_icon_path(app)).unwrap()
    }
}

#[test]
fn patch_saves_the_original_and_lists_the_exe() {
    let test = TestApp::new();
    let original_icon = extract_icon_file(&test.exe, 0).unwrap();

    let app = test.patch(false, [255, 0, 0]);

    assert_eq!(app.exe_path, test.exe);
    assert!(!app.has_full_copy && !test.store.full_copy_path(&app).exists());
    assert_eq!(test.original_icon(&app), original_icon);
    assert!(test.store.icon_path(&app).is_file());
    assert_eq!(app.state(), PatchedAppState::Patched);
    // As read back from the file, too.
    assert_eq!(test.store.list(), std::slice::from_ref(&app));
    assert_eq!(test.store.list()[0].state(), PatchedAppState::Patched);
    let other_case = test.exe.to_string_lossy().to_uppercase();
    assert_eq!(test.store.find(other_case.as_ref()), Some(app));
}

#[test]
fn second_patch_keeps_the_first_original() {
    let test = TestApp::new();
    let original_icon = extract_icon_file(&test.exe, 0).unwrap();
    let first = test.patch(true, [255, 0, 0]);

    let second = test.patch(false, [0, 0, 0]);

    assert_eq!(first.id, second.id);
    assert!(second.has_full_copy);
    assert_eq!(test.original_icon(&second), original_icon);
    assert_eq!(test.store.list(), [second]);
}

#[test]
fn exe_replaced_by_an_update_has_its_new_original_saved() {
    let test = TestApp::new();
    let first = test.patch(true, [255, 0, 0]);
    fs::copy(icon_exe(), &test.exe).unwrap();
    let file = OpenOptions::new().write(true).open(&test.exe).unwrap();
    file.set_modified(SystemTime::now() + Duration::from_mins(1))
        .unwrap();
    drop(file);
    assert_eq!(first.state(), PatchedAppState::Changed);

    let second = test.patch(false, [255, 0, 0]);

    assert!(!second.has_full_copy);
    assert!(!test.store.full_copy_path(&second).exists());
    let new_original = extract_icon_file(&icon_exe(), 0).unwrap();
    assert_eq!(test.original_icon(&second), new_original);
}

#[test]
fn discarded_first_patch_leaves_nothing() {
    let test = TestApp::new();
    let draft = test
        .store
        .prepare(&test.exe, &icon_file([255, 0, 0]), true)
        .unwrap();

    test.store.discard(&draft).unwrap();

    assert!(test.store.list().is_empty());
    assert!(!draft.icon_path.parent().unwrap().exists());
}

#[test]
fn discarded_second_patch_keeps_the_first() {
    let test = TestApp::new();
    let app = test.patch(false, [255, 0, 0]);
    let draft = test
        .store
        .prepare(&test.exe, &icon_file([0, 0, 0]), false)
        .unwrap();

    test.store.discard(&draft).unwrap();

    assert_eq!(test.store.list(), [app]);
    assert!(!draft.icon_path.exists());
}

#[test]
fn exe_without_an_icon_saves_nothing() {
    let test = TestApp::new();
    let exe = write_file(test.data.path(), "text.exe", "not an exe");

    let result = test.store.prepare(&exe, &icon_file([255, 0, 0]), true);

    assert!(matches!(result, Err(PatchPreparationError::NoIcon)));
    assert!(!test.data.path().join("Patched apps").exists());
}

#[test]
fn forgetting_deletes_the_saved_files() {
    let test = TestApp::new();
    let app = test.patch(true, [255, 0, 0]);

    test.store.forget(&app.id).unwrap();

    assert!(test.store.list().is_empty());
    assert!(!test.store.icon_path(&app).parent().unwrap().exists());
    // Anything but an id is ignored, rather than read as a folder to delete.
    test.store.forget("").unwrap();
    assert!(test.data.path().join("Patched apps").is_dir());
}

#[test]
fn missing_exe_is_missing() {
    let test = TestApp::new();
    let app = test.patch(false, [255, 0, 0]);
    fs::remove_file(&test.exe).unwrap();
    assert_eq!(app.state(), PatchedAppState::Missing);
}

#[test]
fn anti_cheat_is_found_two_folders_down() {
    let folder = tempfile::tempdir().unwrap();
    create_folder(folder.path(), r"Game\Binaries\easyanticheat");
    create_folder(folder.path(), r"Deep\One\Two\Three\EasyAntiCheat");
    write_file(folder.path(), r"Other\readme.txt", "");
    let detect = |name: &str| detect_anti_cheat(&folder.path().join(name));

    assert_eq!(detect("Game"), Some("Easy Anti-Cheat"));
    assert_eq!(detect("Deep"), None);
    assert_eq!(detect("Other"), None);
}
