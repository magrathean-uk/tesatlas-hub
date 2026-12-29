// SPDX-License-Identifier: AGPL-3.0-only

#[test]
fn migration_final_snapshot_after_initial_base_is_servable() {
    let data = crate::private_tempdir().expect("Hub data directory");
    let imports = crate::private_tempdir().expect("staging directory");
    let store = HubStore::initialize(data.path()).expect("Hub store");
    let request = SourceDbImportRequest {
        new_import_source: false,
        source_key: "migration-final-snapshot".into(),
        scope: SourceDbImportScope::Selected(1),
        imported_at_ms: 1_700_000_000_000,
    };
    let cursor_key = CursorKey::from_bytes([73; 32]);
    let mut stage = SourceDbStage::create(
        imports.path().join("imports"),
        SourceDbStageLimits {
            max_rows: 16,
            max_stage_bytes: 128 * 1024,
            minimum_free_bytes: 0,
        },
    )
    .expect("create initial migration stage");
    let car = history().cars.remove(0);
    stage
        .insert(SourceDbStageTable::Cars, car.id, &car)
        .expect("stage initial selected car");
    stage.seal().expect("seal initial migration stage");
    let initial = publish_staged_history(&store, &cursor_key, &request, &stage)
        .expect("initial migration base");

    let mut final_stage = SourceDbStage::create(
        imports.path().join("imports"),
        SourceDbStageLimits {
            max_rows: 16,
            max_stage_bytes: 128 * 1024,
            minimum_free_bytes: 0,
        },
    )
    .expect("create final migration stage");
    let mut final_history = history();
    final_history.drives.push(completed_drive(173));
    let final_car = final_history.cars.remove(0);
    final_stage
        .insert(SourceDbStageTable::Cars, final_car.id, &final_car)
        .expect("stage final selected car");
    for drive in final_history.drives {
        final_stage
            .insert(SourceDbStageTable::Drives, drive.id, &drive)
            .expect("stage final drive");
    }
    final_stage.seal().expect("seal final migration stage");
    let mut active_drive = completed_drive(900);
    active_drive.end_date_ms = None;
    let final_session = SourceDbOpenSession {
        car_id: 1,
        drive: Some(active_drive),
        ..SourceDbOpenSession::default()
    };
    let final_report = publish_staged_history_with_session(
        &store,
        &cursor_key,
        &request,
        &final_stage,
        &final_session,
    )
    .expect("changed final migration snapshot");
    assert_eq!(final_report.snapshot_id, initial.snapshot_id);
    assert!(final_report.sequence > initial.sequence);
    let persisted_session = store
        .load_imported_open_session(initial.source_id, initial.vehicle_id)
        .expect("load final imported session")
        .expect("final imported session");
    assert_eq!(
        persisted_session.drive.as_ref().map(|row| row.id),
        Some(900)
    );
    assert_eq!(
        persisted_session
            .drive
            .as_ref()
            .and_then(|row| row.end_date_ms),
        None
    );
    assert!(persisted_session.drive_positions.is_empty());
    assert!(persisted_session.charge_samples.is_empty());

    let lineage = store
        .lineage_manifest_for_vehicle(initial.vehicle_id)
        .expect("servable lineage lookup")
        .expect("servable lineage");
    lineage.validate().expect("Serve-compatible lineage");
    assert_eq!(lineage.deltas.len(), 1);
    let delta = &lineage.deltas[0].pack;
    let delta_path = store
        .pack_for_digest(delta.sha256)
        .expect("servable delta lookup")
        .expect("servable delta pack")
        .path;
    delta
        .verify_reader(
            File::open(delta_path).expect("open servable delta"),
            ProtocolLimits::default(),
        )
        .expect("Serve-compatible delta bytes");
}

