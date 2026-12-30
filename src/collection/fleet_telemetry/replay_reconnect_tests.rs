// SPDX-License-Identifier: AGPL-3.0-only

//! A new connection after a loss restates nothing: what the later readings of
//! a drive or a charge still confirm about the car from before.

use super::*;

const SECOND: i64 = 1_000;

fn link(at: i64, status: &str, id: &str) -> Vec<u8> {
    envelope(at, "connectivity", json!({"Status": status, "ConnectionId": id}))
}

fn speed(at: i64, step: i64, mph: f64) -> Vec<u8> {
    signals(at, json!({"Location": place(step), "VehicleSpeed": number(mph)}))
}

/// A drive in D whose connection ends after a minute and is back `loss` later,
/// and the time it is back.
fn drive_across_a_loss(loss: i64) -> (Vec<Vec<u8>>, i64) {
    let lost = T0 + 70 * SECOND;
    let back = lost + loss;
    let recording = vec![
        link(T0 - MINUTE, "CONNECTED", "a"),
        signals(T0, json!({"Gear": gear("D"), "Odometer": number(1000.0)})),
        speed(T0 + MINUTE, 1, 40.0),
        link(lost, "DISCONNECTED", "a"),
        link(back, "CONNECTED", "b"),
    ];
    (recording, back)
}

#[test]
fn speeds_without_a_gear_keep_a_drive_whole_through_a_later_stop() {
    for loss in [45 * SECOND, 5 * MINUTE] {
        let (mut recording, back) = drive_across_a_loss(loss);
        recording.push(speed(back + MINUTE, 2, 40.0));
        recording.push(speed(back + 2 * MINUTE, 3, 40.0));
        for step in 3..=17 {
            recording.push(signals(
                back + step * MINUTE,
                json!({"InsideTemp": number(step as f64)}),
            ));
        }
        recording.push(speed(back + 18 * MINUTE, 4, 40.0));
        let end = back + 19 * MINUTE;
        recording.push(signals(end, json!({"Gear": gear("P"), "VehicleSpeed": number(0.0)})));
        let (_home, report, stored) = run(&recording);
        assert_eq!(report.drives_closed, 1, "{loss}: {:?}", stored.drives);
        assert_eq!(stored.drives[0]["start_date_ms"], T0, "{loss}");
        assert_eq!(stored.drives[0]["end_date_ms"], end, "{loss}");
    }
}

#[test]
fn a_zero_speed_after_a_loss_leaves_the_gear_unknown() {
    for loss in [45 * SECOND, 5 * MINUTE] {
        let (mut recording, back) = drive_across_a_loss(loss);
        recording.push(speed(back + MINUTE, 2, 0.0));
        recording.push(signals(back + 2 * MINUTE, json!({"InsideTemp": number(20.0)})));
        let (home, report, _) = run(&recording);
        let state = latest(&store_dir(&home), &report);
        assert_eq!(state["drive_state"]["shift_state"], Value::Null, "{loss}");
    }
}

/// Sixty minutes of charging at 0.1 kWh a minute with one odometer reading, at
/// the start, then twenty minutes lost. `before` is a state stated just before
/// the loss.
fn charge_across_a_loss(before: Option<&str>) -> Vec<Vec<u8>> {
    let mut recording = vec![
        link(T0 - SECOND, "CONNECTED", "a"),
        signals(
            T0,
            json!({"DetailedChargeState": detailed("Charging"), "Odometer": number(1000.0),
                   "Location": place(0)}),
        ),
    ];
    for step in 0..=60 {
        recording.push(signals(
            T0 + step * MINUTE,
            json!({"DCChargingEnergyIn": number(step as f64 / 10.0)}),
        ));
    }
    let lost = T0 + 60 * MINUTE + SECOND;
    if let Some(name) = before {
        let at = lost - SECOND / 2;
        recording.push(signals(at, json!({"DetailedChargeState": detailed(name)})));
    }
    recording.push(link(lost, "DISCONNECTED", "a"));
    recording.push(link(lost + 20 * MINUTE, "CONNECTED", "b"));
    recording
}

fn assert_one_charge(stored: &Stored, end: i64, kwh: f64) {
    assert_eq!(stored.charges.len(), 1, "{:?}", stored.charges);
    let row = &stored.charges[0];
    assert_eq!(row["start_date_ms"], T0);
    assert_eq!(row["end_date_ms"], end);
    assert_eq!(row["start_latitude"], 10.0);
    let added = row["charge_energy_added"].as_f64().unwrap();
    assert!((added - kwh).abs() < 1e-9, "{added}");
}

#[test]
fn a_counter_that_rises_keeps_one_charge_with_its_place() {
    for before in [None, Some("Stopped"), Some("NoPower")] {
        let mut recording = charge_across_a_loss(before);
        for step in 82..=141 {
            recording.push(signals(
                T0 + step * MINUTE,
                json!({"DCChargingEnergyIn": number(7.6 + (step - 82) as f64 / 10.0)}),
            ));
        }
        let end = T0 + 142 * MINUTE;
        recording.push(signals(end, json!({"DetailedChargeState": detailed("Complete")})));
        let (_home, _, stored) = run(&recording);
        assert_one_charge(&stored, end, 13.5);
    }
}

