// SPDX-License-Identifier: AGPL-3.0-only

// The routes an import without a source checkpoint keeps (#531). Synthetic
// rows only.

use super::*;

/// An import without a source checkpoint keeps the stored routes that equal
/// its own capture, a route stored beside the import seam included, and names
/// every other one (#531).
#[test]
fn a_stored_route_is_proved_only_by_the_positions_an_import_captured() {
    let (_temporary, store, vehicle) = route_store_with_drives(&[1, 2, 3, 4, 5, 6, 7, 8]);
    let row = |id: i64, drive: i64| route_position(id, drive, 1_000 * id);
    let edited = |id: i64, drive: i64| {
        let mut position = row(id, drive);
        position.latitude += 0.000_001;
        position
    };
    let routes = [
        (1, vec![row(12, 1), row(11, 1)]), // stored in another order
        (2, vec![row(21, 2), edited(22, 2)]),
        (3, vec![row(31, 3)]), // the source has one more
        (4, vec![row(41, 4), row(42, 4)]), // the source has one less
        (5, Vec::new()),
        (6, Vec::new()), // the source has positions now
        (7, vec![row(71, 7)]), // without the row in the Hub's coverage
        (8, vec![row(81, 8)]), // damaged below
    ];
    assert_eq!(route_put(&store, vehicle, &routes, true), 8);
    store.open().unwrap()
        .execute("UPDATE drive_route_positions SET position_count = 2 WHERE drive_id = 8", [])
        .unwrap();
    seam_window(&store, 1, 72_000, Some(73_000));
    // A window that is still open leaves the earlier one's coverage standing.
    seam_window(&store, 2, 95_000, None);

    let gate = store.try_acquire_publication_gate().unwrap();
    let mut check = store.stored_route_check(&gate, vehicle).unwrap().expect("the vehicle has routes");
    for (id, drive) in [
        (11, 1), (12, 1), (21, 2), (22, 2), (31, 3), (32, 3), (41, 4), (61, 6), (71, 7), (72, 7), (81, 8),
        (91, 9), // a drive without a stored route
    ] {
        check.observe(&row(id, drive)).unwrap();
    }
    assert_eq!(check.unproved(&store).unwrap(), [2, 3, 4, 6, 8]);
    assert!(store.stored_route_check(&gate, Uuid::from_u128(9)).unwrap().is_none());
}

/// The routes an import could not prove go in the transaction that makes it
/// the vehicle's revision. One without a capture proves none.
#[test]
fn the_import_commit_drops_the_routes_it_could_not_prove() {
    let (_temporary, store, vehicle) = route_store_with_drives(&[1, 2]);
    let routes = [(1, vec![route_position(1, 1, 1_000)]), (2, vec![route_position(2, 2, 2_000)])];
    let stored = |connection: &Connection| {
        connection
            .prepare("SELECT drive_id FROM drive_route_positions ORDER BY drive_id")
            .unwrap()
            .query_map([], |row| row.get::<_, i64>(0))
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap()
    };
    route_put(&store, vehicle, &routes, true);
    let connection = store.open().unwrap();
    let run = Uuid::from_u128(0x531);
    let marker = |value: &str| put_metadata_in(&connection, &uncaptured_import_key(run), value).unwrap();
    // Nothing changed: the history the routes belong to stands.
    marker(&vehicle.to_string());
    commit_import_publication_revision_in(&connection, run, false).unwrap();
    assert_eq!(stored(&connection), [1, 2]);
    marker(&vehicle.to_string());
    commit_import_publication_revision_in(&connection, run, true).unwrap();
    assert!(stored(&connection).is_empty());
}

/// A dropped route is pending, never an empty page, on a store that recorded
/// no checkpoint either. No refresh takes the record left for a basis.
#[test]
fn a_dropped_route_is_pending_without_a_checkpoint_record() {
    let (_temporary, store, vehicle) = route_store_with_drives(&[1, 2]);
    let routes = [(1, vec![route_position(1, 1, 1_000)]), (2, vec![route_position(2, 2, 2_000)])];
    route_put(&store, vehicle, &routes, true);
    let connection = store.open().unwrap();
    let recorded = || metadata_value_in(&connection, &history_position_checkpoint_key(vehicle)).unwrap();
    drop_unproved_routes_in(&connection, vehicle, Some(&[])).unwrap();
    assert_eq!(recorded(), None, "nothing dropped, nothing recorded");
    drop_unproved_routes_in(&connection, vehicle, Some(&[1])).unwrap();
    let page = |drive| store.public_drive_positions_page(vehicle, drive, 0, i64::MAX, None, 10);
    assert!(matches!(page(1), Err(StoreError::DriveRoutePending)));
    assert_eq!(page(2).unwrap().len(), 1);
    assert!(store.history_refresh_checkpoint(vehicle).unwrap().is_none());
    // A record that is there stays.
    put_metadata_in(&connection, &history_position_checkpoint_key(vehicle), "kept").unwrap();
    drop_unproved_routes_in(&connection, vehicle, None).unwrap();
    assert!(matches!(page(2), Err(StoreError::DriveRoutePending)));
    assert_eq!(recorded().as_deref(), Some("kept"));
}
