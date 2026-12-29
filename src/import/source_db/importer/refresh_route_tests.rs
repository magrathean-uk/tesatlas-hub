// SPDX-License-Identifier: AGPL-3.0-only

// H2: the drive routes of the read model against the disposable two-car
// PostgreSQL fixture (the one the view refresh tests use). Tests marked
// "scale" need the fixture with the scale history (1,040 drives of 120
// positions for car 101).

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

    let mut fixture = view_fixture("route-backfill-same-run").await;
    // 1099 and 1100 each have one position in the ID range of 1302 and
    // 200,000 far above it. A change in that range names them with 1101.
    for (drive, low, high, day) in [(1099, 1290, 300_000_000, 1), (1100, 1291, 400_000_000, 2)] {
        fixture
            .change(
                "a long older drive",
                &format!(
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
                      WHERE id = {drive}"
                ),
            )
            .await;
    }
    let report = import_selected_history_snapshot_from_postgres_with_schema_22_and_progress(
        &fixture.store, &fixture.source, &fixture.password, &fixture.cursor_key, &fixture.request,
        view_import_limits(), Default::default(),
    )
    .await
    .expect("import the long drives");
    assert!(!report.import.skipped);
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
#[ignore = "needs the disposable two-car PostgreSQL fixture with the scale history"]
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
#[ignore = "needs the disposable two-car PostgreSQL fixture with the scale history"]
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
