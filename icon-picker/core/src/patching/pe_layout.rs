//! Where an executable's parts sit in its file: the end of its sections, and its Authenticode signature, which Windows
//! keeps after them. Read to tell whether an .exe is signed, and whether it carries data appended after its sections (a
//! single-file .NET app's bundle, a game's packed data, an installer's payload), which Windows' resource editor would drop.

use std::fs::{File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;

/// Appended bytes up to this size are checked for content; anything larger is data the app needs.
const PADDING_CHECK_LIMIT: u64 = 64 * 1024;

const SECURITY_DIRECTORY_INDEX: u32 = 4;
const SECTION_HEADER_SIZE: u64 = 40;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PeLayout {
    /// Where the signature starts, and its size; none when the file isn't signed.
    certificate: Option<(u64, u64)>,
    /// Where the header entry pointing at the signature sits in the file.
    security_directory_offset: u64,
    /// Something other than the signature follows the sections.
    pub has_appended_data: bool,
}

impl PeLayout {
    /// The file's layout, or none when it can't be read or isn't a Windows executable.
    pub fn read(path: &Path) -> Option<Self> {
        let mut file = File::open(path).ok()?;
        let file_size = file.metadata().ok()?.len();
        if read_at::<2>(&mut file, 0)? != *b"MZ" {
            return None;
        }
        let pe_offset = u64::from(read_u32(&mut file, 0x3C)?);
        if read_at::<4>(&mut file, pe_offset)? != *b"PE\0\0" {
            return None;
        }
        let section_count = u64::from(read_u16(&mut file, pe_offset + 6)?);
        let optional_header_size = u64::from(read_u16(&mut file, pe_offset + 20)?);
        let optional_header = pe_offset + 24;
        let directory_count_offset = optional_header
            + match read_u16(&mut file, optional_header)? {
                0x10B => 92,
                0x20B => 108,
                _ => return None,
            };
        let directory_count = read_u32(&mut file, directory_count_offset)?;
        let security_directory_offset =
            directory_count_offset + 4 + u64::from(SECURITY_DIRECTORY_INDEX) * 8;
        let sections = optional_header + optional_header_size;
        let mut certificate = None;
        if directory_count > SECURITY_DIRECTORY_INDEX && security_directory_offset + 8 <= sections {
            // Unlike the other directories, the signature's is a file offset, not an address in memory.
            let offset = u64::from(read_u32(&mut file, security_directory_offset)?);
            let size = u64::from(read_u32(&mut file, security_directory_offset + 4)?);
            certificate =
                (offset > 0 && size > 0 && offset + size <= file_size).then_some((offset, size));
        }

        let mut image_end = 0;
        for index in 0..section_count {
            let section = sections + index * SECTION_HEADER_SIZE;
            let raw_size = u64::from(read_u32(&mut file, section + 16)?);
            let raw_offset = u64::from(read_u32(&mut file, section + 20)?);
            if raw_size > 0 {
                image_end = image_end.max(raw_offset + raw_size);
            }
        }
        if image_end == 0 || image_end > file_size {
            return None;
        }
        let unsigned_ranges = match certificate {
            Some((offset, size)) if offset >= image_end => {
                vec![(image_end, offset), (offset + size, file_size)]
            }
            _ => vec![(image_end, file_size)],
        };
        let mut has_appended_data = false;
        for (start, end) in unsigned_ranges {
            has_appended_data |= has_content(&mut file, start, end)?;
        }
        Some(Self {
            certificate,
            security_directory_offset,
            has_appended_data,
        })
    }

    pub fn is_signed(&self) -> bool {
        self.certificate.is_some()
    }

    /// Takes the signature off a copy of the file: clears the header entry pointing at it and cuts it from the end, as
    /// `signtool remove` does. A changed file's signature is broken anyway, and Windows' resource editor expects none.
    pub fn remove_signature(&self, path: &Path) -> io::Result<()> {
        let Some((offset, size)) = self.certificate else {
            return Ok(());
        };
        let mut file = OpenOptions::new().read(true).write(true).open(path)?;
        file.seek(SeekFrom::Start(self.security_directory_offset))?;
        file.write_all(&[0; 8])?;
        if offset + size + 8 >= file.metadata()?.len() {
            file.set_len(offset)?;
        }
        Ok(())
    }
}

/// Whether the bytes from `start` to `end` hold anything but zero padding.
fn has_content(file: &mut File, start: u64, end: u64) -> Option<bool> {
    if end <= start {
        return Some(false);
    }
    if end - start > PADDING_CHECK_LIMIT {
        return Some(true);
    }
    file.seek(SeekFrom::Start(start)).ok()?;
    let mut bytes = Vec::new();
    file.take(end - start).read_to_end(&mut bytes).ok()?;
    Some(bytes.iter().any(|byte| *byte != 0))
}

fn read_at<const SIZE: usize>(file: &mut File, offset: u64) -> Option<[u8; SIZE]> {
    let mut bytes = [0; SIZE];
    file.seek(SeekFrom::Start(offset)).ok()?;
    file.read_exact(&mut bytes).ok()?;
    Some(bytes)
}

fn read_u16(file: &mut File, offset: u64) -> Option<u16> {
    read_at(file, offset).map(u16::from_le_bytes)
}

fn read_u32(file: &mut File, offset: u64) -> Option<u32> {
    read_at(file, offset).map(u32::from_le_bytes)
}
