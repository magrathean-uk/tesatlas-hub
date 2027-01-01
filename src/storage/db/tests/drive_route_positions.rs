// SPDX-License-Identifier: AGPL-3.0-only

// Drive routes: the side table that serves a closed source drive's positions
// (H2). Synthetic rows only; the PostgreSQL-backed refresh tests are in
// `importer/refresh_route_tests.rs`.

fn route_position(id: i64, drive: i64, date_ms: i64) -> crate::hub_pack::ProjectionPosition {
    serde_json::from_str(&public_history_position_json(id, drive, date_ms)).expect("position")
}

fn route_store_with_drives(drives: &[i64]) -> (tempfile::TempDir, HubStore, Uuid) {
    let (temporary, store, vehicle_id) = public_history_store();
    let connection = store.open().unwrap();
    for drive in drives {
        connection
            .execute(
                "INSERT INTO materialised_drives(vehicle_id, drive_id, car_id, drive_json) VALUES (?1, ?2, 1, ?3)",
                params![vehicle_id.to_string(), drive, public_history_drive_json(*drive, 1_000, Some(9_000))],
            )
            .unwrap();
    }
    (temporary, store, vehicle_id)
}

fn route_put(store: &HubStore, vehicle: Uuid, routes: &[DriveRoute], replace: bool) -> u64 {
    let mut connection = store.open().unwrap();
    let transaction = connection.transaction().unwrap();
    let written = put_drive_routes_in(&transaction, &vehicle.to_string(), routes, replace).unwrap();
    transaction.commit().unwrap();
    written
}

/// A route pages exactly as the same positions held as collected rows do:
/// order, windows, keyset, limits and the errors of a bad query.
#[test]
fn a_stored_route_pages_like_collected_positions() {
    let (_temporary, store, vehicle) = route_store_with_drives(&[7, 8]);
    // 5,000 positions; dates repeat (ties by id) and run out of ID order.
    let dates: Vec<i64> = (0..5_000_i64).map(|n| 10_000 + (n * 7919) % 1_700 * 10).collect();
    let route: Vec<_> = dates.iter().enumerate().map(|(n, date)| route_position(100 + n as i64, 7, *date)).collect();
    assert_eq!(route_put(&store, vehicle, &[(7, route.clone())], true), 1);
    // The same positions as the collector would hold them, under drive 8.
    let connection = store.open().unwrap();
    for (n, date) in dates.iter().enumerate() {
        connection
            .execute(
                "INSERT INTO materialised_positions(vehicle_id, position_id, drive_id, car_id, position_json)
                 VALUES (?1, ?2, 8, 1, ?3)",
                params![vehicle.to_string(), 100 + n as i64, public_history_position_json(100 + n as i64, 8, *date)],
            )
            .unwrap();
    }
    drop(connection);
    let key = |rows: Vec<PublicPositionRow>| rows.into_iter().map(|row| (row.position.id, row.position.date_ms)).collect::<Vec<_>>();
    let windows: [(i64, i64, Option<(i64, i64)>, u32); 7] = [
        (0, i64::MAX, None, 2_049),
        (0, i64::MAX, None, 1),
        (0, i64::MAX, Some((12_000, 1_234)), 500),
        (11_000, 20_000, None, 2_049),
        (11_000, 20_000, Some((15_000, 3_000)), 2_049),
        (26_999, 27_000, None, 10),
        (0, 10_000, None, 10),
    ];
    for (from, to, after, limit) in windows {
        let served = key(store.public_drive_positions_page(vehicle, 7, from, to, after, limit).unwrap());
        let collected = key(store.public_drive_positions_page(vehicle, 8, from, to, after, limit).unwrap());
        assert_eq!(served, collected, "window {from}..{to} after {after:?} limit {limit}");
    }
    // A full walk by keyset visits every position once, in order.
    let mut seen = Vec::new();
    let mut after = None;
    loop {
        let page = store.public_drive_positions_page(vehicle, 7, 0, i64::MAX, after, 2_049).unwrap();
        let Some(last) = page.last() else { break };
        after = Some((last.position.date_ms, last.position.id));
        seen.extend(page.into_iter().map(|row| row.position.id));
    }
    assert_eq!(seen.len(), 5_000);
    assert_eq!(seen.iter().collect::<std::collections::BTreeSet<_>>().len(), 5_000);
    // The same bad queries fail the same way on both sources.
    let invalid = |drive: i64, from: i64, to: i64, cursor: Option<(i64, i64)>, limit: u32| {
        match store.public_drive_positions_page(vehicle, drive, from, to, cursor, limit) {
            Err(StoreError::InvalidPublicPageQuery(reason)) => reason,
            other => panic!("expected an invalid query, got {other:?}"),
        }
    };
    for drive in [7, 8] {
        assert_eq!(invalid(drive, -1, 10, None, 1), "time range");
        assert_eq!(invalid(drive, 5, 5, None, 1), "time range");
        assert_eq!(invalid(drive, 0, 10, None, 0), "limit");
        assert_eq!(invalid(drive, 0, 10, None, 2_050), "limit");
        assert_eq!(invalid(drive, 5, 10, Some((4, 1)), 1), "cursor");
        assert_eq!(invalid(drive, 0, 10, Some((5, 0)), 1), "cursor");
    }
    assert!(matches!(store.public_drive_positions_page(vehicle, 0, 0, 10, None, 1), Err(StoreError::InvalidDriveId)));
    assert!(matches!(store.public_drive_positions_page(Uuid::nil(), 7, 0, 10, None, 1), Err(StoreError::NilVehicleId)));
}

