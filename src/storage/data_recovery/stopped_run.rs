// SPDX-License-Identifier: AGPL-3.0-only

//! How a stopping signal ends a backup or restore command.
//!
//! Such a run holds things that outlive the process: a restore's staging holds
//! decrypted history, and on the Mac a large backup's working copy lies on an
//! attached volume. So while a run is active the signal thread
//! ([`super::recovery_password`]) does not end the process. It sets the flag
//! that every step of the run reads, and the run removes what it made on its
//! way out. The service passes its own flag instead and never comes here.

use std::sync::{
    Arc, LazyLock, Mutex, MutexGuard, PoisonError,
    atomic::{AtomicBool, Ordering},
};

/// Set once and never cleared: a process that was told to stop starts nothing
/// new.
static STOP: LazyLock<Arc<AtomicBool>> = LazyLock::new(Arc::default);
static RUNS: Mutex<usize> = Mutex::new(0);

fn runs() -> MutexGuard<'static, usize> {
    RUNS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A run that a stopping signal cancels. Declare it before anything the run
/// has to clean up, so that it is dropped last.
pub(super) struct StoppableRun(());

impl StoppableRun {
    pub(super) fn begin() -> Self {
        *runs() += 1;
        Self(())
    }

    /// The flag the signal sets.
    pub(super) fn flag(&self) -> &Arc<AtomicBool> {
        &STOP
    }
}

impl Drop for StoppableRun {
    fn drop(&mut self) {
        let mut active = runs();
        *active = active.saturating_sub(1);
    }
}

/// Tells the active runs to end. With none, returns the held run count: the
/// caller ends the process while it holds it, so no run begins in between.
pub(super) fn stop_active_runs() -> Result<(), MutexGuard<'static, usize>> {
    let active = runs();
    if *active == 0 {
        return Err(active);
    }
    STOP.store(true, Ordering::SeqCst);
    Ok(())
}