#[test]
fn staged_v21_base_hands_off_to_a_direct_successor_capture() {
    let data = crate::private_tempdir().expect("Hub data directory");
    let imports = crate::private_tempdir().expect("staging directory");
    let store = HubStore::initialize(data.path()).expect("Hub store");
    let request = SourceDbImportRequest {
        new_import_source: false,
        source_key: "staged-direct-handoff".into(),
        scope: SourceDbImportScope::Selected(1),
        imported_at_ms: 1_700_000_000_000,
    };
    let cursor_key = CursorKey::from_bytes([72; 32]);
    let mut stage = SourceDbStage::create(
        imports.path().join("imports"),
        SourceDbStageLimits {
            max_rows: 16,
            max_stage_bytes: 128 * 1024,
            minimum_free_bytes: 0,
        },
    )
    .expect("create sealed source stage");
    let car = history().cars.remove(0);
    stage
        .insert(SourceDbStageTable::Cars, car.id, &car)
        .expect("stage selected car");
    stage.seal().expect("seal staged source");
    let base = publish_staged_history(&store, &cursor_key, &request, &stage)
        .expect("publish staged schema-2.1 base");
    let binding = store
        .v2_projection_binding(base.vehicle_id)
        .expect("staged immutable binding");
    let publication_gate = store
        .try_acquire_publication_gate()
        .expect("acquire direct handoff gate");
    let run_id = store
        .begin_import_generation(base.source_id, base.vehicle_id, 1, 1_700_000_060_000)
        .expect("begin direct successor generation");
    let mut capture = direct_projection_state_capture(
        &store,
        &publication_gate,
        run_id,
        base.vehicle_id,
        base.source_id,
        1,
        true,
        direct_state_test_limits(),
    )
    .expect("staged base provides the direct successor's durable prior state");
    assert_eq!(
        capture.mode(),
        crate::import_projection_state::SourceDbProjectionStateCaptureMode::Successor
    );

    let mut changed = history();
    changed.drives.push(completed_drive(78));
    let projected = project_vehicle(&changed, 1).expect("project direct successor source");
    let selected_car = projected.snapshot.cars[0].clone();
    record_projected_direct_state(&mut capture, &projected, 1);
    let state = capture.seal().expect("seal direct successor capture");
    assert_eq!(state.changed_row_count, 1);
    let mut batches = Vec::new();
    direct_delta_rows_from_capture(&mut capture, &binding, &selected_car, 1, |batch| {
        batches.push(batch);
        Ok(())
    })
    .expect("direct successor can emit a sparse typed delta after staged handoff");
    assert_eq!(batches.len(), 1);
    assert_eq!(batches[0].drives, projected.snapshot.drives);

    drop(capture);
    store
        .abort_import_generation(run_id)
        .expect("discard direct handoff test generation");
}

#[test]
fn staged_publication_adapts_before_the_protocol_chunk_ceiling() {
    let data = crate::private_tempdir().unwrap();
    let imports = crate::private_tempdir().unwrap();
    let store = HubStore::initialize(data.path()).unwrap();
    let mut stage = SourceDbStage::create(
        imports.path().join("imports"),
        SourceDbStageLimits {
            max_rows: 2_000,
            max_stage_bytes: 4 * 1024 * 1024,
            minimum_free_bytes: 0,
        },
    )
    .unwrap();
    let car = history().cars.remove(0);
    stage
        .insert(SourceDbStageTable::Cars, car.id, &car)
        .unwrap();
    let base_position = SourceDbPosition {
        id: 20,
        car_id: 1,
        drive_id: None,
        date_ms: 1_700_000_030_000,
        latitude: 51.5,
        longitude: -0.1,
        elevation: None,
        speed: Some(50),
        power: Some(10.0),
        odometer: None,
        ideal_battery_range_km: None,
        est_battery_range_km: None,
        rated_battery_range_km: Some(390.0),
        battery_level: Some(78),
        usable_battery_level: Some(77),
        fan_status: None,
        driver_temp_setting: None,
        passenger_temp_setting: None,
        is_climate_on: Some(false),
        is_rear_defroster_on: None,
        is_front_defroster_on: None,
        outside_temp: Some(18.0),
        inside_temp: Some(20.0),
        battery_heater: None,
        battery_heater_on: None,
        battery_heater_no_power: None,
        tpms_pressure_fl: None,
        tpms_pressure_fr: None,
        tpms_pressure_rl: None,
        tpms_pressure_rr: None,
    };
    for id in 20..=1060 {
        let mut position = base_position.clone();
        position.id = id;
        position.date_ms += id;
        stage
            .insert(SourceDbStageTable::Positions, id, &position)
            .unwrap();
    }
    stage.seal().unwrap();
    let open_session = SourceDbOpenSession {
        car_id: 1,
        ..SourceDbOpenSession::default()
    };

    let report = publish_staged_history_with_limits(
        &store,
        &CursorKey::from_bytes([12; 32]),
        &SourceDbImportRequest {
            new_import_source: false,
            source_key: "home-source".into(),
            scope: SourceDbImportScope::Selected(1),
            imported_at_ms: 1_700_000_000_000,
        },
        &stage,
        &open_session,
        SourceDbFragmentLimits {
            max_rows_per_fragment: 3,
            max_projected_json_bytes: 1024 * 1024,
        },
    )
    .unwrap();
    let manifest = store
        .manifest_for_vehicle(report.vehicle_id)
        .unwrap()
        .expect("published staged manifest");
    assert_eq!(report.projection.projected_positions, 1_041);
    assert!(manifest.chunk_count < 512);
    assert!(manifest.total_rows > 1_000);
}

