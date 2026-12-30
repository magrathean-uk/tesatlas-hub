// SPDX-License-Identifier: AGPL-3.0-only

// Faults of work the collection does not depend on: the address lookup, the socket that
// refuses vehicle commands, and another holder of the publication gate. None of them
// ends a run or holds up its restart. Synthetic data; no network.

fn address_job_status(store: &HubStore) -> String {
    store
        .open()
        .expect("database")
        .query_row(
            "SELECT status FROM address_enrichment_jobs WHERE job_key = 'enrichment-job'",
            [],
            |row| row.get(0),
        )
        .expect("job status")
}

fn supervised_lookup(
    bed: &GuardBed,
    config: &HubConfig,
    now_ms: i64,
    not_before: &mut Option<Instant>,
) -> Result<(), CollectorError> {
    guard_block_on(run_address_enrichment_supervised(
        &bed.store,
        config,
        &CursorKey::from_bytes([7; 32]),
        &[],
        now_ms,
        Some(&bed.admission),
        &bed.guard,
        not_before,
    ))
}

#[test]
fn a_store_fault_of_the_address_lookup_is_put_off_and_ends_no_run() {
    // The answer is cached, so every step after the claim is the store's alone. The
    // status is what the fault leaves; a claimed job is free again after its lease.
    for (fault, clear, left) in [
        ("BEGIN IMMEDIATE", "ROLLBACK", "pending"),
        (
            "CREATE TRIGGER full_volume BEFORE UPDATE ON address_enrichment_jobs
             WHEN NEW.status = 'running' BEGIN SELECT RAISE(ABORT, 'full'); END;",
            "DROP TRIGGER full_volume;",
            "pending",
        ),
        (
            "CREATE TRIGGER full_volume BEFORE UPDATE ON address_enrichment_jobs
             WHEN NEW.status = 'complete' BEGIN SELECT RAISE(ABORT, 'full'); END;",
            "DROP TRIGGER full_volume;",
            "running",
        ),
    ] {
        let (_temporary, bed, config) = p3bf2_enrichment_rig(true);
        // The first row's claim is refused only after the whole busy timeout.
        shorten_busy_timeout(&bed.store);
        let other = bed.store.open().expect("another connection");
        other.execute_batch(fault).expect("the fault");
        let mut not_before = None;
        supervised_lookup(&bed, &config, 1_000, &mut not_before)
            .expect("a store fault must not end the run");
        other.execute_batch(clear).expect("the fault clears");
        assert_eq!(address_job_status(&bed.store), left, "{fault}");
        // The next passes leave the lookup alone until its time has come.
        let retry = not_before.expect("the lookup is put off");
        assert!(retry > Instant::now() + Duration::from_secs(30), "{fault}");
        supervised_lookup(&bed, &config, 1_000_000, &mut not_before).expect("a waiting pass");
        assert_eq!(address_job_status(&bed.store), left, "{fault}");
        not_before = None;
        supervised_lookup(&bed, &config, 1_000_000, &mut not_before).expect("the next attempt");
        assert_eq!(address_job_status(&bed.store), "complete", "{fault}");
    }
}

#[test]
fn an_empty_address_queue_is_not_a_reason_to_write() {
    let (_temporary, bed, config) = p3bf2_enrichment_rig(true);
    let mut not_before = None;
    supervised_lookup(&bed, &config, 1_000, &mut not_before).expect("the only job");
    // Another writer would stop a claim. With no job due none is tried.
    let other = bed.store.open().expect("another connection");
    other.execute_batch("BEGIN IMMEDIATE").expect("another writer");
    supervised_lookup(&bed, &config, 2_000, &mut not_before).expect("an empty queue");
    assert_eq!(not_before, None, "nothing failed");
}

#[test]
fn the_loss_of_the_admission_during_the_address_lookup_still_ends_the_run() {
    let (_temporary, bed, config) = p3bf2_enrichment_rig(true);
    bed.guard.fence().set();
    let result = supervised_lookup(&bed, &config, 1_000, &mut None);
    refused_with_the_sensitive_failure("enrichment-claim", &result);
}

#[tokio::test]
async fn an_occupied_command_socket_path_leaves_the_run_without_the_socket() {
    let temporary = crate::private_tempdir().expect("temporary Hub");
    let path = temporary.path().join(RESIDENT_CONTROL_SOCKET_NAME);
    fs::write(&path, b"not a socket").expect("a foreign file");
    assert!(ResidentControlSocket::bind_for_run(temporary.path()).is_none());
    assert_eq!(fs::read(&path).expect("the file is kept"), b"not a socket");
    fs::remove_file(&path).expect("the path is free");
    assert!(ResidentControlSocket::bind_for_run(temporary.path()).is_some());
}

#[tokio::test]
async fn a_finished_run_does_not_wait_for_another_holder_of_the_publication_gate() {
    let temporary = crate::private_tempdir().expect("temporary Hub");
    let store = HubStore::initialize(temporary.path()).expect("Hub store");
    let admission =
        crate::auth::credential_vault::fixtures::fixture_admission(&store, temporary.path());
    let lease = store
        .acquire_supervised_collector_lease(current_epoch_millis().expect("clock"))
        .expect("collector lease");
    let _held_elsewhere = store.try_acquire_publication_gate().expect("the gate");
    let (heartbeat_shutdown, stop) = oneshot::channel::<()>();
    let mut heartbeat = tokio::spawn(async move {
        let _ = stop.await;
        Ok::<(), CollectorError>(())
    });
    let result = timeout(
        Duration::from_secs(30),
        finish_supervised_collector(
            &store,
            lease,
            Err(CollectorError::ExportPublicationTask),
            &mut heartbeat,
            Some(heartbeat_shutdown),
            false,
            StopRecord::Recorded,
            AdmissionLoss::default(),
            Some(&*admission),
            &ReplayJob::default(),
        ),
    )
    .await
    .expect("the run ends while the gate is held elsewhere");
    assert!(matches!(result, Err(CollectorError::ExportPublicationTask)), "{result:?}");
    assert!(
        store
            .supervised_collector_lease_status()
            .expect("lease query")
            .is_none(),
        "the lease is released, so the next run can start"
    );
}
