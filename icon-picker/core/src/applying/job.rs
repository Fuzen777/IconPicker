//! One change, and the file that hands it to an elevated copy of the app. The job goes through a file because the
//! elevated copy can't be given objects directly.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;
use ts_rs::TS;

use crate::folders::{self, IconWritePlan};
use crate::icons::{IconSource, IconSourceError, create_icon_file};
use crate::patching::{ExeIconOperation, ExeIconOutcome, run_operation};
use crate::shell::{ElevationError, run_elevated};

/// The command line switch, followed by the job file's path, that makes the app run a job and exit without a window.
pub const JOB_SWITCH: &str = "--elevated-job";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "change")]
pub enum IconChange {
    /// Copies the icon into the folder as its own.
    SetFolderIcon {
        folder: PathBuf,
        source: IconSource,
    },
    RemoveFolderIcon {
        folder: PathBuf,
    },
    ExeIcon {
        operation: ExeIconOperation,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", tag = "result", content = "message")]
#[ts(export)]
pub enum ChangeOutcome {
    Applied,
    /// Windows refused access; an elevated copy may manage.
    Refused,
    /// With the reason.
    Failed(String),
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

/// Makes a change with the rights this process has.
pub fn apply_change(change: &IconChange) -> ChangeOutcome {
    let result = match change {
        IconChange::SetFolderIcon { folder, source } => create_icon_file(source).and_then(|icon| {
            folders::set_icon(folder, &IconWritePlan::Copy(icon)).map_err(IconSourceError::Io)
        }),
        IconChange::RemoveFolderIcon { folder } => folders::remove_icon(folder)
            .map(drop)
            .map_err(IconSourceError::Io),
        IconChange::ExeIcon { operation } => {
            return match run_operation(operation) {
                ExeIconOutcome::Applied => ChangeOutcome::Applied,
                ExeIconOutcome::Refused => ChangeOutcome::Refused,
                other => ChangeOutcome::Failed(format!("{other:?}")),
            };
        }
    };
    match result {
        Ok(()) => ChangeOutcome::Applied,
        Err(IconSourceError::Io(error)) if error.kind() == io::ErrorKind::PermissionDenied => {
            ChangeOutcome::Refused
        }
        Err(error) => ChangeOutcome::Failed(error.to_string()),
    }
}

/// Hands a change to an elevated copy of `program`, waits for it and gives its outcome. The job and its result, kept in
/// `jobs_folder` meanwhile, are deleted afterwards.
pub fn run_change_elevated(
    program: &Path,
    jobs_folder: &Path,
    change: &IconChange,
) -> Result<ChangeOutcome, ElevatedRunError> {
    fs::create_dir_all(jobs_folder)?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos());
    let job_path = jobs_folder.join(format!("{}-{stamp}.json", std::process::id()));
    fs::write(
        &job_path,
        serde_json::to_vec(change).map_err(io::Error::from)?,
    )?;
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

/// Runs in the elevated copy: makes the change in the job file and writes the outcome beside it. Only existing folders and
/// existing .exe files are touched, by full path.
pub fn run_job_file(job_path: &Path) -> io::Result<()> {
    let change: IconChange = serde_json::from_slice(&fs::read(job_path)?)?;
    let outcome = if is_valid(&change) {
        apply_change(&change)
    } else {
        ChangeOutcome::Failed("Not an existing folder or .exe file.".to_owned())
    };
    fs::write(result_path(job_path), serde_json::to_vec(&outcome)?)
}

fn result_path(job_path: &Path) -> PathBuf {
    job_path.with_extension("result.json")
}

fn is_valid(change: &IconChange) -> bool {
    match change {
        IconChange::SetFolderIcon { folder, source } => {
            folder.is_absolute() && folder.is_dir() && source.path.is_absolute()
        }
        IconChange::RemoveFolderIcon { folder } => folder.is_absolute() && folder.is_dir(),
        IconChange::ExeIcon { operation } => {
            let (exe, input) = operation.paths();
            let is_exe = exe
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("exe"));
            is_exe && exe.is_absolute() && exe.is_file() && input.is_absolute() && input.is_file()
        }
    }
}
