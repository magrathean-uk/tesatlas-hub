// SPDX-License-Identifier: AGPL-3.0-only

//! Sequences a real car can send: charges that follow each other, late
//! readings, lost connections and long stops.

use super::*;

const SECOND: i64 = 1_000;

fn state(at: i64, name: &str) -> Vec<u8> {
    signals(at, json!({"DetailedChargeState": detailed(name)}))
}

fn counter(at: i64, kwh: f64) -> Vec<u8> {
    signals(at, json!({"DCChargingEnergyIn": number(kwh)}))
}

fn link(at: i64, status: &str) -> Vec<u8> {
    envelope(at, "connectivity", json!({"status": status}))
}

/// [`charge`] with `name` as its last state instead of `Disconnected`.
fn charge_ending(start: i64, name: &str) -> Vec<Vec<u8>> {
    let mut recording = charge(start);
    recording.pop();
    recording.push(state(start + 21 * MINUTE, name));
    recording
}

/// The store lists the newest session first.
fn oldest_first(rows: &[Value]) -> Vec<Value> {
    let mut rows = rows.to_vec();
    rows.sort_by_key(|row| row["start_date_ms"].as_i64());
    rows
}

fn spans(rows: &[Value]) -> Vec<(i64, i64)> {
    oldest_first(rows)
        .iter()
        .map(|row| {
            (row["start_date_ms"].as_i64().unwrap(), row["end_date_ms"].as_i64().unwrap())
        })
        .collect()
}

#[test]
fn a_new_charge_does_not_start_with_the_counter_of_the_last_one() {
    let mut recording = charge(T0);
    let next = T0 + 60 * MINUTE;
    recording.push(state(next, "Charging"));
    recording.push(counter(next + 15 * SECOND, 0.1));
    for step in 1..=3 {
        recording.push(counter(next + step * MINUTE, step as f64));
    }
    recording.push(state(next + 4 * MINUTE, "Complete"));
    let (_home, report, stored) = run(&recording);
    assert_eq!(report.charges_closed, 2, "{:?}", spans(&stored.charges));
    let charges = oldest_first(&stored.charges);
    assert_eq!(charges[0]["charge_energy_added"], 10.0);
    assert_eq!(spans(&charges)[1], (next, next + 4 * MINUTE));
    assert_eq!(charges[1]["charge_energy_added"], 3.0);
}

#[test]
fn the_last_reading_after_complete_belongs_to_the_charge_that_ended() {
    let ended = T0 + 21 * MINUTE;
    for unplugged in [false, true] {
        let mut recording = charge_ending(T0, "Complete");
        recording.push(signals(
            ended + 10 * SECOND,
            json!({"DCChargingEnergyIn": number(10.4), "BatteryLevel": number(71.0)}),
        ));
        if unplugged {
            recording.push(state(ended + 20 * SECOND, "Disconnected"));
        }
        let (_home, report, stored) = run(&recording);
        assert_eq!(report.charges_closed, 1, "{:?}", spans(&stored.charges));
        assert_eq!(stored.charges[0]["charge_energy_added"], 10.4);
        assert_eq!(stored.charges[0]["end_battery_level"], 71);
        assert_eq!(spans(&stored.charges), [(T0, ended)]);
    }
}

#[test]
fn a_reading_that_comes_too_late_for_the_ending_is_never_a_charge() {
    for name in ["Complete", "Disconnected"] {
        let mut recording = charge_ending(T0, name);
        recording.push(counter(T0 + 22 * MINUTE, 10.4));
        recording.push(signals(
            T0 + 23 * MINUTE,
            json!({"DCChargingEnergyIn": number(10.4), "BatteryLevel": number(71.0)}),
        ));
        let (_home, report, stored) = run(&recording);
        assert_eq!(report.charges_closed, 1, "{name}");
        assert_eq!(stored.charges[0]["charge_energy_added"], 10.0);
    }
}

