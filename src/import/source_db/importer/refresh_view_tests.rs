// SPDX-License-Identifier: AGPL-3.0-only

// H6 P2: a history refresh whose source changed by a bounded set of sessions
// re-projects only those into the read model, from the checkpoint's own
// snapshot, and commits the view and its basis atomically. Production takes
// this path only for a history above the full path's row cap; these tests
// lower that threshold to 0 so the small fixture exercises it too. Each test needs a
// fresh disposable PostgreSQL fixture (`pg.sh` of the H6 harness); the
// O(change) test needs its scale history.

struct ViewFixture {
    _root: tempfile::TempDir,
    store: HubStore,
    source: ReadOnlySource,
    password: SourceDbPassword,
    cursor_key: CursorKey,
    request: SourceDbImportRequest,
    vehicle: Uuid,
    owner: tokio_postgres::Client,
    _owner_task: tokio::task::JoinHandle<Result<(), tokio_postgres::Error>>,
}

/// The limits `refresh_selected_history` applies to every cycle.
fn view_refresh_limits() -> SourceDbReadLimits {
    let mut limits = SourceDbReadLimits {
        maximum_rows: 250_000,
        maximum_stage_bytes: 384 * 1024 * 1024,
        minimum_free_bytes: 0,
        ..SourceDbReadLimits::default()
    };
    limits.connect_timeout = limits.connect_timeout.min(std::time::Duration::from_secs(8));
    limits.copy_statement_timeout = limits.copy_statement_timeout.min(std::time::Duration::from_secs(60));
    limits
}

fn view_import_limits() -> SourceDbReadLimits {
    SourceDbReadLimits {
        maximum_rows: 2_000_000,
        maximum_stage_bytes: 2 * 1024 * 1024 * 1024,
        minimum_free_bytes: 0,
        ..SourceDbReadLimits::default()
    }
}

fn view_fixture_source() -> (ReadOnlySource, SourceDbPassword) {
    let source = ReadOnlySource::parse(
        &std::env::var("TESATLAS_HUB_W07_TEST_SOURCE").expect("synthetic source URL"),
    )
    .expect("credential-free fixture source")
    .require_history_role();
    assert_eq!(source.user(), Some("fixture_reader"));
    assert_eq!(source.database_name(), "source_fixture");
    (source, SourceDbPassword::from_bytes(b"fixture-password").expect("synthetic password"))
}

fn view_request(source_key: &str) -> SourceDbImportRequest {
    SourceDbImportRequest {
        new_import_source: false,
        source_key: source_key.into(),
        scope: SourceDbImportScope::Selected(101),
        imported_at_ms: 1_800_000_000_000,
    }
}

/// A fresh store with one history import of car 101.
async fn import_view_store(
    source: &ReadOnlySource,
    password: &SourceDbPassword,
    cursor_key: &CursorKey,
    request: &SourceDbImportRequest,
) -> (tempfile::TempDir, HubStore, Uuid) {
    let root = crate::private_tempdir().expect("fixture data root");
    let store = HubStore::initialize(root.path().join("hub")).expect("fresh store");
    let imported = import_selected_history_snapshot_from_postgres_with_schema_22_and_progress(
        &store, source, password, cursor_key, request, view_import_limits(), Default::default(),
    )
    .await
    .expect("history import");
    let vehicle = imported.import.vehicle_id;
    (root, store, vehicle)
}

async fn view_fixture(source_key: &str) -> ViewFixture {
    let (source, password) = view_fixture_source();
    let cursor_key = CursorKey::from_bytes([135; 32]);
    let request = view_request(source_key);
    let (root, store, vehicle) = import_view_store(&source, &password, &cursor_key, &request).await;
    let (owner, connection) = tokio_postgres::Config::new()
        .host_path(std::env::var("TESATLAS_HUB_W07_TEST_SOCKET").expect("fixture owner socket"))
        .port(source.port())
        .dbname("source_fixture")
        .user("fixture_owner")
        .connect(tokio_postgres::NoTls)
        .await
        .expect("disposable fixture owner");
    ViewFixture {
        _root: root,
        store,
        source,
        password,
        cursor_key,
        request,
        vehicle,
        owner,
        _owner_task: tokio::spawn(connection),
    }
}

/// The read model the public JSON API serves, as JSON values.
fn view_read_model(store: &HubStore, vehicle: Uuid) -> serde_json::Value {
    let history = store.materialised_history(vehicle).expect("read model");
    serde_json::json!({
        "car": history.car,
        "drives": history.drives,
        "positions": history.positions,
        "charges": history.charges,
        "charge_samples": history.charge_samples,
        "states": history.states,
        "updates": history.updates,
    })
}

