// SPDX-License-Identifier: AGPL-3.0-only

// C1 B2 amendment B (R88): bounded memory when a session closes. Spec tests
// ST100 to ST102 (ST103 is the collector's count, in its own tests). Synthetic
// data only, at most 3,001 child rows, never a live or imported database.

const R88_T0: i64 = 1_760_000_000_000;

fn r88_position(id: i64, drive_id: Option<i64>, date_ms: i64) -> crate::hub_pack::ProjectionPosition {
    serde_json::from_value(serde_json::json!({
        "id": id, "drive_id": drive_id, "car_id": 1, "date_ms": date_ms,
        "latitude": 10.0 + 0.0001 * (id % 1000) as f64, "longitude": 20.0
    }))
    .expect("position row")
}

fn r88_sample(id: i64, charge_id: i64, timestamp_ms: i64) -> crate::hub_pack::ProjectionChargeSample {
    serde_json::from_value(serde_json::json!({
        "id": id, "charge_process_id": charge_id, "timestamp_ms": timestamp_ms,
        "battery_level": 50, "charge_energy_added_kwh": 0.1 * (id % 1000) as f64,
        "charger_power_kw": 7.0
    }))
    .expect("sample row")
}

fn r88_drive_row(id: i64, start_ms: i64, end_ms: i64) -> crate::hub_pack::ProjectionDrive {
    serde_json::from_value(serde_json::json!({
        "id": id, "car_id": 1, "start_date_ms": start_ms, "end_date_ms": end_ms
    }))
    .expect("drive row")
}

fn r88_charge_row(id: i64, start_ms: i64, end_ms: i64) -> crate::hub_pack::ProjectionCharge {
    serde_json::from_value(serde_json::json!({
        "id": id, "car_id": 1, "start_date_ms": start_ms, "end_date_ms": end_ms
    }))
    .expect("charge row")
}

/// Everything a close wrote, in a form that does not depend on the vehicle id.
#[derive(Debug, PartialEq)]
struct CloseTables {
    positions: Vec<(i64, Option<i64>, String)>,
    drives: Vec<(i64, String)>,
    samples: Vec<(i64, i64, String)>,
    /// Entity, entity id, operation and payload, in sequence order.
    mutations: Vec<(String, i64, String, String)>,
}

fn read_close_tables(store: &HubStore, vehicle: &VehicleRecord) -> CloseTables {
    let connection = store.open().expect("connection");
    let key = vehicle.vehicle_id.to_string();
    let positions = connection
        .prepare(
            "SELECT position_id, drive_id, position_json FROM materialised_positions
             WHERE vehicle_id = ?1 ORDER BY position_id",
        )
        .unwrap()
        .query_map(params![key], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?))
        })
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    let drives = connection
        .prepare(
            "SELECT drive_id, drive_json FROM materialised_drives
             WHERE vehicle_id = ?1 ORDER BY drive_id",
        )
        .unwrap()
        .query_map(params![key], |row| Ok((row.get(0)?, row.get(1)?)))
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    let samples = connection
        .prepare(
            "SELECT sample_id, charge_id, sample_json FROM materialised_charge_samples
             WHERE vehicle_id = ?1 ORDER BY sample_id",
        )
        .unwrap()
        .query_map(params![key], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?))
        })
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    let mutations = connection
        .prepare(
            "SELECT entity, entity_id, operation, payload_json FROM sync_mutations
             WHERE vehicle_id = ?1 ORDER BY revision",
        )
        .unwrap()
        .query_map(params![key], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
        })
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    CloseTables { positions, drives, samples, mutations }
}

fn r88_open_rows_left(store: &HubStore, vehicle: &VehicleRecord) -> i64 {
    store
        .open()
        .expect("connection")
        .query_row(
            "SELECT COUNT(*) FROM lifecycle_open_rows WHERE vehicle_id = ?1",
            params![vehicle.vehicle_id.to_string()],
            |row| row.get(0),
        )
        .expect("open rows")
}

struct CloseRun {
    tables: CloseTables,
    counts: (usize, usize),
    stats: ClosePageStats,
    open_rows_left: i64,
}

