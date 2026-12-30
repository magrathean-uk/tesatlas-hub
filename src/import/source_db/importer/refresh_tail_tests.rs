// SPDX-License-Identifier: AGPL-3.0-only

// H1: the tail probe and the append path against the disposable two-car
// PostgreSQL fixture (the same one the view refresh tests use). Tests marked
// "scale" need the fixture with the scale history (124,800 positions of car
// 101) or its sparse variant (9,480); the others run on the small one.

impl ViewFixture {
    /// One checkpoint-first refresh of the given scope, as the automatic refresh runs it.
    async fn scoped_first(
        &self,
        scope: HistoryRefreshScope,
    ) -> Option<(SourceDbImportReport, Option<HistoryViewRefreshStats>)> {
        refresh_from_checkpoint(
            &self.store, &self.source, &self.password, &self.request, self.vehicle, view_refresh_limits(), 0,
            scope, &mut HistoryRefreshNotes::default(), &mut None,
        )
        .await
        .expect("scoped checkpoint-first refresh")
    }

    async fn probe(&self) -> crate::source_db_reader::TailProbe {
        crate::source_db_reader::TailProbe::connect(&self.source, &self.password, 101, view_refresh_limits())
            .await
            .expect("tail probe session")
    }

    /// A closed drive of `positions` positions and a two-sample charge, in one transaction.
    fn trial_sql(trial: i64, positions: i64) -> String {
        let drive = 5_000 + trial;
        let process = 6_000 + trial;
        let first = 200_000_000 + trial * 10_000;
        let last = first + positions - 1;
        let minute = trial % 50;
        format!(
            "INSERT INTO public.drives (id, car_id, start_date, start_km) VALUES ({drive}, 101, '2026-12-02 10:{minute:02}:00', 200.0);
             INSERT INTO public.positions (id, car_id, drive_id, date, latitude, longitude, odometer)
                SELECT {first} + g, 101, {drive}, timestamp '2026-12-02 10:{minute:02}:00' + g * interval '1 second',
                       -38.0 + g * 0.00001, -15.0, 200.0 + g * 0.001
                  FROM generate_series(0, {positions} - 1) AS g;
             UPDATE public.drives SET end_date = '2026-12-02 11:{minute:02}:00', start_position_id = {first},
                    end_position_id = {last}, end_km = 230.0, distance = 30.0, duration_min = 60
              WHERE id = {drive};
             INSERT INTO public.charging_processes (id, car_id, position_id, start_date, end_date, charge_energy_added, duration_min)
                VALUES ({process}, 101, {last}, '2026-12-02 11:{minute:02}:30', '2026-12-02 12:{minute:02}:30', 9.0, 60);
             INSERT INTO public.charges (id, charging_process_id, date, battery_level, charge_energy_added, charger_power, ideal_battery_range_km)
                VALUES ({first}, {process}, '2026-12-02 11:{minute:02}:30', 40, 0.0, 11, 150.0),
                       ({first} + 1, {process}, '2026-12-02 12:{minute:02}:30', 60, 9.0, 0, 250.0)"
        )
    }
}

