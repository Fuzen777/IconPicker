//! How far a long piece of work got, and a way to stop it, shared between the thread doing it and the one showing it.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use thiserror::Error;

/// The work was stopped by `TaskProgress::cancel`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("cancelled")]
pub struct Cancelled;

#[derive(Debug, Default)]
pub struct TaskProgress {
    is_cancelled: AtomicBool,
    steps: AtomicU32,
}

impl TaskProgress {
    /// Makes the work stop at its next step.
    pub fn cancel(&self) {
        self.is_cancelled.store(true, Ordering::Relaxed);
    }

    /// The steps started so far: for a search the folders listed and the files opened, when applying the changes.
    pub fn steps(&self) -> u32 {
        self.steps.load(Ordering::Relaxed)
    }

    /// Counts one more step, unless the work was cancelled.
    pub(crate) fn step(&self) -> Result<(), Cancelled> {
        if self.is_cancelled.load(Ordering::Relaxed) {
            return Err(Cancelled);
        }
        self.steps.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }
}
