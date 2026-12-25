//! How well a file is named for the folder it is in.

use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;

use crate::icons::IconSourceKind;

/// Shorter names say too little to be compared.
const MINIMUM_NAME_LENGTH: usize = 3;

const GENERIC_ICON_NAMES: [&str; 4] = ["icon", "logo", "appicon", "favicon"];
const SIZE_WORDS: [&str; 5] = ["Small", "Large", "Big", "HD", "Hires"];

/// Windows Store resource qualifiers at the end of a name: `.scale-200`, `.altform-unplated_targetsize-256`.
static RESOURCE_QUALIFIERS: LazyLock<Regex> = LazyLock::new(|| {
    pattern(r"(?i)\.(?:(?:scale|targetsize|contrast|altform|theme|lang)-[A-Za-z0-9-]+_?)+$")
});
/// A common icon size, twice when written N×N, then optionally `px` and a scale (`512x512@2x`).
static SIZE: LazyLock<Regex> = LazyLock::new(|| {
    let size = "16|20|22|24|30|32|36|40|44|48|50|60|64|70|72|80|96|100|120|128|144|150|152|160|180|192|200|256|310|384|512|1024";
    pattern(&format!(
        r"(?i)^({size})(?:x({size}))?(?:px)?(?:@[1-9](?:\.\d{{1,2}})?x)?$"
    ))
});
static SCALE: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?i)^@[1-9](?:\.\d{1,2})?x$"));
static ENDS_WITH_DIGIT: LazyLock<Regex> = LazyLock::new(|| pattern(r"\p{Nd}$"));
static ENDS_WITH_LETTER: LazyLock<Regex> = LazyLock::new(|| pattern(r"\p{L}$"));
static ENDS_WITH_RESOLUTION: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?i)\p{Nd}x$"));
static ENDS_WITH_LOWERCASE: LazyLock<Regex> = LazyLock::new(|| pattern(r"\p{Ll}$"));
static STARTS_WITH_LOWERCASE: LazyLock<Regex> = LazyLock::new(|| pattern(r"^\p{Ll}"));
/// A capitalized or lowercase word, a run of capitals (captured), of digits, or of letters without case.
static WORD: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"^(?:\p{Lu}?\p{Ll}+|(\p{Lu}+)|\p{Nd}+|[\p{Lo}\p{Lt}\p{Lm}]+)"));
static LETTER_OR_DIGIT: LazyLock<Regex> = LazyLock::new(|| pattern(r"[\p{L}\p{Nd}]+"));

fn pattern(text: &str) -> Regex {
    Regex::new(text).expect("the pattern is valid")
}

/// The names a file named like the folder may carry, ready to be compared.
pub(super) struct FolderNames(Vec<String>);

/// How a file's name is read.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct NameHints<'a> {
    /// The name may also be compared without its trailing size marker (see `without_size_marker`). It only applies to .ico
    /// files and pictures: digits in an executable's name are bitness or part of the title (BeamRunner64, VORN64).
    pub trust_size_marker: bool,
    /// An executable's product name. It only counts when it equals a folder name: helpers often carry part of the app's name
    /// (Mossworks's Start.exe is "Mossworks" in the Mossworks-Plus folder), while the main app carries all of it.
    pub product_name: Option<&'a str>,
}

impl FolderNames {
    pub fn new(names: &[String]) -> Self {
        let keys = names.iter().map(|name| normalize(name));
        Self(keys.filter(|key| is_long_enough(key)).collect())
    }

    /// 0 when the file is named exactly like one of the folders, 1 when one name contains the other, the product name equals
    /// a folder name, or the name ends with a generic icon word, 2 otherwise.
    pub fn rank(&self, file: &Path, hints: NameHints<'_>) -> u8 {
        let (name, _) = split_file_name(file);
        let can_have_marker = hints.trust_size_marker
            && matches!(
                IconSourceKind::of_file(file),
                Some(IconSourceKind::IconFile | IconSourceKind::Image | IconSourceKind::Vector)
            );
        let bare_name = if can_have_marker {
            without_size_marker(&name)
        } else {
            &name
        };
        let keys = [normalize(&name), normalize(bare_name)];
        // A name that is only a size (256x256.png) leaves nothing to compare.
        let keys = || keys.iter().filter(|key| is_long_enough(key));
        if self.0.iter().any(|folder| keys().any(|key| key == folder)) {
            return 0;
        }
        let product = hints.product_name.map(normalize);
        let is_related = self.0.iter().any(|folder| {
            product.as_ref() == Some(folder)
                || keys().any(|key| folder.contains(key.as_str()) || key.contains(folder.as_str()))
        });
        if is_related || has_generic_icon_name(bare_name) {
            1
        } else {
            2
        }
    }
}

