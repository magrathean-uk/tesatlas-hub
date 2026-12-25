// SPDX-License-Identifier: AGPL-3.0-only

//! `control export-history` against a synthetic store with two cars.

use std::{collections::BTreeMap, fs, os::unix::fs::PermissionsExt, path::PathBuf};

use rusqlite::params;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tesatlas_hub::{
    db::{HubStore, SourceDescriptor, VehicleDescriptor, hub_ids::HUB_ID_BASE as HUB},
    hub_pack::{ProjectionCharge, ProjectionChargeSample, ProjectionDrive, ProjectionPosition},
    lifecycle::OpenSessionState,
};
use uuid::Uuid;

use super::{
    CHARGE_COLUMNS, DRIVE_COLUMNS, FREE_SPACE_FLOOR, POSITION_COLUMNS, SAMPLE_COLUMNS, run,
    run_with_space,
};
use crate::{Cli, Command, ControlCommand};

#[path = "history_export_track_tests.rs"]
mod track;

/// 2026-01-10T00:00:00Z.
const T: i64 = 1_768_003_200_000;
const END: i64 = T + 86_400_000;
const HOUR: i64 = 3_600_000;
const HOSTILE: &str = "=HYPERLINK(\"x\"), \"quoted\"\nsecond line";

struct Fixture {
    directory: tempfile::TempDir,
    store: HubStore,
    car: Uuid,
    source: Uuid,
}

impl Fixture {
    fn output(&self) -> PathBuf {
        self.directory.path().join("export")
    }

    fn export(&self) -> (Result<(), String>, String) {
        self.export_period(T, END)
    }

    fn export_period(&self, from: i64, to: i64) -> (Result<(), String>, String) {
        let mut terminal = Vec::new();
        let result = run(&self.store, self.car, from, to, &self.output(), &mut terminal)
            .map_err(|error| error.to_string());
        (result, String::from_utf8(terminal).expect("terminal text"))
    }

    fn read(&self, name: &str) -> String {
        fs::read_to_string(self.output().join(name)).expect(name)
    }

    fn table(&self, name: &str) -> Vec<BTreeMap<String, String>> {
        let mut records = parse_csv(&self.read(name)).into_iter();
        let header = records.next().expect("header");
        records
            .map(|record| {
                assert_eq!(record.len(), header.len(), "{name}");
                header.iter().cloned().zip(record).collect()
            })
            .collect()
    }

    fn sql(&self, sql: &str, parameters: impl rusqlite::Params) {
        self.store.open().expect("connection").execute(sql, parameters).expect("synthetic row");
    }

    fn drive(&self, car: Uuid, row: Value) {
        self.sql(
            "INSERT INTO materialised_drives(vehicle_id, drive_id, car_id, drive_json)
             VALUES (?1, ?2, 1, ?3)",
            params![car.to_string(), row["id"].as_i64(), row.to_string()],
        );
    }

    fn charge(&self, car: Uuid, row: Value) {
        self.sql(
            "INSERT INTO materialised_charges(vehicle_id, charge_id, car_id, charge_json)
             VALUES (?1, ?2, 1, ?3)",
            params![car.to_string(), row["id"].as_i64(), row.to_string()],
        );
    }

    fn position(&self, car: Uuid, id: i64, drive: Option<i64>, at: i64) {
        let row = json!({"id": id, "drive_id": drive, "car_id": 1, "date_ms": at,
            "latitude": 10.5, "longitude": 20.25, "speed": 30, "elevation": null});
        self.sql(
            "INSERT INTO materialised_positions(vehicle_id, position_id, drive_id, car_id, position_json)
             VALUES (?1, ?2, ?3, 1, ?4)",
            params![car.to_string(), id, drive, row.to_string()],
        );
    }

    fn sample(&self, car: Uuid, id: i64, charge: i64, at: i64) {
        let row = json!({"id": id, "charge_process_id": charge, "timestamp_ms": at,
            "charger_power_kw": 11.0, "fast_charger_present": false});
        self.sql(
            "INSERT INTO materialised_charge_samples(vehicle_id, sample_id, charge_id, sample_json)
             VALUES (?1, ?2, ?3, ?4)",
            params![car.to_string(), id, charge, row.to_string()],
        );
    }

    fn open_row(&self, id: i64, domain: &str, parent: Option<i64>, row: Value) {
        self.sql(
            "INSERT INTO lifecycle_open_rows(source_id, source_table, source_row_id, vehicle_id,
                car_id, domain, parent_source_row_id, row_json)
             VALUES (?1, ?2, ?3, ?4, 1, ?2, ?5, ?6)",
            params![self.source.to_string(), domain, id, self.car.to_string(), parent, row.to_string()],
        );
    }

    /// An imported drive still open in the source, and a Hub charge still open.
    fn open_sessions(&self) {
        self.open_row(11, "drive", None, json!({"id": 11, "start_date_ms": T + 5 * HOUR}));
        self.open_row(111, "position", Some(11), json!({"id": 111}));
        let mut state: Value =
            serde_json::from_slice(&OpenSessionState::new().encode().expect("state")).expect("json");
        state["open_charge"] = json!({"id": HUB + 30, "car_id": 1, "start_date_ms": T + 6 * HOUR,
            "start_battery_level": 40, "start_rated_range_km": null, "is_dc": false,
            "max_charger_power_kw": null, "outside_temp_sum": 0.0, "outside_temp_count": 0,
            "last_energy_added": null, "last_battery_level": null, "last_rated_range_km": null});
        self.sql(
            "INSERT INTO vehicle_lifecycle_state(vehicle_id, car_id, last_observation_id,
                open_session_json, updated_at_ms) VALUES (?1, 1, 0, ?2, 0)",
            params![self.car.to_string(), serde_json::to_vec(&state).expect("state")],
        );
    }
}