#[test]
fn a_route_is_stored_replaced_and_dropped_with_its_drive() {
    let (_temporary, store, vehicle) = route_store_with_drives(&[7]);
    let route = |lat: f64| {
        (1..=3).map(|n| { let mut p = route_position(n, 7, 1_000 + n * 10); p.latitude = lat; p }).collect::<Vec<_>>()
    };
    let latitude = |store: &HubStore| store.public_drive_positions_page(vehicle, 7, 0, i64::MAX, None, 10).unwrap()[0].position.latitude;
    assert_eq!(route_put(&store, vehicle, &[(7, route(1.0))], true), 1);
    assert_eq!(store.drive_route_totals(vehicle).unwrap(), (1, 3));
    // An identical route is not rewritten; a changed one is.
    assert_eq!(route_put(&store, vehicle, &[(7, route(1.0))], true), 0);
    assert_eq!(route_put(&store, vehicle, &[(7, route(2.0))], true), 1);
    assert_eq!(latitude(&store), 2.0);
    // The backfill never replaces a route that is already there.
    assert_eq!(route_put(&store, vehicle, &[(7, route(3.0))], false), 0);
    assert_eq!(latitude(&store), 2.0);
    // A route needs a drive row: none is stored for an unknown drive.
    assert_eq!(route_put(&store, vehicle, &[(99, vec![route_position(50, 99, 1_000)])], true), 0);
    // A drive without positions has an empty route, which counts as stored.
    let (_t2, other, other_vehicle) = route_store_with_drives(&[3]);
    assert_eq!(route_put(&other, other_vehicle, &[(3, Vec::new())], true), 1);
    assert!(other.public_drive_positions_page(other_vehicle, 3, 0, i64::MAX, None, 10).unwrap().is_empty());
    // Dropped by id, and with the drive.
    let removed = {
        let mut connection = store.open().unwrap();
        let transaction = connection.transaction().unwrap();
        let removed = delete_drive_routes_in(&transaction, &vehicle.to_string(), &[7]).unwrap();
        transaction.commit().unwrap();
        removed
    };
    assert_eq!(removed, 1);
    assert_eq!(route_put(&store, vehicle, &[(7, route(1.0))], true), 1);
    store.open().unwrap()
        .execute("DELETE FROM materialised_drives WHERE vehicle_id = ?1 AND drive_id = 7", params![vehicle.to_string()])
        .unwrap();
    assert_eq!(store.drive_route_totals(vehicle).unwrap(), (0, 0), "the drive-delete trigger removes the route");
}