fn view_ids(model: &serde_json::Value, kind: &str) -> Vec<i64> {
    model[kind].as_array().expect(kind).iter().map(|row| row["id"].as_i64().expect("row id")).collect()
}

impl ViewFixture {
    async fn change(&self, label: &str, sql: &str) {
        self.owner
            .batch_execute(&format!("BEGIN; {sql}; COMMIT;"))
            .await
            .unwrap_or_else(|error| panic!("{label}: {error}"));
    }

    /// One checkpoint-first refresh, as the automatic refresh runs it.
    async fn checkpoint_first(&self) -> Option<(SourceDbImportReport, Option<HistoryViewRefreshStats>)> {
        refresh_from_checkpoint(
            &self.store, &self.source, &self.password, &self.request, self.vehicle, view_refresh_limits(), 0,
            HistoryRefreshScope::Full, &mut HistoryRefreshNotes::default(),
        )
            .await
            .expect("checkpoint-first refresh")
    }

    /// A refresh that must take the incremental view path.
    async fn incremental(&self, label: &str) -> (SourceDbImportReport, HistoryViewRefreshStats) {
        match self.checkpoint_first().await {
            Some((report, Some(stats))) => {
                assert!(!report.skipped, "{label}: the view changed");
                (report, stats)
            }
            other => panic!("{label}: expected an incremental view refresh, got {other:?}"),
        }
    }

    async fn assert_checkpoint_only(&self, label: &str) {
        match self.checkpoint_first().await {
            Some((report, None)) => {
                assert!(report.skipped && report.projected_rows == 0, "{label}: {report:?}");
            }
            other => panic!("{label}: expected a checkpoint-only refresh, got {other:?}"),
        }
    }

    /// The read model equals a fresh full import of the same source.
    async fn assert_equals_fresh_import(&self, label: &str) -> serde_json::Value {
        let (_root, fresh, fresh_vehicle) =
            import_view_store(&self.source, &self.password, &self.cursor_key, &self.request).await;
        let expected = view_read_model(&fresh, fresh_vehicle);
        let actual = view_read_model(&self.store, self.vehicle);
        for kind in ["car", "drives", "positions", "charges", "charge_samples", "states", "updates"] {
            if kind != "car" {
                assert_eq!(view_ids(&actual, kind), view_ids(&expected, kind), "{label}: {kind} IDs");
            }
            assert_eq!(actual[kind], expected[kind], "{label}: {kind} rows");
        }
        actual
    }
}

const VIEW_APPEND_DRIVE_AND_CHARGE: &str = "
    INSERT INTO public.positions (id, car_id, drive_id, date, latitude, longitude, odometer)
    VALUES (1304, 101, 1102, '2026-12-01 12:22:00', -38.026, -15.004, 128.0);
    UPDATE public.drives SET end_date = '2026-12-01 12:22:00', end_position_id = 1304,
        end_km = 128.0, distance = 8.0, duration_min = 12
    WHERE id = 1102 AND car_id = 101 AND end_date IS NULL;
    INSERT INTO public.charging_processes
        (id, car_id, position_id, start_date, end_date, charge_energy_added, duration_min)
    VALUES (1202, 101, 1304, '2026-12-01 12:24:00', '2026-12-01 13:24:00', 4.5, 60);
    INSERT INTO public.charges
        (id, charging_process_id, date, battery_level, charge_energy_added, charger_power, ideal_battery_range_km)
    VALUES (1403, 1202, '2026-12-01 12:24:00', 47, 0.0, 5, 188.0),
           (1404, 1202, '2026-12-01 13:24:00', 55, 4.5, 0, 220.0)";

