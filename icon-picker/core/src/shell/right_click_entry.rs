//! "Pick Folder Icon…" when right-clicking a folder, the empty space inside one, or a drive. It is the user's own (under
//! `HKEY_CURRENT_USER`), so it takes no administrator rights. On Windows 11 it sits under "Show more options".

use std::io;
use std::path::{Path, PathBuf};
use std::ptr;

use serde::Serialize;
use ts_rs::TS;
use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_MORE_DATA, ERROR_SUCCESS};
use windows_sys::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteTreeW, RegGetValueW, RegSetKeyValueW,
};

use crate::win32::wide_text;

/// Explorer shows it, not the UI, so it isn't in strings.ts.
const LABEL: &str = "Pick Folder Icon…";
const RELEASED_APP_NAME: &str = "Icon Picker";

const CLASSES_KEY: &str = r"Software\Classes";
/// Names a key of the user's to write to instead, so a test never touches the entries of whoever runs it.
const CLASSES_KEY_VARIABLE: &str = "ICON_PICKER_CLASSES_KEY";

/// Folders, the empty space inside one, and drives.
const PLACES: [&str; 3] = ["Directory", r"Directory\Background", "Drive"];

/// Where the WinUI app's program was, below the folder it was unzipped to.
const PREVIOUS_PROGRAM: &str = r"lib\IconPicker.exe";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase", tag = "state")]
#[ts(export)]
pub enum RightClickEntryState {
    Off,
    On,
    /// It opens another copy of the app, or only part of it is there.
    Elsewhere {
        program: String,
    },
}

/// The entry of one copy of the app.
#[derive(Debug, Clone)]
pub struct RightClickEntry {
    classes_key: String,
    /// The entry's name in the registry. A development build has another than the released app's.
    name: String,
    label: String,
    program: PathBuf,
    app_root: PathBuf,
}

impl RightClickEntry {
    /// The entry of the running app, called `app_name` and unzipped or installed to `app_root`.
    pub fn of_this_app(app_name: &str, app_root: &Path) -> io::Result<Self> {
        let classes_key = std::env::var(CLASSES_KEY_VARIABLE);
        Ok(Self::new(
            classes_key.as_deref().unwrap_or(CLASSES_KEY),
            app_name,
            &std::env::current_exe()?,
            app_root,
        ))
    }

    pub fn new(classes_key: &str, app_name: &str, program: &Path, app_root: &Path) -> Self {
        Self {
            classes_key: classes_key.to_owned(),
            name: app_name.replace(' ', ""),
            // Both can be in the same menu.
            label: if app_name == RELEASED_APP_NAME {
                LABEL.to_owned()
            } else {
                format!("{LABEL} ({app_name})")
            },
            program: program.to_path_buf(),
            app_root: app_root.to_path_buf(),
        }
    }

    pub fn state(&self) -> io::Result<RightClickEntryState> {
        let commands = self.commands()?;
        let mut present = commands.iter().flatten();
        let Some(first) = present.next() else {
            return Ok(RightClickEntryState::Off);
        };
        if commands.iter().all(|command| self.is_ours(command)) {
            return Ok(RightClickEntryState::On);
        }
        let other = present.find(|command| !self.opens_this_copy(command));
        let shown = if self.opens_this_copy(first) {
            other.unwrap_or(first)
        } else {
            first
        };
        Ok(RightClickEntryState::Elsewhere {
            program: program_of(shown).to_owned(),
        })
    }

    /// Adds the entry, or points it at this copy of the app.
    pub fn turn_on(&self) -> io::Result<()> {
        let icon = format!("{},0", self.program.display());
        for place in PLACES {
            let key = self.key(place);
            write_text(&key, "", &self.label)?;
            write_text(&key, "Icon", &icon)?;
            write_text(&format!(r"{key}\command"), "", &self.own_command())?;
        }
        Ok(())
    }

    pub fn turn_off(&self) -> io::Result<()> {
        PLACES
            .iter()
            .try_for_each(|place| delete_key(&self.key(place)))
    }

    /// Takes the entry away where it opens this copy, or the one this copy replaced, and leaves another copy's alone. Gives
    /// whether there was one.
    pub fn turn_off_own(&self) -> io::Result<bool> {
        let mut was_on = false;
        for (place, command) in PLACES.iter().zip(self.commands()?) {
            let is_own = command.is_some_and(|command| {
                self.opens_this_copy(&command) || self.opens_previous_copy(&command)
            });
            if is_own {
                delete_key(&self.key(place))?;
                was_on = true;
            }
        }
        Ok(was_on)
    }

    /// Points an entry at this copy when it can't work any more: it opens the program this copy replaced, or one that is
    /// gone. An entry that opens another copy still there stays as it is. Gives whether it changed.
    pub fn repair(&self) -> io::Result<bool> {
        let commands = self.commands()?;
        let is_broken = |command: &String| {
            self.opens_previous_copy(command) || !Path::new(program_of(command)).is_file()
        };
        let mut others = commands
            .iter()
            .flatten()
            .filter(|command| !self.opens_this_copy(command))
            .peekable();
        let needs_repair = others.peek().is_some() && others.all(is_broken);
        if needs_repair {
            self.turn_on()?;
        }
        Ok(needs_repair)
    }