fn fixture() -> Fixture {
    let directory = tempfile::tempdir().expect("temporary folder");
    let store = HubStore::initialize(directory.path().join("hub")).expect("store");
    let source = store
        .register_source(&SourceDescriptor::new("owner_api", "history-export"), 1_000)
        .expect("source")
        .source_id;
    let register = |key: &str, at| {
        store
            .register_vehicle(&VehicleDescriptor::new(source, key), at)
            .expect("vehicle")
            .vehicle_id
    };
    let car = register("car", 1_001);
    let other = register("other", 1_002);
    let fixture = Fixture { directory, store, car, source };

    // A drive from the source that the Hub finished, across the start.
    fixture.drive(car, json!({"id": 5, "car_id": 1, "start_date_ms": T - 600_000,
        "end_date_ms": T + 600_000, "distance_km": 12.5}));
    fixture.position(car, 100, Some(5), T - 500_000);
    fixture.position(car, HUB + 1, Some(5), T + 500_000);
    // A Hub drive with hostile text and empty values.
    fixture.drive(car, json!({"id": HUB + 10, "car_id": 1, "start_date_ms": T + HOUR,
        "end_date_ms": T + HOUR + 600_000, "distance_km": 7.25, "duration_min": 10,
        "outside_temp_avg": -3.5, "start_address": HOSTILE, "end_address": "+1 Example Road",
        "start_geofence": "-Depot", "end_geofence": "@home", "start_soc": null}));
    fixture.position(car, HUB + 11, Some(HUB + 10), T + HOUR);
    fixture.position(car, HUB + 12, Some(HUB + 10), T + HOUR + 600_000);
    fixture.sql(
        "INSERT INTO drive_elevation_coverage(vehicle_id, drive_id, coverage) VALUES (?1, ?2, 'partial')",
        params![car.to_string(), HUB + 10],
    );
    // Outside the period: one ends at its start, one starts at its end.
    fixture.drive(car, json!({"id": 6, "car_id": 1, "start_date_ms": T - 1_000, "end_date_ms": T}));
    fixture.position(car, 101, Some(6), T - 1_000);
    // On the border: it belongs to its drive, not to the period.
    fixture.position(car, 104, Some(6), T);
    fixture.drive(car, json!({"id": 7, "car_id": 1, "start_date_ms": END, "end_date_ms": END + 1_000}));
    fixture.position(car, 102, Some(7), END);
    // A standalone position inside the period and one before it.
    fixture.position(car, HUB + 40, None, T + 10);
    fixture.position(car, 103, None, T - 1);

    fixture.charge(car, json!({"id": 9, "car_id": 1, "start_date_ms": T, "end_date_ms": T + 1_000,
        "charge_energy_added": 10.5, "charge_energy_used_kwh": 11.0, "geofence": ""}));
    fixture.sample(car, 900, 9, T);
    fixture.sample(car, 901, 9, T + 1_000);
    fixture.charge(car, json!({"id": HUB + 20, "car_id": 1, "start_date_ms": T + 2 * HOUR,
        "end_date_ms": T + 3 * HOUR, "charge_energy_added": 3.25, "cost": -1.5,
        "address": "Charger, North", "billing_type": "per_kwh"}));
    fixture.sql(
        "UPDATE materialised_charges SET continues_plug_in = 1, owner_cost_set = 1
          WHERE vehicle_id = ?1 AND charge_id = ?2",
        params![car.to_string(), HUB + 20],
    );
    fixture.sample(car, HUB + 21, HUB + 20, T + 2 * HOUR);
    fixture.charge(car, json!({"id": 8, "car_id": 1, "start_date_ms": T - 2_000, "end_date_ms": T}));
    fixture.sample(car, 800, 8, T - 2_000);

    fixture.drive(other, json!({"id": 5, "car_id": 1, "start_date_ms": T + 1, "end_date_ms": T + 2,
        "distance_km": 1000.0, "start_address": "OTHER-CAR"}));
    fixture.position(other, 100, Some(5), T + 1);
    fixture.charge(other, json!({"id": 9, "car_id": 1, "start_date_ms": T + 1,
        "end_date_ms": T + 2, "charge_energy_added": 500.0, "address": "OTHER-CAR"}));
    fixture.sample(other, 900, 9, T + 1);
    fixture
}