#[test]
fn a_direct_current_charge_does_not_keep_the_alternating_current_readings() {
    let mut recording = charge(T0);
    for bytes in &mut recording {
        let text = String::from_utf8(bytes.clone()).unwrap().replace("30.0", "7.0");
        *bytes = text.into_bytes();
    }
    let next = T0 + 60 * MINUTE;
    for step in 0..=5 {
        recording.push(signals(
            next + step * MINUTE,
            json!({
                "DetailedChargeState": detailed("Charging"),
                "DCChargingPower": number(150.0),
                "DCChargingEnergyIn": number(step as f64 * 2.0),
            }),
        ));
    }
    recording.push(state(next + 6 * MINUTE, "Complete"));
    let (_home, report, stored) = run(&recording);
    assert_eq!(report.charges_closed, 2);
    assert_eq!(oldest_first(&stored.charges)[1]["max_charger_power_kw"], 150.0);
    let last = stored.samples.iter().max_by_key(|row| row["timestamp_ms"].as_i64()).unwrap();
    assert_eq!(last["charger_voltage"], Value::Null);
}

#[test]
fn a_lost_connection_forgets_the_gear_so_no_drive_swallows_a_charge() {
    let mut recording = drive(T0);
    recording.truncate(5);
    let lost = T0 + 4 * MINUTE + SECOND;
    recording.push(link(lost, "DISCONNECTED"));
    let back = lost + 600 * MINUTE;
    recording.push(link(back, "CONNECTED"));
    recording.push(signals(back + SECOND, json!({"Location": place(30)})));
    recording.push(signals(
        back + 2 * SECOND,
        json!({"PackCurrent": number(-2.0), "PackVoltage": number(400.0)}),
    ));
    recording.push(signals(back + 3 * SECOND, json!({"Gear": gear("P")})));
    recording.extend(charge(back + MINUTE));
    let (_home, report, stored) = run(&recording);
    assert_eq!(report.drives_closed, 1);
    assert_eq!(spans(&stored.drives), [(T0 + MINUTE, T0 + 4 * MINUTE)]);
    assert_eq!(report.charges_closed, 1);
    assert_eq!(spans(&stored.charges)[0].0, back + MINUTE);
}

#[test]
fn a_lost_connection_forgets_the_charge_state_so_a_charge_does_not_last_for_hours() {
    let mut recording = charge(T0);
    recording.truncate(21);
    recording.push(link(T0 + 20 * MINUTE + SECOND, "DISCONNECTED"));
    let back = T0 + 600 * MINUTE;
    recording.push(link(back, "CONNECTED"));
    recording.push(signals(back + SECOND, json!({"BatteryLevel": number(40.0)})));
    recording.push(signals(
        back + MINUTE,
        json!({"Gear": gear("D"), "VehicleSpeed": number(30.0), "Location": place(3)}),
    ));
    let (_home, report, stored) = run(&recording);
    assert_eq!(report.charges_closed, 1);
    assert_eq!(spans(&stored.charges), [(T0, T0 + 20 * MINUTE)]);
}

#[test]
fn a_short_loss_of_connection_splits_neither_a_drive_nor_a_charge() {
    let mut recording = drive(T0);
    let lost = T0 + 4 * MINUTE + SECOND;
    recording.push(link(lost, "DISCONNECTED"));
    recording.push(link(lost + 30 * SECOND, "CONNECTED"));
    let (_home, report, stored) = run(&recording);
    assert_eq!(report.drives_closed, 1);
    assert_eq!(spans(&stored.drives), [(T0 + MINUTE, T0 + 9 * MINUTE)]);

    let mut recording = charge(T0);
    recording.push(link(T0 + 4 * MINUTE + SECOND, "DISCONNECTED"));
    recording.push(link(T0 + 4 * MINUTE + 31 * SECOND, "CONNECTED"));
    let (_home, report, stored) = run(&recording);
    assert_eq!(report.charges_closed, 1);
    assert_eq!(spans(&stored.charges), [(T0, T0 + 21 * MINUTE)]);
    assert_eq!(stored.charges[0]["charge_energy_added"], 10.0);
}

/// A drive, a stop in Drive of twenty minutes, and the rest of the drive.
fn long_stop(every_minute: bool) -> Vec<Vec<u8>> {
    let mut recording = drive(T0);
    recording.pop();
    recording.push(signals(T0 + 9 * MINUTE, json!({"VehicleSpeed": number(0.0)})));
    if every_minute {
        for step in 10..=29 {
            recording
                .push(signals(T0 + step * MINUTE, json!({"InsideTemp": number(step as f64)})));
        }
    }
    let resumed = T0 + 30 * MINUTE;
    recording.push(signals(resumed, json!({"Location": place(9), "VehicleSpeed": number(30.0)})));
    recording.push(signals(resumed + MINUTE, json!({"Gear": gear("P")})));
    recording
}

