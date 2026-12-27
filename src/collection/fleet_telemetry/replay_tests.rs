// SPDX-License-Identifier: AGPL-3.0-only

use std::path::PathBuf;

use serde_json::{Map, Value, json};

use super::*;

const VIN: &str = "5YJ3E1EA7KF000001";
const T0: i64 = 1_800_000_000_000;
const MINUTE: i64 = 60_000;

fn envelope(at: i64, tx_type: &str, payload: Value) -> Vec<u8> {
    serde_json::to_vec(&json!({
        "version": 1,
        "vin": VIN,
        "txid": format!("synthetic-{at}"),
        "tx_type": tx_type,
        "received_at_ms": at + 100,
        "timestamp_ms": at,
        "payload": payload,
    }))
    .unwrap()
}

fn signals(at: i64, data: Value) -> Vec<u8> {
    envelope(at, "V", json!({"vin": VIN, "data": data}))
}

fn number(value: f64) -> Value {
    json!({"doubleValue": value})
}

fn place(step: i64) -> Value {
    json!({"locationValue": {"latitude": 10.0 + step as f64 * 0.01, "longitude": 20.0}})
}

fn gear(name: &str) -> Value {
    json!({"shiftStateValue": format!("ShiftState{name}")})
}

fn detailed(name: &str) -> Value {
    json!({"detailedChargeStateValue": format!("DetailedChargeState{name}")})
}

/// A parked car, a drive of eight minutes and a Park.
fn drive(start: i64) -> Vec<Vec<u8>> {
    let mut recording = vec![signals(
        start,
        json!({
            "Gear": gear("P"), "Location": place(0), "Odometer": number(1000.0),
            "BatteryLevel": number(80.0), "Soc": number(78.0), "RatedRange": number(250.0),
            "IdealBatteryRange": number(270.0),
        }),
    )];
    for step in 1..=8 {
        let mut data = json!({
            "Location": place(step), "VehicleSpeed": number(40.0),
            "Odometer": number(1000.0 + step as f64 * 0.7),
            "BatteryLevel": number(80.0 - step as f64), "Soc": number(78.0 - step as f64),
            "RatedRange": number(250.0 - 3.0 * step as f64),
            "IdealBatteryRange": number(270.0 - 3.0 * step as f64),
        });
        if step == 1 {
            data["Gear"] = gear("D");
        }
        recording.push(signals(start + step * MINUTE, data));
    }
    recording.push(signals(
        start + 9 * MINUTE,
        json!({"Gear": gear("P"), "VehicleSpeed": number(0.0)}),
    ));
    recording
}

/// Twenty minutes on a charger, then unplugged.
fn charge(start: i64) -> Vec<Vec<u8>> {
    let mut recording = Vec::new();
    for step in 0..=20 {
        recording.push(signals(
            start + step * MINUTE,
            json!({
                "DetailedChargeState": detailed("Charging"),
                "DCChargingEnergyIn": number(step as f64 * 0.5),
                "ACChargingPower": number(30.0), "ChargerVoltage": number(230.0),
                "BatteryLevel": number(50.0 + step as f64), "Soc": number(48.0 + step as f64),
                "RatedRange": number(150.0 + 3.0 * step as f64),
                "IdealBatteryRange": number(170.0 + 3.0 * step as f64),
            }),
        ));
    }
    recording.push(signals(
        start + 21 * MINUTE,
        json!({"DetailedChargeState": detailed("Disconnected")}),
    ));
    recording
}

fn recording() -> Vec<Vec<u8>> {
    let mut recording = drive(T0);
    recording.extend(charge(T0 + 60 * MINUTE));
    recording
}

struct Stored {
    drives: Vec<Value>,
    positions: Vec<Value>,
    charges: Vec<Value>,
    samples: Vec<Value>,
}

fn rows<T: serde::Serialize>(rows: Vec<T>) -> Vec<Value> {
    rows.into_iter().map(|row| serde_json::to_value(row).unwrap()).collect()
}

fn stored(data_dir: &Path, report: &ReplayReport) -> Stored {
    let store = HubStore::initialize(data_dir).unwrap();
    let vehicle = report.vehicle_id;
    let drives = store.materialised_drives_page(vehicle, 0, i64::MAX, None, 100).unwrap();
    let charges = store.materialised_charges_page(vehicle, 0, i64::MAX, None, 100).unwrap();
    let connection = store.open().unwrap();
    let all = |table: &str, column: &str| -> Vec<Value> {
        connection
            .prepare(&format!("SELECT {column} FROM {table} ORDER BY 1"))
            .unwrap()
            .query_map([], |row| row.get::<_, String>(0))
            .unwrap()
            .map(|row| serde_json::from_str::<Value>(&row.unwrap()).unwrap())
            .collect::<Vec<_>>()
    };
    let by_id = |mut rows: Vec<Value>| {
        rows.sort_by_key(|row| row["id"].as_i64());
        rows
    };
    Stored {
        drives: rows(drives),
        positions: by_id(all("materialised_positions", "position_json")),
        charges: rows(charges),
        samples: by_id(all("materialised_charge_samples", "sample_json")),
    }
}

