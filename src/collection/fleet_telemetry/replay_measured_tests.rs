// SPDX-License-Identifier: AGPL-3.0-only

//! What was measured on real drives, as synthetic sequences: the sign of the
//! pack current, overlapping connections, empty values and split messages.

use super::*;

const SECOND: i64 = 1_000;

fn link(at: i64, status: &str, id: &str) -> Vec<u8> {
    envelope(
        at,
        "connectivity",
        json!({"Status": status, "ConnectionId": id, "CreatedAt": "2027-01-15T08:00:00Z"}),
    )
}

fn spans(rows: &[Value]) -> Vec<(i64, i64)> {
    rows.iter()
        .map(|row| {
            (row["start_date_ms"].as_i64().unwrap(), row["end_date_ms"].as_i64().unwrap())
        })
        .collect()
}

fn moving(at: i64, step: i64) -> Vec<u8> {
    signals(at, json!({"Location": place(step), "VehicleSpeed": number(40.0)}))
}

/// A car parked on connection `a`.
fn parked(at: i64) -> Vec<Vec<u8>> {
    vec![
        link(at, "CONNECTED", "a"),
        signals(
            at + SECOND,
            json!({"Gear": gear("P"), "Location": place(0), "Odometer": number(1000.0),
                   "BatteryLevel": number(80.0)}),
        ),
    ]
}

/// The rest of a drive that began at `start`: movement, a stop of twelve
/// minutes in Drive with only the temperature changing, and a Park. It returns
/// the time of the Park.
fn rest_of_drive(recording: &mut Vec<Vec<u8>>, start: i64) -> i64 {
    for step in 2..=5 {
        recording.push(moving(start + step * MINUTE, step));
    }
    for step in 6..=17 {
        recording.push(signals(start + step * MINUTE, json!({"InsideTemp": number(step as f64)})));
    }
    recording.push(moving(start + 18 * MINUTE, 18));
    let end = start + 19 * MINUTE;
    recording.push(signals(end, json!({"Gear": gear("P"), "VehicleSpeed": number(0.0)})));
    end
}

#[test]
fn drive_power_is_positive_while_energy_is_used_and_negative_while_it_returns() {
    let pack = |at, step, amps: f64| {
        signals(
            at,
            json!({"Location": place(step), "PackVoltage": number(400.0),
                   "PackCurrent": number(amps)}),
        )
    };
    let recording = vec![
        signals(T0, json!({"Gear": gear("D"), "Location": place(0)})),
        pack(T0 + MINUTE, 1, -790.0),
        pack(T0 + 2 * MINUTE, 2, 207.0),
        signals(T0 + 3 * MINUTE, json!({"Gear": gear("P")})),
    ];
    let (_home, _, stored) = run(&recording);
    let power: Vec<_> = stored.positions.iter().filter_map(|row| row["power"].as_f64()).collect();
    assert_eq!(power, [316.0, -83.0]);
}

#[test]
fn a_new_connection_before_the_old_one_ends_keeps_the_drive_whole() {
    let mut recording = parked(T0 - 5 * MINUTE);
    recording.push(link(T0 - SECOND, "CONNECTED", "b"));
    recording.push(signals(T0, json!({"Gear": gear("D"), "Odometer": number(1000.0)})));
    recording.push(moving(T0 + MINUTE, 1));
    recording.push(link(T0 + 70 * SECOND, "DISCONNECTED", "a"));
    let end = rest_of_drive(&mut recording, T0);
    let (_home, report, stored) = run(&recording);
    assert_eq!(report.drives_closed, 1);
    assert_eq!(spans(&stored.drives), [(T0, end)]);
}

#[test]
fn a_connection_that_is_replaced_within_seconds_keeps_the_drive_whole() {
    let mut recording = parked(T0 - 5 * MINUTE);
    recording.push(signals(T0, json!({"Gear": gear("D")})));
    recording.push(moving(T0 + MINUTE, 1));
    recording.push(link(T0 + 70 * SECOND, "DISCONNECTED", "a"));
    recording.push(link(T0 + 72 * SECOND, "CONNECTED", "b"));
    let end = rest_of_drive(&mut recording, T0);
    let (_home, report, stored) = run(&recording);
    assert_eq!(report.drives_closed, 1);
    assert_eq!(spans(&stored.drives), [(T0, end)]);
}

#[test]
fn a_connection_that_is_not_replaced_in_time_is_lost() {
    let mut recording = parked(T0 - 5 * MINUTE);
    recording.push(signals(T0, json!({"Gear": gear("D")})));
    recording.push(link(T0 + 70 * SECOND, "DISCONNECTED", "a"));
    recording.push(link(T0 + 101 * SECOND, "CONNECTED", "b"));
    // A standing car may have been parked while it was lost.
    recording.push(signals(T0 + 102 * SECOND, json!({"VehicleSpeed": number(0.0)})));
    let (home, report, _) = run(&recording);
    assert_eq!(latest(&store_dir(&home), &report)["drive_state"]["shift_state"], Value::Null);
}

