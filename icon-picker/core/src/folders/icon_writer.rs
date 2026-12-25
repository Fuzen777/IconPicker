//! Sets and removes folder icons. A failed change puts the folder back as it was.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use windows_sys::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_READONLY, FILE_ATTRIBUTE_SYSTEM,
};

use super::desktop_ini::DesktopIni;
use super::files::delete_hidden_file;
use super::icon_state::{FolderIconKind, FolderIconState};
use crate::{shell, win32};

pub const ICON_FILE_NAME: &str = "folder-icon.ico";

/// Relative, so the icon survives the folder being moved or the drive letter changing. It is also how the app recognises
/// its own copies.
pub const COPIED_ICON_SETTING: &str = "folder-icon.ico,0";

/// What to write for a folder's new icon.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IconWritePlan {
    /// The bytes of an .ico file, written as `folder-icon.ico`.
    Copy(Vec<u8>),
    /// A file inside the folder, by its path from there.
    Link {
        relative_path: String,
        icon_index: i32,
    },
}

impl IconWritePlan {
    fn icon_setting(&self) -> String {
        match self {
            Self::Copy(_) => COPIED_ICON_SETTING.to_owned(),
            Self::Link {
                relative_path,
                icon_index,
            } => format!("{relative_path},{icon_index}"),
        }
    }
}

/// Gives the folder its new icon.
pub fn set_icon(folder: &Path, plan: &IconWritePlan) -> io::Result<()> {
    with_rollback(folder, || {
        let previous = FolderIconState::read(folder)?;
        let icon_path = folder.join(ICON_FILE_NAME);
        if let IconWritePlan::Copy(icon_file) = plan {
            delete_hidden_file(&icon_path)?;
            fs::write(&icon_path, icon_file)?;
            win32::set_attributes(&icon_path, FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM)?;
        }

        let mut ini = DesktopIni::read(folder)?;
        ini.set_icon_resource(&plan.icon_setting());
        ini.save()?;

        // A link replaces the copy, which nothing points to any more.
        if matches!(plan, IconWritePlan::Link { .. }) && previous.kind == FolderIconKind::Copied {
            delete_hidden_file(&icon_path)?;
        }

        // Explorer only reads desktop.ini in folders marked read-only or system. On a folder, read-only doesn't make the
        // files inside read-only.
        win32::set_attributes(folder, win32::attributes(folder)? | FILE_ATTRIBUTE_READONLY)
    })?;
    shell::notify_item_changed(folder);
    Ok(())
}

/// Removes the folder's custom icon and keeps its other settings. The icon file is only deleted when it is the app's own
/// copy. Returns whether anything changed.
pub fn remove_icon(folder: &Path) -> io::Result<bool> {
    let is_changed = with_rollback(folder, || {
        let was_copied = FolderIconState::read(folder)?.kind == FolderIconKind::Copied;
        if was_copied {
            delete_hidden_file(&folder.join(ICON_FILE_NAME))?;
        }
        let mut ini = DesktopIni::read(folder)?;
        if !ini.remove_icon_settings() {
            return Ok(was_copied);
        }
        if ini.has_content() {
            ini.save()?;
        } else {
            ini.delete()?;
            // Read-only was only there for desktop.ini, which is gone.
            win32::set_attributes(
                folder,
                win32::attributes(folder)? & !FILE_ATTRIBUTE_READONLY,
            )?;
        }
        Ok(true)
    })?;
    if is_changed {
        shell::notify_item_changed(folder);
    }
    Ok(is_changed)
}

/// Runs a change, and puts back the files and the folder's attributes when it fails. The change's own error is reported:
/// putting things back fails the same way when Windows refused the folder.
fn with_rollback<T>(folder: &Path, change: impl FnOnce() -> io::Result<T>) -> io::Result<T> {
    let attributes = win32::attributes(folder)?;
    let files = [DesktopIni::FILE_NAME, ICON_FILE_NAME]
        .map(|file_name| SavedFile::take(folder.join(file_name)));
    let [desktop_ini, icon_file] = files;
    let (desktop_ini, icon_file) = (desktop_ini?, icon_file?);
    change().inspect_err(|_| {
        let _ = desktop_ini.restore();
        let _ = icon_file.restore();
        let _ = win32::set_attributes(folder, attributes);
    })
}

struct SavedFile {
    path: PathBuf,
    /// The bytes and attributes; none when there was no file.
    content: Option<(Vec<u8>, u32)>,
}

impl SavedFile {
    fn take(path: PathBuf) -> io::Result<Self> {
        let content = if path.is_file() {
            Some((fs::read(&path)?, win32::attributes(&path)?))
        } else {
            None
        };
        Ok(Self { path, content })
    }

    fn restore(&self) -> io::Result<()> {
        let Some((bytes, attributes)) = &self.content else {
            return delete_hidden_file(&self.path);
        };
        if self.path.is_file() {
            win32::clear_attributes(&self.path)?;
        }
        fs::write(&self.path, bytes)?;
        win32::set_attributes(&self.path, *attributes)
    }
}