fn run(recording: &[Vec<u8>]) -> (tempfile::TempDir, ReplayReport, Stored) {
    let home = tempfile::tempdir().unwrap();
    let data_dir = store_dir(&home);
    let report = replay(recording, &data_dir).unwrap();
    let stored = stored(&data_dir, &report);
    (home, report, stored)
}

fn store_dir(home: &tempfile::TempDir) -> PathBuf {
    home.path().join("telemetry")
}

/// The merged state the latest observation states.
fn latest(data_dir: &Path, report: &ReplayReport) -> Value {
    let store = HubStore::initialize(data_dir).unwrap();
    let mut current = store.current_observations_for_vehicle(report.vehicle_id).unwrap();
    current.remove(0).payload["provider_raw_json"]["response"].clone()
}

fn counts(stored: &Stored) -> [usize; 4] {
    [stored.drives.len(), stored.positions.len(), stored.charges.len(), stored.samples.len()]
}

#[test]
fn a_drive_and_a_charge_give_one_row_each_and_a_second_replay_adds_nothing() {
    let (home, report, first) = run(&recording());
    assert_eq!((report.drives_closed, report.charges_closed), (1, 1));
    assert_eq!([first.drives.len(), first.charges.len()], [1, 1]);
    assert_eq!(first.drives[0]["start_date_ms"], T0 + MINUTE);
    assert_eq!(first.drives[0]["end_date_ms"], T0 + 9 * MINUTE);
    assert_eq!(first.charges[0]["charge_energy_added"], 10.0);

    let data_dir = store_dir(&home);
    let again = replay(&recording(), &data_dir).unwrap();
    assert_eq!(
        (again.observations_inserted, again.drives_closed, again.charges_closed),
        (0, 0, 0)
    );
    assert_eq!(counts(&stored(&data_dir, &again)), counts(&first));
}

#[test]
fn an_interrupted_replay_is_completed_by_a_later_one() {
    let (_home, _, whole) = run(&recording());
    for cut in [1, 5, 9, 15, 31] {
        let home = tempfile::tempdir().unwrap();
        let data_dir = store_dir(&home);
        replay(&recording()[..cut], &data_dir).unwrap();
        let report = replay(&recording(), &data_dir).unwrap();
        let completed = stored(&data_dir, &report);
        assert_eq!(completed.drives, whole.drives, "cut {cut}");
        assert_eq!(completed.charges, whole.charges, "cut {cut}");
        assert_eq!(counts(&completed), counts(&whole), "cut {cut}");
    }
}

#[test]
fn a_location_followed_by_a_pack_current_gives_one_position() {
    let home = tempfile::tempdir().unwrap();
    let data_dir = store_dir(&home);
    let mut recording = vec![
        signals(T0, json!({"Gear": gear("D"), "Location": place(1)})),
        signals(T0 + 1_000, json!({"PackCurrent": number(-50.0), "PackVoltage": number(400.0)})),
    ];
    recording.push(signals(T0 + MINUTE, json!({"Location": place(2)})));
    recording.push(signals(T0 + 2 * MINUTE, json!({"Gear": gear("P")})));
    let report = replay(&recording, &data_dir).unwrap();
    let positions = self::stored(&data_dir, &report).positions;
    let dates: Vec<_> = positions.iter().map(|position| position["date_ms"].clone()).collect();
    assert_eq!(dates, [json!(T0), json!(T0 + MINUTE)]);
}

#[test]
fn a_park_alone_at_the_time_of_an_earlier_signal_closes_the_drive() {
    let mut recording = drive(T0);
    recording.pop();
    let at = T0 + 8 * MINUTE;
    recording.push(signals(at, json!({"Gear": gear("P")})));
    // A drive signal of the same time that sorts before the gear.
    recording[8] = signals(at, json!({"BatteryLevel": number(72.0), "Location": place(8)}));
    let (_home, report, stored) = run(&recording);
    assert_eq!(report.drives_closed, 1);
    assert_eq!(stored.drives[0]["end_date_ms"], at);
}

#[test]
fn an_idle_charge_state_beside_a_detailed_charging_keeps_the_charge_open() {
    let mut recording = charge(T0);
    recording.truncate(10);
    let idle = json!({"chargingValue": "ChargeStateIdle"});
    recording.push(signals(
        T0 + 10 * MINUTE,
        json!({"DetailedChargeState": detailed("Charging"), "ChargeState": idle}),
    ));
    recording.push(signals(T0 + 11 * MINUTE, json!({"ChargeState": idle, "Soc": number(59.0)})));
    for step in 12..=14 {
        recording.push(signals(T0 + step * MINUTE, json!({"DCChargingEnergyIn": number(7.0)})));
    }
    recording.push(signals(
        T0 + 15 * MINUTE,
        json!({"DetailedChargeState": detailed("Complete")}),
    ));
    let (_home, report, stored) = run(&recording);
    assert_eq!(report.charges_closed, 1);
    assert_eq!(stored.charges[0]["end_date_ms"], T0 + 15 * MINUTE);
    assert_eq!(stored.samples.len(), recording.len());

    // While the cable delivers, an Idle alone does not replace the state.
    let (home, report, _) = run(&recording[..12]);
    let state = latest(&store_dir(&home), &report);
    assert_eq!(state["charge_state"]["charging_state"], "Charging");
}

