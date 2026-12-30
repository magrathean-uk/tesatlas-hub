// SPDX-License-Identifier: AGPL-3.0-only
// The real loop over two stops: the owner's retry of a sign-out while Tesla's
// answer is still to be recorded or a renewal that was never sent is still to be
// cancelled, and a start that lifts a stored refusal but cannot read what the
// refusal covers.

/// [`StopBed::run`] with the loop under a controlled cadence, so that the retry is
/// read without sitting through the five-second settings refresh.
async fn r6_run_controlled(
    bed: &StopBed,
    manager: LegacyAuthManager,
) -> (RunningLoop, Arc<SupervisedCollectorTestSeam>, Arc<CadenceControl>, Arc<ManualClock>) {
    let region = manager.region();
    let auth = CollectionAuth::Legacy {
        manager: Arc::new(tokio::sync::Mutex::new(manager)),
        fuse: Arc::new(tokio::sync::Mutex::new(LegacyAuthFuse::default())),
        refresh: Arc::new(LegacyRefreshCoordinator::default()),
        allow_refresh: true,
        region,
    };
    let config = supervised_restart_test_config(bed.temporary.path());
    let clock = controlled_cadence_clock();
    let seam = Arc::new(SupervisedCollectorTestSeam::default());
    let control = seam.control_cadence(&clock);
    let (ready_tx, ready_rx) = oneshot::channel();
    let (shutdown, shutdown_rx) = oneshot::channel();
    let task_store = bed.store.clone();
    let client = bed.client.clone();
    let mut task = tokio::spawn(SUPERVISED_COLLECTOR_TEST_SEAM.scope(
        Arc::clone(&seam),
        async move {
            run_supervised_with_access(
                &task_store,
                &config,
                supervised_restart_test_cadence(),
                client,
                auth,
                "ws://127.0.0.1:9/streaming/".to_owned(),
                CursorKey::from_bytes([0xB2; 32]),
                Some(ready_tx),
                RunWriteGuard::for_run(None),
                async move {
                    let _ = shutdown_rx.await;
                },
            )
            .await
        },
    ));
    let _cursor =
        wait_for_supervised_signal_or_abort("collector readiness", &mut task, ready_rx).await;
    (RunningLoop { task, shutdown }, seam, control, clock)
}