fn parse_csv(text: &str) -> Vec<Vec<String>> {
    let (mut records, mut record, mut field) = (Vec::new(), Vec::new(), String::new());
    let mut quoted = false;
    let mut characters = text.chars().peekable();
    while let Some(character) = characters.next() {
        match character {
            '"' if quoted && characters.peek() == Some(&'"') => {
                characters.next();
                field.push('"');
            }
            '"' => quoted = !quoted,
            ',' if !quoted => record.push(std::mem::take(&mut field)),
            '\r' if !quoted && characters.peek() == Some(&'\n') => {}
            '\n' if !quoted => {
                record.push(std::mem::take(&mut field));
                records.push(std::mem::take(&mut record));
            }
            character => field.push(character),
        }
    }
    assert!(!quoted && field.is_empty() && record.is_empty(), "unfinished record");
    records
}

fn ids(rows: &[BTreeMap<String, String>], column: &str) -> Vec<i64> {
    rows.iter().map(|row| row[column].parse().expect("id")).collect()
}

#[test]
fn history_export_writes_every_row_of_the_car_and_period_as_stored() {
    let fixture = fixture();
    let catalogue = fixture.store.database_path().to_path_buf();
    let wal = PathBuf::from(format!("{}-wal", catalogue.display()));
    // A read-only open may leave an empty write-ahead log where there was none.
    let stored = || (fs::read(&catalogue).expect("catalogue"), fs::read(&wal).unwrap_or_default());
    let before = stored();

    let (result, terminal) = fixture.export();
    result.expect("export");

    assert!(stored() == before, "the export changed the database");
    let terminal: Value = serde_json::from_str(&terminal).expect("one JSON line");
    assert_eq!(terminal, json!({"status": "exported", "drives": 2, "charges": 2,
        "positions": 5, "chargeSamples": 3, "gpxFiles": 2, "openSessionsNotExported": 0,
        "drivesWithoutWholeTrack": 0}));

    let drives = fixture.table("drives.csv");
    assert_eq!(ids(&drives, "drive_id"), [5, HUB + 10]);
    assert_eq!(drives[0]["start_time_utc"], "2026-01-09T23:50:00Z");
    assert_eq!(drives[0]["end_time_utc"], "2026-01-10T00:10:00Z");
    assert_eq!(drives[0]["distance_km"], "12.5");
    assert_eq!(drives[0]["origin"], "from the source, continued by the Hub");
    assert_eq!(drives[1]["origin"], "made by the Hub");
    assert_eq!(drives[1]["start_address"], format!("'{HOSTILE}"));
    assert_eq!(drives[1]["end_address"], "'+1 Example Road");
    assert_eq!(drives[1]["start_geofence"], "'-Depot");
    assert_eq!(drives[1]["end_geofence"], "'@home");
    assert_eq!(drives[1]["outside_temp_avg_c"], "-3.5");
    assert_eq!(drives[1]["start_battery_percent"], "");
    assert_eq!(drives[1]["elevation_coverage"], "partial");
    assert_eq!(drives[0]["elevation_coverage"], "");

    let charges = fixture.table("charges.csv");
    assert_eq!(ids(&charges, "charge_id"), [9, HUB + 20]);
    assert_eq!(charges[0]["charge_energy_used_kwh"], "11.0");
    assert_eq!(charges[0]["origin"], "from the source");
    assert_eq!(charges[1]["cost"], "-1.5");
    assert_eq!(charges[1]["address"], "Charger, North");
    assert_eq!(charges[1]["billing_type"], "per_kwh");
    assert_eq!(charges[1]["continues_plug_in"], "1");
    assert_eq!(charges[1]["owner_cost_marker"], "1");

    let positions = fixture.table("positions.csv");
    assert_eq!(ids(&positions, "position_id"), [100, HUB + 1, HUB + 11, HUB + 12, HUB + 40]);
    assert_eq!(positions[0]["time_utc"], "2026-01-09T23:51:40Z");
    assert_eq!(positions[0]["latitude_deg"], "10.5");
    assert_eq!(positions[0]["longitude_deg"], "20.25");
    assert_eq!(positions[0]["speed_kmh"], "30");
    assert_eq!(positions[0]["elevation_m"], "");
    assert_eq!(positions[4]["drive_id"], "");

    let samples = fixture.table("charge_samples.csv");
    assert_eq!(ids(&samples, "sample_id"), [900, 901, HUB + 21]);
    assert_eq!(samples[1]["time_utc"], "2026-01-10T00:00:01Z");
    assert_eq!(samples[1]["charger_power_kw"], "11.0");
    assert_eq!(samples[1]["fast_charger_present"], "false");

    let gpx = fixture.read("drive-5.gpx");
    assert_eq!(gpx.matches("<trkpt ").count(), 2);
    assert!(gpx.contains("<time>2026-01-09T23:51:40Z</time>") && gpx.ends_with("</gpx>\n"));
    assert_eq!(fixture.read(&format!("drive-{}.gpx", HUB + 10)).matches("<trkpt ").count(), 2);

    let summary = fixture.read("summary.txt");
    for line in [
        "Drives: 2 (made by the Hub 1, from the source 0, from the source and continued by the Hub 1)",
        "Charges: 2 (made by the Hub 1, from the source 1, from the source and continued by the Hub 0)",
        "Positions: 5",
        "Charge samples: 3",
        "Distance: 19.750 km (drives without a figure: 0)",
        "Energy added to the battery: 13.750 kWh (charges without a figure: 0)",
        "Energy drawn from the charger: 11.000 kWh (charges without a figure: 1)",
        "First recorded time: 2026-01-09T23:50:00Z",
        "Last recorded time: 2026-01-10T03:00:00Z",
        "drive 5, 2026-01-09T23:50:00Z to 2026-01-10T00:10:00Z, from the source, continued by the Hub",
    ] {
        assert!(summary.lines().any(|found| found == line), "missing: {line}\n{summary}");
    }
    for name in ["drives.csv", "charges.csv", "summary.txt"] {
        assert!(!fixture.read(name).contains("OTHER-CAR"));
    }

    let manifest: Value = serde_json::from_str(&fixture.read("manifest.json")).expect("manifest");
    assert_eq!(manifest["formatVersion"], 1);
    assert_eq!(manifest["period"], json!({"from": "2026-01-10T00:00:00Z", "to": "2026-01-11T00:00:00Z"}));
    let mut listed = BTreeMap::new();
    for file in manifest["files"].as_array().expect("files") {
        let name = file["name"].as_str().expect("name").to_owned();
        let bytes = fs::read(fixture.output().join(&name)).expect("listed file");
        let sum: String = Sha256::digest(&bytes).iter().map(|byte| format!("{byte:02x}")).collect();
        assert_eq!(file["sha256"], sum, "{name}");
        listed.insert(name, file["rows"].as_u64());
    }
    assert_eq!(listed["drives.csv"], Some(2));
    assert_eq!(listed["charges.csv"], Some(2));
    assert_eq!(listed["positions.csv"], Some(5));
    assert_eq!(listed["charge_samples.csv"], Some(3));
    assert_eq!(listed["drive-5.gpx"], Some(2));
    assert_eq!(listed["summary.txt"], None);

    let mode = |path: &std::path::Path| fs::metadata(path).expect("mode").permissions().mode() & 0o777;
    assert_eq!(mode(&fixture.output()), 0o700);
    let mut files = 0;
    for entry in fs::read_dir(fixture.output()).expect("folder") {
        assert_eq!(mode(&entry.expect("entry").path()), 0o600);
        files += 1;
    }
    assert_eq!(files, listed.len() + 1);
}