/// Scale fixture (124,803 positions of car 101): a new drive and charge read
/// the car's session rows, the related positions of the affected sessions and
/// the new samples, never the position history, and write only them.
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture with the scale history"]
async fn incremental_view_refresh_reads_and_writes_only_an_appended_drive_and_charge() {
    let fixture = view_fixture("view-append").await;
    let before = view_read_model(&fixture.store, fixture.vehicle);
    assert!(view_ids(&before, "drives").len() > 1000, "the scale history is imported");
    assert!(!view_ids(&before, "drives").contains(&1102) && !view_ids(&before, "charges").contains(&1202));
    fixture.assert_checkpoint_only("unchanged").await;
    assert!(!fixture.store.history_refresh_view_is_ahead(fixture.vehicle).unwrap(), "a fresh import is not behind");

    fixture.change("append", VIEW_APPEND_DRIVE_AND_CHARGE).await;
    let (report, stats) = fixture.incremental("append").await;
    assert!(
        fixture.store.history_refresh_view_is_ahead(fixture.vehicle).unwrap(),
        "the view is ahead of the App's packs: a rebuild is due"
    );
    // Positions 1301..1304 share one 256-ID range of drives 1101 and 1102,
    // and samples 1401..1404 one range of processes 1201 and 1202: a changed
    // range re-projects every session it holds.
    assert_eq!(stats.affected_drives, 2, "{stats:?}");
    assert_eq!(stats.affected_charging_processes, 2, "{stats:?}");
    assert!(stats.reads.related_positions <= 2 * 2 + 2, "{stats:?}");
    assert_eq!(stats.reads.charge_samples, 4, "{stats:?}");
    // Session rows: the car's drives and processes, its car row; no position.
    let drives = u64::try_from(view_ids(&before, "drives").len()).unwrap();
    assert!(stats.reads.session_rows <= drives + 16, "{stats:?}");
    assert_eq!(
        stats.writes,
        crate::db::HistoryViewWrites {
            drives_written: 1, charges_written: 1, samples_written: 2,
            // The routes of the two drives the changed range names.
            routes_written: 2, ..Default::default()
        },
    );
    assert_eq!(report.projected_rows, 6);
    // Their positions only: the new drive's four and the open drive's three.
    assert!(stats.reads.route_positions <= 8, "{stats:?}");
    // The reported latest drive and charge follow the view.
    let freshness = fixture.store.history_freshness(
        Some(&fixture.store.history_refresh_basis(fixture.vehicle).unwrap().expect("basis").0),
        fixture.request.imported_at_ms,
    )
    .expect("freshness");
    let end_ms = |kind: &str, id: i64| {
        let model = view_read_model(&fixture.store, fixture.vehicle);
        model[kind].as_array().unwrap().iter().find(|row| row["id"] == id).expect("row")["end_date_ms"].as_i64()
    };
    assert_eq!(freshness.latest_drive_end_ms, end_ms("drives", 1102));
    assert_eq!(freshness.latest_charge_end_ms, end_ms("charges", 1202));
    let after = fixture.assert_equals_fresh_import("append").await;
    assert_eq!(view_ids(&after, "drives").iter().filter(|id| **id == 1102).count(), 1);
    assert_eq!(view_ids(&after, "charges").iter().filter(|id| **id == 1202).count(), 1);
    fixture.assert_checkpoint_only("after the append").await;
}

/// An edited old position re-projects only the sessions of its 256-ID range
/// and the sessions that start, end or charge inside it, and rewrites only the
/// drive whose projection it changes.
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture with the scale history"]
async fn incremental_view_refresh_reprojects_only_the_drive_of_an_edited_old_position() {
    let fixture = view_fixture("view-edit").await;
    // Drive 1010500's last position (scale ids: drive * 120 + 119).
    fixture
        .change("edit", "UPDATE public.positions SET latitude = latitude + 0.0001 WHERE id = 1010500 * 120 + 119")
        .await;
    let (_, stats) = fixture.incremental("edit").await;
    assert!((1..=4).contains(&stats.affected_drives), "{stats:?}");
    assert_eq!(stats.affected_charging_processes, 0, "{stats:?}");
    assert_eq!(stats.reads.charge_samples, 0, "{stats:?}");
    // The drive's end coordinates are part of its row; nothing else changed
    // but the routes of the three drives the edited range names, which the
    // view had none of yet (the positions of each are read, once).
    assert_eq!(
        stats.writes,
        crate::db::HistoryViewWrites { drives_written: 1, routes_written: 3, ..Default::default() },
        "{stats:?}"
    );
    assert!(stats.reads.route_positions <= 4 * 120, "{stats:?}");
    fixture.assert_equals_fresh_import("edit").await;
    fixture.assert_checkpoint_only("after the edit").await;
}