#[test]
fn a_counter_that_comes_with_the_end_of_a_charge_is_kept() {
    for name in ["Disconnected", "Complete"] {
        let mut recording = charge_across_a_loss(None);
        let end = T0 + 82 * MINUTE;
        recording.push(signals(
            end,
            json!({"DetailedChargeState": detailed(name), "DCChargingEnergyIn": number(6.3)}),
        ));
        let (_home, _, stored) = run(&recording);
        assert_one_charge(&stored, end, 6.3);
    }
}

#[test]
fn a_counter_that_fell_after_a_loss_is_another_charge() {
    let mut recording = charge_across_a_loss(None);
    // It starts near zero and passes the 6 kWh of before the loss.
    for step in 82..=152 {
        recording.push(signals(
            T0 + step * MINUTE,
            json!({"DCChargingEnergyIn": number((step - 81) as f64 / 10.0)}),
        ));
    }
    recording.push(signals(
        T0 + 153 * MINUTE,
        json!({"DetailedChargeState": detailed("Disconnected")}),
    ));
    let (_home, _, stored) = run(&recording);
    assert_one_charge(&stored, T0 + 60 * MINUTE, 6.0);
}

#[test]
fn a_small_fall_of_the_counter_after_a_loss_is_the_same_charge() {
    let mut recording = charge_across_a_loss(Some("Stopped"));
    // Back after five minutes instead of twenty.
    let lost = T0 + 60 * MINUTE + SECOND;
    recording.pop();
    recording.push(link(lost + 5 * MINUTE, "CONNECTED", "b"));
    recording.push(signals(T0 + 66 * MINUTE, json!({"DCChargingEnergyIn": number(5.97)})));
    for step in 80..=154 {
        recording.push(signals(
            T0 + step * MINUTE,
            json!({"DCChargingEnergyIn": number(6.1 + (step - 80) as f64 / 10.0)}),
        ));
    }
    let end = T0 + 155 * MINUTE;
    recording.push(signals(end, json!({"DetailedChargeState": detailed("Complete")})));
    let (_home, _, stored) = run(&recording);
    assert_one_charge(&stored, end, 13.5);
}

#[test]
fn a_charging_state_beside_a_risen_counter_keeps_one_charge() {
    for name in ["Charging", "Stopped"] {
        let mut recording = charge_across_a_loss(None);
        recording.push(signals(
            T0 + 82 * MINUTE,
            json!({"DetailedChargeState": detailed(name), "DCChargingEnergyIn": number(8.2)}),
        ));
        let end = T0 + 83 * MINUTE;
        recording.push(signals(end, json!({"DetailedChargeState": detailed("Complete")})));
        let (_home, _, stored) = run(&recording);
        assert_one_charge(&stored, end, 8.2);
    }
}

#[test]
fn a_car_that_moves_keeps_no_charge_beside_a_charging_state() {
    for moving in [json!({"VehicleSpeed": number(30.0)}), json!({"Gear": gear("D")})] {
        let mut recording = charge_across_a_loss(None);
        let mut data = moving;
        data["DetailedChargeState"] = detailed("Charging");
        data["DCChargingEnergyIn"] = number(8.2);
        recording.push(signals(T0 + 82 * MINUTE, data));
        let (home, report, stored) = run(&recording);
        let state = latest(&store_dir(&home), &report);
        assert_eq!(state["vehicle_state"]["odometer"], Value::Null);
        let old = stored.charges.iter().find(|row| row["start_date_ms"] == T0).unwrap();
        assert_eq!(old["end_date_ms"], T0 + 60 * MINUTE);
    }
}

/// The odometer and its time that the current row states.
fn current_odometer(recording: &[Vec<u8>]) -> (Value, Value) {
    let (home, report, _) = run(recording);
    stored_odometer(&store_dir(&home), &report)
}

fn stored_odometer(data_dir: &Path, report: &ReplayReport) -> (Value, Value) {
    let store = HubStore::initialize(data_dir).unwrap();
    let mut current = store.current_observations_for_vehicle(report.vehicle_id).unwrap();
    let payload = current.remove(0).payload;
    let odometer = payload["provider_raw_json"]["response"]["vehicle_state"]["odometer"].clone();
    (odometer, payload[ODOMETER_TIME_KEY].clone())
}

#[test]
fn charge_restore_odometer_same_time_as_a_loss_keeps_its_clock() {
    let mut recording = charge_across_a_loss(None);
    // In the millisecond of the disconnect.
    let lost = T0 + 60 * MINUTE + SECOND;
    recording.push(signals(lost, json!({"Odometer": number(1001.0)})));
    recording.push(energy_in(T0 + 82 * MINUTE, 8.2));
    assert_eq!(current_odometer(&recording), (json!(1001.0), json!(lost)), "restored");

    // The same value, stated again, is a new reading.
    let again = T0 + 83 * MINUTE;
    recording.push(signals(again, json!({"Odometer": number(1001.0)})));
    assert_eq!(current_odometer(&recording), (json!(1001.0), json!(again)), "repeated");
}

