//! The icons shortcuts show: reading them from .lnk and .url files, and giving a shortcut to a folder the folder's icon.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Once;

use windows::Win32::Storage::FileSystem::WIN32_FIND_DATAW;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, CoCreateInstance, CoIncrementMTAUsage, IPersistFile, STGM, STGM_READ,
    STGM_READWRITE,
};
use windows::Win32::UI::Shell::{IShellLinkW, SLGP_RAWPATH, ShellLink};
use windows::core::{HSTRING, Interface};

use super::notify_item_changed;
use crate::folders::{
    FolderIconState, decode_text, expand_environment_variables, full_path_from, path_inside_folder,
};

const PATH_BUFFER_LENGTH: usize = 1024;

/// The high half of an HRESULT that wraps one of Windows' plain error codes.
const WIN32_FACILITY: u32 = 0x8007;

/// The file a shortcut takes its icon from, and which icon inside it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShortcutIcon {
    pub path: PathBuf,
    /// For an .exe or .dll, which of its icons, as in `IconResource=file,N` (a negative N is a resource ID).
    pub icon_index: i32,
}

pub fn is_shortcut(path: &Path) -> bool {
    has_extension(path, "lnk") || has_extension(path, "url")
}

fn has_extension(path: &Path, extension: &str) -> bool {
    path.extension()
        .is_some_and(|own| own.eq_ignore_ascii_case(extension))
}

/// The icon the shortcut shows: the one it was given, otherwise its target's first icon when the target is an .exe. None when
/// the shortcut can't be read, shows its target's file-type icon (a document, a folder, a web page), or its icon file is
/// missing.
pub fn read_shortcut_icon(shortcut: &Path) -> Option<ShortcutIcon> {
    let (path, icon_index) = if has_extension(shortcut, "url") {
        read_internet_shortcut(&fs::read(shortcut).ok()?)?
    } else {
        let link = Link::open(shortcut, STGM_READ).ok()?;
        // Any other target shows its file type's icon, which says nothing about the app.
        link.icon_location().or_else(|| {
            let target = link.target()?;
            has_extension(Path::new(&target), "exe").then_some((target, 0))
        })?
    };
    if path.contains("://") {
        return None;
    }
    let icon = to_icon(shortcut, &path, icon_index)?;
    icon.path.is_file().then_some(icon)
}

/// The icon a .lnk shortcut was given, or none when it has none of its own: it then shows its target's.
pub fn read_own_icon(shortcut: &Path) -> Option<ShortcutIcon> {
    let (path, icon_index) = Link::open(shortcut, STGM_READ).ok()?.icon_location()?;
    to_icon(shortcut, &path, icon_index)
}

/// The folder a .lnk shortcut opens, or none when it opens anything else or its folder is missing. A drive doesn't count,
/// since it can't take a folder icon.
pub fn read_folder_target(shortcut: &Path) -> Option<PathBuf> {
    if !has_extension(shortcut, "lnk") {
        return None;
    }
    let target = Link::open(shortcut, STGM_READ).ok()?.target()?;
    let target = full_path_from(shortcut.parent()?, &expand_environment_variables(&target))?;
    (target.parent().is_some() && target.is_dir()).then_some(target)
}

/// Points the shortcut at the folder's working icon: Explorer doesn't reliably show a folder's icon on shortcuts made before
/// it was set. Does nothing when the folder has none.
pub(crate) fn show_folder_icon(shortcut: &Path, folder: &Path) -> io::Result<()> {
    let state = FolderIconState::read(folder)?;
    match &state.icon_path {
        Some(icon_path) if !state.is_broken => {
            write_icon(shortcut, icon_path.as_os_str().into(), state.icon_index)
        }
        _ => Ok(()),
    }
}

/// Takes off the shortcut's icon when it comes from inside the folder, so it shows its target's again. An icon from anywhere
/// else was set by hand and stays. Returns whether anything changed.
pub(crate) fn remove_folder_icon(shortcut: &Path, folder: &Path) -> io::Result<bool> {
    let is_from_folder = read_own_icon(shortcut)
        .is_some_and(|icon| path_inside_folder(&icon.path, folder).is_some());
    if is_from_folder {
        write_icon(shortcut, HSTRING::new(), 0)?;
    }
    Ok(is_from_folder)
}

