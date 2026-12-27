// SPDX-License-Identifier: AGPL-3.0-only

//! What a lost Park, a lost end of a connection or a long loss must not do to
//! a charge or a drive.

use super::*;

const SECOND: i64 = 1_000;

fn link(at: i64, status: &str, id: &str) -> Vec<u8> {
    envelope(at, "connectivity", json!({"Status": status, "ConnectionId": id}))
}

fn state(at: i64, name: &str) -> Vec<u8> {
    signals(at, json!({"DetailedChargeState": detailed(name)}))
}

fn counter(at: i64, kwh: f64) -> Vec<u8> {
    signals(at, json!({"DCChargingEnergyIn": number(kwh)}))
}

fn level(at: i64, percent: f64) -> Vec<u8> {
    signals(at, json!({"BatteryLevel": number(percent)}))
}

/// The start, end and energy of each charge, the oldest first.
fn charges(stored: &Stored) -> Vec<(i64, i64, f64)> {
    let mut rows: Vec<_> = stored
        .charges
        .iter()
        .map(|row| {
            (
                row["start_date_ms"].as_i64().unwrap(),
                row["end_date_ms"].as_i64().unwrap_or(-1),
                row["charge_energy_added"].as_f64().unwrap_or(-1.0),
            )
        })
        .collect();
    rows.sort_by_key(|row| row.0);
    rows
}

fn energy(stored: &Stored) -> f64 {
    charges(stored).iter().map(|row| row.2).sum()
}

/// A drive whose Park is never seen, then a charge of 10 kWh in twenty minutes
/// during which only the pack current also changes.
fn charge_after_a_missed_park(wait: i64) -> Vec<Vec<u8>> {
    let mut recording = drive(T0);
    recording.pop();
    let start = T0 + 8 * MINUTE + wait;
    recording.extend(charge(start));
    for step in 0..=20 {
        recording.push(signals(
            start + step * MINUTE + SECOND,
            json!({"PackCurrent": number(20.0 + step as f64), "PackVoltage": number(400.0)}),
        ));
    }
    recording
}

#[test]
fn a_missed_park_leaves_a_charge_in_one_row() {
    for wait in [24 * SECOND, 52 * MINUTE] {
        let (_home, report, stored) = run(&charge_after_a_missed_park(wait));
        let start = T0 + 8 * MINUTE + wait;
        assert_eq!(report.charges_closed, 1, "{wait}: {:?}", charges(&stored));
        assert_eq!(charges(&stored), [(start, start + 21 * MINUTE, 10.0)], "{wait}");
    }
}

/// Twenty minutes of charging on connection `a`, whose end is never reported.
fn charging_on_an_unended_connection() -> Vec<Vec<u8>> {
    let mut recording = vec![
        link(T0 - SECOND, "CONNECTED", "a"),
        signals(T0 - SECOND, json!({"Odometer": number(1000.0)})),
    ];
    recording.extend(charge(T0));
    recording.pop();
    recording
}

#[test]
fn a_connection_after_a_long_silence_forgets_the_charge_of_one_never_ended() {
    let next = T0 + 600 * MINUTE;
    // The first reading after the silence after, at and before the status.
    for offset in [SECOND, 0, -SECOND] {
        let mut recording = charging_on_an_unended_connection();
        recording.push(link(next, "CONNECTED", "b"));
        recording.push(level(next + offset, 40.0));
        recording.push(counter(next + 2 * SECOND, 10.0));
        recording.push(signals(
            next + MINUTE,
            json!({"Gear": gear("D"), "VehicleSpeed": number(30.0)}),
        ));
        let (_home, _, stored) = run(&recording);
        assert_eq!(charges(&stored), [(T0, T0 + 20 * MINUTE, 10.0)], "{offset}");
    }
}

/// Sixty minutes of charging at 0.1 kWh a minute, then fifteen minutes lost.
fn lost_while_charging() -> Vec<Vec<u8>> {
    let mut recording = vec![link(T0 - SECOND, "CONNECTED", "a"), state(T0, "Charging")];
    for step in 0..=60 {
        recording.push(counter(T0 + step * MINUTE, step as f64 / 10.0));
    }
    recording.push(link(T0 + 60 * MINUTE + SECOND, "DISCONNECTED", "a"));
    recording.push(link(T0 + 75 * MINUTE, "CONNECTED", "b"));
    recording
}

