// SPDX-License-Identifier: AGPL-3.0-only
use super::*;
pub struct CredentialVaultEntry { vault: Arc<CredentialVault> }
pub struct CredentialVaultEntryError { error: CredentialStoreError }
/// What a source take-over did (M09-T16, B3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceTakeoverOutcome {
    /// The pair was stored as this new generation.
    Stored(Uuid),
    /// The slot already held this same login; nothing was written.
    AlreadyStored,
}
impl SourceTakeoverOutcome {
    /// The new generation, when this call stored the pair.
    pub fn stored_generation(self) -> Option<Uuid> {
        match self { Self::Stored(generation) => Some(generation), Self::AlreadyStored => None }
    }
}
impl CredentialVaultEntry {
    pub(in crate::auth) fn vault(&self) -> &CredentialVault { &self.vault }
    /// The operator's refused-credential purge (M02-T11), on this process's one vault.
    pub(crate) fn purge_refused_credentials(&self) -> Result<RefusedCredentialReport, CredentialStoreError> {
        self.vault.purge_refused_credentials()
    }
    /// The `take-over-source-token` verb's write (DEC-172): the migration
    /// source's pair into the empty Owner API slot as origin `source_token`,
    /// refreshed by the Hub. Refusals keep their codes (`slot_occupied`,
    /// `refresh_token_spent`, `fresh_sign_in_required`, ...); nothing is sent.
    /// The slot already holding this same login is `AlreadyStored`, with nothing written.
    pub fn store_source_takeover(&self, tokens: &crate::credentials::OwnerTokens) -> Result<SourceTakeoverOutcome, CredentialVaultEntryError> {
        self.vault.store_source_takeover(tokens).map_err(|error| CredentialVaultEntryError { error })
    }
    #[cfg(test)]
    pub(crate) fn for_test(vault: Arc<CredentialVault>) -> Self { Self { vault } }

    #[cfg(debug_assertions)]
    #[doc(hidden)]
    pub fn test_faults(probe_failure: bool, fail_barrier: Option<usize>, cut: Option<&'static str>, observer: Box<dyn FnMut(&str)>) -> impl Drop {
        struct Reset(Option<BinaryControl>);
        impl Drop for Reset {
            fn drop(&mut self) { BINARY_CONTROL.with(|slot| *slot.borrow_mut() = self.0.take()); }
        }
        Reset(BINARY_CONTROL.with(|slot| slot.replace(Some(BinaryControl { probe_failure, fail_barrier, barriers: 0, cut, observer }))))
    }

    /// Library tests only (M09-T22): it writes a Fleet row without the scope check.
    #[cfg(test)]
    #[doc(hidden)]
    pub fn seed_migration_for_test(data: &Path, candidate: u8, fleet: bool, missing_keyring: bool) -> Result<Zeroizing<Vec<u8>>, Box<dyn std::error::Error>> {
        fixtures::seed_pending_for_binary(data, candidate, fleet, missing_keyring)
    }

    /// Synthetic exclusion backend for binary tests, which link a non-test library.
    /// Ordinary entry and runtime opening never select this constructor.
    #[cfg(debug_assertions)]
    #[doc(hidden)]
    pub fn open_for_test(store: HubStore, admission: Arc<AdmittedUserHub>, data_dir: &Path, excluded: bool) -> Result<Self, CredentialVaultEntryError> {
        struct TestExclusion(bool);
        impl BackupExclusion for TestExclusion {
            fn ensure_excluded(&self, _: &Path) -> Result<ExclusionState, CredentialKeyError> {
                if self.0 {
                    test_boundary("exclusion_verified").map_err(|_| CredentialKeyError::BackupExclusionFailed)?;
                    Ok(ExclusionState::Verified)
                } else { Err(CredentialKeyError::BackupExclusionFailed) }
            }
        }
        #[allow(clippy::needless_update)] // test builds add VaultOptions fields
        CredentialVault::open(store, admission, data_dir, VaultOptions {
            exclusion: Some(Arc::new(TestExclusion(excluded))), ..VaultOptions::default()
        }).map(|vault| Self { vault }).map_err(|error| CredentialVaultEntryError { error })
    }
}

