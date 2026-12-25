//! Icons and pictures as PNGs the UI can show.

use std::fs;

use image::RgbaImage;

use super::exe_icons::extract_icon_file;
use super::ico_file::{decode_ico_image, read_ico_images};
use super::pictures::{encode_png, load_picture, scale_picture};
use super::source::{IconSource, IconSourceError, IconSourceKind};
use super::svg_file::SvgFile;
use super::svg_renderer::{SvgRendering, render_svg};

/// The icon fitted within `size` pixels, never enlarged, as a PNG. An SVG fills the square.
pub fn render_thumbnail(source: &IconSource, size: u32) -> Result<Vec<u8>, IconSourceError> {
    let picture = match source.kind {
        IconSourceKind::Vector => {
            let svg = SvgFile::load(&source.path).ok_or(IconSourceError::UnreadableVector)?;
            return match render_svg(&svg, size) {
                SvgRendering::Drawn(pixmap) => pixmap
                    .encode_png()
                    .map_err(|_| IconSourceError::UnreadableVector),
                SvgRendering::Empty | SvgRendering::Unreadable => {
                    Err(IconSourceError::UnreadableVector)
                }
            };
        }
        IconSourceKind::Image => load_picture(&source.path)?,
        IconSourceKind::IconFile => largest_image(&fs::read(&source.path)?)?,
        IconSourceKind::Module => largest_image(
            &extract_icon_file(&source.path, source.icon_index).ok_or(IconSourceError::NoIcon)?,
        )?,
    };
    let scale = f64::from(size) / f64::from(picture.width().max(picture.height()));
    if scale < 1.0 {
        encode_png(&scale_picture(&picture, scale))
    } else {
        encode_png(&picture)
    }
}

/// The largest image of an .ico file, and of those the one with the most colors.
fn largest_image(icon_file: &[u8]) -> Result<RgbaImage, IconSourceError> {
    read_ico_images(icon_file)
        .and_then(|images| {
            let largest = images
                .iter()
                .max_by_key(|image| (image.longest_side(), image.color_depth()))?;
            decode_ico_image(largest)
        })
        .ok_or(IconSourceError::InvalidIconFile)
}
