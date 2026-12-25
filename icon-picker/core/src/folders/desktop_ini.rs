//! A folder's `desktop.ini`, read and written in the file's own encoding, keeping every line it doesn't touch.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::ptr;
use std::sync::LazyLock;

use regex::Regex;
use windows_sys::Win32::Globalization::{CP_ACP, MultiByteToWideChar, WideCharToMultiByte};
use windows_sys::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_SYSTEM};

use super::files::delete_hidden_file;
use crate::win32;

static SHELL_CLASS_INFO_HEADER: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?i)^\s*\[\s*\.ShellClassInfo\s*\]\s*$"));
static SECTION_HEADER: LazyLock<Regex> = LazyLock::new(|| pattern(r"^\s*\["));
static ICON_SETTING: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?i)^\s*(IconResource|IconFile)\s*=\s*(.*\S)\s*$"));
static ICON_KEY: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?i)^\s*(IconResource|IconFile|IconIndex)\s*="));

fn pattern(text: &str) -> Regex {
    Regex::new(text).expect("the pattern is valid")
}

/// How a `desktop.ini` is stored. Without a byte order mark it uses the system's ANSI code page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextEncoding {
    Ansi,
    Utf8WithMark,
    Utf16LittleEndian,
    Utf16BigEndian,
}

/// An icon setting read from the `[.ShellClassInfo]` section.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IconSetting {
    /// `IconResource`, or the older `IconFile`, as written.
    pub key: String,
    pub value: String,
}

#[derive(Debug)]
pub struct DesktopIni {
    path: PathBuf,
    lines: Vec<String>,
    encoding: TextEncoding,
}

impl DesktopIni {
    pub const FILE_NAME: &str = "desktop.ini";

    /// The folder's `desktop.ini`; without one, an empty file that would be saved as UTF-16, since Explorer writes later
    /// settings back in the file's own encoding and UTF-16 keeps non-English text intact.
    pub fn read(folder: &Path) -> io::Result<Self> {
        let path = folder.join(Self::FILE_NAME);
        if !path.is_file() {
            return Ok(Self {
                path,
                lines: Vec::new(),
                encoding: TextEncoding::Utf16LittleEndian,
            });
        }
        let (text, encoding) = decode(&fs::read(&path)?);
        let lines = text
            .split('\n')
            .map(|line| line.strip_suffix('\r').unwrap_or(line).to_owned())
            .collect();
        Ok(Self {
            path,
            lines,
            encoding,
        })
    }

    pub fn encoding(&self) -> TextEncoding {
        self.encoding
    }

    pub fn lines(&self) -> &[String] {
        &self.lines
    }

    /// Whether any line has text, so the file is worth keeping.
    pub fn has_content(&self) -> bool {
        self.lines.iter().any(|line| !line.trim().is_empty())
    }

    /// The folder's custom icon setting, or none when it uses the default folder icon.
    pub fn icon_setting(&self) -> Option<IconSetting> {
        self.section_lines()?.iter().find_map(|line| {
            let parts = ICON_SETTING.captures(line)?;
            Some(IconSetting {
                key: parts[1].to_owned(),
                value: parts[2].to_owned(),
            })
        })
    }

    /// A value from the `[.ShellClassInfo]` section.
    pub fn value(&self, key: &str) -> Option<&str> {
        self.section_lines()?.iter().find_map(|line| {
            let (name, value) = line.split_once('=')?;
            name.trim().eq_ignore_ascii_case(key).then(|| value.trim())
        })
    }

    /// Replaces any icon setting with `IconResource=value`, creating the section when there is none.
    pub fn set_icon_resource(&mut self, value: &str) {
        let icon_line = format!("IconResource={value}");
        match self.section() {
            None => {
                self.lines
                    .splice(0..0, ["[.ShellClassInfo]".to_owned(), icon_line]);
            }
            Some((header, end)) => {
                self.remove_icon_lines(header, end);
                self.lines.insert(header + 1, icon_line);
            }
        }
    }

    /// Removes every icon setting and keeps the other settings. Returns whether anything was removed.
    pub fn remove_icon_settings(&mut self) -> bool {
        let Some((header, end)) = self.section() else {
            return false;
        };
        let removed = self.remove_icon_lines(header, end);
        if removed == 0 {
            return false;
        }
        let end = end - removed;
        if self.lines[header + 1..end]
            .iter()
            .all(|line| line.trim().is_empty())
        {
            self.lines.drain(header..end);
        }
        true
    }

