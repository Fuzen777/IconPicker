//! Icon changes, and the file that hands them to an elevated copy of the app. The job goes through a file because the
//! elevated copy can't be given objects directly.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use ts_rs::TS;

use super::target::{IconTarget, plan_icon};
use crate::folders;
use crate::icons::{IconSource, IconSourceError, IconSourceProblem};
use crate::launch::JOB_SWITCH;
use crate::patching::{ExeIconOperation, ExeIconOutcome, run_operation};
use crate::progress::TaskProgress;
use crate::shell::{
    ElevationError, notify_icons_changed, read_folder_target, remove_folder_icon, run_elevated,
    show_folder_icon,
};

/// One thing to change. For a folder chosen through a shortcut to it, the shortcut shows the icon too.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "change")]
pub enum IconChange {
    SetFolderIcon {
        folder: PathBuf,
        source: IconSource,
        shortcut: Option<PathBuf>,
    },
    RemoveFolderIcon {
        folder: PathBuf,
        shortcut: Option<PathBuf>,
    },
}

impl IconChange {
    /// The folder whose icon changes, and the shortcut that shows it too.
    pub fn folder(&self) -> (&Path, Option<&Path>) {
        match self {
            Self::SetFolderIcon {
                folder, shortcut, ..
            }
            | Self::RemoveFolderIcon { folder, shortcut } => (folder, shortcut.as_deref()),
        }
    }
}

/// Icon changes, and how to make them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyJob {
    pub target: IconTarget,
    pub changes: Vec<IconChange>,
}

/// What an elevated copy is asked to do.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ElevatedJob {
    /// Answered with a `ChangeOutcome` for each change.
    ChangeIcons(ApplyJob),
    /// Answered with an `ExeIconOutcome`.
    ChangeExe(ExeIconOperation),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", tag = "result")]
#[ts(export)]
pub enum ChangeOutcome {
    Applied,
    /// Nothing to do: there was no icon to remove.
    Unchanged,
    /// Windows refused access; an elevated copy may manage.
    Refused,
    Failed {
        /// Why the chosen file couldn't give an icon, when that is the reason.
        problem: Option<IconSourceProblem>,
        message: String,
    },
}