fn r88_open_drive_state() -> Vec<u8> {
    let mut state = crate::lifecycle::OpenSessionState::new();
    state.open_drive = Some(
        serde_json::from_value(serde_json::json!({
            "id": 1, "car_id": 1, "start_date_ms": R88_T0,
            "outside_temp_sum": 0.0, "outside_temp_count": 0
        }))
        .expect("open drive"),
    );
    state.encode().expect("state")
}

fn r88_open_charge_state() -> Vec<u8> {
    let mut state = crate::lifecycle::OpenSessionState::new();
    state.open_charge = Some(
        serde_json::from_value(serde_json::json!({
            "id": 7, "car_id": 1, "start_date_ms": R88_T0,
            "outside_temp_sum": 0.0, "outside_temp_count": 0
        }))
        .expect("open charge"),
    );
    state.encode().expect("state")
}

/// Commit 1 stores the children of an open drive; commit 2 closes it (or
/// discards it) with the given in-delta rows and the given page size.
fn r88_close_drive(
    children: &[crate::hub_pack::ProjectionPosition],
    in_delta: Vec<crate::hub_pack::ProjectionPosition>,
    end_ms: i64,
    discard: bool,
    page_rows: usize,
) -> CloseRun {
    let temp = crate::private_tempdir().expect("tempdir");
    let store = HubStore::initialize(temp.path()).expect("store");
    let (_, vehicle) = test_registered_vehicle(&store);
    let open_state = r88_open_drive_state();
    store
        .commit_lifecycle_delta(&LifecycleCommit {
            vehicle_id: vehicle.vehicle_id,
            car_id: 1,
            open_session_json: &open_state,
            last_observation_id: 1,
            quarantined: false,
            updated_at_ms: 1_000,
            delta: &crate::lifecycle::LifecycleDelta {
                open_drive_positions: children.to_vec(),
                ..Default::default()
            },
        })
        .expect("commit 1");
    assert_eq!(r88_open_rows_left(&store, &vehicle), children.len() as i64);
    let closed_state = crate::lifecycle::OpenSessionState::new().encode().expect("state");
    let mut delta = crate::lifecycle::LifecycleDelta {
        positions: in_delta,
        ..Default::default()
    };
    if discard {
        delta.discarded_drive_ids = vec![1];
    } else {
        delta.drives = vec![r88_drive_row(1, R88_T0, end_ms)];
    }
    let (positions, samples, stats) = store
        .commit_lifecycle_delta_with_page_rows(
            &LifecycleCommit {
                vehicle_id: vehicle.vehicle_id,
                car_id: 1,
                open_session_json: &closed_state,
                last_observation_id: 2,
                quarantined: false,
                updated_at_ms: 2_000,
                delta: &delta,
            },
            page_rows,
        )
        .expect("commit 2");
    CloseRun {
        tables: read_close_tables(&store, &vehicle),
        counts: (positions, samples),
        stats,
        open_rows_left: r88_open_rows_left(&store, &vehicle),
    }
}

fn st100_children() -> Vec<crate::hub_pack::ProjectionPosition> {
    (101..=113)
        .map(|id| r88_position(id, Some(1), R88_T0 + 10_000 * (id - 101)))
        .collect()
}

fn st100_in_delta() -> Vec<crate::hub_pack::ProjectionPosition> {
    vec![
        r88_position(120, None, R88_T0 + 130_000),
        // The same row as stored child 107.
        r88_position(107, Some(1), R88_T0 + 10_000 * 6),
    ]
}

fn st100_mutation_entities(run: &CloseRun) -> Vec<(String, i64)> {
    run.tables
        .mutations
        .iter()
        .map(|(entity, id, _, _)| (entity.clone(), *id))
        .collect()
}

