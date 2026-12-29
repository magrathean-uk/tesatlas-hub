// SPDX-License-Identifier: AGPL-3.0-only

// H6: an unchanged source refreshes from its checkpoint alone. Every change
// the checkpoint can see (an edited old position, an edited charge sample, a
// changed charging process, an appended drive and charge) takes the full path
// once, commits a new basis, and the next refresh is checkpoint-only again.
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture"]
async fn history_refresh_reads_only_the_checkpoint_while_the_source_is_unchanged() {
    let source = ReadOnlySource::parse(
        &std::env::var("TESATLAS_HUB_W07_TEST_SOURCE").expect("synthetic source URL"),
    )
    .expect("credential-free fixture source")
    .require_history_role();
    assert_eq!(source.user(), Some("fixture_reader"));
    assert_eq!(source.database_name(), "source_fixture");
    let password = SourceDbPassword::from_bytes(b"fixture-password").expect("synthetic password");
    let root = crate::private_tempdir().expect("fixture data root");
    let store = HubStore::initialize(root.path().join("hub")).expect("fresh store");
    let cursor_key = CursorKey::from_bytes([134; 32]);
    let request = SourceDbImportRequest {
        new_import_source: false,
        source_key: "refresh-basis".into(),
        scope: SourceDbImportScope::Selected(101),
        imported_at_ms: 1_800_000_000_000,
    };
    let limits = SourceDbReadLimits {
        maximum_rows: 64,
        maximum_stage_bytes: 16 * 1024 * 1024,
        minimum_free_bytes: 0,
        ..SourceDbReadLimits::default()
    };
    let first = import_selected_history_snapshot_from_postgres_with_schema_22_and_progress(
        &store, &source, &password, &cursor_key, &request, limits, Default::default(),
    )
    .await
    .expect("first selected history");
    let vehicle = first.import.vehicle_id;
    let source_id = first.import.source_id;
    let physical = first.physical_v3.expect("first physical history").admission;
    let binding = ProjectionBinding {
        installation_id: physical.installation_id,
        account_id: physical.account_id,
        vehicle_id: vehicle,
        generation: physical.manifest.generation,
        selected_car_id: physical.selected_car_id,
    };
    let published = |store: &HubStore| {
        (
            store.v2_head(vehicle).expect("legacy lookup").expect("legacy head"),
            store
                .pending_physical_v3_control_admission_for_vehicle(vehicle)
                .expect("physical lookup")
                .expect("served physical head")
                .snapshot_id,
            store
                .source_db_import_projection_state_page(vehicle, source_id, 101, None, 64)
                .expect("published state")
                .rows,
            store
                .history_position_checkpoint(&binding)
                .expect("checkpoint lookup")
                .expect("committed checkpoint"),
        )
    };
    let refresh = || {
        refresh_selected_history(
            &store, &source, &password, &cursor_key, &request, vehicle, limits,
            tokio_util::sync::CancellationToken::new(),
        )
    };
    let assert_checkpoint_only = |report: SourceDbImportReport, label: &str| {
        assert!(report.skipped, "{label}: nothing published");
        assert_eq!(report.projected_rows, 0, "{label}: nothing projected");
        assert_eq!(report.projection, ProjectionReport::default(), "{label}: no capture");
    };
    let mut current = published(&store);
    assert!(current.3.has_refresh_basis(), "a history import commits its refresh basis");
    assert_checkpoint_only(refresh().await.expect("unchanged refresh"), "unchanged");
    assert_eq!(published(&store), current);

    let socket = Path::new(
        &std::env::var("TESATLAS_HUB_W07_TEST_SOCKET").expect("fixture owner socket"),
    )
    .to_path_buf();
    let (owner, connection) = tokio_postgres::Config::new()
        .host_path(socket)
        .port(source.port())
        .dbname("source_fixture")
        .user("fixture_owner")
        .connect(tokio_postgres::NoTls)
        .await
        .expect("disposable fixture owner");
    let owner_connection = tokio::spawn(connection);
    for (label, change) in [
        // Same IDs and counts: a count or newest-ID check would miss these.
        ("edited old position", "UPDATE public.positions SET latitude = latitude + 0.000001 WHERE id = 1301"),
        ("edited charge sample", "UPDATE public.charges SET battery_level = 43 WHERE id = 1401"),
        ("changed charging process", "UPDATE public.charging_processes SET charge_energy_added = 6.5 WHERE id = 1201"),
        (
            "appended drive and charge",
            "INSERT INTO public.positions (id, car_id, drive_id, date, latitude, longitude, odometer)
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
                    (1404, 1202, '2026-12-01 13:24:00', 55, 4.5, 0, 220.0);",
        ),
    ] {
        owner
            .batch_execute(&format!("BEGIN; {change}; COMMIT;"))
            .await
            .unwrap_or_else(|error| panic!("{label}: {error}"));
        let report = refresh().await.unwrap_or_else(|error| panic!("{label}: {error}"));
        assert!(!report.skipped, "{label}: the full path publishes the change");
        let after = published(&store);
        assert_ne!(after.0, current.0, "{label}: a new legacy head");
        assert_ne!(after.3, current.3, "{label}: a new committed basis");
        assert!(after.3.has_refresh_basis(), "{label}: the new checkpoint keeps a basis");
        current = after;
        assert_checkpoint_only(refresh().await.expect("refresh after the change"), label);
        assert_eq!(published(&store), current, "{label}: the checkpoint-only refresh changed nothing");
    }
    let selected = |entity| {
        current
            .2
            .iter()
            .filter(|row| row.entity == entity)
            .map(|row| row.id)
            .collect::<Vec<_>>()
    };
    assert_eq!(selected(SourceDbProjectionStateEntity::Drive), [1101, 1102]);
    assert_eq!(selected(SourceDbProjectionStateEntity::Charge), [1201, 1202]);
    drop(owner);
    owner_connection.await.expect("fixture task").expect("fixture owner closed");
}

