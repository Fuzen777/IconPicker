//! The clipboard: the files copied in Explorer or the paths in copied text, and what the app copies itself.

use std::ffi::OsString;
use std::io;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::ptr;
use std::thread;
use std::time::Duration;

use windows_sys::Win32::Foundation::GlobalFree;
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
    RegisterClipboardFormatW, SetClipboardData,
};
use windows_sys::Win32::System::Memory::{
    GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
};
use windows_sys::Win32::System::Ole::{CF_DIBV5, CF_HDROP, CF_UNICODETEXT};
use windows_sys::Win32::UI::Shell::DragQueryFileW;
use windows_sys::core::w;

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

/// Puts text on the clipboard.
pub fn copy_text(text: &str) -> io::Result<()> {
    let units = text.encode_utf16().chain([0]);
    let bytes: Vec<u8> = units.flat_map(u16::to_le_bytes).collect();
    copy(&[(u32::from(CF_UNICODETEXT), bytes)])
}

/// Puts a PNG on the clipboard as a picture, to paste into image apps, along with a file, to paste into Explorer or back into
/// the app.
pub fn copy_picture_and_file(png: Vec<u8>, file: &Path) -> io::Result<()> {
    let picture = image::load_from_memory_with_format(&png, image::ImageFormat::Png)
        .map_err(io::Error::other)?
        .into_rgba8();
    // SAFETY: the name is a constant, null-terminated string.
    let png_format = unsafe { RegisterClipboardFormatW(w!("PNG")) };
    if png_format == 0 {
        return Err(io::Error::last_os_error());
    }
    copy(&[
        (png_format, png),
        (u32::from(CF_DIBV5), to_bitmap(&picture)),
        (u32::from(CF_HDROP), to_dropped_file(file)),
    ])
}

/// Replaces what is on the clipboard. The data stays there once the app closes.
fn copy(formats: &[(u32, Vec<u8>)]) -> io::Result<()> {
    let _clipboard = OpenedClipboard::open().ok_or_else(io::Error::last_os_error)?;
    // SAFETY: the clipboard is open. Each block is as long as what is written to it, and belongs to the clipboard once
    // SetClipboardData took it.
    unsafe {
        if EmptyClipboard() == 0 {
            return Err(io::Error::last_os_error());
        }
        for (format, bytes) in formats {
            let memory = GlobalAlloc(GMEM_MOVEABLE, bytes.len());
            if memory.is_null() {
                return Err(io::Error::last_os_error());
            }
            let target = GlobalLock(memory).cast::<u8>();
            if !target.is_null() {
                target.copy_from_nonoverlapping(bytes.as_ptr(), bytes.len());
                GlobalUnlock(memory);
            }
            if target.is_null() || SetClipboardData(*format, memory).is_null() {
                let error = io::Error::last_os_error();
                GlobalFree(memory);
                return Err(error);
            }
        }
    }
    Ok(())
}

/// A picture as `CF_DIBV5` holds it: a BITMAPV5HEADER, then blue, green, red and alpha from the bottom row up.
fn to_bitmap(picture: &image::RgbaImage) -> Vec<u8> {
    const HEADER_LENGTH: u32 = 124;
    const BI_BITFIELDS: u32 = 3;
    const S_RGB: u32 = 0x7352_4742;
    const LCS_GM_IMAGES: u32 = 4;
    let (width, height) = picture.dimensions();
    let planes_and_depth = 1 | 32 << 16;
    let mut header = [0u32; HEADER_LENGTH as usize / size_of::<u32>()];
    header[..6].copy_from_slice(&[
        HEADER_LENGTH,
        width,
        height,
        planes_and_depth,
        BI_BITFIELDS,
        width * height * 4,
    ]);
    // The masks of red, green, blue and alpha, then the color space.
    header[10..15].copy_from_slice(&[0x00FF_0000, 0x0000_FF00, 0x0000_00FF, 0xFF00_0000, S_RGB]);
    header[27] = LCS_GM_IMAGES;
    let pixels = picture.rows().rev().flatten();
    let pixels =
        pixels.flat_map(|&image::Rgba([red, green, blue, alpha])| [blue, green, red, alpha]);
    header
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .chain(pixels)
        .collect()
}

/// A file as `CF_HDROP` holds it: a DROPFILES structure, then the path, ended by two zeros.
fn to_dropped_file(file: &Path) -> Vec<u8> {
    const PATHS_START: u32 = 20;
    const IS_UNICODE: u32 = 1;
    let header = [PATHS_START, 0, 0, 0, IS_UNICODE].into_iter();
    let path = file.as_os_str().encode_wide().chain([0, 0]);
    let path = path.flat_map(u16::to_le_bytes);
    header.flat_map(u32::to_le_bytes).chain(path).collect()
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
    fn copied_picture_is_a_bottom_up_bitmap_with_transparency() {
        let mut picture = image::RgbaImage::new(1, 2);
        picture.put_pixel(0, 0, image::Rgba([1, 2, 3, 4]));
        picture.put_pixel(0, 1, image::Rgba([5, 6, 7, 8]));

        let bitmap = to_bitmap(&picture);

        assert_eq!(bitmap.len(), 124 + 8);
        assert_eq!(
            bitmap[..16],
            [124, 0, 0, 0, 1, 0, 0, 0, 2, 0, 0, 0, 1, 0, 32, 0]
        );
        assert_eq!(bitmap[124..], [7, 6, 5, 8, 3, 2, 1, 4]);
    }

    #[test]
    fn copied_file_is_a_list_of_one_path() {
        let list = to_dropped_file(Path::new("C:\\a"));

        assert_eq!(
            list[..20],
            [20, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0]
        );
        assert_eq!(list[20..], *b"C\0:\0\\\0a\0\0\0\0\0");
    }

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