#[test]
fn a_route_must_belong_to_its_drive_and_to_the_source() {
    let (_temporary, store, vehicle) = route_store_with_drives(&[7]);
    let mut connection = store.open().unwrap();
    let transaction = connection.transaction().unwrap();
    let key = vehicle.to_string();
    // A position of another drive, and one in the Hub's ID range, are refused.
    assert!(put_drive_routes_in(&transaction, &key, &[(7, vec![route_position(1, 8, 1_000)])], true).is_err());
    let hub_position = route_position(crate::db::hub_ids::HUB_ID_BASE + 1, 7, 1_000);
    assert!(put_drive_routes_in(&transaction, &key, &[(7, vec![hub_position])], true).is_err());
    assert!(put_drive_routes_in(&transaction, &key, &[(crate::db::hub_ids::HUB_ID_BASE + 5, Vec::new())], true).is_err());
}

#[test]
fn a_damaged_route_is_an_error_never_a_wrong_page() {
    let (_temporary, store, vehicle) = route_store_with_drives(&[7]);
    route_put(&store, vehicle, &[(7, (1..=3).map(|n| route_position(n, 7, 1_000 + n)).collect())], true);
    let page = |store: &HubStore| store.public_drive_positions_page(vehicle, 7, 0, i64::MAX, None, 10).map(|rows| rows.len());
    assert_eq!(page(&store).unwrap(), 3);
    let connection = store.open().unwrap();
    // The recorded count no longer matches what the blob holds.
    connection.execute("UPDATE drive_route_positions SET position_count = 4", []).unwrap();
    assert!(matches!(page(&store), Err(StoreError::InvalidPublicProjectionIdentity(_))));
    // Bytes that are not a zstd frame, and a size over the limit.
    connection.execute("UPDATE drive_route_positions SET position_count = 3, positions = x'0102030405'", []).unwrap();
    assert!(matches!(page(&store), Err(StoreError::InvalidPublicProjectionIdentity(_))));
    connection.execute("UPDATE drive_route_positions SET json_bytes = 1073741824", []).unwrap();
    assert!(matches!(page(&store), Err(StoreError::InvalidPublicProjectionIdentity(_))));
}

#[test]
fn drives_missing_a_route_are_listed_newest_first() {
    let (_temporary, store, vehicle) = route_store_with_drives(&[1, 2, 3, 4, 5]);
    // Drive 4 has a route; drive 2 is one the Hub collected itself (positions
    // in the collector's table); drive 6 is open and not a closed session.
    route_put(&store, vehicle, &[(4, vec![route_position(40, 4, 1_000)])], true);
    store.open().unwrap()
        .execute(
            "INSERT INTO materialised_positions(vehicle_id, position_id, drive_id, car_id, position_json)
             VALUES (?1, 20, 2, 1, ?2)",
            params![vehicle.to_string(), public_history_position_json(20, 2, 1_000)],
        )
        .unwrap();
    store.open().unwrap()
        .execute(
            "INSERT INTO materialised_drives(vehicle_id, drive_id, car_id, drive_json) VALUES (?1, 6, 1, ?2)",
            params![vehicle.to_string(), public_history_drive_json(6, 1_000, None)],
        )
        .unwrap();
    assert_eq!(store.drive_ids_missing_route(vehicle, 10).unwrap(), [5, 3, 1]);
    assert_eq!(store.drive_ids_missing_route(vehicle, 2).unwrap(), [5, 3]);
    assert!(matches!(store.drive_ids_missing_route(Uuid::nil(), 2), Err(StoreError::NilVehicleId)));
}