#[test]
fn the_gear_is_kept_through_a_long_stop() {
    let mut recording = drive(T0);
    recording.pop();
    // Twenty minutes at a standstill, with the gear no longer stated.
    let unstated = json!({"shiftStateValue": "ShiftStateSNA"});
    recording.push(signals(
        T0 + 9 * MINUTE,
        json!({"Gear": unstated, "VehicleSpeed": number(0.0)}),
    ));
    for step in 10..=29 {
        recording.push(signals(T0 + step * MINUTE, json!({"Location": place(8)})));
    }
    let stopped = recording.len();
    let resumed = T0 + 30 * MINUTE;
    recording.push(signals(resumed, json!({"Location": place(9), "VehicleSpeed": number(30.0)})));
    recording.push(signals(resumed + MINUTE, json!({"Gear": gear("P")})));
    let (home, report, _) = run(&recording[..stopped]);
    assert_eq!(latest(&store_dir(&home), &report)["drive_state"]["shift_state"], "D");
    let (_home, report, stored) = run(&recording);
    assert_eq!(report.drives_closed, 1);
    assert_eq!(stored.drives[0]["end_date_ms"], resumed + MINUTE);
}

/// Every value of `with` that differs in `without`, which must then be empty.
fn emptied(with: &[Value], without: &[Value]) -> Vec<String> {
    assert_eq!(with.len(), without.len());
    let mut names = std::collections::BTreeSet::new();
    for (with, without) in with.iter().zip(without) {
        let with: &Map<String, Value> = with.as_object().unwrap();
        for (name, value) in with {
            if &without[name] != value {
                assert_eq!(without[name], Value::Null, "{name} was {value}");
                names.insert(name.clone());
            }
        }
    }
    names.into_iter().collect()
}

fn without(signal: &str) -> Vec<Vec<u8>> {
    recording()
        .iter()
        .map(|bytes| {
            let mut envelope: Value = serde_json::from_slice(bytes).unwrap();
            envelope["payload"]["data"].as_object_mut().unwrap().remove(signal);
            serde_json::to_vec(&envelope).unwrap()
        })
        .collect()
}

#[test]
fn a_missing_signal_leaves_exactly_its_value_empty() {
    let (_home, _, full) = run(&recording());
    for (signal, drive_names, position_names, charge_names, sample_names) in [
        (
            "RatedRange",
            &["end_rated_range_km", "start_rated_range_km"][..],
            &["rated_battery_range_km"][..],
            &["end_rated_range_km", "start_rated_range_km"][..],
            &["rated_range_km"][..],
        ),
        (
            "BatteryLevel",
            &["end_soc", "start_soc"],
            &["battery_level"],
            &["end_battery_level", "start_battery_level"],
            &["battery_level"],
        ),
        // With no odometer the lifecycle cannot show that the car has not moved
        // since it parked, so the charge takes no place from the drive.
        ("Odometer", &["distance_km"], &["odometer"], &["start_latitude", "start_longitude"], &[]),
        ("DCChargingEnergyIn", &[], &[], &["charge_energy_added"], &["charge_energy_added_kwh"]),
    ] {
        let (_home, _, stored) = run(&without(signal));
        assert_eq!(emptied(&full.drives, &stored.drives), drive_names, "{signal} drive");
        assert_eq!(emptied(&full.positions, &stored.positions), position_names, "{signal}");
        assert_eq!(emptied(&full.charges, &stored.charges), charge_names, "{signal} charge");
        assert_eq!(emptied(&full.samples, &stored.samples), sample_names, "{signal} sample");
    }
}

#[test]
fn the_order_of_messages_never_changes_the_result() {
    let mut split = recording();
    // Two messages of one time, as a car sends them.
    split[3] = signals(T0 + 3 * MINUTE, json!({"Location": place(3), "Soc": number(75.0)}));
    split.push(signals(
        T0 + 3 * MINUTE,
        json!({"VehicleSpeed": number(40.0), "Odometer": number(1002.1),
               "BatteryLevel": number(77.0), "RatedRange": number(241.0),
               "IdealBatteryRange": number(261.0)}),
    ));
    let (_home, _, expected) = run(&split);
    let (_home, _, whole) = run(&recording());
    split.reverse();
    let (_home, _, reversed) = run(&split);
    for stored in [&expected, &reversed] {
        assert_eq!(stored.drives, whole.drives);
        assert_eq!(stored.positions, whole.positions);
        assert_eq!(stored.charges, whole.charges);
        assert_eq!(stored.samples, whole.samples);
    }
}