/// A deleted drive and charging process (with its samples) leave the read
/// model in one refresh, and a second refresh finds nothing to do.
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture"]
async fn incremental_view_refresh_removes_a_deleted_drive_and_charge_once() {
    let fixture = view_fixture("view-delete").await;
    let before = view_read_model(&fixture.store, fixture.vehicle);
    assert!(view_ids(&before, "drives").contains(&1101) && view_ids(&before, "charges").contains(&1201));
    fixture
        .change(
            "delete",
            "DELETE FROM public.charges WHERE charging_process_id = 1201;
             DELETE FROM public.charging_processes WHERE id = 1201;
             UPDATE public.drives SET start_position_id = NULL, end_position_id = NULL WHERE id = 1101;
             DELETE FROM public.positions WHERE drive_id = 1101;
             DELETE FROM public.drives WHERE id = 1101",
        )
        .await;
    let (_, stats) = fixture.incremental("delete").await;
    assert_eq!(
        (stats.writes.drives_removed, stats.writes.charges_removed, stats.writes.samples_removed),
        (1, 1, 2),
        "{stats:?}"
    );
    let after = fixture.assert_equals_fresh_import("delete").await;
    assert!(!view_ids(&after, "drives").contains(&1101) && !view_ids(&after, "charges").contains(&1201));
    fixture.assert_checkpoint_only("after the delete").await;
}

/// Several incremental refreshes in a row equal a fresh full import at the
/// read-model level after every step, and a later full import supersedes the
/// incremental basis without disturbing the view.
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture"]
async fn incremental_view_refreshes_equal_a_fresh_full_import() {
    let fixture = view_fixture("view-equivalence").await;
    for (label, sql) in [
        ("append drive and charge", VIEW_APPEND_DRIVE_AND_CHARGE),
        // The end of drive 1101 and the charging position of process 1201.
        ("edit a shared position", "UPDATE public.positions SET latitude = latitude + 0.0001 WHERE id = 1302"),
        ("edit a sample", "UPDATE public.charges SET battery_level = 43 WHERE id = 1401"),
        ("edit a process", "UPDATE public.charging_processes SET charge_energy_added = 6.5 WHERE id = 1201"),
        (
            "add an address",
            "INSERT INTO public.addresses (id, display_name, name, inserted_at, updated_at)
             VALUES (501, 'Fixture Street 1', 'Fixture Home', '2026-12-01', '2026-12-01');
             UPDATE public.drives SET start_address_id = 501 WHERE id = 1101",
        ),
        ("rename the address", "UPDATE public.addresses SET display_name = 'Fixture Office 2' WHERE id = 501"),
        ("add a sample", "INSERT INTO public.charges (id, charging_process_id, date, battery_level, charge_energy_added, charger_power, ideal_battery_range_km) VALUES (1405, 1202, '2026-12-01 12:54:00', 51, 2.0, 5, 200.0)"),
        ("delete the new charge", "DELETE FROM public.charges WHERE charging_process_id = 1202; DELETE FROM public.charging_processes WHERE id = 1202"),
    ] {
        fixture.change(label, sql).await;
        let (_, stats) = fixture.incremental(label).await;
        assert!(stats.writes.rows() > 0, "{label}: the view changed: {stats:?}");
        fixture.assert_equals_fresh_import(label).await;
        fixture.assert_checkpoint_only(label).await;
    }
    // A manual full import reconciles the same view and takes the basis back.
    let model = view_read_model(&fixture.store, fixture.vehicle);
    import_selected_history_snapshot_from_postgres_with_schema_22_and_progress(
        &fixture.store, &fixture.source, &fixture.password, &fixture.cursor_key, &fixture.request,
        view_import_limits(), Default::default(),
    )
    .await
    .expect("full import after incremental refreshes");
    assert_eq!(view_read_model(&fixture.store, fixture.vehicle), model, "the full import agrees");
    let committed = fixture.store.history_refresh_checkpoint(fixture.vehicle).unwrap().expect("committed").1;
    let basis = fixture.store.history_refresh_basis(fixture.vehicle).unwrap().expect("basis").1;
    assert_eq!(basis, committed, "the committed checkpoint is the basis again");
    assert!(
        !fixture.store.history_refresh_view_is_ahead(fixture.vehicle).unwrap(),
        "a full import brings the packs up: no rebuild is due"
    );
    fixture.assert_checkpoint_only("after the full import").await;
    // The drive the view added is an imported row for the seam: deleting it
    // in the source removes it on the next full import.
    fixture
        .change(
            "delete the appended drive",
            "UPDATE public.drives SET end_position_id = NULL WHERE id = 1102;
             DELETE FROM public.positions WHERE drive_id = 1102;
             DELETE FROM public.drives WHERE id = 1102",
        )
        .await;
    fixture.incremental("delete the appended drive").await;
    fixture.assert_equals_fresh_import("delete the appended drive").await;
}

