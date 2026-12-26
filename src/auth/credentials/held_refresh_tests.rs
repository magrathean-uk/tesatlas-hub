// SPDX-License-Identifier: AGPL-3.0-only
//! A renewed login whose write outlives the run that received it, a reservation
//! that never left and could not be cancelled at once, and a stop that is lifted
//! while the store cannot record or read what the lift depends on.

use super::*;

/// The renewed access token: a JWT, which names the region a next run needs.
fn renewed() -> String {
    jg_exp(T0 + 30_000)
}

/// The access token the store holds.
fn stored_access(rig: &Rig) -> String {
    rig.stored_pair().0
}

/// A run that receives a renewed login, cannot write it and ends.
async fn run_that_ends_with_an_unwritten_pair(rig: &Rig) {
    rig.seed_due();
    rig.backend.script(vec![Reply::json(200, &format!(
        r#"{{"access_token":"{}","refresh_token":"refresh-1","expires_in":28800,"token_type":"Bearer"}}"#,
        renewed()
    ))]);
    let mut manager = rig.manager();
    plant(&manager, &[PersistFault::Fail, PersistFault::Fail]);
    rig.refresh(&mut manager).await.expect("attempt");
    assert_eq!(row_of(rig).0, "persistence_pending");
    manager.shutdown().await.expect("an orderly shutdown");
    assert_eq!(row_of(rig).0, "persistence_pending");
}

fn build(rig: &Rig) -> Result<LegacyAuthManager, LegacyAuthManagerError> {
    LegacyAuthManager::from_hub_source_db_store_for_test(
        rig.store.clone(),
        rig.directory.path(),
        &rig.endpoint(None),
        Some(rig.token_url()),
        false,
        rig.env.clone(),
    )
}

#[tokio::test]
async fn r2_a_pair_whose_write_fails_until_the_run_ends_is_written_by_the_next_run() {
    let rig = new_rig().await;
    run_that_ends_with_an_unwritten_pair(&rig).await;
    rig.at(T0 + 60);
    let _next = rig.manager();
    assert_eq!(stored_access(&rig), renewed());
    assert_eq!(row_of(&rig).0, "ready");
    assert!(!rig.unresolved().expect("fixture status"));
    assert_eq!(rig.backend.token_posts().len(), 1);
}

#[tokio::test]
async fn r2_a_new_sign_in_replaces_a_held_pair() {
    let rig = new_rig().await;
    run_that_ends_with_an_unwritten_pair(&rig).await;
    rig.seed(&jg_exp(T0 + 31_000), "refresh-new", Some((T0 + 28_800, T0 + 20_000)));
    rig.at(T0 + 60);
    let next = rig.manager();
    assert_eq!(rig.stored_pair().1, "refresh-new");
    drop(next);
    let _later = rig.manager();
    assert_eq!(rig.stored_pair().1, "refresh-new");
    assert_eq!(rig.backend.token_posts().len(), 1);
}

#[tokio::test]
async fn r2_a_held_pair_waits_for_a_store_that_still_cannot_write_it() {
    let rig = new_rig().await;
    run_that_ends_with_an_unwritten_pair(&rig).await;
    rig.store.open().expect("catalogue").execute_batch(
        "CREATE TRIGGER fixture_pair_write BEFORE UPDATE ON credential_pairs
         BEGIN SELECT RAISE(ABORT, 'fixture_store_failure'); END;",
    ).expect("store fault");
    rig.at(T0 + 60);
    for _ in 0..2 {
        assert!(build(&rig).is_err(), "the run does not start yet");
        assert_eq!(row_of(&rig).0, "persistence_pending");
    }
    rig.store.open().expect("catalogue")
        .execute_batch("DROP TRIGGER fixture_pair_write;")
        .expect("store recovers");
    let _next = rig.manager();
    assert_eq!(stored_access(&rig), renewed());
    assert_eq!(row_of(&rig).0, "ready");
    assert_eq!(rig.backend.token_posts().len(), 1);
}