#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture"]
async fn settings_only_changes_wake_the_tail_and_respect_the_selected_car() {
    use crate::source_db_reader::{TailProbe, TailSnapshot, TailVerdict};

    async fn changed(probe: &TailProbe, before: &TailSnapshot) -> TailSnapshot {
        let started = std::time::Instant::now();
        loop {
            let now = probe.read().await.expect("settings probe");
            match now.verdict_since(before) {
                TailVerdict::Tail => return now,
                TailVerdict::Unchanged => (),
                other => panic!("unexpected verdict: {other:?}"),
            }
            assert!(started.elapsed() < std::time::Duration::from_secs(15), "settings counter did not flush");
            tokio::time::sleep(std::time::Duration::from_millis(250)).await;
        }
    }

    let fixture = view_fixture("tail-settings").await;
    let probe = fixture.probe().await;
    let mut baseline = probe.read().await.expect("baseline");
    assert_eq!(probe.read().await.unwrap().verdict_since(&baseline), TailVerdict::Unchanged);
    let head = fixture.store.v2_head(fixture.vehicle).unwrap();
    fixture.change("other car", "UPDATE public.car_settings SET suspend_min = suspend_min + 1 WHERE id = 202").await;
    baseline = changed(&probe, &baseline).await;
    match fixture.scoped_first(HistoryRefreshScope::Tail).await {
        Some((report, None)) => assert!(report.skipped),
        other => panic!("another car must not republish: {other:?}"),
    }
    assert_eq!(fixture.store.v2_head(fixture.vehicle).unwrap(), head);
    assert_eq!(probe.read().await.unwrap().verdict_since(&baseline), TailVerdict::Unchanged);

    for (label, sql) in [
        ("capacity", "UPDATE public.car_settings SET usable_kwh_new = 73.51 WHERE id = 101"),
        ("projected setting", "UPDATE public.car_settings SET suspend_min = suspend_min + 1 WHERE id = 101"),
        ("global setting", "UPDATE public.settings SET unit_of_length = 'mi' WHERE id = 100"),
    ] {
        let stored = fixture.store.history_refresh_basis(fixture.vehicle).unwrap().unwrap().1;
        fixture.change(label, sql).await;
        baseline = changed(&probe, &baseline).await;
        let (lease, car, schema) = crate::source_db_reader::open_exported_snapshot_lease(
            &fixture.source, &fixture.password, 101, view_refresh_limits(),
        ).await.unwrap();
        let current = crate::source_db_reader::read_source_db_tail_checkpoint(
            &lease, &fixture.source, &fixture.password, car, view_refresh_limits(), &schema.fingerprint, &stored, 1,
        ).await.unwrap();
        lease.finish().await.unwrap();
        let changes = current.refresh_changes(&stored).expect("comparable basis");
        let table = if label == "global setting" { "settings" } else { "car_settings" };
        assert_eq!(changes.tables, [table], "{label}");
        assert_eq!((changes.position_ranges, changes.charge_ranges), (0, 0));
        match fixture.scoped_first(HistoryRefreshScope::Tail).await {
            Some((report, Some(_))) => assert!(!report.skipped, "{label}"),
            other => panic!("{label}: expected a changed view: {other:?}"),
        }
        match fixture.scoped_first(HistoryRefreshScope::Tail).await {
            Some((report, None)) => assert!(report.skipped, "{label}: duplicate"),
            other => panic!("{label}: repeated refresh: {other:?}"),
        }
        assert_eq!(probe.read().await.unwrap().verdict_since(&baseline), TailVerdict::Unchanged);
    }
    probe.finish().await;
}

/// The tail checkpoint is the full checkpoint of the same snapshot: after an
/// append, and after an edit of a small table, but it does not see an edit of
/// an older position (the probe's counters send that to the full comparison).
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture with the sparse scale history"]
async fn tail_checkpoint_equals_the_full_checkpoint_after_an_append_and_misses_only_an_old_edit() {
    let fixture = view_fixture("tail-parity").await;
    let stored = fixture.store.history_refresh_basis(fixture.vehicle).unwrap().expect("basis").1;
    let read = |scope: HistoryRefreshScope| {
        let (source, password, stored) = (&fixture.source, &fixture.password, &stored);
        async move {
            let (lease, car, schema) =
                crate::source_db_reader::open_exported_snapshot_lease(source, password, 101, view_refresh_limits())
                    .await
                    .expect("snapshot");
            let started = std::time::Instant::now();
            let checkpoint = match scope {
                HistoryRefreshScope::Full => crate::source_db_reader::read_source_db_position_checkpoint(
                    &lease, source, password, car, view_refresh_limits(), &schema.fingerprint,
                )
                .await
                .expect("full checkpoint"),
                HistoryRefreshScope::Tail | HistoryRefreshScope::Recent => crate::source_db_reader::read_source_db_tail_checkpoint(
                    &lease, source, password, car, view_refresh_limits(), &schema.fingerprint, stored,
                    if scope == HistoryRefreshScope::Recent { 64 } else { 1 },
                )
                .await
                .expect("tail checkpoint"),
            };
            let elapsed = started.elapsed();
            lease.finish().await.expect("finish");
            (checkpoint, elapsed)
        }
    };

    let (full, full_time) = read(HistoryRefreshScope::Full).await;
    let (tail, tail_time) = read(HistoryRefreshScope::Tail).await;
    assert_eq!(tail, full, "an unchanged source");
    eprintln!("checkpoint time, unchanged: full {full_time:?}, tail {tail_time:?}");

    fixture.change("append", &ViewFixture::trial_sql(0, 3_000)).await;
    let (full, full_time) = read(HistoryRefreshScope::Full).await;
    let (tail, tail_time) = read(HistoryRefreshScope::Tail).await;
    assert_eq!(tail, full, "after an appended closed drive with 3,000 positions and a charge");
    assert_eq!(tail.refresh_changes(&stored).map(|changes| changes.position_ranges > 0), Some(true));
    eprintln!("checkpoint time, appended drive: full {full_time:?}, tail {tail_time:?}");

    fixture.change("session edit", "UPDATE public.drives SET distance = 31.5 WHERE id = 1101").await;
    let (full, _) = read(HistoryRefreshScope::Full).await;
    let (tail, _) = read(HistoryRefreshScope::Tail).await;
    assert_eq!(tail, full, "an edited session row is in the fresh basis");

    fixture.change("old position edit", "UPDATE public.positions SET latitude = latitude + 0.0001 WHERE id = 1301").await;
    let (full, _) = read(HistoryRefreshScope::Full).await;
    let (tail, _) = read(HistoryRefreshScope::Tail).await;
    assert_ne!(tail, full, "an old position edit is only in the full checkpoint");
}

