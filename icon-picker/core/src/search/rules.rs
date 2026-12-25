//! Which folders are searched and which executables count.

use std::path::Path;
use std::ptr;
use std::sync::LazyLock;

use regex::Regex;
use windows_sys::Win32::Foundation::{ERROR_SUCCESS, LocalFree};
use windows_sys::Win32::Security::Authorization::{
    ConvertSidToStringSidW, GetNamedSecurityInfoW, SE_FILE_OBJECT,
};
use windows_sys::Win32::Security::OWNER_SECURITY_INFORMATION;

use super::listing::{FolderEntry, FolderListing, folder_name};
use crate::win32;

/// Executables that ship next to games and apps but aren't the program itself: names starting with one of these…
const IGNORED_EXE_STARTS: [&str; 12] = [
    "unins",
    "dotnet",
    "unitycrashhandler",
    "bssndrpt",
    "easyanticheat",
    "beservice",
    "qtwebengineprocess",
    "oalinst",
    "physx",
    "dpinst",
    "mbuns",
    "busybox",
];
/// …or holding one of these anywhere.
const IGNORED_EXE_PARTS: [&str; 7] = [
    "install",
    "setup",
    "redist",
    "crashreport",
    "crashhandler",
    "crashpad",
    "updatechecker",
];

/// Never searched, wherever they are: redistributable installers, and developer tools and runtimes, whose many .exe files
/// are internals rather than apps.
const SKIPPED_FOLDERS: [&str; 15] = [
    ".git",
    "node_modules",
    "_CommonRedist",
    "Steamworks Shared",
    "dotnet",
    "Microsoft SDKs",
    "Windows Kits",
    "MSBuild",
    "Microsoft Visual Studio",
    "packs",
    "NuGetPackages",
    "vfs",
    "site-packages",
    "Lib",
    "Scripts",
];

/// Only skipped when looking for icons: a Steam library holds games, never the source of Steam's own icon.
const STEAM_LIBRARY: &str = "steamapps";

/// Skipped at the top of a drive.
const SKIPPED_DRIVE_FOLDERS: [&str; 3] = ["Windows", "Windows.old", "ProgramData"];
const PROGRAM_FILES: [&str; 2] = ["Program Files", "Program Files (x86)"];

/// Owns the folders Windows itself installs in Program Files (Windows Defender, WindowsApps…), which even an administrator
/// can't change.
const TRUSTED_INSTALLER: &str = "S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464";

static BIN_FOLDER: LazyLock<Regex> = LazyLock::new(|| {
    pattern("(?i)^(bin|bin32|bin64|binaries|x64|x86|win32|win64|system|game|application|app)$")
});
static VERSION_FOLDER: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?i)^(v|app-)?\d+(\.\d+)+$"));

fn pattern(text: &str) -> Regex {
    Regex::new(text).expect("the pattern is valid")
}

fn same_name(first: &str, second: &str) -> bool {
    first.eq_ignore_ascii_case(second) || first.to_lowercase() == second.to_lowercase()
}

fn is_one_of(name: &str, names: &[&str]) -> bool {
    names.iter().any(|other| name.eq_ignore_ascii_case(other))
}

pub(super) fn is_ignored_exe(file_name: &str) -> bool {
    let name = file_name.to_lowercase();
    IGNORED_EXE_STARTS
        .iter()
        .any(|start| name.starts_with(start))
        || IGNORED_EXE_PARTS.iter().any(|part| name.contains(part))
}

/// Subfolders whose .exe belongs to the folder above them: `Game\bin\game.exe` gives Game its icon. A subfolder named like
/// its parent counts too (`Game\Game\Binaries\Win64`).
pub(super) fn is_bin_style_folder(name: &str, parent_name: &str) -> bool {
    BIN_FOLDER.is_match(name) || is_version_folder_name(name) || same_name(name, parent_name)
}

/// Version folders used by auto-updating apps: 1.2.3, v1.2, app-1.2.3. A link into one breaks at the next update.
pub(crate) fn is_version_folder_name(name: &str) -> bool {
    VERSION_FOLDER.is_match(name)
}

pub(super) fn is_drive_root(folder: &Path) -> bool {
    folder.parent().is_none()
}

fn is_skipped_folder(folder: &FolderEntry) -> bool {
    if folder.is_link() || folder.is_hidden_system() || is_one_of(&folder.name, &SKIPPED_FOLDERS) {
        return true;
    }
    let Some(parent) = folder.path.parent() else {
        return false;
    };
    if is_drive_root(parent) && is_one_of(&folder.name, &SKIPPED_DRIVE_FOLDERS) {
        return true;
    }
    let is_in_program_files = parent.parent().is_some_and(is_drive_root)
        && is_one_of(&folder_name(parent), &PROGRAM_FILES);
    is_in_program_files
        && (folder.name.eq_ignore_ascii_case("Common Files") || is_owned_by_windows(&folder.path))
}