/// A drive over the backfill's limit gives way to every other drive, however
/// many there are, and stays pending. Only then is the one that has waited
/// longest offered again, and only when asked for.
#[test]
fn an_oversized_route_gives_way_to_the_others_and_comes_round_again() {
    let (temporary, store, vehicle) = route_store_with_drives(&[1, 2, 3, 4, 5]);
    let next = |store: &HubStore, limit, recheck| store.next_drive_routes_to_read(vehicle, limit, recheck).unwrap();
    assert_eq!(next(&store, 2, true), [5, 4]);
    store.clone().defer_oversized_route(vehicle, 5).unwrap();
    store.defer_oversized_route(vehicle, 3).unwrap();
    assert_eq!(next(&store, 2, true), [4, 2], "the limit counts the drives that are offered");
    assert_eq!(store.drive_ids_missing_route(vehicle, 10).unwrap(), [5, 4, 3, 2, 1], "none is forgotten");
    assert!(store.drive_route_backfill_pending(vehicle).unwrap());

    let route = |id| (id, vec![route_position(id * 10, id, 1_000)]);
    route_put(&store, vehicle, &[route(4), route(2), route(1)], true);
    assert!(next(&store, 10, false).is_empty());
    assert_eq!(next(&store, 10, true), [5], "one alone");
    store.defer_oversized_route(vehicle, 5).unwrap();
    assert_eq!(next(&store, 10, true), [3], "each has its turn");
    // Another path stored it meanwhile.
    route_put(&store, vehicle, &[route(3)], true);
    assert_eq!(next(&store, 10, true), [5]);
    // A new drive goes first again.
    store.open().unwrap()
        .execute(
            "INSERT INTO materialised_drives(vehicle_id, drive_id, car_id, drive_json) VALUES (?1, 6, 1, ?2)",
            params![vehicle.to_string(), public_history_drive_json(6, 1_000, Some(9_000))],
        )
        .unwrap();
    assert_eq!(next(&store, 10, true), [6]);

    drop(store);
    let reopened = HubStore::initialize(temporary.path()).expect("reopened store");
    assert_eq!(next(&reopened, 10, true), [6], "a restart keeps them last");
    route_put(&reopened, vehicle, &[route(6)], true);
    assert_eq!(next(&reopened, 10, true), [5]);
}

/// A drive whose corrected route was stored is not oversized any more: if a
/// rebuild then discards that route, the drive is read in its ordinary place.
#[test]
fn a_drive_whose_route_was_stored_is_no_longer_left_for_last() {
    let (_temporary, store, vehicle) = route_store_with_drives(&[1, 2, 3, 4]);
    let next = || store.next_drive_routes_to_read(vehicle, 10, true).unwrap();
    store.defer_oversized_route(vehicle, 4).unwrap();
    store.defer_oversized_route(vehicle, 3).unwrap();
    assert_eq!(next(), [2, 1]);
    let gate = store.try_acquire_publication_gate().unwrap();
    assert_eq!(store.commit_drive_routes(&gate, vehicle, &[(4, vec![route_position(40, 4, 1_000)])]).unwrap(), 1);
    assert_eq!(next(), [2, 1], "the other one still waits");
    assert_eq!(store.discard_drive_routes(&gate, vehicle, &[4]).unwrap(), 1);
    assert_eq!(next(), [4, 2, 1]);
    // The source changed one that had no route: it may fit now.
    assert_eq!(store.discard_drive_routes(&gate, vehicle, &[3]).unwrap(), 0);
    assert_eq!(next(), [4, 3, 2, 1]);
}

/// A route that the source reader accepts but whose JSON is over the limit of
/// the table does not fail the pass again and again: it is left for last, and
/// the others are stored.
#[test]
fn a_route_over_the_json_limit_holds_up_no_other() {
    let (_temporary, store, vehicle) = route_store_with_drives(&[1, 2]);
    TEST_DRIVE_ROUTE_MAX_JSON_BYTES.set(4_096);
    let long = (0..40).map(|n| route_position(100 + n, 2, 1_000 + n)).collect::<Vec<_>>();
    let gate = store.try_acquire_publication_gate().unwrap();
    let routes = [(1, vec![route_position(10, 1, 1_000)]), (2, long)];
    assert_eq!(store.commit_drive_routes(&gate, vehicle, &routes).unwrap(), 1);
    assert_eq!(store.drive_ids_missing_route(vehicle, 10).unwrap(), [2]);
    assert!(store.next_drive_routes_to_read(vehicle, 10, false).unwrap().is_empty());
    // With room for it, its next turn stores it whole.
    TEST_DRIVE_ROUTE_MAX_JSON_BYTES.set(DRIVE_ROUTE_MAX_JSON_BYTES);
    assert_eq!(store.next_drive_routes_to_read(vehicle, 10, true).unwrap(), [2]);
    assert_eq!(store.commit_drive_routes(&gate, vehicle, &routes[1..]).unwrap(), 1);
    assert!(store.drive_ids_missing_route(vehicle, 10).unwrap().is_empty());
    assert_eq!(DRIVE_ROUTE_MAX_JSON_BYTES, 268_435_456);
}

