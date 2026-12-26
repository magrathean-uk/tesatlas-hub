// SPDX-License-Identifier: AGPL-3.0-only

/// A recorder that never learned a Tesla id keeps zero in its row. The car is
/// then known by its VIN, or by the id that is there, on every import route.
#[test]
fn a_car_without_a_positive_tesla_id_is_imported() {
    for (eid, vid, key, aliases) in [
        (0, Some(0), "vin:5YJTESTVIN1234567", vec!["vin"]),
        (88, Some(0), "eid:88", vec!["tesla_eid", "vin"]),
        (0, None, "vin:5YJTESTVIN1234567", vec!["vin"]),
    ] {
        for staged in [false, true] {
            let data = crate::private_tempdir().expect("Hub data directory");
            let imports = crate::private_tempdir().expect("staging directory");
            let store = HubStore::initialize(data.path()).expect("Hub store");
            let request = SourceDbImportRequest {
                new_import_source: false,
                source_key: "unknown-tesla-id".into(),
                scope: SourceDbImportScope::Selected(1),
                imported_at_ms: 1_700_000_000_000,
            };
            let cursor_key = CursorKey::from_bytes([74; 32]);
            let mut source = history();
            source.cars[0].eid = eid;
            source.cars[0].vid = vid;
            let report = if staged {
                let mut stage = SourceDbStage::create(
                    imports.path().join("imports"),
                    SourceDbStageLimits {
                        max_rows: 16,
                        max_stage_bytes: 128 * 1024,
                        minimum_free_bytes: 0,
                    },
                )
                .expect("create staged source");
                stage
                    .insert(SourceDbStageTable::Cars, 1, &source.cars[0])
                    .expect("stage selected car");
                stage.seal().expect("seal staged source");
                publish_staged_history(&store, &cursor_key, &request, &stage)
            } else {
                publish_history(&store, &cursor_key, &request, &source)
            }
            .expect("the car is imported");
            let connection = store.open().expect("catalogue");
            let stored: String = connection
                .query_row(
                    "SELECT source_vehicle_key FROM vehicles WHERE vehicle_id = ?1",
                    [report.vehicle_id.to_string()],
                    |row| row.get(0),
                )
                .expect("vehicle key");
            assert_eq!(stored, key);
            let kinds = connection
                .prepare("SELECT alias_kind FROM vehicle_identity_aliases WHERE alias_kind <> 'source_key' ORDER BY alias_kind")
                .expect("aliases")
                .query_map([], |row| row.get::<_, String>(0))
                .expect("alias kinds")
                .collect::<Result<Vec<_>, _>>()
                .expect("alias rows");
            assert_eq!(kinds, aliases, "no alias is recorded for an unknown id");
        }
    }
}

/// A trim badge of digits alone is text, so its leading zeroes are part of it.
/// Two cars that differ only in those zeroes keep their own badge through a
/// staged import, a repeated one and a restart.
#[test]
fn a_digit_only_trim_badge_keeps_its_leading_zeroes() {
    let data = crate::private_tempdir().expect("Hub data directory");
    let imports = crate::private_tempdir().expect("staging directory");
    let store = HubStore::initialize(data.path()).expect("Hub store");
    let cursor_key = CursorKey::from_bytes([75; 32]);
    let mut published = Vec::new();
    for (car_id, eid, vin, badge) in [
        (1, 88, "5YJTESTVIN1234567", "0050"),
        (2, 89, "5YJTESTVIN7654321", "50"),
    ] {
        let request = SourceDbImportRequest {
            new_import_source: false,
            source_key: "digit-only-trim".into(),
            scope: SourceDbImportScope::Selected(car_id),
            imported_at_ms: 1_700_000_000_000,
        };
        let mut car = history().cars.remove(0);
        car.id = car_id;
        car.eid = eid;
        car.vid = Some(eid + 100);
        car.vin = Some(vin.into());
        car.trim_badging = Some(badge.into());
        let mut stage = SourceDbStage::create(
            imports.path().join(badge),
            SourceDbStageLimits {
                max_rows: 16,
                max_stage_bytes: 128 * 1024,
                minimum_free_bytes: 0,
            },
        )
        .expect("create staged source");
        stage
            .insert(SourceDbStageTable::Cars, car_id, &car)
            .expect("stage selected car");
        stage.seal().expect("seal staged source");
        let first = publish_staged_history(&store, &cursor_key, &request, &stage)
            .expect("the car is imported");
        published.push((first.vehicle_id, badge, request, stage));
    }
    assert_ne!(published[0].0, published[1].0);

    drop(store);
    let store = HubStore::initialize(data.path()).expect("restarted Hub store");
    for (vehicle_id, _, request, stage) in &published {
        let repeated = publish_staged_history(&store, &cursor_key, request, stage)
            .expect("the car is imported again after restart");
        assert!(repeated.skipped);
        assert_eq!(repeated.vehicle_id, *vehicle_id);
    }
    for (vehicle_id, badge, ..) in published {
        let car = store
            .materialised_car_for_vehicle(vehicle_id)
            .expect("read the car back")
            .expect("imported car");
        assert_eq!(car.trim_badging.as_deref(), Some(badge));
    }
}
