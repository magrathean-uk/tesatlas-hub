// SPDX-License-Identifier: AGPL-3.0-only

// Charge lifecycle through the store (C1 part C): restart mid-charge and the
// materialisation of an after-gap charge opened and closed in one step (ST67),
// and the stored label of a closed charge (ST64, R81). Synthetic data only;
// the sequences come from the lifecycle charge tests.

fn open_charge_sample_rows(store: &HubStore, vehicle: &VehicleRecord) -> i64 {
    store
        .open()
        .expect("connection")
        .query_row(
            "SELECT COUNT(*) FROM lifecycle_open_rows
             WHERE vehicle_id = ?1 AND domain = 'charge_sample'",
            params![vehicle.vehicle_id.to_string()],
            |row| row.get(0),
        )
        .expect("open charge sample rows")
}

fn charge_sequence() -> Vec<crate::lifecycle::LifecycleSample> {
    use crate::lifecycle::charge_tests::{MIN, T0, cv};
    vec![
        cv(1, T0, "Charging", Some(1.0), Some(50), Some(1000.0)),
        cv(2, T0 + 2 * MIN, "Charging", Some(2.0), Some(55), Some(1000.0)),
        cv(3, T0 + 4 * MIN, "Charging", Some(3.0), Some(60), Some(1000.0)),
        cv(4, T0 + 6 * MIN, "Complete", Some(4.0), Some(65), Some(1000.0)),
    ]
}

#[test]
fn st67_a_restart_mid_charge_gives_the_rows_of_an_uninterrupted_store() {
    let samples = charge_sequence();

    let uninterrupted_dir = crate::private_tempdir().expect("tempdir");
    let uninterrupted = HubStore::initialize(uninterrupted_dir.path()).expect("store");
    let (source, vehicle) = test_registered_vehicle(&uninterrupted);
    feed_owner_samples(&uninterrupted, &source, &vehicle, &samples);
    let expected = uninterrupted
        .materialised_history(vehicle.vehicle_id)
        .expect("history");
    assert_eq!(expected.charges.len(), 1);
    assert_eq!(expected.charge_samples.len(), 4);
    assert_eq!(expected.charges[0].charge_energy_added, Some(4.0));

    let restarted_dir = crate::private_tempdir().expect("tempdir");
    let store = HubStore::initialize(restarted_dir.path()).expect("store");
    let (source, vehicle) = test_registered_vehicle(&store);
    feed_owner_samples(&store, &source, &vehicle, &samples[..2]);
    let record = store
        .load_lifecycle_state(vehicle.vehicle_id)
        .expect("load")
        .expect("state");
    let state =
        crate::lifecycle::OpenSessionState::decode(&record.open_session_json).expect("decode");
    let open = state.open_charge.expect("a charge is open");
    // The children live in the open rows, not in the state blob.
    assert!(open.samples.is_empty());
    assert_eq!(open.sample_count, 2);
    assert_eq!(
        store
            .open_charge_samples(vehicle.vehicle_id, open.id)
            .expect("children")
            .len(),
        2
    );
    assert_eq!(open_charge_sample_rows(&store, &vehicle), 2);
    drop(store);

    let store = HubStore::initialize(restarted_dir.path()).expect("restart");
    feed_owner_samples(&store, &source, &vehicle, &samples[2..]);
    let actual = store
        .materialised_history(vehicle.vehicle_id)
        .expect("history");
    assert_eq!(actual.charges, expected.charges);
    assert_eq!(actual.charge_samples, expected.charge_samples);
    // The open rows were reloaded at the close and no child is left behind.
    assert_eq!(open_charge_sample_rows(&store, &vehicle), 0);
}

#[test]
fn st67_an_after_gap_charge_opened_and_closed_in_one_step_materialises_its_sample() {
    use crate::lifecycle::charge_tests::{HOUR, T0, at, cv, parked_after_drive};
    let mut samples = parked_after_drive();
    samples.push(at(
        cv(3, T0 + 9 * HOUR, "Complete", Some(30.0), Some(85), Some(1000.0)),
        10.01,
        20.0,
    ));
    let temp = crate::private_tempdir().expect("tempdir");
    let store = HubStore::initialize(temp.path()).expect("store");
    let (source, vehicle) = test_registered_vehicle(&store);
    feed_owner_samples(&store, &source, &vehicle, &samples);
    let history = store
        .materialised_history(vehicle.vehicle_id)
        .expect("history");
    assert_eq!(history.charges.len(), 1);
    let charge = &history.charges[0];
    assert_eq!((charge.start_date_ms, charge.end_date_ms), (T0, Some(T0 + 9 * HOUR)));
    assert_eq!(history.charge_samples.len(), 1);
    assert_eq!(history.charge_samples[0].charge_process_id, charge.id);
    assert_eq!(history.charge_samples[0].timestamp_ms, T0 + 9 * HOUR);
    assert_eq!(open_charge_sample_rows(&store, &vehicle), 0);
}