fn is_long_enough(key: &str) -> bool {
    key.chars().nth(MINIMUM_NAME_LENGTH - 1).is_some()
}

/// A file's name without its extension, and the extension, without its dot: everything after the last dot, even when that is
/// the whole name (`.png`).
pub(crate) fn split_file_name(file: &Path) -> (String, String) {
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    let (stem, extension) = name.rsplit_once('.').unwrap_or((&name, ""));
    (stem.to_owned(), extension.to_owned())
}

/// Lower case, letters and digits only, so "My Game" matches "my_game.exe".
fn normalize(name: &str) -> String {
    LETTER_OR_DIGIT
        .find_iter(name)
        .flat_map(|part| part.as_str().chars())
        .flat_map(char::to_lowercase)
        .collect()
}

/// The name without its trailing Windows resource qualifiers (`StoreLogo.scale-200`) and one trailing size marker. A marker is
/// a whole common icon size (Game256, icon_48, mvp16x16, Game 150px, icon_512x512@2x), a scale (@2x, @1.5x) or a size word
/// (Game_large, GameHD).
///
/// Numbers that are only partly a size are kept: zero-padded indexes (Lamp.016, QX016), years (Cerulyn2016), versions
/// (Game-1.16) and the second half of a resolution (1280x1024).
fn without_size_marker(name: &str) -> &str {
    let name = RESOURCE_QUALIFIERS
        .find(name)
        .map_or(name, |qualifiers| &name[..qualifiers.start()]);
    name.char_indices()
        .map(|(start, _)| name.split_at(start))
        .find(|(before, end)| is_size_marker(before, end))
        .map_or(name, |(before, _)| before)
}

fn is_size_marker(before: &str, end: &str) -> bool {
    let is_size = |text: &str| {
        SIZE.captures(text).is_some_and(|size| {
            // 1280x1024 is a resolution, 256x256 a size.
            size.get(2).is_none_or(|height| height.as_str() == &size[1])
        })
    };
    if let Some(after_separator) = end.strip_prefix([' ', '_', '-']) {
        return is_size(after_separator)
            || SIZE_WORDS
                .iter()
                .any(|word| after_separator.eq_ignore_ascii_case(word));
    }
    // After a digit, a dot is a version's or an index's.
    if let Some(after_dot) = end.strip_prefix('.') {
        return !ENDS_WITH_DIGIT.is_match(before) && is_size(after_dot);
    }
    if SCALE.is_match(end) {
        return true;
    }
    if is_size(end) {
        return ENDS_WITH_LETTER.is_match(before) && !ENDS_WITH_RESOLUTION.is_match(before);
    }
    ENDS_WITH_LOWERCASE.is_match(before) && SIZE_WORDS.contains(&end)
}

