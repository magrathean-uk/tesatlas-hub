// SPDX-License-Identifier: AGPL-3.0-only

// H6 P2: a history refresh whose source changed by a bounded set of sessions
// re-projects only those into the read model, from the checkpoint's own
// snapshot, and commits the view and its basis atomically. Production takes
// this path only for a history above the full path's row cap; these tests
// lower that threshold to 0 so the small fixture exercises it too. The bounded
// short-history test uses the ordinary public path. Each test needs a fresh
// disposable PostgreSQL fixture (`scripts/test-history-postgres.sh`); the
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
    view_fixture_of(source_key, "").await
}

/// [`view_fixture`] of a source that `sql` changed before the import.
async fn view_fixture_of(source_key: &str, sql: &str) -> ViewFixture {
    let (source, password) = view_fixture_source();
    let cursor_key = CursorKey::from_bytes([135; 32]);
    let request = view_request(source_key);
    let (owner, connection) = tokio_postgres::Config::new()
        .host_path(std::env::var("TESATLAS_HUB_W07_TEST_SOCKET").expect("fixture owner socket"))
        .port(source.port())
        .dbname("source_fixture")
        .user("fixture_owner")
        .connect(tokio_postgres::NoTls)
        .await
        .expect("disposable fixture owner");
    let owner_task = tokio::spawn(connection);
    owner.batch_execute(sql).await.expect("fixture change");
    let (root, store, vehicle) = import_view_store(&source, &password, &cursor_key, &request).await;
    ViewFixture {
        _root: root,
        store,
        source,
        password,
        cursor_key,
        request,
        vehicle,
        owner,
        _owner_task: owner_task,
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
            HistoryRefreshScope::Full, &mut HistoryRefreshNotes::default(), &mut None,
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

/// A requested full snapshot keeps the existing base for a sparse correction.
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture"]
async fn full_snapshot_repeat_and_sparse_correction_keep_the_base() {
    async fn snapshot(fixture: &ViewFixture, request: &SourceDbImportRequest) -> SourceDbImportReport {
        import_selected_history_snapshot_from_postgres_with_schema_22_and_progress(
            &fixture.store, &fixture.source, &fixture.password, &fixture.cursor_key, request,
            view_import_limits(), Default::default(),
        ).await.expect("full history snapshot").import
    }

    let mut fixture = Box::pin(view_fixture("full-repeat-correction")).await;
    let mut other_request = view_request("full-repeat-correction");
    other_request.scope = SourceDbImportScope::Selected(202);
    let other = Box::pin(snapshot(&fixture, &other_request)).await.vehicle_id;
    assert_ne!(other, fixture.vehicle);
    let other_view = view_read_model(&fixture.store, other);
    let other_lineage = fixture.store.lineage_manifest_for_vehicle(other).unwrap().unwrap();
    let original_view = view_read_model(&fixture.store, fixture.vehicle);
    let original_lineage = fixture.store.lineage_manifest_for_vehicle(fixture.vehicle).unwrap().unwrap();
    let original_checkpoint = fixture.store.history_refresh_checkpoint(fixture.vehicle).unwrap();

    let (fresh_root, fresh, fresh_vehicle) =
        Box::pin(import_view_store(&fixture.source, &fixture.password, &fixture.cursor_key, &fixture.request)).await;
    let full_count = fresh.lineage_manifest_for_vehicle(fresh_vehicle).unwrap().unwrap()
        .base.packs.iter().map(|pack| pack.row_count).sum::<u64>();
    assert!(full_count > 1, "the fixture has more than the corrected row");
    assert_eq!(view_read_model(&fresh, fresh_vehicle), original_view);
    let same = Box::pin(snapshot(&fixture, &fixture.request)).await;
    assert!(same.skipped, "unchanged snapshot: {same:?}");
    assert_eq!(same.projected_rows, full_count, "the full capture is counted");
    assert_eq!(fixture.store.lineage_manifest_for_vehicle(fixture.vehicle).unwrap().unwrap(), original_lineage);
    assert_eq!(fixture.store.history_refresh_checkpoint(fixture.vehicle).unwrap(), original_checkpoint);
    assert_eq!(view_read_model(&fixture.store, fixture.vehicle), original_view);
    drop(fresh);
    drop(fresh_root);

    fixture.change("correct one drive", "UPDATE public.drives SET distance = 14.5 WHERE id = 1101 AND car_id = 101").await;
    let correction = Box::pin(snapshot(&fixture, &fixture.request)).await;
    assert!(!correction.skipped, "correction: {correction:?}");
    assert_eq!(correction.projected_rows, 1, "only the corrected drive is published");
    let corrected_lineage = fixture.store.lineage_manifest_for_vehicle(fixture.vehicle).unwrap().unwrap();
    assert_eq!(corrected_lineage.base, original_lineage.base, "the original base remains");
    assert_eq!(corrected_lineage.deltas.len(), original_lineage.deltas.len() + 1);
    assert_eq!(corrected_lineage.deltas.last().unwrap().pack.row_count, 1);
    let corrected = Box::pin(fixture.assert_equals_fresh_import("full snapshot correction")).await;
    assert_ne!(corrected["drives"], original_view["drives"]);
    let checkpoint = fixture.store.history_refresh_checkpoint(fixture.vehicle).unwrap();

    fixture.store = HubStore::initialize(fixture._root.path().join("hub")).expect("reopen after correction");
    assert_eq!(fixture.store.lineage_manifest_for_vehicle(fixture.vehicle).unwrap().unwrap(), corrected_lineage);
    assert_eq!(fixture.store.history_refresh_checkpoint(fixture.vehicle).unwrap(), checkpoint);
    assert_eq!(view_read_model(&fixture.store, fixture.vehicle), corrected);
    let duplicate = Box::pin(snapshot(&fixture, &fixture.request)).await;
    assert!(duplicate.skipped, "duplicate snapshot: {duplicate:?}");
    assert_eq!(duplicate.projected_rows, full_count, "the duplicate counts its full capture");
    assert_eq!(fixture.store.lineage_manifest_for_vehicle(fixture.vehicle).unwrap().unwrap(), corrected_lineage);
    assert_eq!(fixture.store.history_refresh_checkpoint(fixture.vehicle).unwrap(), checkpoint);
    assert_eq!(view_read_model(&fixture.store, fixture.vehicle), corrected);
    assert_eq!(fixture.store.lineage_manifest_for_vehicle(other).unwrap().unwrap(), other_lineage);
    assert_eq!(view_read_model(&fixture.store, other), other_view);
}

/// A short history uses the ordinary bounded capture, including when a
/// checkpoint-only setting changes without changing the transport history.
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture"]
async fn bounded_refresh_corrects_short_history_and_counts_the_full_settings_capture() {
    async fn refresh(fixture: &ViewFixture, stop: tokio_util::sync::CancellationToken) -> Result<SourceDbImportReport, SourceDbImportError> {
        refresh_selected_history(
            &fixture.store, &fixture.source, &fixture.password, &fixture.cursor_key, &fixture.request,
            fixture.vehicle, view_refresh_limits(), stop,
        ).await
    }
    let mut fixture = Box::pin(view_fixture("bounded-short-correction")).await;
    let (binding, basis) = fixture.store.history_refresh_basis(fixture.vehicle).unwrap().expect("initial basis");
    assert!(!fixture.store.import_seam_present(fixture.vehicle).unwrap());
    assert!(!use_history_view(&fixture.store, &binding, &basis, view_refresh_limits().maximum_rows).unwrap());
    let before = view_read_model(&fixture.store, fixture.vehicle);
    assert_eq!(view_ids(&before, "drives"), [1101]);
    assert_eq!(view_ids(&before, "charges"), [1201]);

    fixture.change("correct the earlier drive", "UPDATE public.drives SET distance = 14.5 WHERE id = 1101 AND car_id = 101").await;
    let correction = Box::pin(refresh(&fixture, tokio_util::sync::CancellationToken::new())).await.expect("correction");
    assert!(!correction.skipped, "{correction:?}");
    assert_eq!(correction.projected_rows, 1, "the successor carries the corrected drive: {correction:?}");
    let corrected = Box::pin(fixture.assert_equals_fresh_import("corrected drive")).await;
    assert_ne!(corrected["drives"], before["drives"]);
    assert_eq!(corrected["charges"], before["charges"]);
    let committed = fixture.store.history_refresh_checkpoint(fixture.vehicle).unwrap().expect("committed correction");
    assert_eq!(fixture.store.history_refresh_basis(fixture.vehicle).unwrap().expect("basis"), committed);

    fixture.store = HubStore::initialize(fixture._root.path().join("hub")).expect("reopen after correction");
    assert_eq!(view_read_model(&fixture.store, fixture.vehicle), corrected);
    let replay = Box::pin(refresh(&fixture, tokio_util::sync::CancellationToken::new())).await.expect("correction replay");
    assert!(replay.skipped && replay.projected_rows == 0, "{replay:?}");

    fixture.change("change only the checkpoint setting", "UPDATE public.car_settings SET usable_kwh_new = 73.51 WHERE id = 101").await;
    let stop = tokio_util::sync::CancellationToken::new();
    stop.cancel();
    let interrupted = Box::pin(refresh(&fixture, stop)).await;
    assert!(matches!(interrupted, Err(SourceDbImportError::HistoryRefreshInterrupted)), "{interrupted:?}");
    assert_eq!(view_read_model(&fixture.store, fixture.vehicle), corrected);
    assert_eq!(fixture.store.history_refresh_checkpoint(fixture.vehicle).unwrap().expect("last commit"), committed);

    let settings = Box::pin(refresh(&fixture, tokio_util::sync::CancellationToken::new())).await.expect("settings retry");
    let root = crate::private_tempdir().expect("fresh data root");
    let fresh = HubStore::initialize(root.path().join("hub")).expect("fresh store");
    let full = Box::pin(import_selected_history_snapshot_from_postgres_with_schema_22_and_progress(
        &fresh, &fixture.source, &fixture.password, &fixture.cursor_key, &fixture.request,
        view_import_limits(), Default::default(),
    )).await.expect("fresh full import");
    assert!(settings.skipped, "the transport history is unchanged: {settings:?}");
    assert!(full.import.projected_rows > correction.projected_rows, "the full capture includes unchanged history");
    assert_eq!(settings.projected_rows, full.import.projected_rows, "the retry counts the full capture: {settings:?}");
    assert_eq!(view_read_model(&fixture.store, fixture.vehicle), view_read_model(&fresh, full.import.vehicle_id));
    let settings_commit = fixture.store.history_refresh_checkpoint(fixture.vehicle).unwrap().expect("settings committed");
    assert_ne!(settings_commit, committed);
    assert_eq!(fixture.store.history_refresh_basis(fixture.vehicle).unwrap().expect("settings basis"), settings_commit);

    fixture.store = HubStore::initialize(fixture._root.path().join("hub")).expect("reopen after settings");
    assert_eq!(fixture.store.history_refresh_checkpoint(fixture.vehicle).unwrap().expect("reopened checkpoint"), settings_commit);
    assert_eq!(view_read_model(&fixture.store, fixture.vehicle), view_read_model(&fresh, full.import.vehicle_id));
    let replay = Box::pin(refresh(&fixture, tokio_util::sync::CancellationToken::new())).await.expect("settings replay");
    assert!(replay.skipped && replay.projected_rows == 0, "{replay:?}");
}

/// A full repeat after a Hub drive keeps both histories through an aborted
/// commit, a retry, a duplicate and a restart.
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture"]
async fn full_repeat_after_hub_collection_preserves_history_and_survives_restart() {
    use crate::durability_fault::{DurabilityFaultPoint, inject};

    let mut fixture = Box::pin(view_fixture("full-repeat-after-collection")).await;
    let vehicle = fixture.vehicle;
    let hub_id = crate::db::hub_ids::HUB_ID_BASE + 1;
    let mut drive = view_read_model(&fixture.store, vehicle)["drives"][0].clone();
    drive["id"] = hub_id.into();
    drive["start_date_ms"] = 1_800_000_600_000_i64.into();
    drive["end_date_ms"] = 1_800_001_200_000_i64.into();
    let json = serde_json::to_string(&drive).unwrap();
    let mut connection = fixture.store.open().unwrap();
    let transaction = connection.transaction().unwrap();
    transaction.execute(
        "INSERT INTO collection_coverage(seq, grant_digest, opened_at_ms, closed_at_ms, gaps_json, sealed)
         VALUES (1, 'fixture-grant', 1800000000000, 1800003600000, '[]', 'handback')", [],
    ).unwrap();
    transaction.execute(
        "INSERT INTO materialised_drives(vehicle_id, drive_id, car_id, drive_json) VALUES (?1, ?2, 101, ?3)",
        rusqlite::params![vehicle.to_string(), hub_id, json],
    ).unwrap();
    let revision: i64 = transaction.query_row(
        "INSERT INTO sync_mutation_sequences(vehicle_id, next_revision) VALUES (?1, 2)
         ON CONFLICT(vehicle_id) DO UPDATE SET next_revision = next_revision + 1 RETURNING next_revision - 1",
        [vehicle.to_string()], |row| row.get(0),
    ).unwrap();
    transaction.execute(
        "INSERT INTO sync_mutations(vehicle_id, revision, entity, entity_id, car_id, operation, payload_json, published, claimed_until_ms)
         VALUES (?1, ?2, 'drive', ?3, 101, 'upsert', ?4, 0, 0)",
        rusqlite::params![vehicle.to_string(), revision, hub_id, json],
    ).unwrap();
    transaction.commit().unwrap();
    drop(connection);
    {
        let gate = fixture.store.try_acquire_publication_gate().expect("publication gate");
        publish_sync_mutations_ahead_of_packs(&fixture.store, &gate, &fixture.cursor_key, vehicle)
            .expect("publish the Hub drive");
    }
    assert!(fixture.store.import_seam_present(vehicle).unwrap());
    let live: i64 = fixture.store.open().unwrap().query_row(
        "SELECT count(*) FROM sync_live_delta_spans WHERE vehicle_id = ?1", [vehicle.to_string()], |row| row.get(0),
    ).unwrap();
    assert!(live > 0, "the Hub drive has a live delta span");
    let before = view_read_model(&fixture.store, vehicle);
    let old_head = fixture.store.lineage_manifest_for_vehicle(vehicle).unwrap();
    fixture.change("correct the source drive", "UPDATE public.drives SET distance = 14.5 WHERE id = 1101 AND car_id = 101").await;

    let fault = inject(DurabilityFaultPoint::CatalogueBeforeCommit);
    let interrupted = Box::pin(import_selected_history_snapshot_from_postgres_with_schema_22_and_progress(
        &fixture.store, &fixture.source, &fixture.password, &fixture.cursor_key, &fixture.request,
        view_import_limits(), Default::default(),
    )).await;
    drop(fault);
    assert!(interrupted.is_err(), "the injected commit fault interrupts the repeat");
    assert_eq!(view_read_model(&fixture.store, vehicle), before);
    assert_eq!(fixture.store.lineage_manifest_for_vehicle(vehicle).unwrap(), old_head);
    fixture.store = HubStore::initialize(fixture._root.path().join("hub")).expect("restart after interruption");
    assert_eq!(view_read_model(&fixture.store, vehicle), before);

    let imported = Box::pin(import_selected_history_snapshot_from_postgres_with_schema_22_and_progress(
        &fixture.store, &fixture.source, &fixture.password, &fixture.cursor_key, &fixture.request,
        view_import_limits(), Default::default(),
    )).await.expect("retry full import");
    assert!(!imported.import.skipped, "the corrected drive is published");
    let after = view_read_model(&fixture.store, vehicle);
    assert!(after["drives"].as_array().unwrap().contains(&drive), "the Hub drive survives");
    assert_ne!(after["drives"], before["drives"]);
    let (_root, fresh, fresh_vehicle) = Box::pin(import_view_store(
        &fixture.source, &fixture.password, &fixture.cursor_key, &fixture.request,
    )).await;
    let expected = view_read_model(&fresh, fresh_vehicle);
    for kind in ["charges", "charge_samples", "positions"] {
        assert_eq!(after[kind], expected[kind], "full {kind} data");
    }
    for source_drive in expected["drives"].as_array().unwrap() {
        assert!(after["drives"].as_array().unwrap().contains(source_drive), "source drive survives");
    }
    let head = fixture.store.lineage_manifest_for_vehicle(vehicle).unwrap();
    fixture.store = HubStore::initialize(fixture._root.path().join("hub")).expect("restart after import");
    let duplicate = Box::pin(import_selected_history_snapshot_from_postgres_with_schema_22_and_progress(
        &fixture.store, &fixture.source, &fixture.password, &fixture.cursor_key, &fixture.request,
        view_import_limits(), Default::default(),
    )).await.expect("duplicate full import");
    assert!(duplicate.import.skipped, "duplicate report: {:?}", duplicate.import);
    assert_eq!(view_read_model(&fixture.store, vehicle), after);
    assert_eq!(fixture.store.lineage_manifest_for_vehicle(vehicle).unwrap(), head);
    let duplicate_again = Box::pin(import_selected_history_snapshot_from_postgres_with_schema_22_and_progress(
        &fixture.store, &fixture.source, &fixture.password, &fixture.cursor_key, &fixture.request,
        view_import_limits(), Default::default(),
    )).await.expect("second duplicate full import");
    assert_eq!(duplicate_again.import, duplicate.import, "duplicate reports stay unchanged");
    assert_eq!(view_read_model(&fixture.store, vehicle), after);
    assert_eq!(fixture.store.lineage_manifest_for_vehicle(vehicle).unwrap(), head);
}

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
#[ignore = "needs the disposable two-car PostgreSQL fixture with the sparse scale history"]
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
        HistoryRefreshScope::Full, &mut HistoryRefreshNotes::default(), &mut None,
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

#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture"]
async fn direct_import_pages_standalone_history_separately_from_the_active_drive() {
    let fixture = view_fixture("large-standalone-positions").await;
    fixture.change("detached history", "INSERT INTO public.positions(id, car_id, drive_id, date, latitude, longitude, odometer)
SELECT 1000000+n,101,NULL,'2024-01-01'::timestamp+n*interval '4 minutes',-38.1-n*0.0000002,-15.1,1.0+n*0.0001 FROM generate_series(1,100001) a(n);
INSERT INTO public.positions(id, car_id, drive_id, date, latitude, longitude, odometer)
SELECT 2000000+n,202,NULL,'2024-01-01'::timestamp+n*interval '4 minutes',-39.1,-16.1,2.0+n*0.0001 FROM generate_series(1,509) a(n);").await;
    let (root, store, vehicle) = import_view_store(
        &fixture.source,
        &fixture.password,
        &fixture.cursor_key,
        &fixture.request,
    )
    .await;
    let db = rusqlite::Connection::open_with_flags(
        store.database_path(),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .unwrap();
    let summary: (i64, i64, i64, i64) = db
        .query_row(
            "SELECT COUNT(*), MIN(position_id), MAX(position_id), COUNT(DISTINCT position_id)
           FROM materialised_positions WHERE drive_id IS NULL AND vehicle_id=?1",
            [vehicle.to_string()],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .unwrap();
    assert_eq!(summary, (100_001, 1_000_001, 1_100_001, 100_001));
    let other: i64 = db
        .query_row(
            "SELECT COUNT(*) FROM materialised_positions WHERE car_id<>101 OR position_id>2000000",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(other, 0);
    let held: i64 = db
        .query_row(
            "SELECT COUNT(*) FROM lifecycle_open_rows
             WHERE domain='position' AND parent_source_row_id=1102",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(held, 1);
    let parked: i64 = db
        .query_row(
            "SELECT COUNT(*) FROM lifecycle_open_rows WHERE domain='standalone_position'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(parked, 1);
    drop(db);
    drop(store);
    let reopened = HubStore::initialize(root.path().join("hub")).unwrap();
    reopened.readiness_check().unwrap();
    let again = rusqlite::Connection::open_with_flags(
        reopened.database_path(),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .unwrap();
    let count: i64 = again
        .query_row(
            "SELECT COUNT(*) FROM materialised_positions WHERE drive_id IS NULL",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(count, 100_001);
}

#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture"]
async fn direct_import_standalone_cutover_compares_values_and_enforces_budgets() {
    use crate::source_db_reader::SourceDbReaderError;
    use crate::source_db_stage::SourceDbStageError;
    let fixture = view_fixture("paged-standalone-cutover").await;
    fixture
        .change(
            "paged history",
            "INSERT INTO public.positions (id, car_id, drive_id, date, latitude, longitude)
        SELECT 1000000+n,101,NULL,'2025-01-01'::timestamp+n*interval '1 minute',-38.1,-15.1
        FROM generate_series(1,10001) AS sample(n)",
        )
        .await;
    // The highest ID need not be the most recent observation. Preserve
    // the time anchor used to seed last_observed_at_ms on handover.
    fixture
        .change(
            "newest by time",
            "UPDATE public.positions SET date='2026-12-02 09:00'
        WHERE id=1000973 AND car_id=101",
        )
        .await;
    let dir = fixture.store.imports_dir();
    let limits = SourceDbReadLimits {
        page_size: 513,
        ..view_import_limits()
    };
    let first = read_import_session(&fixture.source, &fixture.password, 101, limits, Some(&dir))
        .await
        .unwrap();
    assert_eq!(first.session.standalone_positions.len(), 1);
    assert_eq!(first.session.standalone_positions[0].id, 1_000_973);
    assert_eq!(first.session.drive_positions.len(), 1);
    let stage = first.standalone.as_ref().unwrap().stage();
    assert_eq!(stage.stats().unwrap().row_count, 10001);
    let digest =
        standalone_cutover_digest(&first.standalone, CaptureCutoverPolicy::RequireSettled).unwrap();
    assert!(digest.is_some());
    let observe = || {
        observe_import_cutover(
            &fixture.store,
            &fixture.source,
            &fixture.password,
            101,
            limits,
            digest,
        )
    };
    assert_eq!(observe().await.unwrap(), first.session);
    fixture
        .change(
            "edit old value without moving any watermark",
            "UPDATE public.positions SET latitude=-39.0 WHERE car_id=101 AND id=1004097",
        )
        .await;
    let edited = read_import_session(&fixture.source, &fixture.password, 101, limits, Some(&dir))
        .await
        .unwrap();
    assert_eq!(first.session, edited.session);
    assert!(matches!(
        settle_captured_session(
            first.session.clone(),
            CaptureCutoverPolicy::RequireSettled,
            observe
        )
        .await,
        Err(SourceDbImportError::CutoverUnsettled)
    ));
    assert!(matches!(
        require_same_standalone_history(digest, None),
        Err(SourceDbImportError::CutoverUnsettled)
    ));
    drop(edited);
    drop(first);
    let before = std::fs::read_dir(dir.join(".staging")).unwrap().count();
    assert!(matches!(
        read_import_session(
            &fixture.source,
            &fixture.password,
            101,
            SourceDbReadLimits {
                maximum_rows: 7000,
                ..limits
            },
            Some(&dir)
        )
        .await,
        Err(SourceDbReaderError::MaximumRowsExceeded { maximum: 7000 })
    ));
    let small = read_import_session(
        &fixture.source,
        &fixture.password,
        101,
        SourceDbReadLimits {
            maximum_stage_bytes: 256 * 1024,
            ..limits
        },
        Some(&dir),
    )
    .await;
    assert!(
        matches!(
            small,
            Err(SourceDbReaderError::Stage(
                SourceDbStageError::PayloadByteLimitExceeded { .. }
                    | SourceDbStageError::DatabaseByteLimitExceeded { .. }
            ))
        ),
        "unexpected small stage result {:?}",
        small.err()
    );
    assert_eq!(
        std::fs::read_dir(dir.join(".staging")).unwrap().count(),
        before
    );
    fixture
        .change(
            "active drive still has a hard bound",
            "INSERT INTO public.positions (id, car_id, drive_id, date, latitude, longitude)
        SELECT 2000000+n,101,1102,'2026-12-01 12:10'::timestamp+n*interval '1 second',-38.1,-15.1
        FROM generate_series(1,100000) AS sample(n)",
        )
        .await;
    assert!(matches!(
        read_import_session(&fixture.source, &fixture.password, 101, limits, Some(&dir)).await,
        Err(SourceDbReaderError::MaterializedOpenPositionLimitExceeded { maximum: 100000 })
    ));
}

#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture"]
async fn direct_import_invalid_first_identity_does_not_pin_the_source() {
    let fixture = view_fixture("identity-precondition").await;
    let root = crate::private_tempdir().unwrap();
    let store = HubStore::initialize(root.path()).unwrap();
    let before = identity_registry_image(&store);
    let run = async |key: &str| {
        let request = view_request(key);
        assert!(!request.new_import_source);
        import_selected_history_snapshot_from_postgres_with_schema_22_and_progress(
            &store,
            &fixture.source,
            &fixture.password,
            &fixture.cursor_key,
            &request,
            view_import_limits(),
            Default::default(),
        )
        .await
    };
    fixture
        .change(
            "invalid first display name",
            "UPDATE public.cars SET name=repeat('x',257) WHERE id=101",
        )
        .await;
    let rejected = run("mistyped-key").await;
    assert!(
        matches!(
            rejected,
            Err(SourceDbImportError::Store(StoreError::IdentityTooLong {
                field: "vehicle display name",
                ..
            }))
        ),
        "unexpected first import result: {:?}",
        rejected.err()
    );
    assert_eq!(identity_registry_image(&store), before);
    fixture
        .change(
            "restore supported name",
            "UPDATE public.cars SET name='corrected' WHERE id=101",
        )
        .await;
    run("corrected-key")
        .await
        .expect("retry without allowing another source");
    let after = identity_registry_image(&store);
    assert_ne!(after, before);
    assert!(run("mistyped-key").await.is_err());
    assert_eq!(identity_registry_image(&store), after);
}

#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture"]
async fn physical_capture_keeps_every_state_across_page_ends() {
    let fixture = view_fixture("state-page-ends").await;
    let limits = SourceDbReadLimits {
        page_size: 3,
        ..view_import_limits()
    };
    // Car 202's IDs lie before, between and after those of car 101.
    for (label, sql, expected) in [
        (
            "one page",
            "INSERT INTO public.states (id, car_id, state, start_date, end_date) VALUES
                (1500, 202, 'online', '2026-12-01 01:00', '2026-12-01 02:00'),
                (1501, 101, 'online', '2026-12-01 01:00', '2026-12-01 02:00'),
                (1502, 202, 'asleep', '2026-12-01 02:00', '2026-12-01 03:00'),
                (1503, 101, 'asleep', '2026-12-01 02:00', '2026-12-01 03:00')",
            vec![1501, 1503],
        ),
        (
            "two full pages",
            "INSERT INTO public.states (id, car_id, state, start_date, end_date) VALUES
                (1504, 202, 'online', '2026-12-01 03:00', '2026-12-01 04:00'),
                (1505, 101, 'online', '2026-12-01 03:00', '2026-12-01 04:00'),
                (1506, 202, 'asleep', '2026-12-01 04:00', '2026-12-01 05:00'),
                (1507, 101, 'asleep', '2026-12-01 04:00', '2026-12-01 05:00'),
                (1508, 202, 'online', '2026-12-01 05:00', '2026-12-01 06:00'),
                (1509, 101, 'online', '2026-12-01 05:00', '2026-12-01 06:00'),
                (1510, 202, 'asleep', '2026-12-01 06:00', '2026-12-01 07:00'),
                (1511, 101, 'asleep', '2026-12-01 06:00', '2026-12-01 07:00')",
            vec![1501, 1503, 1505, 1507, 1509, 1511],
        ),
        (
            "short final page",
            "INSERT INTO public.states (id, car_id, state, start_date, end_date) VALUES
                (1512, 202, 'offline', '2026-12-01 13:00', '2026-12-01 13:00'),
                (1513, 101, 'offline', '2026-12-01 13:00', '2026-12-01 13:00'),
                (1514, 202, 'online', '2026-12-01 14:00', NULL)",
            vec![1501, 1503, 1505, 1507, 1509, 1511, 1513],
        ),
    ] {
        fixture.change(label, sql).await;
        let stage = crate::source_db_reader::capture_physical_v3_to_stage(
            &fixture.source,
            &fixture.password,
            101,
            limits,
            &fixture.store.imports_dir(),
        )
        .await
        .unwrap_or_else(|error| panic!("{label}: {error}"));
        let states = stage
            .page::<crate::source_db_projection::SourceDbStatePhysicalV2_2>(SourceDbStageTable::States, 0, 100)
            .unwrap();
        assert_eq!(states.next_after_id, None, "{label}");
        assert_eq!(states.rows.iter().map(|row| row.value.id).collect::<Vec<_>>(), expected, "{label}");
        assert!(states.rows.iter().all(|row| row.value.car_id == 101), "{label}");
        let positions = stage
            .page::<crate::source_db_projection::SourceDbPositionPhysicalV2_2>(SourceDbStageTable::Positions, 0, 100)
            .unwrap();
        assert_eq!(positions.next_after_id, None, "{label}");
        assert_eq!(
            positions.rows.iter().map(|row| (row.value.id, row.value.car_id)).collect::<Vec<_>>(),
            [(1301, 101), (1302, 101), (1303, 101)],
            "{label}"
        );
        if let Some(row) = states.rows.iter().find(|row| row.value.id == 1513) {
            // PostgreSQL microseconds: 9,831 days after 2000-01-01, at 13:00.
            let instant = (9_831 * 86_400 + 13 * 3_600) * 1_000_000_i64;
            assert_eq!(row.value.state, crate::hub_pack::ProjectionStateStatusV2_2::Offline);
            assert_eq!((row.value.start_date_pg_us, row.value.end_date_pg_us), (instant, Some(instant)));
        }
        stage.discard().expect("discard the capture stage");
    }
}

#[test]
fn failing_vehicle_insert_cannot_reserve_the_first_import_key() {
    for staged in [false, true] {
        let temp = crate::private_tempdir().unwrap();
        let store = HubStore::initialize(temp.path().join("hub")).unwrap();
        let before = identity_registry_image(&store);
        let cursor_key = CursorKey::from_bytes([72; 32]);
        let source = history();
        let stage = broken_drive_stage(&source, &temp.path().join("stage"));
        let run = |key: &str| {
            let request = SourceDbImportRequest {
                new_import_source: false,
                source_key: key.to_owned(),
                scope: SourceDbImportScope::Selected(1),
                imported_at_ms: 1_700_000_000_000,
            };
            if staged {
                publish_staged_history(&store, &cursor_key, &request, &stage)
            } else {
                publish_history(&store, &cursor_key, &request, &source)
            }
        };
        let db = store.open().unwrap();
        db.execute_batch(
            "CREATE TRIGGER reject_first_vehicle BEFORE INSERT ON vehicles
 BEGIN SELECT RAISE(ABORT, 'test vehicle write failure'); END;",
        )
        .unwrap();
        let rejected = run("mistyped");
        assert!(
            matches!(
                rejected,
                Err(SourceDbImportError::Store(StoreError::RegisterVehicle(_)))
            ),
            "expected a database refusal, received {rejected:?}"
        );
        assert_eq!(identity_registry_image(&store), before, "staged {staged}");
        db.execute_batch("DROP TRIGGER reject_first_vehicle")
            .unwrap();
        let admitted = run("corrected").unwrap();
        assert_eq!(run("corrected").unwrap().vehicle_id, admitted.vehicle_id);
        assert!(store.check_current_import_source_key("mistyped").is_err());
        store.check_current_import_source_key("corrected").unwrap();
    }
}

/// A full block of 256 old parked positions, with no drive and no drive or
/// charge referring to any of them.
const VIEW_PARKED_BLOCK: &str = "
    INSERT INTO public.positions (id, car_id, drive_id, date, latitude, longitude, odometer)
    SELECT 1024000 + g, 101, NULL, '2024-01-01'::timestamp + g * interval '4 minutes', -38.1, -15.1, 1.0
      FROM generate_series(0, 255) AS g";

/// A correction of a parked position names no drive or charge, so no live step
/// carries it. It must still ask for a new head, though no paired device reads
/// only the physical head, until a full import publishes it.
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture"]
async fn incremental_view_refresh_of_a_corrected_parked_position_needs_a_new_head() {
    use crate::runtime::{
        history_rebuild::{PackCatchUp, pack_catch_up},
        live_overlay::{CatchUp, LiveOverlay, RecorderRoutes},
    };
    const CORRECTED: i64 = 1_024_128;
    async fn carry(fixture: &ViewFixture, overlay: &LiveOverlay, routes: &RecorderRoutes) -> CatchUp {
        overlay
            .catch_up(&fixture.store, &fixture.cursor_key, fixture.vehicle, routes, epoch_ms_now())
            .await
            .expect("catch-up")
    }
    fn head_row(fixture: &ViewFixture) -> [u8; 32] {
        let admission = fixture
            .store
            .pending_physical_v3_control_admission_for_vehicle(fixture.vehicle)
            .expect("admission")
            .expect("a published head");
        let binding = crate::hub_pack::ProjectionBinding {
            installation_id: admission.installation_id,
            account_id: admission.account_id,
            vehicle_id: admission.vehicle_id,
            generation: admission.manifest.generation,
            selected_car_id: admission.selected_car_id,
        };
        crate::sync::physical_live::head_table_rows(&admission.manifest, &binding, fixture.store.packs_dir(), "positions")
            .expect("head positions")
            .iter()
            .find(|row| row.id == CORRECTED)
            .expect("the head holds the parked position")
            .digest()
    }
    let needs_head = |carried: CatchUp| {
        matches!(carried, CatchUp::ServingSessions { .. } | CatchUp::Fold(_))
            && pack_catch_up(carried.overlay_state(), false) != PackCatchUp::LiveOverlay
    };

    let mut fixture = Box::pin(view_fixture("view-parked-correction")).await;
    fixture.change("a block of parked positions", VIEW_PARKED_BLOCK).await;
    let (overlay_dir, overlay, routes, _head) = Box::pin(overlay_on_fresh_head(&fixture)).await;
    let published = head_row(&fixture);

    fixture
        .change("correct one", &format!("UPDATE public.positions SET latitude = -38.2 WHERE id = {CORRECTED}"))
        .await;
    let (_, stats) = Box::pin(fixture.incremental("correction")).await;
    assert_eq!((stats.affected_drives, stats.affected_charging_processes), (0, 0), "{stats:?}");
    assert!(fixture.store.history_refresh_view_is_ahead(fixture.vehicle).unwrap());
    let carried = Box::pin(carry(&fixture, &overlay, &routes)).await;
    assert!(needs_head(carried), "the correction needs a new head: {carried:?}");

    Box::pin(fixture.assert_checkpoint_only("unchanged")).await;
    let carried = Box::pin(carry(&fixture, &overlay, &routes)).await;
    assert!(needs_head(carried), "still needed after an unchanged refresh: {carried:?}");

    drop(overlay);
    fixture.store = HubStore::initialize(fixture._root.path().join("hub")).expect("reopened store");
    let overlay = LiveOverlay::open(overlay_dir.path()).expect("reopened overlay");
    Box::pin(fixture.assert_checkpoint_only("after a restart")).await;
    let carried = Box::pin(carry(&fixture, &overlay, &routes)).await;
    assert!(needs_head(carried), "still needed after a restart: {carried:?}");
    assert_eq!(head_row(&fixture), published, "the old head is served until the rebuild");

    Box::pin(full_import_now(&fixture)).await;
    Box::pin(fixture.assert_equals_fresh_import("after the rebuild")).await;
    assert_ne!(head_row(&fixture), published, "the new head's pack holds the correction");
    assert!(!fixture.store.history_refresh_view_is_ahead(fixture.vehicle).unwrap());
    let carried = Box::pin(carry(&fixture, &overlay, &routes)).await;
    assert!(matches!(carried, CatchUp::Serving { steps: 0, .. }), "the new head ends it: {carried:?}");
}

/// Parked positions follow the recorder through repeated full imports: a
/// correction replaces the row, a deletion removes it, and a position the
/// recorder gives to a drive leaves the standalone store. The published head,
/// which a paired device downloads, then serves it once, in that drive. An
/// import keeps a drive's positions in the head's packs only.
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture"]
async fn repeated_full_import_follows_changed_removed_and_reassigned_parked_positions() {
    const CORRECTED: i64 = 1_024_064;
    const REMOVED: i64 = 1_024_128;
    const MOVED: i64 = 1_024_192;
    const NEWEST: i64 = 1_024_255;
    /// The ID, drive and content digest of each position in the head's packs.
    fn head_positions(store: &HubStore, vehicle: Uuid) -> Vec<(i64, Option<i64>, [u8; 32])> {
        let admission = store
            .pending_physical_v3_control_admission_for_vehicle(vehicle)
            .expect("admission")
            .expect("a published head");
        let binding = crate::hub_pack::ProjectionBinding {
            installation_id: admission.installation_id,
            account_id: admission.account_id,
            vehicle_id: admission.vehicle_id,
            generation: admission.manifest.generation,
            selected_car_id: admission.selected_car_id,
        };
        let mut rows: Vec<_> = crate::sync::physical_live::head_table_rows(&admission.manifest, &binding, store.packs_dir(), "positions")
            .expect("head positions")
            .iter()
            .map(|row| (row.id, row.int("drive_id"), row.digest()))
            .collect();
        rows.sort_unstable();
        rows
    }
    /// How many parked positions the import holds with the open session.
    fn held_parked(store: &HubStore, vehicle: Uuid) -> i64 {
        store
            .open()
            .expect("catalogue")
            .query_row(
                "SELECT COUNT(*) FROM lifecycle_open_rows WHERE vehicle_id = ?1 AND domain = 'standalone_position'",
                rusqlite::params![vehicle.to_string()],
                |row| row.get(0),
            )
            .expect("held parked positions")
    }
    fn held(rows: &[(i64, Option<i64>, [u8; 32])], id: i64) -> Vec<(Option<i64>, [u8; 32])> {
        rows.iter().filter(|row| row.0 == id).map(|row| (row.1, row.2)).collect()
    }
    /// A full import with source pages smaller than the parked block, so it
    /// takes the staged history reader.
    async fn import_staged(fixture: &ViewFixture) {
        let limits = SourceDbReadLimits { page_size: 100, ..view_import_limits() };
        Box::pin(import_selected_history_snapshot_from_postgres_with_schema_22_and_progress(
            &fixture.store, &fixture.source, &fixture.password, &fixture.cursor_key, &fixture.request,
            limits, Default::default(),
        ))
        .await
        .expect("staged full import");
        // A staged capture holds only the newest parked position with the open
        // session; an unstaged one holds them all.
        assert_eq!(held_parked(&fixture.store, fixture.vehicle), 1, "the import staged the parked history");
    }
    /// Two staged imports of the same source: after each, the read model and
    /// every served position equal those of one fresh unstaged import, which
    /// are returned.
    async fn import_twice(
        fixture: &ViewFixture,
        label: &str,
    ) -> (serde_json::Value, Vec<(i64, Option<i64>, [u8; 32])>) {
        let (_root, fresh, vehicle) =
            Box::pin(import_view_store(&fixture.source, &fixture.password, &fixture.cursor_key, &fixture.request)).await;
        assert!(held_parked(&fresh, vehicle) > 1, "{label}: the fresh import is unstaged");
        let model = view_read_model(&fresh, vehicle);
        let head = head_positions(&fresh, vehicle);
        for import in ["first", "repeated"] {
            Box::pin(import_staged(fixture)).await;
            assert_eq!(view_read_model(&fixture.store, fixture.vehicle), model, "{label}: {import} read model");
            assert_eq!(head_positions(&fixture.store, fixture.vehicle), head, "{label}: {import} served positions");
        }
        (model, head)
    }

    let fixture = Box::pin(view_fixture("view-parked-repeated")).await;
    fixture.change("a block of parked positions", VIEW_PARKED_BLOCK).await;
    let (before, head_before) = Box::pin(import_twice(&fixture, "parked block")).await;
    for id in [CORRECTED, REMOVED, MOVED, NEWEST] {
        assert!(view_ids(&before, "positions").contains(&id), "{id} is imported");
        assert_eq!(held(&head_before, id).len(), 1, "{id} is served");
    }

    fixture
        .change("correct one", &format!("UPDATE public.positions SET latitude = -38.2 WHERE id = {CORRECTED}"))
        .await;
    let (corrected, head_corrected) = Box::pin(import_twice(&fixture, "corrected")).await;
    let row = |model: &serde_json::Value| {
        model["positions"].as_array().unwrap().iter().find(|row| row["id"] == CORRECTED).expect("row").clone()
    };
    assert_ne!(row(&corrected), row(&before), "the read model holds the correction");
    assert_ne!(held(&head_corrected, CORRECTED), held(&head_before, CORRECTED), "so does the head");

    // One from the middle of the history, and the latest, which an import
    // also holds with the open session. Nothing refers to either.
    for (label, id) in [("removed", REMOVED), ("removed the latest", NEWEST)] {
        fixture.change(label, &format!("DELETE FROM public.positions WHERE id = {id}")).await;
        let (removed, head) = Box::pin(import_twice(&fixture, label)).await;
        assert!(!view_ids(&removed, "positions").contains(&id), "{label}: gone from the read model");
        assert!(held(&head, id).is_empty(), "{label}: gone from the head");
    }

    let standalone = view_read_model(&fixture.store, fixture.vehicle);
    let parked: Vec<_> = standalone["positions"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| row["id"] == MOVED)
        .map(|row| row["drive_id"].as_i64())
        .collect();
    assert_eq!(parked, [None], "the standalone store holds it before the move");

    fixture
        .change(
            "give one to a drive",
            &format!(
                "UPDATE public.positions SET drive_id = 1101, date = '2026-12-01 10:20:00',
                        latitude = -38.013, longitude = -15.003, odometer = 107.0
                  WHERE id = {MOVED}"
            ),
        )
        .await;
    let (moved, head) = Box::pin(import_twice(&fixture, "reassigned")).await;
    assert!(!view_ids(&moved, "positions").contains(&MOVED), "gone from the standalone store");
    let served: Vec<_> = held(&head, MOVED).iter().map(|row| row.0).collect();
    assert_eq!(served, [Some(1101)], "the head serves it once, in the drive");
}
