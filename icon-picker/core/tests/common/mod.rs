//! What several test files share.

#![allow(dead_code, reason = "each test file uses its own part")]

use std::fs;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};

use icon_picker_core::icons::{IcoImage, build_ico};
use image::{ImageFormat, Rgba, RgbaImage};

pub const READ_ONLY: u32 = 0x1;
pub const HIDDEN_SYSTEM: u32 = 0x2 | 0x4;

/// An executable that holds icons and a signature of its own. Tests only ever change copies of it.
pub fn icon_exe() -> PathBuf {
    let folder = |variable: &str| PathBuf::from(std::env::var_os(variable).unwrap_or_default());
    [
        folder("ProgramFiles").join(r"dotnet\dotnet.exe"),
        folder("ProgramFiles(x86)").join(r"Microsoft\Edge\Application\msedge.exe"),
    ]
    .into_iter()
    .find(|path| path.is_file())
    .expect("this PC has .NET or Edge")
}

/// A copy of `icon_exe` in the folder.
pub fn copy_icon_exe(folder: &Path, relative_path: &str) -> PathBuf {
    let path = folder.join(relative_path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::copy(icon_exe(), &path).unwrap();
    path
}

pub fn attributes(path: &Path) -> u32 {
    fs::metadata(path).unwrap().file_attributes()
}

/// A picture filled with one opaque color.
pub fn png(size: u32, color: [u8; 3]) -> Vec<u8> {
    let [red, green, blue] = color;
    let picture = RgbaImage::from_pixel(size, size, Rgba([red, green, blue, 255]));
    let mut png = std::io::Cursor::new(Vec::new());
    picture.write_to(&mut png, ImageFormat::Png).unwrap();
    png.into_inner()
}

/// An .ico file of four sizes, filled with one color.
pub fn icon_file(color: [u8; 3]) -> Vec<u8> {
    let images = [16, 32, 48, 256].map(|size| IcoImage::from_png(size, png(size, color)));
    build_ico(&images)
}