/// When the risen counter restores the charge of [`charge_across_a_loss`].
const RESTORED: i64 = T0 + 82 * MINUTE;

/// The odometer time that the saved accumulator state keeps.
fn kept_odometer_time(data_dir: &Path, report: &ReplayReport) -> Value {
    let store = HubStore::initialize(data_dir).unwrap();
    let bytes = store.load_receiver_state(report.vehicle_id).unwrap().unwrap();
    serde_json::from_slice::<Value>(&bytes).unwrap()["field_watermarks"]["odometer"].clone()
}

/// An export, and a store as earlier programs left it, which dated the restored
/// odometer at the counter. A counter message that also states the same
/// odometer gives that payload and those clocks, so it stands in for them.
/// `tail` adds a later row that carries the old time on.
fn redated_store(tail: bool) -> (tempfile::TempDir, Vec<Vec<u8>>) {
    let mut recording = charge_across_a_loss(None);
    let mut explicit = recording.clone();
    recording.push(energy_in(RESTORED, 8.2));
    explicit.push(signals(
        RESTORED,
        json!({"DCChargingEnergyIn": number(8.2), "Odometer": number(1000.0)}),
    ));
    if tail {
        recording.push(later(RESTORED + MINUTE));
        explicit.push(later(RESTORED + MINUTE));
    }
    // The export itself now keeps the time of the car's statement.
    assert_eq!(current_odometer(&recording), (json!(1000.0), json!(T0)), "{tail}");
    let (home, report, _) = run(&explicit);
    let data_dir = store_dir(&home);
    assert_eq!(stored_odometer(&data_dir, &report), (json!(1000.0), json!(RESTORED)));
    assert_eq!(kept_odometer_time(&data_dir, &report), RESTORED);
    (home, recording)
}

#[test]
fn charge_restore_odometer_redated_store_is_unchanged_by_its_export() {
    for tail in [false, true] {
        let (home, recording) = redated_store(tail);
        let data_dir = store_dir(&home);
        // Every row, the accumulator state included, and no new observation.
        assert_changes_nothing(&recording, &data_dir);
        assert_changes_nothing(&recording, &data_dir);
    }
}

#[test]
fn charge_restore_odometer_unhinted_redated_store_is_unchanged_by_its_export() {
    for tail in [false, true] {
        let (home, recording) = redated_store(tail);
        let data_dir = store_dir(&home);
        remove_odometer_hint(&HubStore::initialize(&data_dir).unwrap().open().unwrap());
        assert_changes_nothing(&recording, &data_dir);
        assert_changes_nothing(&recording, &data_dir);
    }
}

#[test]
fn charge_restore_odometer_redated_store_takes_a_correction_or_extension() {
    let next = RESTORED + MINUTE;
    // What is added to the export, and the odometer and time then current.
    for (added, miles, at) in [
        // A correction in the millisecond of the newest stored row.
        (signals(RESTORED, json!({"Odometer": number(1001.0)})), 1001.0, RESTORED),
        (signals(next, json!({"Odometer": number(1001.0)})), 1001.0, next),
        // The same value, newer than the time stored for it.
        (signals(next, json!({"Odometer": number(1000.0)})), 1000.0, next),
        // No odometer: the car's own statement keeps its time.
        (later(next), 1000.0, T0),
    ] {
        let (home, mut recording) = redated_store(false);
        let data_dir = store_dir(&home);
        recording.push(added);
        let report = replay(&recording, &data_dir).unwrap();
        assert_eq!(report.observations_inserted, 1, "{miles} {at}");
        assert_eq!(stored_odometer(&data_dir, &report), (json!(miles), json!(at)));
        assert_eq!(kept_odometer_time(&data_dir, &report), at, "{miles}");
        assert_changes_nothing(&recording, &data_dir);
    }
}

/// A charge of 10 kWh on connection `a` that completes and stays plugged in.
fn completed_charge() -> Vec<Vec<u8>> {
    let mut recording = vec![link(T0 - SECOND, "CONNECTED", "a")];
    recording.extend(charge(T0));
    recording.pop();
    recording.push(signals(
        T0 + 21 * MINUTE,
        json!({"DetailedChargeState": detailed("Complete")}),
    ));
    recording
}

fn energy_in(at: i64, kwh: f64) -> Vec<u8> {
    signals(at, json!({"DCChargingEnergyIn": number(kwh)}))
}

