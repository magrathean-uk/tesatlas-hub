// SPDX-License-Identifier: AGPL-3.0-only

//! The tracks of `control export-history` and `control export-gpx` where an
//! import keeps a drive's positions outside `materialised_positions`.

use rusqlite::params;
use serde_json::{Value, json};
use tesatlas_hub::{db::hub_ids::HUB_ID_BASE as HUB, gpx::export_drive_gpx};

use super::{Fixture, HOUR, T, fixture, ids};

fn at(hour: i64, second: i64) -> i64 {
    T + hour * HOUR + second * 1_000
}

fn drive(fixture: &Fixture, id: i64, start: i64, end: i64) {
    fixture.drive(fixture.car, json!({"id": id, "car_id": 1, "start_date_ms": start, "end_date_ms": end}));
}

/// Lists the drive as one the prior import brought.
fn imported(fixture: &Fixture, id: i64) {
    let connection = fixture.store.open().expect("connection");
    connection.execute_batch("PRAGMA foreign_keys = OFF").expect("synthetic rows");
    connection
        .execute(
            "INSERT INTO import_projection_state_rows(
                vehicle_id, entity_ordinal, entity_id, car_id, projection_sha256)
             VALUES (?1, 1, ?2, 1, zeroblob(32))",
            params![fixture.car.to_string(), id],
        )
        .expect("state row");
}

fn route(fixture: &Fixture, drive: i64, points: &[(i64, i64)]) {
    let positions: Vec<Value> = points
        .iter()
        .map(|(id, time)| {
            json!({"id": id, "drive_id": drive, "car_id": 1, "date_ms": time,
                "latitude": 11.5, "longitude": 21.25})
        })
        .collect();
    let json = serde_json::to_vec(&positions).expect("route");
    let blob = zstd::bulk::compress(&json, 3).expect("compressed");
    fixture.sql(
        "INSERT INTO drive_route_positions(vehicle_id, drive_id, position_count, json_bytes, positions)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![fixture.car.to_string(), drive, points.len() as i64, json.len() as i64, blob],
    );
}

fn lost(fixture: &Fixture, loser: i64, winner: i64) {
    fixture.sql(
        "INSERT INTO import_seam_links(vehicle_id, entity, loser_id, winner_id, decided_seq)
         VALUES (?1, 'drive', ?2, ?3, 1)",
        params![fixture.car.to_string(), loser, winner],
    );
}

fn track_of(fixture: &Fixture, drive_id: i64) -> String {
    let drives = fixture.table("drives.csv");
    let row = drives.iter().find(|row| row["drive_id"] == drive_id.to_string()).expect("drive row");
    row.get("track").cloned().unwrap_or_default()
}

fn points(fixture: &Fixture, drive_id: i64) -> Vec<i64> {
    let all = fixture.table("positions.csv");
    let own: Vec<_> = all.into_iter().filter(|row| row["drive_id"] == drive_id.to_string()).collect();
    ids(&own, "position_id")
}

fn trackpoints(fixture: &Fixture, drive_id: i64) -> usize {
    fixture.read(&format!("drive-{drive_id}.gpx")).matches("<trkpt ").count()
}

/// Drives 20 to 25, 30 and HUB+60 to HUB+62, one case each.
fn tracks() -> Fixture {
    let fixture = fixture();
    let car = fixture.car;
    // Imported, with a stored route given out of order.
    drive(&fixture, 20, at(4, 0), at(4, 60));
    imported(&fixture, 20);
    route(&fixture, 20, &[(201, at(4, 30)), (200, at(4, 0))]);
    // Imported, no route and no row.
    drive(&fixture, 21, at(5, 0), at(5, 60));
    imported(&fixture, 21);
    // Imported, a route and Hub rows, one id in both.
    drive(&fixture, 22, at(6, 0), at(6, 60));
    imported(&fixture, 22);
    route(&fixture, 22, &[(220, at(6, 0)), (221, at(6, 40))]);
    fixture.position(car, HUB + 50, Some(22), at(6, 20));
    fixture.position(car, 221, Some(22), at(6, 40));
    // Imported, merged: only the Hub's rows that moved to it are rows.
    drive(&fixture, 23, at(7, 0), at(7, 60));
    imported(&fixture, 23);
    fixture.position(car, HUB + 51, Some(23), at(7, 0));
    // Imported with a route, and another source drive was merged into it.
    drive(&fixture, 24, at(8, 0), at(8, 60));
    imported(&fixture, 24);
    route(&fixture, 24, &[(240, at(8, 0))]);
    lost(&fixture, 99, 24);
    // Imported with a route, the destination of an active drive repair.
    drive(&fixture, 25, at(9, 0), at(9, 60));
    imported(&fixture, 25);
    route(&fixture, 25, &[(250, at(9, 0))]);
    let connection = fixture.store.open().expect("connection");
    connection.execute_batch("PRAGMA foreign_keys = OFF").expect("synthetic rows");
    connection
        .execute(
            "INSERT INTO drive_repair_changes(vehicle_id, component_key, batch_id, policy_version,
                destination_drive_id, effective_start_ms, input_digest, protection_digest, state,
                updated_at_ms)
             VALUES (?1, zeroblob(32), 1, 1, 25, 0, zeroblob(32), zeroblob(32), 'active', 0)",
            params![car.to_string()],
        )
        .expect("repair change");
    // A drive open at a take-over, which the Hub closed: its source rows are here.
    drive(&fixture, 30, at(10, 0), at(10, 60));
    fixture.position(car, 300, Some(30), at(10, 0));
    fixture.position(car, HUB + 52, Some(30), at(10, 60));
    // A Hub drive that won over a source drive, the one that runs on from it,
    // and a later one.
    for (id, start, position) in
        [(HUB + 60, at(11, 0), HUB + 53), (HUB + 61, at(11, 70), HUB + 54), (HUB + 62, at(12, 0), HUB + 55)]
    {
        drive(&fixture, id, start, start + 60_000);
        fixture.position(car, position, Some(id), start);
    }
    lost(&fixture, 98, HUB + 60);
    fixture
}

