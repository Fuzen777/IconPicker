//! Keeps unexpected errors in `error.log`, in the data folder.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use time::OffsetDateTime;
use time::macros::format_description;

use super::mover::ERROR_LOG_FILE_NAME;

#[derive(Debug, Clone)]
pub struct ErrorLog {
    path: PathBuf,
}

impl ErrorLog {
    pub fn new(data_folder: &Path) -> Self {
        Self {
            path: data_folder.join(ERROR_LOG_FILE_NAME),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Adds an error with the time. Nothing more can be done when the log itself can't be written.
    pub fn write(&self, error: &str) {
        let _ = self.append(error);
    }

    fn append(&self, error: &str) -> io::Result<()> {
        if let Some(folder) = self.path.parent() {
            fs::create_dir_all(folder)?;
        }
        let time = OffsetDateTime::now_utc()
            .format(format_description!(
                "[year]-[month]-[day] [hour]:[minute]:[second]Z"
            ))
            .map_err(io::Error::other)?;
        let entry = format!("[{time}] {error}\r\n\r\n");
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)?
            .write_all(entry.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_are_added_after_each_other() {
        let folder = tempfile::tempdir().unwrap();
        let log = ErrorLog::new(&folder.path().join("missing yet"));

        log.write("first");
        log.write("second\nwith details");

        let text = fs::read_to_string(log.path()).unwrap();
        let entries: Vec<_> = text.trim_end().split("\r\n\r\n").collect();
        assert_eq!(entries.len(), 2);
        assert!(entries[0].starts_with("[20") && entries[0].ends_with("Z] first"));
        assert!(entries[1].ends_with("Z] second\nwith details"));
    }
}
