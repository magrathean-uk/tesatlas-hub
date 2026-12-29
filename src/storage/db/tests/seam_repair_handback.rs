// SPDX-License-Identifier: AGPL-3.0-only

//! M03-T20: the two findings of the Codex re-check of M03-T18. Promotion
//! decides the activity phase from the final open session, and a handback
//! closes the sessions still open at their last evidence through the
//! lifecycle, once. Fixtures come from the M03-T18 tests.

use super::seam_repair_store::*;
use super::*;
use crate::db::hub_ids::HUB_ID_BASE;
use crate::db::{WindowCoverage, record_coverage_handback, record_coverage_open, seal_restored_open_windows};

/// Publishes one import successor whose staged open session is `session`,
/// with no completed drive, through the real publication path.
fn seam_repair_handback_publish_session(
    store: &HubStore,
    vehicle: &VehicleRecord,
    binding: &ProjectionBinding,
    car: &ProjectionCar,
    session: &SourceDbOpenSession,
) -> Result<(), StoreError> {
    let run_id = store
        .begin_import_generation(
            binding.account_id,
            vehicle.vehicle_id,
            binding.selected_car_id,
            3_000,
        )
        .expect("successor generation");
    store
        .stage_import_generation_session(run_id, session)
        .expect("successor session");
    let prior = store
        .source_db_import_projection_state_lookup(
            vehicle.vehicle_id,
            binding.account_id,
            binding.selected_car_id,
        )
        .expect("prior state");
    let state = create_direct_import_projection_state(store, run_id, 64);
    let mut capture = crate::import_projection_state::SourceDbProjectionStateCapture::for_successor(
        state,
        Box::new(prior),
    );
    capture.record_car(car).expect("capture car");
    capture.seal().expect("seal successor state");
    let state = capture.into_state();
    let lineage = store
        .lineage_manifest_for_vehicle(vehicle.vehicle_id)
        .expect("lineage")
        .expect("published lineage");
    let delta = imported_typed_delta(store, binding, &lineage);
    store.finalize_import_generation_delta_successors_with_projection_state_and_materialisation(
        run_id,
        binding.account_id,
        vehicle.vehicle_id,
        binding.selected_car_id,
        3_000,
        std::slice::from_ref(&delta),
        &import_delta_test_cursor_key(),
        &import_delta_test_cursor(binding, delta.to_sequence),
        Sha256Digest::of_bytes(format!("seam-handback-{run_id}").as_bytes()),
        &[],
        &state,
        car,
        &[],
    )
}

/// The lifecycle record of the vehicle and its decoded open session.
fn seam_repair_handback_lifecycle(
    store: &HubStore,
    vehicle: &VehicleRecord,
) -> (LifecycleStateRecord, crate::lifecycle::OpenSessionState) {
    let record = store
        .load_lifecycle_state(vehicle.vehicle_id)
        .expect("lifecycle state")
        .expect("a lifecycle record");
    let state = crate::lifecycle::OpenSessionState::decode(&record.open_session_json).expect("decode");
    (record, state)
}

