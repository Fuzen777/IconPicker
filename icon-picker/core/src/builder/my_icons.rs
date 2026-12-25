//! The icons saved to My Icons: one folder each, holding `recipe.json`, a copy of the source, the finished `icon.ico` and a
//! `preview.png`. The copy makes every icon self-contained: moving or deleting the original file never breaks it. Each folder
//! shows its own `icon.ico` in Explorer (a `desktop.ini` linking to it), since the folder names are only ids.

use std::cmp::Reverse;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::composer::BuiltIcon;
use super::glyph::GlyphSource;
use super::recipe::IconRecipe;
use super::style::IconStyle;
use crate::folders::{FolderIconState, IconWritePlan, set_icon};
use crate::icons::{IconSource, IconSourceKind};
use crate::search::sort_key;
use crate::shell::notify_item_changed;
use crate::storage::{Timestamp, delete_folder, new_id, read_json, write_json, write_replacing};

const RECIPE_FILE_NAME: &str = "recipe.json";
const ICON_FILE_NAME: &str = "icon.ico";
const PREVIEW_FILE_NAME: &str = "preview.png";
const SOURCE_FILE_STEM: &str = "source";
const UNFINISHED_SUFFIX: &str = ".saving";

/// A built icon kept in My Icons.
#[derive(Debug, Clone, PartialEq)]
pub struct SavedIcon {
    pub id: String,
    pub folder: PathBuf,
    pub recipe: IconRecipe,
}

impl SavedIcon {
    pub fn icon_path(&self) -> PathBuf {
        self.folder.join(ICON_FILE_NAME)
    }

    pub fn preview_path(&self) -> PathBuf {
        self.folder.join(PREVIEW_FILE_NAME)
    }

    pub fn source_path(&self) -> PathBuf {
        self.folder.join(&self.recipe.source_file_name)
    }

    /// The glyph again, from the copy of the source, to edit the icon. None when the copy can't be read.
    pub fn load_glyph_source(&self) -> Option<GlyphSource> {
        let path = self.source_path();
        let kind = IconSourceKind::of_file(&path)?;
        let recipe = &self.recipe;
        Some(GlyphSource {
            name: recipe.name.clone(),
            built_in: recipe
                .built_in_icon_id
                .clone()
                .zip(recipe.built_in_icon_style),
            ..GlyphSource::from_file(&IconSource::new(path, kind))?
        })
    }

    fn read(folder: PathBuf) -> Option<Self> {
        let recipe: IconRecipe = read_json(&folder.join(RECIPE_FILE_NAME)).ok()?;
        let is_file_name = !recipe
            .source_file_name
            .contains(|character: char| r#"\/:*?"<>|"#.contains(character) || character < ' ');
        (is_file_name && folder.join(ICON_FILE_NAME).is_file()).then(|| Self {
            id: folder
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            folder,
            recipe,
        })
    }

    fn write_recipe(&self) -> io::Result<()> {
        write_json(&self.folder.join(RECIPE_FILE_NAME), &self.recipe)
    }
}

/// Icons are changed through the store, one at a time: `&mut self` keeps two changes from crossing.
#[derive(Debug)]
pub struct MyIconsStore {
    folder: PathBuf,
}

impl MyIconsStore {
    pub fn new(data_folder: &Path) -> Self {
        Self {
            folder: data_folder.join("My icons"),
        }
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// The saved icons, most recently used first, and the folders left out for having no readable recipe or icon.
    pub fn list(&self) -> (Vec<SavedIcon>, Vec<PathBuf>) {
        let (mut icons, mut skipped) = (Vec::new(), Vec::new());
        for entry in fs::read_dir(&self.folder).into_iter().flatten().flatten() {
            let folder = entry.path();
            let is_unfinished = entry
                .file_name()
                .to_string_lossy()
                .ends_with(UNFINISHED_SUFFIX);
            if is_unfinished || !folder.is_dir() {
                continue;
            }
            match SavedIcon::read(folder.clone()) {
                Some(icon) => icons.push(icon),
                None => skipped.push(folder),
            }
        }
        icons.sort_by_cached_key(|icon| {
            (Reverse(icon.recipe.last_used), sort_key(&icon.recipe.name))
        });
        (icons, skipped)
    }

    /// The saved icon with this id.
    pub fn find(&self, id: &str) -> Option<SavedIcon> {
        let is_valid = !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_alphanumeric());
        is_valid
            .then(|| SavedIcon::read(self.folder.join(id)))
            .flatten()
    }

