//! Icon changes asked for from the window: making them, here or in an elevated copy, and telling what became of each.

use std::path::Path;

use icon_picker_core::applying::{
    ApplyJob, ChangeOutcome, ElevatedRunError, IconChange, IconTarget, apply_changes,
    apply_changes_elevated,
};
use icon_picker_core::batch::PlannedChange;
use icon_picker_core::progress::TaskProgress;
use icon_picker_core::shell::ElevationError;
use serde::Serialize;
use ts_rs::TS;

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "result"
)]
#[ts(export)]
pub enum ChangeReport {
    /// Windows' prompt was declined, so nothing changed.
    Declined,
    Done {
        was_elevated: bool,
        changes: Vec<ReportedChange>,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReportedChange {
    /// The folder's name, or the shortcut's for a folder opened through one.
    pub name: String,
    pub is_removal: bool,
    pub outcome: ChangeOutcome,
}

/// Makes the changes, and gives what became of each. None when Windows' prompt was declined.
pub fn make(
    changes: &[PlannedChange],
    target: IconTarget,
    is_elevated: bool,
    jobs_folder: &Path,
) -> Option<Vec<ChangeOutcome>> {
    let job = ApplyJob {
        target,
        changes: changes
            .iter()
            .map(|planned| planned.change.clone())
            .collect(),
    };
    if !is_elevated {
        return Some(apply_changes(&job, &TaskProgress::default()));
    }
    let failed = |message: String| ChangeOutcome::Failed {
        problem: None,
        message,
    };
    let result = std::env::current_exe()
        .map_err(|error| error.to_string())
        .and_then(
            |program| match apply_changes_elevated(&program, jobs_folder, &job) {
                Ok(outcomes) => Ok(Some(outcomes)),
                Err(ElevatedRunError::Elevation(ElevationError::Declined)) => Ok(None),
                Err(error) => Err(error.to_string()),
            },
        );
    result.unwrap_or_else(|message| Some(vec![failed(message); changes.len()]))
}

pub fn report(
    changes: &[PlannedChange],
    outcomes: Option<&[ChangeOutcome]>,
    was_elevated: bool,
) -> ChangeReport {
    let Some(outcomes) = outcomes else {
        return ChangeReport::Declined;
    };
    let changes = changes.iter().zip(outcomes);
    ChangeReport::Done {
        was_elevated,
        changes: changes
            .map(|(planned, outcome)| ReportedChange {
                name: name_of(&planned.change),
                is_removal: matches!(planned.change, IconChange::RemoveFolderIcon { .. }),
                outcome: outcome.clone(),
            })
            .collect(),
    }
}

fn name_of(change: &IconChange) -> String {
    let name = match change {
        IconChange::SetFolderIcon {
            folder, shortcut, ..
        }
        | IconChange::RemoveFolderIcon { folder, shortcut } => match shortcut {
            Some(shortcut) => shortcut.file_stem(),
            None => folder.file_name(),
        },
        IconChange::ExeIcon { operation } => operation.paths().0.file_stem(),
    };
    name.unwrap_or_default().to_string_lossy().into_owned()
}