/// Only the counter goes on, to 13.5 kWh.
fn counter_goes_on(recording: &mut Vec<Vec<u8>>) {
    for step in 76..=135 {
        recording.push(counter(T0 + step * MINUTE, 7.6 + (step - 76) as f64 / 10.0));
    }
}

#[test]
fn a_counter_that_rises_after_a_long_loss_keeps_the_rest_of_the_charge() {
    let mut plain = lost_while_charging();
    counter_goes_on(&mut plain);
    // Another reading and the old counter come first.
    let mut preceded = lost_while_charging();
    preceded.push(level(T0 + 75 * MINUTE + SECOND, 55.0));
    preceded.push(counter(T0 + 75 * MINUTE + 2 * SECOND, 6.0));
    counter_goes_on(&mut preceded);
    for mut recording in [plain, preceded] {
        recording.push(state(T0 + 136 * MINUTE, "Complete"));
        let (_home, _, stored) = run(&recording);
        let rows = charges(&stored);
        assert!((energy(&stored) - 13.5).abs() < 1e-9, "{rows:?}");
        assert!(rows.len() <= 2, "{rows:?}");
        assert_eq!(rows.last().unwrap().1, T0 + 136 * MINUTE);
    }
}

#[test]
fn a_counter_is_no_evidence_when_it_repeats_or_the_car_has_moved() {
    let mut repeated = lost_while_charging();
    let mut moved = lost_while_charging();
    for step in 76..=90 {
        repeated.push(counter(T0 + step * MINUTE, 6.0));
    }
    moved.push(signals(
        T0 + 76 * MINUTE,
        json!({"DCChargingEnergyIn": number(7.0), "VehicleSpeed": number(30.0)}),
    ));
    moved.push(counter(T0 + 77 * MINUTE, 8.0));
    for recording in [repeated, moved] {
        let (_home, _, stored) = run(&recording);
        assert_eq!(charges(&stored), [(T0, T0 + 60 * MINUTE, 6.0)]);
    }
}

/// The car is back after a sleep, restates the old counter and then charges
/// 3 kWh.
fn charge_again_after_a_sleep(recording: &mut Vec<Vec<u8>>, old: f64) {
    let back = T0 + 120 * MINUTE;
    recording.push(link(back, "CONNECTED", "z"));
    recording.push(counter(back + SECOND, old));
    recording.push(state(back + 2 * SECOND, "Stopped"));
    recording.push(state(back + 3 * SECOND, "Charging"));
    for step in 0..=3 {
        recording.push(counter(back + 18 * SECOND + step * MINUTE, step as f64));
    }
    recording.push(state(back + 4 * MINUTE, "Complete"));
}

#[test]
fn the_old_counter_of_an_unplugged_charge_is_no_new_charge() {
    // With and without a loss between the last counter and the unplug.
    for lost_first in [false, true] {
        let mut recording = vec![link(T0 - SECOND, "CONNECTED", "a"), state(T0, "Charging")];
        for step in 0..=4 {
            recording.push(counter(T0 + step * MINUTE, step as f64 / 2.0));
        }
        let mut open = "a";
        if lost_first {
            recording.push(link(T0 + 4 * MINUTE + SECOND, "DISCONNECTED", "a"));
            recording.push(link(T0 + 5 * MINUTE + SECOND, "CONNECTED", "b"));
            open = "b";
        }
        recording.push(state(T0 + 5 * MINUTE + 2 * SECOND, "Disconnected"));
        recording.push(link(T0 + 6 * MINUTE, "DISCONNECTED", open));
        charge_again_after_a_sleep(&mut recording, 2.0);
        let (_home, _, stored) = run(&recording);
        let rows = charges(&stored);
        assert_eq!(rows.len(), 2, "{lost_first}: {rows:?}");
        assert_eq!([rows[0].2, rows[1].2], [2.0, 3.0], "{lost_first}: {rows:?}");
    }
}

/// Twenty minutes of charging to 10 kWh whose unplug never arrives.
fn charge_without_its_unplug() -> Vec<Vec<u8>> {
    let mut recording = charge(T0);
    recording.pop();
    recording
}