    fn key(&self, place: &str) -> String {
        format!(r"{}\{place}\shell\{}", self.classes_key, self.name)
    }

    /// `%V` is the folder, the folder whose empty space was clicked, or the drive.
    fn own_command(&self) -> String {
        format!(r#""{}" "%V""#, self.program.display())
    }

    /// The command of each place, none where the entry isn't.
    fn commands(&self) -> io::Result<Vec<Option<String>>> {
        PLACES
            .iter()
            .map(|place| read_text(&format!(r"{}\command", self.key(place)), ""))
            .collect()
    }

    fn is_ours(&self, command: &Option<String>) -> bool {
        command
            .as_ref()
            .is_some_and(|command| command.eq_ignore_ascii_case(&self.own_command()))
    }

    fn opens_this_copy(&self, command: &str) -> bool {
        is_same_path(program_of(command), &self.program)
    }

    fn opens_previous_copy(&self, command: &str) -> bool {
        is_same_path(program_of(command), &self.app_root.join(PREVIOUS_PROGRAM))
    }
}

/// The program a command starts: its first part, in quotes or up to a space.
fn program_of(command: &str) -> &str {
    let command = command.trim();
    match command.strip_prefix('"') {
        Some(quoted) => quoted.split('"').next().unwrap_or(quoted),
        None => command.split(' ').next().unwrap_or(command),
    }
}

fn is_same_path(first: &str, second: &Path) -> bool {
    first.to_lowercase() == second.to_string_lossy().to_lowercase()
}

/// An empty `name` is the key's default value. None when the key or the value isn't there.
fn read_text(key: &str, name: &str) -> io::Result<Option<String>> {
    let (key, name) = (wide_text(key), wide_text(name));
    let mut buffer = vec![0u16; 1024];
    loop {
        let mut size = size_of_val(buffer.as_slice()) as u32;
        // SAFETY: the texts are NUL-terminated, and the buffer's size in bytes goes along with it.
        let result = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                RRF_RT_REG_SZ,
                ptr::null_mut(),
                buffer.as_mut_ptr().cast(),
                &mut size,
            )
        };
        match result {
            ERROR_SUCCESS => {
                let length = buffer.iter().position(|unit| *unit == 0);
                let text = &buffer[..length.unwrap_or(buffer.len())];
                return Ok(Some(String::from_utf16_lossy(text)));
            }
            ERROR_FILE_NOT_FOUND => return Ok(None),
            ERROR_MORE_DATA => buffer.resize(buffer.len() * 2, 0),
            error => return Err(io::Error::from_raw_os_error(error.cast_signed())),
        }
    }
}

/// Makes the key when it isn't there.
fn write_text(key: &str, name: &str, text: &str) -> io::Result<()> {
    let text = wide_text(text);
    // SAFETY: the texts are NUL-terminated, and the value's size in bytes goes along with it.
    let result = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            wide_text(key).as_ptr(),
            wide_text(name).as_ptr(),
            REG_SZ,
            text.as_ptr().cast(),
            size_of_val(text.as_slice()) as u32,
        )
    };
    check(result)
}

/// Deletes a key and everything below it. One that isn't there is fine.
fn delete_key(key: &str) -> io::Result<()> {
    // SAFETY: the text is NUL-terminated and outlives the call.
    match unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, wide_text(key).as_ptr()) } {
        ERROR_FILE_NOT_FOUND => Ok(()),
        result => check(result),
    }
}

