//! Turns an SVG into a multi-size .ico file, drawing every size from the vector so small sizes stay sharp.

use super::ico_file::{IcoImage, build_ico};
use super::source::{ICON_SIZES, IconSourceError};
use super::svg_file::SvgFile;
use super::svg_renderer::{SvgRendering, render_svg};

pub fn svg_to_icon_file(svg: &SvgFile) -> Result<Vec<u8>, IconSourceError> {
    let mut images = Vec::with_capacity(ICON_SIZES.len());
    for size in ICON_SIZES {
        let pixmap = match render_svg(svg, size) {
            SvgRendering::Drawn(pixmap) => pixmap,
            // Thin lines can vanish at the smallest sizes; only the largest has to show something.
            SvgRendering::Empty if !images.is_empty() => resvg::tiny_skia::Pixmap::new(size, size)
                .ok_or(IconSourceError::UnreadableVector)?,
            SvgRendering::Empty | SvgRendering::Unreadable => {
                return Err(IconSourceError::UnreadableVector);
            }
        };
        let png = pixmap
            .encode_png()
            .map_err(|_| IconSourceError::UnreadableVector)?;
        images.push(IcoImage::from_png(size, png));
    }
    Ok(build_ico(&images))
}
