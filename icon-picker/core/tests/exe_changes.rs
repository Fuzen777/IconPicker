//! Patching, restoring and applying an exe's icon again, with what is kept of it. Only copies in temporary folders are changed.

mod common;

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::{READ_ONLY, attributes, copy_icon_exe, icon_exe, icon_file, write_file};
use icon_picker_core::icons::extract_icon_file;
use icon_picker_core::patching::{
    ExeIconOperation, ExeIconOutcome, PatchedApp, PatchedAppState, PatchedAppStore, patch_exe,
    reapply_icon, restore_exe, run_operation,
};
use tempfile::TempDir;

const RED: [u8; 3] = [255, 0, 0];

struct TestApp {
    root: TempDir,
    exe: PathBuf,
    store: PatchedAppStore,
}

fn never(_: &ExeIconOperation) -> ExeIconOutcome {
    panic!("nothing here needs administrator rights")
}

impl TestApp {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        Self {
            exe: copy_icon_exe(root.path(), r"App\Game.exe"),
            store: PatchedAppStore::new(&root.path().join("Data")),
            root,
        }
    }

    fn patch(&self, keep_full_copy: bool) -> ExeIconOutcome {
        patch_exe(
            &self.store,
            &self.exe,
            &icon_file(RED),
            keep_full_copy,
            never,
        )
    }

    fn patched(&self) -> PatchedApp {
        self.store.find(&self.exe).unwrap()
    }

    /// Another version with its own icon, as an update leaves it.
    fn update(&self) {
        fs::copy(icon_exe(), &self.exe).unwrap();
        assert_eq!(self.patched().state(), PatchedAppState::Changed);
    }

    fn icon(&self) -> Vec<u8> {
        extract_icon_file(&self.exe, 0).unwrap()
    }

    fn saved_files(&self, app: &PatchedApp) -> Vec<String> {
        let folder = self.store.icon_path(app).parent().unwrap().to_path_buf();
        let files = fs::read_dir(folder).unwrap().flatten();
        let mut names: Vec<_> = files
            .map(|file| file.file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    fn files_beside_exe(&self) -> usize {
        fs::read_dir(self.exe.parent().unwrap()).unwrap().count()
    }
}

/// By its fixed ID: its name depends on Windows' language.
const EVERYONE: &str = "*S-1-1-0";

/// Lets nobody write in a folder until it is dropped.
struct Locked<'a>(&'a Path);

impl<'a> Locked<'a> {
    fn new(folder: &'a Path) -> Self {
        change_rights(
            folder,
            ["/deny", &format!("{EVERYONE}:(OI)(CI)(WD,AD,DE,DC)")],
        );
        Self(folder)
    }
}

impl Drop for Locked<'_> {
    fn drop(&mut self) {
        change_rights(self.0, ["/remove:d", EVERYONE]);
    }
}

fn change_rights(folder: &Path, rights: [&str; 2]) {
    let result = Command::new("icacls").arg(folder).args(rights).output();
    assert!(result.unwrap().status.success());
}

#[test]
fn restoring_from_a_full_copy_gives_back_the_exact_file() {
    let test = TestApp::new();
    let original = fs::read(&test.exe).unwrap();
    assert_eq!(test.patch(true), ExeIconOutcome::Applied);
    assert!(fs::read(&test.exe).unwrap() != original);

    let outcome = restore_exe(&test.store, &test.patched(), never);

    assert_eq!(outcome, ExeIconOutcome::Applied);
    assert!(fs::read(&test.exe).unwrap() == original);
    assert!(test.store.list().is_empty());
    assert_eq!(test.files_beside_exe(), 1);
}

#[test]
fn restoring_without_a_full_copy_gives_back_the_original_icon() {
    let test = TestApp::new();
    let original = test.icon();
    test.patch(false);
    assert_ne!(test.icon(), original);

    let outcome = restore_exe(&test.store, &test.patched(), never);

    assert_eq!(outcome, ExeIconOutcome::Applied);
    assert_eq!(test.icon(), original);
    assert!(test.store.list().is_empty());
}

#[test]
fn updated_exe_is_not_restored_but_takes_its_icon_again() {
    let test = TestApp::new();
    test.patch(true);
    let patched_icon = test.icon();
    test.update();
    let updated = fs::read(&test.exe).unwrap();

    let outcome = restore_exe(&test.store, &test.patched(), never);
    assert_eq!(outcome, ExeIconOutcome::Changed);
    assert!(fs::read(&test.exe).unwrap() == updated);

    let outcome = reapply_icon(&test.store, &test.patched(), never);
    assert_eq!(outcome, ExeIconOutcome::Applied);
    assert_eq!(test.icon(), patched_icon);
    let app = test.patched();
    assert_eq!(app.state(), PatchedAppState::Patched);
    // The copy of the version before the update is gone.
    assert!(!app.has_full_copy);
    let kept = ["icon.ico", "original-icon.json", "original.ico"];
    assert_eq!(test.saved_files(&app), kept);
}

