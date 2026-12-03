// SPDX-License-Identifier: AGPL-3.0-only

//! FIX-UPGRADE-RO: the start-up checks that run before the migrations admit a
//! set-up Hub at any supported older schema.

use super::*;
use crate::storage::setup_marker::{self, SetupMarkerError};

fn head_store() -> (tempfile::TempDir, Uuid) {
    let directory = crate::private_tempdir().unwrap();
    let store = HubStore::initialize(directory.path()).unwrap();
    let id = store.installation_id().unwrap();
    drop(store);
    (directory, id)
}

fn catalogue_connection(directory: &tempfile::TempDir) -> Connection {
    let connection = Connection::open(directory.path().join("hub.sqlite")).unwrap();
    connection.execute_batch("PRAGMA foreign_keys = OFF;").unwrap();
    connection
}

/// A head catalogue stamped as the older `version`, as the existing rung tests
/// make one: v79 lacks the two import seam tables, every version below v83
/// lacks the drive repair tables, and every version below v84 lacks the
/// charge row's continuation column. The owner price marker starts at v85.
fn rewind_head_catalogue(directory: &tempfile::TempDir, version: i32) {
    let connection = catalogue_connection(directory);
    connection
        .execute_batch("ALTER TABLE materialised_charges DROP COLUMN owner_cost_set;")
        .unwrap();
    if version < CHARGE_CONTINUITY_SCHEMA_VERSION {
        connection
            .execute_batch("ALTER TABLE materialised_charges DROP COLUMN continues_plug_in;")
            .unwrap();
    }
    if version < 83 {
        for table in DRIVE_REPAIR_TABLES {
            connection.execute_batch(&format!("DROP TABLE {table};")).unwrap();
        }
    }
    if version < 80 {
        connection
            .execute_batch("DROP TABLE import_seam_links; DROP TABLE collection_coverage;")
            .unwrap();
    }
    connection.pragma_update(None, "user_version", version).unwrap();
}

fn stored_version(directory: &tempfile::TempDir) -> i32 {
    schema_version(&catalogue_connection(directory)).unwrap()
}

/// The marker check passes the older catalogue untouched, then the start's own
/// open brings it to the head with its installation id unchanged.
fn assert_start_reaches_head(directory: &tempfile::TempDir, id: Uuid, from: i32) {
    setup_marker::record(directory.path(), id).expect("marker");
    assert_eq!(setup_marker::check_catalogue(directory.path()), Ok(()), "from v{from}");
    assert_eq!(stored_version(directory), from, "the check changes nothing, from v{from}");
    let store = HubStore::initialize(directory.path()).unwrap_or_else(|error| panic!("start from v{from}: {error:?}"));
    assert_eq!(store.installation_id().unwrap(), id, "from v{from}");
    drop(store);
    assert_eq!(stored_version(directory), SCHEMA_VERSION, "from v{from}");
    assert_eq!(setup_marker::check_catalogue(directory.path()), Ok(()), "at the head");
}

#[test]
fn fresh_install_journey_marker_check_admits_every_older_rung_and_the_start_migrates() {
    for version in [79, 80, 81, 82, 83, 84] {
        let (directory, id) = head_store();
        rewind_head_catalogue(&directory, version);
        assert_start_reaches_head(&directory, id, version);
    }
}

#[test]
fn fresh_install_journey_marker_check_admits_the_floor_store_and_the_start_migrates() {
    let directory = g2_4_m1::copied_store(include_bytes!("../../../../fixtures/g2-4/m1/store-f.sqlite.zst"));
    let connection = catalogue_connection(&directory);
    assert_eq!(schema_version(&connection).unwrap(), MIN_STORE_VERSION);
    assert!(g2_4_m1::catalogue_floor_witnesses(&connection) > 0);
    let id = HubStore::open_migration_candidate_read_only(directory.path())
        .and_then(|store| store.installation_id())
        .expect("the floor store's installation id");
    drop(connection);
    assert_start_reaches_head(&directory, id, MIN_STORE_VERSION);
}

#[test]
fn fresh_install_journey_marker_check_without_a_marker_leaves_an_older_unconfigured_catalogue_to_the_start() {
    let (directory, _) = head_store();
    rewind_head_catalogue(&directory, 82);
    assert_eq!(setup_marker::check_catalogue(directory.path()), Ok(()));
    assert_eq!(setup_marker::read(directory.path()), Ok(None), "no marker is written");
    assert_eq!(stored_version(&directory), 82);
}

#[test]
fn fresh_install_journey_marker_check_still_refuses_what_it_refused_on_an_older_schema() {
    // A wrong installation id.
    let (directory, _) = head_store();
    rewind_head_catalogue(&directory, 82);
    setup_marker::record(directory.path(), Uuid::new_v4()).expect("another marker");
    assert_eq!(setup_marker::check_catalogue(directory.path()), Err(SetupMarkerError::CatalogueReplaced));

    // A newer schema, and a foreign application id.
    let (directory, id) = head_store();
    setup_marker::record(directory.path(), id).expect("marker");
    let connection = catalogue_connection(&directory);
    connection.pragma_update(None, "user_version", SCHEMA_VERSION + 1).unwrap();
    assert_eq!(setup_marker::check_catalogue(directory.path()), Err(SetupMarkerError::CatalogueUnreadable));
    connection.pragma_update(None, "user_version", SCHEMA_VERSION).unwrap();
    connection.pragma_update(None, "application_id", 1).unwrap();
    assert_eq!(setup_marker::check_catalogue(directory.path()), Err(SetupMarkerError::CatalogueUnreadable));
    connection.pragma_update(None, "application_id", APPLICATION_ID).unwrap();
    // Below the floor.
    connection.pragma_update(None, "user_version", MIN_STORE_VERSION - 1).unwrap();
    assert_eq!(setup_marker::check_catalogue(directory.path()), Err(SetupMarkerError::CatalogueUnreadable));
    drop(connection);

    // An empty file, then a missing one.
    let (directory, id) = head_store();
    setup_marker::record(directory.path(), id).expect("marker");
    let path = directory.path().join("hub.sqlite");
    fs::OpenOptions::new().write(true).open(&path).unwrap().set_len(0).unwrap();
    assert_eq!(setup_marker::check_catalogue(directory.path()), Err(SetupMarkerError::CatalogueUnreadable));
    for name in ["hub.sqlite", "hub.sqlite-wal", "hub.sqlite-shm"] {
        let _ = fs::remove_file(directory.path().join(name));
    }
    assert_eq!(setup_marker::check_catalogue(directory.path()), Err(SetupMarkerError::CatalogueMissing));
    assert!(!path.exists(), "nothing created");
}