#[test]
fn a_car_that_drives_off_is_unplugged_though_the_unplug_never_arrived() {
    let mut recording = charge_without_its_unplug();
    for start in [T0 + 21 * MINUTE, T0 + 60 * MINUTE] {
        recording.extend(drive(start));
        recording.push(level(start + 15 * MINUTE, 40.0));
    }
    let (home, report, stored) = run(&recording);
    assert_eq!(charges(&stored).len(), 1, "{:?}", charges(&stored));
    assert_eq!(energy(&stored), 10.0);
    let newest = latest(&store_dir(&home), &report);
    assert_eq!(newest["charge_state"]["charging_state"], Value::Null);
    assert_eq!(newest["charge_state"]["charge_energy_added"], Value::Null);

    recording.extend(charge(T0 + 90 * MINUTE));
    let (_home, _, stored) = run(&recording);
    let added: Vec<_> = charges(&stored).iter().map(|row| row.2).collect();
    assert_eq!(added, [10.0, 10.0]);
}

#[test]
fn a_counter_driven_away_from_is_no_new_charge_after_a_later_loss() {
    // The car still states the charge when it drives off, or was lost before.
    for lost_first in [false, true] {
        let mut recording = vec![link(T0 - SECOND, "CONNECTED", "a")];
        recording.extend(charge_without_its_unplug());
        let mut open = "a";
        if lost_first {
            recording.push(link(T0 + 20 * MINUTE + 5 * SECOND, "DISCONNECTED", "a"));
            recording.push(link(T0 + 20 * MINUTE + 50 * SECOND, "CONNECTED", "b"));
            open = "b";
        }
        recording.extend(drive(T0 + 21 * MINUTE));
        recording.push(link(T0 + 45 * MINUTE, "DISCONNECTED", open));
        charge_again_after_a_sleep(&mut recording, 10.0);
        let (_home, _, stored) = run(&recording);
        let added: Vec<_> = charges(&stored).iter().map(|row| row.2).collect();
        assert_eq!(added, [10.0, 3.0], "{lost_first}");
    }
}

#[test]
fn a_counter_restated_after_a_loss_without_a_state_ends_with_the_drive() {
    // The old counter comes again before the drive, and may after its Park.
    for after_park in [false, true] {
        let mut recording = vec![link(T0 - SECOND, "CONNECTED", "a")];
        recording.extend(charge_without_its_unplug());
        recording.push(link(T0 + 20 * MINUTE + 5 * SECOND, "DISCONNECTED", "a"));
        recording.push(link(T0 + 20 * MINUTE + 50 * SECOND, "CONNECTED", "b"));
        recording.push(counter(T0 + 20 * MINUTE + 55 * SECOND, 10.0));
        recording.extend(drive(T0 + 21 * MINUTE));
        recording.push(level(T0 + 36 * MINUTE, 40.0));
        let (home, report, _) = run(&recording);
        let newest = latest(&store_dir(&home), &report);
        assert_eq!(newest["charge_state"]["charging_state"], Value::Null, "{after_park}");
        assert_eq!(newest["charge_state"]["charge_energy_added"], Value::Null, "{after_park}");

        let next = T0 + 40 * MINUTE;
        if after_park {
            recording.push(counter(next - 10 * SECOND, 10.0));
        }
        recording.push(state(next, "Charging"));
        for step in 0..=3 {
            recording.push(counter(next + (step + 1) * MINUTE, step as f64));
        }
        recording.push(state(next + 5 * MINUTE, "Complete"));
        let (_home, _, stored) = run(&recording);
        let added: Vec<_> = charges(&stored).iter().map(|row| row.2).collect();
        assert_eq!(added, [10.0, 3.0], "{after_park}");
    }
}

#[test]
fn a_state_between_two_losses_leaves_the_odometer_of_the_first_behind() {
    let mut recording = lost_while_charging();
    recording[1] = signals(
        T0,
        json!({"DetailedChargeState": detailed("Charging"), "Odometer": number(1000.0),
               "Location": place(0)}),
    );
    recording.pop();
    let lost = T0 + 60 * MINUTE + SECOND;
    recording.push(link(lost + 45 * SECOND, "CONNECTED", "b"));
    recording.push(state(lost + 46 * SECOND, "Charging"));
    recording.push(link(lost + MINUTE, "DISCONNECTED", "b"));
    recording.push(link(T0 + 75 * MINUTE, "CONNECTED", "c"));
    counter_goes_on(&mut recording);
    recording.push(state(T0 + 136 * MINUTE, "Complete"));
    let (_home, _, stored) = run(&recording);
    let mut rows = stored.charges.clone();
    rows.sort_by_key(|row| row["start_date_ms"].as_i64());
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert!((energy(&stored) - 13.5).abs() < 1e-9, "{rows:?}");
    assert_eq!(rows[0]["start_latitude"], 10.0, "{rows:?}");
    assert_eq!(rows[1]["start_latitude"], Value::Null, "{rows:?}");
}