#[test]
fn st100_a_closing_drive_reads_its_children_in_pages_with_the_same_rows_as_one_read() {
    let end = R88_T0 + 100_000;
    let small = r88_close_drive(&st100_children(), st100_in_delta(), end, false, 4);
    let large = r88_close_drive(&st100_children(), st100_in_delta(), end, false, 13);
    for run in [&small, &large] {
        assert_eq!(run.counts, (14, 0));
        assert_eq!(run.open_rows_left, 0);
        let placed = run
            .tables
            .positions
            .iter()
            .map(|(id, drive, _)| (*id, *drive))
            .collect::<Vec<_>>();
        let mut expected = (101..=111).map(|id| (id, Some(1))).collect::<Vec<_>>();
        expected.extend([(112, None), (113, None), (120, None)]);
        assert_eq!(placed, expected, "107 appears once, as the delta's row");
        // The drive's mutation, then the delta rows 120 and 107, then the
        // stored children in id order without 107.
        let mut order = vec![("drive".to_owned(), 1), ("position".to_owned(), 120), ("position".to_owned(), 107)];
        order.extend((101..=106).chain(108..=113).map(|id| ("position".to_owned(), id)));
        assert_eq!(st100_mutation_entities(run), order);
    }
    assert_eq!(small.tables, large.tables, "rows and mutations do not depend on the page size");
    assert_eq!(small.stats, ClosePageStats { pages: 4, largest_page: 4 });
    assert_eq!(large.stats, ClosePageStats { pages: 1, largest_page: 13 });
}

#[test]
fn st100_variant_a_discarded_drive_places_every_child_and_delta_row_outside_it() {
    let end = R88_T0 + 100_000;
    let small = r88_close_drive(&st100_children(), st100_in_delta(), end, true, 4);
    let large = r88_close_drive(&st100_children(), st100_in_delta(), end, true, 13);
    for run in [&small, &large] {
        assert_eq!(run.counts, (14, 0));
        assert_eq!(run.open_rows_left, 0);
        assert!(run.tables.drives.is_empty());
        assert!(run.tables.positions.iter().all(|(_, drive, _)| drive.is_none()));
        assert_eq!(run.tables.positions.len(), 14);
        let mut order = vec![("position".to_owned(), 120), ("position".to_owned(), 107)];
        order.extend((101..=106).chain(108..=113).map(|id| ("position".to_owned(), id)));
        assert_eq!(st100_mutation_entities(run), order);
    }
    assert_eq!(small.tables, large.tables);
    assert_eq!(small.stats, ClosePageStats { pages: 4, largest_page: 4 });
    assert_eq!(large.stats, ClosePageStats { pages: 1, largest_page: 13 });
}

/// Commit 1 stores the samples of an open charge; commit 2 closes it.
fn r88_close_charge(page_rows: usize, in_delta: Vec<crate::hub_pack::ProjectionChargeSample>) -> CloseRun {
    let temp = crate::private_tempdir().expect("tempdir");
    let store = HubStore::initialize(temp.path()).expect("store");
    let (_, vehicle) = test_registered_vehicle(&store);
    let open_state = r88_open_charge_state();
    let samples = (201..=213)
        .map(|id| {
            let mut sample = r88_sample(id, 7, R88_T0 + 60_000 * (id - 201));
            sample.charge_energy_added_kwh = Some(0.1 * (id - 200) as f64);
            sample
        })
        .collect::<Vec<_>>();
    store
        .commit_lifecycle_delta(&LifecycleCommit {
            vehicle_id: vehicle.vehicle_id,
            car_id: 1,
            open_session_json: &open_state,
            last_observation_id: 1,
            quarantined: false,
            updated_at_ms: 1_000,
            delta: &crate::lifecycle::LifecycleDelta {
                open_charge_samples: samples,
                ..Default::default()
            },
        })
        .expect("commit 1");
    let closed_state = crate::lifecycle::OpenSessionState::new().encode().expect("state");
    let delta = crate::lifecycle::LifecycleDelta {
        charges: vec![r88_charge_row(7, R88_T0, R88_T0 + 12 * 60_000)],
        charge_samples: in_delta,
        ..Default::default()
    };
    let (positions, samples, stats) = store
        .commit_lifecycle_delta_with_page_rows(
            &LifecycleCommit {
                vehicle_id: vehicle.vehicle_id,
                car_id: 1,
                open_session_json: &closed_state,
                last_observation_id: 2,
                quarantined: false,
                updated_at_ms: 2_000,
                delta: &delta,
            },
            page_rows,
        )
        .expect("commit 2");
    CloseRun {
        tables: read_close_tables(&store, &vehicle),
        counts: (positions, samples),
        stats,
        open_rows_left: r88_open_rows_left(&store, &vehicle),
    }
}