    /// The saved icon whose `icon.ico` this is, or none when the file isn't one.
    pub fn find_by_icon_path(&self, icon_path: &Path) -> Option<SavedIcon> {
        let lowercase = |path: &Path| {
            let path = std::path::absolute(path).ok()?;
            Some(path.to_string_lossy().to_lowercase())
        };
        let folder = icon_path.parent()?;
        let is_icon = icon_path.file_name()?.eq_ignore_ascii_case(ICON_FILE_NAME)
            && lowercase(folder.parent()?)? == lowercase(&self.folder)?;
        is_icon
            .then(|| self.find(&folder.file_name()?.to_string_lossy()))
            .flatten()
    }

    /// Saves a new icon. Everything is written to a folder of its own before it appears in the list, so an interrupted save
    /// leaves nothing behind.
    pub fn save(
        &mut self,
        source: &GlyphSource,
        style: &IconStyle,
        name: &str,
        icon: &BuiltIcon,
    ) -> io::Result<SavedIcon> {
        let now = Timestamp::now();
        let recipe = with_source(
            IconRecipe {
                name: name.to_owned(),
                source_file_name: String::new(),
                built_in_icon_id: None,
                built_in_icon_style: None,
                style: style.clone(),
                created: now,
                last_used: now,
            },
            source,
        );
        self.write_new_folder(recipe, |unfinished| {
            fs::write(unfinished.source_path(), &source.file_bytes)?;
            write_icon_files(unfinished, icon)
        })
    }

    /// Saves a saved icon's new look, and its new source when it was given another glyph. Folders already using it keep their
    /// own copy until it is applied again.
    pub fn update(
        &mut self,
        saved: &SavedIcon,
        source: &GlyphSource,
        style: &IconStyle,
        name: &str,
        icon: &BuiltIcon,
    ) -> io::Result<SavedIcon> {
        let recipe = IconRecipe {
            name: name.to_owned(),
            style: style.clone(),
            last_used: Timestamp::now(),
            ..saved.recipe.clone()
        };
        let updated = SavedIcon {
            recipe: with_source(recipe, source),
            ..saved.clone()
        };
        write_replacing(&updated.source_path(), &source.file_bytes)?;
        write_icon_files(&updated, icon)?;
        updated.write_recipe()?;
        let (old_name, new_name) = (
            &saved.recipe.source_file_name,
            &updated.recipe.source_file_name,
        );
        if !old_name.eq_ignore_ascii_case(new_name) && saved.source_path().is_file() {
            fs::remove_file(saved.source_path())?;
        }
        if !show_own_folder_icon(&updated.folder) {
            // Explorer still has the old icon.
            notify_item_changed(&updated.folder);
        }
        Ok(updated)
    }

    pub fn rename(&mut self, saved: &SavedIcon, name: &str) -> io::Result<SavedIcon> {
        let recipe = IconRecipe {
            name: name.to_owned(),
            ..saved.recipe.clone()
        };
        write_changed_recipe(saved, recipe)
    }

    /// Moves the icon to the top of the list, as it was just picked for a folder.
    pub fn mark_used(&mut self, saved: &SavedIcon) -> io::Result<SavedIcon> {
        let recipe = IconRecipe {
            last_used: Timestamp::now(),
            ..saved.recipe.clone()
        };
        write_changed_recipe(saved, recipe)
    }

