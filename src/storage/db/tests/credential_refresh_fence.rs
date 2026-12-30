// SPDX-License-Identifier: AGPL-3.0-only

// M02-T04: the refresh fence tests of `credential_pairs.rs`, included into its
// `refresh_fence_tests` module (kept apart so that file stays within the
// layout gate's size limit).

use super::*;
use crate::hub_user_process::AdmittedUserHub;
fn fenced_store() -> (tempfile::TempDir, HubStore) {
    let directory = crate::private_tempdir().expect("temporary store");
    let store = HubStore::initialize(directory.path()).expect("store");
    store.test_enforce_refresh_fence();
    (directory, store)
}
/// The process lock: this process's data-dir admission, bound as the vault binds it.
fn admit(directory: &Path, connection: &mut CredentialConnection) -> Arc<AdmittedUserHub> {
    let admission = AdmittedUserHub::admit(directory).expect("process lock");
    connection.bind_vault_admission(admission.take_credential_vault().expect("vault admission"));
    admission
}
fn seed(connection: &mut CredentialConnection, slot: CredentialSlot, generation: Uuid, refresh: &[u8]) -> Result<(), StoreError> {
    let now = connection.now_ms()? / 1_000;
    let pair = s_test_synthetic_pair(connection, slot, generation, b"fence-access", refresh, now + 28_800, now + 21_600)?;
    if slot == CredentialSlot::FleetApi {
        // M09-T08: only the Hub's own grant writes the Fleet slot.
        return connection.test_replace_own_fleet_grant(&pair, ReplacePolicy::ReplaceAny);
    }
    connection.replace_credential_pair(&pair, &EntryProvenance::Supplied, &LegacyCandidates(Vec::new()), ReplacePolicy::ReplaceAny)
}
fn attempts(connection: &CredentialConnection) -> i64 {
    connection.connection.query_row("SELECT count(*) FROM credential_refresh_attempts", [], |row| row.get(0)).expect("attempt count")
}
fn now_ms() -> i64 {
    outbound_request_clock_ms().expect("clock")
}
#[test]
fn refresh_fence_begin_needs_the_live_lease_of_this_store() {
    let (directory, store) = fenced_store();
    let mut connection = store.take_credential_connection().expect("connection");
    let _admission = admit(directory.path(), &mut connection);
    let input = Uuid::new_v4();
    seed(&mut connection, CredentialSlot::OwnerApi, input, b"fence-refresh-lease").expect("pair");
    let lease_lost = |result: Result<OutboundRequestReceiptId, StoreError>| matches!(result, Err(StoreError::SupervisedCollectorLeaseLost));
    assert!(lease_lost(connection.begin_credential_refresh(CredentialSlot::OwnerApi, input)), "no lease, no refresh");
    // Another handle's lease is another process's collector, not this store's.
    let other = HubStore::initialize(directory.path()).expect("second handle");
    let foreign = other.acquire_supervised_collector_lease(now_ms()).expect("foreign lease");
    assert!(lease_lost(connection.begin_credential_refresh(CredentialSlot::OwnerApi, input)), "a foreign lease does not admit");
    other.release_supervised_collector_lease(foreign).expect("foreign release");
    // This store's own lease row, once expired, does not admit either.
    let _stale = store.acquire_supervised_collector_lease(now_ms() - 86_400_000).expect("expired lease");
    assert!(lease_lost(connection.begin_credential_refresh(CredentialSlot::OwnerApi, input)), "an expired lease does not admit");
    assert_eq!(attempts(&connection), 0, "a refused begin writes no attempt");
    // A clone of the store shares the capability; its live lease admits one begin.
    let lease = store.clone().acquire_supervised_collector_lease(now_ms()).expect("live lease");
    let receipt = connection.begin_credential_refresh(CredentialSlot::OwnerApi, input).expect("begin under the live lease");
    connection.cancel_unsent_credential_refresh(receipt, input).expect("cancel unsent");
    store.release_supervised_collector_lease(lease).expect("release");
    assert!(lease_lost(connection.begin_credential_refresh(CredentialSlot::OwnerApi, input)), "a released lease ends the right to refresh");
    assert_eq!(attempts(&connection), 0, "the one admitted attempt was cancelled unsent; the refused begin added none");
}