/// [`k6_wait_for`] for a controlled loop: grant every timer it asks for until
/// `condition` holds.
async fn r6_step_until(
    control: &CadenceControl,
    task: &mut JoinHandle<Result<(), CollectorError>>,
    label: &str,
    mut condition: impl FnMut() -> bool,
) {
    let deadline = Instant::now() + SUPERVISED_RESTART_WAIT;
    while !condition() {
        if task.is_finished() {
            let result = (&mut *task).await;
            panic!("{label}: the collector ended first: {result:?}");
        }
        assert!(Instant::now() < deadline, "{label} timeout");
        tokio::select! {
            event = control.next() => {
                if let CadenceEvent::Wait { at, duration } = event {
                    let now = control.clock().mono_now();
                    if at + duration > now {
                        control.clock().advance(at + duration - now);
                    }
                }
                control.resume();
            }
            () = sleep(Duration::from_millis(20)) => {}
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn r6_an_owner_retry_in_the_loop_records_the_owed_answer_and_lifts_the_sign_out() {
    use crate::legacy_auth::{
        SignOutReason,
        state::{AuthStatus, AuthStop, FuseSnapshot, StoppedMode},
    };

    // The first retry meets no failed close, then one.
    for failures in [0, 1] {
        let bed = StopBed::new().await;
        let generation = bed.store_pair("loop-access", "loop-refresh");
        let now = epoch_seconds_of(SystemTime::now());
        let signed_out = AuthStatus::stopped(
            AuthStop::SignedOut(SignOutReason::AccessTokenRejected),
            generation,
            StoppedMode::Legacy,
            false,
            FuseSnapshot::default(),
            false,
        );
        bed.store
            .write_collector_auth_row(&signed_out.to_row(), now * 1_000)
            .expect("stored stop");
        let mut manager = bed.unit(Some(StreamRegion::Global));
        // Only the retry records the answer while the test runs.
        manager.test_owe_an_answer(now + 3_600, failures);
        let (mut running, seam, control, clock) = r6_run_controlled(&bed, manager).await;
        let recorded = || {
            bed.store
                .open()
                .expect("catalogue")
                .query_row(
                    "SELECT COUNT(*) FROM outbound_request_receipts WHERE outcome = 'http_error'",
                    [],
                    |row| row.get::<_, i64>(0),
                )
                .expect("receipts")
                == 1
        };
        let retry = || {
            bed.store
                .insert_collector_owner_action(
                    "retry_collection",
                    None,
                    clock.wall_now_ms().expect("clock"),
                )
                .expect("retry row");
        };
        let applied = || {
            bed.store
                .pending_collector_owner_actions()
                .map(|pending| pending.is_empty())
                .unwrap_or(false)
        };
        let signed_out_row =
            Some(("signed_out".to_owned(), Some("access_token_rejected".to_owned())));
        r6_step_until(&control, &mut running.task, "the sign-out", || {
            bed.lease_state() == "auth_terminal"
        })
        .await;
        assert!(!recorded());
        if failures > 0 {
            retry();
            r6_step_until(&control, &mut running.task, "the first retry", applied).await;
            // Three more settings refreshes, each with its own iteration.
            let seen = seam.settings_refreshes();
            r6_step_until(&control, &mut running.task, "the loop goes on", || {
                seam.settings_refreshes() >= seen + 3
            })
            .await;
            assert_eq!(bed.auth_state(), signed_out_row, "the sign-out stays");
            assert!(!recorded());
            assert_eq!(bed.fake.owner_requests(), 0);
        }
        retry();
        r6_step_until(&control, &mut running.task, "the lifted sign-out", || {
            recorded() && bed.auth_state().is_some_and(|(state, _)| state == "ready")
        })
        .await;
        r6_step_until(&control, &mut running.task, "the list after the retry", || {
            bed.fake.owner_requests() >= 1
        })
        .await;
        assert_eq!(bed.fake.token_requests(), 0, "the retry rotates nothing");
        control.resume();
        running.stop().await;
    }
}

/// The store can be read, but it cannot write the cancellation of a renewal that
/// was never sent: the sign-out stays until it can.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn r6_an_owner_retry_in_the_loop_keeps_the_sign_out_while_a_cancellation_is_owed() {
    use crate::legacy_auth::{
        SignOutReason,
        state::{AuthStatus, AuthStop, FuseSnapshot, StoppedMode},
    };

    let bed = StopBed::new().await;
    let generation = bed.store_pair("loop-access", "loop-refresh");
    let now = epoch_seconds_of(SystemTime::now());
    let signed_out = AuthStatus::stopped(
        AuthStop::SignedOut(SignOutReason::AccessTokenRejected),
        generation,
        StoppedMode::Legacy,
        false,
        FuseSnapshot::default(),
        false,
    );
    bed.store
        .write_collector_auth_row(&signed_out.to_row(), now * 1_000)
        .expect("stored stop");
    let manager = bed.unit(Some(StreamRegion::Global));
    bed.store
        .open()
        .expect("catalogue")
        .execute_batch(
            "CREATE TRIGGER fixture_cancel BEFORE UPDATE ON outbound_request_receipts
             WHEN NEW.outcome = 'cancelled'
             BEGIN SELECT RAISE(ABORT, 'fixture_store_failure'); END;",
        )
        .expect("store fault");
    manager.test_owe_a_cancellation();
    let (mut running, seam, control, clock) = r6_run_controlled(&bed, manager).await;
    let renewals = |outcome: &str| {
        bed.store
            .open()
            .expect("catalogue")
            .query_row(
                "SELECT COUNT(*) FROM outbound_request_receipts
                  WHERE operation = 'token_refresh' AND outcome = ?1",
                [outcome],
                |row| row.get::<_, i64>(0),
            )
            .expect("receipts")
    };
    let retry = || {
        bed.store
            .insert_collector_owner_action(
                "retry_collection",
                None,
                clock.wall_now_ms().expect("clock"),
            )
            .expect("retry row");
    };
    let applied = || {
        bed.store
            .pending_collector_owner_actions()
            .map(|pending| pending.is_empty())
            .unwrap_or(false)
    };
    let signed_out_row =
        Some(("signed_out".to_owned(), Some("access_token_rejected".to_owned())));
    r6_step_until(&control, &mut running.task, "the sign-out", || {
        bed.lease_state() == "auth_terminal"
    })
    .await;
    retry();
    r6_step_until(&control, &mut running.task, "the first retry", applied).await;
    // Three more settings refreshes, each with its own iteration.
    let seen = seam.settings_refreshes();
    r6_step_until(&control, &mut running.task, "the loop goes on", || {
        seam.settings_refreshes() >= seen + 3
    })
    .await;
    assert_eq!(bed.auth_state(), signed_out_row, "the sign-out stays");
    assert_eq!(renewals("started"), 1, "the reservation is still open");
    assert_eq!(bed.fake.owner_requests(), 0);

    bed.store
        .open()
        .expect("catalogue")
        .execute_batch("DROP TRIGGER fixture_cancel;")
        .expect("store recovers");
    retry();
    r6_step_until(&control, &mut running.task, "the lifted sign-out", || {
        renewals("cancelled") == 1 && bed.auth_state().is_some_and(|(state, _)| state == "ready")
    })
    .await;
    r6_step_until(&control, &mut running.task, "the list after the retry", || {
        bed.fake.owner_requests() >= 1
    })
    .await;
    assert_eq!(bed.fake.token_requests(), 0, "nothing was sent for the reservation");
    control.resume();
    running.stop().await;
}

/// The start has committed the lift of a stored refusal when the read fails once.
/// It ends; the next one shows what the store holds.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn r6_a_start_that_cannot_read_what_a_lifted_refusal_covers_fails_and_the_next_one_reads_it()
{
    use crate::{
        auth::credential_envelope::CredentialSlot,
        db::OutboundRequestOutcome,
    };

    for rejected in [false, true] {
        let bed = StopBed::new().await;
        let generation = bed.store_pair("loop-access", "loop-refresh");
        if rejected {
            let vault = crate::auth::credential_vault::fixtures::legacy_vault(
                &bed.store,
                bed.temporary.path(),
            );
            let receipt = vault
                .begin_refresh(CredentialSlot::OwnerApi, generation)
                .expect("an attempt");
            vault
                .close_refresh(
                    receipt,
                    generation,
                    OutboundRequestOutcome::AuthenticationRejected,
                    Some(400),
                    None,
                    false,
                )
                .expect("a rejected token");
        }
        // A refusal stored by a run under another configuration.
        p3_seed_c3(&bed.store, "legacy", &"f".repeat(64), "owner_api_refused");
        p3_seed_c5_refusal(&bed.store, "legacy");

        let manager = bed.unit(Some(StreamRegion::Global));
        bed.store.test_fail_rejection_read(true);
        let region = manager.region();
        let auth = CollectionAuth::Legacy {
            manager: Arc::new(tokio::sync::Mutex::new(manager)),
            fuse: Arc::new(tokio::sync::Mutex::new(LegacyAuthFuse::default())),
            refresh: Arc::new(LegacyRefreshCoordinator::default()),
            allow_refresh: true,
            region,
        };
        let config = supervised_restart_test_config(bed.temporary.path());
        let failed = timeout(
            SUPERVISED_RESTART_WAIT,
            run_supervised_with_access(
                &bed.store,
                &config,
                supervised_restart_test_cadence(),
                bed.client.clone(),
                auth,
                "ws://127.0.0.1:9/streaming/".to_owned(),
                CursorKey::from_bytes([0xB2; 32]),
                None,
                RunWriteGuard::for_run(None),
                std::future::pending::<()>(),
            ),
        )
        .await
        .expect("the start ends by itself");
        assert!(
            matches!(
                failed,
                Err(CollectorError::LegacyAuth(LegacyAuthError::AuthUnavailable { retry_at: None }))
            ),
            "{failed:?}"
        );
        assert_ne!(
            bed.auth_state().map(|(state, _)| state),
            Some("api_refused".to_owned()),
            "the failed run does not write the refusal back"
        );
        assert_eq!(bed.fake.owner_requests(), 0);

        bed.store.test_fail_rejection_read(false);
        let mut running = bed.run(bed.unit(Some(StreamRegion::Global))).await;
        let shown = if rejected {
            ("sign_in_required".to_owned(), Some("refresh_token_rejected".to_owned()))
        } else {
            ("ready".to_owned(), None)
        };
        k6_wait_for(&mut running.task, "the state the store holds", || {
            bed.auth_state() == Some(shown.clone())
        })
        .await;
        k6_wait_for(&mut running.task, "the list", || bed.fake.owner_requests() >= 1).await;
        assert_eq!(bed.fake.token_requests(), 0);
        running.stop().await;
    }
}
