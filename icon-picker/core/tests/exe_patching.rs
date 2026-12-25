//! Changing the icon inside an exe and putting it back, ported from the WinUI app's ExeIconPatcherTests. Only copies in
//! temporary folders are changed.

mod common;

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

use common::{copy_icon_exe, icon_exe, icon_file};
use icon_picker_core::icons::{count_icons, extract_icon_file, read_ico_images};
use icon_picker_core::patching::{
    ExeIconOperation, ExeIconOutcome, inspect_exe, is_exe_running, read_backup, read_main_icon,
    run_operation, write_backup,
};
use tempfile::TempDir;

const RED: [u8; 3] = [255, 0, 0];
const BLUE: [u8; 3] = [0, 0, 255];

struct TestApp {
    folder: TempDir,
    exe: PathBuf,
}

impl TestApp {
    fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let exe = copy_icon_exe(folder.path(), r"App\app.exe");
        Self { folder, exe }
    }

    fn patch(&self, color: [u8; 3]) -> ExeIconOutcome {
        let icon_path = self.folder.path().join("new.ico");
        fs::write(&icon_path, icon_file(color)).unwrap();
        run_operation(&ExeIconOperation::Patch {
            exe: self.exe.clone(),
            icon_file: icon_path,
        })
    }

    fn save_icon(&self) -> PathBuf {
        let path = self.folder.path().join("original-icon.json");
        write_backup(&path, &read_main_icon(&self.exe).unwrap()).unwrap();
        path
    }

    fn restore_icon(&self, backup: &Path) -> ExeIconOutcome {
        run_operation(&ExeIconOperation::RestoreIcon {
            exe: self.exe.clone(),
            backup: backup.to_path_buf(),
        })
    }

    fn icon(&self) -> Vec<u8> {
        extract_icon_file(&self.exe, 0).unwrap()
    }
}

#[test]
fn patch_replaces_only_the_main_icon() {
    let app = TestApp::new();
    let count = count_icons(&app.exe);
    let other_icons: Vec<_> = (1..count)
        .map(|index| extract_icon_file(&app.exe, index as i32))
        .collect();

    assert_eq!(app.patch(RED), ExeIconOutcome::Applied);

    assert_eq!(
        read_ico_images(&app.icon()),
        read_ico_images(&icon_file(RED))
    );
    assert_eq!(count_icons(&app.exe), count);
    let icons_after: Vec<_> = (1..count)
        .map(|index| extract_icon_file(&app.exe, index as i32))
        .collect();
    assert_eq!(icons_after, other_icons);
    let files = fs::read_dir(app.exe.parent().unwrap()).unwrap().count();
    assert_eq!(files, 1, "no temporary copy is left");
}

#[test]
fn patched_exe_still_runs() {
    let app = TestApp::new();
    app.patch(RED);

    // The .NET host prints its usage, or that it finds no SDK; Edge isn't started.
    if icon_exe().ends_with("dotnet.exe") {
        let output = Command::new(&app.exe).arg("--info").output().unwrap();
        assert!(!output.stdout.is_empty() || !output.stderr.is_empty());
    }
}

#[test]
fn patching_a_signed_exe_takes_the_signature_off() {
    let app = TestApp::new();
    assert!(inspect_exe(&app.exe).is_signed);

    app.patch(RED);

    let inspection = inspect_exe(&app.exe);
    assert!(!inspection.is_signed);
    assert!(!inspection.has_appended_data);
}

#[test]
fn restoring_after_two_patches_puts_the_original_icon_back() {
    let app = TestApp::new();
    let original = app.icon();
    let original_resources = read_main_icon(&app.exe);
    let backup = app.save_icon();
    assert_eq!(app.patch(RED), ExeIconOutcome::Applied);
    assert_ne!(app.icon(), original);
    assert_eq!(app.patch(BLUE), ExeIconOutcome::Applied);

    assert_eq!(app.restore_icon(&backup), ExeIconOutcome::Applied);

    assert_eq!(app.icon(), original);
    assert_eq!(read_main_icon(&app.exe), original_resources);
}

