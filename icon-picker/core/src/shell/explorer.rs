//! Restarts Explorer, so it redraws icons it has cached.

use std::io;
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use crate::processes;

const EXE_NAME: &str = "explorer.exe";
const EXIT_TIMEOUT: Duration = Duration::from_secs(10);

/// Windows usually brings the shell back on its own. Starting a second one on top of it would only open a stray window, so
/// Windows gets a moment first.
const RETURN_GRACE_PERIOD: Duration = Duration::from_secs(3);

/// Ends this session's Explorer, closing its windows, and makes sure it comes back. Blocks for a few seconds.
pub fn restart_explorer() -> io::Result<()> {
    for id in processes::in_this_session(EXE_NAME) {
        // Already gone, or not ours to stop: what matters is that Explorer runs afterwards.
        let _ = processes::terminate(id, EXIT_TIMEOUT);
    }
    let deadline = Instant::now() + RETURN_GRACE_PERIOD;
    while processes::in_this_session(EXE_NAME).is_empty() {
        if Instant::now() > deadline {
            Command::new(EXE_NAME).spawn()?;
            break;
        }
        thread::sleep(Duration::from_millis(250));
    }
    Ok(())
}