/// The charging state and the energy added that the newest row states.
fn newest_charge(recording: &[Vec<u8>]) -> (Value, Value) {
    use std::os::unix::fs::PermissionsExt;
    // A new store runs every schema step, so these many short replays each start
    // from a copy of one empty replay store.
    static EMPTY: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    let empty = EMPTY.get_or_init(|| {
        let home = tempfile::tempdir().unwrap();
        let data_dir = store_dir(&home);
        let connection = open_own_store(&data_dir).unwrap().open().unwrap();
        let busy: i64 = connection
            .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |row| row.get(0))
            .unwrap();
        assert_eq!(busy, 0, "the whole store is in its main file");
        std::fs::read(data_dir.join("hub.sqlite")).unwrap()
    });
    let home = tempfile::tempdir().unwrap();
    let data_dir = store_dir(&home);
    create_private_dir(&data_dir).unwrap();
    std::fs::write(data_dir.join(MARKER), b"").unwrap();
    let database = data_dir.join("hub.sqlite");
    std::fs::write(&database, empty).unwrap();
    std::fs::set_permissions(&database, std::fs::Permissions::from_mode(0o600)).unwrap();
    let report = replay(recording, &data_dir).unwrap();
    let state = latest(&data_dir, &report);
    let charge = &state["charge_state"];
    (charge["charging_state"].clone(), charge["charge_energy_added"].clone())
}

#[test]
fn the_counter_of_a_completed_charge_is_no_reading_of_the_next_one() {
    let back = T0 + 600 * MINUTE;
    // The end of the connection reported, and never reported.
    for reported in [true, false] {
        // The old counter before, at and after the status of the new one.
        for offset in [-SECOND, 0, SECOND] {
            let mut recording = completed_charge();
            if reported {
                recording.push(link(T0 + 22 * MINUTE, "DISCONNECTED", "a"));
            }
            recording.push(link(back, "CONNECTED", "b"));
            recording.push(energy_in(back + offset, 10.0));
            recording.push(energy_in(back + 2 * SECOND, 10.0));
            recording.push(signals(
                back + MINUTE,
                json!({"DetailedChargeState": detailed("Charging")}),
            ));
            let case = (reported, offset);
            assert_eq!(newest_charge(&recording), (json!("Charging"), Value::Null), "{case:?}");
            // The first other value is the car's own.
            recording.push(energy_in(back + 2 * MINUTE, 0.5));
            assert_eq!(newest_charge(&recording).1, json!(0.5), "{case:?}");
        }
    }
}

#[test]
fn a_counter_that_came_too_late_for_the_ending_is_still_an_old_one() {
    let mut recording = completed_charge();
    recording.push(energy_in(T0 + 22 * MINUTE, 10.4));
    recording.push(link(T0 + 23 * MINUTE, "DISCONNECTED", "a"));
    let back = T0 + 600 * MINUTE;
    recording.push(link(back, "CONNECTED", "b"));
    recording.push(energy_in(back, 10.4));
    recording.push(signals(back + MINUTE, json!({"DetailedChargeState": detailed("Charging")})));
    assert_eq!(newest_charge(&recording), (json!("Charging"), Value::Null));
}

#[test]
fn a_charge_that_goes_on_from_the_old_counter_is_confirmed_after_a_second_loss() {
    let mut recording = completed_charge();
    recording.push(link(T0 + 22 * MINUTE, "DISCONNECTED", "a"));
    let back = T0 + 600 * MINUTE;
    recording.push(link(back, "CONNECTED", "b"));
    // In one message, the state does not make the old counter a reading.
    recording.push(signals(
        back,
        json!({"DetailedChargeState": detailed("Charging"), "DCChargingEnergyIn": number(10.0)}),
    ));
    assert_eq!(newest_charge(&recording), (json!("Charging"), Value::Null));
    recording.push(link(back + MINUTE, "DISCONNECTED", "b"));
    recording.push(link(back + 10 * MINUTE, "CONNECTED", "c"));
    recording.push(energy_in(back + 11 * MINUTE, 10.5));
    assert_eq!(newest_charge(&recording), (json!("Charging"), json!(10.5)));
}

#[test]
fn a_late_counter_can_depend_on_a_connection_almost_a_minute_after_the_charge() {
    let end = T0 + 6 * MINUTE;
    // The first connection ends 1 ms before the late counter. It loses nothing
    // only if another opens within 30 seconds of that end.
    let lost = end + 30 * SECOND - 1;
    for (back, kwh) in [(lost + 30 * SECOND, 1.2), (lost + 30 * SECOND + 1, 1.0)] {
        let mut recording = vec![link(T0 - SECOND, "CONNECTED", "a")];
        for step in 0..=5 {
            recording.push(signals(
                T0 + step * MINUTE,
                json!({"DetailedChargeState": detailed("Charging"),
                       "DCChargingEnergyIn": number(step as f64 / 5.0)}),
            ));
        }
        recording.push(signals(end, json!({"DetailedChargeState": detailed("Complete")})));
        recording.push(link(lost, "DISCONNECTED", "a"));
        recording.push(energy_in(end + 30 * SECOND, 1.2));
        recording.push(link(back, "CONNECTED", "b"));

        let (home, report, stored) = run(&recording);
        assert_eq!(report.charges_closed, 1, "{back}");
        assert_one_closed_charge(&stored, end, kwh);
        let data_dir = store_dir(&home);
        assert_changes_nothing(&recording, &data_dir);
        assert_one_closed_charge(&self::stored(&data_dir, &report), end, kwh);
    }
}