#[test]
fn a_connected_car_that_stays_in_drive_is_still_in_its_drive() {
    let (_home, report, stored) = run(&long_stop(true));
    assert_eq!(report.drives_closed, 1);
    assert_eq!(spans(&stored.drives), [(T0 + MINUTE, T0 + 31 * MINUTE)]);
}

/// The limit of the rule above: with no message at all for more than ten
/// minutes the lifecycle has a gap, as for the Hub's own readings.
#[test]
fn twenty_silent_minutes_in_drive_still_end_the_drive() {
    let (_home, _, stored) = run(&long_stop(false));
    assert_eq!(spans(&stored.drives)[0], (T0 + MINUTE, T0 + 9 * MINUTE));
}

#[test]
fn the_plug_in_readings_reach_the_rows_with_the_words_of_the_hub() {
    let mut recording = vec![signals(
        T0 - MINUTE,
        json!({
            "Gear": "P", "Location": place(0),
            "ChargingCableType": {"cableTypeValue": "CableTypeIEC"},
            "FastChargerPresent": {"booleanValue": true},
            "FastChargerType": {"fastChargerValue": "FastChargerSupercharger"},
            "HvacPower": "Off", "RearDefrostEnabled": {"booleanValue": true},
            "BatteryHeaterOn": {"booleanValue": true},
            "NotEnoughPowerToHeat": {"booleanValue": false},
        }),
    )];
    for step in 0..=3 {
        recording.push(signals(
            T0 + step * MINUTE,
            json!({"DetailedChargeState": "Charging", "DCChargingEnergyIn": number(step as f64)}),
        ));
    }
    recording.push(signals(T0 + 4 * MINUTE, json!({"DetailedChargeState": "Complete"})));
    let (_home, report, stored) = run(&recording);
    assert_eq!(report.charges_closed, 1);
    assert_eq!(stored.charges[0]["fast_charger_type"], "Supercharger");
    let sample = &stored.samples[0];
    assert_eq!(sample["charge_cable"], "IEC");
    assert_eq!(sample["battery_heater_on"], true);
    assert_eq!(sample["not_enough_power_to_heat"], false);
    assert_eq!(stored.positions[0]["is_rear_defroster_on"], true);
    assert_eq!(stored.positions[0]["is_climate_on"], false);
}

#[test]
fn a_signal_that_cannot_be_read_empties_that_signal_only() {
    let mut recording = drive(T0);
    recording.push(signals(
        T0 + 10 * MINUTE,
        json!({
            "HvacPower": {"booleanValue": true}, "Odometer": number(-1.0),
            "RatedRange": number(-1.0), "IdealBatteryRange": {"stringValue": "far"},
            "EstBatteryRange": number(-2.0), "DCChargingEnergyIn": number(-3.0),
            "TpmsPressureFl": number(-1.0), "GpsHeading": number(361.0),
            "VehicleSpeed": number(-5.0), "Location": {"locationValue": {"latitude": 100.0}},
            "Gear": {"booleanValue": false}, "Soc": number(61.0),
        }),
    ));
    let (home, report, _) = run(&recording);
    assert_eq!(report.drives_closed, 1);
    let state = latest(&store_dir(&home), &report);
    assert_eq!(state["charge_state"]["usable_battery_level"], 61.0);
    assert_eq!(state["drive_state"]["shift_state"], "P");
    for (group, key) in [
        ("climate_state", "is_climate_on"),
        ("vehicle_state", "odometer"),
        ("charge_state", "battery_range"),
        ("charge_state", "ideal_battery_range"),
        ("charge_state", "est_battery_range"),
        ("charge_state", "charge_energy_added"),
        ("vehicle_state", "tpms_pressure_fl"),
        ("drive_state", "heading"),
        ("drive_state", "speed"),
        ("drive_state", "latitude"),
    ] {
        assert_eq!(state[group][key], Value::Null, "{key}");
    }
}

#[test]
fn a_new_data_directory_is_private() {
    use std::os::unix::fs::PermissionsExt;
    let (home, _, _) = run(&drive(T0));
    let mode = std::fs::metadata(store_dir(&home)).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o700);
}

