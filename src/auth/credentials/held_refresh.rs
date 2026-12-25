// SPDX-License-Identifier: AGPL-3.0-only
//! A renewed login that Tesla has issued and the store has not yet taken is the
//! only valid one. When the run that holds it ends, it is kept in memory on the
//! store, and the next run writes it before it reads the stored pair. A closing
//! that the run still owes is kept there too. Nothing is kept after the loss of
//! sensitive access.

use super::*;

/// The keeper of an exchange whose result nobody is left to apply: the run
/// ended while the request was still on its way. It holds the vault until what
/// is owed is recorded, so no next run can open it and read the store between
/// the end of the exchange and that record.
pub(super) fn keep_abandoned(vault: Arc<CredentialVault>, loss: Arc<LossGate>, env: Arc<dyn AuthEnv>) -> impl FnOnce(ExchangeResult) + Send + Sync + 'static {
    move |result| {
        if loss.lost() { return; }
        let store = vault.store();
        if let Some(pending) = result.pending_close {
            store.owe_closing(CredentialSlot::OwnerApi, pending);
        }
        if let ExchangeKind::Pending { successor, .. } = result.kind {
            keep(store, successor, env.now());
        }
    }
}

impl Drop for LegacyAuthManager {
    fn drop(&mut self) {
        if self.loss.lost() { return; }
        // Hub is the only variant outside test builds.
        #[allow(irrefutable_let_patterns)]
        if let LegacyAuthPersistence::Hub(persistence) = &self.persistence {
            let store = persistence.vault.store();
            if let Some(pending) = self.auth.pending_close.take() {
                store.owe_closing(CredentialSlot::OwnerApi, pending);
            }
            if let Some(successor) = self.auth.pending_successor.take() {
                keep(store, successor, self.env.now());
            }
        }
    }
}

#[cfg(test)]
impl LegacyAuthManager {
    /// Test only: reserve a renewal and leave Tesla's answer to it, a 503, still
    /// to be recorded, as a failed close does. The unit's own next try waits
    /// until `due_at`, and the next `failures` closes fail.
    pub(crate) fn test_owe_an_answer(&mut self, due_at: i64, failures: usize) {
        use crate::legacy_auth::attempt::{Attempt, Closing};
        let LegacyAuthPersistence::Hub(persistence) = &self.persistence else { panic!("Hub persistence"); };
        let (receipt, input) = persistence.begin_refresh().expect("a reservation");
        persistence.closing_failures.store(failures, std::sync::atomic::Ordering::SeqCst);
        self.auth.pending_close = Some(PendingClose::Close(
            Attempt { receipt: Some(receipt), input },
            Closing {
                outcome: crate::db::OutboundRequestOutcome::HttpError,
                http_status: Some(503),
                retry_after_seconds: None,
                release_input: true,
            },
        ));
        self.auth.close_retry_at = Some(due_at);
    }

    /// Test only: reserve a renewal whose durability check fails and whose
    /// cancellation cannot be written, so the store owes it. The test makes
    /// the cancellation fail.
    pub(crate) fn test_owe_a_cancellation(&self) {
        let LegacyAuthPersistence::Hub(persistence) = &self.persistence else { panic!("Hub persistence"); };
        persistence.vault.test_fail_barrier_at(Some(1));
        assert!(persistence.begin_refresh().is_err(), "the reservation is not proven");
        persistence.vault.test_fail_barrier_at(None);
        assert!(persistence.vault.store().owed_closing(CredentialSlot::OwnerApi).is_some());
    }
}

/// Hold the pair of a run that has ended, and say so: a process stop now loses it.
fn keep(store: &crate::db::HubStore, successor: Box<SuccessorPair>, now: i64) {
    tracing::warn!(
        code = "refreshed_login_not_stored",
        "the Hub holds a renewed login that its store has not taken; make room on the disk and leave the Hub running, because stopping it needs a new sign-in"
    );
    store.hold_successor(successor);
    report_not_collecting(store, now);
}

/// No run collects while a pair waits for the next one, so the stored status must
/// not say that one does. A stop is left as it is. Best effort: the store may
/// refuse this write too, and each later start tries it again.
fn report_not_collecting(store: &crate::db::HubStore, now: i64) {
    let Ok(Some(mut row)) = store.load_collector_auth_row() else { return };
    if !row.collecting || !matches!(row.state.as_str(), "refreshing" | "persistence_pending") { return; }
    row.state = "persistence_pending".to_owned();
    row.reason = None;
    row.retry_at = None;
    row.collecting = false;
    let _ = store.write_collector_auth_row(&row, now.saturating_mul(1_000));
}

/// Write the pair an earlier run could not, before a run reads the stored one.
/// Each run opens the vault for itself and the exchange of an ended run holds it
/// until the pair is kept here, so none arrives after this. The pair is discarded
/// only when it can no longer be the login: a sign-in, take-over or sign-out has
/// replaced the row, or the store refuses this pair itself. On any other failure
/// it stays held, and a run does not start over it.
pub(super) fn store_held_successor(vault: &CredentialVault, now: i64) -> Result<(), CredentialStoreError> {
    let Some(successor) = vault.store().take_held_successor() else { return Ok(()) };
    match write(vault, &successor) {
        Ok(true) => tracing::info!("a refreshed login held from an earlier run is stored"),
        Ok(false) => tracing::info!("a refreshed login held from an earlier run was replaced and is discarded"),
        Err(error) if refused_for_good(&error) => tracing::warn!(code = error.code(), "a refreshed login held from an earlier run cannot be stored"),
        Err(error) => {
            vault.store().hold_successor(successor);
            report_not_collecting(vault.store(), now);
            return Err(error);
        }
    }
    Ok(())
}

/// `Ok(false)`: the stored login is no longer the one this pair follows.
fn write(vault: &CredentialVault, successor: &SuccessorPair) -> Result<bool, CredentialStoreError> {
    let Some(receipt) = successor.attempt.receipt else { return Ok(false) };
    let stored = vault.stored_generation(CredentialSlot::OwnerApi)?;
    if stored != Some(successor.attempt.input) && stored != Some(successor.output) { return Ok(false); }
    vault.persist_refreshed(CredentialSlot::OwnerApi, receipt, successor.attempt.input, successor.output,
        successor.access_token(), successor.refresh_token(), successor.schedule.expires_at, successor.schedule.next_refresh_at)?;
    Ok(true)
}

fn refused_for_good(error: &CredentialStoreError) -> bool {
    matches!(
        error,
        CredentialStoreError::Store(crate::db::StoreError::RefreshOutcomeUnknown { .. })
            | CredentialStoreError::RefreshTokenSpent
            | CredentialStoreError::SuccessorNotCanonical
            | CredentialStoreError::EmptyAccessToken
            | CredentialStoreError::EmptyRefreshToken
            | CredentialStoreError::TokenTooLarge
    )
}
