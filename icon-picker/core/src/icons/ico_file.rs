//! The .ico file format.

use std::fs::File;
use std::io::{Cursor, Read};
use std::path::Path;

use image::{ImageFormat, RgbaImage};

const FILE_HEADER_SIZE: usize = 6;
const ENTRY_SIZE: usize = 16;
const PNG_START: &[u8] = b"\x89PNG";

/// One image inside an .ico file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IcoImage {
    /// The 8 header bytes .ico files share with icon resources: width, height, color count, reserved, planes, bit count.
    pub entry_header: [u8; 8],
    /// The image itself, PNG or bitmap.
    pub data: Vec<u8>,
}

impl IcoImage {
    /// A 32-bit PNG image of the given size (256 px at most, which the format writes as 0).
    pub fn from_png(size: u32, png: Vec<u8>) -> Self {
        let dimension = u8::try_from(size).unwrap_or(0);
        Self {
            entry_header: [dimension, dimension, 0, 0, 1, 0, 32, 0],
            data: png,
        }
    }

    pub fn size(&self) -> (u32, u32) {
        (
            read_dimension(self.entry_header[0]),
            read_dimension(self.entry_header[1]),
        )
    }

    pub(super) fn longest_side(&self) -> u32 {
        let (width, height) = self.size();
        width.max(height)
    }

    /// Bits per pixel. PNG images, and entries that leave it unset, count as full color.
    pub(super) fn color_depth(&self) -> u8 {
        let bits = self.entry_header[6];
        if self.data.starts_with(PNG_START) || bits == 0 {
            32
        } else {
            bits
        }
    }
}

fn read_dimension(byte: u8) -> u32 {
    if byte == 0 { 256 } else { u32::from(byte) }
}

/// An .ico file holding the given images, in order.
pub fn build_ico(images: &[IcoImage]) -> Vec<u8> {
    let mut file = Vec::new();
    file.extend([0, 0, 1, 0]);
    file.extend((images.len() as u16).to_le_bytes());
    let mut offset = FILE_HEADER_SIZE + images.len() * ENTRY_SIZE;
    for image in images {
        file.extend(image.entry_header);
        file.extend((image.data.len() as u32).to_le_bytes());
        file.extend((offset as u32).to_le_bytes());
        offset += image.data.len();
    }
    for image in images {
        file.extend(&image.data);
    }
    file
}

/// The sizes an .ico file lists in its header, or none when it isn't a valid .ico file.
pub fn read_ico_image_sizes(file: &[u8]) -> Option<Vec<(u32, u32)>> {
    Some(
        read_entries(file)?
            .map(|entry| (read_dimension(entry[0]), read_dimension(entry[1])))
            .collect(),
    )
}

/// The sizes an .ico file on disk lists, reading only its header.
pub(super) fn read_ico_file_sizes(path: &Path) -> Option<Vec<(u32, u32)>> {
    let mut file = File::open(path).ok()?;
    let mut header = vec![0; FILE_HEADER_SIZE];
    file.read_exact(&mut header).ok()?;
    let count = usize::from(u16::from_le_bytes([header[4], header[5]]));
    header.resize(FILE_HEADER_SIZE + count * ENTRY_SIZE, 0);
    file.read_exact(&mut header[FILE_HEADER_SIZE..]).ok()?;
    read_ico_image_sizes(&header)
}

/// One image of an .ico file, drawn.
pub(super) fn decode_ico_image(image: &IcoImage) -> Option<RgbaImage> {
    if image.data.starts_with(PNG_START) {
        let picture = image::load_from_memory_with_format(&image.data, ImageFormat::Png);
        return Some(picture.ok()?.into_rgba8());
    }
    let icon = ico::IconDir::read(Cursor::new(build_ico(std::slice::from_ref(image)))).ok()?;
    let picture = icon.entries().first()?.decode().ok()?;
    RgbaImage::from_raw(picture.width(), picture.height(), picture.into_rgba_data())
}

/// The images an .ico file holds, in order, or none when it isn't a valid .ico file.
pub fn read_ico_images(file: &[u8]) -> Option<Vec<IcoImage>> {
    read_entries(file)?
        .map(|entry| {
            let number = |at: usize| {
                usize::try_from(u32::from_le_bytes(entry[at..at + 4].try_into().ok()?)).ok()
            };
            let (size, offset) = (number(8)?, number(12)?);
            let data = file.get(offset..offset.checked_add(size)?)?;
            (!data.is_empty()).then(|| IcoImage {
                entry_header: entry[..8].try_into().expect("an entry has 16 bytes"),
                data: data.to_vec(),
            })
        })
        .collect()
}

fn read_entries(file: &[u8]) -> Option<impl Iterator<Item = &[u8; ENTRY_SIZE]>> {
    let [0, 0, 1, 0, low, high, entries @ ..] = file else {
        return None;
    };
    let count = usize::from(u16::from_le_bytes([*low, *high]));
    let entries = entries.get(..count * ENTRY_SIZE)?;
    (count > 0).then(|| entries.as_chunks().0.iter())
}
