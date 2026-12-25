//! Spots anti-cheat shipped with a game, whose online checks may flag a changed exe.

use std::fs;
use std::path::Path;

const SEARCH_DEPTH: usize = 2;

/// File and folder names each anti-cheat ships, matched without case.
const MARKERS: [(&str, &str); 16] = [
    ("EasyAntiCheat", "Easy Anti-Cheat"),
    ("EasyAntiCheat_EOS_Setup.exe", "Easy Anti-Cheat"),
    ("EasyAntiCheat_x64.dll", "Easy Anti-Cheat"),
    ("start_protected_game.exe", "Easy Anti-Cheat"),
    ("BattlEye", "BattlEye"),
    ("BEService.exe", "BattlEye"),
    ("BEService_x64.exe", "BattlEye"),
    ("BEClient_x64.dll", "BattlEye"),
    ("EAAntiCheat.GameServiceLauncher.exe", "EA Anti-Cheat"),
    ("EAAntiCheat.Installer.exe", "EA Anti-Cheat"),
    ("PnkBstrA.exe", "PunkBuster"),
    ("PnkBstrB.exe", "PunkBuster"),
    ("GameGuard", "nProtect GameGuard"),
    ("XIGNCODE", "XIGNCODE3"),
    ("mhyprot2.sys", "mhyprot"),
    ("mhyprot3.sys", "mhyprot"),
];

/// The anti-cheat found in the folder or up to two folders below it.
pub fn detect_anti_cheat(folder: &Path) -> Option<&'static str> {
    detect(folder, 0)
}

fn detect(folder: &Path, depth: usize) -> Option<&'static str> {
    let entries: Vec<_> = fs::read_dir(folder).ok()?.flatten().collect();
    let found = entries.iter().find_map(|entry| {
        let name = entry.file_name();
        MARKERS
            .iter()
            .find(|(marker, _)| name.eq_ignore_ascii_case(marker))
    });
    if let Some((_, product)) = found {
        return Some(product);
    }
    if depth == SEARCH_DEPTH {
        return None;
    }
    // Links aren't folders by this measure, so they aren't followed.
    entries
        .iter()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .find_map(|entry| detect(&entry.path(), depth + 1))
}