#[test]
fn st64_a_closed_charge_is_labelled_from_its_start_coordinates() {
    use crate::lifecycle::charge_tests::{HOUR, MIN, T0, at, cv};
    let temp = crate::private_tempdir().expect("tempdir");
    let store = HubStore::initialize(temp.path()).expect("store");
    let (source, vehicle) = test_registered_vehicle(&store);
    let fence = |name: &str, radius: f64| crate::source_db_projection::SourceDbGeofence {
        id: 0,
        name: name.to_owned(),
        latitude: Some(10.0),
        longitude: Some(20.0),
        radius_m: Some(radius),
        billing_type: Some(crate::hub_pack::GeofenceBillingType::PerKwh),
        cost_per_unit: Some(0.25),
        session_fee: None,
    };
    store
        .save_geofence(vehicle.vehicle_id, None, fence("Home", 150.0), false)
        .expect("fence");
    // One charge inside the fence, one without start coordinates.
    let samples = [
        at(cv(1, T0, "Charging", Some(1.0), Some(50), None), 10.0005, 20.0),
        cv(2, T0 + 2 * MIN, "Complete", Some(3.0), Some(55), None),
        cv(3, T0 + HOUR, "Charging", Some(1.0), Some(50), None),
        cv(4, T0 + HOUR + 2 * MIN, "Complete", Some(3.0), Some(55), None),
    ];
    feed_owner_samples(&store, &source, &vehicle, &samples);
    let history = store
        .materialised_history(vehicle.vehicle_id)
        .expect("history");
    assert_eq!(history.charges.len(), 2);
    assert_eq!(history.charges[0].geofence.as_deref(), Some("Home"));
    assert_eq!(history.charges[1].geofence, None);
}

use crate::test_log_capture::during as charge_log_of;

fn charge_transition_lines(logs: &str) -> Vec<&str> {
    logs.lines()
        .filter(|line| line.contains("charge opened") || line.contains("charge closed"))
        .collect()
}

#[test]
fn rolled_back_charge_owner_writes_log_each_transition_only_after_the_retry_commits() {
    let temp = crate::private_tempdir().expect("tempdir");
    let mut store = HubStore::initialize(temp.path()).expect("store");
    let (source, vehicle) = test_registered_vehicle(&store);
    let samples = charge_sequence();

    for (index, words) in [
        (0, ["charge opened", "rule=\"charging\""]),
        (3, ["charge closed", "rule=\"complete\""]),
    ] {
        if index == 3 {
            let logs = charge_log_of(|| {
                feed_owner_samples(&store, &source, &vehicle, &samples[1..3]);
            });
            assert!(charge_transition_lines(&logs).is_empty(), "{logs}");
        }
        let input = drive_store_input(&source, &vehicle, &samples[index]);
        let received_at_ms = samples[index].observed_at_ms;
        let before = store
            .load_lifecycle_state(vehicle.vehicle_id)
            .expect("load")
            .map(|record| record.open_session_json);
        let rows_before = open_charge_sample_rows(&store, &vehicle);

        store.inject_stream_fault(StreamFaultPoint::Commit);
        let logs = charge_log_of(|| {
            let error = store
                .accept_owner_observation_and_lifecycle(&input, received_at_ms, 1)
                .expect_err("commit fault");
            assert!(matches!(error, StoreError::InjectedStreamFault(_)), "{error}");
        });
        assert!(charge_transition_lines(&logs).is_empty(), "{logs}");

        drop(store);
        store = HubStore::open_existing(temp.path()).expect("reopen");
        let after = store
            .load_lifecycle_state(vehicle.vehicle_id)
            .expect("load")
            .map(|record| record.open_session_json);
        assert_eq!(after, before);
        assert_eq!(open_charge_sample_rows(&store, &vehicle), rows_before);
        let history = store
            .materialised_history(vehicle.vehicle_id)
            .expect("history");
        assert!(history.charges.is_empty());
        assert!(history.charge_samples.is_empty());

        let logs = charge_log_of(|| {
            store
                .accept_owner_observation_and_lifecycle(&input, received_at_ms, 1)
                .expect("retry");
        });
        let lines = charge_transition_lines(&logs);
        assert_eq!(lines.len(), 1, "{logs}");
        for word in words {
            assert!(lines[0].contains(word), "{word}: {}", lines[0]);
        }

        let logs = charge_log_of(|| {
            store
                .accept_owner_observation_and_lifecycle(&input, received_at_ms, 1)
                .expect("duplicate");
        });
        assert!(charge_transition_lines(&logs).is_empty(), "{logs}");

        let history = store
            .materialised_history(vehicle.vehicle_id)
            .expect("history");
        if index == 0 {
            assert!(history.charges.is_empty());
            assert_eq!(open_charge_sample_rows(&store, &vehicle), 1);
        } else {
            assert_eq!(history.charges.len(), 1);
            assert_eq!(history.charges[0].charge_energy_added, Some(4.0));
            assert_eq!(history.charge_samples.len(), 4);
            assert_eq!(open_charge_sample_rows(&store, &vehicle), 0);
        }
    }
}

