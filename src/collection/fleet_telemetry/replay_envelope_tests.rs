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

const DAY: i64 = 24 * 60 * MINUTE;

fn field(entries: u64, usable: u64) -> FieldCount {
    FieldCount { entries, usable }
}

#[test]
fn count_signals_counts_entries_of_both_forms_by_utc_day() {
    let midnight = (T0.div_euclid(DAY) + 1) * DAY;
    let mapped = signals(
        midnight - 1,
        json!({
            "Soc": number(50.0), "Gear": null, "VehicleSpeed": number(-1.0),
            "Location": {"invalid": true}, "SyntheticUnused": 7, "soc": number(1.0),
        }),
    );
    let listed = signals(
        midnight,
        json!([
            {"key": "Soc", "value": number(51.0)},
            {"key": "Gear", "value": gear("D")},
            {"key": "Location", "value": place(1)},
            {"key": "PackVoltage", "value": {"invalid": true}},
            {"key": "SyntheticUnused", "value": null},
            {"key": "SyntheticOther", "value": number(1.0)},
        ]),
    );
    // Out of time order, and one delivery twice.
    let recording = [
        listed.clone(),
        mapped,
        listed,
        status(midnight, "CONNECTED"),
        envelope(midnight, "alerts", json!({})),
        envelope(midnight, "errors", json!({})),
        envelope(midnight, "V", json!({})),
        envelope(midnight, "V", json!({"data": null})),
        envelope(midnight + DAY, "alerts", json!({})),
    ];
    let counts = count_signals(&recording).unwrap();
    assert_eq!(
        (counts.supplied, counts.skipped, counts.connectivity, counts.data),
        (9, 5, 1, 3)
    );
    let day = midnight / DAY;
    let of_day = |entries, unknown_entries, fields: &[(&'static str, FieldCount)]| DayCounts {
        entries,
        unknown_entries,
        fields: fields.iter().copied().collect(),
    };
    let expected = BTreeMap::from([
        (
            day - 1,
            of_day(
                6,
                2,
                &[
                    ("Gear", field(1, 0)),
                    ("Location", field(1, 0)),
                    ("Soc", field(1, 1)),
                    ("VehicleSpeed", field(1, 0)),
                ],
            ),
        ),
        (
            day,
            of_day(
                12,
                4,
                &[
                    ("Gear", field(2, 2)),
                    ("Location", field(2, 2)),
                    ("PackVoltage", field(2, 0)),
                    ("Soc", field(2, 2)),
                ],
            ),
        ),
        // Only a skipped record.
        (day + 1, of_day(0, 0, &[])),
    ]);
    assert_eq!(counts.days, expected);
}

#[test]
fn count_signals_refuses_a_counter_overflow() {
    let mut total = u64::MAX - 1;
    count(&mut total, 1).unwrap();
    assert!(matches!(count(&mut total, 1), Err(SignalCountError::Overflow)));
    assert_eq!(total, u64::MAX);
}

#[test]
fn count_signals_accepts_no_more_than_the_day_limit() {
    assert_eq!(count_signals::<Vec<u8>>(&[]).unwrap(), SignalCounts::default());

    let mut recording: Vec<_> = (0..MAX_COUNTED_DAYS as i64)
        .map(|day| signals(T0 + day * DAY, json!({"Soc": number(50.0)})))
        .collect();
    recording.push(recording[0].clone());
    let counts = count_signals(&recording).unwrap();
    assert_eq!((counts.days.len(), counts.supplied), (MAX_COUNTED_DAYS, 63));

    // A skipped record has a day too.
    recording.push(envelope(T0 + MAX_COUNTED_DAYS as i64 * DAY, "alerts", json!({})));
    assert!(matches!(count_signals(&recording), Err(SignalCountError::Days)));
}

#[test]
fn count_signals_fails_whole_and_shows_nothing_supplied() {
    const OTHER: &str = "5YJ3E1EA7KF000002";
    let secret = signals(
        T0,
        json!({
            "Location": place(1), "DetailedChargeState": "synthetic-state",
            "SyntheticUnused": "synthetic-token",
        }),
    );
    let printed = format!("{:?}", count_signals(std::slice::from_ref(&secret)).unwrap());
    let time = T0.to_string();
    let hidden = [VIN, "synthetic-", "SyntheticUnused", "10.01", time.as_str()];
    for text in hidden {
        assert!(!printed.contains(text), "{printed}");
    }

    let other = |record: Vec<u8>| -> Vec<u8> {
        String::from_utf8(record).unwrap().replace(VIN, OTHER).into()
    };
    for (last, mixed) in [
        (other(status(T0, "CONNECTED")), true),
        (other(envelope(T0, "errors", json!({}))), true),
        (envelope(T0, "V", json!({"vin": OTHER, "data": {}})), true),
        (envelope(T0, "V", json!({"data": "synthetic-token"})), false),
        (envelope(T0, "synthetic-token", json!({})), false),
        (b"synthetic-token".to_vec(), false),
    ] {
        let error = count_signals(&[secret.clone(), last]).unwrap_err();
        assert!(
            match &error {
                SignalCountError::Replay(ReplayError::Vehicle) => mixed,
                SignalCountError::Replay(ReplayError::Envelope) => !mixed,
                _ => false,
            },
            "{error:?}"
        );
        let printed = format!("{error} {error:?}");
        for text in hidden.iter().chain(&[OTHER]) {
            assert!(!printed.contains(text), "{printed}");
        }
    }
}
