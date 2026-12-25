//! Reads the icons inside .exe and .dll files. Windows' own icon extraction only returns a blurry 32 px icon, so each icon
//! is rebuilt from the file's resources with every size it contains.
//!
//! Icon N in `IconResource=file,N` is the Nth icon group in resource order; a negative N is the resource ID -N.

use std::path::Path;
use std::ptr;

use windows_sys::Win32::Foundation::{FreeLibrary, HMODULE, TRUE};
use windows_sys::Win32::System::LibraryLoader::{
    EnumResourceLanguagesW, EnumResourceNamesW, FindResourceExW, FindResourceW,
    LOAD_LIBRARY_AS_DATAFILE, LOAD_LIBRARY_AS_IMAGE_RESOURCE, LoadLibraryExW, LoadResource,
    LockResource, SizeofResource,
};
use windows_sys::core::{BOOL, PCWSTR};

use super::ico_file::{IcoImage, build_ico, read_ico_image_sizes};
use crate::win32;

pub(crate) const RESOURCE_TYPE_ICON: u16 = 3;
pub(crate) const RESOURCE_TYPE_GROUP_ICON: u16 = 14;

const GROUP_HEADER_SIZE: usize = 6;
const GROUP_ENTRY_SIZE: usize = 14;

/// An icon inside an .exe or .dll file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModuleIcon {
    /// Its position among the file's icons, as used by `IconResource=file,index`.
    pub index: i32,
    /// Its largest size in pixels.
    pub largest_size: u32,
}

/// How many icons the file holds: 0 when it has none or can't be read.
pub fn count_icons(path: &Path) -> usize {
    Module::open(path).map_or(0, |module| module.names(RESOURCE_TYPE_GROUP_ICON).len())
}

/// The icon as the bytes of an .ico file holding every size it contains, or none when it is missing or damaged.
pub fn extract_icon_file(path: &Path, icon_index: i32) -> Option<Vec<u8>> {
    let module = Module::open(path)?;
    let name = match usize::try_from(icon_index) {
        Ok(position) => module
            .names(RESOURCE_TYPE_GROUP_ICON)
            .into_iter()
            .nth(position)?,
        Err(_) => ResourceName::Id(u16::try_from(icon_index.unsigned_abs()).ok()?),
    };
    module.icon_file(&name)
}

/// The icons that can be read, at most `maximum_count` of them. Explorer shows the first one.
pub fn list_icons(path: &Path, maximum_count: usize) -> Vec<ModuleIcon> {
    let Some(module) = Module::open(path) else {
        return Vec::new();
    };
    module
        .names(RESOURCE_TYPE_GROUP_ICON)
        .iter()
        .enumerate()
        .filter_map(|(index, name)| {
            let sizes = read_ico_image_sizes(&module.icon_file(name)?)?;
            Some(ModuleIcon {
                index: i32::try_from(index).ok()?,
                largest_size: sizes.iter().map(|size| size.0.max(size.1)).max()?,
            })
        })
        .take(maximum_count)
        .collect()
}

/// The image numbers an icon group lists, with the 8 header bytes of each.
pub(crate) fn read_group_entries(group: &[u8]) -> impl Iterator<Item = ([u8; 8], u16)> {
    let count = group
        .get(4..GROUP_HEADER_SIZE)
        .map_or(0, |bytes| u16::from_le_bytes([bytes[0], bytes[1]]));
    group
        .get(GROUP_HEADER_SIZE..)
        .unwrap_or_default()
        .as_chunks::<GROUP_ENTRY_SIZE>()
        .0
        .iter()
        .take(usize::from(count))
        .map(|entry| {
            let header = entry[..8].try_into().expect("an entry has 14 bytes");
            (header, u16::from_le_bytes([entry[12], entry[13]]))
        })
}

/// A resource is named by a number (stored in the pointer itself) or by a string.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ResourceName {
    Id(u16),
    /// NUL-terminated.
    Text(Vec<u16>),
}

impl ResourceName {
    /// # Safety
    /// `name` is a resource name as Windows hands it to an enumeration's callback.
    unsafe fn from_pointer(name: PCWSTR) -> Self {
        if let Ok(id) = u16::try_from(name.addr()) {
            return Self::Id(id);
        }
        // SAFETY: a name that isn't a number is a NUL-terminated string.
        unsafe {
            let length = (0..).take_while(|offset| *name.add(*offset) != 0).count();
            Self::Text(std::slice::from_raw_parts(name, length + 1).to_vec())
        }
    }