#[test]
fn st101_a_closing_charge_reads_its_samples_in_pages_with_the_same_rows_as_one_read() {
    let small = r88_close_charge(4, Vec::new());
    let large = r88_close_charge(13, Vec::new());
    for run in [&small, &large] {
        assert_eq!(run.counts, (0, 13));
        assert_eq!(run.open_rows_left, 0);
        let ids = run
            .tables
            .samples
            .iter()
            .map(|(id, charge, _)| (*id, *charge))
            .collect::<Vec<_>>();
        assert_eq!(ids, (201..=213).map(|id| (id, 7)).collect::<Vec<_>>());
        // The sample mutations follow the charge's, in id order.
        let mut order = vec![("charge".to_owned(), 7)];
        order.extend((201..=213).map(|id| ("charge_sample".to_owned(), id)));
        let seen = st100_mutation_entities(run)
            .into_iter()
            .filter(|(entity, _)| entity == "charge" || entity == "charge_sample")
            .collect::<Vec<_>>();
        assert_eq!(seen, order);
    }
    assert_eq!(small.tables, large.tables);
    assert_eq!(small.stats, ClosePageStats { pages: 4, largest_page: 4 });
    assert_eq!(large.stats, ClosePageStats { pages: 1, largest_page: 13 });
}

#[test]
fn st102_the_production_page_is_one_thousand_rows_and_gives_the_rows_of_one_read() {
    assert_eq!(crate::lifecycle::K_CLOSE_PAGE_ROWS, 1_000);
    let children = (1..=3_001)
        .map(|id| r88_position(id, Some(1), R88_T0 + 1_000 * (id - 1)))
        .collect::<Vec<_>>();
    let end = R88_T0 + 3_000_000;
    let production = r88_close_drive(&children, Vec::new(), end, false, crate::lifecycle::K_CLOSE_PAGE_ROWS);
    let whole = r88_close_drive(&children, Vec::new(), end, false, 3_001);
    assert_eq!(production.counts, (3_001, 0));
    assert_eq!(production.open_rows_left, 0);
    assert_eq!(production.stats, ClosePageStats { pages: 4, largest_page: 1_000 });
    assert_eq!(whole.stats, ClosePageStats { pages: 1, largest_page: 3_001 });
    assert_eq!(production.tables, whole.tables);
    assert!(production.tables.positions.iter().all(|(_, drive, _)| *drive == Some(1)));
}

#[test]
fn st101_variant_a_stored_sample_already_in_the_delta_is_written_once_and_first() {
    // Sample 207 is both an in-delta row and a stored child.
    let in_delta = |id: i64| {
        let mut sample = r88_sample(id, 7, R88_T0 + 60_000 * (id - 201));
        sample.charge_energy_added_kwh = Some(0.1 * (id - 200) as f64);
        sample
    };
    let small = r88_close_charge(4, vec![in_delta(207)]);
    let large = r88_close_charge(13, vec![in_delta(207)]);
    for run in [&small, &large] {
        assert_eq!(run.counts, (0, 13));
        assert_eq!(run.tables.samples.len(), 13);
        let order = st100_mutation_entities(run)
            .into_iter()
            .filter(|(entity, _)| entity == "charge_sample")
            .map(|(_, id)| id)
            .collect::<Vec<_>>();
        let mut expected = vec![207];
        expected.extend((201..=213).filter(|id| *id != 207));
        assert_eq!(order, expected);
    }
    assert_eq!(small.tables, large.tables);
}

