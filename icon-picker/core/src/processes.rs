//! The programs running now.

use std::ffi::OsString;
use std::io;
use std::os::windows::ffi::OsStringExt;
use std::time::Duration;

use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE, WAIT_OBJECT_0};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows_sys::Win32::System::Threading::{
    OpenProcess, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE, TerminateProcess, WaitForSingleObject,
};

/// The id and exe name of every process.
pub fn list() -> Vec<(u32, OsString)> {
    let mut processes = Vec::new();
    // SAFETY: an all-zero PROCESSENTRY32W is valid once its size is set; the snapshot is closed once.
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return processes;
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut has_entry = Process32FirstW(snapshot, &mut entry) != 0;
        while has_entry {
            let name = entry.szExeFile;
            let length = name.iter().position(|unit| *unit == 0);
            processes.push((
                entry.th32ProcessID,
                OsString::from_wide(&name[..length.unwrap_or(name.len())]),
            ));
            has_entry = Process32NextW(snapshot, &mut entry) != 0;
        }
        CloseHandle(snapshot);
    }
    processes
}

/// The ids of the processes with an exe name in this session: other people signed in have their own.
pub fn in_this_session(exe_name: &str) -> Vec<u32> {
    let session = session_of(std::process::id());
    list()
        .into_iter()
        .filter(|(id, name)| name.eq_ignore_ascii_case(exe_name) && session_of(*id) == session)
        .map(|(id, _)| id)
        .collect()
}

fn session_of(id: u32) -> Option<u32> {
    let mut session = 0;
    // SAFETY: the session is written to a number that outlives the call.
    (unsafe { ProcessIdToSessionId(id, &mut session) } != 0).then_some(session)
}

/// Ends a process at once and waits until it is gone.
pub fn terminate(id: u32, timeout: Duration) -> io::Result<()> {
    // SAFETY: the process handle is closed once.
    unsafe {
        let process = OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, 0, id);
        if process.is_null() {
            return Err(io::Error::last_os_error());
        }
        let result = if TerminateProcess(process, 1) == 0 {
            Err(io::Error::last_os_error())
        } else if WaitForSingleObject(process, timeout.as_millis() as u32) != WAIT_OBJECT_0 {
            Err(io::ErrorKind::TimedOut.into())
        } else {
            Ok(())
        };
        CloseHandle(process);
        result
    }
}

#[cfg(test)]
mod tests {
    use std::process::{Command, Stdio};
    use std::time::Instant;

    use super::*;

    #[test]
    fn process_of_this_session_is_found_and_ended() {
        let mut process = Command::new("ping")
            .args(["-n", "60", "127.0.0.1"])
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        assert!(in_this_session("PING.EXE").contains(&process.id()));

        terminate(process.id(), Duration::from_secs(10)).unwrap();

        assert!(process.try_wait().unwrap().is_some());
        // Windows can list a process for a moment after it has ended.
        let deadline = Instant::now() + Duration::from_secs(10);
        while in_this_session("ping.exe").contains(&process.id()) {
            assert!(
                Instant::now() < deadline,
                "the ended process is still listed"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}