#[test]
fn history_export_period_includes_its_start_and_excludes_its_end() {
    let fixture = fixture();
    // Only the charge that starts at `from` and ends inside; the drive across it.
    fixture.export_period(T, T + 1).0.expect("export");
    assert_eq!(ids(&fixture.table("charges.csv"), "charge_id"), [9]);
    assert_eq!(ids(&fixture.table("drives.csv"), "drive_id"), [5]);
    // A session brings all of its own rows, also those outside the period.
    assert_eq!(ids(&fixture.table("charge_samples.csv"), "sample_id"), [900, 901]);
    assert_eq!(ids(&fixture.table("positions.csv"), "position_id"), [100, HUB + 1]);
}

#[test]
fn history_export_lists_open_sessions_and_fails_after_writing_the_rest() {
    let fixture = fixture();
    fixture.open_sessions();
    let (result, terminal) = fixture.export();
    let error = result.expect_err("open sessions");
    assert!(error.contains("2 sessions are still open") && error.contains("summary.txt"), "{error}");
    let terminal: Value = serde_json::from_str(&terminal).expect("one JSON line");
    assert_eq!(terminal["openSessionsNotExported"], 2);
    let summary = fixture.read("summary.txt");
    for line in [
        "drive 11, started 2026-01-10T05:00:00Z, 1 stored reading not exported",
        &format!("charge {}, started 2026-01-10T06:00:00Z, 0 stored readings not exported", HUB + 30),
    ] {
        assert!(summary.lines().any(|found| found == line), "missing: {line}\n{summary}");
    }
    assert!(summary.contains("window close"));
    assert_eq!(ids(&fixture.table("positions.csv"), "position_id").len(), 5);
    let manifest: Value = serde_json::from_str(&fixture.read("manifest.json")).expect("manifest");
    assert_eq!(manifest["openSessionsNotExported"], 2);
}

#[test]
fn history_export_says_so_when_the_open_session_record_cannot_be_read() {
    let fixture = fixture();
    fixture.sql(
        "INSERT INTO vehicle_lifecycle_state(vehicle_id, car_id, last_observation_id,
            open_session_json, updated_at_ms) VALUES (?1, 1, 0, ?2, 0)",
        params![fixture.car.to_string(), b"{}".to_vec()],
    );
    let error = fixture.export().0.expect_err("unreadable record");
    assert!(error.contains("cannot be read"), "{error}");
    assert!(fixture.read("summary.txt").contains("cannot be read"));
    assert!(fixture.output().join("manifest.json").exists());
}

#[test]
fn history_export_ignores_a_session_that_opened_after_the_period() {
    let fixture = fixture();
    fixture.open_sessions();
    fixture.export_period(T, T + HOUR).0.expect("nothing open in this period");
}

