// SPDX-License-Identifier: AGPL-3.0-only

// Drive lifecycle through the store (C1 part D): restart mid-drive (ST66),
// `apply_samples` against storage (ST76), child placement of discarded and
// ended drives (R48, R48a), the terrain helper (ST42, ST94, R85) and geofence
// relabelling (ST49). Synthetic data only; the sequences come from the
// lifecycle drive tests.

fn drive_store_input(
    source: &SourceRecord,
    vehicle: &VehicleRecord,
    sample: &crate::lifecycle::LifecycleSample,
) -> ObservationInput {
    ObservationInput {
        source_id: source.source_id,
        vehicle_id: vehicle.vehicle_id,
        observed_at_ms: sample.observed_at_ms,
        payload: sample.payload.clone(),
    }
}

fn feed_owner_samples(
    store: &HubStore,
    source: &SourceRecord,
    vehicle: &VehicleRecord,
    samples: &[crate::lifecycle::LifecycleSample],
) {
    for sample in samples {
        store
            .accept_owner_observation_and_lifecycle(
                &drive_store_input(source, vehicle, sample),
                sample.observed_at_ms,
                1,
            )
            .expect("owner observation");
    }
}

fn feed_stream_samples(
    store: &HubStore,
    source: &SourceRecord,
    vehicle: &VehicleRecord,
    samples: &[crate::lifecycle::LifecycleSample],
) {
    for sample in samples {
        let result = store
            .accept_stream_observation_and_lifecycle(
                &drive_store_input(source, vehicle, sample),
                sample.observed_at_ms,
                1,
            )
            .expect("stream observation");
        assert!(matches!(
            result,
            StreamObservationResult::Committed { .. }
        ));
    }
}

fn placed_positions(history: &MaterialisedHistory) -> Vec<(i64, Option<i64>, i64)> {
    let mut rows = history
        .positions
        .iter()
        .map(|position| (position.id, position.drive_id, position.date_ms))
        .collect::<Vec<_>>();
    rows.sort_unstable();
    rows
}

fn open_position_rows(store: &HubStore, vehicle: &VehicleRecord) -> i64 {
    store
        .open()
        .expect("connection")
        .query_row(
            "SELECT COUNT(*) FROM lifecycle_open_rows
             WHERE vehicle_id = ?1 AND domain = 'position'",
            params![vehicle.vehicle_id.to_string()],
            |row| row.get(0),
        )
        .expect("open position rows")
}

#[test]
fn st66_a_restart_mid_drive_gives_the_rows_of_an_uninterrupted_store() {
    use crate::lifecycle::drive_tests::{MIN, T0, moving, parked};
    let mut samples = moving(1, T0, 4);
    samples.push(parked(5, T0 + 4 * MIN, 10.004, Some(1002.0)));

    let uninterrupted_dir = crate::private_tempdir().expect("tempdir");
    let uninterrupted = HubStore::initialize(uninterrupted_dir.path()).expect("store");
    let (source, vehicle) = test_registered_vehicle(&uninterrupted);
    feed_owner_samples(&uninterrupted, &source, &vehicle, &samples);
    let expected = uninterrupted
        .materialised_history(vehicle.vehicle_id)
        .expect("history");
    assert_eq!(expected.drives.len(), 1);
    assert_eq!(expected.positions.len(), 5);

    let restarted_dir = crate::private_tempdir().expect("tempdir");
    let store = HubStore::initialize(restarted_dir.path()).expect("store");
    let (source, vehicle) = test_registered_vehicle(&store);
    feed_owner_samples(&store, &source, &vehicle, &samples[..2]);
    let record = store
        .load_lifecycle_state(vehicle.vehicle_id)
        .expect("load")
        .expect("state");
    let state = crate::lifecycle::OpenSessionState::decode(&record.open_session_json).expect("decode");
    let open = state.open_drive.expect("a drive is open");
    // The children live in the open rows, not in the state blob.
    assert!(open.positions.is_empty());
    assert_eq!(
        store
            .open_drive_positions(vehicle.vehicle_id, open.id)
            .expect("children")
            .len(),
        2
    );
    drop(store);

    let store = HubStore::initialize(restarted_dir.path()).expect("restart");
    feed_owner_samples(&store, &source, &vehicle, &samples[2..]);
    let actual = store
        .materialised_history(vehicle.vehicle_id)
        .expect("history");
    assert_eq!(actual.drives, expected.drives);
    assert_eq!(actual.positions, expected.positions);
    assert_eq!(open_position_rows(&store, &vehicle), 0);
}

#[test]
fn st76_apply_samples_places_children_exactly_like_the_store() {
    use crate::lifecycle::drive_tests::{st24_samples, st27_samples, st29b_samples};
    use crate::lifecycle::{OpenSessionState, apply_samples};
    type Feed = fn(
        &HubStore,
        &SourceRecord,
        &VehicleRecord,
        &[crate::lifecycle::LifecycleSample],
    );
    let cases: [(&str, Vec<crate::lifecycle::LifecycleSample>, Feed); 3] = [
        ("ST24", st24_samples(), feed_stream_samples),
        ("ST27", st27_samples(), feed_owner_samples),
        ("ST29b", st29b_samples(), feed_owner_samples),
    ];
    for (name, samples, feed) in cases {
        let step = apply_samples(OpenSessionState::new(), 1, &samples).expect("apply samples");
        let mut expected = step
            .delta
            .open_drive_positions
            .iter()
            .chain(step.delta.positions.iter())
            .map(|position| (position.id, position.drive_id, position.date_ms))
            .collect::<Vec<_>>();
        expected.sort_unstable();

        let temp = crate::private_tempdir().expect("tempdir");
        let store = HubStore::initialize(temp.path()).expect("store");
        let (source, vehicle) = test_registered_vehicle(&store);
        feed(&store, &source, &vehicle, &samples);
        let history = store
            .materialised_history(vehicle.vehicle_id)
            .expect("history");
        assert_eq!(placed_positions(&history), expected, "{name}");
        assert_eq!(history.drives, step.delta.drives, "{name}");
        assert_eq!(open_position_rows(&store, &vehicle), 0, "{name}");
    }
}

#[test]
fn a_stationary_tail_is_materialised_as_standalone_positions() {
    use crate::lifecycle::drive_tests::{MIN, T0, st24_samples};
    let temp = crate::private_tempdir().expect("tempdir");
    let store = HubStore::initialize(temp.path()).expect("store");
    let (source, vehicle) = test_registered_vehicle(&store);
    feed_stream_samples(&store, &source, &vehicle, &st24_samples());
    let history = store
        .materialised_history(vehicle.vehicle_id)
        .expect("history");
    assert_eq!(history.drives.len(), 1);
    assert_eq!(history.drives[0].end_date_ms, T0 + 6 * MIN);
    let under_the_drive = history
        .positions
        .iter()
        .filter(|position| position.drive_id == Some(history.drives[0].id))
        .map(|position| position.date_ms)
        .collect::<Vec<_>>();
    assert_eq!(under_the_drive, (0..=6).map(|k| T0 + k * MIN).collect::<Vec<_>>());
    let standalone = history
        .positions
        .iter()
        .filter(|position| position.drive_id.is_none())
        .map(|position| position.date_ms)
        .collect::<Vec<_>>();
    assert_eq!(standalone, (7..=15).map(|k| T0 + k * MIN).collect::<Vec<_>>());
}

#[test]
fn a_discarded_drive_keeps_its_positions_as_standalone_rows() {
    use crate::lifecycle::drive_tests::{SEC, T0, full};
    use serde_json::json;
    let temp = crate::private_tempdir().expect("tempdir");
    let store = HubStore::initialize(temp.path()).expect("store");
    let (source, vehicle) = test_registered_vehicle(&store);
    // Observation 1 opens a drive and stores its position as an open row.
    let first = full(1, T0, json!("D"), json!(3), 10.0, Some(1000.0), None);
    feed_owner_samples(&store, &source, &vehicle, std::slice::from_ref(&first));
    assert_eq!(open_position_rows(&store, &vehicle), 1);
    // Observation 2 parks without having moved: the drive is discarded.
    let second = full(2, T0 + 10 * SEC, json!("P"), json!(0), 10.00002, Some(1000.0), None);
    feed_owner_samples(&store, &source, &vehicle, std::slice::from_ref(&second));
    let history = store
        .materialised_history(vehicle.vehicle_id)
        .expect("history");
    assert!(history.drives.is_empty());
    // Hub-allocated position ids start at the Hub range base.
    let hub = crate::db::hub_ids::HUB_ID_BASE;
    assert_eq!(
        placed_positions(&history),
        vec![(hub, None, T0), (hub + 1, None, T0 + 10 * SEC)]
    );
    assert_eq!(open_position_rows(&store, &vehicle), 0);
}