#[test]
fn seam_repair_handback_promotion_takes_the_phase_from_the_final_state() {
    let (_temporary, store, vehicle, binding, car) = seam_store();
    let car_id = binding.selected_car_id;
    // A Hub charge still open after the handback (a store handed back before
    // this repair, or a late local write DEC-097 allows), with 25 samples.
    seam_window(&store, 1, SEAM_T, Some(SEAM_T + 60 * SEAM_MINUTE));
    let samples = seam_repair_hub_samples(OPEN_CHARGE, SEAM_T + 30 * SEAM_MINUTE, 25);
    seam_repair_collect_open_charge(
        &store,
        &vehicle,
        car_id,
        OPEN_CHARGE,
        SEAM_T + 30 * SEAM_MINUTE,
        &samples,
    );
    // The import brings a newer open drive.
    let drive_start = SEAM_T + 70 * SEAM_MINUTE;
    let session = SourceDbOpenSession {
        car_id,
        drive: Some(
            serde_json::from_value(serde_json::json!({
                "id": 90, "car_id": car_id, "start_date_ms": drive_start
            }))
            .expect("source open drive"),
        ),
        drive_positions: (0..3)
            .map(|minute| {
                serde_json::from_value(serde_json::json!({
                    "id": 900 + minute, "car_id": car_id, "drive_id": 90,
                    "date_ms": drive_start + minute * SEAM_MINUTE,
                    "latitude": 47.5, "longitude": 19.0
                }))
                .expect("source open position")
            })
            .collect(),
        ..Default::default()
    };
    for round in ["publication", "replay"] {
        seam_repair_handback_publish_session(&store, &vehicle, &binding, &car, &session)
            .expect(round);
        let (record, state) = seam_repair_handback_lifecycle(&store, &vehicle);
        assert_eq!(
            state.open_drive.as_ref().map(|open| open.id),
            Some(90),
            "{round}: the source's newer open drive is adopted"
        );
        assert_eq!(
            state.open_charge.as_ref().map(|open| open.id),
            Some(OPEN_CHARGE),
            "{round}: the Hub's open charge is kept"
        );
        assert_eq!(
            state.phase,
            crate::lifecycle::VehiclePhase::Driving,
            "{round}: the persisted phase comes from the final open session"
        );
        let served = crate::current_state::build_current_vehicle_summary(
            vehicle.vehicle_id,
            &[],
            None,
            Some(&record),
            None,
            SEAM_T + 100 * SEAM_MINUTE,
            0,
        );
        assert_eq!(
            served.activity_state,
            Some(crate::current_state::ActivityState::Driving),
            "{round}: the served activity"
        );
        let open_rows = seam_repair_open_rows(&store, &vehicle);
        assert_eq!(
            open_rows
                .iter()
                .filter(|(_, domain, _)| domain == "charge_sample")
                .map(|(id, _, parent)| (*id, *parent))
                .collect::<Vec<_>>(),
            samples
                .iter()
                .map(|sample| (sample.id, Some(OPEN_CHARGE)))
                .collect::<Vec<_>>(),
            "{round}: every charge sample survives once"
        );
        assert!(seam_repair_stored_samples(&store, &vehicle).is_empty(), "{round}");
        assert_eq!(
            open_rows
                .iter()
                .filter(|(_, domain, _)| domain == "drive" || domain == "position")
                .count(),
            4,
            "{round}: the adopted drive and its positions are open rows once"
        );
    }
}

/// The kind of session open when coverage is handed back.
#[derive(Debug, Clone, Copy)]
enum SeamRepairHandbackSession {
    Drive,
    Charge,
}

/// How coverage is handed back.
#[derive(Debug, Clone, Copy)]
enum SeamRepairHandbackPath {
    /// The window's handback is recorded (expiry, operator close, mirror).
    Window,
    /// A store restored from a backup taken inside the window is sealed.
    Restore,
}

/// The Hub-range sync mutations of the vehicle: entity, id and operation.
fn seam_repair_handback_hub_journal(
    store: &HubStore,
    vehicle: &VehicleRecord,
) -> Vec<(String, i64, String)> {
    let mut journal: Vec<(String, i64, String)> = seam_repair_journal(store, vehicle)
        .into_iter()
        .filter(|(_, _, id, _, _)| *id >= HUB_ID_BASE)
        .map(|(_, entity, id, operation, _)| (entity, id, operation))
        .collect();
    journal.sort();
    journal
}

/// The lifecycle's observation cursor. The `handback` event is applied
/// through the ordinary intake, which prunes an observation once applied, so
/// the cursor is what records that the event was applied, and how often.
fn seam_repair_handback_cursor(store: &HubStore, vehicle: &VehicleRecord) -> i64 {
    seam_repair_handback_lifecycle(store, vehicle).0.last_observation_id
}