/// The `Recent` scope: an edit inside its window is applied incrementally
/// and explained; one older than the window is reported as unexplained, and
/// the full comparison finds it.
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture with the sparse scale history"]
async fn a_recent_refresh_applies_a_recent_edit_and_reports_an_old_one_as_unexplained() {
    let fixture = view_fixture("tail-recent").await;
    // An append, then the edit a recorder's elevation back-fill makes of its positions.
    fixture.change("append", &ViewFixture::trial_sql(0, 3_000)).await;
    assert!(matches!(fixture.scoped_first(HistoryRefreshScope::Tail).await, Some((_, Some(_)))));
    fixture.change("elevation", "UPDATE public.positions SET elevation = 120 WHERE drive_id = 5000 AND id % 2 = 0").await;
    let mut notes = HistoryRefreshNotes::default();
    let outcome = refresh_from_checkpoint(
        &fixture.store, &fixture.source, &fixture.password, &fixture.request, fixture.vehicle, view_refresh_limits(), 0,
        HistoryRefreshScope::Recent, &mut notes, &mut None,
    )
    .await
    .expect("recent refresh");
    assert!(matches!(&outcome, Some((report, Some(_))) if !report.skipped), "{outcome:?}");
    assert!(!notes.unexplained_edit, "a recent range changed");
    fixture.assert_equals_fresh_import("recent edit").await;
    fixture.assert_checkpoint_only("full comparison after the recent refresh").await;

    // An edit far below the window.
    fixture.change("old edit", "UPDATE public.positions SET latitude = latitude + 0.0001 WHERE id = 1301").await;
    let mut notes = HistoryRefreshNotes::default();
    let outcome = refresh_from_checkpoint(
        &fixture.store, &fixture.source, &fixture.password, &fixture.request, fixture.vehicle, view_refresh_limits(), 0,
        HistoryRefreshScope::Recent, &mut notes, &mut None,
    )
    .await
    .expect("recent refresh");
    assert!(matches!(&outcome, Some((report, None)) if report.skipped), "nothing recent changed: {outcome:?}");
    assert!(notes.unexplained_edit, "an older row changed");
    // The full comparison finds it.
    let (_, stats) = fixture.incremental("old edit, full comparison").await;
    assert!(stats.affected_drives >= 1, "{stats:?}");
    fixture.assert_equals_fresh_import("old edit").await;
}