fn assert_one_closed_charge(stored: &Stored, end: i64, kwh: f64) {
    assert_eq!(stored.charges.len(), 1, "{:?}", stored.charges);
    let row = &stored.charges[0];
    assert_eq!(row["start_date_ms"], T0);
    assert_eq!(row["end_date_ms"], end);
    let added = row["charge_energy_added"].as_f64().unwrap();
    assert!((added - kwh).abs() < 1e-9, "{added}");
}

/// Any later record, which only moves the newest time of a recording on.
fn later(at: i64) -> Vec<u8> {
    signals(at, json!({"InsideTemp": number(20.0)}))
}

#[test]
fn replay_settled_holds_a_charge_end_until_no_connection_can_decide_it() {
    let end = T0 + 6 * MINUTE;
    let lost = end + 30 * SECOND - 1;
    // The last moment a connection saves the late counter, and 1 ms after it.
    for (back, kwh) in [(end + MINUTE - 1, 1.2), (end + MINUTE, 1.0)] {
        let mut recording = vec![link(T0 - SECOND, "CONNECTED", "a")];
        for step in 0..=5 {
            recording.push(signals(
                T0 + step * MINUTE,
                json!({"DetailedChargeState": detailed("Charging"),
                       "DCChargingEnergyIn": number(step as f64 / 5.0)}),
            ));
        }
        recording.push(signals(end, json!({"DetailedChargeState": detailed("Complete")})));
        recording.push(link(lost, "DISCONNECTED", "a"));
        recording.push(energy_in(end + 30 * SECOND, 1.2));
        recording.push(later(end + MINUTE - 2));

        let home = tempfile::tempdir().unwrap();
        let data_dir = store_dir(&home);
        let unpublished = |recording: &[Vec<u8>]| {
            let report = replay_settled(recording, &data_dir).unwrap();
            assert_eq!(report.charges_closed, 0, "{back}");
            let charges = self::stored(&data_dir, &report).charges;
            assert!(charges.is_empty(), "{back}: {charges:?}");
        };
        unpublished(&recording);
        recording.push(link(back, "CONNECTED", "b"));
        recording.push(later(end + MINUTE));
        unpublished(&recording);

        recording.push(later(end + MINUTE + 1));
        let report = replay_settled(&recording, &data_dir).unwrap();
        assert_eq!(report.charges_closed, 1, "{back}");
        assert_one_closed_charge(&self::stored(&data_dir, &report), end, kwh);

        let before = everything(&data_dir);
        let again = replay_settled(&recording, &data_dir).unwrap();
        assert_eq!((again.observations_inserted, again.charges_closed), (0, 0), "{back}");
        assert_eq!(everything(&data_dir), before, "{back}");

        // The ordinary replay adds what was only context, and keeps the charge.
        let full = replay(&recording, &data_dir).unwrap();
        assert!(full.observations_inserted > 0, "{back}");
        assert_eq!(full.charges_closed, 0, "{back}");
        assert_one_closed_charge(&self::stored(&data_dir, &full), end, kwh);
        assert_changes_nothing(&recording, &data_dir);
    }
}

#[test]
fn replay_settled_holds_a_reading_after_a_silence_for_its_connection() {
    let reading = T0 + 20 * MINUTE;
    let mut recording = vec![
        link(T0 - MINUTE, "CONNECTED", "a"),
        signals(T0, json!({"Gear": gear("D"), "Odometer": number(1000.0)})),
        later(reading),
        later(reading + 30 * SECOND - 1),
    ];
    let home = tempfile::tempdir().unwrap();
    let data_dir = store_dir(&home);
    let report = replay_settled(&recording, &data_dir).unwrap();
    assert_eq!(latest(&data_dir, &report)["drive_state"]["shift_state"], "D");

    recording.push(link(reading + 30 * SECOND, "CONNECTED", "b"));
    recording.push(later(reading + MINUTE + 1));
    let report = replay_settled(&recording, &data_dir).unwrap();
    let state = latest(&data_dir, &report);
    assert_eq!(state["climate_state"]["inside_temp"], 20.0);
    assert_eq!(state["drive_state"]["shift_state"], Value::Null);
    assert_eq!(state["vehicle_state"]["odometer"], Value::Null);
}

/// When D is stated, after forty minutes in Park.
const DEPARTURE: i64 = T0 + 42 * MINUTE;

fn tyre(at: i64) -> Vec<u8> {
    signals(at, json!({"TpmsPressureFl": number(2.9)}))
}