/// The stored charges: id, start and end.
fn seam_repair_handback_charges(store: &HubStore, vehicle: &VehicleRecord) -> Vec<(i64, i64, i64)> {
    seam_repair_charge_rows(store, vehicle)
        .into_iter()
        .map(|(id, json)| {
            let charge: serde_json::Value = serde_json::from_str(&json).expect("charge json");
            (
                id,
                charge["start_date_ms"].as_i64().expect("start"),
                charge["end_date_ms"].as_i64().expect("end"),
            )
        })
        .collect()
}

/// Hands back mid-drive or mid-charge, twice, and checks that the session is
/// closed at its last evidence with its children, journalled once; then two
/// later imports disjoint from it leave it as it is.
fn seam_repair_handback_scenario(session: SeamRepairHandbackSession, path: SeamRepairHandbackPath) {
    let test = format!("{session:?} {path:?}");
    let (_temporary, store, vehicle, binding, car) = seam_store();
    let car_id = binding.selected_car_id;
    let start_ms = SEAM_T + 30 * SEAM_MINUTE;
    match path {
        SeamRepairHandbackPath::Window => assert!(
            record_coverage_open(&store.open().expect("catalogue"), 1, "grant-1", SEAM_T)
                .expect("window open")
        ),
        SeamRepairHandbackPath::Restore => seam_window(&store, 1, SEAM_T, None),
    }
    // The Hub never collects again after this: 25 children a minute apart.
    let (children, last_ms) = match session {
        SeamRepairHandbackSession::Drive => {
            let positions = seam_repair_hub_positions(car_id, OPEN_DRIVE, start_ms, 25);
            seam_repair_collect_open_drive(&store, &vehicle, car_id, OPEN_DRIVE, start_ms, &positions);
            let children: Vec<(i64, i64)> = positions
                .iter()
                .map(|position| (position.id, position.date_ms))
                .collect();
            (children, positions.last().expect("positions").date_ms)
        }
        SeamRepairHandbackSession::Charge => {
            let samples = seam_repair_hub_samples(OPEN_CHARGE, start_ms, 25);
            seam_repair_collect_open_charge(&store, &vehicle, car_id, OPEN_CHARGE, start_ms, &samples);
            let children: Vec<(i64, i64)> = samples
                .iter()
                .map(|sample| (sample.id, sample.timestamp_ms))
                .collect();
            (children, samples.last().expect("samples").timestamp_ms)
        }
    };
    assert_eq!(seam_repair_open_rows(&store, &vehicle).len(), 25, "{test}");
    let window = WindowCoverage {
        seq: 1,
        grant_digest: "grant-1".to_owned(),
        opened_at_ms: SEAM_T,
        closed_at_ms: SEAM_T + 60 * SEAM_MINUTE,
        gaps: Vec::new(),
    };
    let stored = |round: &str| {
        match session {
            SeamRepairHandbackSession::Drive => {
                assert_eq!(
                    seam_stored_drives(&store, &vehicle)
                        .into_iter()
                        .filter(|(id, _, _)| *id >= HUB_ID_BASE)
                        .collect::<Vec<_>>(),
                    vec![(OPEN_DRIVE, start_ms, last_ms)],
                    "{test}, {round}: the drive is closed at its last fold"
                );
                assert_eq!(
                    seam_stored_positions(&store, &vehicle),
                    children
                        .iter()
                        .map(|(id, at)| (*id, Some(OPEN_DRIVE), *at))
                        .collect::<Vec<_>>(),
                    "{test}, {round}: every position is stored once, under its drive"
                );
            }
            SeamRepairHandbackSession::Charge => {
                assert_eq!(
                    seam_repair_handback_charges(&store, &vehicle),
                    vec![(OPEN_CHARGE, start_ms, last_ms)],
                    "{test}, {round}: the charge is closed at its newest sample"
                );
                assert_eq!(
                    seam_repair_stored_samples(&store, &vehicle),
                    children
                        .iter()
                        .map(|(id, at)| (*id, OPEN_CHARGE, *at))
                        .collect::<Vec<_>>(),
                    "{test}, {round}: every sample is stored once, under its charge"
                );
            }
        }
        assert_eq!(seam_repair_open_drive(&store, &vehicle), None, "{test}, {round}");
        assert_eq!(seam_repair_open_charge(&store, &vehicle), None, "{test}, {round}");
        assert!(seam_repair_open_rows(&store, &vehicle).is_empty(), "{test}, {round}: no open row is left");
    };
    let before = seam_repair_handback_cursor(&store, &vehicle);
    let mut handed_back = None;
    let (parent, child) = match session {
        SeamRepairHandbackSession::Drive => (("drive", OPEN_DRIVE), "position"),
        SeamRepairHandbackSession::Charge => (("charge", OPEN_CHARGE), "charge_sample"),
    };
    let mut expected: Vec<(String, i64, String)> = std::iter::once((parent.0.to_owned(), parent.1, "upsert".to_owned()))
        .chain(
            children
                .iter()
                .map(|(id, _)| (child.to_owned(), *id, "upsert".to_owned())),
        )
        .collect();
    expected.sort();
    for attempt in ["handback", "repeated handback"] {
        let connection = store.open().expect("catalogue");
        match path {
            SeamRepairHandbackPath::Window => {
                assert!(record_coverage_handback(&connection, &window).expect(attempt));
            }
            SeamRepairHandbackPath::Restore => {
                let sealed = seal_restored_open_windows(&connection, None).expect(attempt);
                assert_eq!(sealed, usize::from(attempt == "handback"), "{test}, {attempt}");
            }
        }
        stored(attempt);
        assert_eq!(
            seam_repair_handback_hub_journal(&store, &vehicle),
            expected,
            "{test}, {attempt}: the session and its children are journalled once"
        );
        let cursor = seam_repair_handback_cursor(&store, &vehicle);
        assert!(cursor > before, "{test}, {attempt}: the handback event was applied");
        assert_eq!(*handed_back.get_or_insert(cursor), cursor, "{test}, {attempt}: and only once");
    }
    // Later imports, disjoint from the handed-back session, repeatedly.
    for round in ["first import", "second import"] {
        match session {
            SeamRepairHandbackSession::Drive => seam_publish(
                &store,
                &vehicle,
                &binding,
                &car,
                &[seam_drive(71, car_id, SEAM_T + 90 * SEAM_MINUTE, SEAM_T + 120 * SEAM_MINUTE)],
                Vec::new(),
            ),
            SeamRepairHandbackSession::Charge => seam_repair_publish_charges(
                &store,
                &vehicle,
                &binding,
                &car,
                &[seam_repair_charge(71, car_id, SEAM_T + 90 * SEAM_MINUTE, SEAM_T + 120 * SEAM_MINUTE)],
            ),
        }
        .expect(round);
        stored(round);
        assert!(seam_links(&store, &vehicle).is_empty(), "{test}, {round}");
        assert!(seam_repair_charge_links(&store, &vehicle).is_empty(), "{test}, {round}");
        assert_eq!(
            seam_repair_handback_hub_journal(&store, &vehicle),
            expected,
            "{test}, {round}: nothing is journalled again"
        );
        assert_eq!(handed_back, Some(seam_repair_handback_cursor(&store, &vehicle)), "{test}, {round}");
    }
}