#[test]
fn history_export_refuses_an_existing_folder_and_an_empty_period() {
    let fixture = fixture();
    let error = fixture.export_period(END, T).0.expect_err("reversed");
    assert!(error.contains("--from must be before --to"), "{error}");
    assert!(!fixture.output().exists());

    fs::create_dir(fixture.output()).expect("folder");
    fs::write(fixture.output().join("kept"), "kept").expect("file");
    let error = fixture.export().0.expect_err("existing folder");
    assert!(error.contains("already exists"), "{error}");
    assert_eq!(fs::read_dir(fixture.output()).expect("folder").count(), 1);
    assert_eq!(fixture.read("kept"), "kept");
}

#[test]
fn history_export_that_fails_in_the_middle_leaves_nothing_and_names_no_value() {
    let fixture = fixture();
    fixture.sql(
        "UPDATE materialised_positions SET position_json = json_set(position_json, '$.latitude', 'SECRET')
          WHERE vehicle_id = ?1 AND position_id = ?2",
        params![fixture.car.to_string(), HUB + 12],
    );
    let (result, terminal) = fixture.export();
    let error = result.expect_err("unreadable row");
    assert!(error.contains("a stored row cannot be read"), "{error}");
    assert!(!error.contains("SECRET") && !terminal.contains("SECRET"));
    assert!(!fixture.output().exists(), "a failed export leaves nothing");
}

#[test]
fn history_export_runs_beside_a_writer_and_reads_only_committed_rows() {
    let fixture = fixture();
    let writer = fixture.store.open().expect("writer");
    writer
        .execute_batch(&format!(
            "BEGIN IMMEDIATE; DELETE FROM materialised_charge_samples WHERE vehicle_id = '{}';",
            fixture.car
        ))
        .expect("uncommitted change");
    fixture.export().0.expect("export");
    assert_eq!(fixture.table("charge_samples.csv").len(), 3);
}

#[test]
fn history_export_keeps_a_stored_field_it_does_not_know() {
    let fixture = fixture();
    fixture.sql(
        "UPDATE materialised_positions SET position_json = json_set(position_json, '$.later_field', 7)
          WHERE vehicle_id = ?1 AND position_id = 100",
        params![fixture.car.to_string()],
    );
    fixture.export().0.expect("export");
    let positions = fixture.table("positions.csv");
    assert_eq!(positions[0]["other_fields_json"], "{\"later_field\":7}");
    assert_eq!(positions[1]["other_fields_json"], "");
}

#[test]
fn history_export_has_a_column_for_every_stored_field() {
    fn check<T: serde::Serialize + serde::de::DeserializeOwned>(minimal: Value, columns: &[(&str, &str)]) {
        let row: T = serde_json::from_value(minimal).expect("minimal row");
        let stored = serde_json::to_value(row).expect("row");
        for key in stored.as_object().expect("object").keys() {
            assert!(columns.iter().any(|(name, _)| name == key), "no column for {key}");
        }
    }
    check::<ProjectionDrive>(
        json!({"id": 1, "car_id": 1, "start_date_ms": 1, "end_date_ms": 2}),
        DRIVE_COLUMNS,
    );
    check::<ProjectionCharge>(json!({"id": 1, "car_id": 1, "start_date_ms": 1}), CHARGE_COLUMNS);
    check::<ProjectionPosition>(
        json!({"id": 1, "car_id": 1, "date_ms": 1, "latitude": 1.0, "longitude": 1.0}),
        POSITION_COLUMNS,
    );
    check::<ProjectionChargeSample>(
        json!({"id": 1, "charge_process_id": 1, "timestamp_ms": 1}),
        SAMPLE_COLUMNS,
    );
}

#[test]
fn history_export_times_are_rfc_3339_with_a_zone() {
    let parse = |from: &str| {
        Cli::try_parse_from([
            "tesatlas-hub", "control", "export-history", "--from", from,
            "--to", "2026-01-11T00:00:00Z", "--output", "out",
        ])
    };
    let Ok(Cli { command: Command::Control { command: ControlCommand::ExportHistory { from, .. }, .. }, .. }) =
        parse("2026-01-10T01:00:00+01:00")
    else {
        panic!("the command must parse");
    };
    assert_eq!(from, T);
    for wrong in ["2026-01-10", "2026-01-10T00:00:00", "yesterday"] {
        assert!(parse(wrong).is_err(), "{wrong}");
    }
}

#[test]
fn history_export_reads_in_one_transaction() {
    let fixture = fixture();
    let export = fixture.store.open_history_export(fixture.car, T, END).expect("export");
    fixture.sql(
        "DELETE FROM materialised_charge_samples WHERE vehicle_id = ?1",
        params![fixture.car.to_string()],
    );
    let mut visited = 0;
    export
        .charge_samples(|_| -> Result<(), tesatlas_hub::db::StoreError> {
            visited += 1;
            Ok(())
        })
        .expect("samples");
    assert_eq!(visited, 3);
}