/// The reservation commits, then neither its barrier nor its cancellation
/// succeeds. Nothing is sent.
async fn reservation_that_cannot_be_cancelled(rig: &Rig, manager: &mut LegacyAuthManager) {
    rig.store.open().expect("catalogue").execute_batch(
        "CREATE TRIGGER fixture_cancel BEFORE UPDATE ON outbound_request_receipts
         WHEN NEW.outcome = 'cancelled'
         BEGIN SELECT RAISE(ABORT, 'fixture_store_failure'); END;",
    ).expect("store fault");
    let vault = rig.vault();
    vault.test_fail_barrier_at(Some(1));
    let _ = rig.refresh(manager).await;
    vault.test_fail_barrier_at(None);
    assert_eq!(rig.backend.token_posts().len(), 0, "nothing was sent");
    assert!(rig.unresolved().expect("fixture status"), "the reservation remains");
}

fn cancellation_recovers(rig: &Rig) {
    rig.store.open().expect("catalogue")
        .execute_batch("DROP TRIGGER fixture_cancel;")
        .expect("store recovers");
    rig.at(T0 + 400);
}

#[tokio::test]
async fn r6_a_reservation_whose_cancel_also_fails_is_cancelled_later_and_signs_nobody_out() {
    let rig = new_rig().await;
    rig.seed_due();
    let mut manager = rig.manager();
    reservation_that_cannot_be_cancelled(&rig, &mut manager).await;
    // While the cancellation still fails, the Hub waits.
    rig.at(T0 + 200);
    let _ = rig.refresh(&mut manager).await;
    assert_ne!(row_of(&rig).0, "signed_out");
    assert_eq!(rig.backend.token_posts().len(), 0);
    cancellation_recovers(&rig);
    rig.refresh(&mut manager).await.expect("the next attempt refreshes");
    assert_eq!(rig.backend.token_posts().len(), 1);
    assert_eq!(row_of(&rig).0, "ready");
}

#[tokio::test]
async fn r6_a_reservation_left_by_an_ended_run_is_cancelled_by_the_next() {
    let rig = new_rig().await;
    rig.seed_due();
    let mut manager = rig.manager();
    reservation_that_cannot_be_cancelled(&rig, &mut manager).await;
    drop(manager);
    assert!(build(&rig).is_err(), "the run does not start while the cancel fails");
    cancellation_recovers(&rig);
    let mut next = rig.manager();
    rig.refresh(&mut next).await.expect("the next run refreshes");
    assert_eq!(rig.backend.token_posts().len(), 1);
    assert_eq!(row_of(&rig).0, "ready");
}

#[tokio::test]
async fn r2_a_pair_that_arrives_after_its_run_has_gone_is_written_by_the_next_run() {
    let rig = new_rig().await;
    rig.seed_due();
    let gate = Arc::new(tokio::sync::Notify::new());
    rig.backend.script(vec![Reply { gate: Some(Arc::clone(&gate)), ..Reply::json(200, SUCCESS) }]);
    let mut manager = rig.manager();
    plant(&manager, &[PersistFault::Fail]);
    // The run is cut off while the request is on its way.
    tokio::select! {
        _ = rig.refresh(&mut manager) => panic!("the answer is held back"),
        () = async {
            while rig.backend.token_posts().is_empty() { tokio::time::sleep(Duration::from_millis(5)).await; }
        } => {}
    }
    drop(manager);
    gate.notify_one();
    tokio::time::timeout(Duration::from_secs(10), async {
        while !rig.store.holds_successor() { tokio::time::sleep(Duration::from_millis(5)).await; }
    }).await.expect("the pair is held");
    rig.at(T0 + 60);
    let _next = rig.manager();
    assert_eq!(stored_access(&rig), "AT1");
    assert_eq!(rig.backend.token_posts().len(), 1);
}

#[tokio::test]
async fn r2_nothing_is_kept_after_a_loss_of_sensitive_access() {
    let rig = new_rig().await;
    rig.seed_due();
    let mut manager = rig.manager();
    plant(&manager, &[PersistFault::Fail]);
    rig.refresh(&mut manager).await.expect("attempt");
    manager.loss.latch();
    drop(manager);
    assert!(!rig.store.holds_successor());
}