#[test]
fn seam_repair_handback_mid_drive_closes_once_at_its_last_evidence() {
    seam_repair_handback_scenario(SeamRepairHandbackSession::Drive, SeamRepairHandbackPath::Window);
}

#[test]
fn seam_repair_handback_mid_charge_closes_once_at_its_last_evidence() {
    seam_repair_handback_scenario(SeamRepairHandbackSession::Charge, SeamRepairHandbackPath::Window);
}

#[test]
fn seam_repair_handback_restore_closes_the_open_drive_once() {
    seam_repair_handback_scenario(SeamRepairHandbackSession::Drive, SeamRepairHandbackPath::Restore);
}

#[test]
fn seam_repair_handback_restore_closes_the_open_charge_once() {
    seam_repair_handback_scenario(SeamRepairHandbackSession::Charge, SeamRepairHandbackPath::Restore);
}

#[test]
fn seam_repair_handback_a_window_still_open_closes_nothing() {
    let (_temporary, store, vehicle, binding, car) = seam_store();
    let car_id = binding.selected_car_id;
    // The window running on this host, mid-drive.
    let connection = store.open().expect("catalogue");
    assert!(record_coverage_open(&connection, 2, "grant-2", SEAM_T).expect("window open"));
    let positions = seam_repair_hub_positions(car_id, OPEN_DRIVE, SEAM_T + 30 * SEAM_MINUTE, 25);
    seam_repair_collect_open_drive(
        &store,
        &vehicle,
        car_id,
        OPEN_DRIVE,
        SEAM_T + 30 * SEAM_MINUTE,
        &positions,
    );
    let open_rows = seam_repair_open_rows(&store, &vehicle);
    let cursor = seam_repair_handback_cursor(&store, &vehicle);
    let unchanged = |step: &str| {
        assert_eq!(seam_repair_open_drive(&store, &vehicle), Some(OPEN_DRIVE), "{step}");
        assert_eq!(seam_repair_open_rows(&store, &vehicle), open_rows, "{step}");
        assert!(seam_stored_drives(&store, &vehicle).is_empty(), "{step}");
        assert!(seam_repair_handback_hub_journal(&store, &vehicle).is_empty(), "{step}");
        assert_eq!(seam_repair_handback_cursor(&store, &vehicle), cursor, "{step}: no event applied");
    };
    // The running window is not sealed.
    assert_eq!(seal_restored_open_windows(&connection, Some((2, "grant-2"))).expect("seal"), 0);
    unchanged("the running window is left open");
    // A stale window of a restored backup is sealed, but the window running
    // here owns the open sessions.
    assert!(
        record_coverage_open(&connection, 1, "grant-1", SEAM_T - 120 * SEAM_MINUTE)
            .expect("stale window")
    );
    assert_eq!(seal_restored_open_windows(&connection, Some((2, "grant-2"))).expect("seal"), 1);
    unchanged("a stale window sealed while a window runs");
    // A publication refuses while a window is open in the store.
    assert!(matches!(
        seam_publish(&store, &vehicle, &binding, &car, &[], Vec::new()),
        Err(StoreError::ImportGenerationConflict)
    ));
    unchanged("a refused publication");
}

