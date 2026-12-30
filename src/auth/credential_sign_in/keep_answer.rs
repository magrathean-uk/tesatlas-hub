// SPDX-License-Identifier: AGPL-3.0-only

//! Stores a validated token answer, and keeps it through a short local storage
//! fault. The code is spent once Tesla has answered, so the answer is all there
//! is: a write lost to a fault of the storage that may pass is tried again, and
//! Tesla is not asked again.

use std::time::Duration;

use zeroize::Zeroizing;

use crate::CredentialVaultEntry;
use crate::db::StoreError;
use crate::fleet_api::{FleetRegion, egress::SendPermit};
use super::CredentialCommandError;
use super::super::{credential_envelope::CredentialSlot, credential_keys::CredentialKeyError, credential_vault::{CredentialStoreError, RedeemedGrant, SignInError, SignInSession, StoredHubGrant, WriteAuthority}};

const ATTEMPTS: u32 = 3;
const PAUSE: Duration = Duration::from_secs(1);
test_limit!(pause, TEST_PAUSE: Duration = PAUSE);

/// A validated answer. The tokens are borrowed from their wiping owner, which
/// outlives every attempt.
pub(super) struct Accepted<'a> {
    pub(super) slot: CredentialSlot,
    pub(super) access: &'a str,
    pub(super) refresh: &'a str,
    pub(super) expires_in: u64,
    pub(super) client_id: Option<&'a str>,
    pub(super) region: Option<FleetRegion>,
    pub(super) sent_at_s: i64,
}

/// Stores `answer` under the permit's write fence. `held` is a sign-in session
/// begun earlier (Fleet's); a refused attempt uses its session up, so each
/// later attempt records a binding of its own.
///
/// Only a fault that [`may_pass`] is tried again, and only while the permit
/// holds and the vault still writes. A permit that ends during a pause or a later
/// attempt leaves the first fault as the answer: Tesla was asked, so
/// `window_closed` would be untrue. A pair that may have been committed
/// (`sign_in_stored_unconfirmed`) is never written again.
pub(super) async fn store(entry: &CredentialVaultEntry, answer: Accepted<'_>, mut held: Option<SignInSession>, permit: &SendPermit) -> Result<StoredHubGrant, CredentialCommandError> {
    let mut attempt = 1;
    let mut first = None;
    loop {
        let error = match store_once(entry, &answer, held.take(), permit) {
            Ok(stored) => return Ok(stored),
            Err(error) => error,
        };
        if !may_pass(&error) || attempt == ATTEMPTS || entry.vault().is_read_only() || permit.check().is_err() {
            let closed = matches!(error, CredentialStoreError::SignIn(SignInError::WindowClosed));
            return Err(match first.take() { Some(first) if closed => first, _ => error.into() });
        }
        tracing::warn!(code = error.code(), attempt, "a sign-in answer was not stored; trying again");
        first.get_or_insert(CredentialCommandError::from(error));
        attempt += 1;
        tokio::time::sleep(pause()).await;
        if permit.check().is_err() && let Some(first) = first.take() { return Err(first); }
    }
}

/// A fault of the storage that may be gone a second later: the database busy,
/// locked or full, a failed read or write, or a failed durability barrier.
/// Every other refusal is a decision, an expiry among them, and stands.
fn may_pass(error: &CredentialStoreError) -> bool {
    use rusqlite::ErrorCode::{DatabaseBusy, DatabaseLocked, DiskFull, SystemIoFailure};
    match error {
        CredentialStoreError::DurabilityUnavailable | CredentialStoreError::Key(CredentialKeyError::Io { .. }) => true,
        CredentialStoreError::Store(StoreError::CredentialPairStore(cause) | StoreError::CredentialCommit(cause)
            | StoreError::CredentialRefreshReceipt(cause) | StoreError::Begin(cause) | StoreError::Query(cause)) =>
            matches!(cause.sqlite_error_code(), Some(DatabaseBusy | DatabaseLocked | DiskFull | SystemIoFailure)),
        _ => false,
    }
}

/// One binding and one grant. A refusal leaves no binding or attempt-created
/// key behind while the permit holds: the vault removes them, best effort.
fn store_once(entry: &CredentialVaultEntry, answer: &Accepted<'_>, held: Option<SignInSession>, permit: &SendPermit) -> Result<StoredHubGrant, CredentialStoreError> {
    let live = || permit.check().is_ok();
    let authority = WriteAuthority::of(&live);
    let session = match held {
        Some(session) => session,
        None => entry.vault().begin_sign_in_under(answer.slot, authority)?,
    };
    let sign_in_id = session.id();
    let grant = RedeemedGrant::from_validated_redemption_at(session, Zeroizing::new(answer.access.to_owned()),
        Zeroizing::new(answer.refresh.to_owned()), answer.expires_in, answer.client_id.map(str::to_owned), answer.region, answer.sent_at_s)
        .inspect_err(|_| entry.vault().abandon_sign_in_under(sign_in_id, authority))?;
    entry.vault().store_hub_grant_under(grant, authority)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_fault_of_the_storage_may_pass() {
        use rusqlite::ffi::{SQLITE_BUSY, SQLITE_CONSTRAINT, SQLITE_FULL, SQLITE_IOERR, SQLITE_LOCKED};
        let wrappers: [fn(rusqlite::Error) -> StoreError; 5] = [
            StoreError::CredentialPairStore, StoreError::CredentialCommit, StoreError::CredentialRefreshReceipt,
            StoreError::Begin, StoreError::Query,
        ];
        for (index, wrap) in wrappers.into_iter().enumerate() {
            for (code, passes) in [(SQLITE_BUSY, true), (SQLITE_LOCKED, true), (SQLITE_FULL, true), (SQLITE_IOERR, true), (SQLITE_CONSTRAINT, false)] {
                let cause = rusqlite::Error::SqliteFailure(rusqlite::ffi::Error::new(code), None);
                assert_eq!(may_pass(&CredentialStoreError::Store(wrap(cause))), passes, "wrapper {index}, code {code}");
            }
        }
        assert!(!may_pass(&CredentialStoreError::SignIn(SignInError::WindowClosed)));
    }
}