/// Reading one long drive page by page decodes its stored route once, and a
/// route that is replaced during the walk is read afresh.
#[test]
fn a_walk_over_the_pages_of_a_drive_decodes_its_route_once() {
    let (_temporary, store, vehicle) = route_store_with_drives(&[7]);
    let route = |lat: f64| {
        (0..5_000_i64)
            .map(|n| { let mut p = route_position(100 + n, 7, 10_000 + n); p.latitude = lat; p })
            .collect::<Vec<_>>()
    };
    route_put(&store, vehicle, &[(7, route(1.0))], true);
    let page = |after| store.public_drive_positions_page(vehicle, 7, 0, i64::MAX, after, 500).unwrap();
    DRIVE_ROUTE_DECODES.with(|decodes| decodes.set(0));
    let (mut after, mut pages, mut seen) = (None, 0, 0);
    loop {
        let rows = page(after);
        let Some(last) = rows.last() else { break };
        after = Some((last.position.date_ms, last.position.id));
        seen += rows.len();
        pages += 1;
    }
    assert_eq!((pages, seen), (10, 5_000));
    // One for the walk and one for the empty page after its end. Another
    // test's walk in this process may push the entry out once or twice.
    let decodes = DRIVE_ROUTE_DECODES.with(std::cell::Cell::get);
    assert!(decodes <= 4, "{decodes} decodes for {pages} pages");

    let first = page(None);
    route_put(&store, vehicle, &[(7, route(2.0))], true);
    let next = page(first.last().map(|row| (row.position.date_ms, row.position.id)));
    assert_eq!(next[0].position.latitude, 2.0, "a changed row never answers from the earlier one");
}

#[test]
fn decoded_routes_are_bounded_and_bound_to_their_row() {
    let row = |drive_id: i64, blob: u8| StoredRoute {
        vehicle_id: Uuid::from_u128(1), drive_id, count: 1, json_bytes: 1, blob: vec![blob],
    };
    let decoded = |drive_id: i64, blob: u8, positions: usize| DecodedRoute {
        route: row(drive_id, blob),
        positions: vec![route_position(1, drive_id, 1_000); positions],
    };
    let mut routes = DecodedRoutes::default();
    routes.keep(decoded(1, 1, 1));
    assert!(routes.take(&row(1, 2)).is_none(), "the stored row changed");
    assert!(routes.take(&row(1, 1)).is_some());
    assert!(routes.take(&row(1, 1)).is_none(), "an entry has one reader");
    for drive in 1..=6 {
        routes.keep(decoded(drive, 1, 1));
    }
    assert!(routes.take(&row(2, 1)).is_none() && routes.take(&row(3, 1)).is_some());
    routes.keep(decoded(7, 1, DECODED_ROUTE_POSITIONS + 1));
    assert!(routes.take(&row(7, 1)).is_none(), "a longer route is not kept");
    routes.keep(decoded(8, 1, DECODED_ROUTE_POSITIONS));
    assert!(routes.take(&row(6, 1)).is_none(), "the positions kept are bounded in all");
    assert!(routes.take(&row(8, 1)).is_some());
}

