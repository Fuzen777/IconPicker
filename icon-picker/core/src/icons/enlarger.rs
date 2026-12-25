//! Gives an icon whose largest image is under 256 px larger images, up to 256 px. Explorer never enlarges a folder icon: in
//! its larger views, a 32 or 48 px icon sits small in the middle of the space. Pixel art is enlarged by whole multiples with
//! hard edges, so it stays crisp; anything else is enlarged smoothly.

use std::cmp::Reverse;
use std::collections::HashSet;

use image::RgbaImage;
use image::imageops;

use super::ico_file::{IcoImage, build_ico, decode_ico_image, read_ico_images};
use super::pictures::{center_in_square, encode_png, scale_picture};
use super::source::ICON_SIZES;

/// The size Explorer's largest views draw a folder icon at.
pub(crate) const FULL_SIZE: u32 = 256;

/// Above this, an icon is never taken for pixel art: hand-placed pixels are a small-icon craft.
const PIXEL_ART_MAXIMUM_SIZE: u32 = 64;

/// Pixel art's edges are hard: at most one visible pixel in this many is partly transparent.
const PIXEL_ART_SOFT_EDGE_RATIO: usize = 10;

/// Pixel art uses a small palette, where a smoothly drawn icon blends hundreds of colors.
const PIXEL_ART_MAXIMUM_COLORS: usize = 96;

/// The .ico file with an image added at every size of `ICON_SIZES` above its largest, or as it is when it already has a
/// 256 px image or can't be read.
pub(super) fn enlarge_icon(icon_file: Vec<u8>) -> Vec<u8> {
    add_larger_images(&icon_file).unwrap_or(icon_file)
}

fn add_larger_images(icon_file: &[u8]) -> Option<Vec<u8>> {
    let images = read_ico_images(icon_file)?;
    let largest_size = images.iter().map(IcoImage::longest_side).max()?;
    if largest_size >= FULL_SIZE {
        return None;
    }
    // Icons often hold the same size in 16 or 256 colors too: enlarging starts from the richest one.
    let richest = images
        .iter()
        .filter(|image| image.longest_side() == largest_size)
        .min_by_key(|image| Reverse((image.color_depth(), image.data.len())))?;
    let picture = decode_ico_image(richest)?;
    let square = center_in_square(&fit(&picture, largest_size), largest_size);
    let is_pixel_art = is_pixel_art(&square);
    let mut all_images = Vec::with_capacity(ICON_SIZES.len() + images.len());
    // Largest first, as converted icons are.
    for size in ICON_SIZES.into_iter().filter(|size| *size > largest_size) {
        let enlarged = if is_pixel_art {
            enlarge_by_whole_multiple(&square, size)
        } else {
            fit(&picture, size)
        };
        let png = encode_png(&center_in_square(&enlarged, size)).ok()?;
        all_images.push(IcoImage::from_png(size, png));
    }
    all_images.extend(images);
    Some(build_ico(&all_images))
}

/// The picture with its longest side at `size`.
fn fit(picture: &RgbaImage, size: u32) -> RgbaImage {
    let longest = picture.width().max(picture.height());
    scale_picture(picture, f64::from(size) / f64::from(longest))
}

/// Whether a square picture looks like pixel art: small, with hard edges and a small palette.
fn is_pixel_art(picture: &RgbaImage) -> bool {
    if picture.width() > PIXEL_ART_MAXIMUM_SIZE {
        return false;
    }
    let visible: Vec<_> = picture.pixels().filter(|pixel| pixel.0[3] > 0).collect();
    let solid = || visible.iter().filter(|pixel| pixel.0[3] == u8::MAX);
    let colors: HashSet<_> = solid().collect();
    let soft_edge_count = visible.len() - solid().count();
    !visible.is_empty()
        && soft_edge_count * PIXEL_ART_SOFT_EDGE_RATIO <= visible.len()
        && colors.len() <= PIXEL_ART_MAXIMUM_COLORS
}

/// Each pixel becomes a block of whole pixels, as large as fits in the target size.
fn enlarge_by_whole_multiple(picture: &RgbaImage, size: u32) -> RgbaImage {
    let side = picture.width();
    let enlarged_side = side * (size / side).max(1);
    let nearest = imageops::FilterType::Nearest;
    imageops::resize(picture, enlarged_side, enlarged_side, nearest)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    fn icon_of(picture: &RgbaImage) -> Vec<u8> {
        let png = encode_png(picture).unwrap();
        build_ico(&[IcoImage::from_png(picture.width(), png)])
    }

    /// The size of every image, and the first one drawn.
    fn read(icon_file: &[u8]) -> (Vec<u32>, RgbaImage) {
        let images = read_ico_images(icon_file).unwrap();
        let sizes = images.iter().map(IcoImage::longest_side).collect();
        (sizes, decode_ico_image(&images[0]).unwrap())
    }

    #[test]
    fn pixel_art_gets_crisp_images() {
        // Two colors and hard edges: each pixel becomes a 16 × 16 block of exactly its color.
        let (red, blue) = (Rgba([255, 0, 0, 255]), Rgba([0, 0, 255, 255]));
        let art = RgbaImage::from_fn(16, 16, |x, y| if (x + y) % 2 == 0 { red } else { blue });

        let (sizes, full) = read(&enlarge_icon(icon_of(&art)));

        assert!(is_pixel_art(&art));
        assert_eq!(sizes, [256, 128, 64, 48, 32, 24, 16]);
        assert_eq!([0, 15, 16].map(|x| *full.get_pixel(x, 0)), [red, red, blue]);
        assert_eq!(full.pixels().collect::<HashSet<_>>().len(), 2);
    }

    #[test]
    fn pixel_art_that_doesnt_divide_evenly_is_centered() {
        let art = RgbaImage::from_pixel(48, 48, Rgba([1, 2, 3, 255]));

        let (sizes, full) = read(&enlarge_icon(icon_of(&art)));

        // 5 × 48 = 240, so 8 px stay clear on each side.
        assert_eq!(sizes, [256, 128, 64, 48]);
        assert_eq!(
            [7, 8, 247, 248].map(|x| full.get_pixel(x, 128).0[3]),
            [0, 255, 255, 0]
        );
    }

    #[test]
    fn smooth_icon_gets_smooth_images() {
        let gradient = RgbaImage::from_fn(48, 48, |x, y| Rgba([0, y as u8 * 5, x as u8 * 5, 255]));

        let (sizes, full) = read(&enlarge_icon(icon_of(&gradient)));

        assert!(!is_pixel_art(&gradient));
        assert_eq!(sizes, [256, 128, 64, 48]);
        // Filled edge to edge, with far more shades than the source's own.
        assert_eq!(full.get_pixel(0, 0).0[3], 255);
        assert!(full.pixels().collect::<HashSet<_>>().len() > 48 * 48);
    }

    #[test]
    fn full_size_and_unreadable_icons_are_left_as_they_are() {
        let icon = icon_of(&RgbaImage::from_pixel(256, 256, Rgba([9, 9, 9, 255])));
        assert_eq!(enlarge_icon(icon.clone()), icon);
        assert_eq!(enlarge_icon(b"not an icon".to_vec()), b"not an icon");
    }
}