// I11: a Hub upgrade with no new source data keeps the stored basis. The
// restarted store refreshes from the checkpoint alone, publishes nothing and
// serves the same heads, so a phone has nothing to fetch. A basis stored
// under another projection revision (a deliberate bump) is no comparable
// basis: one full pass commits the current revision, then refreshes
// are checkpoint-only again.
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture"]
async fn an_upgrade_without_new_data_keeps_the_basis_and_a_projection_bump_rebuilds_once() {
    use crate::source_db_reader::{HISTORY_PROJECTION_REVISION, projector_revision_for};

    async fn refresh(
        store: &HubStore,
        source: &ReadOnlySource,
        password: &SourceDbPassword,
        cursor_key: &CursorKey,
        request: &SourceDbImportRequest,
        vehicle: Uuid,
        limits: SourceDbReadLimits,
    ) -> (Result<SourceDbImportReport, SourceDbImportError>, HistoryRefreshNotes) {
        let mut notes = HistoryRefreshNotes::default();
        let report = refresh_selected_history_scoped(
            store, source, password, cursor_key, request, vehicle, limits, HistoryRefreshScope::Full, &mut notes,
            tokio_util::sync::CancellationToken::new(),
        )
        .await;
        (report, notes)
    }
    let source = ReadOnlySource::parse(
        &std::env::var("TESATLAS_HUB_W07_TEST_SOURCE").expect("synthetic source URL"),
    )
    .expect("credential-free fixture source")
    .require_history_role();
    let password = SourceDbPassword::from_bytes(b"fixture-password").expect("synthetic password");
    let root = crate::private_tempdir().expect("fixture data root");
    let data_dir = root.path().join("hub");
    let store = HubStore::initialize(&data_dir).expect("fresh store");
    let cursor_key = CursorKey::from_bytes([135; 32]);
    let request = SourceDbImportRequest {
        new_import_source: false,
        source_key: "i11-upgrade".into(),
        scope: SourceDbImportScope::Selected(101),
        imported_at_ms: 1_800_000_000_000,
    };
    let limits = SourceDbReadLimits {
        maximum_rows: 64,
        maximum_stage_bytes: 16 * 1024 * 1024,
        minimum_free_bytes: 0,
        ..SourceDbReadLimits::default()
    };
    let vehicle = import_selected_history_snapshot_from_postgres_with_schema_22_and_progress(
        &store, &source, &password, &cursor_key, &request, limits, Default::default(),
    )
    .await
    .expect("first selected history")
    .import
    .vehicle_id;
    let published = |store: &HubStore| {
        (
            store.v2_head(vehicle).expect("legacy lookup").expect("legacy head"),
            store
                .pending_physical_v3_control_admission_for_vehicle(vehicle)
                .expect("physical lookup")
                .expect("served physical head")
                .snapshot_id,
            store.history_refresh_basis(vehicle).expect("basis lookup").expect("stored basis").1,
        )
    };
    let before = published(&store);
    assert_eq!(
        before.2.basis_projector(),
        Some(projector_revision_for(HISTORY_PROJECTION_REVISION).as_str())
    );

    // The upgrade: the Hub stops and a new build opens the same data. The
    // build identity is not part of the basis, so nothing differs.
    drop(store);
    let store = HubStore::initialize(&data_dir).expect("the upgraded Hub opens its store");
    assert_eq!(published(&store), before, "the upgrade alone moves nothing");
    let (report, notes) = refresh(&store, &source, &password, &cursor_key, &request, vehicle, limits).await;
    let report = report.expect("history refresh after the upgrade");
    assert!(report.skipped, "nothing published after the upgrade");
    assert_eq!(report.projected_rows, 0, "nothing projected after the upgrade");
    assert!(!notes.basis_changed, "the stored basis is comparable after the upgrade");
    assert_eq!(published(&store), before, "same heads: a phone fetches nothing");

    // A basis stored under an earlier projection revision: one full pass.
    let key = format!("history_position_checkpoint:{vehicle}");
    let raw = rusqlite::Connection::open(store.database_path()).expect("raw catalogue");
    let value: String = raw
        .query_row("SELECT value FROM hub_metadata WHERE key = ?1", [&key], |row| row.get(0))
        .expect("committed checkpoint");
    let mut committed: serde_json::Value = serde_json::from_str(&value).expect("checkpoint JSON");
    let earlier = projector_revision_for(HISTORY_PROJECTION_REVISION - 1);
    committed["checkpoint"]["basis"]["projector"] = serde_json::Value::String(earlier.clone());
    raw.execute("UPDATE hub_metadata SET value = ?1 WHERE key = ?2", [committed.to_string(), key])
        .expect("store the earlier revision");
    drop(raw);
    assert_eq!(published(&store).2.basis_projector(), Some(earlier.as_str()));
    // The bounded refresh may not reuse positions staged under another
    // revision, so it refuses with BasisChanged, which the runtime answers
    // with an immediate rebuild: the full import pipeline.
    let (refused, notes) = refresh(&store, &source, &password, &cursor_key, &request, vehicle, limits).await;
    assert!(notes.basis_changed, "another projection revision is no comparable basis");
    assert!(
        matches!(
            refused,
            Err(SourceDbImportError::Direct(SourceDbDirectError::HistoryCheckpointRequired(HistoryRefreshLimit::BasisChanged)))
        ),
        "{refused:?}"
    );
    rebuild_selected_history_with_routes(
        &store, &source, &password, &cursor_key, &request, limits, Default::default(),
        &tokio_util::sync::CancellationToken::new(),
    )
    .await
    .expect("the rebuild");
    assert!(!store.drive_route_backfill_pending(vehicle).unwrap());
    // A quiet source may not trigger another comparison until the next
    // integrity sweep. The rebuild must restore the route in this turn.
    assert_eq!(store.drive_route_totals(vehicle).unwrap(), (1, 2));
    let page = store
        .public_drive_positions_page(vehicle, 1101, 0, i64::MAX, None, 16)
        .unwrap();
    assert_eq!(
        page.iter().map(|row| row.position.id).collect::<Vec<_>>(),
        [1301, 1302]
    );
    // Neither the source nor the decoder changed, so the rebuild may find the
    // legacy history unchanged (heads are checked with a changed decoder in
    // a_projection_revision_never_publishes_positions_the_earlier_decoder_staged).
    // What proves it ran and committed is the basis: the current revision again.
    let rebuilt = published(&store);
    assert_eq!(rebuilt.2.basis_projector(), before.2.basis_projector(), "the rebuild committed the current revision");
    let (report, notes) = refresh(&store, &source, &password, &cursor_key, &request, vehicle, limits).await;
    let report = report.expect("history refresh at the current revision");
    assert!(report.skipped && !notes.basis_changed, "checkpoint-only again");
    assert_eq!(published(&store), rebuilt);
}

