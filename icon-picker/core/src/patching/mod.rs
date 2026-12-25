//! Replaces the main icon inside an exe, reversibly, and keeps what putting it back needs.

mod anti_cheat;
mod changes;
mod exe_resources;
mod patched_apps;
mod patcher;
mod pe_layout;

pub use anti_cheat::detect_anti_cheat;
pub use changes::{patch_exe, reapply_icon, restore_exe};
pub use exe_resources::{IconImageResource, IconResourceBackup};
pub use patched_apps::{
    PatchDraft, PatchPreparationError, PatchedApp, PatchedAppState, PatchedAppStore,
};
pub use patcher::{
    ExeIconOperation, ExeIconOutcome, ExeInspection, inspect_exe, is_exe_running, read_backup,
    read_main_icon, run_operation, write_backup,
};