/// Once the Hub has recorded in a window, the drives an import owns still get
/// their routes: without the positions inside the window, as the packs hold
/// them. A drive that stands for the Hub's own is one of them. A drive without
/// a route never answers with an empty page: its positions exist.
#[test]
fn a_backfill_brings_routes_beside_the_seam() {
    use crate::db::hub_ids::HUB_ID_BASE;

    let (_root, store, vehicle, binding, car) = seam_store();
    let vehicle_id = vehicle.vehicle_id;
    let key = vehicle_id.to_string();
    for (id, start, end) in [
        (1000, 100_000, 300_000),
        (1001, 1_900_000, 2_200_000),
        (1002, 1_100_000, 1_300_000),
        (1003, 400_000, 500_000),
        (1004, 600_000, 700_000),
        (1005, 800_000, 900_000),
        (HUB_ID_BASE, 1_100_000, 1_300_000),
    ] {
        seam_hub_drive(&store, &vehicle, &seam_drive(id, car.id, start, end));
    }
    let connection = store.open().unwrap();
    let view = serde_json::json!({
        "binding": binding, "checkpoint": { "version": 1, "ranges": [] }, "superseded": true,
        "drives": [1000, 1001, 1002, 1004, 1005], "charges": [],
    });
    put_metadata_in(&connection, &history_refresh_view_key(&key), &view.to_string()).unwrap();
    put_metadata_in(&connection, &history_position_checkpoint_key(vehicle_id), "{}").unwrap();
    seam_window(&store, 1, 1_000_000, Some(2_000_000));
    // 1004 stands for a Hub drive; 1002 lost to one that then lost to 1005.
    for (loser, winner) in [(HUB_ID_BASE + 1, 1004), (1002, HUB_ID_BASE), (HUB_ID_BASE, 1005)] {
        connection
            .execute(
                "INSERT INTO import_seam_links(vehicle_id, entity, loser_id, winner_id, decided_seq)
                 VALUES (?1, 'drive', ?2, ?3, 1)",
                params![key, loser, winner],
            )
            .unwrap();
    }
    let page = |drive| {
        store
            .public_drive_positions_page(vehicle_id, drive, 0, i64::MAX, None, 10)
            .map(|rows| rows.into_iter().map(|row| row.position.id).collect::<Vec<_>>())
    };

    let counts = |store: &HubStore| store.imported_drive_routes(vehicle_id).unwrap();
    let expected = |waiting, too_large, merged, held_by| ImportedDriveRoutes { waiting, too_large, merged, held_by };
    // 1003 is a drive no import names.
    assert_eq!(counts(&store), expected(3, 0, 2, None));
    assert!(store.can_backfill_drive_routes(vehicle_id).unwrap());
    assert!(store.drive_route_backfill_pending(vehicle_id).unwrap());
    assert_eq!(store.drive_ids_missing_route(vehicle_id, 10).unwrap(), [1004, 1001, 1000]);
    assert_eq!(store.drive_ids_missing_route(vehicle_id, 1).unwrap(), [1004]);
    for (drive, wait) in [
        (1000, DriveRouteWait::Source),
        (1002, DriveRouteWait::Merged),
        (1003, DriveRouteWait::Source),
        (1004, DriveRouteWait::Source),
        (1005, DriveRouteWait::Merged),
    ] {
        assert!(matches!(page(drive), Err(StoreError::DriveRoutePending)), "drive {drive}");
        assert_eq!(store.drive_route_wait(vehicle_id, drive).unwrap(), wait, "drive {drive}");
    }

    let gate = store.try_acquire_publication_gate().unwrap();
    let routes = [
        (1000, vec![route_position(1, 1000, 100_000), route_position(2, 1000, 200_000)]),
        (1001, vec![
            route_position(3, 1001, 1_900_000),
            route_position(4, 1001, 2_000_000),
            route_position(5, 1001, 2_100_000),
        ]),
        (1002, vec![route_position(6, 1002, 1_200_000)]),
        (1003, vec![route_position(7, 1003, 450_000)]),
        (1004, vec![route_position(8, 1004, 650_000)]),
        (1005, vec![route_position(9, 1005, 850_000)]),
    ];
    // The limit holds for what is stored: 1001 is over it only with the
    // position inside the Hub's window.
    let json = |positions: &[crate::hub_pack::ProjectionPosition]| serde_json::to_vec(positions).unwrap().len() as i64;
    TEST_DRIVE_ROUTE_MAX_JSON_BYTES.set(json(&routes[1].1[1..]).max(json(&routes[0].1)));
    assert!(!drive_route_fits(&routes[1]));
    assert_eq!(store.commit_drive_routes(&gate, vehicle_id, &routes).unwrap(), 3);
    assert_eq!(page(1000).unwrap(), [1, 2]);
    assert_eq!(page(1001).unwrap(), [4, 5], "the Hub's rows stand inside its window");
    assert_eq!(page(1004).unwrap(), [8]);
    for drive in [1002, 1003, 1005] {
        assert!(matches!(page(drive), Err(StoreError::DriveRoutePending)), "drive {drive}");
    }
    assert!(!store.drive_route_backfill_pending(vehicle_id).unwrap(), "nothing left to ask for");
    assert_eq!(counts(&store), expected(0, 0, 2, None));

    // While a window is open the coverage is not settled: wait for it.
    assert_eq!(store.discard_drive_routes(&gate, vehicle_id, &[1000]).unwrap(), 1);
    seam_window(&store, 2, 3_000_000, None);
    assert!(!store.can_backfill_drive_routes(vehicle_id).unwrap());
    assert!(matches!(page(1000), Err(StoreError::DriveRoutePending)));
    assert_eq!(counts(&store), expected(1, 0, 2, Some("open_window")));
    connection.execute("DELETE FROM collection_coverage WHERE seq = 2", []).unwrap();
    assert_eq!(store.drive_ids_missing_route(vehicle_id, 10).unwrap(), [1000]);

    // A Hub that records all the time reads no source until a hand-back,
    // which brings the route: until then the drive is not an empty one.
    put_metadata_in(&connection, ALWAYS_ON_RECORDER_KEY, "3000000").unwrap();
    assert!(matches!(page(1000), Err(StoreError::DriveRoutePending)));
    assert_eq!(store.drive_route_wait(vehicle_id, 1000).unwrap(), DriveRouteWait::Recording);
    assert_eq!(counts(&store), expected(1, 0, 2, Some("recording")));
    assert_eq!(
        serde_json::to_string(&counts(&store)).unwrap(),
        r#"{"waiting":1,"tooLarge":0,"merged":2,"heldBy":"recording"}"#
    );
    // Another process reads the same, the oversized drives included.
    store.defer_oversized_route(vehicle_id, 1000).unwrap();
    let reopened = HubStore::open_existing(_root.path()).unwrap();
    assert_eq!(counts(&reopened), expected(0, 1, 2, None));
    put_metadata_in(&connection, &oversized_drive_routes_key(&key), "not a list").unwrap();
    assert_eq!(counts(&reopened), expected(1, 0, 2, Some("recording")), "an unreadable list counts as empty");
}

