// SPDX-License-Identifier: AGPL-3.0-only

//! The query plans of the export: a lookup for one drive or charge must not
//! walk every row of the car.

use rusqlite::{Connection, params};

use super::{charges_sql, drives_sql, track::DRIVE_POSITIONS_SQL};
use crate::db::HubStore;

fn plan(connection: &Connection, sql: &str, parameters: impl rusqlite::Params) -> String {
    let mut statement = connection.prepare(&format!("EXPLAIN QUERY PLAN {sql}")).expect("plan");
    let steps = statement
        .query_map(parameters, |row| row.get::<_, String>(3))
        .expect("plan rows")
        .collect::<Result<Vec<_>, _>>()
        .expect("plan text");
    steps.join("\n")
}

#[test]
fn history_export_finds_the_rows_of_one_session_through_its_index() {
    let directory = crate::private_tempdir().expect("temporary folder");
    let store = HubStore::initialize(directory.path()).expect("store");
    let connection = store.open().expect("connection");
    let drives = plan(&connection, &drives_sql("NULL"), params!["car", 0, 1]);
    assert!(
        drives.contains("materialised_positions_drive (vehicle_id=? AND drive_id=?"),
        "{drives}"
    );
    let charges = plan(&connection, &charges_sql("NULL", "NULL"), params!["car", 0, 1]);
    assert!(
        charges.contains("h USING INDEX materialised_charge_samples_charge (vehicle_id=? AND charge_id=?")
            || charges.contains("h USING COVERING INDEX materialised_charge_samples_charge (vehicle_id=? AND charge_id=?"),
        "{charges}"
    );
    let track = plan(&connection, DRIVE_POSITIONS_SQL, params!["car", 1]);
    assert!(
        track.contains("materialised_positions_drive (vehicle_id=? AND drive_id=?"),
        "{track}"
    );
}
