// SPDX-License-Identifier: AGPL-3.0-only

// H2: the drive routes of the read model against the disposable two-car
// PostgreSQL fixture (the one the view refresh tests use). Tests marked
// "scale" need the fixture with the scale history (1,040 drives of 120
// positions for car 101), or with its sparse variant (79 of those drives).

impl ViewFixture {
    /// A known drive with no route yet is retryable. Never allow a reader
    /// to mistake it for a completed route containing zero positions.
    #[track_caller]
    fn assert_route_pending(&self, drive: i64) {
        assert!(matches!(
            self.store
                .public_drive_positions_page(self.vehicle, drive, 0, i64::MAX, None, 2_049),
            Err(crate::db::StoreError::DriveRoutePending)
        ));
    }

    /// Every position of one drive as the JSON route serves it, in page order.
    fn served_route(&self, drive: i64) -> Vec<crate::db::PublicPositionRow> {
        let mut all = Vec::new();
        let mut after = None;
        loop {
            let page = self
                .store
                .public_drive_positions_page(self.vehicle, drive, 0, i64::MAX, after, 2_049)
                .expect("route page");
            let Some(last) = page.last() else { return all };
            after = Some((last.position.date_ms, last.position.id));
            all.extend(page);
        }
    }

    /// Position IDs of each drive of car 101 in the recorder.
    async fn source_routes(&self) -> std::collections::BTreeMap<i64, Vec<i64>> {
        let rows = self
            .owner
            .query(
                "SELECT drive_id::bigint, id::bigint FROM public.positions
                  WHERE car_id = 101 AND drive_id IS NOT NULL ORDER BY drive_id, id",
                &[],
            )
            .await
            .expect("source routes");
        let mut routes: std::collections::BTreeMap<i64, Vec<i64>> = std::collections::BTreeMap::new();
        for row in rows {
            routes.entry(row.get(0)).or_default().push(row.get(1));
        }
        routes
    }

