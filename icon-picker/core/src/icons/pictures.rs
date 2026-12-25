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
    if width <= picture.width() && height <= picture.height() {
        return shrink_picture(picture, width, height);
    }
    // Colors are weighted by their opacity: otherwise the color hidden in transparent pixels, usually black, darkens the
    // edges.
    let weighted = ImageBuffer::from_fn(picture.width(), picture.height(), |x, y| {
        let [red, green, blue, alpha] = picture.get_pixel(x, y).0.map(u16::from);
        // Halved, which leaves room for the smooth enlarging to overshoot: cut off, a color and its opacity would no longer
        // match.
        Rgba([red, green, blue, 255].map(|value| value * alpha / 2))
    });
    let weighted = imageops::resize(&weighted, width, height, FilterType::CatmullRom);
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

/// Gives each pixel the average of the exact area it covers, parts of source pixels included, so an icon shrunk only slightly
/// stays even.
fn shrink_picture(picture: &RgbaImage, width: u32, height: u32) -> RgbaImage {
    let columns = covered_spans(picture.width(), width);
    let rows = covered_spans(picture.height(), height);
    let mut shrunk = RgbaImage::new(width, height);
    let source_row_length = picture.width() as usize * 4;
    let mut source_rows = picture.chunks_exact(source_row_length);
    // Neighboring rows share at most one source row, the last one read.
    let mut last_row = (usize::MAX, vec![[0.0; 4]; width as usize]);
    for (row, pixels) in rows.iter().zip(shrunk.chunks_exact_mut(width as usize * 4)) {
        let mut sums = vec![[0.0_f32; 4]; width as usize];
        for (y, weight) in (row.first..).zip(&row.weights) {
            if last_row.0 != y
                && let Some(source_row) = source_rows.next()
            {
                last_row = (y, shrink_row(source_row, &columns));
            }
            for (sum, value) in sums.iter_mut().zip(&last_row.1) {
                *sum = std::array::from_fn(|channel| sum[channel] + value[channel] * weight);
            }
        }
        for ([red, green, blue, alpha], pixel) in sums.iter().zip(pixels.as_chunks_mut().0) {
            if *alpha > 0.0 {
                *pixel = [red / alpha, green / alpha, blue / alpha, *alpha]
                    .map(|value| value.round() as u8);
            }
        }
    }
    shrunk
}

/// The averages along one row: each color weighted by its opacity, then the opacity.
fn shrink_row(source_row: &[u8], columns: &[CoveredSpan]) -> Vec<[f32; 4]> {
    let source = source_row.as_chunks::<4>().0;
    let average = |span: &CoveredSpan| {
        let mut sum = [0.0; 4];
        for (pixel, weight) in source[span.first..].iter().zip(&span.weights) {
            let [red, green, blue, alpha] = pixel.map(f32::from);
            let weight = alpha * weight;
            sum[0] += red * weight;
            sum[1] += green * weight;
            sum[2] += blue * weight;
            sum[3] += weight;
        }
        sum
    };
    columns.iter().map(average).collect()
}

/// The source pixels one shrunk pixel covers along one axis, and the share of it each fills.
struct CoveredSpan {
    first: usize,
    weights: Vec<f32>,
}

fn covered_spans(source_length: u32, length: u32) -> Vec<CoveredSpan> {
    // In steps of 1 / `length` of a source pixel, everything is whole.
    let (source_length, length) = (u64::from(source_length), u64::from(length));
    (0..length)
        .map(|index| {
            let (start, end) = (index * source_length, (index + 1) * source_length);
            let covered = start / length..end.div_ceil(length);
            CoveredSpan {
                first: covered.start as usize,
                weights: covered
                    .map(|pixel| {
                        let share = end.min((pixel + 1) * length) - start.max(pixel * length);
                        share as f32 / source_length as f32
                    })
                    .collect(),
            }
        })
        .collect()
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
    fn shrunk_pixels_average_the_exact_area_they_cover() {
        // Three columns into two: each covers one and a half.
        let columns = [[90, 0, 0, 255], [0, 90, 0, 255], [0, 0, 90, 255]];
        let picture = RgbaImage::from_fn(3, 3, |x, _| Rgba(columns[x as usize]));

        let shrunk = scale_picture(&picture, 2.0 / 3.0);

        let expected = [Rgba([60, 30, 0, 255]), Rgba([0, 30, 60, 255])];
        assert_eq!(shrunk.dimensions(), (2, 2));
        for (x, _, pixel) in shrunk.enumerate_pixels() {
            assert_eq!(*pixel, expected[x as usize]);
        }
    }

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
