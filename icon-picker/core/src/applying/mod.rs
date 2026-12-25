//! Applying changes, here or, when Windows refuses, in a short-lived elevated copy of the app.

mod job;
mod selection;
mod target;

pub use job::{
    ApplyJob, ChangeOutcome, ElevatedJob, ElevatedRunError, IconChange, apply_changes,
    apply_changes_elevated, change_exe_elevated, run_job_file,
};
pub use selection::IconFileSelection;
pub use target::{IconTarget, link_path, links_into_version_folder, plan_icon, will_link};