#[test]
fn history_export_writes_stored_routes_and_names_every_track_it_does_not_hold() {
    let fixture = tracks();
    let (result, terminal) = fixture.export();
    let error = result.expect_err("tracks not held");
    assert!(error.contains("tracks of 5 drives") && error.contains("summary.txt"), "{error}");

    assert_eq!(points(&fixture, 20), [200, 201]);
    assert_eq!(points(&fixture, 22), [220, HUB + 50, 221]);
    assert_eq!(points(&fixture, 30), [300, HUB + 52]);
    assert_eq!(trackpoints(&fixture, 20), 2);
    assert_eq!(trackpoints(&fixture, 22), 3);
    assert_eq!(trackpoints(&fixture, 21), 0);
    for (id, track) in [
        (20, "complete"), (21, "not held"), (22, "complete"), (23, "partly held"),
        (24, "partly held"), (25, "partly held"), (30, "complete"), (HUB + 60, "partly held"),
        (HUB + 61, "complete"), (HUB + 62, "complete"), (5, "complete"),
    ] {
        assert_eq!(track_of(&fixture, id), track, "drive {id}");
    }

    let summary = fixture.read("summary.txt");
    assert!(summary.lines().any(|line| line == "drive 21: none of its track is held"), "{summary}");
    for id in [23, 24, 25, HUB + 60] {
        let line = format!("drive {id}: its track is held only in part, or may be");
        assert!(summary.lines().any(|found| found == line), "missing: {line}\n{summary}");
    }
    let manifest: Value = serde_json::from_str(&fixture.read("manifest.json")).expect("manifest");
    assert_eq!(manifest["drivesWithoutWholeTrack"], 5);
    let terminal: Value = serde_json::from_str(&terminal).expect("one JSON line");
    assert_eq!(terminal["drivesWithoutWholeTrack"], 5);
    assert_eq!(terminal["status"], "exported_with_incomplete_tracks");
}

#[test]
fn export_gpx_uses_stored_routes_and_fails_for_a_track_it_does_not_hold() {
    let fixture = tracks();
    let gpx = |id| {
        let mut output = Vec::new();
        let result = export_drive_gpx(&fixture.store, fixture.car, id, &mut output)
            .map_err(|error| error.to_string());
        (result, String::from_utf8(output).expect("GPX"))
    };
    for (id, count) in [(20, 2), (22, 3), (30, 2)] {
        let (result, output) = gpx(id);
        result.expect("whole track");
        assert_eq!(output.matches("<trkpt ").count(), count, "drive {id}");
    }
    let (result, output) = gpx(21);
    assert!(result.expect_err("not held").contains("no positions"));
    assert_eq!(output, "");
    let (result, output) = gpx(23);
    assert!(result.expect_err("partly held").contains("part"));
    assert_eq!(output.matches("<trkpt ").count(), 1);
    assert!(output.ends_with("</gpx>\n"));
}

/// A Hub without access to the location records drives without positions, and a
/// fetched route can be empty: in neither case is anything missing.
#[test]
fn history_export_calls_a_drive_that_never_had_positions_complete() {
    let fixture = fixture();
    drive(&fixture, HUB + 70, at(4, 0), at(4, 60));
    drive(&fixture, 26, at(5, 0), at(5, 60));
    imported(&fixture, 26);
    route(&fixture, 26, &[]);
    for id in [HUB + 70, 26] {
        let mut output = Vec::new();
        export_drive_gpx(&fixture.store, fixture.car, id, &mut output).expect("an empty track");
        let output = String::from_utf8(output).expect("GPX");
        assert!(!output.contains("<trkpt ") && output.ends_with("</gpx>\n"), "{output}");
    }
    fixture.export().0.expect("nothing is missing");
    for id in [HUB + 70, 26] {
        assert_eq!(track_of(&fixture, id), "complete", "drive {id}");
        assert_eq!(trackpoints(&fixture, id), 0);
    }
}

#[test]
fn history_export_does_not_hold_an_imported_drive_without_a_route() {
    let fixture = fixture();
    drive(&fixture, 21, at(5, 0), at(5, 60));
    imported(&fixture, 21);
    let error = fixture.export().0.expect_err("not held");
    assert!(error.contains("track of 1 drive"), "{error}");
    assert_eq!(track_of(&fixture, 21), "not held");
}

const IMPORT_LIMIT: &str = "Not in this folder, and not counted: imported positions of a drive that \
    never closed in the source, and imported parked positions that arrived since the last full import.";

#[test]
fn history_export_states_the_limit_of_imported_positions_only_for_imported_history() {
    let hub_only = fixture();
    hub_only.export().0.expect("export");
    assert!(!hub_only.read("summary.txt").contains("never closed"));
    let with_import = fixture();
    imported(&with_import, 5);
    route(&with_import, 5, &[]);
    with_import.export().0.expect("the limit does not change the status");
    let summary = with_import.read("summary.txt");
    assert!(summary.lines().any(|line| line == IMPORT_LIMIT), "{summary}");
}