/// Parked at 1000 miles with only climate data, across one brief reconnection,
/// then one mile at 30 mph from the first odometer of the drive, 1012 miles.
/// `tyre_at` is the time of a tyre pressure relative to D.
fn drive_after_a_long_park(tyre_at: Option<i64>, first_miles: f64) -> Vec<Vec<u8>> {
    let mut recording = vec![
        link(T0 - SECOND, "CONNECTED", "a"),
        signals(T0, json!({"Gear": gear("P"), "Odometer": number(1000.0)})),
    ];
    recording.extend((1..=8).map(|step| later(T0 + step * 5 * MINUTE)));
    recording.push(link(T0 + 21 * MINUTE, "DISCONNECTED", "a"));
    recording.push(link(T0 + 21 * MINUTE + 20 * SECOND, "CONNECTED", "b"));
    recording.push(signals(DEPARTURE, json!({"Gear": gear("D")})));
    recording.extend(tyre_at.map(|offset| tyre(DEPARTURE + offset)));
    for (step, miles) in [first_miles, 1012.5, 1013.0].into_iter().enumerate() {
        let step = step as i64;
        recording.push(signals(
            DEPARTURE + 25 * SECOND + step * MINUTE,
            json!({"Location": place(step), "VehicleSpeed": number(30.0),
                   "Odometer": number(miles)}),
        ));
    }
    recording.push(signals(
        DEPARTURE + 3 * MINUTE,
        json!({"Gear": gear("P"), "VehicleSpeed": number(0.0)}),
    ));
    recording.sort_by_key(|bytes| {
        serde_json::from_slice::<Value>(bytes).unwrap()["timestamp_ms"].as_i64()
    });
    recording
}

fn assert_one_mile(stored: &Stored, case: &str) {
    assert_eq!(stored.drives.len(), 1, "{case}: {:?}", stored.drives);
    let drive = &stored.drives[0];
    assert_eq!(drive["start_date_ms"], DEPARTURE, "{case}");
    assert_eq!(drive["end_date_ms"], DEPARTURE + 3 * MINUTE, "{case}");
    let distance = drive["distance_km"].as_f64().unwrap();
    assert!((distance - 1.609344).abs() < 1e-6, "{case}: {distance} km");
}

/// One mile in one replay, on a repeat, after a restart before the first new
/// odometer, and settled then finished. Speed and points are those of the same
/// drive without a tyre pressure.
fn assert_a_one_mile_drive(recording: &[Vec<u8>]) {
    let (home, _, whole) = run(recording);
    assert_one_mile(&whole, "whole");
    let (_control_home, _, control) = run(&drive_after_a_long_park(None, 1012.0));
    assert_eq!(whole.positions.len(), control.positions.len());
    assert_eq!(whole.drives[0]["speed_max"], control.drives[0]["speed_max"]);
    assert_changes_nothing(recording, &store_dir(&home));

    let restarted = tempfile::tempdir().unwrap();
    let data_dir = store_dir(&restarted);
    let cut = recording.len() - 4;
    replay(&recording[..cut], &data_dir).unwrap();
    let report = replay(recording, &data_dir).unwrap();
    assert_one_mile(&stored(&data_dir, &report), "restarted");

    let growing = tempfile::tempdir().unwrap();
    let data_dir = store_dir(&growing);
    let mut export = recording.to_vec();
    export.push(later(DEPARTURE + 5 * MINUTE));
    let report = replay_settled(&export, &data_dir).unwrap();
    assert_one_mile(&stored(&data_dir, &report), "settled");
    let report = replay(&export, &data_dir).unwrap();
    assert_one_mile(&stored(&data_dir, &report), "finished");
}

#[test]
fn odometer_age_a_new_value_alone_measures_one_mile() {
    assert_a_one_mile_drive(&drive_after_a_long_park(None, 1012.0));
}

#[test]
fn odometer_age_a_tyre_pressure_after_d_does_not_renew_it() {
    assert_a_one_mile_drive(&drive_after_a_long_park(Some(10 * SECOND), 1012.0));
}

#[test]
fn odometer_age_a_tyre_pressure_before_d_does_not_renew_it() {
    assert_a_one_mile_drive(&drive_after_a_long_park(Some(-10 * SECOND), 1012.0));
}

#[test]
fn odometer_age_a_value_measured_within_ten_minutes_starts_the_drive() {
    // Measured five minutes before D. The first value in D is 0.2 miles on, so
    // one mile needs the earlier one.
    for tyre_at in [None, Some(-10 * SECOND), Some(10 * SECOND)] {
        let mut recording = drive_after_a_long_park(tyre_at, 1012.2);
        // The replay sorts by time.
        recording.push(signals(DEPARTURE - 5 * MINUTE, json!({"Odometer": number(1012.0)})));
        let (_home, _, stored) = run(&recording);
        assert_one_mile(&stored, &format!("{tyre_at:?}"));
    }
}

#[test]
fn odometer_age_the_old_value_stays_current_until_a_new_one() {
    for tyre_at in [None, Some(-10 * SECOND), Some(10 * SECOND)] {
        let recording = drive_after_a_long_park(tyre_at, 1012.0);
        // All but the three readings of the drive and its Park.
        let (home, report, _) = run(&recording[..recording.len() - 4]);
        let state = latest(&store_dir(&home), &report);
        assert_eq!(state["vehicle_state"]["odometer"], 1000.0, "{tyre_at:?}");
    }
}

