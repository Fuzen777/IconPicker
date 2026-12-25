//! Built icons used for a folder without being saved to My Icons, kept until the folder copies them as `folder-icon.ico`.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::files::new_id;

const KEPT_FOR: Duration = Duration::from_hours(24);

#[derive(Debug, Clone)]
pub struct BuiltIconCache {
    folder: PathBuf,
}

impl BuiltIconCache {
    pub fn new(data_folder: &Path) -> Self {
        Self {
            folder: data_folder.join("Built"),
        }
    }

    /// Writes the icon and gives its path.
    pub fn write(&self, icon_file: &[u8]) -> io::Result<PathBuf> {
        fs::create_dir_all(&self.folder)?;
        let path = self.folder.join(new_id() + ".ico");
        fs::write(&path, icon_file)?;
        Ok(path)
    }

    /// Deletes the icons older than a day. Run at startup.
    pub fn delete_old_icons(&self) {
        let Ok(entries) = fs::read_dir(&self.folder) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let is_icon = path
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("ico"));
            let age = entry
                .metadata()
                .and_then(|metadata| metadata.modified())
                .ok()
                .and_then(|written| written.elapsed().ok());
            if is_icon && age.is_some_and(|age| age > KEPT_FOR) {
                // One still open somewhere goes next time.
                let _ = fs::remove_file(path);
            }
        }
    }
}
