//! The job an elevated copy of the app runs, here without elevation.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::{copy_icon_exe, create_folder, create_shortcut};
use icon_picker_core::applying::{ApplyJob, ChangeOutcome, IconChange, IconTarget, run_job_file};
use icon_picker_core::folders::{FolderIconKind, FolderIconState, ICON_FILE_NAME};
use icon_picker_core::icons::{IconSource, IconSourceKind};
use icon_picker_core::patching::ExeIconOperation;
use icon_picker_core::shell::read_own_icon;

fn run(jobs: &Path, target: IconTarget, changes: Vec<IconChange>) -> Vec<ChangeOutcome> {
    let job = jobs.join("job.json");
    let content = serde_json::to_vec(&ApplyJob { target, changes }).unwrap();
    fs::write(&job, content).unwrap();
    run_job_file(&job).unwrap();
    serde_json::from_slice(&fs::read(jobs.join("job.result.json")).unwrap()).unwrap()
}

fn set(folder: &Path, exe: &Path, shortcut: Option<PathBuf>) -> IconChange {
    IconChange::SetFolderIcon {
        folder: folder.to_path_buf(),
        source: IconSource::new(exe.to_path_buf(), IconSourceKind::Module),
        shortcut,
    }
}

fn remove(folder: impl Into<PathBuf>) -> IconChange {
    IconChange::RemoveFolderIcon {
        folder: folder.into(),
        shortcut: None,
    }
}

#[test]
fn job_sets_and_removes_folder_icons() {
    let jobs = tempfile::tempdir().unwrap();
    let folder = jobs.path().join("Game");
    let exe = copy_icon_exe(&folder, "game.exe");
    let kind = || FolderIconState::read(&folder).unwrap().kind;

    let outcomes = run(
        jobs.path(),
        IconTarget::Link,
        vec![set(&folder, &exe, None)],
    );
    assert_eq!(outcomes, [ChangeOutcome::Applied]);
    assert_eq!(kind(), FolderIconKind::Linked);

    let outcomes = run(
        jobs.path(),
        IconTarget::Copy,
        vec![set(&folder, &exe, None)],
    );
    assert_eq!(outcomes, [ChangeOutcome::Applied]);
    assert_eq!(kind(), FolderIconKind::Copied);

    let twice = vec![remove(&folder), remove(&folder)];
    let outcomes = run(jobs.path(), IconTarget::Copy, twice);
    assert_eq!(outcomes, [ChangeOutcome::Applied, ChangeOutcome::Unchanged]);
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
    let existing = create_folder(jobs.path(), "Existing");

    let outcomes = run(
        jobs.path(),
        IconTarget::Copy,
        vec![
            remove("."),
            remove(jobs.path().join("gone")),
            patch(text.clone()),
            patch(jobs.path().join("gone.exe")),
            remove(existing),
        ],
    );

    // The valid change is still made, and each outcome stays in its change's place.
    let (valid, invalid) = outcomes.split_last().unwrap();
    assert_eq!(*valid, ChangeOutcome::Unchanged);
    assert_eq!(invalid.len(), 4);
    for outcome in invalid {
        assert!(
            matches!(outcome, ChangeOutcome::Failed { .. }),
            "{outcome:?}"
        );
    }
}

#[test]
fn job_changes_shortcuts_to_folders_only() {
    let jobs = tempfile::tempdir().unwrap();
    let library = create_folder(jobs.path(), r"SteamLibrary\common");
    let exe = copy_icon_exe(jobs.path(), r"Apps\Steam.exe");
    let to_folder = create_shortcut(jobs.path(), r"Games\Steam.lnk", &library, None);
    let to_exe = create_shortcut(jobs.path(), r"Games\App.lnk", &exe, None);

    let changes = [&to_folder, &to_exe].map(|link| set(&library, &exe, Some(link.clone())));
    let outcomes = run(jobs.path(), IconTarget::Copy, changes.to_vec());

    assert_eq!(outcomes[0], ChangeOutcome::Applied);
    assert!(matches!(outcomes[1], ChangeOutcome::Failed { .. }));
    assert!(read_own_icon(&to_folder).is_some());
    assert_eq!(read_own_icon(&to_exe), None);
}

#[test]
fn unreadable_job_changes_nothing() {
    let jobs = tempfile::tempdir().unwrap();
    let job = jobs.path().join("job.json");
    let content = r#"{"target":"copy","changes":[{"change":"formatDrive"}]}"#;
    fs::write(&job, content).unwrap();

    assert!(run_job_file(&job).is_err());
    assert!(run_job_file(&jobs.path().join("gone.json")).is_err());
}
