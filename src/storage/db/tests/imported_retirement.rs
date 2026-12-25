// SPDX-License-Identifier: AGPL-3.0-only

// What the start of always-on recording takes as proof that an inherited open
// drive or charge has ended in the source, and that one car's bad state does
// not stop the start. Synthetic data only.

/// Seeds charge 7, stores a history row for it, adds a Hub sample if asked,
/// starts always-on recording and reports whether the charge is still open.
fn charge_stays_open_at_start(row_start: Option<i64>, row_end: Option<i64>, hub_sample: bool) -> bool {
    seeded_charge_stays_open_at_start(0, row_start, row_end, hub_sample)
}

/// The same, with the first sample moved to `early_ms` before the start of the
/// charging process.
fn seeded_charge_stays_open_at_start(
    early_ms: i64,
    row_start: Option<i64>,
    row_end: Option<i64>,
    hub_sample: bool,
) -> bool {
    let start = COST_T0 - COST_HOUR;
    let (_directory, store, source, vehicle) = watermark_store("retirement");
    let mut session = imported_open_session(start);
    session.charge_samples[0].date_ms -= early_ms;
    store
        .seed_imported_open_session(source.source_id, vehicle.vehicle_id, 1, &session, start)
        .expect("seed");
    let connection = store.open().expect("connection");
    if let Some(row_start) = row_start {
        connection
            .execute(
                "INSERT INTO materialised_charges(vehicle_id, charge_id, car_id, charge_json) VALUES (?1, 7, 1, ?2)",
                params![
                    vehicle.vehicle_id.to_string(),
                    serde_json::json!({"start_date_ms": row_start, "end_date_ms": row_end}).to_string()
                ],
            )
            .expect("history row");
    }
    if hub_sample {
        connection
            .execute(
                "INSERT INTO lifecycle_open_rows(
                    source_id, source_table, source_row_id, vehicle_id, car_id, domain, parent_source_row_id, row_json
                 ) VALUES (?1, 'charges', ?2, ?3, 1, 'charge_sample', 7, ?4)",
                params![
                    source.source_id.to_string(),
                    crate::db::hub_ids::HUB_ID_BASE,
                    vehicle.vehicle_id.to_string(),
                    serde_json::json!({"timestamp_ms": start + COST_MIN}).to_string()
                ],
            )
            .expect("Hub sample");
    }
    begin_always_on_era(&connection, COST_T0).expect("always-on start");
    // A restart checks again and changes nothing more.
    begin_always_on_era(&connection, COST_T0 + COST_MIN).expect("restart");
    let record = store.load_lifecycle_state(vehicle.vehicle_id).unwrap().expect("state");
    let open = crate::lifecycle::OpenSessionState::decode(&record.open_session_json).expect("decode").open_charge;
    let samples: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM lifecycle_open_rows WHERE domain IN ('charge', 'charge_sample')",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(samples > 0, open.is_some(), "the rows go with the session");
    open.is_some()
}

#[test]
fn retirement_at_start_takes_only_the_finished_row_of_the_same_charge() {
    let start = COST_T0 - COST_HOUR;
    let end = Some(start + 30 * COST_MIN);
    assert!(!charge_stays_open_at_start(Some(start), end, false));
    assert!(charge_stays_open_at_start(None, None, false), "no history row");
    assert!(charge_stays_open_at_start(Some(start), None, false), "a row that is still open");
    assert!(charge_stays_open_at_start(Some(start - COST_MIN), end, false), "another charge with this ID");
    assert!(
        charge_stays_open_at_start(Some(start), Some(start + COST_MIN), false),
        "a row that ends before the newest inherited sample"
    );
}

/// The history starts a charge at its first sample when that is earlier than
/// the start of its charging process.
#[test]
fn retirement_at_start_knows_a_charge_that_starts_at_an_earlier_sample() {
    let start = COST_T0 - COST_HOUR;
    let end = Some(start + 30 * COST_MIN);
    assert!(!seeded_charge_stays_open_at_start(COST_MIN, Some(start - COST_MIN), end, false));
    // Only the start the projection gives: nothing merely near it.
    assert!(seeded_charge_stays_open_at_start(COST_MIN, Some(start - 2 * COST_MIN), end, false));
    // An ID used again days later is left to a refresh.
    let later = start + 3 * 24 * COST_HOUR;
    assert!(seeded_charge_stays_open_at_start(COST_MIN, Some(later), Some(later + 30 * COST_MIN), false));
}