/// Two connections open within two seconds and the first ends at once.
#[test]
fn a_cold_start_gives_one_drive_and_leaves_no_connection_open() {
    let mut recording = vec![
        link(T0, "CONNECTED", "a"),
        link(T0 + SECOND, "CONNECTED", "b"),
        link(T0 + SECOND, "DISCONNECTED", "a"),
        signals(T0 + 3 * SECOND, json!({"Location": place(0), "Odometer": number(1000.0)})),
        signals(T0 + 15 * SECOND, json!({"Gear": gear("D"), "BatteryLevel": number(80.0)})),
    ];
    let end = rest_of_drive(&mut recording, T0);
    let (_home, report, stored) = run(&recording);
    assert_eq!(report.drives_closed, 1);
    assert_eq!(spans(&stored.drives), [(T0 + 15 * SECOND, end)]);

    // Once the second one ends too, nothing is kept.
    recording.push(link(end + MINUTE, "DISCONNECTED", "b"));
    let (home, report, _) = run(&recording);
    assert_eq!(latest(&store_dir(&home), &report)["drive_state"]["shift_state"], Value::Null);
}

/// A connection that opens and ends in one millisecond is not open afterwards.
#[test]
fn a_connection_that_ends_as_it_opens_is_not_kept_open() {
    let mut recording = parked(T0);
    recording.push(link(T0 + MINUTE, "CONNECTED", "b"));
    recording.push(link(T0 + MINUTE, "DISCONNECTED", "b"));
    recording.push(link(T0 + 2 * MINUTE, "DISCONNECTED", "a"));
    let (home, report, _) = run(&recording);
    assert_eq!(latest(&store_dir(&home), &report)["drive_state"], Value::Null);
}

/// The end of a connection can be lost, when a receiver stops. It must not keep
/// the state for ever.
#[test]
fn a_connection_from_before_a_long_silence_does_not_stay_open() {
    let mut recording = parked(T0);
    let next = T0 + 600 * MINUTE;
    recording.push(link(next, "CONNECTED", "b"));
    recording.push(signals(next + SECOND, json!({"Gear": gear("D")})));
    recording.push(link(next + MINUTE, "DISCONNECTED", "b"));
    let (home, report, _) = run(&recording);
    assert_eq!(latest(&store_dir(&home), &report)["drive_state"], Value::Null);
}

/// The gear is empty while the car is parked and asleep or has just woken, and
/// the fields of a charger are empty without a cable.
#[test]
fn an_empty_value_neither_ends_nor_begins_a_drive() {
    let empty = [json!(""), json!({"stringValue": ""}), json!({}), Value::Null];
    let mut recording = vec![signals(
        T0 - MINUTE,
        json!({"Gear": "", "Location": place(0), "ChargerPhases": "", "FastChargerType": ""}),
    )];
    let (_home, report, stored) = run(&recording);
    assert_eq!((report.drives_closed, counts(&stored)[0]), (0, 0));

    recording.extend(drive(T0));
    let (_home, _, expected) = run(&recording);
    for (index, value) in empty.into_iter().enumerate() {
        let at = T0 + (index as i64 + 2) * MINUTE + SECOND;
        recording.push(signals(at, json!({"Gear": value})));
    }
    for step in 10..=12 {
        recording.push(signals(T0 + step * MINUTE, json!({"Gear": "", "ChargerPhases": ""})));
    }
    let (_home, report, stored) = run(&recording);
    assert_eq!(report.drives_closed, 1);
    assert_eq!(spans(&stored.drives), spans(&expected.drives));
    assert_eq!(report.charges_closed, 0);
}

/// One second of a car comes as several messages, some milliseconds apart.
#[test]
fn messages_split_over_some_milliseconds_give_the_same_sessions() {
    let mut split = Vec::new();
    for bytes in recording() {
        let envelope: Value = serde_json::from_slice(&bytes).unwrap();
        let data = envelope["payload"]["data"].as_object().unwrap();
        for (index, (name, value)) in data.iter().enumerate() {
            let mut part = envelope.clone();
            let at = envelope["timestamp_ms"].as_i64().unwrap() + index as i64 * 3;
            part["txid"] = json!(format!("synthetic-{at}-{name}"));
            part["timestamp_ms"] = json!(at);
            part["payload"]["data"] = json!({name: value});
            split.push(serde_json::to_vec(&part).unwrap());
        }
    }
    let (_home, report, stored) = run(&split);
    let (_home, _, whole) = run(&recording());
    assert_eq!((report.drives_closed, report.charges_closed), (1, 1));
    for (split, whole) in [(&stored.drives, &whole.drives), (&stored.charges, &whole.charges)] {
        for ((start, end), (other_start, other_end)) in spans(split).into_iter().zip(spans(whole)) {
            assert!((start - other_start).abs() < SECOND && (end - other_end).abs() < SECOND);
        }
    }
    // A session can begin a few milliseconds after a reading of the same
    // second, which then counts as the last one before it.
    assert_eq!(stored.drives[0]["distance_km"], whole.drives[0]["distance_km"]);
    assert_eq!(stored.drives[0]["end_soc"], whole.drives[0]["end_soc"]);
    for name in ["charge_energy_added", "end_battery_level"] {
        assert_eq!(stored.charges[0][name], whole.charges[0][name], "{name}");
    }
}
