//! Icon Picker's logic, with no Tauri dependency: reading and writing folder icons, the icons inside executables, SVGs
//! and thumbnails live here, with their tests. The app crate (`src-tauri`) only exposes them to the UI.
//!
//! It keeps the file formats of the WinUI app it replaced, up to 0.4.0 (`folder-icon.ico`, `desktop.ini`, saved exe icons), so
//! what that app wrote still works. Types the UI reads derive `ts_rs::TS` with `#[ts(export)]`: `cargo test` writes them to
//! the UI's `src/bindings`.

pub mod applying;
pub mod batch;
pub mod builder;
mod colors;
pub mod copy_kind;
pub mod folders;
pub mod icons;
pub mod launch;
pub mod patching;
pub mod picker;
mod processes;
pub mod progress;
pub mod search;
pub mod shell;
pub mod storage;
mod win32;