    /// Waits until a backfill pass has copied its route rows and still holds
    /// the snapshot it read them from.
    async fn route_copy_held(&self) {
        loop {
            let copies: i64 = self.owner.query_one(
                "SELECT count(*) FROM pg_stat_activity
                  WHERE datname = current_database() AND usename = 'fixture_reader'
                    AND state = 'idle in transaction' AND backend_xmin IS NOT NULL
                    AND query LIKE 'COPY %'",
                &[],
            ).await.expect("fixture readers").get(0);
            if copies == 1 {
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    }

    /// Backfill passes until no drive is left without a route.
    async fn backfill_all(&self) -> u64 {
        let mut written = 0;
        for _ in 0..40 {
            written += backfill_drive_routes(
                &self.store, &self.source, &self.password, &self.request, self.vehicle, view_refresh_limits(),
                &tokio_util::sync::CancellationToken::new(),
            )
            .await;
            if self.store.drive_ids_missing_route(self.vehicle, 1).expect("missing routes").is_empty() {
                return written;
            }
        }
        panic!("the backfill did not finish in 40 passes");
    }
}

/// A recorder schema change cannot certify an old route. The service's full
/// recovery must restore the corrected route before a quiet source can leave
/// it stale indefinitely.
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture"]
async fn service_recovers_corrected_route_after_source_schema_change() {
    let mut fixture = view_fixture("route-schema-recovery").await;
    assert_eq!(fixture.backfill_all().await, 1);
    let positions = |fixture: &ViewFixture| {
        fixture.served_route(1101).iter()
            .map(|row| serde_json::to_value(&row.position).unwrap())
            .collect::<Vec<_>>()
    };
    let old = positions(&fixture);
    assert_eq!(old.iter().map(|row| row["id"].as_i64().unwrap()).collect::<Vec<_>>(), [1301, 1302]);
    let binding = fixture.store.history_refresh_basis(fixture.vehicle).unwrap().unwrap().0;

    // Model the earlier review in the Hub's metadata alone. The recorder's
    // actual catalogue, the binding and the imported rows stay untouched.
    let key = format!("history_position_checkpoint:{}", fixture.vehicle);
    let raw = rusqlite::Connection::open(fixture.store.database_path()).unwrap();
    let value: String = raw.query_row("SELECT value FROM hub_metadata WHERE key = ?1", [&key], |row| row.get(0)).unwrap();
    let mut committed: serde_json::Value = serde_json::from_str(&value).unwrap();
    let schema = committed["checkpoint"]["basis"]["schema"].as_str().unwrap().to_owned();
    let earlier = "b".repeat(64);
    assert_ne!(schema, earlier);
    committed["checkpoint"]["basis"]["schema"] = serde_json::json!(earlier);
    assert_eq!(raw.execute("UPDATE hub_metadata SET value = ?1 WHERE key = ?2", [committed.to_string(), key]).unwrap(), 1);
    drop(raw);

    let mut notes = HistoryRefreshNotes::default();
    let mut route_append = None;
    let probe = refresh_from_checkpoint(
        &fixture.store, &fixture.source, &fixture.password, &fixture.request, fixture.vehicle, view_refresh_limits(),
        usize::MAX, HistoryRefreshScope::Full, &mut notes, &mut route_append,
    ).await.unwrap();
    assert!(probe.is_none() && notes.basis_changed && route_append.is_none(), "an earlier schema proves no route");
    assert_eq!(positions(&fixture), old);

    fixture.change("correct a position", "UPDATE public.positions SET latitude = -37.5 WHERE id = 1301 AND car_id = 101").await;
    let stop = tokio_util::sync::CancellationToken::new();
    stop.cancel();
    let interrupted = refresh_selected_history_scoped(
        &fixture.store, &fixture.source, &fixture.password, &fixture.cursor_key, &fixture.request,
        fixture.vehicle, view_refresh_limits(), HistoryRefreshScope::Full, &mut HistoryRefreshNotes::default(), stop,
    ).await;
    assert!(matches!(interrupted, Err(SourceDbImportError::HistoryRefreshInterrupted)));
    assert_eq!(positions(&fixture), old, "a stop before publication leaves the prior route intact");

    let mut notes = HistoryRefreshNotes::default();
    let result = refresh_selected_history_scoped(
        &fixture.store, &fixture.source, &fixture.password, &fixture.cursor_key, &fixture.request,
        fixture.vehicle, view_refresh_limits(), HistoryRefreshScope::Full, &mut notes,
        tokio_util::sync::CancellationToken::new(),
    ).await;
    assert!(notes.basis_changed);
    match result {
        Ok(_) => (),
        Err(SourceDbImportError::Direct(SourceDbDirectError::HistoryCheckpointRequired(HistoryRefreshLimit::BasisChanged))) => {
            rebuild_selected_history_with_routes(
                &fixture.store, &fixture.source, &fixture.password, &fixture.cursor_key, &fixture.request,
                view_refresh_limits(), Default::default(), &tokio_util::sync::CancellationToken::new(),
            ).await.expect("service rebuild after basis refusal");
        }
        Err(error) => panic!("service recovery failed: {error:?}"),
    }
    let mut expected = old.clone();
    expected[0]["latitude"] = serde_json::json!(-37.5);
    assert_ne!(expected, old);
    assert_eq!(positions(&fixture), expected, "the directly served route is corrected and ordered");
    assert_eq!(fixture.store.history_refresh_basis(fixture.vehicle).unwrap().unwrap().0, binding);
    assert!(!fixture.store.drive_route_backfill_pending(fixture.vehicle).unwrap());
    assert!(!fixture.store.history_refresh_view_is_ahead(fixture.vehicle).unwrap());
    assert!(!fixture.store.has_unpublished_sync_mutations(fixture.vehicle).unwrap());

    let report = refresh_selected_history_scoped(
        &fixture.store, &fixture.source, &fixture.password, &fixture.cursor_key, &fixture.request,
        fixture.vehicle, view_refresh_limits(), HistoryRefreshScope::Full, &mut HistoryRefreshNotes::default(),
        tokio_util::sync::CancellationToken::new(),
    ).await.expect("quiet duplicate");
    assert!(report.skipped);
    assert_eq!(positions(&fixture), expected);
    fixture.store = HubStore::initialize(fixture._root.path().join("hub")).expect("reopened store");
    assert_eq!(positions(&fixture), expected);
    assert!(!fixture.store.drive_route_backfill_pending(fixture.vehicle).unwrap());
    assert!(!fixture.store.history_refresh_view_is_ahead(fixture.vehicle).unwrap());
    assert!(!fixture.store.has_unpublished_sync_mutations(fixture.vehicle).unwrap());
}

/// A full import publishes no routes; the backfill reads every drive's route
/// from the recorder and the JSON route then serves exactly the recorder's
/// positions for each.
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture with the scale history"]
async fn imported_drives_get_their_routes_from_the_backfill_and_the_route_serves_the_source_count() {
    let fixture = view_fixture("route-backfill").await;
    assert!(fixture.store.drive_route_backfill_pending(fixture.vehicle).unwrap());
    assert_eq!(fixture.store.drive_route_totals(fixture.vehicle).unwrap(), (0, 0), "an import stores no route");
    let drives = view_ids(&view_read_model(&fixture.store, fixture.vehicle), "drives");
    assert!(drives.len() > 1000, "the scale history is imported");
    let started = std::time::Instant::now();
    let written = fixture.backfill_all().await;
    println!("backfill: {written} routes in {:?}", started.elapsed());
    let source = fixture.source_routes().await;
    let mut positions = 0_usize;
    for drive in &drives {
        let served: Vec<i64> = fixture.served_route(*drive).iter().map(|row| row.position.id).collect();
        let expected = source.get(drive).cloned().unwrap_or_default();
        assert_eq!(served, expected, "drive {drive}: the served route is the recorder's");
        positions += served.len();
    }
    assert_eq!(fixture.store.drive_route_totals(fixture.vehicle).unwrap(), (drives.len() as u64, positions as u64));
    assert!(positions >= 124_800, "{positions}");
    // A second pass has nothing left to do.
    assert!(
        !fixture
            .store
            .drive_route_backfill_pending(fixture.vehicle)
            .unwrap()
    );
    assert_eq!(fixture.backfill_all().await, 0);
}

/// A backfill reads one source snapshot without holding the publication
/// gate. A full import can commit a correction before that pass gets to
/// store its first batch. The earlier snapshot must then yield to the next pass.
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture"]
async fn a_route_backfill_cannot_restore_points_from_before_a_reimport() {
    use std::time::Duration;

    for (key, car, corrected) in [
        ("route-backfill-other", 202, false),
        ("route-backfill-reimport", 101, true),
    ] {
        let mut fixture = view_fixture(key).await;
        fixture.assert_route_pending(1101);
        let written = {
            // The future is not polled during the import. Both PostgreSQL
            // transactions must have a snapshot before we commit the change.
            let gate = fixture.store.acquire_publication_gate().await.expect("gate");
            let stop = tokio_util::sync::CancellationToken::new();
            let backfill = backfill_drive_routes(
                &fixture.store, &fixture.source, &fixture.password, &fixture.request, fixture.vehicle,
                view_refresh_limits(), &stop,
            );
            tokio::pin!(backfill);
            let captured = async {
                loop {
                    let readers: i64 = fixture.owner.query_one(
                        "SELECT count(*) FROM pg_stat_activity
                         WHERE datname = current_database() AND usename = 'fixture_reader'
                           AND backend_xmin IS NOT NULL",
                        &[],
                    ).await.expect("fixture readers").get(0);
                    if readers >= 2 {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
            };
            tokio::select! {
                written = &mut backfill => panic!("backfill ended before the correction with {written} routes"),
                ready = tokio::time::timeout(Duration::from_secs(15), captured) => ready.expect("backfill snapshot"),
            }
            drop(gate);
            if corrected {
                fixture.change("correct one point", "UPDATE public.positions SET latitude = -37.5 WHERE id = 1302").await;
            }
            let ordinary = ReadOnlySource::parse(
                &std::env::var("TESATLAS_HUB_W07_TEST_SOURCE").expect("synthetic source URL"),
            ).expect("ordinary fixture source");
            let mut request = view_request(key);
            request.scope = SourceDbImportScope::Selected(car);
            let report = import_selected_history_snapshot_from_postgres_with_schema_22_and_progress(
                &fixture.store, &ordinary, &fixture.password, &fixture.cursor_key,
                &request, view_import_limits(), Default::default(),
            ).await.expect("import while the backfill waits");
            assert!(!report.import.skipped);
            assert_eq!(report.import.vehicle_id == fixture.vehicle, corrected);
            fixture.assert_route_pending(1101);
            backfill.await
        };
        if !corrected {
            assert_eq!(written, 1, "the other car does not affect the pass");
            assert_eq!(fixture.served_route(1101).len(), 2);
            continue;
        }
        assert_eq!(written, 0, "the old snapshot may no longer fill a missing route");
        fixture.assert_route_pending(1101);
        fixture.store = HubStore::initialize(fixture._root.path().join("hub")).expect("reopen after reimport");
        fixture.assert_route_pending(1101);
        assert_eq!(fixture.backfill_all().await, 1);
        assert_eq!(fixture.backfill_all().await, 0);
        let route = fixture.served_route(1101);
        assert_eq!(route.iter().map(|row| row.position.id).collect::<Vec<_>>(), [1301, 1302]);
        assert_eq!(route[1].position.latitude, -37.5);
    }
}

/// An incremental correction keeps the full import's run ID. Here the drives
/// it names hold more positions together than one refresh re-reads, so it
/// drops their routes instead. A backfill that read 1101 before the correction
/// must not fill that gap with the superseded point.
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture"]
async fn a_route_backfill_cannot_restore_a_point_corrected_under_the_same_import_run() {
    use std::sync::{Arc, Mutex};
    use std::time::Duration;
    use tracing::instrument::WithSubscriber as _;

    struct Log(Arc<Mutex<Vec<u8>>>);
    impl std::io::Write for Log {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    // 1099 and 1100 each have one position in the ID range of 1302 and
    // 200,000 far above it. A change in that range names them with 1101.
    let long_drives: String = [(1099, 1290, 300_000_000, 1), (1100, 1291, 400_000_000, 2)]
        .map(|(drive, low, high, day)| {
            format!(
                "INSERT INTO public.drives (id, car_id, start_date, start_km)
                    VALUES ({drive}, 101, '2026-11-0{day} 10:00:00', 1.0);
                 INSERT INTO public.positions (id, car_id, drive_id, date, latitude, longitude, odometer)
                    VALUES ({low}, 101, {drive}, '2026-11-0{day} 10:00:00', -38.0, -15.0, 1.0);
                 INSERT INTO public.positions (id, car_id, drive_id, date, latitude, longitude, odometer)
                    SELECT {high} + g, 101, {drive},
                           timestamp '2026-11-0{day} 10:00:00' + g * interval '100 milliseconds',
                           -38.0 + g * 0.000001, -15.0, 1.0 + g * 0.0001
                      FROM generate_series(1, 200000) AS g;
                 UPDATE public.drives SET end_date = '2026-11-0{day} 15:33:20', start_position_id = {low},
                        end_position_id = {high} + 200000, end_km = 21.0, distance = 20.0, duration_min = 333
                  WHERE id = {drive};"
            )
        })
        .concat();
    let mut fixture = view_fixture_of("route-backfill-same-run", &long_drives).await;
    fixture.backfill_all().await;
    assert_eq!(fixture.store.drive_route_totals(fixture.vehicle).unwrap(), (3, 400_004));
    {
        let gate = fixture.store.acquire_publication_gate().await.expect("gate");
        assert_eq!(fixture.store.discard_drive_routes(&gate, fixture.vehicle, &[1101]).unwrap(), 1);
    }
    // The old pass has only 1101 to read.
    assert_eq!(fixture.store.drive_ids_missing_route(fixture.vehicle, 10).unwrap(), [1101]);
    let run = |store: &HubStore| {
        store.physical_v3_import_revision(fixture.vehicle).unwrap().expect("import revision").run_id
    };
    let imported_run = run(&fixture.store);

    // A source error is only logged and also writes nothing. Capture the old
    // pass's warnings so that it cannot look like a refusal.
    let warnings = Arc::new(Mutex::new(Vec::new()));
    let written = {
        let sink = warnings.clone();
        let subscriber = tracing_subscriber::fmt()
            .with_max_level(tracing::Level::WARN)
            .with_writer(move || Log(sink.clone()))
            .finish();
        // The pass cannot write while we hold the gate, and it is not polled
        // again until the correction has committed.
        let gate = fixture.store.acquire_publication_gate().await.expect("gate");
        let stop = tokio_util::sync::CancellationToken::new();
        let backfill = backfill_drive_routes(
            &fixture.store, &fixture.source, &fixture.password, &fixture.request, fixture.vehicle,
            view_refresh_limits(), &stop,
        )
        .with_subscriber(subscriber);
        tokio::pin!(backfill);
        // 1302 is read as it was before the correction.
        tokio::select! {
            written = &mut backfill => panic!("backfill ended before the correction with {written} routes"),
            ready = tokio::time::timeout(Duration::from_secs(60), fixture.route_copy_held()) => ready.expect("backfill read 1101"),
        }
        drop(gate);

        fixture.change("correct one point", "UPDATE public.positions SET latitude = -37.5 WHERE id = 1302").await;
        // The production threshold: this history is above the full path's cap.
        let limits = view_refresh_limits();
        let (report, stats) = refresh_from_checkpoint(
            &fixture.store, &fixture.source, &fixture.password, &fixture.request, fixture.vehicle, limits,
            limits.maximum_rows, HistoryRefreshScope::Full, &mut HistoryRefreshNotes::default(), &mut None,
        )
        .await
        .expect("refresh")
        .expect("no full import is left to run");
        let stats = stats.expect("an incremental view refresh");
        assert!(!report.skipped);
        // Over the route limit: nothing was re-read, the two stored routes
        // went and 1101 had none.
        assert_eq!(
            (stats.reads.route_positions, stats.writes.routes_written, stats.writes.routes_removed),
            (0, 0, 2),
            "{stats:?}"
        );
        assert_eq!(run(&fixture.store), imported_run, "the correction kept the import run");
        fixture.assert_route_pending(1101);
        backfill.await
    };
    // The point of the test: 1101 is still missing, not restored from before.
    let page = fixture.store.public_drive_positions_page(fixture.vehicle, 1101, 0, i64::MAX, None, 2_049);
    assert!(
        matches!(page, Err(crate::db::StoreError::DriveRoutePending)),
        "the old pass wrote {written} routes and 1101 now serves {:?}",
        page.map(|rows| rows.iter().map(|row| (row.position.id, row.position.latitude)).collect::<Vec<_>>()),
    );
    let warnings = String::from_utf8(warnings.lock().unwrap().clone()).expect("log text");
    assert!(warnings.is_empty(), "the old pass failed instead of standing aside: {warnings}");

    fixture.store = HubStore::initialize(fixture._root.path().join("hub")).expect("reopen after the correction");
    fixture.assert_route_pending(1101);
    fixture.backfill_all().await;
    assert_eq!(fixture.backfill_all().await, 0);
    let route = fixture.served_route(1101);
    assert_eq!(route.iter().map(|row| row.position.id).collect::<Vec<_>>(), [1301, 1302]);
    assert_eq!(route[1].position.latitude, -37.5);
    assert_eq!(fixture.store.drive_route_totals(fixture.vehicle).unwrap(), (3, 400_004));
}

/// A change that goes to the full import drops the named routes first. Neither
/// the import run nor the refresh basis has moved then, and the import may yet
/// be refused, so the drop alone must stop an earlier pass. A refresh that
/// finds nothing changed must not.
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture"]
async fn a_route_backfill_yields_to_routes_dropped_ahead_of_a_full_import() {
    use std::time::Duration;

    for (key, corrected) in [("route-backfill-unchanged", false), ("route-backfill-dropped", true)] {
        let fixture = view_fixture(key).await;
        fixture.assert_route_pending(1101);
        let written = {
            let gate = fixture.store.acquire_publication_gate().await.expect("gate");
            let stop = tokio_util::sync::CancellationToken::new();
            let backfill = backfill_drive_routes(
                &fixture.store, &fixture.source, &fixture.password, &fixture.request, fixture.vehicle,
                view_refresh_limits(), &stop,
            );
            tokio::pin!(backfill);
            tokio::select! {
                written = &mut backfill => panic!("backfill ended before the refresh with {written} routes"),
                ready = tokio::time::timeout(Duration::from_secs(60), fixture.route_copy_held()) => {
                    ready.expect("backfill read 1101")
                }
            }
            drop(gate);
            if corrected {
                fixture.change("correct one point", "UPDATE public.positions SET latitude = -37.5 WHERE id = 1302").await;
            }
            let limits = view_refresh_limits();
            let outcome = refresh_from_checkpoint(
                &fixture.store, &fixture.source, &fixture.password, &fixture.request, fixture.vehicle, limits,
                limits.maximum_rows, HistoryRefreshScope::Full, &mut HistoryRefreshNotes::default(), &mut None,
            )
            .await
            .expect("refresh");
            // `None` leaves the change to the full import, which is not run.
            assert_eq!(outcome.is_none(), corrected);
            backfill.await
        };
        if corrected {
            assert_eq!(written, 0, "the dropped route may not be filled from the earlier snapshot");
            fixture.assert_route_pending(1101);
            assert_eq!(fixture.backfill_all().await, 1);
            assert_eq!(fixture.served_route(1101)[1].position.latitude, -37.5);
        } else {
            assert_eq!(written, 1, "an unchanged source does not stop the pass");
            assert_eq!(fixture.served_route(1101).len(), 2);
        }
    }
}

/// A drive the tail path adds (a probe-triggered refresh of an appended
/// closed drive) gets its route in the same commit, without any backfill or
/// pack rebuild.
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture with the sparse scale history"]
async fn a_drive_added_by_the_tail_path_has_its_route_in_the_same_commit() {
    let fixture = view_fixture("route-tail").await;
    fixture.backfill_all().await;
    let before = fixture.store.drive_route_totals(fixture.vehicle).unwrap();
    fixture.change("append", &ViewFixture::trial_sql(1, 3_000)).await;
    let Some((report, Some(stats))) = fixture.scoped_first(HistoryRefreshScope::Tail).await else {
        panic!("the tail path takes the append");
    };
    assert!(!report.skipped);
    assert_eq!(stats.reads.route_positions, 3_000, "{stats:?}");
    assert_eq!(stats.writes.routes_written, 1, "{stats:?}");
    let page_started = std::time::Instant::now();
    let first_page = fixture
        .store
        .public_drive_positions_page(fixture.vehicle, 5_001, 0, i64::MAX, None, 2_049)
        .expect("first page");
    println!("ROUTE PAGE: {} positions of a 3,000-position drive in {:?}", first_page.len(), page_started.elapsed());
    let served = fixture.served_route(5_001);
    let expected: Vec<i64> = (0..3_000).map(|n| 200_010_000 + n).collect();
    assert_eq!(served.iter().map(|row| row.position.id).collect::<Vec<_>>(), expected);
    assert!((served[0].position.latitude - -38.0).abs() < 1e-9 && (served[2_999].position.latitude - -37.970_01).abs() < 1e-9);
    assert_eq!(fixture.store.drive_route_totals(fixture.vehicle).unwrap(), (before.0 + 1, before.1 + 3_000));
    assert!(fixture.store.drive_ids_missing_route(fixture.vehicle, 10).unwrap().is_empty(), "nothing left for the backfill");
    // Counts equal the recorder's.
    assert_eq!(fixture.source_routes().await[&5_001], expected);
    fixture.assert_checkpoint_only("after the append").await;
}

/// An edited position replaces its drive's route in the same commit; when the
/// change goes down the full path instead, the route is dropped (never served
/// stale) and the backfill reads the new one.
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture with the sparse scale history"]
async fn an_edited_route_is_replaced_and_a_full_path_change_drops_it_until_the_backfill() {
    let fixture = view_fixture("route-edit").await;
    fixture.backfill_all().await;
    let drive = 1_010_500_i64;
    let latitude = |fixture: &ViewFixture| fixture.served_route(drive).iter().map(|row| row.position.latitude).sum::<f64>();
    let first = latitude(&fixture);
    fixture.change("edit", "UPDATE public.positions SET latitude = latitude + 0.5 WHERE drive_id = 1010500").await;
    let (_, stats) = fixture.incremental("edit").await;
    assert!(stats.writes.routes_written >= 1, "{stats:?}");
    assert!((latitude(&fixture) - first - 0.5 * 120.0).abs() < 1e-6, "the route follows the edit");
    assert_eq!(fixture.served_route(drive).len(), 120);

    fixture.change("second edit", "UPDATE public.positions SET latitude = latitude + 0.25 WHERE drive_id = 1010500").await;
    // A history small enough for the full path: the change is left to it, and
    // the stale route goes at once.
    let taken = refresh_from_checkpoint(
        &fixture.store, &fixture.source, &fixture.password, &fixture.request, fixture.vehicle, view_refresh_limits(),
        usize::MAX, HistoryRefreshScope::Full, &mut HistoryRefreshNotes::default(), &mut None,
    )
    .await
    .expect("refresh");
    assert!(taken.is_none(), "the full path is left to run");
    fixture.assert_route_pending(drive);
    // Every drive the changed position range names loses its route, not only
    // the edited one (their positions share the range).
    let dropped = fixture.store.drive_ids_missing_route(fixture.vehicle, 50).unwrap();
    assert!(dropped.contains(&drive) && dropped.len() <= 5, "{dropped:?}");
    fixture.backfill_all().await;
    let source = fixture.source_routes().await;
    for dropped in dropped {
        let served: Vec<i64> = fixture.served_route(dropped).iter().map(|row| row.position.id).collect();
        assert_eq!(served, source[&dropped], "drive {dropped} is back from the recorder");
    }
    assert!((latitude(&fixture) - first - 0.75 * 120.0).abs() < 1e-6, "the backfill reads the current route");
}

/// What the routes cost in the store, against the same positions held as one
/// row each (the collector's table). Noise is added to the recorder's
/// positions first so they are not the fixture's perfectly regular rows.
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture with the scale history"]
async fn route_storage_growth_is_measured_against_one_row_per_position() {
    let fixture = view_fixture("route-growth").await;
    fixture
        .change(
            "noise",
            "UPDATE public.positions SET
                latitude = latitude + random() * 0.0005, longitude = longitude + random() * 0.0005,
                speed = (random() * 120)::int, power = random() * 60 - 10, battery_level = 50 + (random() * 30)::int,
                usable_battery_level = 50 + (random() * 30)::int, elevation = (random() * 200)::int,
                odometer = odometer + random() * 0.01, outside_temp = 10 + random() * 5, inside_temp = 20 + random() * 2,
                ideal_battery_range_km = 300 + random() * 50, rated_battery_range_km = 280 + random() * 50,
                est_battery_range_km = 290 + random() * 50, fan_status = 0, is_climate_on = false
              WHERE car_id = 101",
        )
        .await;
    let size = |store: &HubStore| -> u64 {
        let connection = store.open().expect("connection");
        connection.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(())).expect("checkpoint");
        let pages: i64 = connection.query_row("PRAGMA page_count", [], |row| row.get(0)).unwrap();
        let free: i64 = connection.query_row("PRAGMA freelist_count", [], |row| row.get(0)).unwrap();
        let page_size: i64 = connection.query_row("PRAGMA page_size", [], |row| row.get(0)).unwrap();
        u64::try_from((pages - free) * page_size).unwrap()
    };
    let before = size(&fixture.store);
    fixture.backfill_all().await;
    let after = size(&fixture.store);
    let (drives, positions) = fixture.store.drive_route_totals(fixture.vehicle).unwrap();
    let (stored, json): (i64, i64) = fixture
        .store
        .open()
        .unwrap()
        .query_row("SELECT SUM(LENGTH(positions)), SUM(json_bytes) FROM drive_route_positions", [], |row| Ok((row.get(0)?, row.get(1)?)))
        .unwrap();

    // The same positions as collector rows in a store of the same shape.
    let (_root, baseline, baseline_vehicle) =
        import_view_store(&fixture.source, &fixture.password, &fixture.cursor_key, &fixture.request).await;
    let rows_before = size(&baseline);
    {
        let mut connection = baseline.open().unwrap();
        let transaction = connection.transaction().unwrap();
        for drive in view_ids(&view_read_model(&fixture.store, fixture.vehicle), "drives") {
            for row in fixture.served_route(drive) {
                let position = &row.position;
                transaction
                    .execute(
                        "INSERT INTO materialised_positions(vehicle_id, position_id, drive_id, car_id, position_json,
                            speed, power, est_battery_range_km)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                        rusqlite::params![
                            baseline_vehicle.to_string(), position.id, drive, position.car_id,
                            serde_json::to_string(position).unwrap(), position.speed, position.power, position.est_battery_range_km
                        ],
                    )
                    .unwrap();
            }
        }
        transaction.commit().unwrap();
    }
    let rows_after = size(&baseline);
    println!(
        "ROUTE GROWTH: {drives} drives, {positions} positions; route rows {} B stored ({:.1} B/position) from {} B of JSON \
         ({:.1}x); store file +{} B ({:.1} B/position). The same positions as collector rows: +{} B ({:.1} B/position).",
        stored, stored as f64 / positions as f64, json, json as f64 / stored as f64,
        after - before, (after - before) as f64 / positions as f64,
        rows_after - rows_before, (rows_after - rows_before) as f64 / positions as f64,
    );
    assert!(positions >= 124_800);
    assert!(((after - before) as f64 / positions as f64) < 120.0, "routes stay small per position");
}

/// A new position for 1102 shares its range with 1101. The automatic
/// refresh takes the full path for a small history. Stop at its boundary
/// so a later backfill cannot mask an interrupted read of the older route.
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture"]
async fn a_full_refresh_keeps_the_route_beside_an_append_readable() {
    let fixture = view_fixture("route-neighbour").await;
    fixture.backfill_all().await;
    let neighbour = || {
        fixture
            .served_route(1101)
            .into_iter()
            .map(|row| row.position.id)
            .collect::<Vec<_>>()
    };
    assert_eq!(neighbour(), [1301, 1302]);
    fixture.change("close 1102", VIEW_APPEND_DRIVE_AND_CHARGE).await;
    let mut route_append = None;
    let taken = refresh_from_checkpoint(
        &fixture.store, &fixture.source, &fixture.password, &fixture.request, fixture.vehicle, view_refresh_limits(),
        usize::MAX, HistoryRefreshScope::Full, &mut HistoryRefreshNotes::default(), &mut route_append,
    )
    .await
    .expect("refresh");
    assert!(taken.is_none(), "the full import is still to run");
    assert_eq!(neighbour(), [1301, 1302]);

    // Commit the full publication, but hold the route backfill. The
    // neighbour is still available on the new head, and the new drive
    // cannot report a misleading empty page.
    let budget = HistoryRefreshBudget {
        route_append,
        deadline: std::time::Instant::now() + std::time::Duration::from_secs(180),
        stop: tokio_util::sync::CancellationToken::new(),
    };
    import_from_postgres_with_updates_capture_policy(
        &fixture.store, &fixture.source, &fixture.password, &fixture.cursor_key, &fixture.request,
        view_refresh_limits(), true, SourceDbMigrationProgressReporter::default(),
        CaptureCutoverPolicy::HistoryRefresh { vehicle_id: fixture.vehicle, budget: &budget },
    )
    .await
    .expect("commit without backfill");
    assert_eq!(neighbour(), [1301, 1302]);
    fixture.assert_route_pending(1102);
    assert_eq!(fixture.backfill_all().await, 1);
    assert_eq!(fixture.served_route(1102).iter().map(|row| row.position.id).collect::<Vec<_>>(), [1303, 1304]);
    assert_eq!(neighbour(), [1301, 1302]);

    // Another appended ID does not excuse an edit below it.
    fixture.change(
        "append with a correction",
        "UPDATE public.positions SET latitude = latitude + 0.125 WHERE id = 1301;
         INSERT INTO public.positions (id, car_id, drive_id, date, latitude, longitude, odometer)
         VALUES (1305, 101, 1102, '2026-12-01 12:21:00', -38.025, -15.004, 127.0)",
    ).await;
    let mut invalid = None;
    let taken = refresh_from_checkpoint(
        &fixture.store, &fixture.source, &fixture.password, &fixture.request, fixture.vehicle, view_refresh_limits(),
        usize::MAX, HistoryRefreshScope::Tail, &mut HistoryRefreshNotes::default(), &mut invalid,
    )
    .await
    .expect("changed prefix");
    assert!(taken.is_none() && invalid.is_none());
    fixture.assert_route_pending(1101);
    fixture.assert_route_pending(1102);
}

/// Read the same boundary as the background rebuild, before any backfill.
/// 1101 shares a position range with 1102. The view has already read both.
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture"]
async fn a_rebuild_after_the_view_advanced_keeps_only_the_routes_still_proved() {
    let fixture = view_fixture("route-view-rebuild").await;
    fixture.backfill_all().await;
    let ids = |drive| {
        fixture
            .served_route(drive)
            .into_iter()
            .map(|row| row.position.id)
            .collect::<Vec<_>>()
    };
    let publish = async || {
        import_selected_history_snapshot_from_postgres_with_schema_22_and_progress(
            &fixture.store,
            &fixture.source,
            &fixture.password,
            &fixture.cursor_key,
            &fixture.request,
            view_import_limits(),
            Default::default(),
        )
        .await
        .expect("full publication before route backfill");
    };
    fixture
        .change("close 1102", VIEW_APPEND_DRIVE_AND_CHARGE)
        .await;
    fixture.incremental("refresh the read model").await;
    assert_eq!(ids(1101), [1301, 1302]);
    assert_eq!(ids(1102), [1303, 1304]);

    publish().await;
    assert_eq!(ids(1101), [1301, 1302]);
    assert_eq!(ids(1102), [1303, 1304]);
    assert_eq!(fixture.backfill_all().await, 0);

    // A correction between the two captures must still invalidate a route.
    // Revert exactly to the previous import. Comparing only to that import
    // would leave the view's intermediate coordinates visible indefinitely.
    let original = fixture.served_route(1101)[0].position.latitude;
    fixture
        .change(
            "edit 1101",
            "UPDATE public.positions SET latitude = latitude + 0.125 WHERE id = 1301",
        )
        .await;
    fixture.incremental("edit in view").await;
    assert!((fixture.served_route(1101)[0].position.latitude - original - 0.125).abs() < 1e-6);
    fixture
        .change(
            "undo the edit",
            "UPDATE public.positions SET latitude = latitude - 0.125 WHERE id = 1301",
        )
        .await;
    publish().await;
    fixture.assert_route_pending(1101);
    fixture.backfill_all().await;
    assert!((fixture.served_route(1101)[0].position.latitude - original).abs() < 1e-6);

    // A later backfill might have used another source snapshot, even
    // when the full import sees exactly the same rows as the view.
    let correct = "UPDATE public.positions SET latitude = latitude + 0.125 WHERE id = 1301";
    fixture.change("correct 1101", correct).await;
    fixture.incremental("correct in view").await;
    {
        let gate = fixture
            .store
            .acquire_publication_gate()
            .await
            .expect("gate");
        assert_eq!(
            fixture
                .store
                .discard_drive_routes(&gate, fixture.vehicle, &[1101])
                .unwrap(),
            1
        );
    }
    fixture.change("temporary edit", correct).await;
    assert_eq!(fixture.backfill_all().await, 1);
    assert!((fixture.served_route(1101)[0].position.latitude - original - 0.25).abs() < 1e-6);
    fixture
        .change(
            "return to view",
            "UPDATE public.positions SET latitude = latitude - 0.125 WHERE id = 1301",
        )
        .await;
    publish().await;
    fixture.assert_route_pending(1101);
    assert_eq!(fixture.backfill_all().await, 1);
    assert!((fixture.served_route(1101)[0].position.latitude - original - 0.125).abs() < 1e-6);
}

/// A tail probe can see a completed drive in an older position range through
/// the drive row alone. A publication then sees two changed ranges, including
/// the older one that the probe never read. Stop before the backfill.
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture"]
async fn a_rebuild_after_a_tail_refresh_preserves_the_unchanged_neighbour_of_an_older_append() {
    let fixture = view_fixture("route-older-append").await;
    let publish = async || {
        import_selected_history_snapshot_from_postgres_with_schema_22_and_progress(
            &fixture.store,
            &fixture.source,
            &fixture.password,
            &fixture.cursor_key,
            &fixture.request,
            view_import_limits(),
            Default::default(),
        )
        .await
        .expect("full publication before backfill");
    };
    fixture
        .change("higher position range", &ViewFixture::trial_sql(4, 2))
        .await;
    publish().await;
    fixture.backfill_all().await;
    let neighbour = || {
        fixture
            .served_route(1101)
            .into_iter()
            .map(|row| row.position.id)
            .collect::<Vec<_>>()
    };
    assert_eq!(neighbour(), [1301, 1302]);

    fixture
        .change(
            "close 1102 and append at the tail",
            &format!(
                "{VIEW_APPEND_DRIVE_AND_CHARGE};
         INSERT INTO public.positions (id, car_id, date, latitude, longitude, odometer)
         VALUES (200040002, 101, '2026-12-02 12:22:00', -38.026, -15.004, 231.0)"
            ),
        )
        .await;
    let (_, Some(_)) = fixture
        .scoped_first(HistoryRefreshScope::Tail)
        .await
        .expect("incremental view")
    else {
        panic!("the read model should have advanced");
    };
    assert_eq!(neighbour(), [1301, 1302]);
    assert_eq!(fixture.served_route(1102).len(), 2);
    publish().await;
    assert_eq!(
        neighbour(),
        [1301, 1302],
        "unchanged route before any backfill"
    );
    assert_eq!(
        fixture.served_route(1102).len(),
        2,
        "newly closed route before backfill"
    );
    assert_eq!(fixture.backfill_all().await, 0);

    fixture
        .change(
            "a genuine correction in the prefix",
            "UPDATE public.positions SET latitude = latitude + 0.125 WHERE id = 1301;
         INSERT INTO public.positions (id, car_id, drive_id, date, latitude, longitude, odometer)
         VALUES (1305, 101, 1102, '2026-12-01 12:23:00', -38.027, -15.005, 128.1)",
        )
        .await;
    publish().await;
    fixture.assert_route_pending(1101);
}

/// An ordinary migration does not ask for the history role, so it finishes
/// without a refresh checkpoint, in either capture mode. Its drives have
/// positions in the source and none here: never an empty page.
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture"]
async fn a_drive_without_a_checkpoint_cannot_have_an_empty_route() {
    let (history_source, password) = view_fixture_source();
    let source = ReadOnlySource::parse(
        &std::env::var("TESATLAS_HUB_W07_TEST_SOURCE").expect("synthetic source URL"),
    )
    .expect("credential-free fixture source");
    assert!(history_source.verifies_history_role() && !source.verifies_history_role());
    let cursor_key = CursorKey::from_bytes([135; 32]);
    for snapshot in [false, true] {
        let request = view_request(if snapshot { "no-checkpoint-snapshot" } else { "no-checkpoint-settled" });
        let root = crate::private_tempdir().expect("fixture data root");
        let store = HubStore::initialize(root.path().join("hub")).expect("fresh store");
        let imported = if snapshot {
            import_selected_history_snapshot_from_postgres_with_schema_22_and_progress(
                &store, &source, &password, &cursor_key, &request, view_import_limits(), Default::default(),
            )
            .await
        } else {
            import_selected_from_postgres_with_schema_22_and_progress(
                &store, &source, &password, &cursor_key, &request, view_import_limits(), Default::default(),
            )
            .await
        };
        let vehicle = imported.expect("ordinary import").import.vehicle_id;
        assert!(store.history_refresh_basis(vehicle).unwrap().is_none(), "no checkpoint was saved");
        assert_eq!(store.drive_route_totals(vehicle).unwrap(), (0, 0));
        let page = || {
            store
                .public_drive_positions_page(vehicle, 1101, 0, i64::MAX, None, 2_049)
                .map(|rows| rows.into_iter().map(|row| row.position.id).collect::<Vec<_>>())
        };
        assert!(matches!(page(), Err(crate::db::StoreError::DriveRoutePending)), "snapshot {snapshot}");
        let written = backfill_drive_routes(
            &store, &source, &password, &request, vehicle, view_refresh_limits(),
            &tokio_util::sync::CancellationToken::new(),
        )
        .await;
        assert!(written >= 1);
        assert_eq!(page().unwrap(), [1301, 1302], "the next read has the route");
    }
}

impl ViewFixture {
    /// The store as a restarted Hub opens it, with nothing held in memory.
    fn restart(&mut self) {
        self.store = HubStore::initialize(self._root.path().join("hub")).expect("reopened store");
    }

    async fn backfill_pass(&self, bounds: RouteBackfillBounds) -> u64 {
        backfill_drive_routes_within(
            &self.store, &self.source, &self.password, &self.request, self.vehicle, view_refresh_limits(),
            &tokio_util::sync::CancellationToken::new(), bounds,
        )
        .await
    }

    fn missing_routes(&self) -> Vec<i64> {
        self.store.drive_ids_missing_route(self.vehicle, u32::MAX).expect("missing routes")
    }
}

/// A discarded batch still uses the pass budget when its newest drive fits
/// on the single-drive retry. A restart resumes with the older drive.
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture"]
async fn discarded_route_batch_counts_against_the_pass_budget() {
    let bounds = RouteBackfillBounds {
        positions: 3, batch_positions: 2, single_drive_positions: 2, ..ROUTE_BACKFILL_BOUNDS
    };
    let mut fixture = view_fixture_of(
        "route-discarded-budget",
        "UPDATE public.drives SET end_date = '2026-12-01 12:11:00', end_position_id = 1303,
             end_km = 120.0, distance = 0.0, duration_min = 1
         WHERE id = 1102",
    )
    .await;
    assert_eq!(fixture.missing_routes(), [1102, 1101]);
    assert_eq!(fixture.source_routes().await[&1102], [1303]);
    assert_eq!(fixture.source_routes().await[&1101], [1301, 1302]);

    // The batch exceeds two positions. Its retry stores 1102 and spends the
    // rest of the pass budget. 1101 must not be read in the same pass.
    assert_eq!(fixture.backfill_pass(bounds).await, 1);
    assert_eq!(fixture.missing_routes(), [1101]);
    fixture.assert_route_pending(1101);
    assert_eq!(fixture.served_route(1102).iter().map(|row| row.position.id).collect::<Vec<_>>(), [1303]);

    fixture.restart();
    assert_eq!(fixture.missing_routes(), [1101]);
    fixture.assert_route_pending(1101);
    assert_eq!(fixture.served_route(1102).iter().map(|row| row.position.id).collect::<Vec<_>>(), [1303]);
    assert_eq!(fixture.backfill_pass(bounds).await, 1);
    assert!(fixture.missing_routes().is_empty());
    assert_eq!(fixture.served_route(1101).iter().map(|row| row.position.id).collect::<Vec<_>>(), [1301, 1302]);
    assert_eq!(fixture.served_route(1102).iter().map(|row| row.position.id).collect::<Vec<_>>(), [1303]);
    assert_eq!(fixture.backfill_pass(bounds).await, 0);
}

/// One drive a single position over the limit for one drive no longer keeps
/// the older one from its route. The bounds are the service's, by a thousand.
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture"]
async fn a_drive_over_the_backfill_limit_leaves_the_older_one_its_route() {
    let bounds = RouteBackfillBounds {
        positions: ROUTE_BACKFILL_POSITIONS / 1_000,
        batch_positions: ROUTE_BACKFILL_BATCH_POSITIONS / 1_000,
        single_drive_positions: ROUTE_BACKFILL_SINGLE_DRIVE_POSITIONS / 1_000,
        ..ROUTE_BACKFILL_BOUNDS
    };
    // 1102 ends with 501 positions.
    let fixture = view_fixture_of(
        "route-oversized",
        "INSERT INTO public.positions (id, car_id, drive_id, date, latitude, longitude, odometer)
         SELECT 10000 + n, 101, 1102, timestamp '2026-12-01 12:10:00' + n * interval '100 milliseconds',
                -38.021, -15.003, 120.0 + n * 0.01
           FROM generate_series(1, 500) AS n;
         UPDATE public.drives SET end_date = '2026-12-01 12:10:50', end_position_id = 10500,
             end_km = 125.0, distance = 5.0, duration_min = 1
         WHERE id = 1102",
    )
    .await;
    assert_eq!(fixture.missing_routes(), [1102, 1101]);
    for stored in [1, 0] {
        assert_eq!(fixture.backfill_pass(bounds).await, stored);
        assert_eq!(fixture.missing_routes(), [1102]);
        fixture.assert_route_pending(1102);
        assert_eq!(fixture.served_route(1101).iter().map(|row| row.position.id).collect::<Vec<_>>(), [1301, 1302]);
    }
    assert!(fixture.store.drive_route_backfill_pending(fixture.vehicle).unwrap());
}

/// Five oversized drives, more than one pass may read, above a history of
/// many batches, with small bounds. No pass stores a part of a route.
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture with the scale history"]
async fn oversized_drives_hold_up_no_other_route_and_a_corrected_one_gets_its_own() {
    const OVERSIZED: [i64; 5] = [1_011_040, 1_011_039, 1_011_038, 1_011_037, 1_011_036];
    // A batch of the fixture's drives holds 64 * 120 positions. An oversized
    // drive, of 10,001, costs a batch and itself, so one pass reads two.
    let bounds = RouteBackfillBounds {
        positions: 36_000, batch_positions: 8_000, single_drive_positions: 10_000, ..ROUTE_BACKFILL_BOUNDS
    };
    let mut fixture = view_fixture_of(
        "route-oversized-many",
        "INSERT INTO public.positions (id, car_id, drive_id, date, latitude, longitude, odometer)
         SELECT 200000000 + (drive.id - 1011036) * 10000 + n, 101, drive.id,
                drive.start_date + n * interval '100 milliseconds', -38.012, -15.003, drive.start_km + n * 0.001
           FROM public.drives AS drive CROSS JOIN generate_series(1, 9881) AS n
          WHERE drive.id BETWEEN 1011036 AND 1011040",
    )
    .await;
    let all = fixture.missing_routes();
    assert!(all.len() > 1_000 && all.starts_with(&OVERSIZED), "{:?}", &all[..6]);
    let next = |fixture: &ViewFixture| fixture.store.next_drive_routes_to_read(fixture.vehicle, 1, true).unwrap();

    // Bounds that are used up, and a stop, end a pass before its first read.
    assert_eq!(fixture.backfill_pass(RouteBackfillBounds { deadline: std::time::Duration::ZERO, ..bounds }).await, 0);
    let stop = tokio_util::sync::CancellationToken::new();
    stop.cancel();
    let stopped = backfill_drive_routes_within(
        &fixture.store, &fixture.source, &fixture.password, &fixture.request, fixture.vehicle, view_refresh_limits(),
        &stop, bounds,
    )
    .await;
    assert_eq!((stopped, next(&fixture)), (0, vec![OVERSIZED[0]]));

    // The first pass finds two and has read enough. A restart forgets them.
    assert_eq!(fixture.backfill_pass(bounds).await, 0);
    assert_eq!(next(&fixture), [OVERSIZED[2]]);
    fixture.restart();
    assert_eq!(next(&fixture), [OVERSIZED[0]]);
    assert_eq!(fixture.backfill_pass(bounds).await, 0);
    assert_eq!(fixture.backfill_pass(bounds).await, 0);
    assert_eq!(next(&fixture), [OVERSIZED[4]]);

    let mut stored = 0;
    let mut passes = 0;
    while fixture.missing_routes().len() > OVERSIZED.len() {
        let pass = fixture.backfill_pass(bounds).await;
        assert!((1..=320).contains(&pass), "each pass gets on, within its bounds: {pass}");
        stored += pass;
        passes += 1;
        assert!(passes <= 10, "{stored} routes in {passes} passes");
    }
    assert_eq!(fixture.missing_routes(), OVERSIZED);
    assert_eq!(stored, (all.len() - OVERSIZED.len()) as u64);
    let source = fixture.source_routes().await;
    let served = |fixture: &ViewFixture, drive| {
        fixture.served_route(drive).iter().map(|row| row.position.id).collect::<Vec<_>>()
    };
    for drive in &all[OVERSIZED.len()..] {
        assert_eq!(served(&fixture, *drive), source[drive], "drive {drive}");
    }

    // Only oversized drives are left: one of them for each pass, in turn.
    let mut turns = Vec::new();
    for _ in 0..=OVERSIZED.len() {
        turns.extend(next(&fixture));
        assert_eq!(fixture.backfill_pass(bounds).await, 0);
    }
    assert_eq!(turns.first(), turns.last(), "{turns:?}");
    turns.sort_unstable_by(|a, b| b.cmp(a));
    turns.dedup();
    assert_eq!(turns, OVERSIZED);
    for drive in OVERSIZED {
        fixture.assert_route_pending(drive);
    }

    // The source is corrected: the drive gets its whole route on its turn.
    let corrected = OVERSIZED[2];
    fixture.change("correct one", "DELETE FROM public.positions WHERE id >= 200000000 AND drive_id = 1011038").await;
    let mut stored = 0;
    for _ in 0..OVERSIZED.len() {
        stored += fixture.backfill_pass(bounds).await;
    }
    assert_eq!(stored, 1);
    assert_eq!(served(&fixture, corrected), fixture.source_routes().await[&corrected]);
    assert_eq!(served(&fixture, corrected).len(), 120);
    let left = [OVERSIZED[0], OVERSIZED[1], OVERSIZED[3], OVERSIZED[4]];
    assert_eq!(fixture.missing_routes(), left);

    // After a restart too they stay pending and nothing stored is lost.
    let totals = fixture.store.drive_route_totals(fixture.vehicle).unwrap();
    fixture.restart();
    assert_eq!(fixture.backfill_pass(bounds).await, 0);
    assert_eq!(fixture.missing_routes(), left);
    assert_eq!(fixture.store.drive_route_totals(fixture.vehicle).unwrap(), totals);
}

/// The incremental refresh stores a corrected drive's route itself. When a
/// change on the full path then drops it, the backfill reads that drive in its
/// ordinary place, not after every other drive without a route.
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture with the sparse scale history"]
async fn a_corrected_drive_stored_by_the_refresh_is_no_longer_left_for_last() {
    let fixture = view_fixture("route-oversized-corrected").await;
    fixture.backfill_all().await;
    let drive = 1_010_500_i64;
    fixture.store.defer_oversized_route(fixture.vehicle, drive);
    fixture.change("correct", "UPDATE public.positions SET latitude = latitude + 0.5 WHERE drive_id = 1010500").await;
    let (_, stats) = fixture.incremental("correct").await;
    assert!(stats.writes.routes_written >= 1, "{stats:?}");
    fixture.change("edit", "UPDATE public.positions SET latitude = latitude + 0.25 WHERE drive_id = 1010500").await;
    let taken = refresh_from_checkpoint(
        &fixture.store, &fixture.source, &fixture.password, &fixture.request, fixture.vehicle, view_refresh_limits(),
        usize::MAX, HistoryRefreshScope::Full, &mut HistoryRefreshNotes::default(), &mut None,
    )
    .await
    .expect("refresh");
    assert!(taken.is_none(), "the full path is left to run");
    let dropped = fixture.missing_routes();
    assert!(dropped.contains(&drive) && dropped.len() > 1, "{dropped:?}");
    assert_eq!(fixture.store.next_drive_routes_to_read(fixture.vehicle, u32::MAX, true).unwrap(), dropped);
}

const CORRECT_1101: &str = "UPDATE public.positions SET latitude = latitude + 0.125 WHERE id = 1302";

impl ViewFixture {
    fn request_for(&self, car: i64) -> SourceDbImportRequest {
        SourceDbImportRequest { scope: SourceDbImportScope::Selected(car), ..self.request.clone() }
    }

    /// The snapshot import `migrate` runs on an installation that is not
    /// history-only: it keeps no source checkpoint.
    async fn ordinary_import(&self, car: i64) -> Result<SourceDbSelectedImportReport, SourceDbImportError> {
        let source = ReadOnlySource::parse(
            &std::env::var("TESATLAS_HUB_W07_TEST_SOURCE").expect("synthetic source URL"),
        )
        .expect("credential-free fixture source");
        assert!(!source.verifies_history_role());
        import_selected_history_snapshot_from_postgres_with_schema_22_and_progress(
            &self.store, &source, &self.password, &self.cursor_key, &self.request_for(car),
            view_import_limits(), Default::default(),
        )
        .await
    }

    /// Car 202 beside car 101, with its route.
    async fn second_car(&self) -> Uuid {
        let request = self.request_for(202);
        let vehicle = import_selected_history_snapshot_from_postgres_with_schema_22_and_progress(
            &self.store, &self.source, &self.password, &self.cursor_key, &request,
            view_import_limits(), Default::default(),
        )
        .await
        .expect("second car")
        .import
        .vehicle_id;
        let written = backfill_drive_routes(
            &self.store, &self.source, &self.password, &request, vehicle, view_refresh_limits(),
            &tokio_util::sync::CancellationToken::new(),
        )
        .await;
        assert_eq!(written, 1, "car 202 has one closed drive");
        vehicle
    }

    /// The start of a new process: every pending publication is resolved.
    async fn restart_and_resume(&mut self) {
        self.store = HubStore::initialize(self._root.path().join("hub")).expect("reopened store");
        let gate = self.store.acquire_publication_gate().await.expect("gate");
        resume_import_publications(&self.store, &self.cursor_key, &gate).expect("resumed publications");
    }

    fn latitudes(&self, drive: i64) -> Vec<f64> {
        self.served_route(drive).iter().map(|row| row.position.latitude).collect()
    }
}

/// A paired client's read of one drive's positions, with the ETag it holds.
async fn read_paired_route(
    app: &replay_corpus::App,
    vehicle: Uuid,
    drive: i64,
    profile: &str,
    held: Option<&str>,
) -> (u16, Option<String>, Vec<u8>) {
    use http_body_util::BodyExt;
    use tower::ServiceExt;
    let mut request = axum::http::Request::builder()
        .uri(format!("/v1/vehicles/{vehicle}/drives/{drive}/positions"))
        .header(axum::http::header::AUTHORIZATION, format!("Bearer {}", app.bearer))
        .header(crate::server::SYNC_PROFILE_HEADER, profile);
    if let Some(held) = held {
        request = request.header(axum::http::header::IF_NONE_MATCH, held);
    }
    let response = app
        .app
        .clone()
        .oneshot(request.body(axum::body::Body::empty()).expect("request"))
        .await
        .expect("response");
    let status = response.status().as_u16();
    let etag = response.headers().get(axum::http::header::ETAG).map(|value| value.to_str().unwrap().to_owned());
    (status, etag, response.into_body().collect().await.expect("body").to_bytes().to_vec())
}

/// #531: an import without a source checkpoint left every stored route as it
/// was, so a paired client had a corrected route confirmed as unchanged.
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture"]
async fn an_ordinary_import_never_confirms_a_corrected_route() {
    let mut fixture = view_fixture("route-ordinary").await;
    fixture.change("close 1102", VIEW_APPEND_DRIVE_AND_CHARGE).await;
    fixture.incremental("close 1102").await;
    fixture.backfill_all().await;
    let second = fixture.second_car().await;
    let app = replay_corpus::App::pair(&fixture.store, &fixture.cursor_key);
    let profiles = ["hub-sync-v1@1.3.0", "hub-sync-v1@1.4.0"];
    let first = fixture.vehicle;
    let mut held = Vec::new();
    for profile in profiles {
        for (vehicle, drive) in [(first, 1101), (first, 1102), (second, 2101)] {
            let (status, etag, body) = read_paired_route(&app, vehicle, drive, profile, None).await;
            assert_eq!(status, 200, "drive {drive}");
            held.push((profile, vehicle, drive, etag.expect("etag"), body));
        }
    }
    let corrected = fixture.latitudes(1101)[1] + 0.125;

    fixture.change("correct 1101", CORRECT_1101).await;
    // The first import publishes the correction, the second finds nothing new.
    for (label, skipped) in [("correction", false), ("repeat", true)] {
        let report = fixture.ordinary_import(101).await.expect("ordinary import");
        assert_eq!(report.import.skipped, skipped, "{label}");
        for reopened in [false, true] {
            if reopened {
                fixture.restart_and_resume().await;
            }
            for (profile, vehicle, drive, etag, body) in &held {
                let conditional = read_paired_route(&app, *vehicle, *drive, profile, Some(etag)).await;
                let full = read_paired_route(&app, *vehicle, *drive, profile, None).await;
                if *drive == 1101 {
                    assert_eq!((conditional.0, full.0), (503, 503), "{label}: the earlier points are gone");
                    assert!(conditional.1.is_none() && full.1.is_none(), "{label}");
                } else {
                    // An unchanged route stays, in the corrected car as well.
                    assert_eq!((conditional.0, full.0), (304, 200), "{label}: drive {drive}");
                    assert_eq!(&full.2, body, "{label}: drive {drive}");
                }
            }
        }
    }

    // The next history import with a backfill brings the corrected route.
    import_selected_history_snapshot_from_postgres_with_schema_22_and_progress(
        &fixture.store, &fixture.source, &fixture.password, &fixture.cursor_key, &fixture.request,
        view_import_limits(), Default::default(),
    )
    .await
    .expect("history import");
    fixture.backfill_all().await;
    assert!((fixture.latitudes(1101)[1] - corrected).abs() < 1e-9);
    let (_, _, _, stale, _) = &held[0];
    let (status, etag, _) = read_paired_route(&app, first, 1101, profiles[0], Some(stale)).await;
    assert_eq!(status, 200);
    assert_ne!(etag.as_ref(), Some(stale));
    // An ordinary import of the same rows proves that route and keeps it.
    fixture.ordinary_import(101).await.expect("ordinary import");
    assert_eq!(read_paired_route(&app, first, 1101, profiles[0], etag.as_deref()).await.0, 304);
}

/// A route the incremental view edited goes when the source returns to the
/// rows of the last import: the import then finds its history unchanged.
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture"]
async fn an_ordinary_import_of_reverted_rows_drops_the_route_the_view_edited() {
    let fixture = view_fixture("route-ordinary-revert").await;
    fixture.backfill_all().await;
    let original = fixture.latitudes(1101);
    fixture.change("edit", CORRECT_1101).await;
    fixture.incremental("edit").await;
    assert_ne!(fixture.latitudes(1101), original);
    fixture
        .change("revert", "UPDATE public.positions SET latitude = latitude - 0.125 WHERE id = 1302")
        .await;
    fixture.ordinary_import(101).await.expect("ordinary import");
    fixture.assert_route_pending(1101);
}

/// An import that ends before its commit leaves the routes of the last
/// committed state; one that ends after it has dropped the outdated route.
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture"]
async fn an_interrupted_ordinary_import_drops_a_corrected_route_only_with_its_commit() {
    use futures_util::FutureExt;

    for (point, committed) in [("captured", false), ("schema_22", true)] {
        let mut fixture = view_fixture(&format!("route-ordinary-{point}")).await;
        fixture.backfill_all().await;
        let earlier = fixture.latitudes(1101);
        fixture.change("correct 1101", CORRECT_1101).await;
        IMPORT_PUBLICATION_CRASH_AT.with(|at| at.set(Some(point)));
        let crashed = std::panic::AssertUnwindSafe(fixture.ordinary_import(101)).catch_unwind().await;
        assert!(crashed.is_err(), "the import ended at {point}");
        for _ in 0..2 {
            if committed {
                fixture.assert_route_pending(1101);
            } else {
                assert_eq!(fixture.latitudes(1101), earlier, "{point}: nothing was committed");
            }
            fixture.restart_and_resume().await;
        }
        fixture.ordinary_import(101).await.expect("the retry");
        fixture.assert_route_pending(1101);
        // Each round starts from the fixture's own rows.
        fixture
            .change("undo", "UPDATE public.positions SET latitude = latitude - 0.125 WHERE id = 1302")
            .await;
    }
}

/// #534: a repeat import of 400,000 new positions outgrew the working file and
/// failed as a full disk, on every retry. Its changed rows held more than the
/// 256 MiB that a fixed limit offered; here the floor is 4 MiB and 20,000 new
/// positions hold some 14 MiB.
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture"]
async fn a_repeat_import_takes_in_more_new_positions_than_the_floor_offers() {
    const NEWEST: i64 = 9002;
    crate::source_db_direct::TEST_SUCCESSOR_PAYLOAD_FLOOR.set(4 * 1024 * 1024);
    let mut fixture = view_fixture("large-catch-up").await;
    fixture
        .change(
            "20,000 new positions",
            "INSERT INTO public.drives (id, car_id, start_date, end_date, start_km, end_km, distance, duration_min)
             SELECT 9000 + n, 101, timestamp '2026-12-02' + n * interval '6 hours',
                    timestamp '2026-12-02' + n * interval '6 hours' + interval '9999 seconds',
                    1000 + n * 100, 1000 + n * 100 + 99, 99, 167
               FROM generate_series(1, 2) AS n;
             INSERT INTO public.positions (id, car_id, drive_id, date, latitude, longitude, odometer)
             SELECT 1000000 + n * 10000 + point, 101, 9000 + n,
                    timestamp '2026-12-02' + n * interval '6 hours' + point * interval '1 second',
                    -38.012 + point * 0.000001, -15.003 - point * 0.000001, 1000 + n * 100 + point * 0.0099
               FROM generate_series(1, 2) AS n, generate_series(0, 9999) AS point",
        )
        .await;
    let limits = SourceDbReadLimits { maximum_stage_bytes: 16 * 1024 * 1024 * 1024, ..view_import_limits() };
    let import = || {
        import_selected_history_snapshot_from_postgres_with_schema_22_and_progress(
            &fixture.store, &fixture.source, &fixture.password, &fixture.cursor_key, &fixture.request,
            limits, Default::default(),
        )
    };
    let second = Box::pin(import()).await.expect("large repeat import");
    assert!(!second.import.skipped);
    let repeat = Box::pin(import()).await.expect("repeat of the large import");
    assert!(repeat.import.skipped);

    fixture.restart_and_resume().await;
    let drives = view_ids(&view_read_model(&fixture.store, fixture.vehicle), "drives");
    assert!(drives.contains(&NEWEST), "the reopened store holds the new drive");
    fixture.backfill_all().await;
    assert_eq!(fixture.served_route(NEWEST).len(), 10_000);
}
