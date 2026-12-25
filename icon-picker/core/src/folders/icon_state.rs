//! What a folder's `desktop.ini` says about its icon.

use std::io;
use std::path::{Path, PathBuf};

use serde::Serialize;
use ts_rs::TS;
use windows_sys::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_READONLY, FILE_ATTRIBUTE_SYSTEM};

use super::desktop_ini::{DesktopIni, IconSetting};
use super::files::{expand_environment_variables, full_path_from, path_inside_folder};
use super::icon_writer::COPIED_ICON_SETTING;
use crate::{shell, win32};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum FolderIconKind {
    /// The default folder icon.
    None,
    /// A copy made by the app: `folder-icon.ico` inside the folder.
    Copied,
    /// A link to a file inside the folder, such as `bin\Game.exe,0`.
    Linked,
    /// An icon file somewhere else, usually set by hand.
    External,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FolderIconState {
    pub kind: FolderIconKind,
    /// The icon file is missing, or the folder lacks the attribute Explorer needs to read `desktop.ini`, so Explorer
    /// shows the default icon.
    pub is_broken: bool,
    /// The raw `IconResource` or `IconFile` value.
    pub icon_setting: Option<String>,
    /// The icon file's full path.
    pub icon_path: Option<PathBuf>,
    pub icon_index: i32,
    /// Read through a shortcut to the folder: the folder has a working icon, but the shortcut doesn't point at it, so it may
    /// still show the plain folder.
    pub is_missing_from_shortcut: bool,
}

impl FolderIconState {
    pub const NO_ICON: Self = Self {
        kind: FolderIconKind::None,
        is_broken: false,
        icon_setting: None,
        icon_path: None,
        icon_index: 0,
        is_missing_from_shortcut: false,
    };

    /// The folder has no working icon.
    pub fn needs_icon(&self) -> bool {
        self.kind == FolderIconKind::None || self.is_broken || self.is_missing_from_shortcut
    }

    /// The folder's icon as a shortcut to it shows it.
    pub fn read_through_shortcut(folder: &Path, shortcut: &Path) -> io::Result<Self> {
        let mut state = Self::read(folder)?;
        if let Some(icon_path) = &state.icon_path
            && !state.is_broken
        {
            let is_shown = shell::read_own_icon(shortcut).is_some_and(|icon| {
                let (shown, own) = (icon.path.to_string_lossy(), icon_path.to_string_lossy());
                shown.to_lowercase() == own.to_lowercase() && icon.icon_index == state.icon_index
            });
            state.is_missing_from_shortcut = !is_shown;
        }
        Ok(state)
    }

    pub fn read(folder: &Path) -> io::Result<Self> {
        let ini = DesktopIni::read(folder)?;
        let Some(setting) = ini.icon_setting() else {
            return Ok(Self::NO_ICON);
        };
        let (icon_file, icon_index) = split_icon_setting(&setting, &ini);
        let icon_path = full_path_from(folder, &expand_environment_variables(&icon_file));
        let kind = if setting.value.eq_ignore_ascii_case(COPIED_ICON_SETTING) {
            FolderIconKind::Copied
        } else if icon_path
            .as_deref()
            .is_some_and(|path| path_inside_folder(path, folder).is_some())
        {
            FolderIconKind::Linked
        } else {
            FolderIconKind::External
        };
        // Explorer only reads desktop.ini in folders marked read-only or system.
        let is_read_by_explorer =
            win32::attributes(folder)? & (FILE_ATTRIBUTE_READONLY | FILE_ATTRIBUTE_SYSTEM) != 0;
        let icon_exists = icon_path.as_deref().is_some_and(Path::is_file);
        Ok(Self {
            kind,
            is_broken: !icon_exists || !is_read_by_explorer,
            icon_setting: Some(setting.value),
            icon_path,
            icon_index,
            is_missing_from_shortcut: false,
        })
    }
}

/// `IconResource` holds "file,index"; the older `IconFile` holds the file alone, with `IconIndex` beside it.
fn split_icon_setting(setting: &IconSetting, ini: &DesktopIni) -> (String, i32) {
    let file_name = |text: &str| text.trim().trim_matches('"').to_owned();
    if setting.key.eq_ignore_ascii_case("IconFile") {
        let index = ini.value("IconIndex").and_then(|text| text.parse().ok());
        return (file_name(&setting.value), index.unwrap_or(0));
    }
    if let Some((file, index)) = setting.value.rsplit_once(',')
        && !file.is_empty()
        && let Ok(index) = index.trim().parse()
    {
        return (file_name(file), index);
    }
    (file_name(&setting.value), 0)
}