    pub fn as_pointer(&self) -> PCWSTR {
        match self {
            Self::Id(id) => ptr::without_provenance(usize::from(*id)),
            Self::Text(units) => units.as_ptr(),
        }
    }
}

/// An executable opened only for its resources: none of its code runs.
pub(crate) struct Module(HMODULE);

impl Module {
    pub fn open(path: &Path) -> Option<Self> {
        // SAFETY: the path is NUL-terminated; as a data file, the module isn't run.
        let module = unsafe {
            LoadLibraryExW(
                win32::wide_path(path).as_ptr(),
                ptr::null_mut(),
                LOAD_LIBRARY_AS_DATAFILE | LOAD_LIBRARY_AS_IMAGE_RESOURCE,
            )
        };
        (!module.is_null()).then_some(Self(module))
    }

    /// The names of every resource of a type, in the file's order.
    pub fn names(&self, resource_type: u16) -> Vec<ResourceName> {
        unsafe extern "system" fn collect(
            _module: HMODULE,
            _type: PCWSTR,
            name: PCWSTR,
            names: isize,
        ) -> BOOL {
            // SAFETY: `names` is the vector handed to the enumeration below, which outlives it.
            unsafe {
                let names = &mut *ptr::with_exposed_provenance_mut::<Vec<ResourceName>>(
                    names.cast_unsigned(),
                );
                names.push(ResourceName::from_pointer(name));
            }
            TRUE
        }

        let mut names = Vec::<ResourceName>::new();
        let list = ptr::from_mut(&mut names).expose_provenance();
        // SAFETY: the callback only runs during the call.
        unsafe {
            EnumResourceNamesW(
                self.0,
                ResourceName::Id(resource_type).as_pointer(),
                Some(collect),
                list.cast_signed(),
            );
        }
        names
    }

    /// The languages a resource exists in.
    pub fn languages(&self, resource_type: u16, name: &ResourceName) -> Vec<u16> {
        unsafe extern "system" fn collect(
            _module: HMODULE,
            _type: PCWSTR,
            _name: PCWSTR,
            language: u16,
            languages: isize,
        ) -> BOOL {
            // SAFETY: as in `names`.
            unsafe {
                (*ptr::with_exposed_provenance_mut::<Vec<u16>>(languages.cast_unsigned()))
                    .push(language);
            }
            TRUE
        }

        let mut languages = Vec::<u16>::new();
        let list = ptr::from_mut(&mut languages).expose_provenance();
        // SAFETY: as in `names`.
        unsafe {
            EnumResourceLanguagesW(
                self.0,
                ResourceName::Id(resource_type).as_pointer(),
                name.as_pointer(),
                Some(collect),
                list.cast_signed(),
            );
        }
        languages
    }

    /// A resource's bytes, in one language or in the one Windows picks.
    pub fn read(
        &self,
        resource_type: u16,
        name: &ResourceName,
        language: Option<u16>,
    ) -> Option<Vec<u8>> {
        let resource_type = ResourceName::Id(resource_type);
        // SAFETY: the names outlive the calls; a locked resource is `size` bytes of the module, which stays loaded while
        // they are copied.
        unsafe {
            let resource = match language {
                Some(language) => FindResourceExW(
                    self.0,
                    resource_type.as_pointer(),
                    name.as_pointer(),
                    language,
                ),
                None => FindResourceW(self.0, name.as_pointer(), resource_type.as_pointer()),
            };
            if resource.is_null() {
                return None;
            }
            let size = SizeofResource(self.0, resource) as usize;
            let handle = LoadResource(self.0, resource);
            if handle.is_null() || size == 0 {
                return None;
            }
            let data = LockResource(handle).cast::<u8>();
            (!data.is_null()).then(|| std::slice::from_raw_parts(data, size).to_vec())
        }
    }

    /// An icon group lists its sizes as 14-byte entries naming separate icon resources; an .ico file uses 16-byte entries
    /// pointing to offsets in the file.
    fn icon_file(&self, group: &ResourceName) -> Option<Vec<u8>> {
        let group = self.read(RESOURCE_TYPE_GROUP_ICON, group, None)?;
        let images: Vec<IcoImage> = read_group_entries(&group)
            .filter_map(|(entry_header, id)| {
                let data = self.read(RESOURCE_TYPE_ICON, &ResourceName::Id(id), None)?;
                Some(IcoImage { entry_header, data })
            })
            .collect();
        (!images.is_empty()).then(|| build_ico(&images))
    }
}

impl Drop for Module {
    fn drop(&mut self) {
        // SAFETY: the module was loaded by `open` and is freed once.
        unsafe { FreeLibrary(self.0) };
    }
}
