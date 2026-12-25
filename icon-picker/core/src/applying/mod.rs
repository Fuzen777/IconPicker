//! Applying changes, here or, when Windows refuses, in a short-lived elevated copy of the app.

mod job;
mod selection;

pub use job::{
    ChangeOutcome, ElevatedRunError, IconChange, JOB_SWITCH, apply_change, run_change_elevated,
    run_job_file,
};
pub use selection::IconFileSelection;