#[test]
fn retirement_never_takes_a_charge_the_hub_has_collected_for() {
    let start = COST_T0 - COST_HOUR;
    assert!(charge_stays_open_at_start(Some(start), Some(start + 30 * COST_MIN), true));
}

#[test]
fn retirement_keeps_a_drive_a_window_closed_and_an_import_inherited_again() {
    let start = COST_T0 - COST_HOUR;
    let (_directory, store, source, vehicle) = watermark_store("retirement-window");
    // An open drive with a position a minute, as a full import inherits it.
    let session = |positions: i64| crate::source_db_projection::SourceDbOpenSession {
        car_id: 1,
        drive: Some(
            serde_json::from_value(serde_json::json!({"id": 90, "car_id": 1, "start_date_ms": start}))
                .expect("source open drive"),
        ),
        drive_positions: (0..positions)
            .map(|minute| {
                serde_json::from_value(serde_json::json!({
                    "id": 900 + minute, "car_id": 1, "drive_id": 90,
                    "date_ms": start + minute * COST_MIN, "latitude": 47.5, "longitude": 19.0
                }))
                .expect("source open position")
            })
            .collect(),
        ..Default::default()
    };
    let seed = |positions: i64| {
        store
            .seed_imported_open_session(source.source_id, vehicle.vehicle_id, 1, &session(positions), start)
            .expect("seed");
    };
    seed(3);
    let connection = store.open().expect("connection");
    assert!(record_coverage_open(&connection, 1, "grant-1", start).expect("window open"));
    let window = WindowCoverage {
        seq: 1,
        grant_digest: "grant-1".to_owned(),
        opened_at_ms: start,
        closed_at_ms: start + 10 * COST_MIN,
        gaps: Vec::new(),
    };
    assert!(record_coverage_handback(&connection, &window).expect("window close"));
    let open_drive = || {
        let record = store.load_lifecycle_state(vehicle.vehicle_id).unwrap().expect("state");
        crate::lifecycle::OpenSessionState::decode(&record.open_session_json).expect("decode").open_drive
    };
    assert_eq!(open_drive(), None, "the window closed it");
    let closed: i64 = connection
        .query_row("SELECT COUNT(*) FROM materialised_drives WHERE drive_id = 90", [], |row| row.get(0))
        .unwrap();
    assert_eq!(closed, 1);

    seed(20);
    assert_eq!(open_drive().expect("inherited again").id, 90);
    begin_always_on_era(&connection, COST_T0).expect("always-on start");
    assert_eq!(open_drive().expect("the drive stays open").id, 90);
}

#[test]
fn retirement_at_start_passes_over_a_car_whose_state_does_not_decode() {
    let start = COST_T0 - COST_HOUR;
    let (_directory, store, source, good) = watermark_store("retirement-two-cars");
    let bad = store
        .register_vehicle(&VehicleDescriptor::new(source.source_id, "vehicle-import-two"), 1_002)
        .expect("second vehicle");
    for vehicle in [bad.vehicle_id, good.vehicle_id] {
        store
            .seed_imported_open_session(source.source_id, vehicle, 1, &imported_open_session(start), start)
            .expect("seed");
    }
    let connection = store.open().expect("connection");
    connection
        .execute(
            "UPDATE vehicle_lifecycle_state SET open_session_json = CAST('not a state' AS BLOB)
              WHERE vehicle_id = ?1",
            params![bad.vehicle_id.to_string()],
        )
        .expect("bad state");
    connection
        .execute(
            "INSERT INTO materialised_charges(vehicle_id, charge_id, car_id, charge_json) VALUES (?1, 7, 1, ?2)",
            params![
                good.vehicle_id.to_string(),
                serde_json::json!({"start_date_ms": start, "end_date_ms": start + 30 * COST_MIN}).to_string()
            ],
        )
        .expect("history row");

    begin_always_on_era(&connection, COST_T0).expect("always-on start");

    assert!(always_on_recorder_since(&connection).expect("recorder key").is_some());
    let record = store.load_lifecycle_state(good.vehicle_id).unwrap().expect("state");
    let state = crate::lifecycle::OpenSessionState::decode(&record.open_session_json).expect("decode");
    assert_eq!(state.open_charge, None, "the good car's charge is retired");
    // The bad car is left as it was.
    let kept: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM lifecycle_open_rows WHERE vehicle_id = ?1",
            params![bad.vehicle_id.to_string()],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(kept, 3);
}