/// A base the importer cut into many fragments (as the field Hub's 504-pack
/// base was) folds into a fresh base of far fewer packs: repeated rows across
/// fragments are identical and the fold's readback matches, so a full
/// lineage of an importer base is never refused as inexact.
#[test]
fn an_importer_fragmented_base_folds_into_fewer_packs() {
    let data = crate::private_tempdir().unwrap();
    let imports = crate::private_tempdir().unwrap();
    let store = HubStore::initialize(data.path()).unwrap();
    let mut stage = SourceDbStage::create(
        imports.path().join("imports"),
        SourceDbStageLimits {
            max_rows: 2_000,
            max_stage_bytes: 4 * 1024 * 1024,
            minimum_free_bytes: 0,
        },
    )
    .unwrap();
    let source = history();
    for car in &source.cars {
        stage.insert(SourceDbStageTable::Cars, car.id, car).unwrap();
    }
    for drive in (0..40).map(|index| completed_drive(100 + index)) {
        stage.insert(SourceDbStageTable::Drives, drive.id, &drive).unwrap();
    }
    stage.seal().unwrap();
    let cursor_key = CursorKey::from_bytes([12; 32]);
    let report = publish_staged_history_with_limits(
        &store,
        &cursor_key,
        &SourceDbImportRequest {
            new_import_source: false,
            source_key: "fold-source".into(),
            scope: SourceDbImportScope::Selected(1),
            imported_at_ms: 1_700_000_000_000,
        },
        &stage,
        &SourceDbOpenSession {
            car_id: 1,
            ..SourceDbOpenSession::default()
        },
        SourceDbFragmentLimits {
            max_rows_per_fragment: 3,
            max_projected_json_bytes: 1024 * 1024,
        },
    )
    .unwrap();
    let vehicle_id = report.vehicle_id;
    let used = store.v2_lineage_pack_count(vehicle_id).unwrap();
    assert!(used >= 10, "the importer cut the base into many packs: {used}");
    let gate = store.try_acquire_publication_gate().unwrap();
    let folded = fold_full_lineage_before_import(
        &store,
        &gate,
        &cursor_key,
        vehicle_id,
        used + 1,
        crate::db::V2LineageRebaseLimits::default(),
    )
    .unwrap();
    assert_eq!(folded, LineageFoldBeforeImport::Folded { before: used, after: 1 });
    assert_eq!(store.v2_lineage_pack_count(vehicle_id).unwrap(), 1);
    assert!(
        store.source_db_import_projection_state_exists(vehicle_id).unwrap(),
        "the import's projection state stays on the fresh base"
    );
}