/// The append path re-projects the appended drive and charge, equals a fresh
/// import, and leaves nothing for the full comparison to find.
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture with the sparse scale history"]
async fn tail_refresh_applies_an_appended_drive_and_charge_and_the_full_comparison_agrees() {
    let fixture = view_fixture("tail-append").await;
    match fixture.scoped_first(HistoryRefreshScope::Tail).await {
        Some((report, None)) => assert!(report.skipped && report.projected_rows == 0, "{report:?}"),
        other => panic!("an unchanged source: {other:?}"),
    }
    fixture.change("append", &ViewFixture::trial_sql(0, 3_000)).await;
    let (report, stats) = match fixture.scoped_first(HistoryRefreshScope::Tail).await {
        Some((report, Some(stats))) => (report, stats),
        other => panic!("expected an incremental tail refresh, got {other:?}"),
    };
    assert!(!report.skipped);
    assert_eq!(stats.writes.drives_written, 1, "{stats:?}");
    assert_eq!(stats.writes.charges_written, 1, "{stats:?}");
    assert_eq!(stats.writes.samples_written, 2, "{stats:?}");
    let model = fixture.assert_equals_fresh_import("tail append").await;
    assert!(view_ids(&model, "drives").contains(&5_000) && view_ids(&model, "charges").contains(&6_000));
    // What the full checkpoint compares with is the basis the tail refresh committed.
    fixture.assert_checkpoint_only("full comparison after the tail refresh").await;
    // A second tail refresh finds nothing.
    match fixture.scoped_first(HistoryRefreshScope::Tail).await {
        Some((report, None)) => assert!(report.skipped, "{report:?}"),
        other => panic!("a repeated tail refresh: {other:?}"),
    }
}

/// A tail refresh that finds the change out of the incremental path's reach
/// returns `None`, which sends the caller to the full import, exactly as the
/// full-scope refresh does.
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture"]
async fn a_small_history_takes_the_full_path_from_a_tail_trigger() {
    let fixture = view_fixture("tail-small").await;
    fixture.change("append", VIEW_APPEND_DRIVE_AND_CHARGE).await;
    // The production row cap leaves a history this small to the full path.
    let (_, _, _) = (&fixture.store, &fixture.source, &fixture.vehicle);
    let outcome = refresh_from_checkpoint(
        &fixture.store, &fixture.source, &fixture.password, &fixture.request, fixture.vehicle,
        view_refresh_limits(), view_refresh_limits().maximum_rows, HistoryRefreshScope::Tail, &mut HistoryRefreshNotes::default(), &mut None,
    )
    .await
    .expect("tail refresh");
    assert!(outcome.is_none(), "a change to a small history is left to the full path");
    let report = refresh_selected_history_scoped(
        &fixture.store, &fixture.source, &fixture.password, &fixture.cursor_key, &fixture.request,
        fixture.vehicle, view_refresh_limits(), HistoryRefreshScope::Tail, &mut HistoryRefreshNotes::default(),
        tokio_util::sync::CancellationToken::new(),
    )
    .await
    .expect("scoped refresh");
    assert!(!report.skipped, "{report:?}");
    let model = view_read_model(&fixture.store, fixture.vehicle);
    assert!(view_ids(&model, "drives").contains(&1102) && view_ids(&model, "charges").contains(&1202));
}