#[test]
fn history_export_names_a_held_charge_reading_on_its_own() {
    let fixture = fixture();
    let mut state: Value =
        serde_json::from_slice(&OpenSessionState::new().encode().expect("state")).expect("json");
    state["pending_counter_reset"] = json!({"charge_id": HUB + 30, "coordinates": null,
        "odometer_km": null, "odometer_coarse": null,
        "sample": {"id": HUB + 31, "charge_process_id": HUB + 30, "timestamp_ms": T + 6 * HOUR}});
    fixture.sql(
        "INSERT INTO vehicle_lifecycle_state(vehicle_id, car_id, last_observation_id,
            open_session_json, updated_at_ms) VALUES (?1, 1, 0, ?2, 0)",
        params![fixture.car.to_string(), serde_json::to_vec(&state).expect("state")],
    );
    let error = fixture.export().0.expect_err("held reading");
    assert!(error.contains("1 session is still open"), "{error}");
    let line = "a charge reading held until the next one, from 2026-01-10T06:00:00Z";
    let summary = fixture.read("summary.txt");
    assert!(summary.lines().any(|found| found == line), "{summary}");
}

#[test]
fn history_export_guards_texts_that_start_with_a_tab_a_return_or_an_apostrophe() {
    let fixture = fixture();
    fixture.drive(fixture.car, json!({"id": 40, "car_id": 1, "start_date_ms": T + 4 * HOUR,
        "end_date_ms": T + 4 * HOUR + 1, "start_address": "\ttab", "end_address": "\rreturn",
        "start_geofence": "'quoted", "end_geofence": "plain"}));
    fixture.position(fixture.car, 400, Some(40), T + 4 * HOUR);
    fixture.export().0.expect("export");
    let drives = fixture.table("drives.csv");
    let row = drives.iter().find(|row| row["drive_id"] == "40").expect("drive");
    assert_eq!(row["start_address"], "'\ttab");
    assert_eq!(row["end_address"], "'\rreturn");
    assert_eq!(row["start_geofence"], "''quoted");
    assert_eq!(row["end_geofence"], "plain");
}

#[test]
fn history_export_takes_a_sample_without_a_stored_charge_by_its_own_time() {
    let fixture = fixture();
    fixture.sample(fixture.car, 700, 70, T + 7 * HOUR);
    fixture.sample(fixture.car, 701, 70, END);
    fixture.sample(fixture.car, 702, 70, T - 1);
    fixture.export().0.expect("export");
    assert_eq!(ids(&fixture.table("charge_samples.csv"), "sample_id"), [900, 901, HUB + 21, 700]);
}