#[tokio::test]
#[ignore = "needs the disposable PostgreSQL fixture with the native corpus or set TESATLAS_HUB_TEST_POSTGRES_URL (run with --ignored)"]
async fn native_complete_corpus_publishes_a_durable_manifest_when_configured() {
    let url = std::env::var("TESATLAS_HUB_TEST_POSTGRES_URL")
        .expect("set TESATLAS_HUB_TEST_POSTGRES_URL to run this ignored test");
    let source = ReadOnlySource::parse(&url).expect("credential-free source URL");
    let password = SourceDbPassword::from_bytes(b"fixture-password").expect("fixture password");
    let data = crate::private_tempdir().expect("Hub data directory");
    let store = HubStore::initialize(data.path()).expect("Hub store");
    let report = import_from_postgres(
        &store,
        &source,
        &password,
        &CursorKey::from_bytes([11; 32]),
        &SourceDbImportRequest {
            new_import_source: false,
            source_key: "native-corpus".into(),
            scope: SourceDbImportScope::Selected(1),
            imported_at_ms: 1_767_225_600_000,
        },
        SourceDbReadLimits {
            maximum_rows: 32,
            parallel_copy_lanes: 3,
            ..SourceDbReadLimits::default()
        },
    )
    .await
    .expect("full native publication");

    let projection = &report.projection;
    assert_eq!(projection.completed_drives, 1);
    assert_eq!(projection.projected_positions, 2);
    assert_eq!(projection.held_open_session_positions, 1);
    assert_eq!(projection.detached_positions, 0);
    assert_eq!(projection.skipped_unattached_positions, 0);
    // The thirteenth row is the open drive's position. It stays in the
    // lifecycle until closure instead of appearing in a completed pack.
    let held = |catalogue: &HubStore| {
        let db = catalogue.open().unwrap();
        let mut stmt = db
            .prepare(
                "SELECT p.source_row_id, p.parent_source_row_id, p.row_json
   FROM lifecycle_open_rows p
   JOIN lifecycle_open_rows d ON d.source_id=p.source_id
     AND d.vehicle_id=p.vehicle_id AND d.car_id=p.car_id
     AND d.domain='drive' AND d.source_row_id=p.parent_source_row_id
   WHERE p.domain='position' AND p.vehicle_id=?1 AND p.car_id=1
   ORDER BY p.source_row_id",
            )
            .unwrap();
        let rows = stmt
            .query_map([report.vehicle_id.to_string()], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, String>(2)?,
                ))
            })
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        assert_eq!(rows.len(), 1);
        rows.into_iter().next().unwrap()
    };
    let open = held(&store);
    assert_eq!(report.projected_rows, 12);
    assert_eq!(
        report.projected_rows + projection.held_open_session_positions,
        13
    );
    let manifest = store
        .manifest_for_vehicle(report.vehicle_id)
        .expect("manifest query")
        .expect("published manifest");
    assert_eq!(manifest.snapshot_id, report.snapshot_id);
    assert_eq!(manifest.total_rows, report.projected_rows);
    assert!(!manifest.chunks.is_empty());
    assert_eq!(store.repair().expect("Hub repair check").status, "ok");

    let backup_parent = crate::private_tempdir().expect("backup parent");
    let backup_root = backup_parent.path().join("restored-hub");
    store.backup_to(&backup_root).expect("complete backup");
    let restored = HubStore::initialize(&backup_root).expect("restored Hub store");
    restored.quick_check().expect("restored integrity");
    let restored_manifest = restored
        .manifest_for_vehicle(report.vehicle_id)
        .expect("restored manifest query")
        .expect("restored manifest");
    assert_eq!(restored_manifest, manifest);
    assert_eq!(held(&restored), open);
    let inspection = crate::private_tempdir().unwrap();
    let mut positions = std::collections::BTreeSet::new();
    for (index, chunk) in restored_manifest.chunks.iter().enumerate() {
        let pack = restored
            .pack_for_digest(chunk.sha256)
            .unwrap()
            .expect("restored pack");
        assert!(pack.path.is_file());
        chunk
            .verify_reader(File::open(&pack.path).unwrap(), ProtocolLimits::default())
            .unwrap();
        let path = inspection.path().join(format!("pack-{index}.sqlite"));
        fs::write(
            &path,
            zstd::stream::decode_all(File::open(&pack.path).unwrap()).unwrap(),
        )
        .unwrap();
        let db =
            rusqlite::Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
                .unwrap();
        let mut stmt = db
            .prepare("SELECT id, drive_id, car_id FROM positions")
            .unwrap();
        let mut rows = stmt.query([]).unwrap();
        while let Some(row) = rows.next().unwrap() {
            let id = row.get::<_, i64>(0).unwrap();
            assert_eq!(row.get::<_, i64>(2).unwrap(), 1);
            assert_ne!(id, open.0);
            assert_ne!(row.get::<_, i64>(1).unwrap(), open.1);
            assert!(positions.insert(id));
        }
    }
    assert_eq!(positions.len(), 2);
    assert!(positions.insert(open.0));
    assert_eq!(positions.len(), 3);
}