#[test]
fn a_disconnection_forgets_the_speed_and_the_gear() {
    let mut recording = drive(T0);
    recording.truncate(5);
    let lost = T0 + 4 * MINUTE + 1_000;
    recording.push(envelope(lost, "connectivity", json!({"status": "DISCONNECTED"})));
    recording.push(envelope(lost + 5_000, "connectivity", json!({"status": "CONNECTED"})));
    recording.push(signals(lost + 10_000, json!({"Location": place(5)})));
    let (home, report, _) = run(&recording);
    let state = latest(&store_dir(&home), &report);
    assert_eq!(state["drive_state"]["shift_state"], Value::Null);
    assert_eq!(state["drive_state"]["speed"], Value::Null);
    assert_eq!(state["charge_state"], Value::Null);
}

#[test]
fn only_a_directory_of_its_own_and_one_vehicle_are_accepted() {
    let home = tempfile::tempdir().unwrap();
    let other_store = home.path().join("recorder");
    create_private_dir(&other_store).unwrap();
    HubStore::initialize(&other_store).unwrap();
    assert!(matches!(replay(&drive(T0), &other_store), Err(ReplayError::DataDirectory)));

    let home = tempfile::tempdir().unwrap();
    let data_dir = store_dir(&home);
    replay(&drive(T0), &data_dir).unwrap();
    let other: Vec<Vec<u8>> = drive(T0 + 60 * MINUTE)
        .into_iter()
        .map(|bytes| String::from_utf8(bytes).unwrap().replace(VIN, "5YJ3E1EA7KF000002").into())
        .collect();
    let error = replay(&other, &data_dir).unwrap_err();
    assert!(matches!(error, ReplayError::Vehicle));
    assert!(!error.to_string().contains("5YJ"));
    let mut mixed = drive(T0);
    mixed.extend(other);
    assert!(matches!(replay(&mixed, &data_dir), Err(ReplayError::Vehicle)));
}

#[test]
fn a_failed_first_replay_registers_nothing_and_any_vehicle_can_follow() {
    const OTHER: &str = "5YJ3E1EA7KF000002";
    for next in [OTHER, VIN] {
        let home = tempfile::tempdir().unwrap();
        let data_dir = store_dir(&home);
        // Each count opens the store afresh.
        let stored_rows = || -> Vec<i64> {
            let store = HubStore::initialize(&data_dir).unwrap();
            let connection = store.open().unwrap();
            [
                "sources",
                "source_identities",
                "vehicles",
                "vehicle_identity_aliases",
                "raw_observations",
                "materialised_positions",
            ]
            .iter()
            .map(|table| {
                connection
                    .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| row.get(0))
                    .unwrap()
            })
            .collect()
        };
        // Fail halfway through the drive, after earlier readings were written.
        open_own_store(&data_dir)
            .unwrap()
            .open()
            .unwrap()
            .execute_batch(&format!(
                "CREATE TRIGGER synthetic_failure BEFORE INSERT ON raw_observations
                  WHEN NEW.observed_at_ms >= {} BEGIN SELECT RAISE(ABORT, 'synthetic'); END;",
                T0 + 5 * MINUTE
            ))
            .unwrap();
        let empty = stored_rows();
        assert!(matches!(
            replay(&drive(T0), &data_dir),
            Err(ReplayError::Store(StoreError::AppendObservation(_)))
        ));
        assert_eq!(stored_rows(), empty);

        HubStore::initialize(&data_dir)
            .unwrap()
            .open()
            .unwrap()
            .execute_batch("DROP TRIGGER synthetic_failure")
            .unwrap();
        let recording: Vec<Vec<u8>> = drive(T0)
            .into_iter()
            .map(|bytes| String::from_utf8(bytes).unwrap().replace(VIN, next).into())
            .collect();
        let report = replay(&recording, &data_dir).unwrap();
        assert_eq!(report.drives_closed, 1);
        let store = HubStore::initialize(&data_dir).unwrap();
        let vehicles: Vec<(String, String)> = store
            .open()
            .unwrap()
            .prepare("SELECT vehicle_id, vin FROM vehicles")
            .unwrap()
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        assert_eq!(vehicles, [(report.vehicle_id.to_string(), next.to_owned())]);
    }
}

#[test]
fn one_unreadable_envelope_leaves_the_directory_untouched() {
    let home = tempfile::tempdir().unwrap();
    let data_dir = store_dir(&home);
    let mut recording = drive(T0);
    recording.push(envelope(T0 + 10 * MINUTE, "V", json!({"data": "far"})));
    assert!(matches!(replay(&recording, &data_dir), Err(ReplayError::Envelope)));
    assert!(!data_dir.exists());
}