/// One row of each table with a value of its own in every field: header, then
/// the cell it must give.
#[test]
fn history_export_puts_every_stored_field_under_its_own_header() {
    let fixture = fixture();
    let car = fixture.car.to_string();
    let start = T + 8 * HOUR;
    let drive = json!({"id": 50, "car_id": 2, "start_date_ms": start, "end_date_ms": start + 1_000,
        "optimized_at_ms": start + 2_000, "distance_km": 3.5, "duration_min": 4, "efficiency": 0.5,
        "outside_temp_avg": 6.5, "inside_temp_avg": 7.5, "speed_max": 8, "power_max": 9,
        "power_min": -10, "start_ideal_range_km": 11.5, "end_ideal_range_km": 12.5,
        "start_address": "a13", "end_address": "a14", "start_geofence": "a15",
        "end_geofence": "a16", "start_latitude": 17.5, "start_longitude": 18.5,
        "end_latitude": 19.5, "end_longitude": 20.5, "start_soc": 21, "end_soc": 22,
        "start_rated_range_km": 23.5, "end_rated_range_km": 24.5, "ascent": 25, "descent": 26});
    fixture.sql(
        "INSERT INTO materialised_drives(vehicle_id, drive_id, car_id, drive_json)
         VALUES (?1, 50, 1, ?2)",
        params![car, drive.to_string()],
    );
    fixture.position(fixture.car, 500, Some(50), start);
    let charge = json!({"id": 51, "car_id": 2, "start_date_ms": start, "end_date_ms": start + 1_000,
        "charge_energy_added": 3.5, "charge_energy_used_kwh": 4.5, "start_ideal_range_km": 5.5,
        "end_ideal_range_km": 6.5, "cost": 7.5, "fast_charger_type": "c8", "billing_type": "c9",
        "cost_per_unit": 10.5, "session_fee": 11.5, "start_latitude": 12.5,
        "start_longitude": 13.5, "start_battery_level": 14, "end_battery_level": 15,
        "duration_min": 16, "address": "c17", "location_name": "c18", "geofence": "c19",
        "is_dc": true, "charge_rate_km_per_hour": 21.5, "max_charger_power_kw": 22,
        "outside_temp_avg": 23.5, "start_rated_range_km": 24.5, "end_rated_range_km": 25.5});
    fixture.sql(
        "INSERT INTO materialised_charges(vehicle_id, charge_id, car_id, charge_json)
         VALUES (?1, 51, 1, ?2)",
        params![car, charge.to_string()],
    );
    // A position of no drive is written as stored, whatever its types.
    let position = json!({"id": 52, "drive_id": 2, "car_id": 3, "date_ms": start,
        "latitude": 5.5, "longitude": 6.5, "speed": 7, "power": 8, "battery_level": 9,
        "usable_battery_level": 10, "elevation": 11, "odometer": 12.5,
        "ideal_battery_range_km": 13.5, "est_battery_range_km": 14.5,
        "rated_battery_range_km": 15.5, "fan_status": 16, "driver_temp_setting": 17.5,
        "passenger_temp_setting": 18.5, "is_climate_on": true, "is_rear_defroster_on": false,
        "is_front_defroster_on": 21, "inside_temp": 22.5, "outside_temp": 23.5,
        "battery_heater": 24, "battery_heater_on": 25, "battery_heater_no_power": 26,
        "tpms_pressure_fl": 27.5, "tpms_pressure_fr": 28.5, "tpms_pressure_rl": 29.5,
        "tpms_pressure_rr": 30.5});
    fixture.sql(
        "INSERT INTO materialised_positions(vehicle_id, position_id, drive_id, car_id, position_json)
         VALUES (?1, 52, NULL, 1, ?2)",
        params![car, position.to_string()],
    );
    let sample = json!({"id": 53, "charge_process_id": 2, "timestamp_ms": start,
        "battery_level": 4, "usable_battery_level": 5, "charge_energy_added_kwh": 6.5,
        "charger_power_kw": 7.5, "charger_voltage": 8, "charger_actual_current": 9,
        "charger_pilot_current": 10, "charger_phases": 11, "ideal_range_km": 12.5,
        "rated_range_km": 13.5, "outside_temp_c": 14.5, "battery_heater_on": 15,
        "battery_heater": 16, "battery_heater_no_power": 17, "not_enough_power_to_heat": 18,
        "fast_charger_present": 19, "fast_charger_brand": "s20", "fast_charger_type": "s21",
        "charge_cable": "s22"});
    fixture.sql(
        "INSERT INTO materialised_charge_samples(vehicle_id, sample_id, charge_id, sample_json)
         VALUES (?1, 53, 2, ?2)",
        params![car, sample.to_string()],
    );
    fixture.export().0.expect("export");

    let at = "2026-01-10T08:00:00Z";
    let check = |file: &str, key: &str, id: &str, expected: &[(&str, &str)]| {
        let rows = fixture.table(file);
        let mut row = rows.into_iter().find(|row| row[key] == id).expect(file);
        row.remove("track");
        let expected: BTreeMap<String, String> = expected
            .iter()
            .map(|(header, value)| ((*header).to_owned(), (*value).to_owned()))
            .collect();
        assert_eq!(row, expected, "{file}");
    };
    check("drives.csv", "drive_id", "50", &[
        ("drive_id", "50"), ("car_id", "2"), ("start_time_utc", at),
        ("end_time_utc", "2026-01-10T08:00:01Z"), ("optimized_time_utc", "2026-01-10T08:00:02Z"),
        ("distance_km", "3.5"), ("duration_min", "4"), ("efficiency", "0.5"),
        ("outside_temp_avg_c", "6.5"), ("inside_temp_avg_c", "7.5"), ("speed_max_kmh", "8"),
        ("power_max_kw", "9"), ("power_min_kw", "-10"), ("start_ideal_range_km", "11.5"),
        ("end_ideal_range_km", "12.5"), ("start_address", "a13"), ("end_address", "a14"),
        ("start_geofence", "a15"), ("end_geofence", "a16"), ("start_latitude_deg", "17.5"),
        ("start_longitude_deg", "18.5"), ("end_latitude_deg", "19.5"),
        ("end_longitude_deg", "20.5"), ("start_battery_percent", "21"),
        ("end_battery_percent", "22"), ("start_rated_range_km", "23.5"),
        ("end_rated_range_km", "24.5"), ("ascent_m", "25"), ("descent_m", "26"),
        ("elevation_coverage", ""), ("origin", "from the source"), ("other_fields_json", ""),
    ]);
    check("charges.csv", "charge_id", "51", &[
        ("charge_id", "51"), ("car_id", "2"), ("start_time_utc", at),
        ("end_time_utc", "2026-01-10T08:00:01Z"), ("charge_energy_added_kwh", "3.5"),
        ("charge_energy_used_kwh", "4.5"), ("start_ideal_range_km", "5.5"),
        ("end_ideal_range_km", "6.5"), ("cost", "7.5"), ("fast_charger_type", "c8"),
        ("billing_type", "c9"), ("cost_per_unit", "10.5"), ("session_fee", "11.5"),
        ("start_latitude_deg", "12.5"), ("start_longitude_deg", "13.5"),
        ("start_battery_percent", "14"), ("end_battery_percent", "15"), ("duration_min", "16"),
        ("address", "c17"), ("location_name", "c18"), ("geofence", "c19"), ("is_dc", "true"),
        ("charge_rate_km_per_h", "21.5"), ("max_charger_power_kw", "22"),
        ("outside_temp_avg_c", "23.5"), ("start_rated_range_km", "24.5"),
        ("end_rated_range_km", "25.5"), ("continues_plug_in", ""), ("owner_cost_marker", "0"),
        ("origin", "from the source"), ("other_fields_json", ""),
    ]);
    check("positions.csv", "position_id", "52", &[
        ("position_id", "52"), ("drive_id", "2"), ("car_id", "3"), ("time_utc", at),
        ("latitude_deg", "5.5"), ("longitude_deg", "6.5"), ("speed_kmh", "7"), ("power_kw", "8"),
        ("battery_percent", "9"), ("usable_battery_percent", "10"), ("elevation_m", "11"),
        ("odometer_km", "12.5"), ("ideal_battery_range_km", "13.5"),
        ("est_battery_range_km", "14.5"), ("rated_battery_range_km", "15.5"), ("fan_status", "16"),
        ("driver_temp_setting_c", "17.5"), ("passenger_temp_setting_c", "18.5"),
        ("is_climate_on", "true"), ("is_rear_defroster_on", "false"),
        ("is_front_defroster_on", "21"), ("inside_temp_c", "22.5"), ("outside_temp_c", "23.5"),
        ("battery_heater", "24"), ("battery_heater_on", "25"), ("battery_heater_no_power", "26"),
        ("tpms_pressure_fl_bar", "27.5"), ("tpms_pressure_fr_bar", "28.5"),
        ("tpms_pressure_rl_bar", "29.5"), ("tpms_pressure_rr_bar", "30.5"),
        ("other_fields_json", ""),
    ]);
    check("charge_samples.csv", "sample_id", "53", &[
        ("sample_id", "53"), ("charge_id", "2"), ("time_utc", at), ("battery_percent", "4"),
        ("usable_battery_percent", "5"), ("charge_energy_added_kwh", "6.5"),
        ("charger_power_kw", "7.5"), ("charger_voltage_v", "8"), ("charger_actual_current_a", "9"),
        ("charger_pilot_current_a", "10"), ("charger_phases", "11"), ("ideal_range_km", "12.5"),
        ("rated_range_km", "13.5"), ("outside_temp_c", "14.5"), ("battery_heater_on", "15"),
        ("battery_heater", "16"), ("battery_heater_no_power", "17"),
        ("not_enough_power_to_heat", "18"), ("fast_charger_present", "19"),
        ("fast_charger_brand", "s20"), ("fast_charger_type", "s21"), ("charge_cable", "s22"),
        ("other_fields_json", ""),
    ]);
}

