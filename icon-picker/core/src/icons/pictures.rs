//! Reading, scaling and saving pictures.

use std::io::Cursor;
use std::path::Path;

use image::imageops::{self, FilterType};
use image::{DynamicImage, ImageBuffer, ImageDecoder, ImageFormat, ImageReader, Rgba, RgbaImage};

use super::ico_file::{IcoImage, build_ico};
use super::source::{ICON_SIZES, IconSourceError};

const MAXIMUM_PIXEL_COUNT: u64 = 64_000_000;

/// The picture's size as displayed, after its EXIF orientation, or none when it can't be read. Its pixels aren't decoded.
pub(crate) fn read_picture_size(path: &Path) -> Option<(u32, u32)> {
    let mut decoder = open_picture(path).ok()?;
    let (width, height) = decoder.dimensions();
    let is_turned = decoder.orientation().is_ok_and(|orientation| {
        use image::metadata::Orientation::{Rotate90, Rotate90FlipH, Rotate270, Rotate270FlipH};
        matches!(
            orientation,
            Rotate90 | Rotate270 | Rotate90FlipH | Rotate270FlipH
        )
    });
    Some(if is_turned {
        (height, width)
    } else {
        (width, height)
    })
}

/// A picture turned as its EXIF orientation says.
pub(super) fn load_picture(path: &Path) -> Result<RgbaImage, IconSourceError> {
    let unreadable = |_| IconSourceError::UnreadableImage;
    let mut decoder = open_picture(path)?;
    let (width, height) = decoder.dimensions();
    if u64::from(width) * u64::from(height) > MAXIMUM_PIXEL_COUNT || width == 0 || height == 0 {
        return Err(IconSourceError::UnreadableImage);
    }
    let orientation = decoder.orientation().map_err(unreadable)?;
    let mut picture = DynamicImage::from_decoder(decoder).map_err(unreadable)?;
    picture.apply_orientation(orientation);
    Ok(picture.into_rgba8())
}

/// By content rather than extension, as Windows does.
fn open_picture(path: &Path) -> Result<impl ImageDecoder + use<>, IconSourceError> {
    ImageReader::open(path)?
        .with_guessed_format()?
        .into_decoder()
        .map_err(|_| IconSourceError::UnreadableImage)
}

/// The picture fitted into a square with transparent padding, never cropped, at every size of `ICON_SIZES`.
pub(super) fn picture_to_icon_file(picture: &RgbaImage) -> Result<Vec<u8>, IconSourceError> {
    let longest = f64::from(picture.width().max(picture.height()));
    let images = ICON_SIZES
        .into_iter()
        .map(|size| {
            let scaled = scale_picture(picture, f64::from(size) / longest);
            let png = encode_png(&center_in_square(&scaled, size))?;
            Ok(IcoImage::from_png(size, png))
        })
        .collect::<Result<Vec<_>, IconSourceError>>()?;
    Ok(build_ico(&images))
}

/// A picture no larger than the square, with transparent padding around it.
pub(super) fn center_in_square(picture: &RgbaImage, size: u32) -> RgbaImage {
    let mut square = RgbaImage::new(size, size);
    let left = i64::from(size.saturating_sub(picture.width()) / 2);
    let top = i64::from(size.saturating_sub(picture.height()) / 2);
    imageops::replace(&mut square, picture, left, top);
    square
}

pub(super) fn scale_picture(picture: &RgbaImage, scale: f64) -> RgbaImage {
    let scaled = |length: u32| ((f64::from(length) * scale).round_ties_even() as u32).max(1);
    let (width, height) = (scaled(picture.width()), scaled(picture.height()));
    if (width, height) == picture.dimensions() {
        return picture.clone();
    }
    // Averages every source pixel, as fast as it gets for shrinking.
    let is_shrinking = width <= picture.width() && height <= picture.height();
    if picture.pixels().all(|pixel| pixel.0[3] == u8::MAX) {
        return if is_shrinking {
            imageops::thumbnail(picture, width, height)
        } else {
            imageops::resize(picture, width, height, FilterType::CatmullRom)
        };
    }
    // Colors are weighted by their opacity: otherwise the color hidden in transparent pixels, usually black, darkens the
    // edges.
    let weighted = ImageBuffer::from_fn(picture.width(), picture.height(), |x, y| {
        let [red, green, blue, alpha] = picture.get_pixel(x, y).0.map(u16::from);
        // Halved, which leaves room for the smooth enlarging to overshoot: cut off, a color and its opacity would no longer
        // match.
        Rgba([red, green, blue, 255].map(|value| value * alpha / 2))
    });
    let weighted = DynamicImage::ImageRgba16(weighted);
    let weighted = if is_shrinking {
        weighted.thumbnail_exact(width, height)
    } else {
        weighted.resize_exact(width, height, FilterType::CatmullRom)
    };
    let weighted = weighted.into_rgba16();
    RgbaImage::from_fn(width, height, |x, y| {
        let [red, green, blue, alpha] = weighted.get_pixel(x, y).0.map(u32::from);
        let opacity = divide_rounded(alpha * 2, 255);
        if opacity == 0 {
            return Rgba([0; 4]);
        }
        let color = |weighted: u32| divide_rounded(weighted * 255, alpha);
        Rgba([color(red), color(green), color(blue), opacity])
    })
}

fn divide_rounded(value: u32, divisor: u32) -> u8 {
    u8::try_from((value + divisor / 2) / divisor).unwrap_or(u8::MAX)
}

pub(super) fn encode_png(picture: &RgbaImage) -> Result<Vec<u8>, IconSourceError> {
    let mut png = Cursor::new(Vec::new());
    picture
        .write_to(&mut png, ImageFormat::Png)
        .map_err(|_| IconSourceError::UnreadableImage)?;
    Ok(png.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transparent_pixels_dont_darken_the_edges() {
        let half = RgbaImage::from_fn(64, 64, |x, _| {
            if x % 3 == 0 {
                Rgba([0; 4])
            } else {
                Rgba([250, 200, 100, 255])
            }
        });
        for scale in [0.4, 2.5] {
            let scaled = scale_picture(&half, scale);
            for pixel in scaled.pixels().filter(|pixel| pixel.0[3] > 8) {
                let [red, green, blue, _] = pixel.0;
                assert!(
                    red >= 245 && green >= 195 && blue >= 95,
                    "{pixel:?} at {scale}"
                );
            }
        }
    }
}