#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture"]
async fn charge_review_compatibility_import_materialises_samples() {
    let source = ReadOnlySource::parse(
        &std::env::var("TESATLAS_HUB_W07_TEST_SOURCE").expect("synthetic source URL"),
    )
    .expect("fixture source");
    assert_eq!(source.host(), "127.0.0.1");
    assert_eq!(source.user(), Some("fixture_reader"));
    assert_eq!(source.database_name(), "source_fixture");
    let password = SourceDbPassword::from_bytes(b"fixture-password").unwrap();
    let data = crate::private_tempdir().unwrap();
    let store = HubStore::initialize(data.path()).unwrap();
    let report = import_from_postgres(
        &store,
        &source,
        &password,
        &CursorKey::from_bytes([42; 32]),
        &SourceDbImportRequest {
            new_import_source: false,
            source_key: "compatibility-charge-fixture".into(),
            scope: SourceDbImportScope::Selected(101),
            imported_at_ms: 1_800_000_000_000,
        },
        SourceDbReadLimits {
            maximum_rows: 64,
            maximum_stage_bytes: 16 * 1024 * 1024,
            minimum_free_bytes: 0,
            ..SourceDbReadLimits::default()
        },
    )
    .await
    .expect("compatibility import");
    assert!(
        store
            .materialised_charge_for_vehicle(report.vehicle_id, 1201)
            .unwrap()
            .is_some()
    );
    let samples = store
        .charge_samples_page(report.vehicle_id, 1201, 0, i64::MAX, None, 10)
        .unwrap();
    assert_eq!(
        samples.iter().map(|sample| sample.id).collect::<Vec<_>>(),
        [1401, 1402]
    );
}

#[path = "capacity_fallback_tests.rs"]
mod capacity_fallback;