/// Plant `count` failures of the next closings (a close or a cancel).
fn fail_closings(manager: &LegacyAuthManager, count: usize) {
    let LegacyAuthPersistence::Hub(persistence) = &manager.persistence else { panic!("Hub persistence"); };
    persistence.closing_failures.store(count, Ordering::SeqCst);
}

/// The guard passes before the attempt is reserved and refuses at the send.
fn refuse_at_the_send(manager: &mut LegacyAuthManager) {
    let calls = Arc::new(AtomicUsize::new(0));
    manager.sensitive_access = Arc::new(move || {
        if calls.fetch_add(1, Ordering::SeqCst) == 1 {
            Err(CredentialError::SensitiveAccessUnavailable)
        } else {
            Ok(())
        }
    });
}

/// The run ends with the closing still owed: its last try fails too.
async fn end_the_run(rig: &Rig, mut manager: LegacyAuthManager) {
    assert!(manager.auth.pending_close.is_some());
    manager.shutdown().await.expect("an orderly shutdown");
    drop(manager);
    assert!(rig.unresolved().expect("fixture status"), "the closing is still owed");
}

#[tokio::test]
async fn r6_a_cancel_still_owed_when_the_run_ends_is_made_by_the_next_run() {
    let rig = new_rig().await;
    rig.seed_due();
    let mut manager = rig.manager();
    refuse_at_the_send(&mut manager);
    fail_closings(&manager, 2);
    let _ = rig.refresh(&mut manager).await;
    assert!(rig.backend.token_posts().is_empty(), "nothing was sent");
    end_the_run(&rig, manager).await;
    rig.at(T0 + 60);
    let mut next = rig.manager();
    assert_eq!(rig.receipts(), [("cancelled".to_owned(), None, None, false)]);
    assert_ne!(row_of(&rig).0, "signed_out");
    rig.refresh(&mut next).await.expect("the next renewal");
    assert_eq!(rig.backend.token_posts().len(), 1);
    assert_eq!(row_of(&rig).0, "ready");
}

/// Shutdown begins after the attempt is reserved and before the send.
fn stop_at_the_send(manager: &mut LegacyAuthManager) {
    let calls = Arc::new(AtomicUsize::new(0));
    let shutdown = Arc::clone(&manager.shutdown);
    manager.sensitive_access = Arc::new(move || {
        if calls.fetch_add(1, Ordering::SeqCst) == 1 {
            shutdown.store(true, Ordering::Release);
        }
        Ok(())
    });
}

#[tokio::test]
async fn r6_a_cancel_owed_by_an_aborted_attempt_is_made_by_the_next_run() {
    let rig = new_rig().await;
    rig.seed_due();
    let mut manager = rig.manager();
    stop_at_the_send(&mut manager);
    fail_closings(&manager, 2);
    let _ = rig.refresh(&mut manager).await;
    assert!(rig.backend.token_posts().is_empty(), "nothing was sent");
    end_the_run(&rig, manager).await;
    rig.at(T0 + 60);
    let mut next = rig.manager();
    assert_eq!(rig.receipts(), [("cancelled".to_owned(), None, None, false)]);
    assert_ne!(row_of(&rig).0, "signed_out");
    rig.refresh(&mut next).await.expect("the next renewal");
    assert_eq!(rig.backend.token_posts().len(), 1);
    assert_eq!(row_of(&rig).0, "ready");
}

#[tokio::test]
async fn r6_a_close_still_owed_when_the_run_ends_is_made_by_the_next_run() {
    let rig = new_rig().await;
    rig.seed_due();
    rig.backend.script(vec![Reply::json(503, "{}"), Reply::json(200, SUCCESS)]);
    let mut manager = rig.manager();
    fail_closings(&manager, 2);
    let _ = rig.refresh(&mut manager).await;
    end_the_run(&rig, manager).await;
    rig.at(T0 + 60);
    let mut next = rig.manager();
    assert_eq!(rig.receipts(), [("http_error".to_owned(), Some(503), None, false)]);
    assert_ne!(row_of(&rig).0, "signed_out");
    rig.refresh(&mut next).await.expect("the next renewal");
    assert_eq!(rig.backend.token_posts().len(), 2);
    assert_eq!(row_of(&rig).0, "ready");
}

