//! The files a folder's icon can come from.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use image::imageops::{self, FilterType};
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, RgbaImage};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use ts_rs::TS;

use super::exe_icons::extract_icon_file;
use super::ico_file::{IcoImage, build_ico, read_ico_image_sizes};
use super::svg_file::SvgFile;
use super::vector_icon::svg_to_icon_file;

/// The sizes every converted icon holds, largest first.
pub const ICON_SIZES: [u32; 7] = [256, 128, 64, 48, 32, 24, 16];

const MAXIMUM_PIXEL_COUNT: u64 = 64_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum IconSourceKind {
    /// An icon inside an .exe or .dll file.
    Module,
    /// An .ico file.
    IconFile,
    /// A picture (PNG, JPG…), converted to an .ico when used.
    Image,
    /// An SVG, drawn at every size of an .ico when used.
    Vector,
}

impl IconSourceKind {
    /// The kind of icon source a file is, from its extension, or none when it can't be one.
    pub fn of_file(path: &Path) -> Option<Self> {
        let extension = path.extension()?.to_str()?.to_ascii_lowercase();
        match extension.as_str() {
            "exe" | "dll" => Some(Self::Module),
            "ico" => Some(Self::IconFile),
            "svg" => Some(Self::Vector),
            "png" | "jpg" | "jpeg" | "bmp" | "gif" | "webp" => Some(Self::Image),
            _ => None,
        }
    }
}

/// A file, and the icon inside it, that can become a folder's icon.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct IconSource {
    pub path: PathBuf,
    pub kind: IconSourceKind,
    /// For an .exe or .dll, which of its icons; 0 otherwise.
    pub icon_index: i32,
}

#[derive(Debug, Error)]
pub enum IconSourceError {
    #[error("the file has no readable icon at that index")]
    NoIcon,
    #[error("the file isn't a valid .ico file")]
    InvalidIconFile,
    #[error("the picture can't be read, or is larger than 64 megapixels")]
    UnreadableImage,
    #[error("the SVG can't be read, or draws nothing")]
    UnreadableVector,
    #[error(transparent)]
    Io(#[from] io::Error),
}

/// The .ico file a copy of the icon gets.
pub fn create_icon_file(source: &IconSource) -> Result<Vec<u8>, IconSourceError> {
    match source.kind {
        IconSourceKind::Module => {
            extract_icon_file(&source.path, source.icon_index).ok_or(IconSourceError::NoIcon)
        }
        IconSourceKind::IconFile => {
            let file = fs::read(&source.path)?;
            read_ico_image_sizes(&file)
                .map(|_| file)
                .ok_or(IconSourceError::InvalidIconFile)
        }
        IconSourceKind::Vector => {
            let svg = SvgFile::load(&source.path).ok_or(IconSourceError::UnreadableVector)?;
            svg_to_icon_file(&svg)
        }
        IconSourceKind::Image => image_to_icon_file(&source.path),
    }
}

/// The picture fitted into a square with transparent padding, never cropped, at every size of `ICON_SIZES`.
fn image_to_icon_file(path: &Path) -> Result<Vec<u8>, IconSourceError> {
    let picture = load_picture(path)?;
    let images = ICON_SIZES
        .into_iter()
        .map(|size| {
            let scale = f64::from(size) / f64::from(picture.width().max(picture.height()));
            let scaled = scale_picture(&picture, scale);
            let mut square = RgbaImage::new(size, size);
            let left = i64::from((size - scaled.width()) / 2);
            let top = i64::from((size - scaled.height()) / 2);
            imageops::replace(&mut square, &scaled, left, top);
            Ok(IcoImage::from_png(size, encode_png(&square)?))
        })
        .collect::<Result<Vec<_>, IconSourceError>>()?;
    Ok(build_ico(&images))
}

/// A picture turned as its EXIF orientation says.
pub(super) fn load_picture(path: &Path) -> Result<RgbaImage, IconSourceError> {
    let unreadable = |_| IconSourceError::UnreadableImage;
    let mut decoder = ImageReader::open(path)?
        .with_guessed_format()?
        .into_decoder()
        .map_err(unreadable)?;
    let (width, height) = decoder.dimensions();
    if u64::from(width) * u64::from(height) > MAXIMUM_PIXEL_COUNT || width == 0 || height == 0 {
        return Err(IconSourceError::UnreadableImage);
    }
    let orientation = decoder.orientation().map_err(unreadable)?;
    let mut picture = DynamicImage::from_decoder(decoder).map_err(unreadable)?;
    picture.apply_orientation(orientation);
    Ok(picture.into_rgba8())
}

pub(super) fn scale_picture(picture: &RgbaImage, scale: f64) -> RgbaImage {
    let scaled = |length: u32| ((f64::from(length) * scale).round() as u32).max(1);
    let (width, height) = (scaled(picture.width()), scaled(picture.height()));
    if scale < 1.0 {
        // Averages every source pixel, as fast as it gets for shrinking.
        imageops::thumbnail(picture, width, height)
    } else {
        imageops::resize(picture, width, height, FilterType::CatmullRom)
    }
}

pub(super) fn encode_png(picture: &RgbaImage) -> Result<Vec<u8>, IconSourceError> {
    let mut png = io::Cursor::new(Vec::new());
    picture
        .write_to(&mut png, ImageFormat::Png)
        .map_err(|_| IconSourceError::UnreadableImage)?;
    Ok(png.into_inner())
}