/// C2 R46 step 1 (Codex R10): the close folds the stored open samples and the delta's
/// own into the facts the cost rules read, one stored row at a time, and a stored
/// sample the delta carries again counts as the delta has it. The row's energy added
/// is 1.0 kWh over 10 kWh used at 0.30 plus a session fee of 1.00. A highest counter
/// of at least 1.0 plus the counter step proves the row continues the plug-in, which
/// waives the fee (3.00); otherwise the fee is charged (4.00). Stored sample 207
/// carries `stored_207`, every other stored sample 0.5.
fn r46_cost_after_closing_with(
    stored_207: f64,
    in_delta: Vec<crate::hub_pack::ProjectionChargeSample>,
) -> Option<f64> {
    let temp = crate::private_tempdir().expect("tempdir");
    let store = HubStore::initialize(temp.path()).expect("store");
    let (_, vehicle) = test_registered_vehicle(&store);
    store
        .upsert_geofences(
            vehicle.vehicle_id,
            &[crate::source_db_projection::SourceDbGeofence {
                id: 3,
                name: "F3".to_owned(),
                latitude: Some(10.0),
                longitude: Some(20.0),
                radius_m: Some(150.0),
                billing_type: Some(crate::hub_pack::GeofenceBillingType::PerKwh),
                cost_per_unit: Some(0.30),
                session_fee: Some(1.00),
            }],
        )
        .expect("fence");
    let samples = (201..=213)
        .map(|id| {
            let mut sample = r88_sample(id, 7, R88_T0 + 60_000 * (id - 201));
            sample.charge_energy_added_kwh = Some(if id == 207 { stored_207 } else { 0.5 });
            sample
        })
        .collect::<Vec<_>>();
    store
        .commit_lifecycle_delta(&LifecycleCommit {
            vehicle_id: vehicle.vehicle_id,
            car_id: 1,
            open_session_json: &r88_open_charge_state(),
            last_observation_id: 1,
            quarantined: false,
            updated_at_ms: 1_000,
            delta: &crate::lifecycle::LifecycleDelta {
                open_charge_samples: samples,
                ..Default::default()
            },
        })
        .expect("commit 1");
    let mut charge = r88_charge_row(7, R88_T0, R88_T0 + 12 * 60_000);
    charge.charge_energy_added = Some(1.0);
    charge.charge_energy_used_kwh = Some(10.0);
    let closed_state = crate::lifecycle::OpenSessionState::new().encode().expect("state");
    store
        .commit_lifecycle_delta(&LifecycleCommit {
            vehicle_id: vehicle.vehicle_id,
            car_id: 1,
            open_session_json: &closed_state,
            last_observation_id: 2,
            quarantined: false,
            updated_at_ms: 2_000,
            delta: &crate::lifecycle::LifecycleDelta {
                charges: vec![charge],
                charge_samples: in_delta,
                charge_start_coordinates: vec![(7, 10.0, 20.0)],
                ..Default::default()
            },
        })
        .expect("commit 2");
    let json: String = store
        .open()
        .expect("connection")
        .query_row(
            "SELECT charge_json FROM materialised_charges
             WHERE vehicle_id = ?1 AND charge_id = 7",
            params![vehicle.vehicle_id.to_string()],
            |row| row.get(0),
        )
        .expect("closed charge");
    serde_json::from_str::<crate::hub_pack::ProjectionCharge>(&json)
        .expect("charge")
        .cost
}

#[test]
fn r46_the_close_folds_stored_and_delta_samples_by_id_with_the_delta_first() {
    let sample = |id: i64, counter: f64| {
        let mut sample = r88_sample(id, 7, R88_T0 + 60_000 * (id - 201));
        sample.charge_energy_added_kwh = Some(counter);
        sample
    };
    // Only the stored samples count: a high stored counter proves the continuation.
    assert_eq!(r46_cost_after_closing_with(5.0, Vec::new()), Some(3.00));
    assert_eq!(r46_cost_after_closing_with(0.5, Vec::new()), Some(4.00));
    // The delta carries sample 207 again with a low counter: the delta's version
    // counts, the stored one does not, so the fee is charged.
    assert_eq!(
        r46_cost_after_closing_with(5.0, vec![sample(207, 0.5)]),
        Some(4.00)
    );
    // The delta's own, new sample counts too: it proves the continuation.
    assert_eq!(
        r46_cost_after_closing_with(0.5, vec![sample(214, 5.0)]),
        Some(3.00)
    );
}

