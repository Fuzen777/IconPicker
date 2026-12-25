//! Sorts names as the current app does: by the user's language, ignoring case, through the ICU library Windows ships.

use std::ptr;
use std::sync::LazyLock;

use windows_sys::Win32::Globalization::{
    GetUserDefaultLocaleName, UCOL_SECONDARY, UCollator, ucol_getSortKey, ucol_open,
    ucol_setStrength,
};

/// LOCALE_NAME_MAX_LENGTH.
const LOCALE_NAME_LENGTH: usize = 85;

/// None when Windows can't open it.
static COLLATOR: LazyLock<Option<Collator>> = LazyLock::new(Collator::open);

/// Bytes that sort as the text does. Texts that differ only in case get the same ones.
pub(super) fn sort_key(text: &str) -> Vec<u8> {
    COLLATOR
        .as_ref()
        .and_then(|collator| collator.sort_key(text))
        .unwrap_or_else(|| text.to_lowercase().into_bytes())
}

struct Collator(*mut UCollator);

// SAFETY: ICU's collators can be read from several threads at once, and this one is never changed after `open`.
unsafe impl Send for Collator {}
// SAFETY: as above.
unsafe impl Sync for Collator {}

impl Collator {
    fn open() -> Option<Self> {
        let mut locale = [0u16; LOCALE_NAME_LENGTH];
        // SAFETY: the buffer has the length given; the locale's name is NUL-terminated ASCII, and so is its copy.
        unsafe {
            GetUserDefaultLocaleName(locale.as_mut_ptr(), LOCALE_NAME_LENGTH as i32);
            let locale = locale.map(|unit| u8::try_from(unit).unwrap_or(0));
            let mut status = 0;
            let collator = ucol_open(locale.as_ptr(), &mut status);
            if status > 0 || collator.is_null() {
                return None;
            }
            // Case only counts from the third level on.
            ucol_setStrength(collator, UCOL_SECONDARY);
            Some(Self(collator))
        }
    }

    fn sort_key(&self, text: &str) -> Option<Vec<u8>> {
        let units: Vec<u16> = text.encode_utf16().collect();
        let length = i32::try_from(units.len()).ok()?;
        // SAFETY: the first call only measures; the second writes at most as many bytes as the buffer holds.
        unsafe {
            let needed = ucol_getSortKey(self.0, units.as_ptr(), length, ptr::null_mut(), 0);
            let mut key = vec![0u8; usize::try_from(needed).ok().filter(|size| *size > 0)?];
            ucol_getSortKey(self.0, units.as_ptr(), length, key.as_mut_ptr(), needed);
            Some(key)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_sort_by_language_and_not_by_character_code() {
        let mut names = ["Zorva", "élan", "eclair", "Echo", "_start", "zebra"];
        names.sort_by_cached_key(|name| sort_key(name));

        assert_eq!(
            names,
            ["_start", "Echo", "eclair", "élan", "zebra", "Zorva"]
        );
        assert_eq!(sort_key("GAME"), sort_key("game"));
    }
}
