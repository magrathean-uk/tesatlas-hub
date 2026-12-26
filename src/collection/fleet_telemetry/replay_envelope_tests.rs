// SPDX-License-Identifier: AGPL-3.0-only

//! The envelopes of the `receiver-v1` 1.0.0 profile, read by the parser.

use super::*;
use crate::fleet_telemetry::decoder::parse;

const PROFILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/protocol/profiles/receiver-v1/1.0.0");

fn file(name: &str) -> Value {
    serde_json::from_slice(&std::fs::read(format!("{PROFILE}/{name}")).unwrap()).unwrap()
}

fn read(envelope: &Value) -> Result<(), ReplayError> {
    parse(&serde_json::to_vec(envelope).unwrap()).map(drop)
}

#[test]
fn every_envelope_vector_of_the_profile_is_read_or_refused_as_stated() {
    let vectors = file("vectors.json");
    let mut positive: Vec<Value> = ["projected", "alert", "error"]
        .iter()
        .map(|kind| file(&format!("examples/{kind}-envelope.json")))
        .collect();
    for name in ["base_envelope", "changed_arrival_envelope", "changed_payload_envelope"] {
        positive.push(vectors["identity"][name].clone());
    }
    for entry in vectors["non_projection_envelopes"].as_array().unwrap() {
        positive.push(entry["envelope"].clone());
    }
    positive.push(vectors["unicode_key_order"]["envelope"].clone());
    assert_eq!(positive.len(), 10);
    for envelope in &positive {
        assert!(read(envelope).is_ok(), "{envelope}");
    }

    let negative = vectors["receiver_negative_envelopes"].as_array().unwrap();
    assert_eq!(negative.len(), 14);
    for entry in negative {
        assert!(read(&entry["envelope"]).is_err(), "{}", entry["id"]);
    }
}

#[test]
fn a_transaction_id_follows_the_schema() {
    let mut envelope = file("examples/projected-envelope.json");
    for (txid, valid) in [
        ("a".repeat(128), true),
        ("a".repeat(129), false),
        (String::new(), false),
        ("a b".to_owned(), false),
        ("é".to_owned(), false),
    ] {
        envelope["txid"] = json!(txid);
        assert_eq!(read(&envelope).is_ok(), valid, "{txid}");
    }
}

/// Changes no row of an existing store and, without one, creates nothing.
fn assert_settled_rejects(recording: &[Vec<u8>], expected: fn(&SettledReplayError) -> bool) {
    let home = tempfile::tempdir().unwrap();
    let data_dir = store_dir(&home);
    assert!(expected(&replay_settled(recording, &data_dir).unwrap_err()));
    assert!(!data_dir.exists());

    replay(&drive(T0)[..3], &data_dir).unwrap();
    let before = everything(&data_dir);
    assert!(expected(&replay_settled(recording, &data_dir).unwrap_err()));
    assert_eq!(everything(&data_dir), before);
}

#[test]
fn replay_settled_rejects_invalid_or_mixed_car_context_before_writing() {
    // The last message is only context: the whole drive before it could be stored.
    let mut valid = drive(T0);
    valid.push(status(T0 + 20 * MINUTE, "DISCONNECTED"));

    let mut invalid = valid.clone();
    invalid.push(envelope(T0 + 20 * MINUTE, "V", json!({"data": "far"})));
    assert_settled_rejects(&invalid, |error| matches!(error, SettledReplayError::Replay(ReplayError::Envelope)));

    let mut mixed = valid;
    let other = String::from_utf8(status(T0 + 20 * MINUTE, "CONNECTED")).unwrap();
    mixed.push(other.replace(VIN, "5YJ3E1EA7KF000002").into());
    assert_settled_rejects(&mixed, |error| matches!(error, SettledReplayError::Replay(ReplayError::Vehicle)));
}