    pub fn save(&mut self) -> io::Result<()> {
        while self.lines.last().is_some_and(|line| line.trim().is_empty()) {
            self.lines.pop();
        }
        // Hidden files can't be overwritten, so the attributes are cleared first and put back after.
        if self.path.is_file() {
            win32::clear_attributes(&self.path)?;
        }
        let text = self.lines.join("\r\n") + "\r\n";
        fs::write(&self.path, encode(&text, self.encoding)?)?;
        win32::set_attributes(&self.path, FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM)
    }

    pub fn delete(&self) -> io::Result<()> {
        delete_hidden_file(&self.path)
    }

    fn remove_icon_lines(&mut self, header: usize, end: usize) -> usize {
        let before = self.lines.len();
        let mut index = 0;
        self.lines.retain(|line| {
            let is_in_section = index > header && index < end;
            index += 1;
            !(is_in_section && ICON_KEY.is_match(line))
        });
        before - self.lines.len()
    }

    fn section_lines(&self) -> Option<&[String]> {
        self.section()
            .map(|(header, end)| &self.lines[header + 1..end])
    }

    /// The `[.ShellClassInfo]` section's header line, and the line after its last.
    fn section(&self) -> Option<(usize, usize)> {
        let header = self
            .lines
            .iter()
            .position(|line| SHELL_CLASS_INFO_HEADER.is_match(line))?;
        let end = self.lines[header + 1..]
            .iter()
            .position(|line| SECTION_HEADER.is_match(line))
            .map_or(self.lines.len(), |offset| header + 1 + offset);
        Some((header, end))
    }
}

/// The text of a settings file: in the system's ANSI code page unless a byte order mark says otherwise.
pub(crate) fn decode_text(bytes: &[u8]) -> String {
    decode(bytes).0
}

fn decode(bytes: &[u8]) -> (String, TextEncoding) {
    let units = |bytes: &[u8], read: fn([u8; 2]) -> u16| -> Vec<u16> {
        bytes.as_chunks().0.iter().map(|pair| read(*pair)).collect()
    };
    match bytes {
        [0xEF, 0xBB, 0xBF, text @ ..] => (
            String::from_utf8_lossy(text).into_owned(),
            TextEncoding::Utf8WithMark,
        ),
        [0xFF, 0xFE, text @ ..] => (
            String::from_utf16_lossy(&units(text, u16::from_le_bytes)),
            TextEncoding::Utf16LittleEndian,
        ),
        [0xFE, 0xFF, text @ ..] => (
            String::from_utf16_lossy(&units(text, u16::from_be_bytes)),
            TextEncoding::Utf16BigEndian,
        ),
        text => (decode_ansi(text), TextEncoding::Ansi),
    }
}

fn encode(text: &str, encoding: TextEncoding) -> io::Result<Vec<u8>> {
    Ok(match encoding {
        TextEncoding::Ansi => encode_ansi(text)?,
        TextEncoding::Utf8WithMark => [&[0xEF, 0xBB, 0xBF], text.as_bytes()].concat(),
        TextEncoding::Utf16LittleEndian => [0xFF, 0xFE]
            .into_iter()
            .chain(text.encode_utf16().flat_map(u16::to_le_bytes))
            .collect(),
        TextEncoding::Utf16BigEndian => [0xFE, 0xFF]
            .into_iter()
            .chain(text.encode_utf16().flat_map(u16::to_be_bytes))
            .collect(),
    })
}

/// Text in the system's ANSI code page, read by Windows itself so it matches what Explorer sees.
fn decode_ansi(bytes: &[u8]) -> String {
    let Ok(length) = i32::try_from(bytes.len()) else {
        return String::new();
    };
    if length == 0 {
        return String::new();
    }
    // SAFETY: the first call only measures; the second writes at most `needed` units into a buffer of that size.
    let units = unsafe {
        let needed = MultiByteToWideChar(CP_ACP, 0, bytes.as_ptr(), length, ptr::null_mut(), 0);
        let mut units = vec![0u16; usize::try_from(needed).unwrap_or(0)];
        MultiByteToWideChar(
            CP_ACP,
            0,
            bytes.as_ptr(),
            length,
            units.as_mut_ptr(),
            needed,
        );
        units
    };
    String::from_utf16_lossy(&units)
}