#[derive(Debug, Error)]
pub enum ElevatedRunError {
    #[error(transparent)]
    Elevation(#[from] ElevationError),
    #[error("the job file can't be used: {0}")]
    JobFile(#[from] io::Error),
    #[error("the elevated copy left no result")]
    NoResult,
}

/// Makes the changes with the rights this process has, and gives each one's outcome in order. Cancelling stops before the
/// next change, so the list then ends early.
pub fn apply_changes(job: &ApplyJob, progress: &TaskProgress) -> Vec<ChangeOutcome> {
    run_job(job, progress, |_| true)
}

fn run_job(
    job: &ApplyJob,
    progress: &TaskProgress,
    is_allowed: impl Fn(&IconChange) -> bool,
) -> Vec<ChangeOutcome> {
    let mut outcomes = Vec::with_capacity(job.changes.len());
    for change in &job.changes {
        if progress.step().is_err() {
            break;
        }
        outcomes.push(if is_allowed(change) {
            apply_change(change, job.target)
        } else {
            ChangeOutcome::Failed {
                problem: None,
                message: "Not an existing folder.".to_owned(),
            }
        });
    }
    if outcomes.contains(&ChangeOutcome::Applied) {
        notify_icons_changed();
    }
    outcomes
}

fn apply_change(change: &IconChange, target: IconTarget) -> ChangeOutcome {
    let result = match change {
        IconChange::SetFolderIcon {
            folder,
            source,
            shortcut,
        } => set_folder_icon(folder, source, shortcut.as_deref(), target).map(|()| true),
        IconChange::RemoveFolderIcon { folder, shortcut } => {
            remove_icon(folder, shortcut.as_deref()).map_err(IconSourceError::Io)
        }
    };
    match result {
        Ok(true) => ChangeOutcome::Applied,
        Ok(false) => ChangeOutcome::Unchanged,
        Err(IconSourceError::Io(error)) if error.kind() == io::ErrorKind::PermissionDenied => {
            ChangeOutcome::Refused
        }
        Err(error) => ChangeOutcome::Failed {
            problem: error.problem(),
            message: error.to_string(),
        },
    }
}

fn set_folder_icon(
    folder: &Path,
    source: &IconSource,
    shortcut: Option<&Path>,
    target: IconTarget,
) -> Result<(), IconSourceError> {
    folders::set_icon(folder, &plan_icon(folder, source, target)?)?;
    if let Some(shortcut) = shortcut {
        show_folder_icon(shortcut, folder)?;
    }
    Ok(())
}

/// Returns whether the folder or the shortcut had an icon to remove.
fn remove_icon(folder: &Path, shortcut: Option<&Path>) -> io::Result<bool> {
    let is_folder_changed = folders::remove_icon(folder)?;
    let is_shortcut_changed = match shortcut {
        Some(shortcut) => remove_folder_icon(shortcut, folder)?,
        None => false,
    };
    Ok(is_folder_changed || is_shortcut_changed)
}

/// Hands changes to an elevated copy of `program`, waits for it and gives their outcomes in order.
pub fn apply_changes_elevated(
    program: &Path,
    jobs_folder: &Path,
    job: &ApplyJob,
) -> Result<Vec<ChangeOutcome>, ElevatedRunError> {
    run_job_elevated(program, jobs_folder, &ElevatedJob::ChangeIcons(job.clone()))
}

/// Hands a change to an exe to an elevated copy of `program`, waits for it and gives its outcome.
pub fn change_exe_elevated(
    program: &Path,
    jobs_folder: &Path,
    operation: &ExeIconOperation,
) -> Result<ExeIconOutcome, ElevatedRunError> {
    run_job_elevated(
        program,
        jobs_folder,
        &ElevatedJob::ChangeExe(operation.clone()),
    )
}

/// The job and its result, kept in `jobs_folder` meanwhile, are deleted afterwards.
fn run_job_elevated<T: DeserializeOwned>(
    program: &Path,
    jobs_folder: &Path,
    job: &ElevatedJob,
) -> Result<T, ElevatedRunError> {
    fs::create_dir_all(jobs_folder)?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos());
    let job_path = jobs_folder.join(format!("{}-{stamp}.json", std::process::id()));
    fs::write(&job_path, serde_json::to_vec(job).map_err(io::Error::from)?)?;
    let result = run_elevated(program, JOB_SWITCH, &job_path)
        .map_err(ElevatedRunError::from)
        .and_then(|_| {
            let result =
                fs::read(result_path(&job_path)).map_err(|_| ElevatedRunError::NoResult)?;
            serde_json::from_slice(&result).map_err(|_| ElevatedRunError::NoResult)
        });
    let _ = fs::remove_file(result_path(&job_path));
    let _ = fs::remove_file(&job_path);
    result
}

/// Runs in the elevated copy: makes the changes in the job file and writes their outcomes beside it. Only existing folders,
/// shortcuts to folders and existing .exe files are touched, by full path.
pub fn run_job_file(job_path: &Path) -> io::Result<()> {
    let result = match serde_json::from_slice(&fs::read(job_path)?)? {
        ElevatedJob::ChangeIcons(job) => {
            serde_json::to_vec(&run_job(&job, &TaskProgress::default(), is_valid))
        }
        ElevatedJob::ChangeExe(operation) => serde_json::to_vec(&if is_valid_exe(&operation) {
            run_operation(&operation)
        } else {
            ExeIconOutcome::Failed("Not an existing .exe file.".to_owned())
        }),
    };
    fs::write(result_path(job_path), result?)
}

fn result_path(job_path: &Path) -> PathBuf {
    job_path.with_extension("result.json")
}

fn is_valid(change: &IconChange) -> bool {
    let is_folder = |folder: &Path, shortcut: Option<&Path>| {
        let is_shortcut_valid = shortcut.is_none_or(|shortcut| {
            shortcut.is_absolute() && read_folder_target(shortcut).is_some()
        });
        folder.is_absolute() && folder.is_dir() && is_shortcut_valid
    };
    match change {
        IconChange::SetFolderIcon {
            folder,
            source,
            shortcut,
        } => source.path.is_absolute() && is_folder(folder, shortcut.as_deref()),
        IconChange::RemoveFolderIcon { folder, shortcut } => is_folder(folder, shortcut.as_deref()),
    }
}

fn is_valid_exe(operation: &ExeIconOperation) -> bool {
    let (exe, input) = operation.paths();
    let is_exe = exe
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("exe"));
    is_exe && exe.is_absolute() && exe.is_file() && input.is_absolute() && input.is_file()
}
