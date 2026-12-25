//! The product name in an executable's version information.

use std::ffi::c_void;
use std::path::Path;
use std::ptr;

use windows_sys::Win32::Storage::FileSystem::{
    FILE_VER_GET_LOCALISED, GetFileVersionInfoExW, GetFileVersionInfoSizeExW, VerQueryValueW,
};

use crate::win32;

/// Languages and code pages tried when the file's own gives nothing: US English in Unicode and ANSI, then any language.
const COMMON_LANGUAGES: [u32; 3] = [0x0409_04B0, 0x0409_04E4, 0x0409_0000];

/// None when the file has no product name.
pub(super) fn read_product_name(module: &Path) -> Option<String> {
    let info = VersionInfo::read(module)?;
    let own_language = info.language().unwrap_or(COMMON_LANGUAGES[1]);
    let mut product_name = None;
    for language in [own_language].into_iter().chain(COMMON_LANGUAGES) {
        product_name = info.text(language, "ProductName");
        // The first language with a file version is the one that counts.
        if info.text(language, "FileVersion").is_some() {
            break;
        }
    }
    let product_name = product_name?.trim().to_owned();
    (!product_name.is_empty()).then_some(product_name)
}

struct VersionInfo(Vec<u8>);

impl VersionInfo {
    fn read(module: &Path) -> Option<Self> {
        let path = win32::wide_path(module);
        // SAFETY: the path is NUL-terminated, and the buffer has the size Windows asked for.
        unsafe {
            let mut unused = 0;
            let size =
                GetFileVersionInfoSizeExW(FILE_VER_GET_LOCALISED, path.as_ptr(), &mut unused);
            let mut data = vec![0u8; size as usize];
            let is_read = size > 0
                && GetFileVersionInfoExW(
                    FILE_VER_GET_LOCALISED,
                    path.as_ptr(),
                    0,
                    size,
                    data.as_mut_ptr().cast(),
                ) != 0;
            is_read.then_some(Self(data))
        }
    }

    /// The first language and code page the file lists.
    fn language(&self) -> Option<u32> {
        let (value, size) = self.query(r"\VarFileInfo\Translation")?;
        if size < 4 {
            return None;
        }
        // SAFETY: the value holds at least two 16-bit numbers.
        let [language, code_page] = unsafe { value.cast::<[u16; 2]>().read_unaligned() };
        Some(u32::from(language) << 16 | u32::from(code_page))
    }

    fn text(&self, language: u32, name: &str) -> Option<String> {
        let (value, length) = self.query(&format!(r"\StringFileInfo\{language:08X}\{name}"))?;
        // SAFETY: for texts, the size is their length in UTF-16 units.
        let units = unsafe { std::slice::from_raw_parts(value.cast::<u16>(), length as usize) };
        let end = units.iter().position(|unit| *unit == 0);
        let text = String::from_utf16_lossy(&units[..end.unwrap_or(units.len())]);
        (!text.is_empty()).then_some(text)
    }

    /// A value inside the data, with its size.
    fn query(&self, name: &str) -> Option<(*const c_void, u32)> {
        let mut value = ptr::null_mut();
        let mut size = 0;
        // SAFETY: the name is NUL-terminated; the value Windows gives points into the data, which outlives its use here.
        let is_found = unsafe {
            VerQueryValueW(
                self.0.as_ptr().cast(),
                win32::wide_text(name).as_ptr(),
                &mut value,
                &mut size,
            )
        };
        (is_found != 0 && !value.is_null()).then_some((value.cast_const(), size))
    }
}