fn encode_ansi(text: &str) -> io::Result<Vec<u8>> {
    let units: Vec<u16> = text.encode_utf16().collect();
    let length = i32::try_from(units.len())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "desktop.ini is too long"))?;
    // SAFETY: as in `decode_ansi`; the default character arguments may be null.
    let bytes = unsafe {
        let measure = |output: *mut u8, room: i32| {
            WideCharToMultiByte(
                CP_ACP,
                0,
                units.as_ptr(),
                length,
                output,
                room,
                ptr::null(),
                ptr::null_mut(),
            )
        };
        let needed = measure(ptr::null_mut(), 0);
        let mut bytes = vec![0u8; usize::try_from(needed).unwrap_or(0)];
        if measure(bytes.as_mut_ptr(), needed) == 0 {
            return Err(io::Error::last_os_error());
        }
        bytes
    };
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_ini(folder: &Path, content: &[u8]) {
        fs::write(folder.join(DesktopIni::FILE_NAME), content).unwrap();
    }

    #[test]
    fn missing_file_is_empty_utf16() {
        let folder = tempfile::tempdir().unwrap();

        let ini = DesktopIni::read(folder.path()).unwrap();

        assert!(!ini.has_content());
        assert_eq!(ini.encoding(), TextEncoding::Utf16LittleEndian);
        assert_eq!(ini.icon_setting(), None);
    }

    #[test]
    fn utf16_file_keeps_its_encoding_and_other_settings() {
        let folder = tempfile::tempdir().unwrap();
        let before = "[.ShellClassInfo]\r\nLocalizedResourceName=Jeux vidéo\r\nIconFile=C:\\old.ico\r\nIconIndex=2\r\n[ViewState]\r\nMode=\r\n";
        write_ini(
            folder.path(),
            &encode(before, TextEncoding::Utf16LittleEndian).unwrap(),
        );

        let mut ini = DesktopIni::read(folder.path()).unwrap();
        ini.set_icon_resource("folder-icon.ico,0");
        ini.save().unwrap();

        let path = folder.path().join(DesktopIni::FILE_NAME);
        let after = "[.ShellClassInfo]\r\nIconResource=folder-icon.ico,0\r\nLocalizedResourceName=Jeux vidéo\r\n[ViewState]\r\nMode=\r\n";
        let bytes = fs::read(&path).unwrap();
        assert_eq!(bytes[..2], [0xFF, 0xFE]);
        assert_eq!(
            bytes,
            encode(after, TextEncoding::Utf16LittleEndian).unwrap()
        );
        let expected = FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM;
        assert_eq!(win32::attributes(&path).unwrap() & expected, expected);
    }

    #[test]
    fn ansi_file_keeps_its_accented_bytes() {
        let folder = tempfile::tempdir().unwrap();
        let ansi = |text: &str| encode(text, TextEncoding::Ansi).unwrap();
        write_ini(
            folder.path(),
            &ansi("[.ShellClassInfo]\r\nInfoTip=Créé\r\n"),
        );

        let mut ini = DesktopIni::read(folder.path()).unwrap();
        assert_eq!(ini.encoding(), TextEncoding::Ansi);
        ini.set_icon_resource("folder-icon.ico,0");
        ini.save().unwrap();

        assert_eq!(
            fs::read(folder.path().join(DesktopIni::FILE_NAME)).unwrap(),
            ansi("[.ShellClassInfo]\r\nIconResource=folder-icon.ico,0\r\nInfoTip=Créé\r\n")
        );
    }

    #[test]
    fn file_without_the_section_gets_it_at_the_top() {
        let folder = tempfile::tempdir().unwrap();
        write_ini(folder.path(), b"[ViewState]\r\nMode=\r\n");

        let mut ini = DesktopIni::read(folder.path()).unwrap();
        ini.set_icon_resource("bin\\Game.exe,0");

        assert_eq!(
            ini.lines(),
            [
                "[.ShellClassInfo]",
                "IconResource=bin\\Game.exe,0",
                "[ViewState]",
                "Mode=",
                ""
            ]
        );
        assert_eq!(
            ini.icon_setting(),
            Some(IconSetting {
                key: "IconResource".into(),
                value: "bin\\Game.exe,0".into()
            })
        );
    }

    #[test]
    fn removing_the_icon_drops_the_empty_section() {
        let folder = tempfile::tempdir().unwrap();
        write_ini(
            folder.path(),
            b"[.ShellClassInfo]\r\nIconFile=x.ico\r\nIconIndex=0\r\n[ViewState]\r\nMode=\r\n",
        );

        let mut ini = DesktopIni::read(folder.path()).unwrap();

        assert!(ini.remove_icon_settings());
        assert_eq!(ini.lines(), ["[ViewState]", "Mode=", ""]);
        assert!(!ini.remove_icon_settings());
    }
}
