//! Reads and rewrites the main icon inside an executable through Windows' resource editor (`UpdateResource`). Only the
//! main icon, the first group, which Explorer shows, changes: document icons and other secondary icons stay as they are.

use std::collections::HashSet;
use std::io;
use std::path::Path;
use std::ptr;

use serde::{Deserialize, Serialize};
use windows_sys::Win32::Foundation::HANDLE;
use windows_sys::Win32::System::LibraryLoader::{
    BeginUpdateResourceW, EndUpdateResourceW, UpdateResourceW,
};

use crate::icons::{
    IcoImage, Module, RESOURCE_TYPE_GROUP_ICON, RESOURCE_TYPE_ICON, ResourceName, build_ico,
    read_group_entries,
};
use crate::win32;

/// One image of an icon, as an executable keeps it: a resource of its own, referenced by number from its icon group.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct IconImageResource {
    pub id: u16,
    pub language: u16,
    /// PNG or bitmap.
    #[serde(with = "base64_bytes")]
    pub data: Vec<u8>,
}

/// An executable's main icon as it is stored inside it, saved before a patch so it can be put back. Its JSON is the WinUI
/// app's, so icons saved by either can be restored by both.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct IconResourceBackup {
    /// The group's resource number; 0 when it is named by a string.
    pub group_id: u16,
    pub group_name: Option<String>,
    pub group_language: u16,
    /// The group itself: a header and a 14-byte entry per image.
    #[serde(with = "base64_bytes")]
    pub group_data: Vec<u8>,
    pub images: Vec<IconImageResource>,
}

impl IconResourceBackup {
    /// The icon as an .ico file, to show it.
    pub fn to_icon_file(&self) -> Vec<u8> {
        let images: Vec<IcoImage> = read_group_entries(&self.group_data)
            .filter_map(|(entry_header, id)| {
                let image = self.images.iter().find(|image| image.id == id)?;
                Some(IcoImage {
                    entry_header,
                    data: image.data.clone(),
                })
            })
            .collect();
        build_ico(&images)
    }

    fn resource_name(&self) -> ResourceName {
        match &self.group_name {
            Some(name) => ResourceName::Text(win32::wide_text(name)),
            None => ResourceName::Id(self.group_id),
        }
    }
}

/// The executable's main icon, or none when it has none.
pub fn read_main_icon(exe: &Path) -> Option<IconResourceBackup> {
    let module = Module::open(exe)?;
    let name = module.names(RESOURCE_TYPE_GROUP_ICON).into_iter().next()?;
    let group_language = *module.languages(RESOURCE_TYPE_GROUP_ICON, &name).first()?;
    let group_data = module.read(RESOURCE_TYPE_GROUP_ICON, &name, Some(group_language))?;
    let mut images: Vec<IconImageResource> = Vec::new();
    for (_, id) in read_group_entries(&group_data) {
        if images.iter().any(|image| image.id == id) {
            continue;
        }
        let image_name = ResourceName::Id(id);
        let languages = module.languages(RESOURCE_TYPE_ICON, &image_name);
        let language = languages
            .iter()
            .find(|language| **language == group_language)
            .or(languages.first());
        if let Some(language) = language.copied()
            && let Some(data) = module.read(RESOURCE_TYPE_ICON, &image_name, Some(language))
        {
            images.push(IconImageResource { id, language, data });
        }
    }
    if images.is_empty() {
        return None;
    }
    let (group_id, group_name) = match name {
        ResourceName::Id(id) => (id, None),
        ResourceName::Text(units) => (0, Some(String::from_utf16_lossy(&units[..units.len() - 1]))),
    };
    Some(IconResourceBackup {
        group_id,
        group_name,
        group_language,
        group_data,
        images,
    })
}

/// Replaces the main icon of `exe`, which has to be `current`, with the images of an .ico file. The group keeps its name
/// and language, so Explorer still shows it first.
pub fn replace_main_icon(
    exe: &Path,
    current: &IconResourceBackup,
    new_images: Vec<IcoImage>,
) -> io::Result<()> {
    // Numbers no other icon uses, nor the images being replaced, so a restore can give those back their own numbers.
    let used_ids: HashSet<u16> = read_all_image_ids(exe)
        .into_iter()
        .chain(current.images.iter().map(|image| image.id))
        .collect();
    let mut free_ids = (1..=u16::MAX).filter(|id| !used_ids.contains(id));
    let count = u16::try_from(new_images.len())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "too many images"))?;
    let mut group_data = vec![0, 0, 1, 0];
    group_data.extend(count.to_le_bytes());
    let mut images = Vec::with_capacity(new_images.len());
    for image in new_images {
        let id = free_ids
            .next()
            .ok_or_else(|| io::Error::other("the exe has no icon number left"))?;
        group_data.extend(image.entry_header);
        group_data.extend((image.data.len() as u32).to_le_bytes());
        group_data.extend(id.to_le_bytes());
        images.push(IconImageResource {
            id,
            language: current.group_language,
            data: image.data,
        });
    }
    let replacement = IconResourceBackup {
        group_data,
        images,
        ..current.clone()
    };
    rewrite_main_icon(exe, current, &replacement)
}

