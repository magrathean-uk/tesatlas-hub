// SPDX-License-Identifier: AGPL-3.0-only

//! Process marker for the one local Hub instance.

use std::{path::Path, sync::Arc, time::Duration};

use crate::user_lifetime_lock::UserLifetimeLock;
pub use crate::user_lifetime_lock::UserLifetimeLockError;

/// Non-cloneable owner of the Hub data-directory lock.
#[doc(hidden)]
pub struct AdmittedUserHub {
    lock: UserLifetimeLock,
    #[cfg(target_os = "linux")]
    lifetime_id: uuid::Uuid,
    credential_vault_taken: std::sync::atomic::AtomicBool,
}

pub(crate) struct CredentialVaultAdmission {
    _admission: Arc<AdmittedUserHub>,
}
/// The vault admission is released when its one vault closes (its credential
/// connection drops), so a later collector run or recovery in the same
/// service lifetime can open the vault again; two at once are still refused
/// (M02-T10 finding 1).
impl Drop for CredentialVaultAdmission {
    fn drop(&mut self) {
        self._admission.credential_vault_taken.store(false, std::sync::atomic::Ordering::Release);
    }
}

impl std::fmt::Debug for AdmittedUserHub {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("AdmittedUserHub")
            .finish_non_exhaustive()
    }
}

/// Device flushes of a containing directory after a directory was created, in
/// this process so far (M08-T32): the lifetime lock creates a missing data
/// folder durably, and finds an existing one without a flush.
#[doc(hidden)]
pub fn directory_creation_flushes() -> u64 {
    crate::platform::private_directory::directory_creation_flushes()
}

impl AdmittedUserHub {
    #[doc(hidden)]
    pub fn admit(data_dir: &Path) -> Result<Arc<Self>, UserLifetimeLockError> {
        let admitted = Arc::new(Self {
            lock: UserLifetimeLock::acquire(data_dir)?,
            #[cfg(target_os = "linux")]
            lifetime_id: uuid::Uuid::new_v4(),
            credential_vault_taken: std::sync::atomic::AtomicBool::new(false),
        });
        admitted.assert_sensitive_access()?;
        Ok(admitted)
    }

    /// Whether this account can be admitted to the existing `data_dir` at all:
    /// it must be this user's own private folder. Takes no lock and changes
    /// nothing, so a command can ask before it stops a service.
    #[doc(hidden)]
    pub fn check_account(data_dir: &Path) -> Result<(), UserLifetimeLockError> {
        UserLifetimeLock::check_data_dir(data_dir)
    }

    /// Revalidate the retained directory and lock descriptors before network
    /// work.
    #[doc(hidden)]
    pub fn assert_sensitive_access(&self) -> Result<(), UserLifetimeLockError> {
        self.lock.revalidate()
    }

    /// A fresh identity per successful exclusive lock acquisition, shared by
    /// every supervisor run and detached task in this lifetime.
    #[cfg(target_os = "linux")]
    pub(crate) fn collector_lock_witness(&self) -> Option<([u8; 32], uuid::Uuid)> {
        Some((self.lock.collector_lock_scope()?, self.lifetime_id))
    }

    pub(crate) fn take_credential_vault(self: &Arc<Self>) -> Option<CredentialVaultAdmission> {
        self.credential_vault_taken.compare_exchange(
            false, true, std::sync::atomic::Ordering::AcqRel, std::sync::atomic::Ordering::Acquire,
        ).ok().map(|_|CredentialVaultAdmission { _admission: Arc::clone(self) })
    }

    #[cfg(test)]
    pub(crate) fn test_credential_vault_in_use(&self) -> bool {
        self.credential_vault_taken.load(std::sync::atomic::Ordering::Acquire)
    }

    #[doc(hidden)]
    pub fn assert_store_path(&self, store: &Path) -> Result<(), UserLifetimeLockError> {
        self.lock.require_store_path(store)
    }

    #[doc(hidden)]
    pub async fn wait_until_invalid(&self) -> UserLifetimeLockError {
        loop {
            tokio::time::sleep(Duration::from_secs(1)).await;
            if let Err(error) = self.assert_sensitive_access() {
                return error;
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn for_test(data_dir: &Path) -> Result<Arc<Self>, UserLifetimeLockError> {
        Self::admit(data_dir)
    }

}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marker_is_arc_shared_and_checks_exact_store() {
        let temporary = crate::private_tempdir().expect("temporary directory");
        let admitted = AdmittedUserHub::for_test(temporary.path()).expect("admit");
        let shared = Arc::clone(&admitted);
        shared
            .assert_store_path(temporary.path())
            .expect("same store");
        assert!(
            admitted
                .assert_store_path(&temporary.path().join("other"))
                .is_err()
        );
        assert_eq!(Arc::strong_count(&admitted), 2);
    }
}
