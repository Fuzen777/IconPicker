//! Patching an exe, restoring it and applying its icon again, with what the app keeps of it.
//!
//! The exe is changed with the rights this process has. `elevate` makes the change again when Windows refuses it, in an elevated
//! copy of the app, and gives its outcome.

use std::fs;
use std::io;
use std::path::Path;

use super::patched_apps::{
    PatchDraft, PatchPreparationError, PatchedApp, PatchedAppState, PatchedAppStore,
};
use super::patcher::{ExeIconOperation, ExeIconOutcome, is_exe_running, run_operation};

/// Gives the exe the icon of an .ico file's content, once its original icon is saved, along with a full copy of it when asked
/// for.
pub fn patch_exe(
    store: &PatchedAppStore,
    exe: &Path,
    icon_file: &[u8],
    keep_full_copy: bool,
    elevate: impl FnOnce(&ExeIconOperation) -> ExeIconOutcome,
) -> ExeIconOutcome {
    // Before anything is saved: a full copy can take a while.
    if !exe.is_file() {
        return ExeIconOutcome::Missing;
    }
    if is_exe_running(exe) {
        return ExeIconOutcome::Running;
    }
    let draft = match store.prepare(exe, icon_file, keep_full_copy) {
        Ok(draft) => draft,
        Err(PatchPreparationError::NoIcon) => return ExeIconOutcome::NoIcon,
        Err(PatchPreparationError::Io(error)) => return failure(&error),
    };
    let operation = ExeIconOperation::Patch {
        exe: draft.exe_path.clone(),
        icon_file: draft.icon_path.clone(),
    };
    let outcome = change(&operation, elevate);
    if outcome == ExeIconOutcome::Applied {
        return record(store.commit(draft).map(drop));
    }
    discard(store, &draft);
    outcome
}

/// Gives an exe its patched icon again, once an update brought the original back. The new version's original is saved first,
/// without a full copy.
pub fn reapply_icon(
    store: &PatchedAppStore,
    app: &PatchedApp,
    elevate: impl FnOnce(&ExeIconOperation) -> ExeIconOutcome,
) -> ExeIconOutcome {
    match fs::read(store.icon_path(app)) {
        Ok(icon_file) => patch_exe(store, &app.exe_path, &icon_file, false, elevate),
        Err(error) if error.kind() == io::ErrorKind::NotFound => ExeIconOutcome::Missing,
        Err(error) => failure(&error),
    }
}

/// Puts the original back, from the full copy when one was kept and otherwise from the saved icon, and takes the exe off the
/// list. An exe that changed since its patch is left alone: its original would undo the update.
pub fn restore_exe(
    store: &PatchedAppStore,
    app: &PatchedApp,
    elevate: impl FnOnce(&ExeIconOperation) -> ExeIconOutcome,
) -> ExeIconOutcome {
    match app.state() {
        PatchedAppState::Patched => {}
        PatchedAppState::Changed => return ExeIconOutcome::Changed,
        PatchedAppState::Missing => return ExeIconOutcome::Missing,
    }
    let (exe, copy) = (app.exe_path.clone(), store.full_copy_path(app));
    let operation = if app.has_full_copy && copy.is_file() {
        ExeIconOperation::RestoreCopy { exe, copy }
    } else {
        let backup = store.backup_path(app);
        ExeIconOperation::RestoreIcon { exe, backup }
    };
    match change(&operation, elevate) {
        ExeIconOutcome::Applied => record(store.forget(&app.id)),
        outcome => outcome,
    }
}

fn change(
    operation: &ExeIconOperation,
    elevate: impl FnOnce(&ExeIconOperation) -> ExeIconOutcome,
) -> ExeIconOutcome {
    match run_operation(operation) {
        ExeIconOutcome::Refused => elevate(operation),
        outcome => outcome,
    }
}

fn record(result: io::Result<()>) -> ExeIconOutcome {
    result.map_or_else(
        |error| ExeIconOutcome::NotRecorded(error.to_string()),
        |()| ExeIconOutcome::Applied,
    )
}

fn discard(store: &PatchedAppStore, draft: &PatchDraft) {
    // What stays isn't listed, or is replaced by the next patch.
    let _ = store.discard(draft);
}

fn failure(error: &io::Error) -> ExeIconOutcome {
    ExeIconOutcome::Failed(error.to_string())
}
