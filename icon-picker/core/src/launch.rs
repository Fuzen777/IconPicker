//! What the app was started for, read from its command line.

use std::path::{Path, PathBuf};

use windows_sys::Win32::System::Environment::GetCommandLineW;

/// Followed by a job file's path, makes the app run the job and exit without a window.
pub const JOB_SWITCH: &str = "--apply-elevated";

/// Run by the uninstaller: takes away what the app put outside its folder, without a window.
const BEFORE_UNINSTALL_SWITCH: &str = "--before-uninstall";
/// Run by the installer when it took the place of a copy that had the right-click entry on.
const TURN_ON_ENTRY_SWITCH: &str = "--turn-on-right-click-entry";

const DATA_MOVE_SWITCH: &str = "--move-data";
const PORTABLE_TARGET: &str = "portable";
const APP_DATA_TARGET: &str = "appdata";

/// The restart that moves the app's data after the portable setting changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DataMoveRequest {
    /// Into the `Data` folder next to the app, or back to `%LocalAppData%`.
    pub to_portable: bool,
    /// The copy that asked for the restart, which has to have exited before its data moves.
    pub previous_process_id: u32,
}

impl DataMoveRequest {
    /// The command line that restarts the app to move its data.
    pub fn to_arguments(self) -> String {
        let target = if self.to_portable {
            PORTABLE_TARGET
        } else {
            APP_DATA_TARGET
        };
        format!("{DATA_MOVE_SWITCH} {target} {}", self.previous_process_id)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LaunchRequest {
    Home,
    /// A folder to open, made absolute.
    OpenFolder(PathBuf),
    /// Started as the elevated helper, with the job file to run.
    RunElevatedJob(PathBuf),
    MoveData(DataMoveRequest),
    BeforeUninstall,
    TurnOnRightClickEntry,
}

impl LaunchRequest {
    /// What this process was started for.
    pub fn of_this_process() -> Self {
        // SAFETY: Windows gives a NUL-terminated string that lives as long as the process.
        let command_line = unsafe {
            let text = GetCommandLineW();
            let length = (0..).take_while(|offset| *text.add(*offset) != 0).count();
            String::from_utf16_lossy(std::slice::from_raw_parts(text, length))
        };
        Self::parse(&command_line)
    }

    /// Reads a raw command line. The program's path is skipped when it comes first: Windows includes it in some
    /// activations and not in others.
    pub fn parse(command_line: &str) -> Self {
        let arguments = split_command_line(command_line);
        let mut arguments = arguments.iter().map(String::as_str).peekable();
        arguments.next_if(|first| first.to_ascii_lowercase().ends_with(".exe"));
        let Some(first) = arguments.next() else {
            return Self::Home;
        };
        let request = if first.eq_ignore_ascii_case(JOB_SWITCH) {
            arguments.next().map(|job| Self::RunElevatedJob(job.into()))
        } else if first.eq_ignore_ascii_case(DATA_MOVE_SWITCH) {
            parse_data_move(arguments.next(), arguments.next()).map(Self::MoveData)
        } else if first.eq_ignore_ascii_case(BEFORE_UNINSTALL_SWITCH) {
            Some(Self::BeforeUninstall)
        } else if first.eq_ignore_ascii_case(TURN_ON_ENTRY_SWITCH) {
            Some(Self::TurnOnRightClickEntry)
        } else {
            normalize_folder_path(first).map(Self::OpenFolder)
        };
        request.unwrap_or(Self::Home)
    }
}

/// The folder a second launch asks the running copy to open, made absolute from the folder that launch was started in. Its
/// arguments, the program first, were already split the standard way, which leaves `"D:\"` as `D:"`.
pub fn folder_of_second_launch(arguments: &[String], started_in: &Path) -> Option<PathBuf> {
    let argument = arguments.get(1)?.trim().trim_matches('"');
    if argument.is_empty() || argument.starts_with("--") {
        return None;
    }
    normalize_folder_path(&started_in.join(argument).to_string_lossy())
}

/// Makes a folder path absolute, or gives none when it isn't a usable path.
pub fn normalize_folder_path(path: &str) -> Option<PathBuf> {
    let path = path.trim().trim_matches('"').trim();
    if path.is_empty() || path.contains('\0') {
        return None;
    }
    // "C:" alone means C:'s current folder to Windows, not its root.
    if let [letter, b':'] = path.as_bytes()
        && letter.is_ascii_alphabetic()
    {
        return Some(PathBuf::from(format!("{path}\\")));
    }
    std::path::absolute(path).ok()
}

/// Splits on spaces outside quotes. Unlike the standard Windows rules, a backslash never escapes a quote: Explorer passes
/// a drive as `"D:\"`, which the standard rules would read as `D:"`. Quotes can't appear in Windows paths, so nothing is
/// lost.
fn split_command_line(command_line: &str) -> Vec<String> {
    let mut arguments = Vec::new();
    let mut current: Option<String> = None;
    let mut is_inside_quotes = false;
    for character in command_line.chars() {
        if character == '"' {
            is_inside_quotes = !is_inside_quotes;
            current.get_or_insert_default();
        } else if character.is_whitespace() && !is_inside_quotes {
            arguments.extend(current.take());
        } else {
            current.get_or_insert_default().push(character);
        }
    }
    arguments.extend(current);
    arguments
}

fn parse_data_move(target: Option<&str>, process_id: Option<&str>) -> Option<DataMoveRequest> {
    let (target, process_id) = (target?, process_id?);
    let to_portable = target.eq_ignore_ascii_case(PORTABLE_TARGET);
    let is_known = to_portable || target.eq_ignore_ascii_case(APP_DATA_TARGET);
    let is_number = process_id.bytes().all(|byte| byte.is_ascii_digit());
    (is_known && is_number).then_some(DataMoveRequest {
        to_portable,
        previous_process_id: process_id.parse().ok()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(path: &str) -> LaunchRequest {
        LaunchRequest::OpenFolder(path.into())
    }

    #[test]
    fn no_arguments_open_home() {
        for command_line in [r#""C:\Apps\Icon Picker\IconPicker.exe""#, "", "  "] {
            assert_eq!(LaunchRequest::parse(command_line), LaunchRequest::Home);
        }
    }

    #[test]
    fn folder_is_read_with_or_without_the_program_path() {
        let with_program = r#""C:\Apps\Icon Picker\IconPicker.exe" "D:\Games\Some Game""#;
        assert_eq!(
            LaunchRequest::parse(with_program),
            folder(r"D:\Games\Some Game")
        );
        assert_eq!(LaunchRequest::parse(r#""D:\Games""#), folder(r"D:\Games"));
    }

    #[test]
    fn drive_root_keeps_its_backslash() {
        // Explorer's "%V" for a drive gives "D:\", which the standard Windows rules turn into D:".
        for argument in [r#""D:\""#, "D:", r#""D:\.""#] {
            let command_line = format!(r#""C:\Apps\IconPicker.exe" {argument}"#);
            assert_eq!(LaunchRequest::parse(&command_line), folder(r"D:\"));
        }
    }

    #[test]
    fn second_launch_gives_its_folder() {
        let folder_of = |argument: &str| {
            let arguments = ["IconPicker.exe".to_owned(), argument.to_owned()];
            folder_of_second_launch(&arguments, Path::new(r"D:\Games"))
        };
        assert_eq!(folder_of(r"C:\Some Game"), Some(r"C:\Some Game".into()));
        assert_eq!(folder_of("Some Game"), Some(r"D:\Games\Some Game".into()));
        assert_eq!(folder_of("."), Some(r"D:\Games".into()));
        for drive in [r#"E:""#, "E:", r"E:\"] {
            assert_eq!(folder_of(drive), Some(r"E:\".into()));
        }
        assert_eq!(folder_of(""), None);
        assert_eq!(folder_of("--move-data"), None);
        assert_eq!(folder_of_second_launch(&[], Path::new(r"D:\")), None);
    }

    #[test]
    fn elevated_job_gives_its_path() {
        let command_line =
            r#""C:\Apps\IconPicker.exe" --apply-elevated "C:\Data\Icon Picker\jobs\1.json""#;
        assert_eq!(
            LaunchRequest::parse(command_line),
            LaunchRequest::RunElevatedJob(r"C:\Data\Icon Picker\jobs\1.json".into())
        );
        let without_job = "IconPicker.exe --apply-elevated";
        assert_eq!(LaunchRequest::parse(without_job), LaunchRequest::Home);
    }

    #[test]
    fn installer_switches_are_read() {
        let parse = |arguments: &str| LaunchRequest::parse(&format!("IconPicker.exe {arguments}"));
        assert_eq!(parse("--before-uninstall"), LaunchRequest::BeforeUninstall);
        assert_eq!(
            parse("--turn-on-right-click-entry"),
            LaunchRequest::TurnOnRightClickEntry
        );
    }

    #[test]
    fn data_move_reads_back_what_it_writes() {
        for to_portable in [true, false] {
            let request = DataMoveRequest {
                to_portable,
                previous_process_id: 1234,
            };
            let command_line = format!("IconPicker.exe {}", request.to_arguments());
            assert_eq!(
                LaunchRequest::parse(&command_line),
                LaunchRequest::MoveData(request)
            );
        }
        for broken in ["", " portable", " portable +12", " elsewhere 12"] {
            let command_line = format!("IconPicker.exe --move-data{broken}");
            assert_eq!(LaunchRequest::parse(&command_line), LaunchRequest::Home);
        }
    }
}