#[test]
fn always_on_handback_defers_only_the_vehicle_with_an_unappliable_observation() {
    let (dir, store, healthy, binding, _) = seam_store();
    let source = binding.account_id;
    let blocked = store
        .register_vehicle(&VehicleDescriptor::new(source, "blocked-drive"), SEAM_T)
        .unwrap();
    let connection = store.open().unwrap();
    begin_always_on_era(&connection, SEAM_T).unwrap();
    let start = SEAM_T + SEAM_MINUTE;
    let car = binding.selected_car_id;
    let samples = seam_repair_hub_samples(OPEN_CHARGE, start, 3);
    seam_repair_collect_open_charge(&store, &healthy, car, OPEN_CHARGE, start, &samples);

    // The next driving observation needs a position id. The handback event
    // alone would close this drive successfully without allocating one.
    let drive = crate::lifecycle::drive_tests::moving(1, start, 4);
    let mut step = crate::lifecycle::apply_samples(
        crate::lifecycle::OpenSessionState::new(),
        car + 1,
        &drive[..3],
    )
    .unwrap();
    step.state.next_position_id = hub_ids::HUB_ID_MAX + 1;
    store
        .commit_lifecycle_delta(&LifecycleCommit {
            vehicle_id: blocked.vehicle_id,
            car_id: car + 1,
            open_session_json: &step.state.encode().unwrap(),
            last_observation_id: step.state.last_observation_id,
            quarantined: step.quarantined,
            updated_at_ms: drive[2].observed_at_ms,
            delta: &step.delta,
        })
        .unwrap();
    let before = seam_repair_handback_lifecycle(&store, &blocked).0;
    let open_rows = seam_repair_open_rows(&store, &blocked);
    assert!(!open_rows.is_empty());
    let at = drive[3].observed_at_ms;
    let pending = store
        .append_observation(
            &ObservationInput {
                source_id: source,
                vehicle_id: blocked.vehicle_id,
                observed_at_ms: at,
                payload: drive[3].payload.clone(),
            },
            at,
        )
        .unwrap()
        .observation;
    assert!(pending.observation_id > before.last_observation_id);

    let log = dir.path().join("handback.log");
    let subscriber = tracing_subscriber::fmt()
        .without_time()
        .with_ansi(false)
        .with_max_level(tracing::Level::WARN)
        .with_writer(Mutex::new(File::create(&log).unwrap()))
        .finish();
    let end = at + SEAM_MINUTE;
    let report = tracing::subscriber::with_default(subscriber, || {
        end_always_on_recording(&connection, end).unwrap().unwrap()
    });
    let warnings = fs::read_to_string(log).unwrap();
    assert_eq!(warnings.matches("WARN").count(), 1, "{warnings}");
    assert!(!warnings.contains(&blocked.vehicle_id.to_string()), "{warnings}");
    assert!(!warnings.contains(&healthy.vehicle_id.to_string()), "{warnings}");
    assert!(warnings.contains("IdentifierExhausted"), "{warnings}");

    assert_eq!(report.sealed.len(), 1);
    assert_eq!(report.sealed[0].vehicle_id, healthy.vehicle_id.to_string());
    assert_eq!(report.sealed[0].until_ms, start + 2 * SEAM_MINUTE + 1);
    assert!(seam_repair_open_rows(&store, &healthy).is_empty());
    assert_eq!(seam_repair_stored_samples(&store, &healthy).len(), 3);
    assert!(!report.settled.contains_key(&blocked.vehicle_id.to_string()));
    assert_eq!(seam_repair_handback_lifecycle(&store, &blocked).0, before);
    assert_eq!(seam_repair_open_rows(&store, &blocked), open_rows);
    assert_eq!(
        store.observations_after_id_for_vehicle(blocked.vehicle_id, before.last_observation_id, 10).unwrap(),
        vec![pending],
        "the failed close left no synthetic event"
    );
    assert_eq!(always_on_recorder_since(&connection).unwrap(), None);
    assert_eq!(vehicle_coverage_frontier(&connection, &blocked.vehicle_id.to_string()).unwrap(), Some(end));
    assert!(end_always_on_recording(&connection, end + 1).unwrap().is_none());
    store.begin_import_generation(source, healthy.vehicle_id, car, end + 2).expect("imports resume");
}

