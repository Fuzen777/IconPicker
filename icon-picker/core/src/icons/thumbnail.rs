//! Icons and pictures drawn for the UI and for built icons.

use std::fs;
use std::path::PathBuf;
use std::sync::LazyLock;

use image::RgbaImage;
use resvg::tiny_skia::{IntSize, Pixmap};

use super::exe_icons::extract_icon_file;
use super::ico_file::{IcoImage, decode_ico_image, read_ico_images};
use super::pictures::{center_in_square, encode_png, load_picture, scale_picture};
use super::source::{IconSource, IconSourceError, IconSourceKind};
use super::svg_file::SvgFile;
use super::svg_renderer::{SvgRendering, render_svg};
use crate::folders::FolderIconState;

/// The .ico of the icon Windows shows for folders without one of their own.
static STANDARD_FOLDER_ICON: LazyLock<Option<Vec<u8>>> = LazyLock::new(|| {
    let windows = PathBuf::from(std::env::var_os("SystemRoot")?);
    // The folder icon's resource number, the same in every version of Windows since Vista.
    extract_icon_file(&windows.join(r"System32\imageres.dll"), -3)
});

/// The icon fitted within `size` pixels, never enlarged, as a PNG. An SVG fills the square.
pub fn render_thumbnail(source: &IconSource, size: u32) -> Result<Vec<u8>, IconSourceError> {
    if source.kind == IconSourceKind::Vector {
        return draw_vector(source, size)?
            .encode_png()
            .map_err(|_| IconSourceError::UnreadableVector);
    }
    shrink_to_png(&load_image(source, None)?, size)
}

/// The icon a folder shows, as a thumbnail: its custom icon, or the standard folder icon when it has none or its icon is
/// broken.
pub fn render_folder_icon(state: &FolderIconState, size: u32) -> Result<Vec<u8>, IconSourceError> {
    let custom_icon = state
        .icon_path
        .as_ref()
        .filter(|_| !state.is_broken)
        .map(|path| IconSource {
            icon_index: state.icon_index,
            // Any other file is read as an .exe or .dll (including .icl icon libraries).
            ..IconSource::new(
                path.clone(),
                IconSourceKind::of_file(path).unwrap_or(IconSourceKind::Module),
            )
        })
        // Windows can't show a picture or an SVG as a folder's icon.
        .filter(|source| !source.kind.is_converted())
        .and_then(|source| render_thumbnail(&source, size).ok());
    match custom_icon {
        Some(thumbnail) => Ok(thumbnail),
        None => shrink_to_png(&standard_folder_image(None)?, size),
    }
}

/// The icon filling a square of `size` pixels, centered and keeping its proportions. A smaller one is enlarged, and an .ico
/// gives its own image of at least that size, so its hand-drawn small images are used for small sizes.
pub(crate) fn render_to_fill(source: &IconSource, size: u32) -> Result<Pixmap, IconSourceError> {
    if source.kind == IconSourceKind::Vector {
        return draw_vector(source, size);
    }
    fill_square(&load_image(source, Some(size))?, size)
}

/// Windows' own folder icon, filling a square of `size` pixels.
pub(crate) fn render_standard_folder(size: u32) -> Option<Pixmap> {
    fill_square(&standard_folder_image(Some(size)).ok()?, size).ok()
}

fn draw_vector(source: &IconSource, size: u32) -> Result<Pixmap, IconSourceError> {
    match SvgFile::load(&source.path).map(|svg| render_svg(&svg, size)) {
        Some(SvgRendering::Drawn(pixmap)) => Ok(pixmap),
        _ => Err(IconSourceError::UnreadableVector),
    }
}

fn load_image(source: &IconSource, wanted_size: Option<u32>) -> Result<RgbaImage, IconSourceError> {
    match source.kind {
        IconSourceKind::Image => load_picture(&source.path),
        IconSourceKind::IconFile => choose_image(&fs::read(&source.path)?, wanted_size),
        IconSourceKind::Module => {
            let icon = extract_icon_file(&source.path, source.icon_index);
            choose_image(&icon.ok_or(IconSourceError::NoIcon)?, wanted_size)
        }
        IconSourceKind::Vector => Err(IconSourceError::UnreadableImage),
    }
}

fn standard_folder_image(wanted_size: Option<u32>) -> Result<RgbaImage, IconSourceError> {
    let icon = STANDARD_FOLDER_ICON.as_ref();
    choose_image(icon.ok_or(IconSourceError::NoIcon)?, wanted_size)
}

/// An .ico file's smallest image of at least the wanted size, or else its largest, and of those of the same size the one with
/// the most colors.
fn choose_image(icon_file: &[u8], wanted_size: Option<u32>) -> Result<RgbaImage, IconSourceError> {
    let images = read_ico_images(icon_file).ok_or(IconSourceError::InvalidIconFile)?;
    let largest = images.iter().map(IcoImage::longest_side).max();
    let smallest_enough = wanted_size.and_then(|wanted| {
        let sizes = images.iter().map(IcoImage::longest_side);
        sizes.filter(|size| *size >= wanted).min()
    });
    let chosen_size = smallest_enough.or(largest);
    images
        .iter()
        .filter(|image| Some(image.longest_side()) == chosen_size)
        .max_by_key(|image| image.color_depth())
        .and_then(decode_ico_image)
        .ok_or(IconSourceError::InvalidIconFile)
}

fn shrink_to_png(picture: &RgbaImage, size: u32) -> Result<Vec<u8>, IconSourceError> {
    let scale = f64::from(size) / f64::from(picture.width().max(picture.height()));
    if scale < 1.0 {
        encode_png(&scale_picture(picture, scale))
    } else {
        encode_png(picture)
    }
}

fn fill_square(picture: &RgbaImage, size: u32) -> Result<Pixmap, IconSourceError> {
    let scale = f64::from(size) / f64::from(picture.width().max(picture.height()));
    let mut pixels = center_in_square(&scale_picture(picture, scale), size).into_raw();
    for pixel in pixels.as_chunks_mut::<4>().0 {
        let alpha = u16::from(pixel[3]);
        for color in &mut pixel[..3] {
            *color = ((u16::from(*color) * alpha + 127) / 255) as u8;
        }
    }
    IntSize::from_wh(size, size)
        .and_then(|size| Pixmap::from_vec(pixels, size))
        .ok_or(IconSourceError::UnreadableImage)
}