#[test]
fn a_charge_stated_again_between_two_losses_goes_on() {
    let mut recording = lost_while_charging();
    recording.pop();
    let lost = T0 + 60 * MINUTE + SECOND;
    recording.push(link(lost + 45 * SECOND, "CONNECTED", "b"));
    // The counter has not changed, so it is not stated again.
    recording.push(state(lost + 46 * SECOND, "Charging"));
    recording.push(link(lost + MINUTE, "DISCONNECTED", "b"));
    recording.push(link(T0 + 75 * MINUTE, "CONNECTED", "c"));
    counter_goes_on(&mut recording);
    recording.push(state(T0 + 136 * MINUTE, "Complete"));
    let (_home, _, stored) = run(&recording);
    let rows = charges(&stored);
    assert!((energy(&stored) - 13.5).abs() < 1e-9, "{rows:?}");
    assert!(rows.len() <= 2, "{rows:?}");
    assert_eq!(rows.last().unwrap().1, T0 + 136 * MINUTE);
}

/// A recording that begins inside connection `a`, eight minutes before `b`
/// opens and ends.
fn begins_inside_a_connection() -> Vec<Vec<u8>> {
    let mut recording = drive(T0);
    recording.truncate(9);
    recording.push(link(T0 + 8 * MINUTE + SECOND, "CONNECTED", "b"));
    recording.push(link(T0 + 8 * MINUTE + 5 * SECOND, "DISCONNECTED", "b"));
    recording
}

#[test]
fn a_connection_that_began_before_the_recording_keeps_the_gear() {
    let mut recording = begins_inside_a_connection();
    for step in 9..=31 {
        recording.push(signals(T0 + step * MINUTE, json!({"InsideTemp": number(step as f64)})));
    }
    recording.push(signals(T0 + 32 * MINUTE, json!({"Gear": gear("P")})));
    let (_home, report, stored) = run(&recording);
    assert_eq!(report.drives_closed, 1);
    assert_eq!(stored.drives[0]["end_date_ms"], T0 + 32 * MINUTE);
}

#[test]
fn the_end_of_the_connection_the_recording_began_in_loses_the_car() {
    let mut recording = begins_inside_a_connection();
    recording.push(link(T0 + 9 * MINUTE, "DISCONNECTED", "a"));
    let (home, report, _) = run(&recording);
    assert_eq!(latest(&store_dir(&home), &report)["drive_state"], Value::Null);
}

/// When the connection is back, an hour after it was lost during a charge.
const BACK: i64 = T0 + 61 * MINUTE + SECOND;

/// A parked charge at 1000 miles whose connection is lost for an hour. The
/// counter has risen when it is back, and no odometer comes with it.
fn charge_restored_after_an_hour() -> Vec<Vec<u8>> {
    vec![
        link(T0 - SECOND, "CONNECTED", "a"),
        signals(
            T0,
            json!({"DetailedChargeState": detailed("Charging"), "DCChargingEnergyIn": number(5.0),
                   "Gear": gear("P"), "Location": place(0), "Odometer": number(1000.0)}),
        ),
        counter(T0 + MINUTE, 5.5),
        link(T0 + MINUTE + SECOND, "DISCONNECTED", "a"),
        link(BACK, "CONNECTED", "b"),
        counter(BACK + SECOND, 6.0),
        state(BACK + 2 * MINUTE, "Disconnected"),
    ]
}

/// D at `departure`, moving 25 seconds later at the first of three odometer
/// readings, a minute apart, and then Park.
fn drive_off(recording: &mut Vec<Vec<u8>>, departure: i64, miles: [f64; 3]) {
    recording.push(signals(departure, json!({"Gear": gear("D")})));
    for (step, miles) in (0..).zip(miles) {
        recording.push(signals(
            departure + 25 * SECOND + step * MINUTE,
            json!({"Location": place(step), "VehicleSpeed": number(30.0),
                   "Odometer": number(miles)}),
        ));
    }
    recording.push(signals(
        departure + 3 * MINUTE,
        json!({"Gear": gear("P"), "VehicleSpeed": number(0.0)}),
    ));
}