#[test]
fn recorder_gap_deferred_drive_is_adopted_after_handback() {
    for legacy in [false, true] {
        deferred_after_handback(legacy);
    }
}

fn deferred_after_handback(legacy: bool) {
    let (_temporary, store, vehicle, binding, _car) = seam_store();
    let car_id = binding.selected_car_id;
    seam_window(&store, 1, SEAM_T, Some(SEAM_T + 60 * SEAM_MINUTE));
    let start = SEAM_T + 30 * SEAM_MINUTE;
    let positions = seam_repair_hub_positions(car_id, OPEN_DRIVE, start, 25);
    seam_repair_collect_open_drive(&store, &vehicle, car_id, OPEN_DRIVE, start, &positions);
    // The import brings a newer open drive.
    let drive_start = SEAM_T + 70 * SEAM_MINUTE;
    let session = SourceDbOpenSession {
        car_id,
        drive: Some(
            serde_json::from_value(serde_json::json!({
                "id": 90, "car_id": car_id, "start_date_ms": drive_start
            }))
            .expect("source open drive"),
        ),
        drive_positions: (0..3)
            .map(|minute| {
                serde_json::from_value(serde_json::json!({
                    "id": 900 + minute, "car_id": car_id, "drive_id": 90,
                    "date_ms": drive_start + minute * SEAM_MINUTE,
                    "latitude": 47.5, "longitude": 19.0
                }))
                .expect("source open position")
            })
            .collect(),
        ..Default::default()
    };
    let publish = || {
        let run = store
            .begin_import_generation(binding.account_id, vehicle.vehicle_id, car_id, 3_000)
            .unwrap();
        store
            .stage_import_generation_session(run, &session)
            .unwrap();
        store
            .promote_import_generation(run, binding.account_id, vehicle.vehicle_id, car_id, 3_000)
            .unwrap();
    };
    publish();
    assert_eq!(seam_repair_open_drive(&store, &vehicle), Some(OPEN_DRIVE));
    assert_eq!(seam_repair_open_rows(&store, &vehicle).len(), 25);
    if legacy {
        // A predecessor recorded the offered references despite keeping
        // the native parent and omitting all of drive 90's rows.
        let (_, mut state) = seam_repair_handback_lifecycle(&store, &vehicle);
        let refs = state.imported_open.as_mut().unwrap();
        refs.drive_source_row_id = Some(90);
        refs.drive_position_count = 3;
        store
            .open()
            .unwrap()
            .execute(
                "UPDATE vehicle_lifecycle_state SET open_session_json=?1 WHERE vehicle_id=?2",
                params![state.encode().unwrap(), vehicle.vehicle_id.to_string()],
            )
            .unwrap();
    }
    seam_window(&store, 2, SEAM_T + 61 * SEAM_MINUTE, None);
    assert_eq!(
        seal_restored_open_windows(&store.open().unwrap(), None).unwrap(),
        1
    );
    assert_eq!(seam_repair_open_drive(&store, &vehicle), None);
    for _ in 0..2 {
        publish();
        let (_, state) = seam_repair_handback_lifecycle(&store, &vehicle);
        assert_eq!(state.open_drive.as_ref().map(|drive| drive.id), Some(90));
        assert_eq!(state.phase, crate::lifecycle::VehiclePhase::Driving);
        assert_eq!(
            seam_repair_open_rows(&store, &vehicle)
                .iter()
                .filter(|(_, domain, parent)| domain == "position" && *parent == Some(90))
                .count(),
            3
        );
    }
}