/// An ordinary migration saves no refresh checkpoint. The inventory of the
/// import, in its current form or the one older catalogues hold, still names
/// the drives whose positions are missing here. Everything else that has no
/// position stays an empty page.
#[test]
fn an_imported_drive_without_a_checkpoint_never_answers_an_empty_page() {
    use crate::db::hub_ids::HUB_ID_BASE;

    for older_catalogue in [false, true] {
        let temporary = crate::private_tempdir().unwrap();
        let store = HubStore::initialize(temporary.path()).unwrap();
        let drives = [(1, 100_000), (2, 200_000), (3, 300_000), (4, 400_000)]
            .map(|(id, start)| seam_drive(id, 10, start, start + 50_000));
        let (vehicle, _, car, _) = direct_materialised_base(&store, &drives);
        let vehicle_id = vehicle.vehicle_id;
        let key = vehicle_id.to_string();
        let connection = store.open().unwrap();
        // The shared base names a kind of its own; an import registers this one.
        connection.execute("UPDATE sources SET source_kind = ?1", [IMPORT_SOURCE_KIND]).unwrap();
        if older_catalogue {
            let heads = crate::db::import_table_names::import_projection_state_heads_table!();
            let rows = crate::db::import_table_names::import_projection_state_rows_table!();
            let older_heads = crate::db::import_table_names::import_projection_heads_table!();
            let older_rows = crate::db::import_table_names::import_projection_rows_table!();
            connection
                .execute_batch(&format!(
                    "DELETE FROM {older_heads};
                     INSERT INTO {older_heads}(vehicle_id, source_id, base_snapshot_id, selected_car_id, head_sequence)
                     SELECT vehicle_id, source_id, base_snapshot_id, selected_car_id, head_sequence FROM {heads};
                     INSERT INTO {older_rows}(vehicle_id, entity, entity_id)
                     SELECT vehicle_id, 'drive', entity_id FROM {rows} WHERE entity_ordinal = 1;
                     DELETE FROM {heads};"
                ))
                .unwrap();
            let left: i64 = connection
                .query_row(&format!("SELECT COUNT(*) FROM {rows}"), [], |row| row.get(0))
                .unwrap();
            assert_eq!(left, 0, "only the older inventory is left");
        }
        assert_eq!(metadata_value_in(&connection, &history_position_checkpoint_key(vehicle_id)).unwrap(), None);
        // No import lists this one.
        seam_hub_drive(&store, &vehicle, &seam_drive(20, car.id, 600_000, 650_000));
        // The Hub holds a position of its own for drive 2.
        connection
            .execute(
                "INSERT INTO materialised_positions(vehicle_id, position_id, drive_id, car_id, position_json)
                 VALUES (?1, 50, 2, ?2, ?3)",
                params![key, car.id, public_history_position_json(50, 2, 210_000)],
            )
            .unwrap();

        let window = |drive, from, to, after| {
            store
                .public_drive_positions_page(vehicle_id, drive, from, to, after, 10)
                .map(|rows| rows.into_iter().map(|row| row.position.id).collect::<Vec<_>>())
        };
        let page = |drive| window(drive, 0, i64::MAX, None);
        let counts = |store: &HubStore| {
            let counts = store.imported_drive_routes(vehicle_id).unwrap();
            (counts.waiting, counts.too_large, counts.merged, counts.held_by)
        };
        // Drive 2 has a position of its own and no import lists drive 20.
        assert_eq!(counts(&store), (3, 0, 0, None), "{older_catalogue}");
        for drive in [1, 3, 4] {
            assert!(matches!(page(drive), Err(StoreError::DriveRoutePending)), "drive {drive}, {older_catalogue}");
            assert_eq!(store.drive_route_wait(vehicle_id, drive).unwrap(), DriveRouteWait::Source);
        }
        assert!(matches!(window(1, 1, 2, None), Err(StoreError::DriveRoutePending)), "a filter does not hide it");
        assert_eq!(page(2).unwrap(), [50]);
        assert!(window(2, 1, 2, None).unwrap().is_empty(), "outside a collected drive's positions");
        assert!(page(20).unwrap().is_empty());

        // The next read after a backfill has the route, an empty one included.
        let gate = store.try_acquire_publication_gate().unwrap();
        let routes = [(1, vec![route_position(60, 1, 110_000)]), (3, Vec::new())];
        assert_eq!(store.commit_drive_routes(&gate, vehicle_id, &routes).unwrap(), 2);
        assert_eq!(counts(&store), (1, 0, 0, None));
        assert_eq!(page(1).unwrap(), [60]);
        assert!(window(1, 0, i64::MAX, Some((110_000, 60))).unwrap().is_empty(), "past the last point");
        assert!(page(3).unwrap().is_empty(), "a route without positions is a complete one");

        // The other two explanations do not need a checkpoint either.
        seam_hub_drive(&store, &vehicle, &seam_drive(HUB_ID_BASE, car.id, 700_000, 750_000));
        assert!(page(HUB_ID_BASE).unwrap().is_empty(), "a drive the Hub recorded without a position");
        seam_window(&store, 1, 700_000, Some(800_000));
        connection
            .execute(
                "INSERT INTO import_seam_links(vehicle_id, entity, loser_id, winner_id, decided_seq)
                 VALUES (?1, 'drive', 4, ?2, 1)",
                params![key, HUB_ID_BASE],
            )
            .unwrap();
        assert!(matches!(page(4), Err(StoreError::DriveRoutePending)));
        assert_eq!(store.drive_route_wait(vehicle_id, 4).unwrap(), DriveRouteWait::Merged);
        put_metadata_in(&connection, ALWAYS_ON_RECORDER_KEY, "3000000").unwrap();
        assert!(matches!(page(4), Err(StoreError::DriveRoutePending)));
        assert_eq!(store.drive_route_wait(vehicle_id, 4).unwrap(), DriveRouteWait::Recording);
        assert_eq!(counts(&store), (0, 0, 1, None));
        assert_eq!(counts(&HubStore::open_existing(temporary.path()).unwrap()), (0, 0, 1, None));
    }
}
