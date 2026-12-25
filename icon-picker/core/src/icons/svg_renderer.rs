//! Draws SVGs with resvg.

use std::sync::{Arc, LazyLock};

use resvg::tiny_skia::{IntSize, Pixmap, Transform};
use resvg::usvg::{FontdbResolver, ImageHrefResolver, ImageKind, Options, Resolvers, Tree};

use super::svg_file::SvgFile;

/// A pixel at or above this alpha counts as visible.
const VISIBLE_ALPHA: u8 = 8;

/// Only fairly opaque pixels are compared for color: anti-aliased edges carry rounding errors once unpremultiplied.
const COMPARED_ALPHA: u8 = 64;

const COLOR_TOLERANCE: u8 = 24;
const ANALYSIS_SIZE: u32 = 64;

/// The installed fonts, listed once, when an SVG first holds text.
static SYSTEM_FONTS: LazyLock<FontdbResolver> = LazyLock::new(FontdbResolver::system);

/// A drawn SVG.
#[derive(Debug, Clone)]
pub enum SvgRendering {
    /// Something visible was drawn.
    Drawn(Pixmap),
    /// The SVG drew nothing visible: a sprite sheet, an SVG font, a template waiting for a color.
    Empty,
    /// The renderer couldn't read the SVG.
    Unreadable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SvgColors {
    /// Everything visible has one color, or nothing is visible yet: recoloring can't lose detail.
    Single,
    /// Several colors, kept as they are.
    Several,
    Unreadable,
}

/// The SVG fitted into a square of `size` pixels and centered, with transparent padding when it isn't square.
pub fn render_svg(svg: &SvgFile, size: u32) -> SvgRendering {
    let resolvers = Resolvers {
        image_href: ImageHrefResolver {
            resolve_data: Box::new(|_, data, _, _| embedded_picture(data)),
            // By default, a path here is opened.
            resolve_string: Box::new(|_, _, _| None),
        },
        font: &*SYSTEM_FONTS,
    };
    let Ok(tree) = Tree::from_str(&svg.to_xml(), &Options::default(), &resolvers) else {
        return SvgRendering::Unreadable;
    };
    let Some(mut pixmap) = Pixmap::new(size, size) else {
        return SvgRendering::Unreadable;
    };
    let (width, height) = (tree.size().width(), tree.size().height());
    let side = size as f32;
    let scale = (side / width).min(side / height);
    let left = (side - width * scale) / 2.0;
    let top = (side - height * scale) / 2.0;
    let transform = Transform::from_row(scale, 0.0, 0.0, scale, left, top);
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    // Content outside the viewBox would otherwise show in the padding.
    clear_padding(&mut pixmap, left.round() as usize, top.round() as usize);
    if pixmap
        .pixels()
        .iter()
        .any(|pixel| pixel.alpha() >= VISIBLE_ALPHA)
    {
        SvgRendering::Drawn(pixmap)
    } else {
        SvgRendering::Empty
    }
}

/// Whether the SVG draws anything visible.
pub fn has_visible_pixels(svg: &SvgFile) -> bool {
    matches!(render_svg(svg, ANALYSIS_SIZE), SvgRendering::Drawn(_))
}

/// Whether the SVG is drawn in one color, so recoloring it loses nothing. Two-tone icons count as several, and so do masked
/// ones, whose cut-outs recoloring would fill in.
pub fn analyze_colors(svg: &SvgFile) -> SvgColors {
    if svg.has_mask() {
        return SvgColors::Several;
    }
    let pixmap = match render_svg(svg, ANALYSIS_SIZE) {
        SvgRendering::Drawn(pixmap) => pixmap,
        SvgRendering::Empty => return SvgColors::Single,
        SvgRendering::Unreadable => return SvgColors::Unreadable,
    };
    // The most opaque pixel gives the reference color; every other fairly opaque pixel has to match it.
    let Some(reference) = pixmap.pixels().iter().max_by_key(|pixel| pixel.alpha()) else {
        return SvgColors::Single;
    };
    let reference = reference.demultiply();
    let is_single = pixmap
        .pixels()
        .iter()
        .filter(|pixel| pixel.alpha() >= COMPARED_ALPHA)
        .map(|pixel| pixel.demultiply())
        .all(|color| {
            color.red().abs_diff(reference.red()) <= COLOR_TOLERANCE
                && color.green().abs_diff(reference.green()) <= COLOR_TOLERANCE
                && color.blue().abs_diff(reference.blue()) <= COLOR_TOLERANCE
        });
    if is_single {
        SvgColors::Single
    } else {
        SvgColors::Several
    }
}

/// A picture embedded in the SVG as `data:`. An SVG inside the SVG is left out: it wouldn't have gone through `SvgFile`.
fn embedded_picture(data: Arc<Vec<u8>>) -> Option<ImageKind> {
    match image::guess_format(&data).ok()? {
        image::ImageFormat::Png => Some(ImageKind::PNG(data)),
        image::ImageFormat::Jpeg => Some(ImageKind::JPEG(data)),
        image::ImageFormat::Gif => Some(ImageKind::GIF(data)),
        image::ImageFormat::WebP => Some(ImageKind::WEBP(data)),
        _ => None,
    }
}

fn clear_padding(pixmap: &mut Pixmap, left: usize, top: usize) {
    if left == 0 && top == 0 {
        return;
    }
    let size = IntSize::from_wh(pixmap.width(), pixmap.height()).expect("the pixmap isn't empty");
    let (width, height) = (size.width() as usize, size.height() as usize);
    for (index, pixel) in pixmap
        .data_mut()
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .enumerate()
    {
        let (x, y) = (index % width, index / width);
        if x < left || x >= width - left || y < top || y >= height - top {
            pixel.fill(0);
        }
    }
}