#[test]
fn recorder_gap_corrected_inherited_drive_is_not_reopened_after_handback() {
    let (_temporary, store, vehicle, binding, _car) = seam_store();
    let car_id = binding.selected_car_id;
    let start = SEAM_T + 30 * SEAM_MINUTE;
    let mut session = SourceDbOpenSession {
        car_id,
        drive: Some(
            serde_json::from_value(serde_json::json!({
                "id": 90, "car_id": car_id, "start_date_ms": start
            }))
            .unwrap(),
        ),
        ..Default::default()
    };
    let publish = |snapshot: &SourceDbOpenSession| {
        let run = store
            .begin_import_generation(binding.account_id, vehicle.vehicle_id, car_id, 3_000)
            .unwrap();
        store
            .stage_import_generation_session(run, snapshot)
            .unwrap();
        store
            .promote_import_generation(run, binding.account_id, vehicle.vehicle_id, car_id, 3_000)
            .unwrap();
    };
    publish(&session);
    seam_window(&store, 1, SEAM_T, Some(SEAM_T + 60 * SEAM_MINUTE));
    let positions = seam_repair_hub_positions(car_id, 90, start, 1);
    seam_repair_collect_open_drive(&store, &vehicle, car_id, 90, start, &positions);
    session.drive.as_mut().unwrap().start_km = Some(1000.0);
    publish(&session);
    let (_, state) = seam_repair_handback_lifecycle(&store, &vehicle);
    assert_eq!(state.imported_open.unwrap().drive_source_row_id, Some(90));
    seam_window(&store, 2, SEAM_T + 61 * SEAM_MINUTE, None);
    assert_eq!(
        seal_restored_open_windows(&store.open().unwrap(), None).unwrap(),
        1
    );
    assert_eq!(seam_repair_open_drive(&store, &vehicle), None);
    assert_eq!(seam_stored_drives(&store, &vehicle).len(), 1);
    publish(&session);
    assert_eq!(seam_repair_open_drive(&store, &vehicle), None);
    assert!(seam_repair_open_rows(&store, &vehicle).is_empty());
}