/// Every row a replay can change, to show that one changed none.
fn everything(data_dir: &Path) -> Vec<(&'static str, Vec<String>)> {
    let store = HubStore::initialize(data_dir).unwrap();
    let connection = store.open().unwrap();
    [
        "raw_observations",
        "current_observations",
        "vehicle_lifecycle_state",
        "lifecycle_open_rows",
        "materialised_states",
        "materialised_drives",
        "materialised_positions",
        "materialised_charges",
        "materialised_charge_samples",
        "sync_mutations",
        "export_outbox",
        "fleet_telemetry_accumulator_states",
    ]
    .into_iter()
    .map(|table| {
        let mut statement = connection.prepare(&format!("SELECT * FROM {table}")).unwrap();
        let width = statement.column_count();
        let mut rows: Vec<String> = statement
            .query_map([], |row| {
                (0..width)
                    .map(|column| row.get::<_, rusqlite::types::Value>(column))
                    .collect::<Result<Vec<_>, _>>()
                    .map(|values| format!("{values:?}"))
            })
            .unwrap()
            .map(Result::unwrap)
            .collect();
        rows.sort();
        (table, rows)
    })
    .collect()
}

fn states(data_dir: &Path) -> Vec<String> {
    let store = HubStore::initialize(data_dir).unwrap();
    let connection = store.open().unwrap();
    let mut statement = connection
        .prepare("SELECT state_json FROM materialised_states ORDER BY state_id")
        .unwrap();
    let rows: Vec<String> =
        statement.query_map([], |row| row.get(0)).unwrap().map(Result::unwrap).collect();
    rows
}

fn status(at: i64, status: &str) -> Vec<u8> {
    envelope(at, "connectivity", json!({"status": status}))
}

/// `recording()`, after which the car is lost.
fn lost_recording() -> Vec<Vec<u8>> {
    let mut lost = recording();
    lost.push(status(T0 + 90 * MINUTE, "DISCONNECTED"));
    lost
}

fn assert_changes_nothing(recording: &[Vec<u8>], data_dir: &Path) {
    let before = everything(data_dir);
    let report = replay(recording, data_dir).unwrap();
    assert_eq!(
        (report.observations_inserted, report.drives_closed, report.charges_closed),
        (0, 0, 0)
    );
    assert_eq!(everything(data_dir), before);
}

#[test]
fn a_repeat_after_a_lost_connection_changes_nothing() {
    let (home, _, _) = run(&lost_recording());
    let data_dir = store_dir(&home);
    assert!(!states(&data_dir).is_empty());
    assert_changes_nothing(&lost_recording(), &data_dir);
    // Nor does the shorter recording, from before the loss.
    assert_changes_nothing(&recording(), &data_dir);
}

#[test]
fn a_recording_is_extended_across_a_loss_also_after_a_failed_write() {
    let back = T0 + 200 * MINUTE;
    let mut longer = lost_recording();
    longer.push(status(back - 1_000, "CONNECTED"));
    longer.extend(drive(back));
    let (whole_home, _, whole) = run(&longer);
    assert_eq!(whole.drives.len(), 2);

    let (home, _, _) = run(&lost_recording());
    let data_dir = store_dir(&home);
    let execute = |sql: &str| {
        let store = HubStore::initialize(&data_dir).unwrap();
        store.open().unwrap().execute_batch(sql).unwrap();
    };
    // Fail halfway through the new drive.
    execute(&format!(
        "CREATE TRIGGER synthetic_failure BEFORE INSERT ON raw_observations
          WHEN NEW.observed_at_ms >= {} BEGIN SELECT RAISE(ABORT, 'synthetic'); END;",
        back + 5 * MINUTE
    ));
    let before = everything(&data_dir);
    assert!(matches!(
        replay(&longer, &data_dir),
        Err(ReplayError::Store(StoreError::AppendObservation(_)))
    ));
    assert_eq!(everything(&data_dir), before);
    execute("DROP TRIGGER synthetic_failure");

    let report = replay(&longer, &data_dir).unwrap();
    // The reconnection and the ten messages of the drive, and nothing older.
    assert_eq!(report.observations_inserted, 11);
    let completed = stored(&data_dir, &report);
    assert_eq!(completed.drives, whole.drives);
    assert_eq!(completed.positions, whole.positions);
    assert_eq!(completed.charges, whole.charges);
    assert_eq!(completed.samples, whole.samples);
    assert_eq!(states(&data_dir), states(&store_dir(&whole_home)));
    assert_changes_nothing(&longer, &data_dir);
}

#[test]
fn a_second_message_of_the_newest_stored_time_is_still_taken() {
    let (home, _, _) = run(&drive(T0));
    let data_dir = store_dir(&home);
    let mut completed = drive(T0);
    completed.push(signals(T0 + 9 * MINUTE, json!({"InsideTemp": number(21.0)})));
    let report = replay(&completed, &data_dir).unwrap();
    assert_eq!(report.observations_inserted, 1);
    assert_eq!(latest(&data_dir, &report)["climate_state"]["inside_temp"], 21.0);
    assert_changes_nothing(&completed, &data_dir);
}