/// The probe against a live recorder: what it says about idle, appended,
/// edited and reset states, and what it costs.
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture with the scale history"]
async fn the_probe_names_each_kind_of_change_and_costs_almost_nothing() {
    use crate::source_db_reader::TailVerdict;
    let fixture = view_fixture("tail-probe").await;
    let probe = fixture.probe().await;
    let baseline = probe.read().await.expect("baseline");
    for _ in 0..20 {
        let now = probe.read().await.expect("idle probe");
        assert_eq!(now.verdict_since(&baseline), TailVerdict::Unchanged);
    }

    // Cost: wall time per probe from the client, the server's own execution
    // time and the tuples the recorder returned or fetched per probe.
    let tuples = || async {
        let row = fixture
            .owner
            .query_one(
                "SELECT tup_returned + tup_fetched, xact_commit + xact_rollback, blks_read, blks_hit
                   FROM pg_stat_database WHERE datname = 'source_fixture'",
                &[],
            )
            .await
            .expect("database counters");
        (row.get::<_, i64>(0), row.get::<_, i64>(1), row.get::<_, i64>(2), row.get::<_, i64>(3))
    };
    // The statistics views lag the work by up to 10 s (an idle backend
    // flushes its counters on a timer), so wait for them before and after.
    tokio::time::sleep(std::time::Duration::from_secs(11)).await;
    let overhead_a = tuples().await;
    let overhead_b = tuples().await;
    const PROBES: i64 = 200;
    let started = std::time::Instant::now();
    for _ in 0..PROBES {
        probe.read().await.expect("measured probe");
    }
    let wall = started.elapsed();
    tokio::time::sleep(std::time::Duration::from_secs(11)).await;
    let (before, after) = (tuples().await, tuples().await);
    let sql = "EXPLAIN (ANALYZE, TIMING OFF, SUMMARY ON) SELECT \
        (SELECT pg_catalog.array_agg(s.relname ORDER BY s.relname) FROM pg_catalog.pg_stat_user_tables AS s \
          WHERE s.schemaname = 'public' AND s.relname = ANY(ARRAY['addresses','car_settings','cars','charges','charging_processes','drives','geofences','positions','settings','states','updates'])) AS relnames, \
        (SELECT max(position.id) FROM public.positions AS position) AS max_position_id, \
        (SELECT max(charge.id) FROM public.charges AS charge) AS max_charge_id, drive.id, process.id \
        FROM (SELECT 1) AS one \
        LEFT JOIN LATERAL (SELECT d.id, d.end_date FROM public.drives AS d WHERE d.car_id = 101 ORDER BY d.id DESC LIMIT 1) AS drive ON true \
        LEFT JOIN LATERAL (SELECT c.id, c.end_date FROM public.charging_processes AS c WHERE c.car_id = 101 ORDER BY c.id DESC LIMIT 1) AS process ON true";
    let plan: Vec<String> = fixture.owner.query(sql, &[]).await.expect("plan").iter().map(|row| row.get(0)).collect();
    let execution = plan.iter().find(|line| line.contains("Execution Time")).cloned().unwrap_or_default();
    let per_probe = |a: i64, b: i64, oa: i64, ob: i64| ((b - a) - (ob - oa)) as f64 / PROBES as f64;
    eprintln!(
        "PROBE COST over {PROBES} probes: wall {:.3} ms per probe; server {}; tuples (returned+fetched) {:.2}, \
         transactions {:.2}, blocks read {:.2}, blocks hit {:.2} per probe",
        wall.as_secs_f64() * 1_000.0 / PROBES as f64,
        execution.trim(),
        per_probe(before.0, after.0, overhead_a.0, overhead_b.0),
        per_probe(before.1, after.1, overhead_a.1, overhead_b.1),
        per_probe(before.2, after.2, overhead_a.2, overhead_b.2),
        per_probe(before.3, after.3, overhead_a.3, overhead_b.3),
    );

    // Positions of a still-open drive are buffered, not published.
    fixture
        .change(
            "open drive positions",
            "INSERT INTO public.positions (id, car_id, drive_id, date, latitude, longitude, odometer)
             SELECT 300000000 + g, 101, 1102, timestamp '2026-12-03 10:00:00' + g * interval '1 second', -38.0, -15.0, 125.0
               FROM generate_series(0, 49) AS g",
        )
        .await;
    tokio::time::sleep(std::time::Duration::from_millis(1_200)).await;
    let open = probe.read().await.expect("open drive probe");
    assert_eq!(open.verdict_since(&baseline), TailVerdict::Unchanged);

    // The drive closes and a charge starts: the exact newest-session read sees
    // it at once, whatever the counters have flushed.
    fixture.change("close drive 1102 and charge", VIEW_APPEND_DRIVE_AND_CHARGE).await;
    let closed = probe.read().await.expect("append probe");
    assert_eq!(closed.verdict_since(&open), TailVerdict::Tail);
    let settled = probe.read().await.expect("settled probe");
    assert_eq!(settled.verdict_since(&closed), TailVerdict::Unchanged, "{settled:?}");

    // An edited old position needs the full comparison. Only the counters
    // show it, and they trail the commit (an idle backend flushes on a timer
    // of up to 10 s): measure how long.
    fixture.change("edit", "UPDATE public.positions SET latitude = latitude + 0.0001 WHERE id = 1301").await;
    let committed = std::time::Instant::now();
    let edited = loop {
        let now = probe.read().await.expect("edit probe");
        if now.verdict_since(&settled) == TailVerdict::Recent {
            break now;
        }
        assert!(committed.elapsed() < std::time::Duration::from_secs(15), "the edit never showed in the counters");
        tokio::time::sleep(std::time::Duration::from_millis(250)).await;
    };
    eprintln!("COUNTER LAG: an edit of a position showed in the probe after {:?}", committed.elapsed());

    // A statistics reset (a recorder restart does the same) sends the probe to a sweep.
    fixture.owner.batch_execute("SELECT pg_stat_reset()").await.expect("stats reset");
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    let reset = probe.read().await.expect("reset probe");
    assert_eq!(reset.verdict_since(&edited), TailVerdict::Sweep);
    probe.finish().await;
}