// I11 fix round: a deliberate projection revision must not take its positions
// from the kept archive. The first import runs the earlier decoder; the
// upgraded Hub decodes the same source rows differently (here every odometer
// reads 1 km more) under a new revision, so its stored basis names the earlier
// one. The bounded refresh must refuse rather than reuse the archive, and the
// rebuild must publish the current decoder's odometers in the kept archive and
// a new physical head. The archive the earlier decoder
// staged still matches every raw range digest, so admitting it on those
// digests alone republished the old odometers under the new revision.
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture"]
async fn a_projection_revision_never_publishes_positions_the_earlier_decoder_staged() {
    use crate::source_db_reader::{HISTORY_PROJECTION_REVISION, projector_revision_for};

    struct EarlierDecoder;
    impl Drop for EarlierDecoder {
        fn drop(&mut self) {
            crate::source_db_reader::set_position_odometer_skew_km(0.0);
        }
    }
    let _earlier_decoder = EarlierDecoder;
    let source = ReadOnlySource::parse(
        &std::env::var("TESATLAS_HUB_W07_TEST_SOURCE").expect("synthetic source URL"),
    )
    .expect("credential-free fixture source")
    .require_history_role();
    let password = SourceDbPassword::from_bytes(b"fixture-password").expect("synthetic password");
    let root = crate::private_tempdir().expect("fixture data root");
    let store = HubStore::initialize(root.path().join("hub")).expect("fresh store");
    let cursor_key = CursorKey::from_bytes([136; 32]);
    let request = SourceDbImportRequest {
        new_import_source: false,
        source_key: "i11-decoder".into(),
        scope: SourceDbImportScope::Selected(101),
        imported_at_ms: 1_800_000_000_000,
    };
    let limits = SourceDbReadLimits {
        maximum_rows: 64,
        maximum_stage_bytes: 16 * 1024 * 1024,
        minimum_free_bytes: 0,
        ..SourceDbReadLimits::default()
    };
    let first = import_selected_history_snapshot_from_postgres_with_schema_22_and_progress(
        &store, &source, &password, &cursor_key, &request, limits, Default::default(),
    )
    .await
    .expect("first selected history");
    let vehicle = first.import.vehicle_id;
    let physical = first.physical_v3.expect("first physical history").admission;
    let binding = ProjectionBinding {
        installation_id: physical.installation_id,
        account_id: physical.account_id,
        vehicle_id: vehicle,
        generation: physical.manifest.generation,
        selected_car_id: physical.selected_car_id,
    };
    // The positions the next import may reuse: the kept archive of the
    // published physical head.
    let archived_odometers = |store: &HubStore| {
        let archive = prepare_history_position_reuse(store, &binding, None).expect("a kept position archive");
        let reuse = (archive.open)(archive.checkpoint).expect("the kept archive opens");
        let mut odometers = Vec::new();
        let mut after_id = 0;
        loop {
            let page = reuse
                .stage
                .stage()
                .page::<crate::source_db_projection::SourceDbPositionPhysicalV2_2>(
                    SourceDbStageTable::Positions, after_id, 256,
                )
                .expect("archived positions");
            odometers.extend(page.rows.into_iter().map(|row| (row.source_id, row.value.odometer.map(|bits| bits.0))));
            match page.next_after_id {
                Some(next) => after_id = next,
                None => break odometers,
            }
        }
    };
    let heads = |store: &HubStore| {
        (
            store.v2_head(vehicle).expect("legacy lookup").expect("legacy head"),
            store
                .pending_physical_v3_control_admission_for_vehicle(vehicle)
                .expect("physical lookup")
                .expect("served physical head")
                .snapshot_id,
        )
    };
    let earlier = archived_odometers(&store);
    assert!(earlier.iter().filter(|(_, odometer)| odometer.is_some()).count() > 1, "the fixture positions carry odometers");
    let earlier_heads = heads(&store);

    // The upgrade: a corrected decoder under a new projection revision. The
    // stored basis, which also admits the kept archive, names the earlier one.
    crate::source_db_reader::set_position_odometer_skew_km(1.0);
    let key = format!("history_position_checkpoint:{vehicle}");
    let raw = rusqlite::Connection::open(store.database_path()).expect("raw catalogue");
    let value: String = raw
        .query_row("SELECT value FROM hub_metadata WHERE key = ?1", [&key], |row| row.get(0))
        .expect("committed checkpoint");
    let mut committed: serde_json::Value = serde_json::from_str(&value).expect("checkpoint JSON");
    let current = committed["checkpoint"]["basis"]["projector"].clone();
    assert_eq!(
        current.as_str(),
        Some(projector_revision_for(HISTORY_PROJECTION_REVISION).as_str())
    );
    committed["checkpoint"]["basis"]["projector"] = serde_json::Value::String(
        projector_revision_for(HISTORY_PROJECTION_REVISION - 1),
    );
    raw.execute("UPDATE hub_metadata SET value = ?1 WHERE key = ?2", [committed.to_string(), key])
        .expect("store the earlier revision");
    drop(raw);
    assert!(store.history_position_archive(&binding).expect("archive lookup").is_some(), "the archive is still kept");

    // The bounded refresh may not take the archive, so it refuses with
    // BasisChanged (before the fix it reused the archive and succeeded); the
    // runtime answers with an immediate rebuild, the full import pipeline.
    let mut notes = HistoryRefreshNotes::default();
    let refused = refresh_selected_history_scoped(
        &store, &source, &password, &cursor_key, &request, vehicle, limits, HistoryRefreshScope::Full, &mut notes,
        tokio_util::sync::CancellationToken::new(),
    )
    .await;
    assert!(notes.basis_changed, "another projection revision is no comparable basis");
    assert!(
        matches!(
            refused,
            Err(SourceDbImportError::Direct(SourceDbDirectError::HistoryCheckpointRequired(HistoryRefreshLimit::BasisChanged)))
        ),
        "the refresh may not publish from the archive of the earlier decoder: {refused:?}"
    );
    import_selected_history_snapshot_from_postgres_with_schema_22_and_progress(
        &store, &source, &password, &cursor_key, &request, limits, Default::default(),
    )
    .await
    .expect("the rebuild");
    let expected: Vec<_> = earlier
        .iter()
        .map(|(id, odometer)| (*id, odometer.map(|bits| (f64::from_bits(bits) + 1.0).to_bits())))
        .collect();
    assert_eq!(
        archived_odometers(&store),
        expected,
        "the new revision publishes what the current decoder reads, not what the earlier one staged"
    );
    let rebuilt = heads(&store);
    // The legacy history does not carry this decoder's position odometer, so
    // only the physical head can move here.
    assert_ne!(rebuilt.1, earlier_heads.1, "the changed projection moves the physical head");

    // Checkpoint-only again under the current revision and decoder.
    let mut notes = HistoryRefreshNotes::default();
    let report = refresh_selected_history_scoped(
        &store, &source, &password, &cursor_key, &request, vehicle, limits, HistoryRefreshScope::Full, &mut notes,
        tokio_util::sync::CancellationToken::new(),
    )
    .await
    .expect("history refresh at the current revision");
    assert!(report.skipped && !notes.basis_changed, "checkpoint-only again");
    assert_eq!(heads(&store), rebuilt);
    assert_eq!(archived_odometers(&store), expected);
}