/// The stored observations, latest observation and receiver state, without the
/// generated identifiers that differ between stores.
fn history(data_dir: &Path) -> [Vec<(i64, Vec<u8>)>; 3] {
    let store = HubStore::initialize(data_dir).unwrap();
    let connection = store.open().unwrap();
    [
        "SELECT observed_at_ms, CAST(payload_json AS BLOB) FROM raw_observations ORDER BY 1, 2",
        "SELECT observed_at_ms, CAST(payload_json AS BLOB) FROM current_observations ORDER BY 1, 2",
        "SELECT updated_at_ms, state_json FROM fleet_telemetry_accumulator_states ORDER BY 1, 2",
    ]
    .map(|sql| {
        connection
            .prepare(sql)
            .unwrap()
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
            .unwrap()
            .map(Result::unwrap)
            .collect()
    })
}

fn assert_same_history(data_dir: &Path, report: &ReplayReport, whole_dir: &Path, whole: &Stored) {
    assert_eq!(history(data_dir), history(whole_dir));
    assert_eq!(states(data_dir), states(whole_dir));
    let completed = stored(data_dir, report);
    assert_eq!(completed.drives, whole.drives);
    assert_eq!(completed.positions, whole.positions);
    assert_eq!(completed.charges, whole.charges);
    assert_eq!(completed.samples, whole.samples);
}

#[test]
fn replay_settled_keeps_ties_and_later_motion_out_of_stored_state() {
    let mut eligible = drive(T0)[..5].to_vec();
    eligible.push(signals(T0 + 4 * MINUTE, json!({"InsideTemp": number(21.0)})));
    let mut full = eligible.clone();
    // Both are exactly one minute before the newest message.
    full.push(drive(T0)[5].clone());
    full.push(signals(T0 + 5 * MINUTE, json!({"InsideTemp": number(99.0)})));
    full.push(drive(T0)[6].clone());

    let (expected_home, expected, _) = run(&eligible);
    let home = tempfile::tempdir().unwrap();
    let data_dir = store_dir(&home);
    let report = replay_settled(&full, &data_dir).unwrap();
    assert_eq!(report.observations_inserted, expected.observations_inserted);
    assert_eq!((report.drives_closed, report.charges_closed), (0, 0));
    assert_eq!(history(&data_dir), history(&store_dir(&expected_home)));
    assert_eq!(latest(&data_dir, &report)["climate_state"]["inside_temp"], 21.0);
}

#[test]
fn replay_settled_prefixes_and_a_final_replay_match_one_replay() {
    let all = recording();
    let (whole_home, whole_report, whole) = run(&all);
    let home = tempfile::tempdir().unwrap();
    let data_dir = store_dir(&home);
    // The first two prefixes have no group more than a minute old.
    for cut in [1, 2] {
        assert_eq!(replay_settled(&all[..cut], &data_dir).unwrap(), ReplayReport::default());
        assert!(!data_dir.exists());
    }
    let mut totals = (0, 0, 0);
    let mut add = |report: &ReplayReport| {
        totals.0 += report.observations_inserted;
        totals.1 += report.drives_closed;
        totals.2 += report.charges_closed;
    };
    for cut in [3, 10, 13, 22, 22, all.len()] {
        let report = replay_settled(&all[..cut], &data_dir).unwrap();
        add(&report);
        // Raw observations can be pruned. Reopen the store and check the two
        // saved clocks. In these cuts the last two messages are one minute apart.
        let [_, current, receiver] = history(&data_dir);
        let expected = serde_json::from_slice::<Value>(&all[cut - 3]).unwrap()["timestamp_ms"].as_i64();
        assert_eq!(current.len(), 1, "cut {cut}");
        assert_eq!(receiver.len(), 1, "cut {cut}");
        assert_eq!(Some(current[0].0), expected, "cut {cut}");
        assert_eq!(Some(receiver[0].0), expected, "cut {cut}");
    }
    let report = replay(&all, &data_dir).unwrap();
    add(&report);
    let ReplayReport { observations_inserted, drives_closed, charges_closed, .. } = whole_report;
    assert_eq!(totals, (observations_inserted, drives_closed, charges_closed));
    assert_same_history(&data_dir, &report, &store_dir(&whole_home), &whole);
}