/// One charge of the whole counter, and one drive of one mile.
fn assert_a_charge_and_one_mile(stored: &Stored, departure: i64, case: &str) {
    assert_eq!(charges(stored), [(T0, BACK + 2 * MINUTE, 6.0)], "{case}");
    assert_eq!(stored.drives.len(), 1, "{case}: {:?}", stored.drives);
    let drive = &stored.drives[0];
    assert_eq!(drive["start_date_ms"], departure, "{case}");
    assert_eq!(drive["end_date_ms"], departure + 3 * MINUTE, "{case}");
    let distance = drive["distance_km"].as_f64().unwrap();
    assert!((distance - 1.609344).abs() < 1e-6, "{case}: {distance} km");
}

#[test]
fn charge_restore_odometer_keeps_its_old_time_into_the_next_drive() {
    let mut recording = charge_restored_after_an_hour();
    // Before the unplug, the car is still charging at the odometer it had.
    let (home, report, _) = run(&recording[..recording.len() - 1]);
    let restored = latest(&store_dir(&home), &report);
    assert_eq!(restored["charge_state"]["charging_state"], "Charging");
    assert_eq!(restored["vehicle_state"]["odometer"], 1000.0);

    let departure = BACK + 4 * MINUTE;
    drive_off(&mut recording, departure, [1030.0, 1030.5, 1031.0]);
    let (_home, report, stored) = run(&recording);
    assert_eq!((report.drives_closed, report.charges_closed), (1, 1));
    assert_a_charge_and_one_mile(&stored, departure, "whole");
}

#[test]
fn charge_restore_odometer_keeps_its_old_time_across_a_restart_and_a_repeat() {
    let mut recording = charge_restored_after_an_hour();
    let unplugged = recording.len();
    let departure = BACK + 4 * MINUTE;
    drive_off(&mut recording, departure, [1030.0, 1030.5, 1031.0]);
    // Restarted while the restored charge is open, and after its unplug.
    for cut in [unplugged - 1, unplugged] {
        let home = tempfile::tempdir().unwrap();
        let data_dir = store_dir(&home);
        replay(&recording[..cut], &data_dir).unwrap();
        let report = replay(&recording, &data_dir).unwrap();
        assert_a_charge_and_one_mile(&stored(&data_dir, &report), departure, &cut.to_string());
        assert_changes_nothing(&recording, &data_dir);
    }
}

#[test]
fn charge_restore_odometer_gives_way_to_one_the_car_sends() {
    // When the car sends its unchanged odometer, and when D follows, both
    // after the connection is back. The last D is more than ten minutes after
    // the counter rose, so only the odometer's own time makes it recent.
    for (sent, departure) in [
        (0, 4 * MINUTE),
        (SECOND, 4 * MINUTE),
        (3 * MINUTE, 4 * MINUTE),
        (8 * MINUTE, 12 * MINUTE),
    ] {
        let mut recording = charge_restored_after_an_hour();
        recording.push(signals(BACK + sent, json!({"Odometer": number(1000.0)})));
        // The first moving reading is 0.2 miles on, so one mile needs the
        // odometer sent before D.
        drive_off(&mut recording, BACK + departure, [1000.2, 1000.5, 1001.0]);
        let (_home, _, stored) = run(&recording);
        assert_a_charge_and_one_mile(&stored, BACK + departure, &sent.to_string());
    }
}

