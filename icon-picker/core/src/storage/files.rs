//! Reading and writing the data folder's files.

use std::fs;
use std::hash::{BuildHasher, RandomState};
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::Serialize;
use serde::de::DeserializeOwned;

use super::timestamp::Timestamp;

/// Marks a UTF-8 text file; the WinUI app doesn't write one, but reads past it.
const BYTE_ORDER_MARK: &[u8] = b"\xEF\xBB\xBF";

/// Written beside the real file and swapped in, so a crash mid-write can't leave it half-written.
pub fn write_replacing(path: &Path, content: &[u8]) -> io::Result<()> {
    let mut temporary = path.as_os_str().to_owned();
    temporary.push(".tmp");
    let temporary = PathBuf::from(temporary);
    fs::write(&temporary, content)?;
    fs::rename(&temporary, path)
}

pub fn write_json(path: &Path, value: &impl Serialize) -> io::Result<()> {
    write_replacing(path, &serde_json::to_vec_pretty(value)?)
}

/// Content that isn't what was expected gives an `InvalidData` error.
pub fn read_json<T: DeserializeOwned>(path: &Path) -> io::Result<T> {
    let bytes = fs::read(path)?;
    let text = bytes.strip_prefix(BYTE_ORDER_MARK).unwrap_or(&bytes);
    serde_json::from_slice(text).map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}

/// The entries of a saved list that can be read. An unreadable list counts as empty.
pub fn read_json_list<T: DeserializeOwned>(path: &Path) -> Vec<T> {
    let entries: Vec<serde_json::Value> = read_json(path).unwrap_or_default();
    entries
        .into_iter()
        .filter_map(|entry| serde_json::from_value(entry).ok())
        .collect()
}

/// Twelve random hexadecimal digits, which name a new file or folder.
pub fn new_id() -> String {
    // The standard library seeds each hasher from the system's random numbers.
    let random = RandomState::new().hash_one(SystemTime::now());
    format!("{random:016x}")[..12].to_owned()
}

/// When the file was last written.
pub fn file_time(path: &Path) -> io::Result<Timestamp> {
    Ok(fs::metadata(path)?.modified()?.into())
}
