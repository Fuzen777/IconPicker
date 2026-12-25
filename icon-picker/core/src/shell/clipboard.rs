//! The files copied in Explorer, or the paths in copied text.

use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::ptr;
use std::thread;
use std::time::Duration;

use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
};
use windows_sys::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
use windows_sys::Win32::System::Ole::{CF_HDROP, CF_UNICODETEXT};
use windows_sys::Win32::UI::Shell::DragQueryFileW;

/// Another program can hold the clipboard for a moment, so opening it is tried a few times.
const OPEN_ATTEMPTS: u32 = 10;
const OPEN_RETRY_DELAY: Duration = Duration::from_millis(20);

/// Copied text holding more lines than this is no list of paths.
const MAXIMUM_PATH_LINES: usize = 1000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClipboardPaths {
    /// Files or folders copied in Explorer.
    Files(Vec<PathBuf>),
    /// Full paths found in copied text.
    Text(Vec<PathBuf>),
    /// Nothing on the clipboard is a path, or another program kept it busy.
    None,
}

pub fn read_clipboard_paths() -> ClipboardPaths {
    let Some(_clipboard) = OpenedClipboard::open() else {
        return ClipboardPaths::None;
    };
    if let Some(files) = read_files() {
        return ClipboardPaths::Files(files);
    }
    match read_text().map(|text| parse_path_text(&text)) {
        Some(paths) if !paths.is_empty() => ClipboardPaths::Text(paths),
        _ => ClipboardPaths::None,
    }
}

/// The paths in copied text, one per line, as Explorer's Copy as Path and Everything's Copy Full Name give them. Lines
/// that aren't a full path are skipped, so any other text gives none.
pub fn parse_path_text(text: &str) -> Vec<PathBuf> {
    let lines: Vec<&str> = text
        .split(['\r', '\n'])
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    if lines.len() > MAXIMUM_PATH_LINES {
        return Vec::new();
    }
    lines
        .into_iter()
        .map(|line| crate::folders::expand_environment_variables(line.trim_matches('"').trim()))
        .filter(|line| !line.contains(['|', '\0', '<', '>', '"']))
        .map(PathBuf::from)
        .filter(|path| Path::is_absolute(path))
        .collect()
}

/// The clipboard, open until dropped.
struct OpenedClipboard;

impl OpenedClipboard {
    fn open() -> Option<Self> {
        for attempt in 0..OPEN_ATTEMPTS {
            if attempt > 0 {
                thread::sleep(OPEN_RETRY_DELAY);
            }
            // SAFETY: a null window ties the open clipboard to the current task.
            if unsafe { OpenClipboard(ptr::null_mut()) } != 0 {
                return Some(Self);
            }
        }
        None
    }
}

impl Drop for OpenedClipboard {
    fn drop(&mut self) {
        // SAFETY: this value exists only while the clipboard is open.
        unsafe { CloseClipboard() };
    }
}

/// The copied files. The clipboard has to be open.
fn read_files() -> Option<Vec<PathBuf>> {
    // SAFETY: the clipboard owns the handle, which stays valid while it is open. DragQueryFileW gives the count for the
    // index u32::MAX, a name's length for a null buffer, and writes at most the given number of units otherwise.
    unsafe {
        if IsClipboardFormatAvailable(u32::from(CF_HDROP)) == 0 {
            return None;
        }
        let drop = GetClipboardData(u32::from(CF_HDROP));
        if drop.is_null() {
            return None;
        }
        let count = DragQueryFileW(drop, u32::MAX, ptr::null_mut(), 0);
        let paths = (0..count)
            .map(|index| {
                let length = DragQueryFileW(drop, index, ptr::null_mut(), 0);
                let mut units = vec![0u16; length as usize + 1];
                let written = DragQueryFileW(drop, index, units.as_mut_ptr(), length + 1);
                units.truncate(written as usize);
                PathBuf::from(OsString::from_wide(&units))
            })
            .collect();
        Some(paths)
    }
}

/// The copied text. The clipboard has to be open.
fn read_text() -> Option<String> {
    // SAFETY: the clipboard owns the memory, valid while it is open; no more than its own size is read.
    unsafe {
        let memory = GetClipboardData(u32::from(CF_UNICODETEXT));
        if memory.is_null() {
            return None;
        }
        let text = GlobalLock(memory).cast::<u16>();
        if text.is_null() {
            return None;
        }
        let units = std::slice::from_raw_parts(text, GlobalSize(memory) / size_of::<u16>());
        let end = units.iter().position(|unit| *unit == 0);
        let text = String::from_utf16_lossy(&units[..end.unwrap_or(units.len())]);
        GlobalUnlock(memory);
        Some(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copied_text_gives_only_its_full_paths() {
        let text = "\"C:\\Games\\Game One\"\r\nnot a path\r\n  D:\\icon.ico \r\nrelative\\file.png\r\n%SystemRoot%\\notepad.exe";

        let paths = parse_path_text(text);

        assert_eq!(paths[0], Path::new("C:\\Games\\Game One"));
        assert_eq!(paths[1], Path::new("D:\\icon.ico"));
        assert_eq!(paths.len(), 3);
        assert!(paths[2].is_file());
        assert!(parse_path_text("https://example.com/icon.png").is_empty());
    }
}