/// Enough positions of no drive for the space to be looked at again while they
/// are written.
fn many_positions(fixture: &Fixture) {
    for index in 0..2_500 {
        fixture.position(fixture.car, 10_000 + index, None, T + 9 * HOUR + index);
    }
}

fn export_with_space(fixture: &Fixture, free: &mut dyn FnMut() -> Option<u64>) -> String {
    let mut terminal = Vec::new();
    let error = run_with_space(
        &fixture.store, fixture.car, (T, END), &fixture.output(), &mut terminal, free,
    )
    .expect_err("no space")
    .to_string();
    assert!(terminal.is_empty());
    error
}

#[test]
fn history_export_stops_before_the_first_file_when_space_is_short() {
    let fixture = fixture();
    let error = export_with_space(&fixture, &mut || Some(FREE_SPACE_FLOOR - 1));
    assert!(error.contains("512 MiB"), "{error}");
    assert!(!fixture.output().exists());
}

#[test]
fn history_export_stops_when_space_runs_short_and_removes_only_what_it_made() {
    let fixture = fixture();
    many_positions(&fixture);
    let mut looks = 0;
    let foreign = fixture.output().join("kept");
    let error = export_with_space(&fixture, &mut || {
        looks += 1;
        // Enough at the start and at the first parked row.
        if looks <= 2 {
            return Some(FREE_SPACE_FLOOR);
        }
        fs::write(&foreign, "kept").expect("file of someone else");
        Some(0)
    });
    assert!(error.contains("512 MiB") && looks == 3, "{error}");
    let left: Vec<_> = fs::read_dir(fixture.output())
        .expect("folder")
        .map(|entry| entry.expect("entry").file_name())
        .collect();
    assert_eq!(left, ["kept"]);
}

/// The sort of the parked positions may have used the room, so the space is
/// looked at again before the first of them.
#[test]
fn history_export_looks_at_the_space_again_before_the_first_parked_row() {
    let fixture = fixture();
    let mut looks = 0;
    let error = export_with_space(&fixture, &mut || {
        looks += 1;
        Some(if looks == 1 { FREE_SPACE_FLOOR } else { 0 })
    });
    assert!(error.contains("512 MiB") && looks == 2, "{error}");
    assert!(!fixture.output().exists());
}

#[test]
fn history_export_removes_nothing_through_a_link_put_in_place_of_its_folder() {
    let fixture = fixture();
    many_positions(&fixture);
    let other = fixture.directory.path().join("other");
    let moved = fixture.directory.path().join("moved");
    fs::create_dir(&other).expect("folder of someone else");
    let names = ["drives.csv", "positions.csv", "drive-5.gpx", "charges.csv"];
    for name in names {
        fs::write(other.join(name), "kept").expect("file of someone else");
    }
    let mut looks = 0;
    export_with_space(&fixture, &mut || {
        looks += 1;
        if looks == 1 {
            return Some(FREE_SPACE_FLOOR);
        }
        fs::rename(fixture.output(), &moved).expect("move the folder");
        std::os::unix::fs::symlink(&other, fixture.output()).expect("link");
        Some(0)
    });
    for name in names {
        assert_eq!(fs::read_to_string(other.join(name)).expect(name), "kept");
    }
    assert!(fixture.output().is_symlink(), "the link is not the export's to remove");
    assert_eq!(fs::read_dir(&moved).expect("moved folder").count(), 0);
}
