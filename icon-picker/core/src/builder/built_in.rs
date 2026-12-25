//! The built-in icons: Microsoft's Fluent UI System Icons (MIT), shipped as one zip holding `index.json` and
//! `icons/<id>_<style>.svg`, made by `Scripts\Build-FluentIconLibrary.ps1`.

use std::borrow::Cow;
use std::cmp::Reverse;
use std::collections::HashMap;
use std::io::{Cursor, Read};
use std::sync::{Mutex, OnceLock, PoisonError};

use serde::{Deserialize, Serialize};
use ts_rs::TS;
use zip::ZipArchive;

use crate::search::sort_key;

const INDEX_ENTRY_NAME: &str = "index.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum BuiltInIconStyle {
    // The index writes them in lowercase, recipes don't.
    #[serde(alias = "regular")]
    Regular,
    #[serde(alias = "filled")]
    Filled,
}

/// One icon of the built-in set.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuiltInIcon {
    /// Its file name's start, such as `folder_open`.
    pub id: String,
    /// Such as "Folder Open".
    pub name: String,
    /// What Microsoft says it stands for, often empty.
    #[serde(default)]
    pub description: String,
    /// The metaphors Microsoft lists for it, for searching.
    #[serde(default)]
    pub keywords: Vec<String>,
    pub styles: Vec<BuiltInIconStyle>,
}

/// The built-in set, opened when first used. Safe to use from several threads.
pub struct BuiltInLibrary {
    zip: Cow<'static, [u8]>,
    loaded: OnceLock<Option<LoadedLibrary>>,
}

type Archive = ZipArchive<Cursor<Cow<'static, [u8]>>>;

struct LoadedLibrary {
    /// Its entries can't be read from several threads at once.
    archive: Mutex<Archive>,
    /// Each entry's place in the archive.
    entries: HashMap<String, usize>,
    icons: Vec<BuiltInIcon>,
}

impl BuiltInLibrary {
    /// `zip` is the whole zip, which the app holds in itself.
    pub fn new(zip: impl Into<Cow<'static, [u8]>>) -> Self {
        Self {
            zip: zip.into(),
            loaded: OnceLock::new(),
        }
    }

    /// Every icon, by name. Empty when the zip is damaged.
    pub fn icons(&self) -> &[BuiltInIcon] {
        self.loaded().map_or(&[], |library| &library.icons)
    }

    pub fn find(&self, id: &str) -> Option<&BuiltInIcon> {
        self.icons().iter().find(|icon| icon.id == id)
    }

    /// The icons in that style matching every word of the query, in their name, description or keywords. Names starting with the
    /// query come first, then names holding it, then the rest. An empty query gives every icon in that style.
    pub fn search(&self, query: &str, style: BuiltInIconStyle) -> Vec<&BuiltInIcon> {
        let query = query.to_lowercase();
        let words: Vec<&str> = query.split_whitespace().collect();
        let query = words.join(" ");
        let mut found: Vec<_> = self
            .icons()
            .iter()
            .filter(|icon| icon.styles.contains(&style))
            .filter(|icon| words.iter().all(|word| icon.matches(word)))
            .collect();
        // The icons are already sorted by name.
        found.sort_by_cached_key(|icon| {
            let name = icon.name.to_lowercase();
            Reverse((name.starts_with(&query), name.contains(&query)))
        });
        found
    }

    /// The icon's SVG, or none when it doesn't come in that style or the zip can't be read.
    pub fn read_svg(&self, id: &str, style: BuiltInIconStyle) -> Option<Vec<u8>> {
        let library = self.loaded()?;
        let index = *library.entries.get(&entry_name(id, style))?;
        let mut archive = library
            .archive
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        read_entry(&mut archive, index)
    }

    fn loaded(&self) -> Option<&LoadedLibrary> {
        self.loaded
            .get_or_init(|| LoadedLibrary::open(self.zip.clone()))
            .as_ref()
    }
}

impl BuiltInIcon {
    fn matches(&self, word: &str) -> bool {
        let holds_word = |text: &String| text.to_lowercase().contains(word);
        holds_word(&self.name)
            || holds_word(&self.description)
            || self.keywords.iter().any(holds_word)
    }
}

#[derive(Deserialize)]
struct Index {
    icons: Vec<BuiltInIcon>,
}

impl LoadedLibrary {
    fn open(zip: Cow<'static, [u8]>) -> Option<Self> {
        let mut archive = ZipArchive::new(Cursor::new(zip)).ok()?;
        // Some zip writers separate folders with backslashes.
        let entries: HashMap<String, usize> = (0..archive.len())
            .filter_map(|index| {
                Some((
                    archive.name_for_index(index)?.ok()?.replace('\\', "/"),
                    index,
                ))
            })
            .collect();
        let index = read_entry(&mut archive, *entries.get(INDEX_ENTRY_NAME)?)?;
        let index: Index = serde_json::from_slice(&index).ok()?;
        let mut icons = index.icons;
        for icon in &mut icons {
            let id = &icon.id;
            icon.styles
                .retain(|style| entries.contains_key(&entry_name(id, *style)));
        }
        icons.retain(|icon| !icon.styles.is_empty());
        icons.sort_by_cached_key(|icon| sort_key(&icon.name));
        Some(Self {
            archive: Mutex::new(archive),
            entries,
            icons,
        })
    }
}

fn entry_name(id: &str, style: BuiltInIconStyle) -> String {
    let style = match style {
        BuiltInIconStyle::Regular => "regular",
        BuiltInIconStyle::Filled => "filled",
    };
    format!("icons/{id}_{style}.svg")
}

fn read_entry(archive: &mut Archive, index: usize) -> Option<Vec<u8>> {
    let mut content = Vec::new();
    archive
        .by_index(index)
        .ok()?
        .read_to_end(&mut content)
        .ok()?;
    Some(content)
}