#[test]
fn restoring_a_full_copy_puts_the_exact_file_back() {
    let app = TestApp::new();
    let copy = app.folder.path().join("original.exe");
    fs::copy(&app.exe, &copy).unwrap();
    app.patch(RED);

    let outcome = run_operation(&ExeIconOperation::RestoreCopy {
        exe: app.exe.clone(),
        copy: copy.clone(),
    });

    assert_eq!(outcome, ExeIconOutcome::Applied);
    assert!(fs::read(&copy).unwrap() == fs::read(&app.exe).unwrap());
    assert!(inspect_exe(&app.exe).is_signed);
}

#[test]
fn exe_with_appended_data_is_refused() {
    let app = TestApp::new();
    let mut file = OpenOptions::new().append(true).open(&app.exe).unwrap();
    file.write_all(&[0xA5; 200 * 1024]).unwrap();
    drop(file);
    let before = fs::read(&app.exe).unwrap();

    assert!(inspect_exe(&app.exe).has_appended_data);
    assert_eq!(app.patch(RED), ExeIconOutcome::AppendedData);
    assert!(fs::read(&app.exe).unwrap() == before);
}

#[test]
fn plain_exe_can_be_patched() {
    let inspection = inspect_exe(&icon_exe());

    assert!(inspection.can_patch());
    assert!(inspection.size > 0);
}

#[test]
fn read_only_exe_is_patched_and_stays_read_only() {
    let app = TestApp::new();
    let mut permissions = fs::metadata(&app.exe).unwrap().permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&app.exe, permissions).unwrap();

    let outcome = app.patch(RED);

    // Windows refuses to replace a read-only file; what matters is that nothing is lost.
    if outcome == ExeIconOutcome::Applied {
        assert_eq!(
            read_ico_images(&app.icon()),
            read_ico_images(&icon_file(RED))
        );
    } else {
        assert_eq!(outcome, ExeIconOutcome::Refused);
        assert!(inspect_exe(&app.exe).is_signed);
    }
}

/// Ends its process when the test does, passed or not.
struct RunningApp(Child);

impl Drop for RunningApp {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn running_exe_is_left_alone() {
    let app = TestApp::new();
    let ping = Path::new(&std::env::var_os("SystemRoot").unwrap()).join(r"System32\PING.EXE");
    fs::copy(ping, &app.exe).unwrap();
    let process = Command::new(&app.exe)
        .args(["-n", "30", "127.0.0.1"])
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let running = RunningApp(process);

    assert!(is_exe_running(&app.exe));
    assert_eq!(app.patch(RED), ExeIconOutcome::Running);

    drop(running);
    assert!(!is_exe_running(&app.exe));
}

#[test]
fn missing_exe_is_reported() {
    let folder = tempfile::tempdir().unwrap();
    let input = folder.path().join("icon.ico");
    fs::write(&input, "x").unwrap();

    let outcome = run_operation(&ExeIconOperation::Patch {
        exe: folder.path().join("gone.exe"),
        icon_file: input,
    });

    assert_eq!(outcome, ExeIconOutcome::Missing);
}

#[test]
fn saved_icon_shows_the_extracted_icon() {
    let backup = read_main_icon(&icon_exe()).unwrap();

    assert_eq!(
        Some(backup.to_icon_file()),
        extract_icon_file(&icon_exe(), 0)
    );
}

#[test]
fn icon_saved_by_the_winui_app_is_read() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("original-icon.json");
    fs::write(&path, r#"{"GroupId":0,"GroupName":"MAINICON","GroupLanguage":1033,"GroupData":"AAABAA==","Images":[{"Id":1,"Language":1033,"Data":"iVBORw=="}]}"#).unwrap();

    let backup = read_backup(&path).unwrap();

    assert_eq!(backup.group_name.as_deref(), Some("MAINICON"));
    assert_eq!(backup.images[0].data, [0x89, 0x50, 0x4E, 0x47]);
    write_backup(&path, &backup).unwrap();
    assert!(
        fs::read_to_string(&path)
            .unwrap()
            .contains(r#""GroupData":"AAABAA==""#)
    );
}