fn drive_row(id: i64, end_date_ms: i64) -> crate::hub_pack::ProjectionDrive {
    serde_json::from_value(serde_json::json!({
        "id": id, "car_id": 1, "start_date_ms": end_date_ms - 3, "end_date_ms": end_date_ms
    }))
    .expect("drive row")
}

fn position_row(id: i64, drive_id: Option<i64>, date_ms: i64) -> crate::hub_pack::ProjectionPosition {
    serde_json::from_value(serde_json::json!({
        "id": id, "drive_id": drive_id, "car_id": 1, "date_ms": date_ms,
        "latitude": 10.0, "longitude": 20.0
    }))
    .expect("position row")
}

#[test]
fn the_commit_places_children_after_the_end_and_of_discarded_drives_outside_them() {
    let temp = crate::private_tempdir().expect("tempdir");
    let store = HubStore::initialize(temp.path()).expect("store");
    let (_, vehicle) = test_registered_vehicle(&store);
    let vehicle_key = vehicle.vehicle_id.to_string();
    let state = crate::lifecycle::OpenSessionState::new().encode().expect("state");
    let commit = |last_observation_id: i64, delta: &crate::lifecycle::LifecycleDelta| {
        store
            .commit_lifecycle_delta(&LifecycleCommit {
                vehicle_id: vehicle.vehicle_id,
                car_id: 1,
                open_session_json: &state,
                last_observation_id,
                quarantined: false,
                updated_at_ms: 1_000,
                delta,
            })
            .expect("commit");
    };
    // Two drives are open with children from earlier commits.
    commit(
        1,
        &crate::lifecycle::LifecycleDelta {
            open_drive_positions: vec![
                position_row(1, Some(1), 100),
                position_row(2, Some(1), 200),
                position_row(3, Some(2), 300),
                position_row(4, Some(2), 400),
            ],
            ..Default::default()
        },
    );
    // Drive 1 closes at 150: its child at 200 is after the end. Drive 2 is
    // discarded: both children become standalone.
    commit(
        2,
        &crate::lifecycle::LifecycleDelta {
            drives: vec![drive_row(1, 150)],
            discarded_drive_ids: vec![2],
            ..Default::default()
        },
    );
    let history = store
        .materialised_history(vehicle.vehicle_id)
        .expect("history");
    assert_eq!(history.drives.len(), 1);
    assert_eq!(
        placed_positions(&history),
        vec![(1, Some(1), 100), (2, None, 200), (3, None, 300), (4, None, 400)]
    );
    let leftover: i64 = store
        .open()
        .unwrap()
        .query_row(
            "SELECT COUNT(*) FROM lifecycle_open_rows WHERE vehicle_id = ?1",
            params![vehicle_key],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(leftover, 0);
}

#[test]
fn st94_the_terrain_helper_writes_only_ascent_descent_and_the_drive_json() {
    use crate::lifecycle::drive_tests::{MIN, T0, moving, parked};
    let temp = crate::private_tempdir().expect("tempdir");
    let store = HubStore::initialize(temp.path()).expect("store");
    let (source, vehicle) = test_registered_vehicle(&store);
    // A parked observation first gives a standalone position, which the
    // helper must leave alone; the drive has no elevations.
    let mut samples = vec![parked(1, T0 - 30 * MIN, 10.0, Some(999.0))];
    samples.extend(moving(2, T0, 3));
    samples.push(parked(5, T0 + 3 * MIN, 10.003, Some(1002.0)));
    feed_owner_samples(&store, &source, &vehicle, &samples);
    let vehicle_key = vehicle.vehicle_id.to_string();
    let history = store
        .materialised_history(vehicle.vehicle_id)
        .expect("history");
    assert_eq!(history.drives.len(), 1);
    let drive_id = history.drives[0].id;
    assert_eq!((history.drives[0].ascent, history.drives[0].descent), (None, None));
    let drive_positions = history
        .positions
        .iter()
        .filter(|position| position.drive_id == Some(drive_id))
        .map(|position| position.id)
        .collect::<Vec<_>>();
    assert_eq!(drive_positions.len(), 4);
    let standalone = history
        .positions
        .iter()
        .find(|position| position.drive_id.is_none())
        .expect("standalone position")
        .id;

    let mut connection = store.open().expect("connection");
    let read_drive = |connection: &rusqlite::Connection| -> (String, Option<i64>, Option<i64>) {
        connection
            .query_row(
                "SELECT drive_json, ascent, descent FROM materialised_drives
                 WHERE vehicle_id = ?1 AND drive_id = ?2",
                params![vehicle_key, drive_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .expect("drive row")
    };
    let read_position = |connection: &rusqlite::Connection, id: i64| -> String {
        connection
            .query_row(
                "SELECT position_json FROM materialised_positions
                 WHERE vehicle_id = ?1 AND position_id = ?2",
                params![vehicle_key, id],
                |row| row.get(0),
            )
            .expect("position row")
    };
    let mutations = |connection: &rusqlite::Connection| -> i64 {
        connection
            .query_row("SELECT COUNT(*) FROM sync_mutations", [], |row| row.get(0))
            .expect("mutation count")
    };

    // Terrain fills the three elevations: 100, 110, 100, 100.
    for (id, elevation) in drive_positions.iter().zip([100, 110, 100, 100]) {
        connection
            .execute(
                "UPDATE materialised_positions
                 SET position_json = json_set(position_json, '$.elevation', ?3)
                 WHERE vehicle_id = ?1 AND position_id = ?2",
                params![vehicle_key, id, elevation],
            )
            .expect("terrain elevation");
    }
    let (before_json, _, _) = read_drive(&connection);
    let standalone_before = read_position(&connection, standalone);
    let mutations_before = mutations(&connection);

    let transaction = connection.transaction().expect("transaction");
    recompute_terrain_drive(&transaction, &vehicle_key, drive_id).expect("recompute");
    transaction.commit().expect("commit");

    let (after_json, ascent, descent) = read_drive(&connection);
    assert_eq!((ascent, descent), (Some(10), Some(10)));
    let mut expected: serde_json::Value = serde_json::from_str(&before_json).unwrap();
    expected["ascent"] = serde_json::json!(10);
    expected["descent"] = serde_json::json!(10);
    assert_eq!(serde_json::from_str::<serde_json::Value>(&after_json).unwrap(), expected);
    assert_eq!(read_position(&connection, standalone), standalone_before);
    assert_eq!(mutations(&connection), mutations_before, "the caller records the change");
    // The row equals the one function over the new elevations (ST42).
    assert_eq!(
        (ascent, descent),
        crate::lifecycle::elevation_totals([Some(100), Some(110), Some(100), Some(100)])
    );
}

#[test]
fn the_terrain_helper_walks_positions_in_date_then_id_order() {
    let temp = crate::private_tempdir().expect("tempdir");
    let store = HubStore::initialize(temp.path()).expect("store");
    let (_, vehicle) = test_registered_vehicle(&store);
    let state = crate::lifecycle::OpenSessionState::new().encode().expect("state");
    // The ids run against the dates: by date the elevations rise 100, 110,
    // 130; by id they would fall.
    let mut positions = vec![
        position_row(1, Some(7), 300),
        position_row(2, Some(7), 200),
        position_row(3, Some(7), 100),
    ];
    for (position, elevation) in positions.iter_mut().zip([130, 110, 100]) {
        position.elevation = Some(elevation);
    }
    store
        .commit_lifecycle_delta(&LifecycleCommit {
            vehicle_id: vehicle.vehicle_id,
            car_id: 1,
            open_session_json: &state,
            last_observation_id: 1,
            quarantined: false,
            updated_at_ms: 1_000,
            delta: &crate::lifecycle::LifecycleDelta {
                drives: vec![drive_row(7, 400)],
                positions,
                ..Default::default()
            },
        })
        .expect("commit");
    let vehicle_key = vehicle.vehicle_id.to_string();
    let mut connection = store.open().expect("connection");
    let transaction = connection.transaction().expect("transaction");
    recompute_terrain_drive(&transaction, &vehicle_key, 7).expect("recompute");
    transaction.commit().expect("commit");
    let (ascent, descent): (Option<i64>, Option<i64>) = connection
        .query_row(
            "SELECT ascent, descent FROM materialised_drives
             WHERE vehicle_id = ?1 AND drive_id = 7",
            params![vehicle_key],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .expect("drive row");
    assert_eq!((ascent, descent), (Some(30), Some(0)));
}

#[test]
fn st49_a_deleted_fence_relabels_stored_drives_identically() {
    use crate::lifecycle::drive_tests::{MIN, T0, moving, parked};
    let temp = crate::private_tempdir().expect("tempdir");
    let store = HubStore::initialize(temp.path()).expect("store");
    let (source, vehicle) = test_registered_vehicle(&store);
    let fence = |name: &str, radius: f64| crate::source_db_projection::SourceDbGeofence {
        id: 0,
        name: name.to_owned(),
        latitude: Some(10.0),
        longitude: Some(20.0),
        radius_m: Some(radius),
        // C8 R8: a Hub save gives a billing type only with a cost; no price matters here.
        billing_type: None,
        cost_per_unit: None,
        session_fee: None,
    };
    let home = store
        .save_geofence(vehicle.vehicle_id, None, fence("Home", 150.0), false)
        .expect("home");
    let area = store
        .save_geofence(vehicle.vehicle_id, None, fence("Area", 800.0), false)
        .expect("area");
    let mut samples = moving(1, T0, 3);
    samples.push(parked(4, T0 + 3 * MIN, 10.003, Some(1002.0)));
    feed_owner_samples(&store, &source, &vehicle, &samples);
    let labels = |store: &HubStore| {
        let history = store.materialised_history(vehicle.vehicle_id).expect("history");
        (
            history.drives[0].start_geofence.clone(),
            history.drives[0].end_geofence.clone(),
        )
    };
    // Smallest radius first: the start is in both fences, the end 333 m away
    // is only in the larger one.
    assert_eq!(labels(&store), (Some("Home".to_owned()), Some("Area".to_owned())));
    store
        .delete_geofence(vehicle.vehicle_id, home.id)
        .expect("delete home");
    assert_eq!(labels(&store), (Some("Area".to_owned()), Some("Area".to_owned())));
    // Saving the same fence again relabels with the same result.
    store
        .save_geofence(vehicle.vehicle_id, Some(area.id), area.clone(), false)
        .expect("resave area");
    assert_eq!(labels(&store), (Some("Area".to_owned()), Some("Area".to_owned())));
    store
        .delete_geofence(vehicle.vehicle_id, area.id)
        .expect("delete area");
    assert_eq!(labels(&store), (None, None));
}

// ------------------------------------------------ C1 B2 amendment A (R87)

fn r87_fence(
    name: &str,
    centre: (f64, f64),
    radius: f64,
) -> crate::source_db_projection::SourceDbGeofence {
    crate::source_db_projection::SourceDbGeofence {
        id: 0,
        name: name.to_owned(),
        latitude: Some(centre.0),
        longitude: Some(centre.1),
        radius_m: Some(radius),
        // C8 R8: a Hub save gives a billing type only with a cost; no price matters here.
        billing_type: None,
        cost_per_unit: None,
        session_fee: None,
    }
}

#[test]
fn st95_b_the_children_labels_and_terrain_recompute_agree_with_the_row() {
    use crate::lifecycle::lead_checkpoint_tests::{B, C, st95_samples};
    let temp = crate::private_tempdir().expect("tempdir");
    let store = HubStore::initialize(temp.path()).expect("store");
    let (source, vehicle) = test_registered_vehicle(&store);
    store
        .save_geofence(vehicle.vehicle_id, None, r87_fence("B-spot", B, 50.0), false)
        .expect("B-spot");
    store
        .save_geofence(vehicle.vehicle_id, None, r87_fence("C-spot", C, 50.0), false)
        .expect("C-spot");
    feed_owner_samples(&store, &source, &vehicle, &st95_samples());
    let history = store
        .materialised_history(vehicle.vehicle_id)
        .expect("history");
    assert_eq!(history.drives.len(), 1);
    let drive = &history.drives[0];
    assert_eq!(drive.end_date_ms, crate::lifecycle::drive_tests::T0 + crate::lifecycle::drive_tests::MIN);
    assert_eq!(drive.start_geofence, None);
    assert_eq!(drive.end_geofence.as_deref(), Some("B-spot"));
    // Positions A and B stay under the drive; C, dated after the end, is
    // standalone.
    let t0 = crate::lifecycle::drive_tests::T0;
    let min = crate::lifecycle::drive_tests::MIN;
    // Hub-allocated ids start at the Hub range base: drive and positions.
    let hub = crate::db::hub_ids::HUB_ID_BASE;
    assert_eq!(
        placed_positions(&history),
        vec![
            (hub, Some(hub), t0),
            (hub + 1, Some(hub), t0 + min),
            (hub + 2, None, t0 + 2 * min)
        ]
    );
    assert_eq!(open_position_rows(&store, &vehicle), 0);
    // A terrain recompute over the drive's children gives the row's totals.
    let vehicle_key = vehicle.vehicle_id.to_string();
    let mut connection = store.open().expect("connection");
    let transaction = connection.transaction().expect("transaction");
    recompute_terrain_drive(&transaction, &vehicle_key, drive.id).expect("recompute");
    transaction.commit().expect("commit");
    let (ascent, descent): (Option<i64>, Option<i64>) = connection
        .query_row(
            "SELECT ascent, descent FROM materialised_drives
             WHERE vehicle_id = ?1 AND drive_id = ?2",
            params![vehicle_key, drive.id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .expect("drive row");
    assert_eq!((ascent, descent), (Some(4), Some(0)));
}

#[test]
fn st96_b_a_discarded_drive_leaves_every_position_standalone() {
    use crate::lifecycle::drive_tests::{MIN, T0};
    use crate::lifecycle::lead_checkpoint_tests::st96_samples;
    let temp = crate::private_tempdir().expect("tempdir");
    let store = HubStore::initialize(temp.path()).expect("store");
    let (source, vehicle) = test_registered_vehicle(&store);
    feed_owner_samples(&store, &source, &vehicle, &st96_samples());
    let history = store
        .materialised_history(vehicle.vehicle_id)
        .expect("history");
    assert!(history.drives.is_empty());
    let hub = crate::db::hub_ids::HUB_ID_BASE;
    assert_eq!(
        placed_positions(&history),
        vec![
            (hub, None, T0),
            (hub + 1, None, T0 + MIN),
            (hub + 2, None, T0 + 2 * MIN)
        ]
    );
    assert_eq!(open_position_rows(&store, &vehicle), 0);
}

#[test]
fn st97_c_a_delayed_motion_fact_leaves_the_later_position_standalone() {
    use crate::lifecycle::drive_tests::{MIN, SEC, T0};
    use crate::lifecycle::lead_checkpoint_tests::st97a_samples;
    let temp = crate::private_tempdir().expect("tempdir");
    let store = HubStore::initialize(temp.path()).expect("store");
    let (source, vehicle) = test_registered_vehicle(&store);
    feed_owner_samples(&store, &source, &vehicle, &st97a_samples());
    let history = store
        .materialised_history(vehicle.vehicle_id)
        .expect("history");
    assert_eq!(history.drives.len(), 1);
    assert_eq!(history.drives[0].end_date_ms, T0 + MIN + 30 * SEC);
    let hub = crate::db::hub_ids::HUB_ID_BASE;
    assert_eq!(
        placed_positions(&history),
        vec![(hub, Some(hub), T0), (hub + 1, None, T0 + 2 * MIN)]
    );
}

#[test]
fn st98_b_an_overflowed_end_keeps_the_children_with_the_row() {
    use crate::lifecycle::drive_tests::{MIN, T0};
    use crate::lifecycle::lead_checkpoint_tests::st98_samples;
    let temp = crate::private_tempdir().expect("tempdir");
    let store = HubStore::initialize(temp.path()).expect("store");
    let (source, vehicle) = test_registered_vehicle(&store);
    feed_owner_samples(&store, &source, &vehicle, &st98_samples());
    let history = store
        .materialised_history(vehicle.vehicle_id)
        .expect("history");
    assert_eq!(history.drives.len(), 1);
    assert_eq!(history.drives[0].end_date_ms, T0 + MIN);
    // A and L1 stay under the drive; L2 to L5 are standalone.
    let hub = crate::db::hub_ids::HUB_ID_BASE;
    assert_eq!(
        placed_positions(&history),
        vec![
            (hub, Some(hub), T0),
            (hub + 1, Some(hub), T0 + MIN),
            (hub + 2, None, T0 + 2 * MIN),
            (hub + 3, None, T0 + 3 * MIN),
            (hub + 4, None, T0 + 4 * MIN),
            (hub + 5, None, T0 + 5 * MIN),
        ]
    );
}

#[test]
fn reordered_stream_points_fill_only_holes_without_rewinding_the_car() {
    use crate::lifecycle::drive_tests::{T0, frame, parked};
    let temp = crate::private_tempdir().unwrap();
    let store = HubStore::initialize(temp.path()).unwrap();
    let (source, vehicle) = test_registered_vehicle(&store);
    let moving = |offset: i64, height: i64| {
        let mut sample = frame(
            offset + 1,
            T0 + offset,
            Some("D"),
            Some(30),
            10.0 + offset as f64 / 1_000_000.0,
            Some(100.0 + offset as f64 / 100_000.0),
        );
        sample.payload["fields"]["drive_state"]["elevation"] = serde_json::json!(height);
        sample
    };
    feed_stream_samples(
        &store,
        &source,
        &vehicle,
        &[moving(0, 100), moving(750, 110), moving(1000, 100)],
    );
    let current = || {
        store
            .current_observations_for_vehicle(vehicle.vehicle_id)
            .unwrap()
    };
    let before = current();
    let state = || {
        crate::lifecycle::OpenSessionState::decode(
            &store
                .load_lifecycle_state(vehicle.vehicle_id)
                .unwrap()
                .unwrap()
                .open_session_json,
        )
        .unwrap()
    };
    let baseline = state();
    let submit = |sample| {
        store
            .accept_stream_observation_and_lifecycle(
                &drive_store_input(&source, &vehicle, &sample),
                T0 + 1100,
                1,
            )
            .unwrap()
    };
    // Two unique frames arriving in reverse order 500 and 750 ms behind.
    for (t, h) in [(500, 90), (250, 120)] {
        assert!(
            matches!(
                submit(moving(t, h)),
                StreamObservationResult::Committed { .. }
            ),
            "{t}"
        );
        assert_eq!(
            submit(moving(t, h + 10)),
            StreamObservationResult::IgnoredDuplicate
        );
    }
    assert_eq!(current(), before);
    assert_eq!(
        store.stream_watermark(vehicle.vehicle_id).unwrap(),
        Some(T0 + 1000)
    );
    let after = state();
    assert_eq!(
        after.last_drive_timestamp_ms,
        baseline.last_drive_timestamp_ms
    );
    assert_eq!(after.last_battery_fact_ms, baseline.last_battery_fact_ms);
    assert_eq!(after.last_observed_at_ms, baseline.last_observed_at_ms);
    let open = after.open_drive.unwrap();
    assert_eq!(open.last_position_date_ms, Some(T0 + 1000));
    assert_eq!(
        open.last_odometer,
        baseline.open_drive.unwrap().last_odometer
    );
    assert_eq!(open.position_count, 5);
    assert_eq!((open.elevation_ascent, open.elevation_descent), (40, 40));
    assert_eq!(open_position_rows(&store, &vehicle), 5);
    drop(store);
    let store = HubStore::open_existing(temp.path()).unwrap();
    for t in [0, 250, 500, 750, 1000] {
        let input = drive_store_input(&source, &vehicle, &moving(t, 130));
        assert_eq!(
            store
                .accept_stream_observation_and_lifecycle(&input, T0 + 2000, 1)
                .unwrap(),
            StreamObservationResult::IgnoredDuplicate
        );
    }
    feed_owner_samples(
        &store,
        &source,
        &vehicle,
        &[parked(9, T0 + 60_000, 10.006, Some(100.5))],
    );
    let history = store.materialised_history(vehicle.vehicle_id).unwrap();
    assert_eq!(history.drives.len(), 1);
    let mut stamps = history
        .positions
        .iter()
        .map(|p| {
            assert_eq!(p.drive_id, Some(history.drives[0].id));
            p.date_ms - T0
        })
        .collect::<Vec<_>>();
    stamps.sort_unstable();
    assert_eq!(stamps, [0, 250, 500, 750, 1000, 60_000]);
    let gap = drive_store_input(&source, &vehicle, &moving(375, 100));
    assert_eq!(
        store
            .accept_stream_observation_and_lifecycle(&gap, T0 + 61_000, 1)
            .unwrap(),
        StreamObservationResult::IgnoredDuplicate
    );
}

#[test]
fn reordered_stream_points_refuse_unproven_motion_or_an_old_window() {
    use crate::lifecycle::drive_tests::{T0, frame};
    let temp = crate::private_tempdir().unwrap();
    let store = HubStore::initialize(temp.path()).unwrap();
    let (source, vehicle) = test_registered_vehicle(&store);
    let sample = |t: i64, gear| frame(t + 1, T0 + t, Some(gear), Some(35), 10.002, Some(100.1));
    feed_stream_samples(
        &store,
        &source,
        &vehicle,
        &[sample(0, "D"), sample(8500, "D"), sample(9000, "D")],
    );
    let before = store
        .load_lifecycle_state(vehicle.vehicle_id)
        .unwrap()
        .unwrap();
    let input = |t, gear| drive_store_input(&source, &vehicle, &sample(t, gear));
    let mut missing = input(8750, "D");
    missing.payload["fields"]["drive_state"]["latitude"] = serde_json::Value::Null;
    missing.payload["fields"]["drive_state"]["est_lat"] = serde_json::Value::Null;
    // A missing timestamp just outside the age bound is still inside
    // the retained tail. Sparse delivery cannot extend the time limit.
    for (value, id) in [
        (input(999, "D"), 1),
        (input(8750, "P"), 1),
        (input(8750, "D"), 2),
        (input(8500, "D"), 1),
        (missing, 1),
    ] {
        assert_eq!(
            store
                .accept_stream_observation_and_lifecycle(&value, T0 + 9100, id)
                .unwrap(),
            StreamObservationResult::IgnoredDuplicate
        );
    }
    assert_eq!(open_position_rows(&store, &vehicle), 3);
    assert_eq!(
        store
            .load_lifecycle_state(vehicle.vehicle_id)
            .unwrap()
            .unwrap()
            .open_session_json,
        before.open_session_json
    );
    assert!(matches!(
        store
            .accept_stream_observation_and_lifecycle(&input(1000, "D"), T0 + 9100, 1)
            .unwrap(),
        StreamObservationResult::Committed { .. }
    ));
}

#[test]
fn reordered_stream_points_use_the_remaining_moving_tail_after_reopen() {
    use crate::lifecycle::drive_tests::{T0, frame};
    let temp = crate::private_tempdir().unwrap();
    let store = HubStore::initialize(temp.path()).unwrap();
    let (source, vehicle) = test_registered_vehicle(&store);
    let moving = |t: i64| {
        frame(
            t + 1,
            T0 + t,
            Some("D"),
            Some(35),
            10.0 + t as f64 / 1_000_000.0,
            Some(100.0 + t as f64 / 100_000.0),
        )
    };
    let samples: Vec<_> = (0..=72).map(|i| moving(i * 100)).collect();
    feed_stream_samples(&store, &source, &vehicle, &samples);
    let current = store
        .current_observations_for_vehicle(vehicle.vehicle_id)
        .unwrap();
    drop(store);
    let store = HubStore::open_existing(temp.path()).unwrap();
    let submit = |t| {
        store
            .accept_stream_observation_and_lifecycle(
                &drive_store_input(&source, &vehicle, &moving(t)),
                T0 + 7400,
                1,
            )
            .unwrap()
    };
    // The durable prefix already includes the first 800 ms. No retained
    // interval proves a missing sample at 750 ms, even within the time cap.
    assert_eq!(submit(750), StreamObservationResult::IgnoredDuplicate);
    for t in [2750, 1250, 1150] {
        assert!(
            matches!(submit(t), StreamObservationResult::Committed { .. }),
            "{t}"
        );
        assert_eq!(submit(t), StreamObservationResult::IgnoredDuplicate);
    }
    // Each repair advances the prefix when the tail is already full.
    assert_eq!(submit(950), StreamObservationResult::IgnoredDuplicate);
    assert_eq!(
        store.stream_watermark(vehicle.vehicle_id).unwrap(),
        Some(T0 + 7200)
    );
    assert_eq!(
        store
            .current_observations_for_vehicle(vehicle.vehicle_id)
            .unwrap(),
        current
    );
    assert_eq!(open_position_rows(&store, &vehicle), 76);
}

#[test]
fn moving_stream_can_fill_one_poll_interval_but_no_more_after_reopen() {
    use crate::lifecycle::drive_tests::{T0, driving, frame};
    let temp = crate::private_tempdir().unwrap();
    let store = HubStore::initialize(temp.path()).unwrap();
    let (source, vehicle) = test_registered_vehicle(&store);
    let moving = |t: i64| {
        frame(
            t + 1,
            T0 + t,
            Some("D"),
            Some(30),
            10.0 + t as f64 / 1_000_000.,
            Some(100. + t as f64 / 100_000.),
        )
    };
    let holes = [750, 1000, 7750, 8000];
    for n in 0..=64 {
        let at = n * 250;
        if at == 4000 {
            feed_owner_samples(
                &store,
                &source,
                &vehicle,
                &[driving(70, T0 + 3835, 10.004, Some(100.04))],
            );
        }
        if !holes.contains(&at) {
            feed_stream_samples(&store, &source, &vehicle, &[moving(at)]);
        }
    }
    let id = vehicle.vehicle_id;
    let before = store.current_observations_for_vehicle(id).unwrap();
    assert_eq!(open_position_rows(&store, &vehicle), 62);
    drop(store);
    let store = HubStore::open_existing(temp.path()).unwrap();
    let submit = |t| {
        store
            .accept_stream_observation_and_lifecycle(
                &drive_store_input(&source, &vehicle, &moving(t)),
                T0 + 17000,
                1,
            )
            .unwrap()
    };
    // The poll itself and a point more than fifteen seconds old cannot
    // be added. Holes at 8, 8.25 and exactly 15 seconds can still be filled.
    for t in [3835, 750] {
        assert_eq!(submit(t), StreamObservationResult::IgnoredDuplicate, "{t}");
    }
    for t in [8000, 7750, 1000] {
        assert!(
            matches!(submit(t), StreamObservationResult::Committed { .. }),
            "{t}"
        );
        assert_eq!(submit(t), StreamObservationResult::IgnoredDuplicate, "{t}");
    }
    assert_eq!(open_position_rows(&store, &vehicle), 65);
    assert_eq!(store.stream_watermark(id).unwrap(), Some(T0 + 16000));
    assert_eq!(store.current_observations_for_vehicle(id).unwrap(), before);
}

#[test]
fn reordered_stream_points_cross_only_confirmed_moving_polls() {
    use crate::lifecycle::drive_tests::{T0, driving, frame, parked};
    for variant in ["on time", "overtaken", "poll ahead", "parked"] {
        let temp = crate::private_tempdir().unwrap();
        let store = HubStore::initialize(temp.path()).unwrap();
        let (source, vehicle) = test_registered_vehicle(&store);
        let moving = |t: i64| {
            let mut sample = frame(
                t + 1,
                T0 + t,
                Some("D"),
                Some(30),
                10.0 + t as f64 / 1_000_000.0,
                Some(100.0 + t as f64 / 100_000.0),
            );
            let height = match t {
                250 | 1250 => 120,
                500 => 90,
                750 => 130,
                _ => 100,
            };
            sample.payload["fields"]["drive_state"]["elevation"] = serde_json::json!(height);
            sample
        };
        let push = |ts: &[i64]| {
            let samples = ts.iter().map(|&t| moving(t)).collect::<Vec<_>>();
            feed_stream_samples(&store, &source, &vehicle, &samples);
        };
        push(&[0, 250, 750]);
        let mut poll = if variant == "parked" {
            parked(4, T0 + 900, 10.001, Some(100.01))
        } else {
            driving(4, T0 + 900, 10.001, Some(100.01))
        };
        poll.payload["provider_raw_json"]["response"]["drive_state"]["elevation"] =
            serde_json::json!(110);
        if variant == "overtaken" {
            push(&[1000]);
        }
        feed_owner_samples(&store, &source, &vehicle, &[poll]);
        let ahead = variant == "poll ahead";
        if !ahead {
            if variant != "overtaken" {
                push(&[1000]);
            }
            push(&[1250]);
        }
        let newest = if ahead { 750 } else { 1250 };
        let points = if ahead { 4 } else { 6 };
        drop(store);
        let store = HubStore::open_existing(temp.path()).unwrap();
        let submit = |t| {
            store
                .accept_stream_observation_and_lifecycle(
                    &drive_store_input(&source, &vehicle, &moving(t)),
                    T0 + 1400,
                    1,
                )
                .unwrap()
        };
        let current = store
            .current_observations_for_vehicle(vehicle.vehicle_id)
            .unwrap();
        if variant == "parked" {
            assert_eq!(submit(500), StreamObservationResult::IgnoredDuplicate);
            continue;
        }
        assert_eq!(open_position_rows(&store, &vehicle), points, "{variant}");
        for t in [750, 900, 1000].into_iter().filter(|t| *t <= newest) {
            assert_eq!(
                submit(t),
                StreamObservationResult::IgnoredDuplicate,
                "{variant} {t}"
            );
        }
        assert!(
            matches!(submit(500), StreamObservationResult::Committed { .. }),
            "{variant}"
        );
        assert_eq!(submit(500), StreamObservationResult::IgnoredDuplicate);
        assert_eq!(
            store.stream_watermark(vehicle.vehicle_id).unwrap(),
            Some(T0 + newest)
        );
        assert_eq!(
            store
                .current_observations_for_vehicle(vehicle.vehicle_id)
                .unwrap(),
            current
        );
        assert_eq!(open_position_rows(&store, &vehicle), points + 1);
        let record = store
            .load_lifecycle_state(vehicle.vehicle_id)
            .unwrap()
            .unwrap();
        let open = crate::lifecycle::OpenSessionState::decode(&record.open_session_json)
            .unwrap()
            .open_drive
            .unwrap();
        assert_eq!(
            (open.elevation_ascent, open.elevation_descent),
            if ahead { (60, 50) } else { (80, 60) },
            "{variant}"
        );
        // An older poll must still be refused, even with an empty stream slot.
        feed_owner_samples(
            &store,
            &source,
            &vehicle,
            &[driving(8, T0 + 400, 10.001, Some(100.0))],
        );
        assert_eq!(
            open_position_rows(&store, &vehicle),
            points + 1,
            "{variant}"
        );
    }
}

#[test]
fn stream_writer_reports_only_a_durable_session_close() {
    use crate::lifecycle::drive_tests::{T0, frame};
    let temp = crate::private_tempdir().unwrap();
    let store = HubStore::initialize(temp.path()).unwrap();
    let (source, vehicle) = test_registered_vehicle(&store);
    let mut writer = store.stream_observation_writer().unwrap();
    let input = |n, t, gear, speed, lat, odo| {
        drive_store_input(
            &source,
            &vehicle,
            &frame(n, T0 + t, Some(gear), Some(speed), lat, Some(odo)),
        )
    };
    for reading in [
        input(1, 0, "D", 35, 10.0, 100.0),
        input(2, 8000, "D", 35, 10.001, 100.08),
        input(3, 16000, "D", 35, 10.002, 100.16),
    ] {
        writer.accept(&reading, T0 + 17000, 1).unwrap();
        assert!(!writer.last_commit_closed_session());
    }
    let end = input(4, 18000, "P", 0, 10.002, 100.16);
    store.inject_stream_fault(StreamFaultPoint::Commit);
    assert!(writer.accept(&end, T0 + 18001, 1).is_err());
    assert!(!writer.last_commit_closed_session());
    assert!(
        store
            .materialised_history(vehicle.vehicle_id)
            .unwrap()
            .drives
            .is_empty()
    );
    writer.accept(&end, T0 + 18002, 1).unwrap();
    assert!(writer.last_commit_closed_session());
    assert_eq!(
        store
            .materialised_history(vehicle.vehicle_id)
            .unwrap()
            .drives
            .len(),
        1
    );
    assert_eq!(
        writer.accept(&end, T0 + 18003, 1).unwrap(),
        StreamObservationResult::IgnoredDuplicate
    );
    assert!(!writer.last_commit_closed_session());
}

#[test]
fn reordered_stream_points_rollback_before_a_single_retry() {
    use crate::lifecycle::drive_tests::{T0, frame};
    for point in [
        StreamFaultPoint::RawInsert,
        StreamFaultPoint::LifecycleWrite,
        StreamFaultPoint::WatermarkUpdate,
        StreamFaultPoint::Commit,
    ] {
        let temp = crate::private_tempdir().unwrap();
        let store = HubStore::initialize(temp.path()).unwrap();
        let (source, vehicle) = test_registered_vehicle(&store);
        let sample = |t| frame(t + 1, T0 + t, Some("D"), Some(35), 10.002, Some(100.1));
        feed_stream_samples(&store, &source, &vehicle, &[sample(0), sample(750)]);
        let late = drive_store_input(&source, &vehicle, &sample(250));
        store.inject_stream_fault(point);
        assert!(
            store
                .accept_stream_observation_and_lifecycle(&late, T0 + 900, 1)
                .is_err()
        );
        drop(store);
        let store = HubStore::open_existing(temp.path()).unwrap();
        assert_eq!(open_position_rows(&store, &vehicle), 2);
        assert_eq!(
            store.stream_watermark(vehicle.vehicle_id).unwrap(),
            Some(T0 + 750)
        );
        assert!(matches!(
            store
                .accept_stream_observation_and_lifecycle(&late, T0 + 1000, 1)
                .unwrap(),
            StreamObservationResult::Committed { .. }
        ));
        assert_eq!(open_position_rows(&store, &vehicle), 3);
        assert_eq!(
            store
                .accept_stream_observation_and_lifecycle(&late, T0 + 1001, 1)
                .unwrap(),
            StreamObservationResult::IgnoredDuplicate
        );
    }
}

#[test]
fn a_stream_position_overtaken_by_a_newer_poll_survives_restart_and_close() {
    use crate::lifecycle::drive_tests::{T0, driving, frame, parked};
    let temp = crate::private_tempdir().expect("tempdir");
    let store = HubStore::initialize(temp.path()).expect("store");
    let (source, vehicle) = test_registered_vehicle(&store);
    // The stream stays ordered. The poll commits 11 ms ahead of the queued
    // frame, after both have independently observed the same moving car.
    let first = frame(1, T0, Some("D"), Some(30), 10.0, Some(100.0));
    let poll = driving(2, T0 + 30_011, 10.003, Some(100.25));
    let queued = frame(3, T0 + 30_000, Some("D"), Some(35), 10.002, Some(100.249));
    feed_stream_samples(&store, &source, &vehicle, &[first]);
    feed_owner_samples(&store, &source, &vehicle, &[poll]);
    let late = drive_store_input(&source, &vehicle, &queued);
    assert!(matches!(
        store
            .accept_stream_observation_and_lifecycle(&late, T0 + 30_120, 1)
            .unwrap(),
        StreamObservationResult::Committed { .. }
    ));
    drop(store);
    let store = HubStore::open_existing(temp.path()).expect("reopen");
    assert!(matches!(
        store
            .accept_stream_observation_and_lifecycle(&late, T0 + 30_300, 1)
            .unwrap(),
        StreamObservationResult::IgnoredDuplicate
    ));
    let stop = parked(4, T0 + 60_000, 10.006, Some(100.5));
    feed_owner_samples(&store, &source, &vehicle, &[stop]);
    let history = store
        .materialised_history(vehicle.vehicle_id)
        .expect("history");
    assert_eq!(history.drives.len(), 1);
    let drive = &history.drives[0];
    let mut stamps = history
        .positions
        .iter()
        .map(|p| {
            assert_eq!(p.drive_id, Some(drive.id));
            p.date_ms - T0
        })
        .collect::<Vec<_>>();
    stamps.sort_unstable();
    assert_eq!(stamps, [0, 30_000, 30_011, 60_000]);
    let retained = history
        .positions
        .iter()
        .find(|p| p.date_ms == queued.observed_at_ms)
        .unwrap();
    assert_eq!(retained.latitude, 10.002);
    assert_eq!(retained.battery_level, Some(80));
    assert_eq!(drive.start_date_ms, T0);
    assert_eq!(drive.end_date_ms, T0 + 60_000);
    assert_eq!(drive.speed_max, retained.speed);
    assert_eq!(open_position_rows(&store, &vehicle), 0);
}

#[test]
fn replay_after_moving_polls_is_durable_across_both_restarts() {
    use crate::lifecycle::drive_tests::{T0, driving, frame, parked};
    let temp = crate::private_tempdir().expect("tempdir");
    let store = HubStore::initialize(temp.path()).expect("store");
    let (source, vehicle) = test_registered_vehicle(&store);
    let first = frame(1, T0, Some("D"), Some(30), 10.0, Some(100.0));
    let queued = frame(2, T0 + 250, Some("D"), Some(35), 10.0001, Some(100.01));
    feed_stream_samples(&store, &source, &vehicle, &[first]);
    // Restored polling can get ahead of stream replay by several samples.
    drop(store);
    let store = HubStore::open_existing(temp.path()).expect("first restart");
    feed_owner_samples(
        &store,
        &source,
        &vehicle,
        &[
            driving(3, T0 + 11_500, 10.001, Some(100.1)),
            driving(4, T0 + 13_000, 10.002, Some(100.2)),
            driving(5, T0 + 14_500, 10.003, Some(100.3)),
        ],
    );
    let late = drive_store_input(&source, &vehicle, &queued);
    assert!(matches!(
        store
            .accept_stream_observation_and_lifecycle(&late, T0 + 14_600, 1)
            .unwrap(),
        StreamObservationResult::Committed { .. }
    ));
    assert_eq!(open_position_rows(&store, &vehicle), 5);
    drop(store);
    let store = HubStore::open_existing(temp.path()).expect("second restart");
    assert!(matches!(
        store
            .accept_stream_observation_and_lifecycle(&late, T0 + 14_700, 1)
            .unwrap(),
        StreamObservationResult::IgnoredDuplicate
    ));
    let stop = parked(6, T0 + 60_000, 10.006, Some(100.5));
    feed_owner_samples(&store, &source, &vehicle, &[stop]);
    drop(store);
    let store = HubStore::open_existing(temp.path()).expect("closed drive");
    let history = store.materialised_history(vehicle.vehicle_id).unwrap();
    assert_eq!(history.drives.len(), 1);
    let drive = &history.drives[0];
    let mut positions = history.positions.iter().collect::<Vec<_>>();
    positions.sort_unstable_by_key(|p| p.date_ms);
    assert_eq!(
        positions.iter().map(|p| p.date_ms - T0).collect::<Vec<_>>(),
        [0, 250, 11_500, 13_000, 14_500, 60_000]
    );
    assert!(positions.iter().all(|p| p.drive_id == Some(drive.id)));
    assert_eq!(positions[1].latitude, 10.0001);
    assert_eq!(drive.speed_max, positions[1].speed);
    assert_eq!(drive.end_date_ms, T0 + 60_000);
    assert_eq!(open_position_rows(&store, &vehicle), 0);
}

#[test]
fn continuous_recorder_exposes_unaccounted_parked_movement_across_restart_without_making_a_trip() {
    use crate::lifecycle::drive_tests::{T0, driving, frame, parked};
    let (temporary, store) = cs_store();
    let (source, car) = test_registered_vehicle(&store);
    let other = store
        .register_vehicle(&VehicleDescriptor::new(source.source_id, "another"), 1002)
        .unwrap();
    let first = car.vehicle_id;
    let second = other.vehicle_id;
    cs_write(
        &store,
        &CollectorRowsWrite {
            now_ms: CS_W0,
            account: Some(cs_account("collecting", "collecting")),
            vehicles: vec![
                cs_vehicle_row(first, "online", "none", "fixture"),
                cs_vehicle_row(second, "asleep", "none", "fixture"),
            ],
            ..Default::default()
        },
    );
    let timing = RecorderTiming {
        cadence: crate::config::CollectorConfig::default().cadence().unwrap(),
        owner_wire: true,
    };
    let report = |store: &HubStore, vehicle| {
        let status = store
            .read_recorder_progress(timing, T0 + 500_000, true)
            .unwrap();
        let v = status
            .vehicles
            .iter()
            .find(|v| v.vehicle_id == vehicle)
            .unwrap();
        serde_json::to_value(v).unwrap()["unaccountedMovement"].clone()
    };
    let first_park = parked(1, T0, 10.0, Some(1000.0));
    for v in [&car, &other] {
        feed_owner_samples(&store, &source, v, std::slice::from_ref(&first_park));
        // Rounding on a sparse stream alone does not establish movement.
        feed_stream_samples(
            &store,
            &source,
            v,
            &[frame(
                2,
                T0 + 10_000,
                Some("P"),
                Some(0),
                10.0,
                Some(1000.1),
            )],
        );
        assert!(report(&store, v.vehicle_id).is_null());
    }
    drop(store);
    let store = HubStore::initialize(temporary.path()).unwrap();
    let at = T0 + 330_401;
    let arrived = parked(3, at, 10.001, Some(1000.066667));
    feed_owner_samples(&store, &source, &car, std::slice::from_ref(&arrived));
    feed_owner_samples(
        &store,
        &source,
        &other,
        &[parked(3, at, 10.0, Some(1000.0))],
    );
    assert!(store.materialised_history(first).unwrap().drives.is_empty());
    let expected = serde_json::json!({"count":1,"previousAtMs":T0,"observedAtMs":at});
    assert_eq!(report(&store, first), expected);
    assert!(report(&store, second).is_null());
    // Redelivery, a late full reading and an ordinary drive do not
    // erase the old interval or add a spurious new one.
    feed_owner_samples(
        &store,
        &source,
        &car,
        &[
            arrived,
            parked(4, T0 + 200_000, 10.005, Some(1002.0)),
            driving(5, at + 30_000, 10.002, Some(1000.1)),
            parked(6, at + 60_000, 10.01, Some(1000.7)),
            parked(7, at + 80_000, 10.01, Some(1000.7)),
        ],
    );
    drop(store);
    let store = HubStore::initialize(temporary.path()).unwrap();
    assert_eq!(store.materialised_history(first).unwrap().drives.len(), 1);
    assert_eq!(report(&store, first), expected);
    feed_owner_samples(
        &store,
        &source,
        &car,
        &[parked(8, at + 110_000, 10.02, Some(1001.0))],
    );
    assert_eq!(
        report(&store, first),
        serde_json::json!({"count":2,"previousAtMs":at+80_000,"observedAtMs":at+110_000})
    );
    assert!(report(&store, second).is_null());
}

#[cfg(target_os = "linux")]
#[test]
fn continuous_recorder_keeps_the_observed_end_of_a_short_trip_after_long_sleep() {
    use crate::lifecycle::drive_tests::{T0, driving, frame, parked};
    let directory = crate::private_tempdir().unwrap();
    let store = HubStore::initialize(directory.path())
        .unwrap()
        .for_recording_run(true);
    let (source, car) = test_registered_vehicle(&store);
    let first = T0 + 618_374;
    feed_owner_samples(
        &store,
        &source,
        &car,
        &[
            parked(1, T0, 10.0, Some(1000.0)),
            driving(2, first, 10.000496, Some(1000.035417)),
        ],
    );
    feed_stream_samples(
        &store,
        &source,
        &car,
        &[frame(
            3,
            first + 731,
            Some("D"),
            Some(30),
            10.000583,
            Some(1000.041667),
        )],
    );
    assert_eq!(open_position_rows(&store, &car), 2);
    drop(store);
    let store = HubStore::initialize(directory.path())
        .unwrap()
        .for_recording_run(true);
    let stop = first + 3_730;
    feed_stream_samples(
        &store,
        &source,
        &car,
        &[
            frame(
                4,
                first + 2100,
                Some("D"),
                Some(30),
                10.00076,
                Some(1000.054167),
            ),
            frame(5, stop, Some("P"), Some(0), 10.000933, Some(1000.066667)),
        ],
    );
    let rows = store.materialised_history(car.vehicle_id).unwrap();
    assert_eq!(
        rows.drives.len(),
        1,
        "the observed 50 m disappeared after a long sleep"
    );
    let saved = &rows.drives[0];
    assert_eq!((saved.start_date_ms, saved.end_date_ms), (first, stop));
    assert!((saved.distance_km.unwrap() - 0.03125 * 1.609344).abs() < 1.0e-6);
    assert_eq!(
        rows.positions
            .iter()
            .filter(|p| p.drive_id == Some(saved.id))
            .count(),
        4
    );
    assert_eq!(open_position_rows(&store, &car), 0);
}

#[cfg(target_os = "linux")]
#[test]
fn continuous_recorder_uses_measured_trip_endpoints_without_counting_a_parked_lead() {
    use crate::lifecycle::drive_tests::{T0, driving, parked};
    for (always, delta, keep) in [
        (true, 0.006, false),
        (true, 0.0063, true),
        (false, 0.0063, false),
        (true, 0.0, false),
    ] {
        let directory = crate::private_tempdir().unwrap();
        let store = HubStore::initialize(directory.path())
            .unwrap()
            .for_recording_run(always);
        let (source, car) = test_registered_vehicle(&store);
        feed_owner_samples(
            &store,
            &source,
            &car,
            &[
                parked(1, T0, 10.0, Some(1000.0)),
                driving(2, T0 + 10_000, 10.0002, Some(1000.02)),
                parked(3, T0 + 12_000, 10.0003, Some(1000.02 + delta)),
            ],
        );
        let rows = store.materialised_history(car.vehicle_id).unwrap();
        assert_eq!(
            rows.drives.len(),
            usize::from(keep),
            "mode {always}, miles {delta}"
        );
        assert_eq!(rows.positions.len(), 3);
    }
}

#[cfg(target_os = "linux")]
#[test]
fn continuous_recorder_warns_about_short_motion_without_inventing_a_parked_lead() {
    use crate::lifecycle::drive_tests::{T0, driving, parked};
    for (seen, miles, gap) in [
        (false, 0.006, false),
        (false, 0.0063, true),
        (false, 0.033333, true),
        (true, 0.033333, true),
    ] {
        let dir = crate::private_tempdir().unwrap();
        let store = HubStore::initialize(dir.path())
            .unwrap()
            .for_recording_run(true);
        let (source, car) = test_registered_vehicle(&store);
        let mut samples = vec![parked(1, T0, 10.0, Some(1000.0))];
        if seen {
            // A single moving observation in a four-second wake. Only
            // 3.35 m of the odometer advance follow that observation.
            samples.push(driving(2, T0 + 317_904, 10.00043, Some(1000.03125)));
        }
        samples.push(parked(3, T0 + 319_087, 10.00046, Some(1000.0 + miles)));
        feed_owner_samples(&store, &source, &car, &samples);
        assert!(
            store
                .materialised_history(car.vehicle_id)
                .unwrap()
                .drives
                .is_empty()
        );
        let record = store.load_lifecycle_state(car.vehicle_id).unwrap().unwrap();
        let state = crate::lifecycle::OpenSessionState::decode(&record.open_session_json).unwrap();
        assert_eq!(
            state
                .unaccounted_movement
                .map(|m| (m.count, m.previous_at_ms, m.observed_at_ms)),
            gap.then_some((1, T0, T0 + 319_087)),
            "seen {seen}, miles {miles}"
        );
    }
}

#[cfg(target_os = "linux")]
#[test]
fn continuous_recorder_uses_a_recent_parked_odometer_without_adding_an_early_point() {
    use crate::lifecycle::drive_tests::{T0, driving, parked};
    let directory = crate::private_tempdir().unwrap();
    let store = HubStore::initialize(directory.path())
        .unwrap()
        .for_recording_run(true);
    let (source, car) = test_registered_vehicle(&store);
    let first = T0 + 114_000;
    let stop = first + 3_000;
    feed_owner_samples(
        &store,
        &source,
        &car,
        &[
            parked(1, T0, 10.0, Some(1000.0)),
            driving(2, first, 10.0002, Some(1000.015)),
            parked(3, stop, 10.00046, Some(1000.033333)),
        ],
    );
    let rows = store.materialised_history(car.vehicle_id).unwrap();
    assert_eq!(rows.drives.len(), 1);
    let drive = &rows.drives[0];
    assert_eq!((drive.start_date_ms, drive.end_date_ms), (first, stop));
    let mut times = rows
        .positions
        .iter()
        .filter(|p| p.drive_id == Some(drive.id))
        .map(|p| p.date_ms)
        .collect::<Vec<_>>();
    times.sort_unstable();
    assert_eq!(times, [first, stop]);
    // A valid parked origin contributes the same measured distance
    // as it would for a longer trip. No earlier route point is known.
    assert!(
        (drive.distance_km.unwrap() - 0.033333 * 1.609344).abs() < 1.0e-6,
        "{:?}",
        drive.distance_km
    );
}

#[cfg(target_os = "linux")]
#[test]
fn continuous_recorder_reports_travel_before_the_first_point_when_the_parked_reading_expired() {
    use crate::lifecycle::drive_tests::{T0, driving, frame, parked};
    for (delay, lead, coarse, expected) in [
        (615_815, 0.014583, false, true),
        (615_815, 0.006, false, false),
        (615_815, 0.0, false, false),
        (615_815, 0.1, true, false),
        (314_815, 0.014583, false, false),
    ] {
        let directory = crate::private_tempdir().unwrap();
        let store = HubStore::initialize(directory.path())
            .unwrap()
            .for_recording_run(true);
        let (source, car) = test_registered_vehicle(&store);
        let first = T0 + delay;
        let latest = first + 6_399;
        feed_owner_samples(&store, &source, &car, &[parked(1, T0, 10.0, Some(1000.0))]);
        if coarse {
            feed_stream_samples(
                &store,
                &source,
                &car,
                &[frame(
                    2,
                    first,
                    Some("D"),
                    Some(30),
                    10.0002,
                    Some(1000.0 + lead),
                )],
            );
        } else {
            let opening = driving(2, first, 10.0002, Some(1000.0 + lead));
            feed_owner_samples(&store, &source, &car, &[opening.clone(), opening]);
        }
        drop(store);
        let store = HubStore::initialize(directory.path())
            .unwrap()
            .for_recording_run(true);
        feed_owner_samples(
            &store,
            &source,
            &car,
            &[
                parked(3, latest, 10.0009, Some(1000.0 + lead + 0.052084)),
                parked(4, latest + 15_000, 10.0009, Some(1000.0 + lead + 0.052084)),
            ],
        );
        let saved = store.load_lifecycle_state(car.vehicle_id).unwrap().unwrap();
        let state = crate::lifecycle::OpenSessionState::decode(&saved.open_session_json).unwrap();
        assert_eq!(
            state
                .unaccounted_movement
                .map(|m| (m.count, m.previous_at_ms, m.observed_at_ms)),
            expected.then_some((1, T0, first)),
            "delay {delay}, lead {lead}, coarse {coarse}"
        );
        if !coarse {
            let history = store.materialised_history(car.vehicle_id).unwrap();
            assert_eq!(history.drives.len(), 1);
            let drive = &history.drives[0];
            assert_eq!((drive.start_date_ms, drive.end_date_ms), (first, latest));
            let miles = 0.052084 + if delay < 600_000 { lead } else { 0.0 };
            assert!((drive.distance_km.unwrap() - miles * 1.609344).abs() < 1.0e-6);
        }
    }
}

#[cfg(target_os = "linux")]
#[test]
fn continuous_recorder_recognises_repeated_motion_when_only_the_tail_is_visible() {
    use crate::lifecycle::drive_tests::{T0, frame, full, parked};
    // Three seconds at 30 mph (two moving readings in the last 183 ms),
    // and six at 5 mph. The earlier park is never a new route point.
    for (case, first_mi, second_mi, stop_mi, delay, expected) in [
        ("late", 0.022917, 0.022917, 0.025, 117_817, true),
        ("slow", 0.003125, 0.003472, 0.008333, 124_109, true),
        ("expired", 0.022917, 0.022917, 0.025, 612_817, false),
        ("no advance", 0.022917, 0.022917, 0.022917, 117_817, false),
        ("same place", 0.022917, 0.022917, 0.025, 117_817, false),
        ("rounded only", 0.022917, 0.022917, 0.025, 117_817, false),
        ("one moving", 0.022917, 0.022917, 0.025, 117_817, false),
        ("below ten", 0.003125, 0.003472, 0.006, 124_109, false),
    ] {
        let directory = crate::private_tempdir().unwrap();
        let store = HubStore::initialize(directory.path())
            .unwrap()
            .for_recording_run(true);
        let (source, car) = test_registered_vehicle(&store);
        let first = T0 + delay;
        let speed = if case == "slow" { 5 } else { 30 };
        let end = first + if speed == 5 { 4_000 } else { 250 };
        let lat = |miles: f64| {
            if case == "same place" {
                10.0
            } else {
                10.0 + miles * 0.014
            }
        };
        feed_owner_samples(&store, &source, &car, &[parked(1, T0, 10.0, Some(1000.0))]);
        feed_stream_samples(
            &store,
            &source,
            &car,
            &[frame(
                2,
                first,
                Some("D"),
                Some(speed),
                lat(first_mi),
                Some(1000.0 + first_mi),
            )],
        );
        drop(store);
        let store = HubStore::initialize(directory.path())
            .unwrap()
            .for_recording_run(true);
        if case == "rounded only" {
            feed_stream_samples(
                &store,
                &source,
                &car,
                &[frame(
                    3,
                    first + 87,
                    Some("D"),
                    Some(speed),
                    lat(second_mi),
                    Some(1000.0 + second_mi),
                )],
            );
        } else if case != "one moving" {
            let reading = full(
                3,
                first + 87,
                serde_json::json!("D"),
                serde_json::json!(speed),
                lat(second_mi),
                Some(1000.0 + second_mi),
                None,
            );
            feed_owner_samples(&store, &source, &car, &[reading.clone(), reading]);
        }
        feed_stream_samples(
            &store,
            &source,
            &car,
            &[frame(
                4,
                end,
                Some("P"),
                Some(0),
                lat(stop_mi),
                Some(1000.0 + stop_mi),
            )],
        );
        let rows = store.materialised_history(car.vehicle_id).unwrap();
        assert_eq!(rows.drives.len(), usize::from(expected), "{case}");
        if expected {
            let drive = &rows.drives[0];
            assert_eq!((drive.start_date_ms, drive.end_date_ms), (first, end));
            assert!((drive.distance_km.unwrap() - stop_mi * 1.609344).abs() < 1.0e-6);
            assert_eq!(
                rows.positions
                    .iter()
                    .filter(|p| p.drive_id == Some(drive.id))
                    .count(),
                3
            );
        }
    }
}