fn write_icon(shortcut: &Path, icon_path: HSTRING, icon_index: i32) -> io::Result<()> {
    let link = Link::open(shortcut, STGM_READWRITE)?;
    // SAFETY: both strings are NUL-terminated and outlive the calls.
    unsafe {
        link.0
            .SetIconLocation(&icon_path, icon_index)
            .and_then(|()| link.0.cast::<IPersistFile>())
            .and_then(|file| file.Save(&HSTRING::from(shortcut.as_os_str()), true))
            .map_err(to_io_error)?;
    }
    notify_item_changed(shortcut);
    Ok(())
}

fn to_icon(shortcut: &Path, path: &str, icon_index: i32) -> Option<ShortcutIcon> {
    let path = expand_environment_variables(path.trim().trim_matches('"'));
    let path = full_path_from(shortcut.parent()?, &path)?;
    Some(ShortcutIcon { path, icon_index })
}

/// An open .lnk file.
struct Link(IShellLinkW);

impl Link {
    fn open(shortcut: &Path, access: STGM) -> io::Result<Self> {
        static COM: Once = Once::new();
        // SAFETY: keeps COM's shared apartment open for the whole process, so any thread can use the shell's objects without
        // setting COM up and taking it down itself.
        COM.call_once(|| unsafe {
            let _ = CoIncrementMTAUsage();
        });
        // SAFETY: the path is NUL-terminated and outlives the call.
        unsafe {
            let link: IShellLinkW =
                CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).map_err(to_io_error)?;
            link.cast::<IPersistFile>()
                .and_then(|file| file.Load(&HSTRING::from(shortcut.as_os_str()), access))
                .map_err(to_io_error)?;
            Ok(Self(link))
        }
    }

    /// The icon the shortcut was given, as stored.
    fn icon_location(&self) -> Option<(String, i32)> {
        let mut buffer = [0u16; PATH_BUFFER_LENGTH];
        let mut icon_index = 0;
        // SAFETY: the buffer's length goes along with it.
        unsafe { self.0.GetIconLocation(&mut buffer, &mut icon_index) }.ok()?;
        Some((read_buffer(&buffer)?, icon_index))
    }

    /// What the shortcut opens, as stored: environment variables included, without checking that it exists.
    fn target(&self) -> Option<String> {
        let mut buffer = [0u16; PATH_BUFFER_LENGTH];
        let mut details = WIN32_FIND_DATAW::default();
        // SAFETY: as above.
        unsafe {
            self.0
                .GetPath(&mut buffer, &mut details, SLGP_RAWPATH.0 as u32)
        }
        .ok()?;
        read_buffer(&buffer)
    }
}

/// None when there is only blank text.
fn read_buffer(buffer: &[u16]) -> Option<String> {
    let end = buffer.iter().position(|unit| *unit == 0);
    let text = String::from_utf16_lossy(&buffer[..end.unwrap_or(buffer.len())]);
    (!text.trim().is_empty()).then_some(text)
}

fn to_io_error(error: windows::core::Error) -> io::Error {
    let code = error.code().0.cast_unsigned();
    if code >> 16 == WIN32_FACILITY {
        io::Error::from_raw_os_error((code & 0xFFFF) as i32)
    } else {
        io::Error::other(error.message())
    }
}

/// The icon in an internet shortcut's `[InternetShortcut]` section. Steam's game shortcuts point at the game's .ico in
/// Steam's folder.
fn read_internet_shortcut(bytes: &[u8]) -> Option<(String, i32)> {
    let text = decode_text(bytes);
    let mut path = None;
    let mut icon_index = 0;
    let mut is_in_section = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            is_in_section = line.eq_ignore_ascii_case("[InternetShortcut]");
        } else if is_in_section && let Some((key, value)) = line.split_once('=') {
            let (key, value) = (key.trim(), value.trim());
            if key.eq_ignore_ascii_case("IconFile") {
                path = Some(value.to_owned());
            } else if key.eq_ignore_ascii_case("IconIndex") {
                icon_index = value.parse().unwrap_or(icon_index);
            }
        }
    }
    path.filter(|path| !path.is_empty())
        .map(|path| (path, icon_index))
}