#[test]
fn store_opening_migration_candidate_open_admits_the_supported_range_and_keeps_the_live_set() {
    let (directory, id) = head_store();
    rewind_head_catalogue(&directory, 82);
    let candidate = HubStore::open_migration_candidate_read_only(directory.path()).expect("v82 candidate");
    assert_eq!(candidate.installation_id().unwrap(), id);
    drop(candidate);
    // The other read-only routes keep their explicit set.
    assert!(matches!(HubStore::open_read_only(directory.path()), Err(StoreError::UnsupportedSchema(82))));
    assert!(matches!(HubStore::open_existing(directory.path()), Err(StoreError::UnsupportedSchema(82))));
    assert_eq!(stored_version(&directory), 82, "nothing was changed");

    let connection = catalogue_connection(&directory);
    connection.pragma_update(None, "user_version", SCHEMA_VERSION + 1).unwrap();
    assert!(matches!(
        HubStore::open_migration_candidate_read_only(directory.path()),
        Err(StoreError::UnsupportedSchema(version)) if version == SCHEMA_VERSION + 1
    ));
    connection.pragma_update(None, "user_version", SCHEMA_VERSION).unwrap();
    connection.pragma_update(None, "application_id", 1).unwrap();
    assert!(matches!(
        HubStore::open_migration_candidate_read_only(directory.path()),
        Err(StoreError::InvalidApplicationId(1))
    ));
}

/// CC-2: a v83 store with charge rows. The live read-only set and a control
/// command's existing-store lane open it as they opened the v83 head (the
/// fill reads every row's flag as `NULL` and infers the continuation), and its
/// first writable open adds the flag column with every row intact.
#[test]
fn migration_a_v83_store_with_charge_rows_reaches_the_flag_rung_with_its_rows_intact() {
    let mut harness = CostHarness::new();
    harness.cc2_feed_case(cc2_c07());
    let CostHarness {
        _directory: directory,
        store,
        vehicle,
        ..
    } = harness;
    drop(store);
    rewind_head_catalogue(&directory, 83);
    let column_present = |directory: &tempfile::TempDir| -> bool {
        catalogue_connection(directory)
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM pragma_table_info('materialised_charges')
                                WHERE name = 'continues_plug_in')",
                [],
                |row| row.get(0),
            )
            .unwrap()
    };
    assert!(!column_present(&directory));

    let reader = HubStore::open_read_only(directory.path()).expect("v83 read-only");
    assert_eq!(reader.materialised_history(vehicle.vehicle_id).unwrap().charges.len(), 2);
    drop(reader);
    let control = HubStore::open_existing(directory.path()).expect("v83 control lane");
    control
        .upsert_geofences(
            vehicle.vehicle_id,
            &[crate::source_db_projection::SourceDbGeofence {
                id: 3,
                name: "F3".to_owned(),
                latitude: Some(10.0),
                longitude: Some(20.0),
                radius_m: Some(150.0),
                billing_type: Some(kwh()),
                cost_per_unit: Some(0.40),
                session_fee: Some(2.00),
            }],
        )
        .expect("fence");
    control
        .recalculate_missing_charge_costs(vehicle.vehicle_id, 3)
        .expect("v83 fill");
    let fees = control
        .materialised_history(vehicle.vehicle_id)
        .unwrap()
        .charges
        .iter()
        .map(|charge| charge.session_fee)
        .collect::<Vec<_>>();
    // No stored flag: the inference charges B as a new connection.
    assert_eq!(fees, vec![Some(2.00), Some(2.00)]);
    drop(control);
    assert_eq!(stored_version(&directory), 83, "the read-only and control lanes migrate nothing");

    let snapshot = |directory: &tempfile::TempDir| -> Vec<(String, i64, i64, String)> {
        let connection = catalogue_connection(directory);
        let mut statement = connection
            .prepare(
                "SELECT vehicle_id, charge_id, car_id, charge_json FROM materialised_charges
                 ORDER BY vehicle_id, charge_id",
            )
            .unwrap();
        statement
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
    };
    let before = snapshot(&directory);
    assert_eq!(before.len(), 2);
    let store = HubStore::initialize(directory.path()).expect("upgrade from v83");
    drop(store);
    assert_eq!(stored_version(&directory), SCHEMA_VERSION);
    assert!(column_present(&directory));
    assert_eq!(snapshot(&directory), before, "every row keeps its bytes");
    let flags: i64 = catalogue_connection(&directory)
        .query_row(
            "SELECT COUNT(*) FROM materialised_charges WHERE continues_plug_in IS NOT NULL",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(flags, 0, "an upgraded row reads NULL");
    let owner_prices: i64 = catalogue_connection(&directory)
        .query_row(
            "SELECT COUNT(*) FROM materialised_charges WHERE owner_cost_set = 1",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(owner_prices, 0, "legacy prices have no owner marker");
}