#[tokio::test]
async fn r6_a_dead_token_whose_close_is_still_owed_stays_dead() {
    let rig = new_rig().await;
    rig.seed_due();
    rig.backend.script(vec![Reply::json(400, r#"{"error":"invalid_grant"}"#)]);
    let mut manager = rig.manager();
    let input = rig.stored_generation();
    fail_closings(&manager, 2);
    let _ = rig.refresh(&mut manager).await;
    end_the_run(&rig, manager).await;
    rig.at(T0 + 60);
    let mut next = rig.manager();
    assert_eq!(rig.receipts(), [("authentication_rejected".to_owned(), Some(400), None, true)]);
    assert_eq!(rig.fenced_generations().expect("fences"), [input], "the input stays fenced");
    let _ = next.refresh_now(&rig.client(), SystemTime::now()).await;
    assert_eq!(row_of(&rig).0, "sign_in_required");
    assert_eq!(rig.backend.token_posts().len(), 1);
}

/// A run that is cut off while its request is on its way. Returns the gate that
/// releases the answer, and the run's loss fence.
async fn run_cut_off_in_flight(rig: &Rig, status: u16, body: &str, closings_fail: usize, lose: bool) -> Arc<LossGate> {
    rig.seed_due();
    let gate = Arc::new(tokio::sync::Notify::new());
    // The second reply answers any later request: the last one repeats.
    rig.backend.script(vec![Reply { gate: Some(Arc::clone(&gate)), ..Reply::json(status, body) }, Reply::json(200, SUCCESS)]);
    let mut manager = rig.manager();
    plant(&manager, &[PersistFault::Fail]);
    fail_closings(&manager, closings_fail);
    tokio::select! {
        _ = rig.refresh(&mut manager) => panic!("the answer is held back"),
        () = async {
            while rig.backend.token_posts().is_empty() { tokio::time::sleep(Duration::from_millis(5)).await; }
        } => {}
    }
    let loss = Arc::clone(&manager.loss);
    if lose { loss.latch(); }
    drop(manager);
    gate.notify_one();
    // The task and its abandoned result are gone when only this handle remains.
    tokio::time::timeout(Duration::from_secs(10), async {
        while Arc::strong_count(&loss) > 1 { tokio::time::sleep(Duration::from_millis(5)).await; }
    }).await.expect("the exchange has ended");
    loss
}

#[tokio::test]
async fn r6_a_close_owed_by_an_abandoned_exchange_is_made_by_the_next_run() {
    let rig = new_rig().await;
    run_cut_off_in_flight(&rig, 503, "{}", 1, false).await;
    rig.at(T0 + 60);
    let mut next = rig.manager();
    assert_eq!(rig.receipts(), [("http_error".to_owned(), Some(503), None, false)]);
    rig.refresh(&mut next).await.expect("the next renewal");
    assert_eq!(rig.backend.token_posts().len(), 2);
}

/// The answer arrives after its run has ended: the stored row still says that the
/// old run was renewing.
#[tokio::test]
async fn r6_a_run_that_starts_after_a_rejection_asks_for_a_sign_in() {
    let rig = new_rig().await;
    run_cut_off_in_flight(&rig, 400, r#"{"error":"invalid_grant"}"#, 1, false).await;
    rig.at(T0 + 60);
    let lagging = rig.row();
    let next = rig.manager();
    assert_eq!(rig.receipts(), [("authentication_rejected".to_owned(), Some(400), None, true)]);
    let asks = ("sign_in_required".to_owned(), Some("refresh_token_rejected".to_owned()));
    assert_eq!(rig.state(), asks);
    drop(next);
    // As after a process that closed the record and stopped before it wrote the
    // status: the next one reads the receipt.
    rig.store.forget_refresh_memory();
    rig.store.write_collector_auth_row(&lagging, (T0 + 60) * 1_000).expect("the lagging status");
    assert_ne!(rig.state(), asks);
    let _later = rig.manager();
    assert_eq!(rig.state(), asks);
    assert_eq!(rig.backend.token_posts().len(), 1);
}

/// The exchange task lets go of the vault only once what it owes is recorded.
#[tokio::test]
async fn r6_the_vault_is_held_until_an_abandoned_closing_is_owed() {
    let rig = new_rig().await;
    rig.seed_due();
    let gate = Arc::new(tokio::sync::Notify::new());
    rig.backend.script(vec![Reply { gate: Some(Arc::clone(&gate)), ..Reply::json(503, "{}") }]);
    let mut manager = rig.manager();
    fail_closings(&manager, 1);
    tokio::select! {
        _ = rig.refresh(&mut manager) => panic!("the answer is held back"),
        () = async {
            while rig.backend.token_posts().is_empty() { tokio::time::sleep(Duration::from_millis(5)).await; }
        } => {}
    }
    let LegacyAuthPersistence::Hub(persistence) = &manager.persistence else { panic!("Hub persistence"); };
    let vault = Arc::downgrade(&persistence.vault);
    // Stands for the handle of the exchange task, so the test sees the moment
    // between the end of the exchange and the record of what it owes.
    let flight = manager.flight.clone();
    drop(manager);
    gate.notify_one();
    tokio::time::timeout(Duration::from_secs(10), flight.wait()).await.expect("the exchange ends");
    assert!(rig.store.owed_closing(CredentialSlot::OwnerApi).is_none());
    assert!(vault.upgrade().is_some(), "no next run can open the vault yet");
    drop(flight);
    assert!(rig.store.owed_closing(CredentialSlot::OwnerApi).is_some());
    assert!(vault.upgrade().is_none());
}

#[tokio::test]
async fn r2_an_abandoned_exchange_keeps_nothing_after_a_loss_of_sensitive_access() {
    for (status, body) in [(200, SUCCESS), (503, "{}")] {
        let rig = new_rig().await;
        run_cut_off_in_flight(&rig, status, body, 0, true).await;
        assert!(!rig.store.holds_successor(), "{status}");
        assert!(rig.store.owed_closing(CredentialSlot::OwnerApi).is_none(), "{status}");
    }
}

#[tokio::test]
async fn r2_a_held_pair_is_warned_of_once_and_its_run_is_not_collecting() {
    let rig = new_rig().await;
    crate::test_log_capture::arm();
    run_that_ends_with_an_unwritten_pair(&rig).await;
    assert_eq!(row_of(&rig).0, "persistence_pending");
    assert!(!row_of(&rig).3, "nothing collects after the run has ended");
    rig.store.open().expect("catalogue").execute_batch(
        "CREATE TRIGGER fixture_pair_write BEFORE UPDATE ON credential_pairs
         BEGIN SELECT RAISE(ABORT, 'fixture_store_failure'); END;",
    ).expect("store fault");
    assert!(build(&rig).is_err());
    assert!(!row_of(&rig).3);
    let log = crate::test_log_capture::read();
    assert_eq!(log.matches("refreshed_login_not_stored").count(), 1, "{log}");
    assert!(log.contains("leave the Hub running"), "{log}");
    for secret in [renewed().as_str(), "refresh-1", "refresh-0"] {
        assert!(!log.contains(secret));
    }
}

fn signed_out() -> (String, Option<String>) {
    ("signed_out".to_owned(), Some("access_token_rejected".to_owned()))
}

/// Tesla answers a renewal with a 503, the first `closings_fail` tries to record
/// that answer fail, and the access token is then rejected.
async fn signed_out_with_an_open_receipt(rig: &Rig, closings_fail: usize) -> LegacyAuthManager {
    rig.seed_due();
    rig.backend.script(vec![Reply::json(503, "{}"), Reply::json(200, SUCCESS)]);
    let mut manager = rig.manager();
    fail_closings(&manager, closings_fail);
    let _ = rig.refresh(&mut manager).await;
    manager.stop_account(SignOutReason::AccessTokenRejected);
    assert_eq!(rig.state(), signed_out());
    assert!(rig.unresolved().expect("fixture status"), "the answer is still to be recorded");
    manager
}

fn assert_sign_out_lifted(rig: &Rig) {
    assert_eq!(rig.receipts(), [("http_error".to_owned(), Some(503), None, false)]);
    assert_eq!(rig.state().0, "ready");
    assert_eq!(rig.backend.token_posts().len(), 1);
}

#[tokio::test]
async fn r6_an_owner_retry_records_the_owed_answer_before_it_lifts_the_sign_out() {
    let rig = new_rig().await;
    let mut manager = signed_out_with_an_open_receipt(&rig, 1).await;
    manager.owner_retry().expect("the sign-out is lifted");
    assert_sign_out_lifted(&rig);
    drop(manager);
    let _next = rig.manager();
    assert_sign_out_lifted(&rig);
}

#[tokio::test]
async fn r6_an_owner_retry_that_cannot_record_the_answer_keeps_the_sign_out() {
    let rig = new_rig().await;
    let mut manager = signed_out_with_an_open_receipt(&rig, 2).await;
    assert!(matches!(manager.owner_retry(), Err(LegacyAuthError::AuthUnavailable { retry_at: Some(_) })));
    assert_eq!(rig.state(), signed_out());
    assert!(rig.unresolved().expect("fixture status"));
    // The store recovers: the answer is recorded when its time comes.
    rig.at(T0 + 60);
    manager.service();
    assert_eq!(rig.state(), signed_out());
    manager.owner_retry().expect("the sign-out is lifted");
    assert_sign_out_lifted(&rig);
}

/// A run signed out over a refresh token that Tesla rejected.
async fn sign_out_over_a_rejected_token(rig: &Rig) -> LegacyAuthManager {
    rig.seed_due();
    rig.backend.script(vec![Reply::json(400, r#"{"error":"invalid_grant"}"#), Reply::json(200, SUCCESS)]);
    let mut manager = rig.manager();
    let _ = rig.refresh(&mut manager).await;
    assert_eq!(rig.state().0, "sign_in_required");
    manager.stop_account(SignOutReason::AccessTokenRejected);
    assert_eq!(rig.state(), signed_out());
    manager
}

/// Retry while a read fails, then again once it succeeds.
fn retry_over_a_failed_read(rig: &Rig, mut manager: LegacyAuthManager, fail: impl Fn(bool)) {
    fail(true);
    assert_eq!(manager.owner_retry(), Err(LegacyAuthError::AuthUnavailable { retry_at: None }));
    assert_eq!(rig.state(), signed_out());
    fail(false);
    manager.owner_retry().expect("the sign-out is lifted");
    assert_eq!(rig.state(), ("sign_in_required".to_owned(), Some("refresh_token_rejected".to_owned())));
    assert_eq!(rig.backend.token_posts().len(), 1);
}

#[tokio::test]
async fn r6_a_sign_out_stays_while_the_rejection_it_covers_cannot_be_read() {
    let rig = new_rig().await;
    let manager = sign_out_over_a_rejected_token(&rig).await;
    retry_over_a_failed_read(&rig, manager, |fails| rig.store.test_fail_rejection_read(fails));
}

#[tokio::test]
async fn r6_a_sign_out_stays_while_the_open_attempts_cannot_be_read() {
    let rig = new_rig().await;
    let manager = sign_out_over_a_rejected_token(&rig).await;
    retry_over_a_failed_read(&rig, manager, |fails| {
        let (from, to) = if fails {
            ("credential_refresh_attempts", "fixture_hidden_attempts")
        } else {
            ("fixture_hidden_attempts", "credential_refresh_attempts")
        };
        rig.store.open().expect("catalogue")
            .execute_batch(&format!("ALTER TABLE {from} RENAME TO {to};"))
            .expect("store fault");
    });
}