#[test]
fn a_recording_without_readings_still_checks_the_directory() {
    let home = tempfile::tempdir().unwrap();
    std::fs::write(home.path().join("other"), b"x").unwrap();
    let alerts = vec![envelope(T0, "alerts", json!({"name": "synthetic"}))];
    for recording in [Vec::new(), alerts] {
        assert!(matches!(replay(&recording, home.path()), Err(ReplayError::DataDirectory)));
    }
    assert!(!home.path().join("fleet-telemetry-store").exists());
}

#[test]
fn only_a_replay_store_is_named_one() {
    let (home, _, _) = run(&drive(T0));
    assert!(is_replay_store(&store_dir(&home)));
    assert!(!is_replay_store(home.path()));
}

#[test]
fn the_current_summary_shows_a_fresh_speed_and_power() {
    let mut recording = drive(T0);
    recording.truncate(5);
    recording.push(signals(
        T0 + 4 * MINUTE,
        json!({
            "GpsHeading": number(90.0), "EstBatteryRange": number(230.0),
            "ChargingCableType": "CableTypeSNA", "FastChargerPresent": false,
            "ChargerPhases": number(1.0), "ChargeAmps": number(0.0),
            "ChargerVoltage": number(0.0), "ACChargingPower": number(0.0),
            "DetailedChargeState": "DetailedChargeStateDisconnected",
            "BatteryHeaterOn": false, "NotEnoughPowerToHeat": false,
            "InsideTemp": number(20.0), "OutsideTemp": number(10.0), "HvacPower": "On",
            "HvacFanStatus": number(2.0), "HvacLeftTemperatureRequest": number(20.0),
            "HvacRightTemperatureRequest": number(20.0), "RearDefrostEnabled": false,
            "ServiceMode": false, "TpmsPressureFl": number(2.9),
            "TpmsPressureFr": number(2.9), "TpmsPressureRl": number(2.9),
            "TpmsPressureRr": number(2.9),
        }),
    ));
    let at = T0 + 4 * MINUTE + SECOND;
    recording.push(signals(at, json!({"PackCurrent": number(-50.0), "PackVoltage": number(400.0)})));
    let (home, report, _) = run(&recording);
    let store = HubStore::initialize(store_dir(&home)).unwrap();
    let rows = store.current_vehicle_rows(report.vehicle_id).unwrap();
    let later = store.current_vehicle_rows(report.vehicle_id).unwrap();
    let summary =
        crate::current_state::build_stored_vehicle_summary(report.vehicle_id, rows, at, 600_000);
    assert_eq!(summary.speed_kmh, Some(64));
    assert_eq!(summary.power, Some(20.0));
    assert_eq!(summary.shift_state.as_deref(), Some("D"));
    // A finished recording grows old, and an old speed is not shown.
    let summary = crate::current_state::build_stored_vehicle_summary(
        report.vehicle_id,
        later,
        at + 60 * MINUTE,
        600_000,
    );
    assert_eq!((summary.speed_kmh, summary.power), (None, None));
}

#[test]
fn the_current_summary_shows_a_fresh_charger_power_only() {
    let at = T0 + 3 * MINUTE;
    let recording: Vec<_> = (0..=3)
        .map(|step| {
            signals(
                T0 + step * MINUTE,
                json!({"DetailedChargeState": "Charging", "ACChargingPower": number(7.0),
                       "DCChargingEnergyIn": number(step as f64 / 10.0)}),
            )
        })
        .collect();
    let (home, report, _) = run(&recording);
    let store = HubStore::initialize(store_dir(&home)).unwrap();
    for (now, expected) in [(at, Some(7.0)), (at + 60 * MINUTE, None)] {
        let rows = store.current_vehicle_rows(report.vehicle_id).unwrap();
        let summary = crate::current_state::build_stored_vehicle_summary(
            report.vehicle_id,
            rows,
            now,
            600_000,
        );
        assert_eq!(summary.charger_power, expected);
    }
}

#[test]
fn a_charge_is_kept_when_the_park_before_it_was_never_stated() {
    let mut recording = drive(T0);
    recording.pop();
    recording.extend(charge(T0 + 60 * MINUTE));
    let (_home, report, stored) = run(&recording);
    assert_eq!(report.charges_closed, 1);
    assert_eq!(spans(&stored.charges), [(T0 + 60 * MINUTE, T0 + 81 * MINUTE)]);
}