/// The recorder goes away and comes back: the watcher reports it, reconnects
/// and never loses a change made in between.
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture"]
async fn the_watcher_reconnects_after_the_recorder_drops_its_session_and_keeps_the_change() {
    use crate::runtime::history_refresh::{ProbeStep, RecorderProbe, TailWatcher};
    use crate::source_db_reader::TailVerdict;
    let fixture = view_fixture("tail-reconnect").await;
    let mut watcher = TailWatcher::new(fixture.source.clone(), fixture.password.clone(), 101, view_refresh_limits());
    assert_eq!(watcher.probe().await, ProbeStep::Verdict(TailVerdict::Unchanged), "baseline");
    assert_eq!(watcher.probe().await, ProbeStep::Verdict(TailVerdict::Unchanged));
    fixture
        .owner
        .batch_execute("SELECT pg_terminate_backend(pid) FROM pg_stat_activity WHERE usename = 'fixture_reader' AND pid <> pg_backend_pid()")
        .await
        .expect("drop the probe's session");
    fixture.change("append while away", VIEW_APPEND_DRIVE_AND_CHARGE).await;
    let mut steps = Vec::new();
    for _ in 0..4 {
        steps.push(watcher.probe().await);
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }
    let first_answer = steps.iter().find(|step| matches!(step, ProbeStep::Verdict(_))).expect("the watcher answers again");
    // Either the change is named at once, or the gap is reported as Unavailable
    // first (the loop then runs a full comparison on the next answer).
    let named = *first_answer != ProbeStep::Verdict(TailVerdict::Unchanged);
    let reported = steps.first() == Some(&ProbeStep::Unavailable);
    assert!(named || reported, "{steps:?}");
    assert_eq!(steps.last(), Some(&ProbeStep::Verdict(TailVerdict::Unchanged)), "{steps:?}");
}

#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture"]
async fn recorder_freshness_advances_when_the_probe_sees_a_new_open_drive_sample() {
    use crate::runtime::{
        history_refresh::{HistoryRefreshSource, ProbeStep, RecorderProbe, TailWatcher},
        recorder_freshness::RecorderSource,
    };
    use crate::source_db_reader::TailVerdict;

    let fixture = view_fixture("tail-recorder-freshness").await;
    let saved = HistoryRefreshSource {
        source_url: std::env::var("TESATLAS_HUB_W07_TEST_SOURCE").expect("synthetic source URL"),
        source_key: fixture.request.source_key.clone(),
        vehicle_id: fixture.vehicle,
        car_id: 101,
        password_file: fixture._root.path().join("fixture-password-file"),
    };
    fixture.store.record_history_refresh_source(Some(&saved), fixture.request.imported_at_ms)
        .expect("save recorder selection");
    let observed = || fixture.store.recorder_observation(RecorderSource::HistoryOnly, None, i64::MAX)
        .expect("recorder freshness").1.expect("source timestamp");
    let mut watcher = TailWatcher::new(fixture.source.clone(), fixture.password.clone(), 101, view_refresh_limits())
        .with_recorder_status(fixture.store.clone(), &saved);
    // The Hub's clock follows the fixture's dates.
    watcher.clock = || Some(1_800_010_800_000);
    assert_eq!(watcher.probe().await, ProbeStep::Verdict(TailVerdict::Unchanged));
    let before = observed();

    fixture.change(
        "one new open-drive sample",
        "INSERT INTO public.positions (id, car_id, drive_id, date, latitude, longitude, odometer)
         VALUES (300000001, 101, 1102, timestamp '2027-01-15 10:00:00', -38.0, -15.0, 125.0)",
    ).await;
    let expected: i64 = fixture.owner.query_one(
        "SELECT (EXTRACT(EPOCH FROM date AT TIME ZONE 'UTC') * 1000)::bigint
           FROM public.positions WHERE id = 300000001",
        &[],
    ).await.expect("fixture observation").get(0);
    assert_eq!(watcher.probe().await, ProbeStep::Verdict(TailVerdict::Unchanged));
    assert!(expected > before);
    assert_eq!(observed(), expected);
}