/// The lifecycle state as stored.
fn session(connection: &rusqlite::Connection) -> Value {
    let bytes: Vec<u8> = connection
        .query_row("SELECT open_session_json FROM vehicle_lifecycle_state", [], |row| row.get(0))
        .unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

/// Remove the odometer time from every row, as a store from before it has none.
pub(super) fn remove_odometer_hint(connection: &rusqlite::Connection) {
    for table in ["raw_observations", "current_observations"] {
        let rows: Vec<(i64, String)> = connection
            .prepare(&format!("SELECT observation_id, payload_json FROM {table}"))
            .unwrap()
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        let mut hinted = 0;
        for (id, payload) in rows {
            let mut payload: Value = serde_json::from_str(&payload).unwrap();
            hinted += usize::from(
                payload.as_object_mut().unwrap().remove(ODOMETER_TIME_KEY).is_some(),
            );
            let payload = serde_json::to_string(&payload).unwrap();
            connection
                .execute(
                    &format!(
                        "UPDATE {table} SET payload_json = ?1, payload_sha256 = ?2
                          WHERE observation_id = ?3"
                    ),
                    rusqlite::params![payload, Sha256::digest(&payload).as_slice(), id],
                )
                .unwrap();
        }
        // A lifecycle commit prunes the raw rows and keeps the current one.
        assert_eq!(hinted, usize::from(table == "current_observations"), "{table}");
    }
}

/// Leave the store as it was committed before rows had an odometer time: no
/// hint in any row, and the odometer dated by its vehicle group at `group_ms`.
fn make_unhinted(data_dir: &Path, group_ms: i64) {
    let store = HubStore::initialize(data_dir).unwrap();
    let connection = store.open().unwrap();
    remove_odometer_hint(&connection);
    let mut state = session(&connection);
    assert_eq!(state["last_odometer_fact_ms"], T0);
    assert_eq!(state["parked_snapshot"]["seen_at_ms"], T0);
    state["last_odometer_fact_ms"] = json!(group_ms);
    state["parked_snapshot"]["seen_at_ms"] = json!(group_ms);
    connection
        .execute(
            "UPDATE vehicle_lifecycle_state SET open_session_json = ?1",
            [serde_json::to_vec(&state).unwrap()],
        )
        .unwrap();
}

#[test]
fn odometer_age_an_unhinted_store_is_repeated_and_then_takes_a_new_value() {
    let mut recording = drive_after_a_long_park(Some(-10 * SECOND), 1012.0);
    // Up to the tyre pressure, which renewed the vehicle group and not the odometer.
    recording.truncate(recording.len() - 5);
    let (home, _, _) = run(&recording);
    let data_dir = store_dir(&home);
    make_unhinted(&data_dir, DEPARTURE - 10 * SECOND);

    assert_changes_nothing(&recording, &data_dir);
    assert_changes_nothing(&recording[..recording.len() - 1], &data_dir);
    let before = everything(&data_dir);

    let at = DEPARTURE + MINUTE;
    recording.push(signals(at, json!({"Odometer": number(1012.0)})));
    let report = replay(&recording, &data_dir).unwrap();
    assert_eq!(report.observations_inserted, 1);
    assert_eq!(latest(&data_dir, &report)["vehicle_state"]["odometer"], 1012.0);
    // The new observation was processed and pruned in the same commit.
    let after = everything(&data_dir);
    let raw = |tables: &[(&str, Vec<String>)]| {
        tables.iter().find(|(name, _)| *name == "raw_observations").unwrap().1.clone()
    };
    assert!(raw(&before).is_empty());
    assert!(raw(&after).is_empty());
    let state = session(&HubStore::initialize(&data_dir).unwrap().open().unwrap());
    assert_eq!(state["last_odometer_fact_ms"], at);
    let kept = state["parked_snapshot"]["odometer_km"].as_f64().unwrap();
    assert!((kept - 1012.0 * 1.609344).abs() < 1e-6, "{kept}");
    assert_changes_nothing(&recording, &data_dir);
}

#[test]
fn odometer_age_an_unhinted_store_keeps_a_paused_charge_whole() {
    let start = T0 + 40 * MINUTE;
    let end = start + 26 * MINUTE;
    let mut recording = vec![
        signals(T0, json!({"Gear": gear("P"), "Odometer": number(1000.0)})),
        tyre(T0 + 30 * MINUTE),
    ];
    let (home, _, _) = run(&recording);
    let data_dir = store_dir(&home);
    make_unhinted(&data_dir, T0 + 30 * MINUTE);

    // No odometer and no movement from here, and nothing for 14 minutes of the pause.
    let charging = |step: i64, name: &str, kwh: f64| {
        signals(
            start + step * MINUTE,
            json!({"DetailedChargeState": detailed(name), "DCChargingEnergyIn": number(kwh),
                   "ACChargingPower": number(7.0)}),
        )
    };
    recording.extend((0..=5).map(|step| charging(step, "Charging", step as f64 / 10.0)));
    recording.push(charging(6, "Stopped", 0.6));
    recording.extend((20..=25).map(|step| charging(step, "Charging", (step - 13) as f64 / 10.0)));
    recording.push(charging(26, "Complete", 1.3));

    let (_control_home, control_report, control) = run(&recording);
    let report = replay(&recording, &data_dir).unwrap();
    let upgraded = stored(&data_dir, &report);
    for (case, report, stored) in
        [("fresh", &control_report, &control), ("unhinted", &report, &upgraded)]
    {
        assert_eq!(stored.charges.len(), 1, "{case}: {:?}", stored.charges);
        assert_eq!(report.charges_closed, 1, "{case}");
        let charge = &stored.charges[0];
        assert_eq!(charge["start_date_ms"], start, "{case}");
        assert_eq!(charge["end_date_ms"], end, "{case}");
        let added = charge["charge_energy_added"].as_f64().unwrap();
        assert!((added - 1.3).abs() < 1e-9, "{case}: {added}");
    }
    assert_eq!(upgraded.samples.len(), control.samples.len());
    assert_changes_nothing(&recording, &data_dir);
}

/// Parked at 1000 miles, then a drive to 1001 miles whose first moving odometer
/// is 1000.2, 25 seconds after D. `departure` holds the envelopes at D.
fn drive_from_an_unchanged_odometer(departure: &[Value]) -> Vec<Vec<u8>> {
    let mut recording = vec![
        link(T0 - SECOND, "CONNECTED", "a"),
        signals(T0, json!({"Gear": gear("P"), "Odometer": number(1000.0)})),
    ];
    recording.extend((1..=8).map(|step| later(T0 + step * 5 * MINUTE)));
    recording.extend(departure.iter().map(|data| signals(DEPARTURE, data.clone())));
    for (step, miles) in [(0, 1000.2), (1, 1000.5), (2, 1001.0)] {
        recording.push(signals(
            DEPARTURE + 25 * SECOND + step * MINUTE,
            json!({"Location": place(step), "VehicleSpeed": number(30.0),
                   "Odometer": number(miles)}),
        ));
    }
    recording.push(signals(
        DEPARTURE + 3 * MINUTE,
        json!({"Gear": gear("P"), "VehicleSpeed": number(0.0)}),
    ));
    recording
}

fn assert_departure_drive(stored: &Stored, miles: f64, case: &str) {
    assert_eq!(stored.drives.len(), 1, "{case}: {:?}", stored.drives);
    let drive = &stored.drives[0];
    assert_eq!(drive["start_date_ms"], DEPARTURE, "{case}");
    assert_eq!(drive["end_date_ms"], DEPARTURE + 3 * MINUTE, "{case}");
    assert_eq!(drive["duration_min"].as_i64(), Some(3), "{case}");
    let distance = drive["distance_km"].as_f64().unwrap();
    assert!((distance - miles * 1.609344).abs() < 1e-6, "{case}: {distance} km");
}

#[test]
fn gear_odometer_without_a_departure_value_omits_the_unknown_movement() {
    let recording = drive_from_an_unchanged_odometer(&[json!({"Gear": gear("D")})]);
    let (_home, _, stored) = run(&recording);
    assert_departure_drive(&stored, 0.8, "no departure value");
}

#[test]
fn gear_odometer_an_explicit_repeat_at_departure_measures_one_mile() {
    let together = [json!({"Gear": gear("D"), "Odometer": number(1000.0)})];
    let apart = [json!({"Gear": gear("D")}), json!({"Odometer": number(1000.0)})];
    for (case, departure) in [("one envelope", &together[..]), ("two envelopes", &apart[..])] {
        let recording = drive_from_an_unchanged_odometer(departure);
        let (home, _, stored) = run(&recording);
        assert_departure_drive(&stored, 1.0, case);
        assert_changes_nothing(&recording, &store_dir(&home));
    }
}

#[test]
fn gear_odometer_a_departure_repeat_survives_a_restart_and_a_settled_call() {
    let mut recording = drive_from_an_unchanged_odometer(&[
        json!({"Gear": gear("D")}),
        json!({"Odometer": number(1000.0)}),
    ]);
    let home = tempfile::tempdir().unwrap();
    let data_dir = store_dir(&home);
    // Without the last reading and Park, the settled part ends with D.
    let first = replay_settled(&recording[..recording.len() - 2], &data_dir).unwrap();
    assert_eq!(first.drives_closed, 0);
    assert_eq!(latest(&data_dir, &first)["drive_state"]["shift_state"], "D");

    recording.push(later(DEPARTURE + 5 * MINUTE));
    let report = replay_settled(&recording, &data_dir).unwrap();
    assert_eq!(report.drives_closed, 1);
    assert_departure_drive(&stored(&data_dir, &report), 1.0, "settled");
    let before = everything(&data_dir);
    let again = replay_settled(&recording, &data_dir).unwrap();
    assert_eq!((again.observations_inserted, again.drives_closed), (0, 0));
    assert_eq!(everything(&data_dir), before);

    let report = replay(&recording, &data_dir).unwrap();
    assert_departure_drive(&stored(&data_dir, &report), 1.0, "finished");
    assert_changes_nothing(&recording, &data_dir);
}