#[test]
fn refresh_fence_lost_lease_withdraws_the_capability() {
    let (directory, store) = fenced_store();
    let mut connection = store.take_credential_connection().expect("connection");
    let _admission = admit(directory.path(), &mut connection);
    let input = Uuid::new_v4();
    seed(&mut connection, CredentialSlot::FleetApi, input, b"fence-refresh-lost").expect("pair");
    let expired = store.acquire_supervised_collector_lease(now_ms() - 86_400_000).expect("expiring lease");
    let other = HubStore::initialize(directory.path()).expect("second handle");
    let successor = other.acquire_supervised_collector_lease(now_ms()).expect("successor lease");
    assert!(matches!(
        store.heartbeat_supervised_collector_lease(expired, SupervisedCollectorState::Active, now_ms()),
        Err(StoreError::SupervisedCollectorLeaseLost)
    ));
    assert!(store.refresh_fence.slot().is_none(), "the lost lease is withdrawn");
    assert!(matches!(connection.begin_credential_refresh(CredentialSlot::FleetApi, input), Err(StoreError::SupervisedCollectorLeaseLost)));
    other.release_supervised_collector_lease(successor).expect("release");
}

#[test]
fn refresh_fence_begin_needs_the_process_lock() {
    let (_directory, store) = fenced_store();
    let mut connection = store.take_credential_connection().expect("connection");
    let input = Uuid::new_v4();
    seed(&mut connection, CredentialSlot::OwnerApi, input, b"fence-refresh-lock").expect("pair");
    let lease = store.acquire_supervised_collector_lease(now_ms()).expect("lease");
    assert!(matches!(
        connection.begin_credential_refresh(CredentialSlot::OwnerApi, input),
        Err(StoreError::WriteRefused(REFRESH_FENCE_PROCESS_LOCK))
    ));
    assert_eq!(attempts(&connection), 0);
    store.release_supervised_collector_lease(lease).expect("release");
}

/// A refresh cut off by a stop or a crash never gets an outcome. After the next
/// start it keeps its own login fenced, and the other login refreshes.
#[test]
fn refresh_fence_attempt_cut_off_before_a_restart_leaves_the_other_login_free() {
    for (cut_off, other) in [
        (CredentialSlot::OwnerApi, CredentialSlot::FleetApi),
        (CredentialSlot::FleetApi, CredentialSlot::OwnerApi),
    ] {
        let (directory, store) = fenced_store();
        let mut connection = store.take_credential_connection().expect("connection");
        let admission = admit(directory.path(), &mut connection);
        let (cut_off_input, other_input) = (Uuid::new_v4(), Uuid::new_v4());
        seed(&mut connection, cut_off, cut_off_input, b"fence-refresh-cut-off").expect("first pair");
        seed(&mut connection, other, other_input, b"fence-refresh-other").expect("second pair");
        let lease = store.acquire_supervised_collector_lease(now_ms()).expect("lease");
        connection.begin_credential_refresh(cut_off, cut_off_input).expect("begin");
        assert!(matches!(
            connection.begin_credential_refresh(other, other_input),
            Err(StoreError::WriteRefused(REFRESH_FENCE_OTHER_ORIGIN))
        ), "{cut_off:?}: one refresh at a time while it may be running");
        drop(connection);

        let mut connection = store.take_credential_connection().expect("reopened connection");
        connection.bind_vault_admission(admission.take_credential_vault().expect("vault admission"));
        assert!(connection.has_unresolved_credential_refresh(cut_off).expect("status"), "{cut_off:?}: still without an outcome");
        let receipt = connection.begin_credential_refresh(other, other_input).expect("the other login refreshes");
        assert_eq!(attempts(&connection), 2);
        connection.cancel_unsent_credential_refresh(receipt, other_input).expect("cancel unsent");
        assert!(matches!(
            connection.begin_credential_refresh(cut_off, cut_off_input),
            Err(StoreError::RefreshOutcomeUnknown { reason: BeginRefusal::AttemptInFlight })
        ), "{cut_off:?}: its token is never sent again");
        store.release_supervised_collector_lease(lease).expect("release");
    }
}