#[test]
fn replay_settled_recovers_after_a_failed_extension() {
    let all = recording();
    let (whole_home, _, whole) = run(&all);
    let home = tempfile::tempdir().unwrap();
    let data_dir = store_dir(&home);
    replay_settled(&all[..13], &data_dir).unwrap();
    let execute = |sql: &str| {
        let store = HubStore::initialize(&data_dir).unwrap();
        store.open().unwrap().execute_batch(sql).unwrap();
    };
    // The receiver state is the last write, after the new rows of the charge.
    execute(
        "CREATE TRIGGER synthetic_failure BEFORE INSERT ON fleet_telemetry_accumulator_states
          BEGIN SELECT RAISE(ABORT, 'synthetic'); END;",
    );
    let before = everything(&data_dir);
    // An identical prefix must not even try to write the saved clocks.
    let repeated = replay_settled(&all[..13], &data_dir).unwrap();
    assert_eq!(repeated.observations_inserted, 0);
    assert_eq!(everything(&data_dir), before);
    assert!(matches!(
        replay_settled(&all, &data_dir),
        Err(SettledReplayError::Replay(ReplayError::Store(StoreError::LifecycleWrite(_))))
    ));
    assert_eq!(everything(&data_dir), before);
    execute("DROP TRIGGER synthetic_failure");

    let retried = replay_settled(&all, &data_dir).unwrap();
    assert!(retried.observations_inserted > 0);
    let report = replay(&all, &data_dir).unwrap();
    assert_same_history(&data_dir, &report, &store_dir(&whole_home), &whole);
}

#[test]
fn replay_settled_holds_an_equal_time_group_until_one_millisecond_past_it() {
    let at = |offset: i64, data: Value| signals(T0 + offset, data);
    let mut all = vec![
        at(0, json!({"Soc": number(50.0)})),
        at(1_000, json!({"Soc": number(49.0)})),
        at(1_000, json!({"InsideTemp": number(21.0)})),
        at(61_000, json!({"Soc": number(48.0)})),
    ];
    let home = tempfile::tempdir().unwrap();
    let data_dir = store_dir(&home);
    for (newest, settled) in [(None, 1), (Some(61_001), 3)] {
        all.extend(newest.map(|offset| at(offset, json!({"Soc": number(47.0)}))));
        assert_eq!(replay_settled(&all, &data_dir).unwrap().observations_inserted, 1);
        let (fresh, _, _) = run(&all[..settled]);
        assert_eq!(history(&data_dir), history(&store_dir(&fresh)), "{settled}");
        assert_eq!(states(&data_dir), states(&store_dir(&fresh)), "{settled}");
    }
}

#[test]
fn replay_settled_takes_each_newly_settled_time_from_a_short_push() {
    // Two messages of each second.
    let all: Vec<Vec<u8>> = (0..=75)
        .flat_map(|second| {
            let at = T0 + second * 1_000;
            [
                signals(at, json!({"Soc": number(90.0 - second as f64 * 0.5)})),
                signals(at, json!({"InsideTemp": number(second as f64)})),
            ]
        })
        .collect();
    let home = tempfile::tempdir().unwrap();
    let data_dir = store_dir(&home);
    // Every newest second across more than ten, each in a call that opens the store afresh.
    for newest in 61..=75 {
        let half = 2 * newest + 1;
        let report = replay_settled(&all[..half], &data_dir).unwrap();
        assert_eq!(report.observations_inserted, 1, "newest {newest}");
        assert_eq!(latest(&data_dir, &report)["climate_state"]["inside_temp"], (newest - 61) as f64);

        // The other message of the newest time settles nothing, nor does a repeat.
        let before = everything(&data_dir);
        for _ in 0..2 {
            let again = replay_settled(&all[..=half], &data_dir).unwrap();
            assert_eq!(again.observations_inserted, 0, "newest {newest}");
            assert_eq!(everything(&data_dir), before, "newest {newest}");
        }

        let fresh = tempfile::tempdir().unwrap();
        let fresh_dir = store_dir(&fresh);
        let report = replay_settled(&all[..=half], &fresh_dir).unwrap();
        assert_eq!(report.observations_inserted, newest - 60, "newest {newest}");
        assert_eq!(history(&data_dir), history(&fresh_dir), "newest {newest}");
        assert_eq!(states(&data_dir), states(&fresh_dir), "newest {newest}");
    }
    let report = replay(&all, &data_dir).unwrap();
    let (whole_home, _, whole) = run(&all);
    assert_same_history(&data_dir, &report, &store_dir(&whole_home), &whole);
}

/// Both modes refuse `recording` and change no row.
fn assert_refused(recording: &[Vec<u8>], data_dir: &Path, case: &str) {
    let before = everything(data_dir);
    assert!(replay_settled(recording, data_dir).is_err(), "settled: {case}");
    assert_eq!(everything(data_dir), before, "settled: {case}");
    assert!(replay(recording, data_dir).is_err(), "final: {case}");
    assert_eq!(everything(data_dir), before, "final: {case}");
}