/// Whether the name's last word is a generic icon word: icon.png, app_icon.png, GameLogo.png, AppIcon.ico. The word inside
/// another one (lexicon, iconbg) or followed by more (IconSet, BuffIcon_01, logo_white) doesn't count.
fn has_generic_icon_name(name: &str) -> bool {
    let mut last_word = "";
    let mut rest = name;
    while let Some(first) = rest.chars().next() {
        let Some(word) = WORD.captures(rest) else {
            rest = &rest[first.len_utf8()..];
            continue;
        };
        let mut end = word[0].len();
        // A run of capitals leaves its last one to the word it starts: HTMLIcon is HTML, Icon.
        if let Some(capitals) = word.get(1)
            && STARTS_WITH_LOWERCASE.is_match(&rest[end..])
        {
            let last = capitals.as_str().chars().next_back();
            end -= last.map_or(0, char::len_utf8);
        }
        (last_word, rest) = rest.split_at(end);
    }
    GENERIC_ICON_NAMES.contains(&last_word.to_lowercase().as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rank(file: &str, folders: &[&str], product_name: Option<&str>) -> u8 {
        let folders: Vec<String> = folders.iter().map(|name| (*name).to_owned()).collect();
        let hints = NameHints {
            trust_size_marker: true,
            product_name,
        };
        FolderNames::new(&folders).rank(Path::new(file), hints)
    }

    #[test]
    fn names_are_compared_without_case_or_punctuation() {
        for (file, expected) in [
            (r"C:\Games\Halda\Halda.exe", 0),
            (r"C:\Games\Halda\halda_launcher.exe", 1),
            (r"C:\Games\Halda\icon.png", 1),
            (r"C:\Games\Halda\GameLogo.png", 1),
            (r"C:\Games\Halda\Engine.exe", 2),
            (r"C:\Games\Halda\hd.exe", 2),
        ] {
            assert_eq!(rank(file, &["Halda"], None), expected, "{file}");
        }
        let release = rank(r"C:\Tools\Release\Tools.exe", &["Release", "Tools"], None);
        assert_eq!(release, 0);
    }

    /// Cases modelled on how games and apps name their files.
    #[test]
    fn size_markers_dont_count_against_a_picture() {
        for (file, folder, expected) in [
            (r"Native\kMapViewer.bmp", "kMapViewer", 0),
            (r"Native\kMapViewer256.bmp", "kMapViewer", 0),
            (r"Native\kMapViewer16.bmp", "kMapViewer", 0),
            (r"static\cobalt_128.ico", "Cobalt Archive - AB Set", 1),
            (r"v2\BeamRunner64.exe", "BeamRunner", 1),
            (r"VORN 64\VORN64.exe", "VORN", 1),
            (r"VORN 64\VORN64.exe", "VORN 64", 0),
            ("Lighthouse47_256.png", "Lighthouse 47", 0),
            ("Cerulyn@2x.png", "Cerulyn", 0),
            ("Cerulyn@1.5x.png", "Cerulyn", 0),
            ("Cerulyn_256x256.png", "Cerulyn", 0),
            ("Cerulyn 150px.png", "Cerulyn", 0),
            ("CerulynHD.png", "Cerulyn", 0),
            ("Cerulyn_large.png", "Cerulyn", 0),
            ("Cerulyn-1.16.png", "Cerulyn", 1),
            ("Cerulyn_016.png", "Cerulyn", 1),
            ("Cerulyn2016.png", "Cerulyn", 1),
            ("Cerulyn_1280x1024.jpg", "Cerulyn", 1),
            (r"Assets\icon_256.png", "QXRT Juggler", 1),
            (r"icons\256x256.png", "jotbarn", 2),
            (r"Dark\Fox78.jpg", "SoundFox", 2),
        ] {
            assert_eq!(rank(file, &[folder], None), expected, "{file} in {folder}");
        }
    }

    #[test]
    fn only_a_whole_trailing_size_is_removed() {
        for (name, expected) in [
            ("kMapViewer256", "kMapViewer"),
            ("icon200", "icon"),
            ("icon_512x512@2x", "icon"),
            ("StoreLogo.scale-200", "StoreLogo"),
            ("150x150Logo.scale-100_contrast-white", "150x150Logo"),
            ("mvp16x16", "mvp"),
            ("icon_48", "icon"),
            ("Game 150px", "Game"),
            ("nolvra-file-icon@2x", "nolvra-file-icon"),
            ("MarkerHi@1.25x", "MarkerHi"),
            ("WinBlendLogoSmall", "WinBlendLogo"),
            ("Game-HD", "Game"),
            ("Item.Tool.Lamp.016", "Item.Tool.Lamp.016"),
            ("QX016", "QX016"),
            ("Cerulyn2016", "Cerulyn2016"),
            ("Game-1.16", "Game-1.16"),
            ("nebulette_1280x1024", "nebulette_1280x1024"),
            ("export128x64", "export128x64"),
            ("DotViewerMini", "DotViewerMini"),
        ] {
            assert_eq!(without_size_marker(name), expected);
        }
    }

    #[test]
    fn product_name_counts_only_when_it_is_the_folders() {
        for (product, expected) in [
            (Some("Mossworks-Plus"), 1),
            (Some("MOSSWORKS PLUS"), 1),
            (Some("Mossworks"), 2),
            (Some("Velmorra Crash Dump Utility"), 2),
            (None, 2),
        ] {
            let found = rank("MossMan.exe", &["Mossworks-Plus"], product);
            assert_eq!(found, expected, "{product:?}");
        }
    }

    #[test]
    fn generic_icon_word_counts_only_as_the_last_word() {
        for (file, expected) in [
            ("app_icon.png", 1),
            ("AppIcon.png", 1),
            ("APPICON.ICO", 1),
            ("Game_Icon@2x.png", 1),
            ("HTMLIcon.png", 1),
            ("lexicon.png", 2),
            ("iconbg.png", 2),
            ("IconSet.png", 2),
            ("BuffIcon_01.png", 2),
            ("ItemIcons.png", 2),
            ("logo_white.png", 2),
            ("logout.png", 2),
            ("favicon.ico", 1),
            ("icon_512x512@2x.png", 1),
            ("StoreLogo.scale-200.png", 1),
            ("Square44x44Logo.targetsize-256.png", 1),
            ("Square44x44Logo.altform-unplated_targetsize-256.png", 1),
            ("icon游戏.png", 2),
            ("游戏icon.png", 1),
            ("logo_英文.webp", 2),
        ] {
            assert_eq!(rank(file, &["Halda"], None), expected, "{file}");
        }
    }
}