#[test]
fn rolled_back_charge_stream_close_logs_only_after_the_retry_commits() {
    use crate::lifecycle::charge_tests::{MIN, T0};
    use crate::lifecycle::drive_tests::frame;
    let temp = crate::private_tempdir().expect("tempdir");
    let store = HubStore::initialize(temp.path()).expect("store");
    let (source, vehicle) = test_registered_vehicle(&store);
    feed_owner_samples(&store, &source, &vehicle, &charge_sequence()[..2]);
    // Motion on the stream closes the charge the owner samples opened.
    let moving = frame(3, T0 + 4 * MIN, Some("D"), Some(35), 10.0, Some(1000.0));
    let input = drive_store_input(&source, &vehicle, &moving);
    let received_at_ms = moving.observed_at_ms;

    let mut writer = store.stream_observation_writer().expect("writer");
    store.inject_stream_fault(StreamFaultPoint::Commit);
    let logs = charge_log_of(|| {
        let error = writer
            .accept(&input, received_at_ms, 1)
            .expect_err("commit fault");
        assert!(matches!(error, StoreError::InjectedStreamFault(_)), "{error}");
    });
    assert!(charge_transition_lines(&logs).is_empty(), "{logs}");
    assert!(!writer.last_commit_closed_session());
    drop(writer);
    drop(store);

    let store = HubStore::open_existing(temp.path()).expect("reopen");
    assert_eq!(open_charge_sample_rows(&store, &vehicle), 2);
    assert_eq!(store.stream_watermark(vehicle.vehicle_id).expect("watermark"), None);
    assert!(
        store
            .materialised_history(vehicle.vehicle_id)
            .expect("history")
            .charges
            .is_empty()
    );

    let mut writer = store.stream_observation_writer().expect("writer");
    let logs = charge_log_of(|| {
        assert!(matches!(
            writer.accept(&input, received_at_ms, 1).expect("retry"),
            StreamObservationResult::Committed { .. }
        ));
    });
    let lines = charge_transition_lines(&logs);
    assert_eq!(lines.len(), 1, "{logs}");
    for word in ["charge closed", "rule=\"motion\"", "source=\"stream\""] {
        assert!(lines[0].contains(word), "{word}: {}", lines[0]);
    }
    assert!(writer.last_commit_closed_session());

    let logs = charge_log_of(|| {
        assert_eq!(
            writer.accept(&input, received_at_ms, 1).expect("duplicate"),
            StreamObservationResult::IgnoredDuplicate
        );
    });
    assert!(charge_transition_lines(&logs).is_empty(), "{logs}");
    let history = store
        .materialised_history(vehicle.vehicle_id)
        .expect("history");
    assert_eq!(history.charges.len(), 1);
    assert_eq!(history.charge_samples.len(), 2);
    assert_eq!(open_charge_sample_rows(&store, &vehicle), 0);
}

#[test]
fn a_committed_charge_logs_one_line_when_it_opens_and_one_when_it_closes() {
    let temp = crate::private_tempdir().expect("tempdir");
    let store = HubStore::initialize(temp.path()).expect("store");
    let (source, vehicle) = test_registered_vehicle(&store);
    let samples = charge_sequence();
    let logs = charge_log_of(|| {
        feed_owner_samples(&store, &source, &vehicle, &samples);
        // A repeated delivery changes nothing and logs nothing.
        feed_owner_samples(&store, &source, &vehicle, &samples[3..]);
    });
    let lines = logs
        .lines()
        .filter(|line| line.contains("charge opened") || line.contains("charge closed"))
        .collect::<Vec<_>>();
    assert_eq!(lines.len(), 2, "{logs}");
    for (line, words) in lines.iter().zip([
        ["charge opened", "rule=\"charging\"", "charging_state=\"Charging\""],
        ["charge closed", "rule=\"complete\"", "charging_state=\"Complete\""],
    ]) {
        for word in words {
            assert!(line.contains(word), "{word}: {line}");
        }
        assert!(line.contains("collector.decision"), "{line}");
        assert!(line.contains("source=\"full\""), "{line}");
        // No identifier of the car or of the account.
        for identifier in [vehicle.vehicle_id.to_string(), "vehicle-test".to_owned(), "account-test".to_owned()] {
            assert!(!line.contains(&identifier), "{line}");
        }
    }
    assert!(lines[1].contains("since_last_sample_s=120"), "{}", lines[1]);
}