/// Skipped while looking for icons inside a folder. Repositories are too, once listed.
pub(super) fn is_skipped_candidate_folder(folder: &FolderEntry) -> bool {
    folder.name.eq_ignore_ascii_case(STEAM_LIBRARY) || is_skipped_folder(folder)
}

/// The subfolders worth searching for app folders. At the top of a drive, Users is replaced by each user's
/// `AppData\Local\Programs`, since Downloads and Desktop are full of loose installers.
pub(super) fn folders_to_search(folder: &Path, subfolders: Vec<FolderEntry>) -> Vec<FolderEntry> {
    let is_drive_root = is_drive_root(folder);
    let mut found = Vec::with_capacity(subfolders.len());
    for subfolder in subfolders {
        if is_drive_root && subfolder.name.eq_ignore_ascii_case("Users") {
            let users = FolderListing::read(&subfolder.path).folders.into_iter();
            found.extend(
                users
                    .filter(|user| !user.is_link())
                    .map(|user| user.path.join(r"AppData\Local\Programs"))
                    .filter(|programs| programs.is_dir())
                    .filter_map(|programs| FolderEntry::read(programs).ok()),
            );
        } else if !is_skipped_folder(&subfolder) {
            found.push(subfolder);
        }
    }
    found
}

/// Also true when the owner can't be read, as for WindowsApps.
fn is_owned_by_windows(folder: &Path) -> bool {
    let mut owner = ptr::null_mut();
    let mut descriptor = ptr::null_mut();
    // SAFETY: the path is NUL-terminated; the owner points into the descriptor, which is freed after its last use, as is the
    // NUL-terminated text Windows makes of it.
    unsafe {
        let status = GetNamedSecurityInfoW(
            win32::wide_path(folder).as_ptr(),
            SE_FILE_OBJECT,
            OWNER_SECURITY_INFORMATION,
            &mut owner,
            ptr::null_mut(),
            ptr::null_mut(),
            ptr::null_mut(),
            &mut descriptor,
        );
        if status != ERROR_SUCCESS {
            return true;
        }
        let mut text = ptr::null_mut();
        let is_read = ConvertSidToStringSidW(owner, &mut text) != 0;
        let is_windows = !is_read || {
            let expected = win32::wide_text(TRUSTED_INSTALLER);
            (0..expected.len()).all(|offset| *text.add(offset) == expected[offset])
        };
        if is_read {
            LocalFree(text.cast());
        }
        LocalFree(descriptor);
        is_windows
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(path: &str, attributes: u32) -> FolderEntry {
        FolderEntry {
            path: path.into(),
            name: folder_name(Path::new(path)),
            attributes,
            size: 0,
        }
    }

    #[test]
    fn helpers_are_ignored() {
        for name in [
            "unins000.exe",
            "UnityCrashHandler64.exe",
            "Setup.exe",
            "GameInstaller.exe",
            "EasyAntiCheat_EOS_Setup.exe",
            "busybox64.exe",
        ] {
            assert!(is_ignored_exe(name), "{name}");
        }
        for name in ["Game.exe", "Launcher.exe", "MyPhysX.exe"] {
            assert!(!is_ignored_exe(name), "{name}");
        }
    }

    #[test]
    fn version_folders_have_a_dotted_number() {
        for name in ["1.2.3", "v1.2", "app-1.2.3"] {
            assert!(is_version_folder_name(name), "{name}");
        }
        for name in ["1", "version1", "Data"] {
            assert!(!is_version_folder_name(name), "{name}");
        }
    }

    #[test]
    fn bin_folders_and_the_parents_name_are_bin_style() {
        for name in ["bin", "Binaries", "Win64", "app-2.0.1", "halda"] {
            assert!(is_bin_style_folder(name, "Halda"), "{name}");
        }
        assert!(!is_bin_style_folder("Data", "Halda"));
    }

    #[test]
    fn developer_and_windows_folders_are_skipped() {
        for path in [
            r"D:\Code\node_modules",
            r"C:\Windows",
            r"C:\Program Files\Common Files",
        ] {
            assert!(is_skipped_folder(&entry(path, 0x10)), "{path}");
        }
        for path in [r"D:\Code\Project", r"D:\Code\Windows"] {
            assert!(!is_skipped_folder(&entry(path, 0x10)), "{path}");
        }
        assert!(is_skipped_folder(&entry(r"D:\Link", 0x10 | 0x400)));
        assert!(is_skipped_folder(&entry(r"D:\$Recycle.Bin", 0x10 | 0x6)));
    }

    #[test]
    fn steam_libraries_are_only_skipped_when_looking_for_icons() {
        let library = entry(r"D:\Steam\steamapps", 0x10);
        assert!(!is_skipped_folder(&library));
        assert!(is_skipped_candidate_folder(&library));
    }

    #[test]
    fn windows_own_folders_are_told_by_their_owner() {
        let program_files = std::path::PathBuf::from(std::env::var_os("ProgramFiles").unwrap());
        assert!(is_owned_by_windows(&program_files.join("Windows Defender")));
        assert!(!is_owned_by_windows(tempfile::tempdir().unwrap().path()));
    }
}
