//! What several test files share.

#![allow(dead_code, reason = "each test file uses its own part")]

use std::fs;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use icon_picker_core::icons::{IcoImage, build_ico};
use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};
use tempfile::TempDir;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, CoCreateInstance, CoIncrementMTAUsage, IPersistFile,
};
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
use windows::core::{HSTRING, Interface};

pub const READ_ONLY: u32 = 0x1;
pub const HIDDEN_SYSTEM: u32 = 0x2 | 0x4;

/// A temporary folder, deleted once dropped, whose path has no short names: Windows writes them out (`RUNNER~1` becomes
/// `runneradmin`) in the paths it gives back, which tests compare with their own.
pub fn temporary_folder() -> TempDir {
    let parent = std::env::temp_dir().canonicalize().unwrap();
    let parent = parent.to_str().unwrap();
    tempfile::tempdir_in(parent.strip_prefix(r"\\?\").unwrap_or(parent)).unwrap()
}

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

/// A picture of any size filled with one opaque color, in the format its name says.
pub fn write_picture(folder: &Path, relative_path: &str, width: u32, height: u32) -> PathBuf {
    let path = folder.join(relative_path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let picture = RgbaImage::from_pixel(width, height, Rgba([255, 0, 0, 255]));
    let picture = DynamicImage::ImageRgba8(picture);
    // JPEG has no transparency.
    if path.extension().is_some_and(|extension| extension == "jpg") {
        picture.into_rgb8().save(&path).unwrap();
    } else {
        picture.save(&path).unwrap();
    }
    path
}

pub fn write_file(folder: &Path, relative_path: &str, content: impl AsRef<[u8]>) -> PathBuf {
    let path = folder.join(relative_path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, content).unwrap();
    path
}

pub fn create_folder(folder: &Path, relative_path: &str) -> PathBuf {
    let path = folder.join(relative_path);
    fs::create_dir_all(&path).unwrap();
    path
}

pub fn hide(path: &Path) {
    let status = Command::new("attrib").arg("+H").arg(path).status();
    assert!(status.unwrap().success());
}

/// A .lnk shortcut to `target`, given an icon of its own when `icon` is set, written by Windows as Explorer would.
pub fn create_shortcut(
    folder: &Path,
    relative_path: &str,
    target: &Path,
    icon: Option<(&Path, i32)>,
) -> PathBuf {
    let path = folder.join(relative_path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let text = |path: &Path| HSTRING::from(path.as_os_str());
    // SAFETY: every string is NUL-terminated and outlives its call; COM stays set up for the whole test run.
    unsafe {
        CoIncrementMTAUsage().unwrap();
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
        link.SetPath(&text(target)).unwrap();
        if let Some((icon_path, icon_index)) = icon {
            link.SetIconLocation(&text(icon_path), icon_index).unwrap();
        }
        let file = link.cast::<IPersistFile>().unwrap();
        file.Save(&text(&path), true).unwrap();
    }
    path
}
