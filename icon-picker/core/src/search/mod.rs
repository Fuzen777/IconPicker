//! Opening a folder: the mode it opens in, the folders batch mode works on, and the icons a folder could take, best first.
//!
//! Folders are given by full path. Nothing here changes a file, and no cloud file that isn't on this PC is ever opened.

mod apps;
mod candidate;
mod candidates;
mod collation;
mod listing;
mod names;
mod ranking;
mod rows;
mod rules;
mod version_info;

pub use apps::patchable_exes;
pub use candidate::IconCandidate;
pub use candidates::{
    MAXIMUM_SEARCHED_SVG_SIZE, OPENED_VECTOR_LIMIT, VECTOR_SIZE, find_candidates, inspect_file,
};
pub(crate) use collation::sort_key;
pub(crate) use names::split_file_name;
pub use rows::{BatchRow, FolderMode, deep_rows, detect_mode, direct_rows};
pub use rules::is_drive_root;
pub(crate) use rules::is_version_folder_name;