#[test]
fn closing_sessions_reuses_child_and_sync_statements() {
    use rusqlite::hooks::{AuthAction, AuthContext, Authorization};
    use std::sync::atomic::{AtomicUsize, Ordering};

    for charging in [false, true] {
        let temp = crate::private_tempdir().unwrap();
        let store = HubStore::initialize(temp.path()).unwrap();
        let (_, vehicle) = test_registered_vehicle(&store);
        let mut connection = store.open().unwrap();
        // SQLite calls the authorizer at preparation. Count recompilations,
        // independently of the elapsed time, then check all changes reached disk.
        let prepares = std::sync::Arc::new([const { AtomicUsize::new(0) }; 3]);
        let counts = prepares.clone();
        connection
            .authorizer(Some(move |ctx: AuthContext<'_>| {
                if let AuthAction::Insert { table_name } = ctx.action {
                    let i = match table_name {
                        "materialised_positions" | "materialised_charge_samples" => 0,
                        "sync_mutation_sequences" => 1,
                        "sync_mutations" => 2,
                        _ => return Authorization::Allow,
                    };
                    counts[i].fetch_add(1, Ordering::Relaxed);
                }
                Authorization::Allow
            }))
            .unwrap();
        let delta = if charging {
            crate::lifecycle::LifecycleDelta {
                charges: vec![r88_charge_row(7, R88_T0, R88_T0 + 120_000)],
                charge_samples: (1..=120)
                    .map(|i| r88_sample(i, 7, R88_T0 + 1000 * (i - 1)))
                    .collect(),
                ..Default::default()
            }
        } else {
            crate::lifecycle::LifecycleDelta {
                drives: vec![r88_drive_row(1, R88_T0, R88_T0 + 120_000)],
                positions: (1..=120)
                    .map(|i| r88_position(i, Some(1), R88_T0 + 1_000 * (i - 1)))
                    .collect(),
                ..Default::default()
            }
        };
        let tx = connection.transaction().unwrap();
        let stored = HubStore::commit_lifecycle_delta_in_transaction(
            &tx,
            &LifecycleCommit {
                vehicle_id: vehicle.vehicle_id,
                car_id: 1,
                open_session_json: &crate::lifecycle::OpenSessionState::new().encode().unwrap(),
                last_observation_id: 1,
                quarantined: false,
                updated_at_ms: R88_T0 + 120_000,
                delta: &delta,
            },
            &mut Default::default(),
        )
        .unwrap();
        tx.commit().unwrap();
        let expected = if charging { (0, 120) } else { (120, 0) };
        assert_eq!((stored.positions, stored.charge_samples), expected);
        assert_eq!(stored.charges, usize::from(charging));
        let tables = read_close_tables(&store, &vehicle);
        assert_eq!((tables.positions.len(), tables.samples.len()), expected);
        let entity = if charging {
            "charge_sample"
        } else {
            "position"
        };
        let child_changes: Vec<_> = tables
            .mutations
            .iter()
            .filter(|row| row.0 == entity)
            .map(|row| row.1)
            .collect();
        assert_eq!(child_changes, (1..=120).collect::<Vec<_>>());
        let observed = prepares.each_ref().map(|n| n.load(Ordering::Relaxed));
        assert_eq!(observed, [1, 1, 1], "{entity}");
    }
}