#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture"]
async fn history_two_car_late_close_preserves_both_heads_when_commit_aborts() {
    use crate::durability_fault::{DurabilityFaultPoint, inject};

    let source = ReadOnlySource::parse(
        &std::env::var("TESATLAS_HUB_W07_TEST_SOURCE").expect("synthetic source URL"),
    )
    .expect("credential-free fixture source")
    .require_history_role();
    assert_eq!(source.host(), "127.0.0.1");
    assert_eq!(source.user(), Some("fixture_reader"));
    assert_eq!(source.database_name(), "source_fixture");
    let password = SourceDbPassword::from_bytes(b"fixture-password").expect("synthetic password");
    let root = crate::private_tempdir().expect("fixture data root");
    let data = root.path().join("hub");
    let store = HubStore::initialize(&data).expect("fresh store");
    let cursor_key = CursorKey::from_bytes([133; 32]);
    let request = SourceDbImportRequest {
        new_import_source: false,
        source_key: "two-car-publication-rollback".into(),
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
    let first_physical = first.physical_v3.expect("first physical history").admission;
    let binding = ProjectionBinding {
        installation_id: first_physical.installation_id,
        account_id: first_physical.account_id,
        vehicle_id: vehicle,
        generation: first_physical.manifest.generation,
        selected_car_id: first_physical.selected_car_id,
    };
    let visible = |store: &HubStore| {
        let legacy = store.v2_head(vehicle).expect("legacy lookup").expect("legacy head");
        let schema22 = store.manifest_for_vehicle(vehicle).expect("manifest lookup").expect("manifest");
        assert_eq!(schema22.schema, crate::protocol::HUB_PROJECTION_SCHEMA_V3);
        assert_eq!(store.physical_v3_current_head_served(vehicle).expect("physical availability"), Some(true));
        let physical = store.pending_physical_v3_control_admission_for_vehicle(vehicle)
            .expect("physical lookup").expect("served physical head").snapshot_id;
        let page = store.source_db_import_projection_state_page(vehicle, source_id, 101, None, 64)
            .expect("published state");
        assert!(page.next_after.is_none());
        assert!(page.rows.iter().all(|row| row.car_id == 101));
        let selected = |entity| page.rows.iter()
            .filter(|row| row.entity == entity).map(|row| row.id).collect::<Vec<_>>();
        let freshness = store.history_freshness(Some(&binding), request.imported_at_ms)
            .expect("published history dates");
        (
            (legacy, schema22.snapshot_id, physical),
            selected(SourceDbProjectionStateEntity::Drive),
            selected(SourceDbProjectionStateEntity::Charge),
            store.history_position_checkpoint(&binding)
                .expect("published checkpoint lookup").expect("committed position checkpoint"),
            (freshness.latest_drive_end_ms, freshness.latest_charge_end_ms),
        )
    };
    // The same rows again put back a pack file that the head has lost.
    let head = store.pending_physical_v3_control_admission_for_vehicle(vehicle)
        .expect("physical lookup").expect("served physical head");
    let pack = store.packs_dir().join("sha256")
        .join(format!("{}.sqlite.zst", head.manifest.chunks[0].sha256));
    std::fs::remove_file(&pack).expect("lose a pack of the head");
    let again = import_selected_history_snapshot_from_postgres_with_schema_22_and_progress(
        &store, &source, &password, &cursor_key, &request, limits, Default::default(),
    )
    .await
    .expect("an unchanged history with a lost pack");
    assert!(again.import.skipped);
    assert!(pack.is_file(), "the pack is built again");
    assert_eq!(
        store.pending_physical_v3_control_admission_for_vehicle(vehicle)
            .expect("physical lookup").expect("served physical head"),
        head,
        "clients keep the head they hold"
    );

    let old = visible(&store);
    assert_eq!(old.1, [1101]);
    assert_eq!(old.2, [1201]);
    assert!(old.4.0.is_some() && old.4.1.is_some());

    // This Unix socket only exists inside the throwaway fixture. The Hub
    // continues to use the separate network role for every source read.
    let socket = Path::new(&std::env::var("TESATLAS_HUB_W07_TEST_SOCKET")
        .expect("fixture owner socket"))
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
    owner.batch_execute(
        "BEGIN;
         INSERT INTO public.positions (id, car_id, drive_id, date, latitude, longitude, odometer)
         VALUES (1304, 101, 1102, '2026-12-01 12:22:00', -38.026, -15.004, 128.0);
         UPDATE public.drives SET end_date = '2026-12-01 12:22:00', end_position_id = 1304,
             end_km = 128.0, distance = 8.0, duration_min = 12
         WHERE id = 1102 AND car_id = 101 AND end_date IS NULL;
         INSERT INTO public.charging_processes
             (id, car_id, position_id, start_date, end_date, charge_energy_added, duration_min)
         VALUES (1202, 101, 1304, '2026-12-01 12:24:00', '2026-12-01 13:24:00', 4.5, 60);
         COMMIT;",
    )
    .await
    .expect("finish the synthetic outage drive and charge");
    drop(owner);
    owner_connection.await.expect("fixture task").expect("fixture owner closed");

    let stop = tokio_util::sync::CancellationToken::new();
    let cancelled = stop.child_token();
    cancelled.cancel();
    assert!(matches!(
        refresh_selected_history(&store, &source, &password, &cursor_key, &request, vehicle, limits, cancelled)
            .await,
        Err(SourceDbImportError::HistoryRefreshInterrupted),
    ));
    let tiny_limits = SourceDbReadLimits { maximum_rows: 1, ..limits };
    for (expected, bounds) in [(Uuid::nil(), limits), (vehicle, tiny_limits)] {
        assert!(matches!(
            refresh_selected_history(&store, &source, &password, &cursor_key, &request,
                expected, bounds, stop.child_token()).await,
            Err(SourceDbImportError::Direct(SourceDbDirectError::HistoryCheckpointRequired(_))),
        ));
        assert_eq!(visible(&store), old);
    }

    let fault = inject(DurabilityFaultPoint::CatalogueBeforeCommit);
    let interrupted = refresh_selected_history(
        &store, &source, &password, &cursor_key, &request, vehicle, limits, stop.child_token(),
    )
    .await
    .expect_err("abort the catch-up at its catalogue commit");
    drop(fault);
    assert!(matches!(interrupted, SourceDbImportError::Store(StoreError::CatalogueDurability(_))));
    assert_eq!(visible(&store), old);
    drop(store);
    let store = HubStore::initialize(data).expect("reopen after interruption");
    assert_eq!(visible(&store), old);

    let mut first_catchup = None;
    for repeat in 0..3 {
        let report = refresh_selected_history(
            &store, &source, &password, &cursor_key, &request, vehicle, limits, stop.child_token(),
        )
        .await
        .expect("selected catch-up or unchanged replay");
        assert_eq!(report.skipped, repeat > 0);
        let current = visible(&store);
        assert_ne!(current.0, old.0);
        assert_eq!(current.1, [1101, 1102]);
        assert_eq!(current.2, [1201, 1202]);
        assert_ne!(current.3, old.3);
        assert!(current.4.0 > old.4.0 && current.4.1 > old.4.1);
        let expected = first_catchup.get_or_insert_with(|| current.clone());
        assert_eq!(&current, expected);
    }
}

/// Issue #60 review, finding 3: the staged compatibility importer records
/// no capture, so the commit that publishes its history makes it the
/// vehicle's import revision with no physical head, and its marker goes with
/// the commit.
#[test]
fn design_later_60_staged_compatibility_import_records_a_headless_revision() {
    let data = crate::private_tempdir().expect("Hub data directory");
    let imports = crate::private_tempdir().expect("staging directory");
    let store = HubStore::initialize(data.path()).expect("Hub store");
    let request = SourceDbImportRequest {
        new_import_source: false,
        source_key: "design-later-60-staged".into(),
        scope: SourceDbImportScope::Selected(1),
        imported_at_ms: 1_700_000_000_000,
    };
    let cursor_key = CursorKey::from_bytes([61; 32]);
    let mut stage = SourceDbStage::create(
        imports.path().join("imports"),
        SourceDbStageLimits {
            max_rows: 16,
            max_stage_bytes: 128 * 1024,
            minimum_free_bytes: 0,
        },
    )
    .expect("create staged source");
    let mut source = history();
    let car = source.cars.remove(0);
    stage
        .insert(SourceDbStageTable::Cars, car.id, &car)
        .expect("stage selected car");
    for drive in source.drives {
        stage
            .insert(SourceDbStageTable::Drives, drive.id, &drive)
            .expect("stage drive");
    }
    stage.seal().expect("seal staged source");
    let report = publish_staged_history(&store, &cursor_key, &request, &stage)
        .expect("staged compatibility import");
    let revision = store
        .physical_v3_import_revision(report.vehicle_id)
        .expect("revision")
        .expect("recorded by the commit");
    assert_eq!((revision.kept, revision.head), (None, None));
    let markers: i64 = store
        .open()
        .expect("catalogue")
        .query_row(
            "SELECT COUNT(*) FROM hub_metadata WHERE key LIKE 'import_publication_uncaptured:%'",
            [],
            |row| row.get(0),
        )
        .expect("markers");
    assert_eq!(markers, 0);
}

#[test]
fn compatibility_after_bridged_direct_successor_removes_the_new_drive() {
    direct_compatibility_round_trip(true);
}

#[test]
fn compatibility_after_digest_only_successor_removes_the_new_drive() {
    direct_compatibility_round_trip(false);
}

fn direct_compatibility_round_trip(keep_legacy: bool) {
    let data = crate::private_tempdir().unwrap();
    let store = HubStore::initialize(data.path()).unwrap();
    let mut request = SourceDbImportRequest {
        new_import_source: false,
        source_key: "bridged-successor".into(),
        scope: SourceDbImportScope::Selected(1),
        imported_at_ms: 1_700_000_000_000,
    };
    let key = CursorKey::from_bytes([45; 32]);
    let source = history();
    let base = publish_history(&store, &key, &request, &source).unwrap();
    let binding = store.v2_projection_binding(base.vehicle_id).unwrap();
    let gate = store.try_acquire_publication_gate().unwrap();
    let run = begin_direct_state_generation(&store, &binding, request.imported_at_ms + 1);
    let mut capture = direct_projection_state_capture(
        &store,
        &gate,
        run,
        base.vehicle_id,
        base.source_id,
        1,
        false,
        direct_state_test_limits(),
    )
    .unwrap();
    record_projected_direct_state(&mut capture, &project_vehicle(&source, 1).unwrap(), 1);
    capture.seal().unwrap();
    let physical = source_history_fingerprint(&source, 1).unwrap();
    let logical = direct_snapshot_fingerprint(&physical, &source.geofences).unwrap();
    store
        .bridge_legacy_source_db_direct_import(
            run,
            base.source_id,
            base.vehicle_id,
            1,
            physical,
            logical,
            &capture.into_state(),
        )
        .unwrap();
    let direct_sequence = publish_direct_drive_successor(
        &store,
        &gate,
        &binding,
        &key,
        logical,
        request.imported_at_ms + 2,
    );
    drop(gate);
    drop(store);

    let store = HubStore::initialize(data.path()).unwrap();
    let inventory = || {
        store
            .source_db_import_projection_inventory(base.vehicle_id, base.source_id, 1)
            .unwrap()
            .rows
    };
    if !keep_legacy {
        // Reproduce the inventory shape of direct-only installations.
        assert_eq!(
            store
                .open()
                .unwrap()
                .execute(
                    concat!(
                        "DELETE FROM ",
                        crate::db::import_table_names::import_projection_heads_table!(),
                        " WHERE vehicle_id = ?1"
                    ),
                    [base.vehicle_id.to_string()],
                )
                .unwrap(),
            1
        );
    }
    let direct_rows = inventory();
    // This fixture has no terrain rows. An imported drive must be skipped
    // before the terrain worker tries to load it for recomputation.
    let terrain = {
        let mut connection = store.open().unwrap();
        let tx = connection.transaction().unwrap();
        crate::db::recompute_terrain_drive_with_change(&tx, base.vehicle_id, 99)
    };
    request.imported_at_ms += 3;
    let removed = publish_history(&store, &key, &request, &source).unwrap();
    assert!(removed.sequence > direct_sequence);
    let lineage = store
        .lineage_manifest_for_vehicle(base.vehicle_id)
        .unwrap()
        .unwrap();
    lineage.validate().unwrap();
    assert_eq!(lineage.base.snapshot_id, base.snapshot_id);
    assert_eq!(lineage.deltas.len(), 2);
    let delta = &lineage.deltas[1];
    let pack = store.pack_for_digest(delta.pack.sha256).unwrap().unwrap();
    delta
        .pack
        .verify_reader(File::open(&pack.path).unwrap(), ProtocolLimits::default())
        .unwrap();
    let path = data.path().join("compatibility-delete.sqlite");
    fs::write(
        &path,
        zstd::stream::decode_all(File::open(pack.path).unwrap()).unwrap(),
    )
    .unwrap();
    let db = rusqlite::Connection::open(path).unwrap();
    let deleted: Vec<(String, i64, i64)> = db
        .prepare("SELECT entity, entity_id, car_id FROM tombstones")
        .unwrap()
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(
        (
            direct_rows.iter().map(|row| row.id).collect::<Vec<_>>(),
            matches!(terrain, Ok(false)),
            deleted
        ),
        (vec![99], true, vec![("drive".into(), 99, 1)]),
        "ownership, terrain exclusion and typed deletion must follow the direct head"
    );
    assert!(
        inventory().is_empty(),
        "the compatibility head supersedes the direct head"
    );

    // The next direct capture sees the removal too. The same source ID
    // reappearing later has to be published as a new change.
    let gate = store.try_acquire_publication_gate().unwrap();
    let restored = publish_direct_drive_successor(
        &store,
        &gate,
        &binding,
        &key,
        physical,
        request.imported_at_ms + 1,
    );
    assert!(restored > removed.sequence);
    assert_eq!(inventory()[0].id, 99);

    let current = store
        .lineage_manifest_for_vehicle(base.vehicle_id)
        .unwrap()
        .unwrap();
    current.validate().unwrap();
    assert_eq!(current.deltas.len(), 3);
    let pack = store
        .pack_for_digest(current.deltas[2].pack.sha256)
        .unwrap()
        .unwrap();
    let path = data.path().join("direct-restore.sqlite");
    fs::write(
        &path,
        zstd::stream::decode_all(File::open(pack.path).unwrap()).unwrap(),
    )
    .unwrap();
    let db = rusqlite::Connection::open(path).unwrap();
    assert_eq!(
        db.query_row("SELECT id FROM drives", [], |row| row.get::<_, i64>(0))
            .unwrap(),
        99
    );

    // Simulate an older compatibility writer that advanced only the legacy
    // keys. A future direct import must not compare against stale digests.
    let connection = store.open().unwrap();
    connection
        .execute(
            concat!(
                "UPDATE ",
                crate::db::import_table_names::import_projection_state_heads_table!(),
                " SET head_sequence = ?1 WHERE vehicle_id = ?2"
            ),
            rusqlite::params![
                i64::try_from(direct_sequence).unwrap(),
                base.vehicle_id.to_string()
            ],
        )
        .unwrap();
    assert!(inventory().is_empty());
    assert!(matches!(
        store.source_db_import_projection_state_lookup(base.vehicle_id, base.source_id, 1),
        Err(StoreError::SourceDbImportProjectionStateMissing(id)) if id == base.vehicle_id
    ));
}