/// A refresh interrupted before its commit (an injected commit fault, or a
/// stop) leaves the last view and basis; the next refresh applies the change.
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture"]
async fn interrupted_incremental_view_refresh_keeps_the_last_view() {
    let fixture = view_fixture("view-interrupt").await;
    let model = view_read_model(&fixture.store, fixture.vehicle);
    let basis = fixture.store.history_refresh_basis(fixture.vehicle).unwrap().expect("basis");
    fixture.change("append", VIEW_APPEND_DRIVE_AND_CHARGE).await;

    fixture.store.inject_stream_fault(crate::db::StreamFaultPoint::Commit);
    let failed = refresh_from_checkpoint(
        &fixture.store, &fixture.source, &fixture.password, &fixture.request, fixture.vehicle, view_refresh_limits(), 0,
        HistoryRefreshScope::Full, &mut HistoryRefreshNotes::default(),
    )
    .await;
    assert!(failed.is_err(), "the injected commit fault fails the refresh: {failed:?}");
    assert_eq!(view_read_model(&fixture.store, fixture.vehicle), model, "fault: the last view stays");
    assert_eq!(fixture.store.history_refresh_basis(fixture.vehicle).unwrap().expect("basis"), basis);
    assert_eq!(
        fixture.store.drive_route_totals(fixture.vehicle).unwrap().0,
        0,
        "fault: no drive route is stored without its drive"
    );

    let stop = tokio_util::sync::CancellationToken::new();
    stop.cancel();
    let stopped = refresh_selected_history(
        &fixture.store, &fixture.source, &fixture.password, &fixture.cursor_key, &fixture.request, fixture.vehicle,
        view_refresh_limits(), stop,
    )
    .await;
    assert!(matches!(stopped, Err(SourceDbImportError::HistoryRefreshInterrupted)), "{stopped:?}");
    assert_eq!(view_read_model(&fixture.store, fixture.vehicle), model, "stop: the last view stays");

    let (report, _) = fixture.incremental("the next refresh").await;
    // The two drives, the charge and its samples, and the two drives' routes.
    assert_eq!(report.projected_rows, 6, "{report:?}");
    assert_eq!(fixture.store.drive_route_totals(fixture.vehicle).unwrap().0, 2, "the routes arrive with their drives");
    fixture.assert_equals_fresh_import("after the interruption").await;
}

/// A drive the view removes leaves no journal row: the App layer stays at the
/// last full import, so the next full import publishes the removal with the
/// rest and leaves no pending mutation behind.
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture"]
async fn incremental_view_drive_removal_is_not_journalled_and_a_full_import_leaves_none_pending() {
    let fixture = view_fixture("view-drive-journal").await;
    let journal = |store: &HubStore, vehicle: Uuid| -> (i64, i64) {
        let connection = store.open().expect("catalogue");
        connection
            .query_row(
                "SELECT COUNT(*), COALESCE(SUM(published = 0), 0) FROM sync_mutations WHERE vehicle_id = ?1",
                rusqlite::params![vehicle.to_string()],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .expect("journal counts")
    };
    let (rows_before, pending_before) = journal(&fixture.store, fixture.vehicle);
    assert_eq!(pending_before, 0, "a fresh import leaves nothing pending");
    fixture
        .change(
            "delete a drive",
            "DELETE FROM public.charges WHERE charging_process_id = 1201;
             DELETE FROM public.charging_processes WHERE id = 1201;
             UPDATE public.drives SET start_position_id = NULL, end_position_id = NULL WHERE id = 1101;
             DELETE FROM public.positions WHERE drive_id = 1101;
             DELETE FROM public.drives WHERE id = 1101",
        )
        .await;
    let (_, stats) = fixture.incremental("delete a drive").await;
    assert_eq!(stats.writes.drives_removed, 1, "{stats:?}");
    assert!(!view_ids(&view_read_model(&fixture.store, fixture.vehicle), "drives").contains(&1101));
    assert_eq!(journal(&fixture.store, fixture.vehicle), (rows_before, 0), "the view journalled nothing");
    assert!(!fixture.store.has_unpublished_sync_mutations(fixture.vehicle).unwrap());

    let model = view_read_model(&fixture.store, fixture.vehicle);
    import_selected_history_snapshot_from_postgres_with_schema_22_and_progress(
        &fixture.store, &fixture.source, &fixture.password, &fixture.cursor_key, &fixture.request,
        view_import_limits(), Default::default(),
    )
    .await
    .expect("full import after the view's drive removal");
    assert_eq!(view_read_model(&fixture.store, fixture.vehicle), model, "the full import agrees");
    assert!(
        !fixture.store.has_unpublished_sync_mutations(fixture.vehicle).unwrap(),
        "no pending mutation after the full import"
    );
    fixture.assert_checkpoint_only("after the full import").await;
}