#[test]
fn replay_settled_refuses_a_changed_prefix_and_then_takes_an_extension() {
    let mut given = drive(T0)[..6].to_vec();
    given.insert(1, envelope(T0 + MINUTE, "alerts", json!({})));
    // Two messages of the newest time, both only read ahead.
    given.push(signals(T0 + 5 * MINUTE, json!({"InsideTemp": number(21.0)})));
    let home = tempfile::tempdir().unwrap();
    let data_dir = store_dir(&home);
    assert!(replay_settled(&given, &data_dir).unwrap().observations_inserted > 0);

    let changed = |index: usize, bytes: Vec<u8>| {
        let mut changed = given.clone();
        changed[index] = bytes;
        changed
    };
    let mut spaced = given[0].clone();
    spaced.push(b' ');
    let edited = changed(2, signals(T0 + MINUTE, json!({"Soc": number(1.0)})));
    let mut edited_and_longer = edited.clone();
    edited_and_longer.push(drive(T0)[6].clone());
    let mut reordered = given.clone();
    reordered.swap(6, 7);
    let mut without_alert = given.clone();
    without_alert.remove(1);
    let refused = [
        ("empty", Vec::new()),
        ("shorter", given[..7].to_vec()),
        ("first pruned", given[1..].to_vec()),
        ("alert pruned", without_alert),
        ("alert edited", changed(1, envelope(T0 + MINUTE + 1, "alerts", json!({})))),
        ("bytes edited", changed(0, spaced)),
        ("earlier field edited", edited),
        ("edited and longer", edited_and_longer),
        ("lookahead edited", changed(5, signals(T0 + 4 * MINUTE, json!({"Soc": number(1.0)})))),
        ("tie reordered", reordered),
    ];
    // Every call opens the store afresh.
    for _ in 0..2 {
        for (case, recording) in &refused {
            assert_refused(recording, &data_dir, case);
        }
    }

    // Additions that commit no row are held to as well.
    for added in [
        envelope(T0 + 5 * MINUTE, "alerts", json!({})),
        signals(T0 + 5 * MINUTE, json!({"OutsideTemp": number(11.0)})),
    ] {
        let shorter = given.clone();
        given.push(added);
        let before = everything(&data_dir);
        assert_eq!(replay_settled(&given, &data_dir).unwrap().observations_inserted, 0);
        assert_eq!(everything(&data_dir), before);
        assert_refused(&shorter, &data_dir, "addition pruned");
        let mut other = shorter;
        other.push(envelope(T0 + 5 * MINUTE, "errors", json!({})));
        assert_refused(&other, &data_dir, "addition edited");
    }

    let shorter = given.clone();
    given.extend_from_slice(&drive(T0)[6..]);
    assert!(replay_settled(&given, &data_dir).unwrap().observations_inserted > 0);
    assert_refused(&shorter, &data_dir, "extension pruned");

    let report = replay(&given, &data_dir).unwrap();
    let (whole_home, _, whole) = run(&given);
    assert_same_history(&data_dir, &report, &store_dir(&whole_home), &whole);
}

#[test]
fn a_final_replay_seals_a_settled_store_against_extensions() {
    let given = drive(T0);
    let home = tempfile::tempdir().unwrap();
    let data_dir = store_dir(&home);
    replay_settled(&given[..6], &data_dir).unwrap();
    assert_eq!(replay(&given, &data_dir).unwrap().drives_closed, 1);
    assert_refused(&given[..6], &data_dir, "before the final replay");

    for added in [
        envelope(T0 + 9 * MINUTE, "alerts", json!({})),
        status(T0 + 20 * MINUTE, "DISCONNECTED"),
    ] {
        let mut longer = given.clone();
        longer.push(added);
        assert_refused(&longer, &data_dir, "extension after the final replay");
    }

    for _ in 0..2 {
        assert_changes_nothing(&given, &data_dir);
        let before = everything(&data_dir);
        let report = replay_settled(&given, &data_dir).unwrap();
        assert_eq!(
            (report.observations_inserted, report.drives_closed, report.charges_closed),
            (0, 0, 0)
        );
        assert_eq!(everything(&data_dir), before);
    }
}

#[test]
fn only_replay_settled_refuses_a_store_filled_by_ordinary_replay() {
    let all = drive(T0);
    let home = tempfile::tempdir().unwrap();
    let data_dir = store_dir(&home);
    replay(&all[..6], &data_dir).unwrap();
    let before = everything(&data_dir);
    for recording in [&all[..6], &all[..]] {
        assert!(replay_settled(recording, &data_dir).is_err());
        assert_eq!(everything(&data_dir), before);
    }
    // Ordinary replay still extends the store and takes a shorter recording.
    assert_eq!(replay(&all, &data_dir).unwrap().drives_closed, 1);
    assert_changes_nothing(&all[..6], &data_dir);
}

#[path = "replay_sequence_tests.rs"]
mod sequences;

#[path = "replay_envelope_tests.rs"]
mod envelopes;

#[path = "replay_measured_tests.rs"]
mod measured;

#[path = "replay_loss_tests.rs"]
mod losses;

#[path = "replay_reconnect_tests.rs"]
mod reconnects;

#[path = "replay_summary_tests.rs"]
mod summaries;
