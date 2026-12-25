//! Replaces the main icon inside an exe, reversibly.

mod exe_resources;
mod patcher;
mod pe_layout;

pub use exe_resources::{IconImageResource, IconResourceBackup};
pub use patcher::{
    ExeIconOperation, ExeIconOutcome, ExeInspection, inspect_exe, is_exe_running, read_backup,
    read_main_icon, run_operation, write_backup,
};