/// Closing used to keep the whole open route until its last materialised
/// row and mutation were written. The free pages then survived shutdown.
#[test]
fn closing_pages_reuse_space_and_roll_back_the_whole_route() {
    let temp = crate::private_tempdir().unwrap();
    let store = HubStore::initialize(temp.path()).unwrap();
    let (_, vehicle) = test_registered_vehicle(&store);
    let count = 3_001;
    let end = R88_T0 + count * 1_000;
    let children = (1..=count)
        .map(|id| r88_position(id, Some(1), R88_T0 + id * 1_000))
        .collect::<Vec<_>>();
    let open = r88_open_drive_state();
    store
        .commit_lifecycle_delta(&LifecycleCommit {
            vehicle_id: vehicle.vehicle_id,
            car_id: 1,
            open_session_json: &open,
            last_observation_id: 1,
            quarantined: false,
            updated_at_ms: 1_000,
            delta: &crate::lifecycle::LifecycleDelta {
                open_drive_positions: children,
                ..Default::default()
            },
        })
        .unwrap();
    let closed = crate::lifecycle::OpenSessionState::new().encode().unwrap();
    let commit = LifecycleCommit {
        vehicle_id: vehicle.vehicle_id,
        car_id: 1,
        open_session_json: &closed,
        last_observation_id: 2,
        quarantined: false,
        updated_at_ms: 2_000,
        delta: &crate::lifecycle::LifecycleDelta {
            drives: vec![r88_drive_row(1, R88_T0, end)],
            ..Default::default()
        },
    };
    let before = read_close_tables(&store, &vehicle);
    let snapshot = || {
        store
            .open()
            .unwrap()
            .prepare(
                "SELECT source_row_id,row_json FROM lifecycle_open_rows
             WHERE vehicle_id=?1 AND domain='position' ORDER BY source_row_id",
            )
            .unwrap()
            .query_map(params![vehicle.vehicle_id.to_string()], |row| {
                Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
            })
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap()
    };
    let original = snapshot();
    assert_eq!(original.len(), count as usize);
    // Fail midway through the second page, then retry without the trigger.
    {
        let mut db = store.open().unwrap();
        db.execute_batch(
            "CREATE TEMP TRIGGER reject_second_page BEFORE INSERT ON materialised_positions
             WHEN NEW.position_id=1500 BEGIN SELECT RAISE(ABORT,'close interrupted'); END;",
        )
        .unwrap();
        let tx = db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .unwrap();
        let failed = HubStore::commit_lifecycle_delta_in_transaction(
            &tx,
            &commit,
            &mut Default::default(),
        )
        .unwrap_err();
        assert!(
            failed.to_string().contains("close interrupted"),
            "{failed:?}"
        );
        tx.rollback().unwrap();
    }
    assert_eq!(snapshot(), original);
    assert_eq!(read_close_tables(&store, &vehicle), before);
    let (positions, samples, pages) = store
        .commit_lifecycle_delta_with_page_rows(&commit, crate::lifecycle::K_CLOSE_PAGE_ROWS)
        .unwrap();
    assert_eq!((positions, samples, pages.pages), (count as usize, 0, 4));
    assert_eq!(r88_open_rows_left(&store, &vehicle), 0);
    let after = read_close_tables(&store, &vehicle);
    assert_eq!(after.positions.len(), count as usize);
    assert_eq!(
        after
            .mutations
            .iter()
            .filter(|(kind, _, _, _)| kind == "position")
            .count(),
        count as usize
    );
    let db = store.open().unwrap();
    let (pages, free): (i64, i64) = db
        .query_row(
            "SELECT page_count,freelist_count FROM pragma_page_count,pragma_freelist_count",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    // Leave plenty of slack for B-tree rebalancing and schema evolution.
    assert!(
        free * 8 < pages,
        "closed route left {free} of {pages} pages on the freelist"
    );
}

#[test]
fn explicit_position_writes_preserve_null_fields_in_the_catalogue_and_journal() {
    let (_temp, store) = try_test_store().unwrap();
    let (_, vehicle) = test_registered_vehicle(&store);
    let id = vehicle.vehicle_id;
    let points = [
        r88_position(1, None, R88_T0),
        r88_position(2, Some(1), R88_T0 + 500),
        r88_position(3, Some(1), R88_T0 + 750),
    ];
    store
        .commit_lifecycle_delta(&LifecycleCommit {
            vehicle_id: id,
            car_id: 1,
            open_session_json: &crate::lifecycle::OpenSessionState::new().encode().unwrap(),
            last_observation_id: 1,
            quarantined: false,
            updated_at_ms: 2_000,
            delta: &crate::lifecycle::LifecycleDelta {
                drives: vec![r88_drive_row(1, R88_T0, R88_T0 + 1_000)],
                positions: points[..2].to_vec(),
                open_drive_positions: points[2..].to_vec(),
                ..Default::default()
            },
        })
        .unwrap();
    let db = store.open().unwrap();
    for point in points {
        let (stored, journal): (String, String) = db
            .query_row(
                "SELECT p.position_json, m.payload_json FROM materialised_positions p
             JOIN sync_mutations m ON m.vehicle_id=p.vehicle_id AND m.entity='position'
             AND m.entity_id=p.position_id WHERE p.vehicle_id=?1 AND p.position_id=?2",
                params![id.to_string(), point.id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert_eq!(stored, serde_json::to_string(&point).unwrap());
        assert_eq!(journal, stored);
    }
}

#[test]
fn sparse_recorder_positions_keep_the_public_row_and_delta_through_a_mixed_close() {
    let (_temp, store) = try_test_store().unwrap();
    let (_, vehicle) = test_registered_vehicle(&store);
    let id = vehicle.vehicle_id;
    let mut first = r88_position(1, Some(1), R88_T0);
    first.speed = Some(0);
    first.power = Some(0.0);
    first.is_climate_on = Some(false);
    first.battery_heater = Some(true);
    first.tpms_pressure_fl = Some(2.5);
    first.est_battery_range_km = Some(152.125);
    let mut second = r88_position(2, Some(1), R88_T0 + 500);
    second.outside_temp = Some(-3.5);
    second.odometer = Some(1234.5);
    let expected = vec![first, second];
    let expanded = serde_json::to_string(&expected[0]).unwrap();
    assert!(expanded.contains("\"fan_status\":null"));
    store
        .commit_lifecycle_delta(&LifecycleCommit {
            vehicle_id: id,
            car_id: 1,
            open_session_json: &r88_open_drive_state(),
            last_observation_id: 1,
            quarantined: false,
            updated_at_ms: 1000,
            delta: &crate::lifecycle::LifecycleDelta {
                open_drive_positions: expected.clone(),
                ..Default::default()
            },
        })
        .unwrap();
    // Mix in a full row from a previous version while the session is open.
    let open_bytes: i64 = {
        let db = store.open().unwrap();
        assert_eq!(
            db.execute(
                "UPDATE lifecycle_open_rows SET row_json=?1
                 WHERE vehicle_id=?2 AND domain='position' AND source_row_id=2",
                params![serde_json::to_string(&expected[1]).unwrap(), id.to_string()]
            )
            .unwrap(),
            1
        );
        db.query_row(
            "SELECT length(row_json) FROM lifecycle_open_rows
             WHERE vehicle_id=?1 AND domain='position' AND source_row_id=1",
            [id.to_string()],
            |r| r.get(0),
        )
        .unwrap()
    };
    assert_eq!(store.open_drive_positions(id, 1).unwrap(), expected);
    store
        .commit_lifecycle_delta(&LifecycleCommit {
            vehicle_id: id,
            car_id: 1,
            open_session_json: &crate::lifecycle::OpenSessionState::new().encode().unwrap(),
            last_observation_id: 2,
            quarantined: false,
            updated_at_ms: 2_000,
            delta: &crate::lifecycle::LifecycleDelta {
                drives: vec![r88_drive_row(1, R88_T0, R88_T0 + 500)],
                ..Default::default()
            },
        })
        .unwrap();
    let rows = store.drive_positions_page(id, 1, None, 10).unwrap();
    assert_eq!(rows, expected);
    assert_eq!(serde_json::to_string(&rows[0]).unwrap(), expanded);
    let claim = store.claim_sync_mutations(id, 3_000, 100).unwrap().unwrap();
    let delta = store
        .projection_delta_for_mutations(
            &claim,
            ProjectionBinding {
                installation_id: store.installation_id().unwrap(),
                account_id: Uuid::from_u128(0x46),
                vehicle_id: id,
                generation: 1,
                selected_car_id: 1,
            },
            SequenceRange {
                from_exclusive: 1,
                to_inclusive: 1 + claim.mutations.len() as u64,
            },
            Sha256Digest::of_bytes(b"mixed full and sparse positions"),
        )
        .unwrap();
    assert_eq!(
        serde_json::to_vec(&delta.positions).unwrap(),
        serde_json::to_vec(&expected).unwrap()
    );
    let (closed, mutation): (String, String) = store
        .open()
        .unwrap()
        .query_row(
            "SELECT p.position_json,m.payload_json FROM materialised_positions p
         JOIN sync_mutations m ON m.vehicle_id=p.vehicle_id AND m.entity='position'
         AND m.entity_id=p.position_id WHERE p.vehicle_id=?1 AND p.position_id=1",
            [id.to_string()],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(closed, mutation);
    for n in [
        usize::try_from(open_bytes).unwrap(),
        closed.len(),
        mutation.len(),
    ] {
        assert!(
            n * 3 < expanded.len() * 2,
            "stored {n}, expanded {}",
            expanded.len()
        );
    }
}
