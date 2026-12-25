//! The files a folder's icon can come from.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;
use ts_rs::TS;

use super::enlarger::enlarge_icon;
use super::exe_icons::extract_icon_file;
use super::ico_file::{read_ico_file_sizes, read_ico_image_sizes};
use super::pictures::{load_picture, picture_to_icon_file};
use super::svg_file::SvgFile;
use super::vector_icon::svg_to_icon_file;
use crate::search::split_file_name;

/// The sizes every converted icon holds, largest first.
pub const ICON_SIZES: [u32; 7] = [256, 128, 64, 48, 32, 24, 16];

/// The files an icon can come from, for the window that asks for one.
pub const SUPPORTED_EXTENSIONS: [&str; 12] = [
    "ico", "exe", "dll", "png", "jpg", "jpeg", "bmp", "gif", "tif", "tiff", "webp", "svg",
];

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
        let extension = split_file_name(path).1.to_ascii_lowercase();
        match extension.as_str() {
            "exe" | "dll" => Some(Self::Module),
            "ico" => Some(Self::IconFile),
            "svg" => Some(Self::Vector),
            "png" | "jpg" | "jpeg" | "bmp" | "gif" | "tif" | "tiff" | "webp" => Some(Self::Image),
            _ => None,
        }
    }

    /// A picture or an SVG, which has to be converted to an .ico, so it is always copied and never linked.
    pub fn is_converted(self) -> bool {
        matches!(self, Self::Image | Self::Vector)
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
    /// Kept among the app's data: made in the builder, or one of the recent icons. It is always copied, even into a folder
    /// that holds the app's data, so editing or deleting it never changes a folder.
    #[serde(default)]
    pub is_app_data: bool,
}

impl IconSource {
    /// The file's first icon.
    pub fn new(path: PathBuf, kind: IconSourceKind) -> Self {
        Self {
            path,
            kind,
            icon_index: 0,
            is_app_data: false,
        }
    }
}

/// Why a file can't give an icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum IconSourceProblem {
    NoIcon,
    InvalidIconFile,
    UnreadableImage,
    UnreadableVector,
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

impl IconSourceError {
    /// None when the file couldn't be opened, which says nothing about what it holds.
    pub fn problem(&self) -> Option<IconSourceProblem> {
        match self {
            Self::NoIcon => Some(IconSourceProblem::NoIcon),
            Self::InvalidIconFile => Some(IconSourceProblem::InvalidIconFile),
            Self::UnreadableImage => Some(IconSourceProblem::UnreadableImage),
            Self::UnreadableVector => Some(IconSourceProblem::UnreadableVector),
            Self::Io(_) => None,
        }
    }
}

/// The sizes inside an .exe, .dll or .ico source, or none when it has no such icon.
pub(crate) fn read_icon_sizes(source: &IconSource) -> Option<Vec<(u32, u32)>> {
    match source.kind {
        IconSourceKind::Module => {
            read_ico_image_sizes(&extract_icon_file(&source.path, source.icon_index)?)
        }
        IconSourceKind::IconFile => read_ico_file_sizes(&source.path),
        IconSourceKind::Image | IconSourceKind::Vector => None,
    }
}

/// The .ico file a copy of the icon gets: taken from an executable, converted from a picture or an SVG, and with larger
/// images added when its largest is under 256 px.
pub fn create_icon_file(source: &IconSource) -> Result<Vec<u8>, IconSourceError> {
    match source.kind {
        IconSourceKind::Module => {
            let icon = extract_icon_file(&source.path, source.icon_index);
            icon.map(enlarge_icon).ok_or(IconSourceError::NoIcon)
        }
        IconSourceKind::IconFile => {
            let file = fs::read(&source.path)?;
            read_ico_image_sizes(&file)
                .map(|_| enlarge_icon(file))
                .ok_or(IconSourceError::InvalidIconFile)
        }
        IconSourceKind::Vector => {
            let svg = SvgFile::load(&source.path).ok_or(IconSourceError::UnreadableVector)?;
            svg_to_icon_file(&svg)
        }
        IconSourceKind::Image => picture_to_icon_file(&load_picture(&source.path)?),
    }
}