    /// A copy under a new name, used just now so it shows first.
    pub fn duplicate(&mut self, saved: &SavedIcon, name: &str) -> io::Result<SavedIcon> {
        let now = Timestamp::now();
        let recipe = IconRecipe {
            name: name.to_owned(),
            created: now,
            last_used: now,
            ..saved.recipe.clone()
        };
        self.write_new_folder(recipe, |unfinished| {
            // The folder's desktop.ini is left out: the copy gets one of its own.
            for (original, copy) in [
                (saved.source_path(), unfinished.source_path()),
                (saved.icon_path(), unfinished.icon_path()),
                (saved.preview_path(), unfinished.preview_path()),
            ] {
                if original.is_file() {
                    fs::copy(original, copy)?;
                }
            }
            Ok(())
        })
    }

    pub fn delete(&mut self, saved: &SavedIcon) -> io::Result<()> {
        delete_folder(&saved.folder)
    }

    /// Gives every saved icon's folder its own icon in Explorer, skipping those that already show it. Returns how many were
    /// given one.
    pub fn ensure_own_folder_icons(&mut self) -> usize {
        let (icons, _) = self.list();
        let given = icons
            .iter()
            .filter(|icon| show_own_folder_icon(&icon.folder));
        given.count()
    }

    /// Writes a new icon's folder under a temporary name and moves it into place.
    fn write_new_folder(
        &self,
        recipe: IconRecipe,
        write_files: impl FnOnce(&SavedIcon) -> io::Result<()>,
    ) -> io::Result<SavedIcon> {
        let id = new_id();
        let folder = self.folder.join(&id);
        let unfinished = SavedIcon {
            folder: self.folder.join(format!("{id}{UNFINISHED_SUFFIX}")),
            id,
            recipe,
        };
        fs::create_dir_all(&unfinished.folder)?;
        let result = write_files(&unfinished)
            .and_then(|()| unfinished.write_recipe())
            .and_then(|()| fs::rename(&unfinished.folder, &folder));
        if let Err(error) = result {
            // A leftover is skipped by the list; the failure matters more.
            let _ = delete_folder(&unfinished.folder);
            return Err(error);
        }
        show_own_folder_icon(&folder);
        Ok(SavedIcon {
            folder,
            ..unfinished
        })
    }
}

fn with_source(recipe: IconRecipe, source: &GlyphSource) -> IconRecipe {
    let (built_in_icon_id, built_in_icon_style) = source.built_in.clone().unzip();
    IconRecipe {
        source_file_name: format!("{SOURCE_FILE_STEM}.{}", source.file_extension),
        built_in_icon_id,
        built_in_icon_style,
        ..recipe
    }
}

fn write_changed_recipe(saved: &SavedIcon, recipe: IconRecipe) -> io::Result<SavedIcon> {
    let changed = SavedIcon {
        recipe,
        ..saved.clone()
    };
    changed.write_recipe()?;
    Ok(changed)
}

fn write_icon_files(saved: &SavedIcon, icon: &BuiltIcon) -> io::Result<()> {
    write_replacing(&saved.icon_path(), &icon.icon_file)?;
    write_replacing(&saved.preview_path(), &icon.preview_png)
}

/// Relative, so the folder keeps its icon when the data folder moves.
fn own_icon_plan() -> IconWritePlan {
    IconWritePlan::Link {
        relative_path: ICON_FILE_NAME.to_owned(),
        icon_index: 0,
    }
}

/// Whether the folder's `desktop.ini` links to its own `icon.ico` and Explorer reads it.
pub fn shows_own_folder_icon(folder: &Path) -> bool {
    FolderIconState::read(folder).is_ok_and(|state| {
        let setting = state.icon_setting.unwrap_or_default();
        !state.is_broken && setting.eq_ignore_ascii_case(&format!("{ICON_FILE_NAME},0"))
    })
}

/// Points the folder's `desktop.ini` at its own `icon.ico`, unless it already does. Returns whether it was written. The icon is
/// saved whether or not Explorer shows it, so a failure changes nothing else.
fn show_own_folder_icon(folder: &Path) -> bool {
    !shows_own_folder_icon(folder) && set_icon(folder, &own_icon_plan()).is_ok()
}
