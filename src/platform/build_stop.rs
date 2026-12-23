// SPDX-License-Identifier: AGPL-3.0-only

//! The cancellation check of a private hand-back build, which the store, the
//! import stage and the pack writers share.

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

thread_local! {
    static HANDBACK_BUILD_STOP: std::cell::RefCell<Option<Arc<AtomicBool>>> =
        const { std::cell::RefCell::new(None) };
}

/// Cancellation is scoped to the private build on this thread. The shared
/// builders also serve direct imports and FINAL, where they run to completion.
/// A builder that hands its work to another thread must pass [`Self::signal`]
/// along: the stop is not set there.
pub(crate) struct HandbackBuildStop(Option<Arc<AtomicBool>>);

impl HandbackBuildStop {
    pub(crate) fn enter(stop: &Arc<AtomicBool>) -> Self {
        Self(HANDBACK_BUILD_STOP.with(|slot| slot.replace(Some(Arc::clone(stop)))))
    }

    fn requested() -> bool {
        HANDBACK_BUILD_STOP.with(|slot| {
            slot.borrow().as_ref().is_some_and(|stop| stop.load(Ordering::Relaxed))
        })
    }

    pub(crate) fn signal() -> Option<Arc<AtomicBool>> {
        HANDBACK_BUILD_STOP.with(|slot| slot.borrow().clone())
    }

    pub(crate) fn check() -> std::io::Result<()> {
        if Self::requested() {
            // Read::read and io::copy retry Interrupted.
            return Err(std::io::Error::other("handback build stopped"));
        }
        Ok(())
    }

    pub(crate) fn watch_sql(connection: &mut rusqlite::Connection) -> rusqlite::Result<()> {
        if HANDBACK_BUILD_STOP.with(|slot| slot.borrow().is_some()) {
            connection.progress_handler(4096, Some(Self::requested))?;
        }
        Ok(())
    }

    pub(crate) fn copy(
        source: &mut impl std::io::Read,
        target: &mut impl std::io::Write,
    ) -> std::io::Result<u64> {
        struct CheckedReader<R>(R);
        impl<R: std::io::Read> std::io::Read for CheckedReader<R> {
            fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
                HandbackBuildStop::check()?;
                self.0.read(buffer)
            }
        }
        if HANDBACK_BUILD_STOP.with(|slot| slot.borrow().is_some()) {
            std::io::copy(&mut CheckedReader(source), target)
        } else {
            std::io::copy(source, target)
        }
    }
}

impl Drop for HandbackBuildStop {
    fn drop(&mut self) {
        HANDBACK_BUILD_STOP.with(|slot| slot.replace(self.0.take()));
    }
}