// A Hub upgraded over a basis the previous build stored (no value digests)
// refreshes an unchanged source from the checkpoint alone and records the
// value digests in that one refresh. A restore of the same recorder data
// right after it, before any source change, gives every enum a new OID and is
// still no change: nothing is captured or published and no whole-history pass
// runs.
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture"]
async fn an_upgrade_records_the_value_digests_so_an_identical_restore_refreshes_from_the_checkpoint() {
    let source = ReadOnlySource::parse(
        &std::env::var("TESATLAS_HUB_W07_TEST_SOURCE").expect("synthetic source URL"),
    )
    .expect("credential-free fixture source")
    .require_history_role();
    let password = SourceDbPassword::from_bytes(b"fixture-password").expect("synthetic password");
    let (owner, connection) = tokio_postgres::Config::new()
        .host_path(Path::new(&std::env::var("TESATLAS_HUB_W07_TEST_SOCKET").expect("fixture owner socket")))
        .port(source.port())
        .dbname("source_fixture")
        .user("fixture_owner")
        .connect(tokio_postgres::NoTls)
        .await
        .expect("disposable fixture owner");
    let owner_connection = tokio::spawn(connection);
    // Every enum-typed basis table holds rows of the selected car.
    owner
        .batch_execute(
            "INSERT INTO public.geofences (id, name, latitude, longitude, radius, billing_type, inserted_at, updated_at)
                  VALUES (9001, 'Synthetic depot', 51.500000, -0.100000, 50, 'per_kwh', now(), now());
             INSERT INTO public.states (id, state, start_date, end_date, car_id)
                  VALUES (9001, 'online', '2026-01-01 08:00', '2026-01-01 09:00', 101),
                         (9002, 'asleep', '2026-01-01 09:00', NULL, 101);",
        )
        .await
        .expect("enum-typed fixture rows");
    let root = crate::private_tempdir().expect("fixture data root");
    let store = HubStore::initialize(root.path().join("hub")).expect("fresh store");
    let cursor_key = CursorKey::from_bytes([136; 32]);
    let request = SourceDbImportRequest {
        new_import_source: false,
        source_key: "value-digests".into(),
        scope: SourceDbImportScope::Selected(101),
        imported_at_ms: 1_800_000_000_000,
    };
    let limits = SourceDbReadLimits {
        maximum_rows: 64,
        maximum_stage_bytes: 16 * 1024 * 1024,
        minimum_free_bytes: 0,
        ..SourceDbReadLimits::default()
    };
    let vehicle = import_selected_history_snapshot_from_postgres_with_schema_22_and_progress(
        &store, &source, &password, &cursor_key, &request, limits, Default::default(),
    )
    .await
    .expect("first selected history")
    .import
    .vehicle_id;
    let key = format!("history_position_checkpoint:{vehicle}");
    let raw = || rusqlite::Connection::open(store.database_path()).expect("raw catalogue");
    let committed = || -> serde_json::Value {
        let value: String = raw()
            .query_row("SELECT value FROM hub_metadata WHERE key = ?1", [&key], |row| row.get(0))
            .expect("committed checkpoint");
        serde_json::from_str(&value).expect("checkpoint JSON")
    };
    // The previous build stored the same `tables` and no value digests.
    let mut previous = committed();
    let value_tables = previous["checkpoint"]["basis"]
        .as_object_mut()
        .expect("basis")
        .remove("value_tables")
        .expect("this build stores value digests");
    assert_eq!(value_tables.as_array().map(Vec::len), Some(3));
    raw()
        .execute("UPDATE hub_metadata SET value = ?1 WHERE key = ?2", [previous.to_string(), key.clone()])
        .expect("store the previous build's basis");
    let heads = |store: &HubStore| {
        (
            store.v2_head(vehicle).expect("legacy lookup").expect("legacy head"),
            store
                .pending_physical_v3_control_admission_for_vehicle(vehicle)
                .expect("physical lookup")
                .expect("served physical head")
                .snapshot_id,
        )
    };
    let before = heads(&store);
    let refresh = || async {
        let mut notes = HistoryRefreshNotes::default();
        let report = refresh_selected_history_scoped(
            &store, &source, &password, &cursor_key, &request, vehicle, limits, HistoryRefreshScope::Full,
            &mut notes, tokio_util::sync::CancellationToken::new(),
        )
        .await
        .expect("history refresh");
        (report, notes)
    };
    let checkpoint_only = |(report, notes): (SourceDbImportReport, HistoryRefreshNotes), label: &str| {
        assert!(report.skipped && !notes.basis_changed, "{label}: checkpoint only");
        assert_eq!(report.projected_rows, 0, "{label}: nothing projected");
        assert_eq!(report.projection, ProjectionReport::default(), "{label}: no capture");
    };

    checkpoint_only(refresh().await, "upgrade");
    let recorded = committed();
    assert_eq!(recorded["checkpoint"]["basis"]["value_tables"], value_tables, "the upgrade recorded them");
    assert_eq!(recorded["checkpoint"]["basis"]["tables"], previous["checkpoint"]["basis"]["tables"]);
    assert_eq!(heads(&store), before);

    owner
        .batch_execute(crate::source_db_reader::RECREATE_SOURCE_ENUMS_SQL)
        .await
        .expect("restore the same data with new enum OIDs");
    checkpoint_only(refresh().await, "identical restore");
    assert_eq!(heads(&store), before, "same heads: a phone fetches nothing");
    // The restore's legacy digests are recorded too, for a downgrade.
    let restored = committed();
    assert_eq!(restored["checkpoint"]["basis"]["value_tables"], value_tables);
    assert_ne!(restored["checkpoint"]["basis"]["tables"], previous["checkpoint"]["basis"]["tables"]);
    checkpoint_only(refresh().await, "after the restore");
    assert_eq!(committed(), restored, "recorded once");

    // An enum value edit is still a change.
    owner
        .batch_execute("UPDATE public.geofences SET billing_type = 'per_minute' WHERE id = 9001")
        .await
        .expect("edit the enum value");
    let (report, notes) = refresh().await;
    // The full path re-projects the history (it may then find nothing new to
    // publish, which `skipped` reports).
    assert!(report.projected_rows > 0 && !notes.basis_changed, "the geofence edit takes the full path once");
    drop(owner);
    owner_connection.await.expect("fixture task").expect("fixture owner closed");
}

