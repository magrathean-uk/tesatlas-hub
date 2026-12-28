// SPDX-License-Identifier: AGPL-3.0-only

// C1 B2 amendment B (R88), spec test ST103: the collector's count of the
// positions of a batch's closed drives comes from a commit that reads stored
// children a page at a time. Its charge counts also come from the commit.

#[test]
fn st103_the_collector_count_reads_stored_ids_in_pages() {
    use crate::db::{ClosePageStats, LifecycleCommit};
    use crate::lifecycle::{LifecycleDelta, OpenSessionState};
    const T0: i64 = 1_760_000_000_000;
    let position = |id: i64| -> crate::hub_pack::ProjectionPosition {
        serde_json::from_value(json!({
            "id": id, "drive_id": 1, "car_id": 1, "date_ms": T0 + 10_000 * id,
            "latitude": 10.0, "longitude": 20.0
        }))
        .expect("position")
    };
    const IDLE: i64 = crate::db::hub_ids::HUB_ID_BASE;
    let sample = |id: i64, charge_id: i64| -> crate::hub_pack::ProjectionChargeSample {
        serde_json::from_value(json!({
            "id": id, "charge_process_id": charge_id, "timestamp_ms": T0 + 60_000 * id
        }))
        .expect("sample")
    };
    let state = OpenSessionState::new().encode().expect("state");
    for page_rows in [4, 13] {
        let temp = crate::private_tempdir().expect("tempdir");
        let store = crate::db::HubStore::initialize(temp.path()).expect("store");
        let source = store
            .register_source(&SourceDescriptor::new("tesla_owner_api", "account-test"), 1_000)
            .expect("source");
        let vehicle = store
            .register_vehicle(&VehicleDescriptor::new(source.source_id, "vehicle-test"), 1_001)
            .expect("vehicle");
        store
            .commit_lifecycle_delta(&LifecycleCommit {
                vehicle_id: vehicle.vehicle_id,
                car_id: 1,
                open_session_json: &state,
                last_observation_id: 1,
                quarantined: false,
                updated_at_ms: 1_000,
                delta: &LifecycleDelta {
                    open_drive_positions: (101..=113).map(position).collect(),
                    open_charge_samples: (201..=213)
                        .map(|id| sample(id, 7))
                        .chain((301..=303).map(|id| sample(id, IDLE)))
                        .collect(),
                    ..Default::default()
                },
            })
            .expect("commit");
        let drive: crate::hub_pack::ProjectionDrive = serde_json::from_value(json!({
            "id": 1, "car_id": 1, "start_date_ms": T0, "end_date_ms": T0 + 2_000_000
        }))
        .expect("drive");
        let charge: crate::hub_pack::ProjectionCharge = serde_json::from_value(json!({
            "id": 7, "car_id": 1, "start_date_ms": T0, "end_date_ms": T0 + 1_000_000
        }))
        .expect("charge");
        // Drive 1's in-batch ids are {107, 120}: 107 is also stored.
        let drive_delta = LifecycleDelta {
            drives: vec![drive],
            positions: vec![position(107), position(120)],
            ..Default::default()
        };
        let (positions, samples, stats) = store
            .commit_lifecycle_delta_with_page_rows(
                &LifecycleCommit {
                    vehicle_id: vehicle.vehicle_id,
                    car_id: 1,
                    open_session_json: &state,
                    last_observation_id: 2,
                    quarantined: false,
                    updated_at_ms: 2_000,
                    delta: &drive_delta,
                },
                page_rows,
            )
            .expect("drive commit");
        let stored: usize = store.open().expect("database")
            .query_row("SELECT COUNT(*) FROM materialised_positions", [], |row| row.get(0))
            .expect("position count");
        assert_eq!((positions, samples, stored), (14, 0, 14), "page size {page_rows}");
        let overlap_and_new: usize = store.open().expect("database")
            .query_row(
                "SELECT COUNT(*) FROM materialised_positions WHERE position_id IN (107, 120) AND drive_id = 1",
                [], |row| row.get(0),
            )
            .expect("overlap and new position count");
        assert_eq!(overlap_and_new, 2, "page size {page_rows}");
        let expected = if page_rows == 4 {
            ClosePageStats { pages: 4, largest_page: 4 }
        } else {
            ClosePageStats { pages: 1, largest_page: 13 }
        };
        assert_eq!(stats, expected, "page size {page_rows}");
        // An idle continuation is discarded: neither it nor its samples are counted.
        let mut idle = charge.clone();
        idle.id = IDLE;
        idle.continues_plug_in = Some(true);
        idle.charge_energy_added = Some(0.0);
        idle.charge_energy_used_kwh = Some(0.0);
        idle.max_charger_power_kw = Some(0.0);
        let counts = store
            .commit_lifecycle_delta_counted(&LifecycleCommit {
                vehicle_id: vehicle.vehicle_id,
                car_id: 1,
                open_session_json: &state,
                last_observation_id: 2,
                quarantined: false,
                updated_at_ms: 2_000,
                delta: &LifecycleDelta {
                    charges: vec![charge, idle],
                    charge_samples: vec![sample(304, IDLE)],
                    ..Default::default()
                },
            })
            .expect("charge commit");
        assert_eq!((counts.charges, counts.positions, counts.charge_samples), (1, 0, 13));
        let stored_charge_counts: (usize, usize) = store.open().expect("database")
            .query_row(
                "SELECT (SELECT COUNT(*) FROM materialised_charges), (SELECT COUNT(*) FROM materialised_charge_samples)",
                [], |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .expect("stored charge counts");
        assert_eq!(stored_charge_counts, (1, 13), "page size {page_rows}");
    }
}