#[test]
fn recorder_gap_retained_charge_yields_to_deferred_samples_exactly_once() {
    for legacy in [false, true] {
        let (_temporary, store, vehicle, binding, _car) = seam_store();
        let car_id = binding.selected_car_id;
        seam_window(&store, 1, SEAM_T, Some(SEAM_T + 60 * SEAM_MINUTE));
        let start = SEAM_T + 30 * SEAM_MINUTE;
        let samples = seam_repair_hub_samples(OPEN_CHARGE, start, 25);
        seam_repair_collect_open_charge(&store, &vehicle, car_id, OPEN_CHARGE, start, &samples);
        let later = SEAM_T + 70 * SEAM_MINUTE;
        let session = SourceDbOpenSession {
            car_id,
            charge: Some(
                serde_json::from_value(serde_json::json!({
                    "id": 91, "car_id": car_id, "start_date_ms": later,
                    "start_battery_level": 40, "charge_energy_added": 2.0
                }))
                .unwrap(),
            ),
            charge_samples: (0..3)
                .map(|k| {
                    serde_json::from_value(serde_json::json!({
                        "id": 910 + k, "charging_process_id": 91,
                        "date_ms": later + k * SEAM_MINUTE, "charge_energy_added_kwh": k,
                        "battery_level": 40 + k
                    }))
                    .unwrap()
                })
                .collect(),
            ..Default::default()
        };
        let promote = || {
            let run = store
                .begin_import_generation(binding.account_id, vehicle.vehicle_id, car_id, 3_000)
                .unwrap();
            store
                .stage_import_generation_session(run, &session)
                .unwrap();
            store
                .promote_import_generation(
                    run,
                    binding.account_id,
                    vehicle.vehicle_id,
                    car_id,
                    3_000,
                )
                .unwrap();
        };
        promote();
        assert_eq!(seam_repair_open_charge(&store, &vehicle), Some(OPEN_CHARGE));
        assert_eq!(seam_repair_open_rows(&store, &vehicle).len(), 25);
        let (_, mut state) = seam_repair_handback_lifecycle(&store, &vehicle);
        let refs = state.imported_open.as_mut().unwrap();
        assert_eq!(refs.charge_source_row_id, None);
        if legacy {
            refs.charge_source_row_id = Some(91);
            refs.charge_sample_count = 3;
            store
                .open()
                .unwrap()
                .execute(
                    "UPDATE vehicle_lifecycle_state SET open_session_json=?1 WHERE vehicle_id=?2",
                    params![state.encode().unwrap(), vehicle.vehicle_id.to_string()],
                )
                .unwrap();
        }
        seam_window(&store, 2, SEAM_T + 61 * SEAM_MINUTE, None);
        assert_eq!(
            seal_restored_open_windows(&store.open().unwrap(), None).unwrap(),
            1
        );
        assert_eq!(seam_repair_open_charge(&store, &vehicle), None);
        for _ in 0..2 {
            promote();
            let (_, state) = seam_repair_handback_lifecycle(&store, &vehicle);
            assert_eq!(state.open_charge.as_ref().map(|charge| charge.id), Some(91));
            assert_eq!(state.phase, crate::lifecycle::VehiclePhase::Charging);
            let ids: Vec<_> = seam_repair_open_rows(&store, &vehicle)
                .into_iter()
                .filter(|(_, domain, parent)| domain == "charge_sample" && *parent == Some(91))
                .map(|(id, _, _)| id)
                .collect();
            assert_eq!(ids, [910, 911, 912]);
            assert_eq!(seam_repair_charge_rows(&store, &vehicle).len(), 1);
        }
    }
}