#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture"]
async fn full_history_repeat_at_the_fold_trigger_keeps_the_base_until_a_real_edit() {
    let source = ReadOnlySource::parse(
        &std::env::var("TESATLAS_HUB_W07_TEST_SOURCE").expect("synthetic source URL"),
    )
    .unwrap()
    .require_history_role();
    assert_eq!(source.database_name(), "source_fixture");
    assert_eq!(source.user(), Some("fixture_reader"));
    let password = SourceDbPassword::from_bytes(b"fixture-password").unwrap();
    let root = crate::private_tempdir().unwrap();
    let store = HubStore::initialize(root.path().join("hub")).unwrap();
    let cursor_key = CursorKey::from_bytes([153; 32]);
    let request = SourceDbImportRequest {
        new_import_source: false,
        source_key: "repeat-at-fold-trigger".into(),
        scope: SourceDbImportScope::Selected(101),
        imported_at_ms: 1_800_000_000_000,
    };
    let limits = SourceDbReadLimits {
        maximum_rows: 64,
        maximum_stage_bytes: 16 * 1024 * 1024,
        minimum_free_bytes: 0,
        ..SourceDbReadLimits::default()
    };
    // The background rebuild follows the same rule as a requested snapshot.
    let stop = tokio_util::sync::CancellationToken::new();
    let rebuild = CaptureCutoverPolicy::HistoryRebuild { stop: &stop };
    let capture_as = |policy, ceiling| {
        import_with_fold_ceiling(
            &store,
            &source,
            &password,
            &cursor_key,
            &request,
            limits,
            true,
            Default::default(),
            policy,
            ceiling,
        )
    };
    let capture = |ceiling| capture_as(CaptureCutoverPolicy::HistorySnapshot, ceiling);
    let finish =
        |captured| finish_selected_schema_22_publication(&store, &cursor_key, captured).unwrap();
    let first = finish(capture(512).await.unwrap());
    let vehicle = first.import.vehicle_id;
    let retired = || -> i64 {
        store
            .open()
            .unwrap()
            .query_row(
                "SELECT COUNT(*) FROM sync_retired_lineages WHERE vehicle_id = ?1",
                [vehicle.to_string()],
                |row| row.get(0),
            )
            .unwrap()
    };
    let lineage = || {
        store
            .lineage_manifest_for_vehicle(vehicle)
            .unwrap()
            .unwrap()
    };
    let physical = || {
        store
            .pending_physical_v3_control_admission_for_vehicle(vehicle)
            .unwrap()
            .unwrap()
            .snapshot_id
    };
    // Count attempted installs at content-addressed paths, including files
    // removed before the pass returns. Disposable verification also touches
    // the directory itself, so exclude that directory's own counter.
    let content_dir = store.packs_dir().join("sha256");
    let installs = || {
        let directory = content_dir.canonicalize().unwrap();
        crate::platform::file_attempts::entries_under(&content_dir)
            .into_iter()
            .filter(|(path, _)| path != &directory)
            .map(|(_, count)| count)
            .sum::<usize>()
    };
    let socket = std::env::var("TESATLAS_HUB_W07_TEST_SOCKET").expect("fixture owner socket");
    let (owner, connection) = tokio_postgres::Config::new()
        .host_path(socket)
        .port(source.port())
        .dbname("source_fixture")
        .user("fixture_owner")
        .connect(tokio_postgres::NoTls)
        .await
        .unwrap();
    let owner_connection = tokio::spawn(connection);
    assert_eq!(
        owner
            .execute(
                "UPDATE public.positions SET latitude = latitude + 0.000001 WHERE id = 1301",
                &[],
            )
            .await
            .unwrap(),
        1
    );
    let installs_before_control = installs();
    let edit = finish(capture(512).await.unwrap());
    assert!(!edit.import.skipped);
    assert!(installs() > installs_before_control, "an ordinary changed successor installs packs");
    let before = lineage();
    let physical_before = physical();
    let checkpoint_before = store.history_refresh_checkpoint(vehicle).unwrap();
    let used = store.v2_lineage_pack_count(vehicle).unwrap();
    assert!(used > 1);
    let ceiling = used + 8;
    assert_eq!(lineage_fold_trigger(ceiling), used);
    assert_eq!(retired(), 0);
    let installs_before_same = installs();
    let same_capture = capture(ceiling).await.unwrap();
    assert_eq!(installs(), installs_before_same, "the unchanged probe must not install base packs");
    let same = finish(same_capture);
    assert!(same.import.skipped);
    assert!(same.import.projected_rows > 0);
    assert_eq!(
        retired(),
        0,
        "an unchanged full import must keep its served packs"
    );
    assert_eq!(lineage(), before);
    assert_eq!(physical(), physical_before);
    let installs_before_rebuild = installs();
    let same_rebuild_capture = capture_as(rebuild, ceiling).await.unwrap();
    assert_eq!(installs(), installs_before_rebuild, "the unchanged rebuild probe must not install base packs");
    let same_rebuild = finish(same_rebuild_capture);
    assert!(same_rebuild.import.skipped);
    assert_eq!(same_rebuild.import.projected_rows, same.import.projected_rows);
    assert_eq!(same_rebuild.import.snapshot_id, same.import.snapshot_id);
    assert_eq!(same_rebuild.import.sequence, same.import.sequence);
    assert_eq!(retired(), 0, "an unchanged rebuild must keep its served packs too");
    assert_eq!(lineage(), before);
    assert_eq!(physical(), physical_before);

    // The same pressure on a changed source still makes space. The
    // previous base stays pinned, and an identical retry is a no-op.
    assert_eq!(
        owner
            .execute(
                "UPDATE public.charging_processes SET charge_energy_added = 6.5 WHERE id = 1201",
                &[],
            )
            .await
            .unwrap(),
        1
    );
    // Stop at the retry boundary before the fold or its retry can publish.
    let objects = || {
        std::fs::read_dir(store.packs_dir().join("sha256"))
            .unwrap()
            .map(|entry| {
                let entry = entry.unwrap();
                (entry.file_name(), std::fs::read(entry.path()).unwrap())
            })
            .collect::<std::collections::BTreeMap<_, _>>()
    };
    let original = objects();
    assert!(!original.is_empty());
    let installs_before_probe = installs();
    let probe = Box::pin(import_pass(
        &store,
        &source,
        &password,
        &cursor_key,
        &request,
        limits,
        true,
        Default::default(),
        CaptureCutoverPolicy::HistorySnapshot,
        store.acquire_publication_gate().await.unwrap(),
        ceiling,
        true,
    ))
    .await
    .unwrap();
    assert!(matches!(probe, ImportPass::ChangeAtFoldTrigger));
    assert_eq!(installs(), installs_before_probe, "the changed probe must not install base packs");
    let remaining = objects();
    assert_eq!(remaining.len(), original.len(), "the aborted probe left packs");
    assert!(remaining == original, "a published pack changed before the fold");
    assert_eq!(retired(), 0);
    assert_eq!(lineage(), before);
    assert_eq!(physical(), physical_before);
    assert_eq!(store.history_refresh_checkpoint(vehicle).unwrap(), checkpoint_before);

    let changed = finish(capture_as(rebuild, ceiling).await.unwrap());
    assert!(!changed.import.skipped);
    assert_eq!(retired(), 1);
    let after = lineage();
    assert_ne!(before.base.snapshot_id, after.base.snapshot_id);
    let assert_retired_bytes = |store: &HubStore| {
        for pack in &before.base.packs {
            let path = store.packs_dir().join("sha256").join(format!("{}.sqlite.zst", pack.sha256));
            let name = path.file_name().unwrap();
            assert!(std::fs::read(&path).unwrap() == original[name], "the retired base keeps its original objects");
        }
    };
    assert_retired_bytes(&store);
    let physical_after = physical();
    assert!(finish(capture(ceiling).await.unwrap()).import.skipped);
    assert_eq!(retired(), 1);
    assert_eq!(lineage(), after);
    assert_eq!(physical(), physical_after);
    let reopened = HubStore::open_existing(&root.path().join("hub")).unwrap();
    assert_eq!(reopened.lineage_manifest_for_vehicle(vehicle).unwrap().unwrap(), after);
    assert_eq!(
        reopened.pending_physical_v3_control_admission_for_vehicle(vehicle).unwrap().unwrap().snapshot_id,
        physical_after,
    );
    let retired_after_reopen: i64 = reopened.open().unwrap().query_row(
        "SELECT COUNT(*) FROM sync_retired_lineages WHERE vehicle_id = ?1",
        [vehicle.to_string()],
        |row| row.get(0),
    ).unwrap();
    assert_eq!(retired_after_reopen, 1);
    reopened.quick_check().unwrap();
    let retry = import_with_fold_ceiling(
        &reopened, &source, &password, &cursor_key, &request, limits, true,
        Default::default(), CaptureCutoverPolicy::HistorySnapshot, ceiling,
    ).await.unwrap();
    let retry = finish_selected_schema_22_publication(&reopened, &cursor_key, retry).unwrap();
    assert!(retry.import.skipped);
    assert_eq!(reopened.lineage_manifest_for_vehicle(vehicle).unwrap().unwrap(), after);
    assert_eq!(reopened.pending_physical_v3_control_admission_for_vehicle(vehicle).unwrap().unwrap().snapshot_id, physical_after);
    let retired_after_retry: i64 = reopened.open().unwrap().query_row(
        "SELECT COUNT(*) FROM sync_retired_lineages WHERE vehicle_id = ?1",
        [vehicle.to_string()],
        |row| row.get(0),
    ).unwrap();
    assert_eq!(retired_after_retry, 1);
    assert_retired_bytes(&reopened);
    store.quick_check().unwrap();
    drop(owner);
    owner_connection.await.unwrap().unwrap();
}
