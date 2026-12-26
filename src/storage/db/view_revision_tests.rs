// SPDX-License-Identifier: AGPL-3.0-only

use super::*;

fn run(n: u128) -> Uuid {
    Uuid::from_u128(n)
}

fn put_view(connection: &Connection, vehicle: Uuid, revision: Option<Uuid>) {
    let view = serde_json::json!({
        "binding": {
            "installation_id": run(1), "account_id": run(2), "vehicle_id": vehicle,
            "generation": 1, "selected_car_id": 101
        },
        "checkpoint": { "version": 1, "ranges": [] },
        "superseded": false,
        "drives": [7],
        "charges": [8],
        "completed_dates": { "drive_end_ms": 5, "charge_end_ms": 6 },
        "revision": revision,
    });
    put_metadata_in(connection, &history_refresh_view_key(&vehicle.to_string()), &view.to_string()).unwrap();
}

fn publish(connection: &Connection, vehicle: Uuid, run_id: Uuid) {
    let revision = PhysicalV3ImportRevision { run_id, kept: None, head: None, completed_dates: None };
    put_physical_v3_import_revision_in(connection, vehicle, &revision).unwrap();
}

#[cfg(unix)]
#[test]
fn only_the_hubs_samples_without_a_required_figure_are_counted() {
    let connection = Connection::open_in_memory().unwrap();
    connection
        .execute_batch(
            "CREATE TABLE materialised_charge_samples (
                 vehicle_id TEXT NOT NULL, sample_id INTEGER NOT NULL,
                 charge_id INTEGER NOT NULL, sample_json TEXT NOT NULL,
                 PRIMARY KEY (vehicle_id, sample_id))",
        )
        .unwrap();
    let whole = r#"{"charger_power_kw":7.0,"charge_energy_added_kwh":1.0,"ideal_range_km":300.0}"#;
    let without_power = r#"{"charger_power_kw":null,"charge_energy_added_kwh":1.0,"ideal_range_km":300.0}"#;
    let without_range = r#"{"charger_power_kw":7.0,"charge_energy_added_kwh":1.0}"#;
    for (vehicle, sample, json) in [
        (run(5), hub_ids::HUB_ID_BASE, whole),
        (run(5), hub_ids::HUB_ID_BASE + 1, without_power),
        (run(5), hub_ids::HUB_ID_BASE + 2, without_range),
        (run(5), 7, without_power),
        (run(6), hub_ids::HUB_ID_BASE, without_power),
    ] {
        connection
            .execute(
                "INSERT INTO materialised_charge_samples VALUES (?1, ?2, 1, ?3)",
                params![vehicle.to_string(), sample, json],
            )
            .unwrap();
    }
    assert_eq!(history_samples_without_figures_in(&connection, run(5)).unwrap(), 2);
}

/// R3-5: a full import that published after the view (an older build's, which
/// does not supersede it) leaves the view counting for nothing.
#[test]
fn a_view_counts_only_while_its_import_revision_is_the_published_one() {
    let connection = Connection::open_in_memory().unwrap();
    connection
        .execute("CREATE TABLE hub_metadata(key TEXT PRIMARY KEY, value TEXT NOT NULL)", [])
        .unwrap();
    let vehicle = run(3);
    let key = vehicle.to_string();
    let ids = |connection: &Connection| {
        history_refresh_view_imported_ids_in(connection, &key, SourceDbProjectionStateEntity::Drive).unwrap()
    };

    publish(&connection, vehicle, run(10));
    put_view(&connection, vehicle, Some(run(10)));
    assert!(current_history_refresh_view_in(&connection, &key).unwrap().is_some());
    assert_eq!(ids(&connection), [7]);
    assert!(history_refresh_view_completed_dates_in(&connection, vehicle).unwrap().is_some());

    // Another import publishes without superseding it.
    publish(&connection, vehicle, run(11));
    assert!(current_history_refresh_view_in(&connection, &key).unwrap().is_none());
    assert_eq!(history_refresh_view_completed_dates_in(&connection, vehicle).unwrap(), None);
    assert_eq!(ids(&connection), [7], "its IDs are source IDs whatever the revision (N1)");

    // A record that names no revision (a previous build's) gives no basis
    // or dates either, but its IDs still count.
    put_view(&connection, vehicle, None);
    assert!(current_history_refresh_view_in(&connection, &key).unwrap().is_none());
    assert_eq!(ids(&connection), [7]);
    // Nor does one when no revision is published.
    connection.execute("DELETE FROM hub_metadata WHERE key LIKE 'physical_v3_import_revision:%'", []).unwrap();
    put_view(&connection, vehicle, Some(run(10)));
    assert!(current_history_refresh_view_in(&connection, &key).unwrap().is_none());
    assert_eq!(ids(&connection), [7]);
}

/// N1: after an upgrade the view record has no revision and the next full
/// import follows a refusal straight away. The view's drives are still
/// source-owned for the seam: not Hub-side, and one the source deleted
/// goes as stale instead of surviving as a Hub row.
#[test]
fn a_record_without_a_revision_keeps_its_drives_source_owned_in_a_full_import_plan() {
    use crate::import::source_db::seam::HubCoverage;
    let directory = crate::private_tempdir().expect("tempdir");
    let store = HubStore::initialize(directory.path()).expect("store");
    let source = store
        .register_source(&SourceDescriptor::new(crate::db::IMPORT_SOURCE_KIND, "n1"), 1_000)
        .expect("source");
    let vehicle = store
        .register_vehicle(&VehicleDescriptor::new(source.source_id, "n1"), 1_001)
        .expect("vehicle")
        .vehicle_id;
    let key = vehicle.to_string();
    let connection = store.open().expect("connection");
    for id in [41_000_i64, 41_001] {
        connection
            .execute(
                "INSERT INTO materialised_drives(vehicle_id, drive_id, car_id, drive_json)
                 VALUES (?1, ?2, 1, '{\"start_date_ms\": 1000, \"end_date_ms\": 2000}')",
                params![key.as_str(), id],
            )
            .expect("stored drive");
    }
    // The previous build's record: no revision, both drives in it.
    let view = serde_json::json!({
        "binding": {
            "installation_id": run(1), "account_id": run(2), "vehicle_id": vehicle,
            "generation": 1, "selected_car_id": 101
        },
        "checkpoint": { "version": 1, "ranges": [] },
        "superseded": false,
        "drives": [41_000, 41_001],
        "charges": [],
    });
    put_metadata_in(&connection, &history_refresh_view_key(&key), &view.to_string()).unwrap();
    assert!(history_refresh_view_in(&connection, &key).unwrap().is_some_and(|view| view.revision.is_none()));

    let prior = durable_prior_imported_drive_ids_in_transaction(&connection, &key).unwrap();
    assert_eq!(prior, HashSet::from([41_000, 41_001]));
    let coverage = HubCoverage::for_store(&connection, &key).unwrap();
    let hub = import_seam_hub_drives_in_connection(&connection, &key, &coverage, &prior).unwrap();
    assert!(hub.hub_side.is_empty(), "no Hub-owned planning: {:?}", hub.hub_side);
    assert_eq!(hub.rows.imported_drives, [41_000, 41_001]);
    // The source no longer has either: both go, neither is kept as the Hub's.
    let (_, plan) = import_seam_plan_in_transaction(&connection, vehicle, &[], &[], &prior).unwrap();
    assert_eq!(plan.drives.stale, [41_000, 41_001]);
    assert!(plan.drives.hub_kept.is_empty() && plan.drives.superseded.is_empty(), "{plan:?}");
}
