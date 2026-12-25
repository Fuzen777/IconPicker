//! The job an elevated copy of the app runs, here without elevation.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::copy_icon_exe;
use icon_picker_core::applying::{ChangeOutcome, IconChange, run_job_file};
use icon_picker_core::folders::ICON_FILE_NAME;
use icon_picker_core::icons::{IconSource, IconSourceKind, extract_icon_file};
use icon_picker_core::patching::ExeIconOperation;

fn run(jobs: &Path, change: &IconChange) -> ChangeOutcome {
    let job = jobs.join("job.json");
    fs::write(&job, serde_json::to_vec(change).unwrap()).unwrap();
    run_job_file(&job).unwrap();
    serde_json::from_slice(&fs::read(jobs.join("job.result.json")).unwrap()).unwrap()
}

#[test]
fn job_sets_and_removes_a_folder_icon() {
    let jobs = tempfile::tempdir().unwrap();
    let folder = jobs.path().join("Game");
    let exe = copy_icon_exe(&folder, "game.exe");
    let source = IconSource {
        path: exe.clone(),
        kind: IconSourceKind::Module,
        icon_index: 0,
    };

    let set = IconChange::SetFolderIcon {
        folder: folder.clone(),
        source,
    };
    assert_eq!(run(jobs.path(), &set), ChangeOutcome::Applied);
    let icon = fs::read(folder.join(ICON_FILE_NAME)).ok();
    assert_eq!(icon, extract_icon_file(&exe, 0));

    let remove = IconChange::RemoveFolderIcon {
        folder: folder.clone(),
    };
    assert_eq!(run(jobs.path(), &remove), ChangeOutcome::Applied);
    assert!(!folder.join(ICON_FILE_NAME).exists());
}

#[test]
fn job_touches_only_existing_folders_and_exe_files_by_full_path() {
    let jobs = tempfile::tempdir().unwrap();
    let text = jobs.path().join("notes.txt");
    fs::write(&text, "x").unwrap();
    let patch = |exe: PathBuf| IconChange::ExeIcon {
        operation: ExeIconOperation::Patch {
            exe,
            icon_file: text.clone(),
        },
    };

    for change in [
        IconChange::RemoveFolderIcon {
            folder: PathBuf::from("."),
        },
        IconChange::RemoveFolderIcon {
            folder: jobs.path().join("gone"),
        },
        patch(text.clone()),
        patch(jobs.path().join("gone.exe")),
    ] {
        let outcome = run(jobs.path(), &change);
        assert!(matches!(outcome, ChangeOutcome::Failed(_)), "{change:?}");
    }
}

#[test]
fn unreadable_job_changes_nothing() {
    let jobs = tempfile::tempdir().unwrap();
    let job = jobs.path().join("job.json");
    fs::write(&job, r#"{"change":"formatDrive"}"#).unwrap();

    assert!(run_job_file(&job).is_err());
    assert!(run_job_file(&jobs.path().join("gone.json")).is_err());
}