#[test]
fn replay_settled_refuses_decreasing_times_that_ordinary_replay_orders() {
    let mut ordered = drive(T0);
    ordered.push(status(T0 + 20 * MINUTE, "DISCONNECTED"));
    ordered.push(status(T0 + 20 * MINUTE + 1, "CONNECTED"));
    let (_home, _, expected) = run(&ordered);

    // Among rows that could be stored, within the context, and across the two.
    for (first, second) in [(2, 3), (10, 11), (1, 10)] {
        let mut unordered = ordered.clone();
        unordered.swap(first, second);
        assert_settled_rejects(&unordered, |error| matches!(error, SettledReplayError::Order));

        let (_home, report, stored) = run(&unordered);
        assert_eq!(report.drives_closed, 1);
        assert_eq!(stored.drives, expected.drives);
        assert_eq!(stored.positions, expected.positions);
    }
}

#[test]
fn replay_settled_accepts_tied_times_in_either_order() {
    let mut tied = drive(T0);
    tied.insert(4, signals(T0 + 3 * MINUTE, json!({"InsideTemp": number(21.0)})));
    tied.push(status(T0 + 20 * MINUTE, "DISCONNECTED"));
    for _ in 0..2 {
        let home = tempfile::tempdir().unwrap();
        let data_dir = store_dir(&home);
        let report = replay_settled(&tied, &data_dir).unwrap();
        // One observation for each time of the drive.
        assert_eq!((report.observations_inserted, report.drives_closed), (10, 1));
        let before = everything(&data_dir);
        let again = replay_settled(&tied, &data_dir).unwrap();
        assert_eq!(again.vehicle_id, report.vehicle_id);
        assert_eq!((again.observations_inserted, again.drives_closed), (0, 0));
        assert_eq!(everything(&data_dir), before);
        tied.swap(3, 4);
    }
}

#[test]
fn replay_settled_does_not_advance_on_skipped_records() {
    let home = tempfile::tempdir().unwrap();
    let data_dir = store_dir(&home);
    // The latest time is nine minutes in, so eight earlier times are settled.
    let report = replay_settled(&drive(T0), &data_dir).unwrap();
    assert_eq!((report.observations_inserted, report.drives_closed), (8, 0));
    let before = everything(&data_dir);

    let later = T0 + 30 * MINUTE;
    let mut skipped = drive(T0);
    skipped.extend([
        envelope(later, "alerts", json!({})),
        envelope(later, "ERRORS", json!({})),
        envelope(later, "V", json!({"vin": VIN})),
        envelope(later, "V", json!({"data": null})),
        // Nor does the order of a skipped record matter.
        envelope(T0, "errors", json!({})),
    ]);
    let again = replay_settled(&skipped, &data_dir).unwrap();
    assert_eq!((again.observations_inserted, again.drives_closed), (0, 0));
    assert_eq!(everything(&data_dir), before);

    // A data record that states no signal is still parsed and does advance it.
    skipped.push(signals(later, json!({})));
    let advanced = replay_settled(&skipped, &data_dir).unwrap();
    assert_eq!((advanced.observations_inserted, advanced.drives_closed), (2, 1));
}

#[test]
fn replay_settled_creates_no_store_until_a_time_is_over_a_minute_old() {
    // The earliest time the parser accepts.
    let start = crate::fleet_telemetry::EARLIEST_TIMESTAMP_MS;
    let soc = |at: i64, level: f64| signals(at, json!({"Soc": number(level)}));
    for recording in [
        Vec::new(),
        vec![envelope(start, "alerts", json!({})), envelope(start, "errors", json!({}))],
        vec![soc(start, 50.0)],
        vec![soc(start, 50.0), soc(start, 51.0), soc(start + 1, 52.0)],
        vec![soc(start, 50.0), soc(start + MINUTE, 51.0)],
    ] {
        let home = tempfile::tempdir().unwrap();
        let data_dir = store_dir(&home);
        assert_eq!(replay_settled(&recording, &data_dir).unwrap(), ReplayReport::default());
        assert!(!data_dir.exists());
        std::fs::create_dir(&data_dir).unwrap();
        assert_eq!(replay_settled(&recording, &data_dir).unwrap(), ReplayReport::default());
        assert_eq!(std::fs::read_dir(&data_dir).unwrap().count(), 0);
    }

    // One millisecond more settles the first time only, not the one at the limit.
    let home = tempfile::tempdir().unwrap();
    let recording = [soc(start, 50.0), soc(start + 1, 51.0), soc(start + MINUTE + 1, 52.0)];
    let report = replay_settled(&recording, &store_dir(&home)).unwrap();
    assert_eq!(report.observations_inserted, 1);
}
