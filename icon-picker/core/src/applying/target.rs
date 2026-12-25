//! Turns a chosen icon and the Icon Target setting into what gets written.

use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::folders::{ICON_FILE_NAME, IconWritePlan, path_inside_folder};
use crate::icons::{FULL_SIZE, IconSource, IconSourceError, create_icon_file, read_icon_sizes};
use crate::search::is_version_folder_name;

/// What `desktop.ini` points at when the icon comes from a file already inside the folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum IconTarget {
    /// A copy written as `folder-icon.ico`, which survives updates that rename or move the source.
    Copy,
    /// A relative link to the source file itself, with no extra file.
    Link,
}

/// Whether the icon is linked rather than copied. Pictures and SVGs are always copied, since they have to be converted, and
/// so are files outside the folder, so every icon stays relative and survives the folder moving. So are icons without a
/// 256 px image: a copy gets enlarged ones, where a link would leave Explorer drawing them small.
pub fn will_link(folder: &Path, source: &IconSource, target: IconTarget) -> bool {
    link_path(folder, source, target).is_some()
}

/// Whether the icon is linked into a version folder (`app-1.2.3`), which breaks at the app's next update.
pub fn links_into_version_folder(folder: &Path, source: &IconSource, target: IconTarget) -> bool {
    let path = path_inside_folder(&source.path, folder);
    let is_in_version_folder = path
        .as_deref()
        .and_then(Path::parent)
        .is_some_and(|parent| {
            parent.components().any(|part| match part {
                Component::Normal(name) => is_version_folder_name(&name.to_string_lossy()),
                _ => false,
            })
        });
    // Last, since it opens the file.
    is_in_version_folder && will_link(folder, source, target)
}

/// What to write for the folder's new icon.
pub fn plan_icon(
    folder: &Path,
    source: &IconSource,
    target: IconTarget,
) -> Result<IconWritePlan, IconSourceError> {
    Ok(match link_path(folder, source, target) {
        Some(relative_path) => IconWritePlan::Link {
            relative_path: relative_path.to_string_lossy().into_owned(),
            icon_index: source.icon_index,
        },
        None => IconWritePlan::Copy(create_icon_file(source)?),
    })
}

/// The path from the folder to the file, when the icon will be linked.
pub fn link_path(folder: &Path, source: &IconSource, target: IconTarget) -> Option<PathBuf> {
    if target == IconTarget::Copy || source.kind.is_converted() || source.is_app_data {
        return None;
    }
    let path = path_inside_folder(&source.path, folder)?;
    // A link replaces the folder's own copy, so linking to that copy would delete it.
    if path.as_os_str().eq_ignore_ascii_case(ICON_FILE_NAME) {
        return None;
    }
    let sizes = read_icon_sizes(source)?;
    let has_full_size = sizes.iter().any(|size| size.0.max(size.1) >= FULL_SIZE);
    has_full_size.then_some(path)
}