#[test]
fn charge_restore_odometer_upgrade_extends_a_redated_store_by_one_mile() {
    let recording = charge_restored_after_an_hour();
    let unplugged = recording.len();
    // As earlier programs stored it: the odometer dated at the risen counter.
    let mut explicit = recording.clone();
    explicit[unplugged - 2] = signals(
        BACK + SECOND,
        json!({"DCChargingEnergyIn": number(6.0), "Odometer": number(1000.0)}),
    );
    let departure = BACK + 4 * MINUTE;
    // No odometer at D, or one in the same millisecond.
    for (at_d, miles) in [(None, 1030.0), (Some(1030.0), 1030.2)] {
        let mut recording = recording.clone();
        drive_off(&mut recording, departure, [miles, 1030.5, 1031.0]);
        if let Some(odometer) = at_d {
            recording[unplugged] =
                signals(departure, json!({"Gear": gear("D"), "Odometer": number(odometer)}));
        }
        let (_home, _, fresh) = run(&recording);
        assert_a_charge_and_one_mile(&fresh, departure, &format!("fresh, {at_d:?}"));
        // Upgraded while the restored charge is open, and after its unplug.
        for (cut, tyre_at) in [
            (unplugged - 1, None),
            (unplugged, None),
            (unplugged - 1, Some(BACK + SECOND)),
            (unplugged, Some(BACK + 2 * MINUTE)),
        ] {
            let case = format!("{cut}, {at_d:?}, {tyre_at:?}");
            let home = tempfile::tempdir().unwrap();
            let data_dir = store_dir(&home);
            let report = replay(&explicit[..cut], &data_dir).unwrap();
            let store = HubStore::initialize(&data_dir).unwrap();
            let old = store.current_observations_for_vehicle(report.vehicle_id).unwrap();
            assert_eq!(old[0].payload[ODOMETER_TIME_KEY], BACK + SECOND, "{case}");
            // Cover both formats. Earlier stores had no time on the observation.
            if cut == unplugged {
                super::reconnects::remove_odometer_hint(&store.open().unwrap());
            }
            assert_changes_nothing(&recording[..cut], &data_dir);
            // A new tyre pressure can complete the last stored millisecond.
            let mut recording = recording.clone();
            if let Some(at) = tyre_at {
                recording.insert(cut, signals(at, json!({"TpmsPressureFl": number(2.9)})));
            }
            let report = replay(&recording, &data_dir).unwrap();
            let upgraded = stored(&data_dir, &report);
            assert_a_charge_and_one_mile(&upgraded, departure, &case);
            assert_eq!(upgraded.drives, fresh.drives, "{case}");
            assert_eq!(upgraded.charges, fresh.charges, "{case}");
            assert_changes_nothing(&recording, &data_dir);
        }
    }
}

#[test]
fn a_replay_that_fails_stores_no_part_of_the_recording() {
    let home = tempfile::tempdir().unwrap();
    let data_dir = store_dir(&home);
    replay(&drive(T0), &data_dir).unwrap();
    let count = || -> i64 {
        let store = HubStore::initialize(&data_dir).unwrap();
        let connection = store.open().unwrap();
        connection
            .query_row("SELECT COUNT(*) FROM materialised_positions", [], |row| row.get(0))
            .unwrap()
    };
    let before = count();
    let next = T0 + 600 * MINUTE;
    HubStore::initialize(&data_dir)
        .unwrap()
        .open()
        .unwrap()
        .execute_batch(&format!(
            "CREATE TRIGGER synthetic_failure BEFORE INSERT ON raw_observations
              WHEN NEW.observed_at_ms >= {} BEGIN SELECT RAISE(ABORT, 'synthetic'); END;",
            next + 9 * MINUTE
        ))
        .unwrap();
    let mut recording = drive(T0);
    recording.extend(drive(next));
    assert!(replay(&recording, &data_dir).is_err());
    assert_eq!(count(), before);
}

#[test]
fn an_unplugged_end_of_a_recording_saves_no_cable_or_fast_charger() {
    let at = T0 + 3 * MINUTE;
    let mut recording = vec![signals(
        T0 - MINUTE,
        json!({"Gear": gear("P"), "Location": place(0), "ChargingCableType": "IEC",
               "FastChargerPresent": true, "FastChargerType": "Supercharger"}),
    )];
    for step in 0..=2 {
        recording.push(signals(
            T0 + step * MINUTE,
            json!({"DetailedChargeState": "Charging", "DCChargingEnergyIn": number(step as f64)}),
        ));
    }
    recording.push(state(at, "Disconnected"));
    let (home, report, stored) = run(&recording);
    assert_eq!(report.charges_closed, 1);
    assert_eq!(stored.charges[0]["fast_charger_type"], "Supercharger");
    let store = HubStore::initialize(store_dir(&home)).unwrap();
    let saved: Value =
        serde_json::from_slice(&store.load_receiver_state(report.vehicle_id).unwrap().unwrap())
            .unwrap();
    for name in ["conn_charge_cable", "fast_charger_present", "fast_charger_type"] {
        assert_eq!(saved["owner_data"]["charge_state"].get(name), None, "{name}");
    }
    // The saved times still belong to the newest row.
    let rows = store.current_vehicle_rows(report.vehicle_id).unwrap();
    let owner = rows.observations.last().unwrap().payload["provider_raw_json"]["response"].clone();
    let clocks = crate::fleet_telemetry::retained_clocks(
        rows.receiver_state.as_deref().unwrap(),
        owner.as_object().unwrap(),
        at,
    );
    assert!(clocks.is_some_and(|clocks| clocks.contains_key("chargingstate")));
}