#[test]
fn failed_reapply_can_be_tried_again() {
    let test = TestApp::new();
    test.patch(true);
    let patched_icon = test.icon();
    test.update();
    let updated = fs::read(&test.exe).unwrap();

    {
        let _locked = Locked::new(test.exe.parent().unwrap());
        let decline = |_: &ExeIconOperation| ExeIconOutcome::AdminDeclined;
        let outcome = reapply_icon(&test.store, &test.patched(), decline);
        assert_eq!(outcome, ExeIconOutcome::AdminDeclined);
    }

    assert!(fs::read(&test.exe).unwrap() == updated);
    let app = test.patched();
    assert_eq!(app.state(), PatchedAppState::Changed);
    assert!(!app.has_full_copy);
    let outcome = reapply_icon(&test.store, &app, never);
    assert_eq!(outcome, ExeIconOutcome::Applied);
    assert_eq!(test.icon(), patched_icon);
}

#[test]
fn only_a_refused_change_is_made_as_administrator() {
    let test = TestApp::new();
    let folder = test.exe.parent().unwrap();
    let mut asked = None;

    let mut locked = Some(Locked::new(folder));
    let outcome = patch_exe(
        &test.store,
        &test.exe,
        &icon_file(RED),
        false,
        |operation| {
            asked = Some(operation.clone());
            // As administrator, the folder can be written to.
            locked = None;
            run_operation(operation)
        },
    );

    assert_eq!(outcome, ExeIconOutcome::Applied);
    assert!(matches!(asked, Some(ExeIconOperation::Patch { .. })));
    assert_eq!(test.patched().state(), PatchedAppState::Patched);
}

#[test]
fn failed_first_patch_leaves_the_exe_and_no_trace() {
    let test = TestApp::new();
    let original = fs::read(&test.exe).unwrap();

    let outcome = patch_exe(&test.store, &test.exe, b"not an icon", true, never);

    assert!(matches!(outcome, ExeIconOutcome::Failed(_)));
    assert!(fs::read(&test.exe).unwrap() == original);
    assert_eq!(test.files_beside_exe(), 1);
    assert!(test.store.list().is_empty());
    let saved = fs::read_dir(test.root.path().join(r"Data\Patched apps")).unwrap();
    assert!(saved.flatten().all(|entry| entry.path().is_file()));
}

#[test]
fn exe_that_cannot_be_patched_saves_nothing() {
    let test = TestApp::new();
    let missing = test.root.path().join("gone.exe");
    let plain = write_file(test.root.path(), "text.exe", "not an exe");
    let mut appended = fs::OpenOptions::new().append(true).open(&test.exe).unwrap();
    appended.write_all(&[1; 4096]).unwrap();
    drop(appended);
    let original = fs::read(&test.exe).unwrap();

    let patch = |exe: &Path| patch_exe(&test.store, exe, &icon_file(RED), true, never);

    assert_eq!(patch(&missing), ExeIconOutcome::Missing);
    assert_eq!(patch(&plain), ExeIconOutcome::NoIcon);
    assert_eq!(patch(&test.exe), ExeIconOutcome::AppendedData);
    assert!(fs::read(&test.exe).unwrap() == original);
    assert!(test.store.list().is_empty());
}

#[test]
fn missing_exe_keeps_what_was_saved_for_it() {
    let test = TestApp::new();
    test.patch(false);
    let app = test.patched();
    fs::remove_file(&test.exe).unwrap();

    assert_eq!(
        restore_exe(&test.store, &app, never),
        ExeIconOutcome::Missing
    );
    assert_eq!(
        reapply_icon(&test.store, &app, never),
        ExeIconOutcome::Missing
    );
    assert_eq!(test.store.list(), [app]);
}

#[test]
fn patch_that_cannot_be_noted_says_so() {
    let test = TestApp::new();
    // A folder where the list goes, so it can't be written.
    fs::create_dir_all(test.root.path().join(r"Data\Patched apps\patched.json")).unwrap();

    assert!(matches!(test.patch(false), ExeIconOutcome::NotRecorded(_)));
}

#[test]
fn read_only_exe_is_refused_and_left_as_it_was() {
    let test = TestApp::new();
    let original = fs::read(&test.exe).unwrap();
    let mut permissions = fs::metadata(&test.exe).unwrap().permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&test.exe, permissions).unwrap();

    let outcome = patch_exe(&test.store, &test.exe, &icon_file(RED), true, run_operation);

    assert_eq!(outcome, ExeIconOutcome::Refused);
    assert!(fs::read(&test.exe).unwrap() == original);
    assert_ne!(attributes(&test.exe) & READ_ONLY, 0);
    assert_eq!(test.files_beside_exe(), 1);
    assert!(test.store.list().is_empty());
}