fn check(result: u32) -> io::Result<()> {
    match result {
        ERROR_SUCCESS => Ok(()),
        error => Err(io::Error::from_raw_os_error(error.cast_signed())),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tempfile::TempDir;

    use super::*;
    use crate::storage::new_id;

    /// A key of the test's own, deleted when it ends.
    struct TestKey(String);

    impl TestKey {
        fn new() -> Self {
            Self(format!(r"Software\Icon Picker Tests {}", new_id()))
        }
    }

    impl Drop for TestKey {
        fn drop(&mut self) {
            delete_key(&self.0).unwrap();
        }
    }

    /// A folder with a program in it, and that program's entry.
    fn copy_of_app(key: &TestKey) -> (TempDir, RightClickEntry) {
        let root = tempfile::tempdir().unwrap();
        let program = root.path().join("IconPicker.exe");
        fs::write(&program, "").unwrap();
        let entry = RightClickEntry::new(&key.0, "Icon Picker", &program, root.path());
        (root, entry)
    }

    /// The entry as the WinUI app writes it.
    fn register_previous(key: &TestKey, root: &Path) {
        let program = root.join(PREVIOUS_PROGRAM);
        fs::create_dir(root.join("lib")).unwrap();
        fs::write(&program, "").unwrap();
        RightClickEntry::new(&key.0, "Icon Picker", &program, root)
            .turn_on()
            .unwrap();
    }

    #[test]
    fn turns_on_and_off() {
        let key = TestKey::new();
        let (_root, entry) = copy_of_app(&key);
        assert_eq!(entry.state().unwrap(), RightClickEntryState::Off);
        entry.turn_off().unwrap();

        entry.turn_on().unwrap();

        assert_eq!(entry.state().unwrap(), RightClickEntryState::On);
        let program = entry.program.display();
        for place in ["Directory", r"Directory\Background", "Drive"] {
            let verb = format!(r"{}\{place}\shell\IconPicker", key.0);
            let read = |key: &str, name| read_text(key, name).unwrap().unwrap();
            assert_eq!(read(&verb, ""), "Pick Folder Icon…");
            assert_eq!(read(&verb, "Icon"), format!("{program},0"));
            let command = read(&format!(r"{verb}\command"), "");
            assert_eq!(command, format!(r#""{program}" "%V""#));
        }

        entry.turn_off().unwrap();
        assert_eq!(entry.state().unwrap(), RightClickEntryState::Off);
    }

    #[test]
    fn entry_of_a_development_build_stands_beside_the_released_one() {
        let key = TestKey::new();
        let (root, released) = copy_of_app(&key);
        let program = root.path().join("IconPickerDevelopment.exe");
        let name = "Icon Picker Development";
        let development = RightClickEntry::new(&key.0, name, &program, root.path());
        released.turn_on().unwrap();
        development.turn_on().unwrap();

        let label = read_text(&development.key("Drive"), "").unwrap();
        let expected = "Pick Folder Icon… (Icon Picker Development)";
        assert_eq!(label.as_deref(), Some(expected));
        development.turn_off().unwrap();
        assert_eq!(released.state().unwrap(), RightClickEntryState::On);
    }

    #[test]
    fn entry_left_by_the_previous_version_is_repaired() {
        let key = TestKey::new();
        let (root, entry) = copy_of_app(&key);
        assert!(!entry.repair().unwrap(), "there is nothing to repair");
        assert_eq!(entry.state().unwrap(), RightClickEntryState::Off);

        // Still there, until the app clears it away.
        register_previous(&key, root.path());
        assert!(entry.repair().unwrap());
        assert_eq!(entry.state().unwrap(), RightClickEntryState::On);
        assert!(!entry.repair().unwrap());
    }

    #[test]
    fn entry_of_another_copy_is_only_repaired_once_that_copy_is_gone() {
        let key = TestKey::new();
        let (_root, entry) = copy_of_app(&key);
        let (other_root, _) = copy_of_app(&key);
        register_previous(&key, other_root.path());
        let program = other_root.path().join(PREVIOUS_PROGRAM);
        let elsewhere = RightClickEntryState::Elsewhere {
            program: program.to_string_lossy().into_owned(),
        };

        assert!(!entry.repair().unwrap());
        assert!(!entry.turn_off_own().unwrap());
        assert_eq!(entry.state().unwrap(), elsewhere);

        fs::remove_file(program).unwrap();
        assert!(entry.repair().unwrap());
        assert_eq!(entry.state().unwrap(), RightClickEntryState::On);
    }

    #[test]
    fn partial_entry_is_said_to_be_elsewhere() {
        let key = TestKey::new();
        let (_root, entry) = copy_of_app(&key);
        entry.turn_on().unwrap();
        delete_key(&entry.key("Drive")).unwrap();

        let program = entry.program.to_string_lossy().into_owned();
        let state = entry.state().unwrap();
        assert_eq!(state, RightClickEntryState::Elsewhere { program });
        assert!(!entry.repair().unwrap());
        assert!(entry.turn_off_own().unwrap());
        assert_eq!(entry.state().unwrap(), RightClickEntryState::Off);
        assert!(!entry.turn_off_own().unwrap());
    }

    #[test]
    fn uninstalling_takes_the_entry_of_the_version_it_replaced() {
        let key = TestKey::new();
        let (root, entry) = copy_of_app(&key);
        register_previous(&key, root.path());
        assert!(entry.turn_off_own().unwrap());
        assert_eq!(entry.state().unwrap(), RightClickEntryState::Off);
    }

    #[test]
    fn program_is_read_from_its_command() {
        assert_eq!(
            program_of(r#""C:\My Apps\App.exe" "%V""#),
            r"C:\My Apps\App.exe"
        );
        assert_eq!(program_of(r"C:\Apps\App.exe %V"), r"C:\Apps\App.exe");
        assert_eq!(program_of(""), "");
    }

    #[test]
    fn long_commands_are_read_whole() {
        let key = TestKey::new();
        let long = "a".repeat(5000);
        write_text(&key.0, "", &long).unwrap();
        assert_eq!(read_text(&key.0, "").unwrap(), Some(long));
    }
}