/// Deletes the current group's images, writes the new ones and the new group, in one update.
pub fn rewrite_main_icon(
    exe: &Path,
    current: &IconResourceBackup,
    replacement: &IconResourceBackup,
) -> io::Result<()> {
    let update = ResourceUpdate::begin(exe)?;
    for image in &current.images {
        update.delete(
            RESOURCE_TYPE_ICON,
            &ResourceName::Id(image.id),
            image.language,
        )?;
    }
    let (current_name, new_name) = (current.resource_name(), replacement.resource_name());
    if current_name != new_name || current.group_language != replacement.group_language {
        update.delete(
            RESOURCE_TYPE_GROUP_ICON,
            &current_name,
            current.group_language,
        )?;
    }
    for image in &replacement.images {
        update.write(
            RESOURCE_TYPE_ICON,
            &ResourceName::Id(image.id),
            image.language,
            &image.data,
        )?;
    }
    update.write(
        RESOURCE_TYPE_GROUP_ICON,
        &new_name,
        replacement.group_language,
        &replacement.group_data,
    )?;
    update.finish()
}

/// Every icon image number in use in the executable.
fn read_all_image_ids(exe: &Path) -> Vec<u16> {
    let names = Module::open(exe).map(|module| module.names(RESOURCE_TYPE_ICON));
    names
        .unwrap_or_default()
        .into_iter()
        .filter_map(|name| match name {
            ResourceName::Id(id) => Some(id),
            ResourceName::Text(_) => None,
        })
        .collect()
}

/// Changes to an executable's resources, written together by `finish` and thrown away when dropped before.
struct ResourceUpdate(HANDLE);

impl ResourceUpdate {
    fn begin(exe: &Path) -> io::Result<Self> {
        // SAFETY: the path is NUL-terminated and outlives the call.
        let update = unsafe { BeginUpdateResourceW(win32::wide_path(exe).as_ptr(), 0) };
        if update.is_null() {
            return Err(io::Error::last_os_error());
        }
        Ok(Self(update))
    }

    fn write(
        &self,
        resource_type: u16,
        name: &ResourceName,
        language: u16,
        data: &[u8],
    ) -> io::Result<()> {
        self.update(resource_type, name, language, data.as_ptr(), data.len())
    }

    fn delete(&self, resource_type: u16, name: &ResourceName, language: u16) -> io::Result<()> {
        self.update(resource_type, name, language, ptr::null(), 0)
    }

    fn update(
        &self,
        resource_type: u16,
        name: &ResourceName,
        language: u16,
        data: *const u8,
        size: usize,
    ) -> io::Result<()> {
        // SAFETY: `data` is null (which deletes the resource) or points at `size` bytes, which Windows copies.
        let is_updated = unsafe {
            UpdateResourceW(
                self.0,
                ResourceName::Id(resource_type).as_pointer(),
                name.as_pointer(),
                language,
                data.cast(),
                size as u32,
            )
        };
        if is_updated == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    fn finish(self) -> io::Result<()> {
        let update = self.0;
        // The handle is ended here, so dropping must not end it again.
        std::mem::forget(self);
        // SAFETY: the update was begun by `begin` and is ended once.
        if unsafe { EndUpdateResourceW(update, 0) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }
}

impl Drop for ResourceUpdate {
    fn drop(&mut self) {
        // SAFETY: as in `finish`; the changes are discarded.
        unsafe { EndUpdateResourceW(self.0, 1) };
    }
}

/// Bytes as base64 text, as .NET writes them in JSON.
mod base64_bytes {
    use base64::Engine;
    use base64::engine::general_purpose::STANDARD;
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    pub fn serialize<S: Serializer>(bytes: &[u8], serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&STANDARD.encode(bytes))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<u8>, D::Error> {
        STANDARD
            .decode(String::deserialize(deserializer)?)
            .map_err(D::Error::custom)
    }
}
