//! An icon found inside a folder.

use std::path::PathBuf;

use crate::icons::IconSource;

/// An icon found inside a folder, ready to be ranked and shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IconCandidate {
    pub source: IconSource,
    /// The file's path from the searched folder, or its full path when it lies elsewhere.
    pub relative_path: PathBuf,
    /// How many folder levels below the searched folder the file sits (0 = directly in it).
    pub depth: usize,
    /// In bytes.
    pub file_size: u64,
    /// In pixels: the largest size of an icon.
    pub width: u32,
    pub height: u32,
    /// For an .exe or .dll, the product name in its version information, which can name the app when the file name doesn't
    /// (MossMan.exe is "Mossworks-Plus").
    pub product_name: Option<String>,
    /// For an icon shown by a shortcut (.lnk, .url) inside the folder, the shortcut. `relative_path` and `depth` then describe
    /// the shortcut, while `source` is the file its icon comes from.
    pub shortcut: Option<PathBuf>,
}

impl IconCandidate {
    pub fn smallest_side(&self) -> u32 {
        self.width.min(self.height)
    }

    pub fn largest_side(&self) -> u32 {
        self.width.max(self.height)
    }

    /// Square, or close enough (sides within 5%) that the transparent padding is barely visible: off-by-one exports, trimmed
    /// sprites.
    pub fn is_nearly_square(&self) -> bool {
        u64::from(self.largest_side() - self.smallest_side()) * 20 <= u64::from(self.largest_side())
    }
}