/// A car that stops stating its gear may be parked: other signals then keep no
/// drive open, so that it is not joined to the next one.
#[test]
fn a_gear_that_is_no_longer_stated_does_not_keep_the_drive() {
    let mut recording = drive(T0);
    recording.pop();
    recording.push(signals(
        T0 + 9 * MINUTE,
        json!({"Gear": {"shiftStateValue": "ShiftStateSNA"}, "VehicleSpeed": number(0.0)}),
    ));
    for step in 10..=29 {
        recording.push(signals(T0 + step * MINUTE, json!({"InsideTemp": number(step as f64)})));
    }
    let (_home, report, stored) = run(&recording);
    assert_eq!(report.drives_closed, 1);
    assert_eq!(spans(&stored.drives), [(T0 + MINUTE, T0 + 9 * MINUTE)]);
}

/// One AC charge in Park, read every 30 seconds until `Complete`. The counter is
/// given in hundredths of a kWh.
fn parked_ac_charge(counters: &[i64]) -> Vec<Vec<u8>> {
    let mut recording: Vec<_> = counters
        .iter()
        .zip(0..)
        .map(|(hundredths, step)| {
            let mut data = json!({
                "DetailedChargeState": detailed("Charging"),
                "DCChargingEnergyIn": number(*hundredths as f64 / 100.0),
                "ACChargingPower": number(11.0), "Odometer": number(1000.0),
            });
            if step == 0 {
                data["Gear"] = gear("P");
                data["FastChargerPresent"] = json!({"booleanValue": false});
            }
            signals(T0 + step * 30 * SECOND, data)
        })
        .collect();
    recording.push(state(T0 + counters.len() as i64 * 30 * SECOND, "Complete"));
    recording
}

/// From 0 to 20 kWh, four falls of `fall` hundredths, then up to 21 kWh.
fn declining_counters(fall: i64) -> Vec<i64> {
    let mut counters: Vec<_> = (0..=2000).step_by(10).collect();
    counters.extend((1..=4).map(|step| 2000 - step * fall));
    counters.extend((2000 - 4 * fall + 4..=2100).step_by(4));
    counters
}

/// The charges are those of `expected`, as start, end and energy, and a second
/// replay changes nothing.
fn assert_charges_once(recording: &[Vec<u8>], expected: &[(i64, i64, f64)]) {
    let (home, report, stored) = run(recording);
    let charges = oldest_first(&stored.charges);
    let energies: Vec<_> =
        charges.iter().map(|row| row["charge_energy_added"].as_f64().unwrap()).collect();
    assert_eq!(charges.len(), expected.len(), "{energies:?}");
    assert_eq!(report.charges_closed, expected.len());
    for ((row, energy), (start, end, kwh)) in charges.iter().zip(energies).zip(expected) {
        assert_eq!(row["start_date_ms"], *start);
        assert_eq!(row["end_date_ms"], *end);
        assert!((energy - kwh).abs() < 1e-9, "{energy} is not {kwh}");
    }
    assert_changes_nothing(recording, &store_dir(&home));
}

fn assert_one_ac_charge(counters: &[i64]) {
    let end = T0 + counters.len() as i64 * 30 * SECOND;
    assert_charges_once(&parked_ac_charge(counters), &[(T0, end, 21.0)]);
}

#[test]
fn ac_counter_declining_in_dips_keeps_one_charge() {
    assert_one_ac_charge(&declining_counters(2));
}

#[test]
fn ac_counter_declining_just_beyond_a_dip_keeps_one_charge() {
    assert_one_ac_charge(&declining_counters(6));
}

/// Controls: a fall to zero, and a large fall well above it, are new sessions.
#[test]
fn ac_counter_reset_or_large_fall_begins_another_charge() {
    for (fallen, last) in [(0, 100), (1200, 1300)] {
        let mut counters: Vec<_> = (0..=2000).step_by(10).collect();
        let first_end = T0 + (counters.len() as i64 - 1) * 30 * SECOND;
        counters.extend((fallen..=last).step_by(10));
        let end = T0 + counters.len() as i64 * 30 * SECOND;
        assert_charges_once(
            &parked_ac_charge(&counters),
            &[
                (T0, first_end, 20.0),
                (first_end + 30 * SECOND, end, last as f64 / 100.0),
            ],
        );
    }
}