/// End to end through the real loop: a closed drive of 3,000 positions and a
/// charge reach the read model within one probe interval plus 2 s.
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture with the scale history"]
async fn a_closed_drive_reaches_the_read_model_within_one_probe_interval_plus_two_seconds() {
    use crate::runtime::{
        broken_drive_repair::MaintenanceExclusion,
        history_refresh::{HistoryRefresh, HistoryRefreshOutcome, HistoryRefreshTurn, Probing, RefreshMode, TailWatcher},
    };
    const TRIALS: i64 = 20;
    let interval = std::time::Duration::from_secs(5);
    let fixture = std::sync::Arc::new(view_fixture("tail-latency").await);
    let probing = Probing {
        probe: TailWatcher::new(fixture.source.clone(), fixture.password.clone(), 101, view_refresh_limits()),
        interval,
        sweep_interval: std::time::Duration::from_secs(6 * 3_600),
        vehicle_id: fixture.vehicle,
        verified: Box::new(|| {}),
    };
    let modes = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let attempt_fixture = std::sync::Arc::clone(&fixture);
    let attempt_modes = std::sync::Arc::clone(&modes);
    let runner = HistoryRefresh::start_probing(MaintenanceExclusion::default(), probing, move |_, mode| {
        let fixture = std::sync::Arc::clone(&attempt_fixture);
        let modes = std::sync::Arc::clone(&attempt_modes);
        async move {
            let scope = match mode {
                RefreshMode::Sweep => HistoryRefreshScope::Full,
                RefreshMode::Tail => HistoryRefreshScope::Tail,
                RefreshMode::Recent => HistoryRefreshScope::Recent,
            };
            let started = std::time::Instant::now();
            let result = fixture.scoped_first(scope).await;
            let changed = matches!(&result, Some((report, _)) if !report.skipped);
            modes.lock().unwrap().push((mode, changed, started.elapsed()));
            HistoryRefreshTurn {
                outcome: if result.is_some() { HistoryRefreshOutcome::Current } else { HistoryRefreshOutcome::NeedsAttention },
                retry_after: None,
                changed,
                unexplained_edit: false,
            }
        }
    });
    let mut feed = runner.change_feed().subscribe(fixture.vehicle);
    // Let the first full attempt and the baseline probe pass.
    tokio::time::sleep(std::time::Duration::from_secs(3)).await;
    let mut latencies = Vec::new();
    for trial in 0..TRIALS {
        // Spread the commits over the probe interval.
        tokio::time::sleep(std::time::Duration::from_millis(437 * (trial as u64 % 11))).await;
        feed.borrow_and_update();
        fixture.change("trial", &ViewFixture::trial_sql(trial, 3_000)).await;
        let committed = std::time::Instant::now();
        tokio::time::timeout(interval * 3, feed.changed()).await.expect("the feed advances").expect("feed open");
        let latency = committed.elapsed();
        let model = fixture.store.materialised_history(fixture.vehicle).expect("read model");
        assert!(model.drives.iter().any(|drive| drive.id == 5_000 + trial), "trial {trial}: drive visible");
        assert!(model.charges.iter().any(|charge| charge.id == 6_000 + trial), "trial {trial}: charge visible");
        eprintln!("trial {trial}: {:.2} s", latency.as_secs_f64());
        latencies.push(latency);
    }
    runner.request_stop();
    latencies.sort();
    let p95 = latencies[(latencies.len() * 95 / 100).min(latencies.len() - 1)];
    eprintln!("LATENCY over {TRIALS} trials: min {:?}, median {:?}, p95 {p95:?}, max {:?}", latencies[0], latencies[latencies.len() / 2], latencies[latencies.len() - 1]);
    let modes = modes.lock().unwrap().clone();
    eprintln!("attempts: {modes:?}");
    assert!(latencies.iter().all(|latency| *latency <= interval + std::time::Duration::from_secs(2)), "{latencies:?}");
    assert!(modes.iter().skip(1).all(|(mode, _, _)| *mode == RefreshMode::Tail), "only the first attempt is a full one: {modes:?}");
    fixture.assert_equals_fresh_import("after the trials").await;
}
