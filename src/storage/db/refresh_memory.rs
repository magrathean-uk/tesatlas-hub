// SPDX-License-Identifier: AGPL-3.0-only
//! What the Hub still owes its credential store about a refresh, held in memory
//! and shared by the clones of one store, so it outlives a run of the collector.
//! Nothing here is written to disk, and a process exit forgets it.

use std::sync::{Mutex, MutexGuard, PoisonError};

use super::HubStore;
use crate::auth::credential_envelope::CredentialSlot;
use crate::legacy_auth::attempt::{PendingClose, SuccessorPair};

#[derive(Default)]
pub(super) struct RefreshMemory {
    /// An Owner API pair that was received and is not yet stored.
    successor: Mutex<Option<Box<SuccessorPair>>>,
    /// A reservation that could not be closed. An open one blocks any other in
    /// its slot, so one for each slot is enough.
    owed_owner: Mutex<Option<PendingClose>>,
    owed_fleet: Mutex<Option<PendingClose>>,
    /// Test only: the read of a rejected refresh token fails while set.
    #[cfg(test)]
    rejection_read_fails: std::sync::atomic::AtomicBool,
}

impl std::fmt::Debug for RefreshMemory {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("RefreshMemory").finish_non_exhaustive()
    }
}

/// Each value is whole whenever its lock is free, so poison loses nothing.
fn lock<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(PoisonError::into_inner)
}

impl RefreshMemory {
    fn owed(&self, slot: CredentialSlot) -> &Mutex<Option<PendingClose>> {
        match slot {
            CredentialSlot::OwnerApi => &self.owed_owner,
            CredentialSlot::FleetApi => &self.owed_fleet,
        }
    }
}

impl HubStore {
    pub(crate) fn hold_successor(&self, successor: Box<SuccessorPair>) {
        *lock(&self.refresh_memory.successor) = Some(successor);
    }

    pub(crate) fn take_held_successor(&self) -> Option<Box<SuccessorPair>> {
        lock(&self.refresh_memory.successor).take()
    }

    pub(crate) fn owe_closing(&self, slot: CredentialSlot, owed: PendingClose) {
        *lock(self.refresh_memory.owed(slot)) = Some(owed);
    }

    pub(crate) fn owed_closing(&self, slot: CredentialSlot) -> Option<PendingClose> {
        *lock(self.refresh_memory.owed(slot))
    }

    pub(crate) fn clear_owed_closing(&self, slot: CredentialSlot) {
        *lock(self.refresh_memory.owed(slot)) = None;
    }

    #[cfg(test)]
    pub(crate) fn holds_successor(&self) -> bool {
        lock(&self.refresh_memory.successor).is_some()
    }

    #[cfg(test)]
    pub(crate) fn test_fail_rejection_read(&self, fails: bool) {
        self.refresh_memory.rejection_read_fails.store(fails, std::sync::atomic::Ordering::SeqCst);
    }

    #[cfg(test)]
    pub(super) fn test_rejection_read_fails(&self) -> bool {
        self.refresh_memory.rejection_read_fails.load(std::sync::atomic::Ordering::SeqCst)
    }

    /// Test only: what a new process remembers, which is nothing.
    #[cfg(test)]
    pub(crate) fn forget_refresh_memory(&self) {
        drop(self.take_held_successor());
        self.clear_owed_closing(CredentialSlot::OwnerApi);
        self.clear_owed_closing(CredentialSlot::FleetApi);
    }
}