#[cfg(debug_assertions)]
struct BinaryControl {
    probe_failure: bool,
    fail_barrier: Option<usize>,
    barriers: usize,
    cut: Option<&'static str>,
    observer: Box<dyn FnMut(&str)>,
}
#[cfg(debug_assertions)]
thread_local! {
    static BINARY_CONTROL: std::cell::RefCell<Option<BinaryControl>> = const { std::cell::RefCell::new(None) };
}
#[cfg(debug_assertions)]
pub(super) fn test_probe_failure() -> bool {
    BINARY_CONTROL.with(|slot| slot.borrow().as_ref().is_some_and(|control| control.probe_failure))
}
#[cfg(debug_assertions)]
pub(super) fn test_boundary(point: &'static str) -> Result<(), CredentialStoreError> {
    BINARY_CONTROL.with(|slot| {
        let mut slot = slot.borrow_mut();
        let Some(control) = slot.as_mut() else { return Ok(()) };
        (control.observer)(point);
        if point == "credential_barrier" {
            control.barriers += 1;
            if control.fail_barrier == Some(control.barriers) { return Err(CredentialStoreError::DurabilityUnavailable); }
        }
        if control.cut == Some(point) { return Err(CredentialStoreError::DurabilityUnavailable); }
        Ok(())
    })
}
impl CredentialVaultEntryError {
    pub fn code(&self) -> &'static str {
        self.error.code()
    }
}
pub fn open_credential_vault_for_entry(store: HubStore, admission: Arc<AdmittedUserHub>, data_dir: &Path) -> Result<CredentialVaultEntry, CredentialVaultEntryError> {
    CredentialVault::open(store, admission, data_dir, VaultOptions::default()).map(|vault| CredentialVaultEntry { vault }).map_err(|error| CredentialVaultEntryError { error })
}
/// [`open_credential_vault_for_entry`] (or another `open`) for a sign-in the
/// owner asked for. A damaged credential key file refuses every open, and only
/// a new sign-in can replace the credentials it protected, so here the file is
/// set aside and the vault opens as it does without a key file. Every other
/// refusal stays as it is, one that may pass by itself included.
pub fn open_credential_vault_for_sign_in(
    store: HubStore, admission: Arc<AdmittedUserHub>, data_dir: &Path,
    open: impl Fn(HubStore, Arc<AdmittedUserHub>, &Path) -> Result<CredentialVaultEntry, CredentialVaultEntryError>,
) -> Result<CredentialVaultEntry, CredentialVaultEntryError> {
    match open(store.clone(), Arc::clone(&admission), data_dir) {
        Err(CredentialVaultEntryError { error: CredentialStoreError::Key(CredentialKeyError::KeyringInvalid) }) => {
            set_aside_damaged_keyring(&admission, data_dir).map_err(|error| CredentialVaultEntryError { error })?;
            open(store, admission, data_dir)
        }
        opened => opened,
    }
}
/// Renames a damaged credential key file inside the secrets folder; nothing is
/// deleted. The file is read once more first: only one that can be read and
/// still does not decode is moved.
fn set_aside_damaged_keyring(admission: &AdmittedUserHub, data_dir: &Path) -> Result<(), CredentialStoreError> {
    admission.assert_sensitive_access().map_err(|_| CredentialStoreError::SensitiveAccessUnavailable)?;
    admission.assert_store_path(data_dir).map_err(|_| CredentialStoreError::SensitiveAccessUnavailable)?;
    let secrets = private_directory::open_validated(&data_dir.join("secrets"), false)
        .map_err(|_| CredentialKeyError::Io { operation: "secrets_directory" })?;
    if !matches!(credential_keys::check_keyring(&secrets), Err(CredentialKeyError::KeyringInvalid)) { return Ok(()); }
    let aside = format!("{}-damaged-{}", credential_keys::KEYRING_NAME, Uuid::new_v4());
    secrets.rename(credential_keys::KEYRING_NAME, &aside).map_err(|_| CredentialKeyError::Io { operation: "set_aside" })?;
    secrets.durable_sync().map_err(|_| CredentialStoreError::DurabilityUnavailable)?;
    tracing::warn!("the credential key file is damaged; it was renamed inside the secrets folder for a new sign-in");
    Ok(())
}
