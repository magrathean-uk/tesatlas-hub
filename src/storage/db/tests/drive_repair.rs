// SPDX-License-Identifier: AGPL-3.0-only

//! M03-T26: drive repair records, migration and store-side eligibility.

use super::*;
use crate::import::broken_drive_repair::{
    BrokenDriveCandidateIndex, GapEvidence, RepairInput, RepairSample, StateCoverage,
    layer::{ComponentPreRows, DestinationSampleCounts, layer_component},
};
use crate::import::source_db::importer::repair_journey_fixture::{
    Run, index_rows, physical_drive, physical_position, runs, seed_imported as seed_journey,
};

const T0: i64 = 1_700_000_000_000;
const NOW: i64 = T0 + 100 * 3_600_000;
const SOURCE: Uuid = Uuid::from_u128(0x5eed);
const VEHICLE: Uuid = Uuid::from_u128(0xca5);

/// A raw connection for seeding imported rows without their full parent
/// chain (sources, heads and bases), which these checks do not read.
fn raw(store: &HubStore) -> Connection {
    let connection = Connection::open(&store.database_path).expect("raw catalogue connection");
    connection.execute_batch("PRAGMA foreign_keys = OFF;").unwrap();
    connection
}

fn sample(id: i64, at: i64, odometer: f64) -> RepairSample {
    RepairSample {
        position_id: id,
        date_ms: at,
        odometer_km: Some(odometer),
        speed_kmh: Some(30),
        row_digest: [0; 32],
    }
}

/// `fragments` structural fragments one minute apart from `start`, then a
/// completed destination; ids begin at `first_id`.
fn run(first_id: i64, start: i64, fragments: i64) -> Vec<RepairInput> {
    let mut rows = (0..fragments)
        .map(|i| {
            let s = sample((first_id + i) * 10, start + i * 60_000, 100.0 + i as f64 * 0.5);
            RepairInput {
                drive_id: first_id + i,
                car_id: 1,
                start_ms: start + i * 60_000,
                end_ms: None,
                distance_km: None,
                duration_min: None,
                sample_count: 1,
                first_sample: Some(s),
                last_sample: Some(s),
                previous_drive_id: Some(first_id + i - 1),
                previous_unclosed: i > 0,
                next_drive_id: Some(first_id + i + 1),
                gap_to_next: Some(GapEvidence {
                    charge_between: false,
                    state: StateCoverage::Online,
                }),
            }
        })
        .collect::<Vec<_>>();
    let id = first_id + fragments;
    let at = start + fragments * 60_000;
    let first = sample(id * 10, at, 100.0 + fragments as f64 * 0.5);
    rows.push(RepairInput {
        drive_id: id,
        car_id: 1,
        start_ms: at,
        end_ms: Some(at + 1_800_000),
        distance_km: Some(9.0),
        duration_min: Some(30),
        sample_count: 2,
        first_sample: Some(first),
        last_sample: Some(sample(id * 10 + 1, at + 1_800_000, first.odometer_km.unwrap() + 9.0)),
        previous_drive_id: Some(id - 1),
        previous_unclosed: true,
        next_drive_id: None,
        gap_to_next: None,
    });
    rows
}

/// Materialise the imported rows the index names: destination drives with
/// their samples, detached fragment samples, and their catalogue entries.
fn seed_imported(store: &HubStore, rows: &[RepairInput]) {
    let connection = raw(store);
    let vehicle = VEHICLE.to_string();
    for row in rows {
        let sample = row.first_sample.unwrap();
        if row.end_ms.is_some() {
            connection
                .execute(
                    "INSERT OR IGNORE INTO materialised_drives(vehicle_id, drive_id, car_id, drive_json)
                     VALUES (?1, ?2, 1, '{}')",
                    params![vehicle, row.drive_id],
                )
                .unwrap();
            connection
                .execute(
                    "INSERT OR IGNORE INTO import_projection_rows(vehicle_id, entity, entity_id)
                     VALUES (?1, 'drive', ?2)",
                    params![vehicle, row.drive_id],
                )
                .unwrap();
        }
        let parent = row.end_ms.map(|_| row.drive_id);
        for position in [Some(sample), row.end_ms.and(row.last_sample)].into_iter().flatten() {
            connection
                .execute(
                    "INSERT OR IGNORE INTO materialised_positions(vehicle_id, position_id, drive_id,
                         car_id, position_json) VALUES (?1, ?2, ?3, 1, '{}')",
                    params![vehicle, position.position_id, parent],
                )
                .unwrap();
            connection
                .execute(
                    "INSERT OR IGNORE INTO import_projection_rows(vehicle_id, entity, entity_id)
                     VALUES (?1, 'position', ?2)",
                    params![vehicle, position.position_id],
                )
                .unwrap();
        }
    }
}

fn served_rows(store: &HubStore) -> Vec<(String, i64, Option<i64>, String)> {
    let connection = raw(store);
    let mut statement = connection
        .prepare(
            "SELECT 'drive', drive_id, NULL, drive_json FROM materialised_drives
             UNION ALL SELECT 'position', position_id, drive_id, position_json FROM materialised_positions
             ORDER BY 1, 2",
        )
        .unwrap();
    statement
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

fn index(rows: Vec<RepairInput>) -> BrokenDriveCandidateIndex {
    BrokenDriveCandidateIndex { car_id: 1, rows }
}

fn ids(rows: &[RepairInput]) -> Vec<i64> {
    rows.iter().map(|row| row.drive_id).collect()
}

fn verified_prefix_pre_rows(store: &HubStore, vehicle: Uuid, run: Run) -> ComponentPreRows {
    seed_journey(store, vehicle, &[run]);
    let [first, second, (_, destination, start, odometer), _] = run.samples();
    let fragments = [first, second];
    let (materialised_destination, materialised_samples) = store
        .drive_repair_materialised_pre_rows(vehicle, destination, &[first.0, second.0])
        .unwrap()
        .unwrap();
    ComponentPreRows {
        destination: physical_drive(destination, start, Some((run.end(), odometer))),
        fragments: fragments
            .iter()
            .map(|&(_, drive, at, _)| physical_drive(drive, at, None))
            .collect(),
        samples: fragments
            .into_iter()
            .map(|(id, drive, at, km)| physical_position(id, drive, at, km))
            .collect(),
        destination_samples: DestinationSampleCounts { outside_temp: 0, inside_temp: 0 },
        materialised_destination,
        materialised_samples: materialised_samples.into_iter().map(Option::unwrap).collect(),
    }
}

#[test]
fn broken_drive_repair_verified_prefix_requires_the_exact_physical_sample() {
    let (_directory, store) = try_test_store().unwrap();
    let binding = crate::sync::physical_fragments::tests::registered_admission_binding(&store);
    let vehicle = binding.vehicle_id;
    let run = runs(T0)[0];
    let pre = verified_prefix_pre_rows(&store, vehicle, run);
    let rows = index_rows(run);
    store.record_drive_repair_index(binding.account_id, vehicle, &index(rows.clone()), NOW).unwrap();
    store.attest_unedited_drive_repair_candidates(vehicle, &ids(&rows), NOW).unwrap();
    let key = store.plan_drive_repairs(vehicle, NOW).unwrap().planned_keys[0];
    let gate = store.try_acquire_publication_gate().unwrap();
    let before = served_rows(&store);

    let mut delayed = pre.clone();
    delayed.samples[0].date_pg_us += 1;
    let refused = store.activate_drive_repairs(&gate, vehicle, &[(key, delayed)], NOW).unwrap();
    assert_eq!(refused.superseded, [key]);
    assert!(refused.activated.is_empty());
    assert_eq!(served_rows(&store), before);

    assert_eq!(store.plan_drive_repairs(vehicle, NOW).unwrap().planned_keys, [key]);
    let applied = store.activate_drive_repairs(&gate, vehicle, &[(key, pre.clone())], NOW).unwrap();
    assert_eq!(applied.activated, [key]);
    let component = planned_component_of_pre_rows(&key, &pre);
    let physical = layer_component(&component, &pre, None).unwrap().effective.destination;
    let materialised = store.drive_repair_materialised_pre_rows(vehicle, run.destination(), &[]).unwrap().unwrap().0;
    assert_eq!(physical.start_date_pg_us, pre.samples[0].date_pg_us);
    assert_eq!(materialised.start_date_ms, run.start);
    assert_eq!(physical.duration_min, Some(32));
    assert_eq!(materialised.duration_min, physical.duration_min.map(i64::from));
}

#[test]
fn broken_drive_repair_verified_prefix_undo_restores_a_prior_unverified_start() {
    let (directory, store) = try_test_store().unwrap();
    let vehicle = crate::sync::physical_fragments::tests::registered_admission_binding(&store).vehicle_id;
    let run = runs(T0)[0];
    let mut pre = verified_prefix_pre_rows(&store, vehicle, run);
    let before = served_rows(&store);
    let key = [0x19; 32];
    let earlier_ms = 10 * 60_000;
    pre.fragments[0].start_date_pg_us -= earlier_ms * 1_000;
    let component = planned_component_of_pre_rows(&key, &pre);
    let after = layer_component(&component, &pre, None).unwrap().after_image;
    assert_eq!(after.destination.start_date_ms, run.start - earlier_ms);
    assert_eq!(after.destination.duration_min, Some(42));
    store.insert_active_drive_repair_for_test(
        vehicle, &key, run.destination(), &ids(&index_rows(run)), &component.sample_position_ids, NOW,
    ).unwrap();
    {
        let gate = store.try_acquire_publication_gate().unwrap();
        assert!(store.record_drive_repair_pre_rows(&gate, vehicle, &key, &pre).unwrap());
        let mut connection = store.open().unwrap();
        let transaction = connection.transaction().unwrap();
        assert!(write_repair_drive_in(&transaction, vehicle, &after.destination).unwrap());
        for sample in &after.samples {
            write_repair_sample_in(&transaction, vehicle, sample).unwrap();
        }
        transaction.commit().unwrap();
    }
    drop(store);

    let store = HubStore::initialize(directory.path()).unwrap();
    let gate = store.try_acquire_publication_gate().unwrap();
    let undone = store.undo_drive_repairs(&gate, vehicle, DriveRepairTarget::Component(&key), NOW + 1).unwrap();
    assert_eq!((undone.components, undone.restored_rows), (1, 3));
    assert_eq!(served_rows(&store), before);
    let summary = store.drive_repair_summary(vehicle).unwrap();
    assert_eq!((summary.active, summary.undone, summary.suppressed), (0, 1, 1));
    assert!(store.retry_drive_repair_component(vehicle, &key).unwrap());
}

#[test]
fn broken_drive_repair_plan_store_migrates_to_v83_and_survives_reopen() {
    let (directory, store) = try_test_store().unwrap();
    let connection = raw(&store);
    assert_eq!(schema_version(&connection).unwrap(), SCHEMA_VERSION);
    let strict = |connection: &Connection| -> i64 {
        DRIVE_REPAIR_TABLES
            .iter()
            .map(|table| {
                connection
                    .query_row(
                        "SELECT COALESCE((SELECT strict FROM pragma_table_list WHERE name = ?1), 0)",
                        [table],
                        |row| row.get::<_, i64>(0),
                    )
                    .unwrap()
            })
            .sum()
    };
    assert_eq!(strict(&connection), 7, "all repair tables exist and are STRICT");
    let rows = run(10, T0, 3);
    store
        .record_drive_repair_index(SOURCE, VEHICLE, &index(rows.clone()), NOW)
        .unwrap();
    drop(store);

    let store = HubStore::initialize(directory.path()).unwrap();
    assert_eq!(store.drive_repair_summary(VEHICLE).unwrap().index_rows, 4);
    assert_eq!(ids(&store.drive_repair_index_page(VEHICLE, None, 100).unwrap()), ids(&rows));

    // A v80 store, and one an earlier rung already stamped v81 or v82
    // without any repair table, gains the empty tables on its next writable
    // open and reaches the head through the drive repair rung.
    let mut store = store;
    for version in [80, 81, 82] {
        let connection = raw(&store);
        for table in DRIVE_REPAIR_TABLES {
            connection.execute_batch(&format!("DROP TABLE {table};")).unwrap();
        }
        connection.pragma_update(None, "user_version", version).unwrap();
        drop(connection);
        drop(store);
        store = HubStore::initialize(directory.path()).unwrap();
        let connection = raw(&store);
        assert_eq!(schema_version(&connection).unwrap(), SCHEMA_VERSION, "from v{version}");
        assert_eq!(strict(&connection), 7, "from v{version}");
        assert_eq!(store.drive_repair_summary(VEHICLE).unwrap().index_rows, 0);
        store
            .record_drive_repair_index(SOURCE, VEHICLE, &index(rows.clone()), NOW)
            .unwrap();
        assert!(store.plan_drive_repairs(VEHICLE, NOW).unwrap().index_present, "from v{version}");
    }
}

#[test]
fn broken_drive_repair_plan_store_read_only_opens_a_v80_store() {
    // An updated Hub holds a v80 store until its first writable open; the
    // read-only lanes open it and change nothing.
    let (directory, store) = try_test_store().unwrap();
    let connection = raw(&store);
    for table in DRIVE_REPAIR_TABLES {
        connection.execute_batch(&format!("DROP TABLE {table};")).unwrap();
    }
    connection.pragma_update(None, "user_version", 80).unwrap();
    drop(store);
    drop(HubStore::open_read_only(directory.path()).expect("read-only lane opens v80"));
    assert_eq!(schema_version(&connection).unwrap(), 80, "version unchanged");
    drop(HubStore::initialize(directory.path()).unwrap());
    assert_eq!(schema_version(&connection).unwrap(), SCHEMA_VERSION);
}

#[test]
fn drive_repair_summary_counts_a_component_once_during_activation() {
    let (_directory, store) = try_test_store().unwrap();
    let rows = run(10, T0, 3);
    seed_imported(&store, &rows);
    store
        .record_drive_repair_index(SOURCE, VEHICLE, &index(rows.clone()), NOW)
        .unwrap();
    store
        .attest_unedited_drive_repair_candidates(VEHICLE, &ids(&rows), NOW)
        .unwrap();
    assert_eq!(
        store
            .plan_drive_repairs(VEHICLE, NOW)
            .unwrap()
            .planned_keys
            .len(),
        1
    );

    let during = store
        .drive_repair_summary_with_checkpoint(VEHICLE, || {
            assert_eq!(
                store
                    .open()
                    .unwrap()
                    .execute(
                        "UPDATE drive_repair_changes SET state='active'
                 WHERE vehicle_id=?1 AND state='planned'",
                        [VEHICLE.to_string()],
                    )
                    .unwrap(),
                1
            );
        })
        .unwrap();
    assert_eq!((during.planned, during.active), (1, 0));
    let after = store.drive_repair_summary(VEHICLE).unwrap();
    assert_eq!((after.planned, after.active), (0, 1));
}

#[test]
fn drive_repair_undo_does_not_revive_a_deleted_start_fence_outside_the_repaired_start() {
    let (_directory, store) = try_test_store().unwrap();
    let vehicle =
        crate::sync::physical_fragments::tests::registered_admission_binding(&store).vehicle_id;
    let fence = serde_json::from_value(serde_json::json!({
        "id": 0, "name": "Depot", "latitude": 10.0, "longitude": 20.0, "radius_m": 100.0
    }))
    .unwrap();
    let saved = store.save_geofence(vehicle, None, fence, false).unwrap();
    let mut original = drive_row(101, NOW);
    original.start_latitude = Some(10.0);
    original.start_longitude = Some(20.0);
    original.start_geofence = Some("Depot".into());
    let mut repaired = original.clone();
    repaired.start_latitude = Some(10.1);
    repaired.start_geofence = None;
    let mut stored = repaired.clone();
    stored.end_geofence = Some("Warehouse".into());
    // Deleting the original fence cannot relabel the repaired start.
    let restore = || {
        let mut db = store.open().unwrap();
        let tx = db.transaction().unwrap();
        restored_destination_in(&tx, vehicle, &original, &repaired, &stored).unwrap()
    };
    assert_eq!(restore().start_geofence.as_deref(), Some("Depot"));
    store.delete_geofence(vehicle, saved.id).unwrap();
    let restored = restore();
    assert_eq!(restored.end_geofence.as_deref(), Some("Warehouse"));
    assert_eq!(restored.start_geofence, None);

    // Reusing the name elsewhere does not restore the old site.
    let distant = serde_json::from_value(serde_json::json!({
        "id": 0, "name": "Depot", "latitude": 11.0, "longitude": 20.0, "radius_m": 100.0
    }))
    .unwrap();
    store.save_geofence(vehicle, None, distant, false).unwrap();
    assert_eq!(restore().start_geofence, None);

    let replacement = serde_json::from_value(serde_json::json!({
        "id": 0, "name": "Station", "latitude": 10.0, "longitude": 20.0, "radius_m": 300.0
    }))
    .unwrap();
    store
        .save_geofence(vehicle, None, replacement, false)
        .unwrap();
    assert_eq!(restore().start_geofence.as_deref(), Some("Station"));
    original.start_latitude = None;
    let mut db = store.open().unwrap();
    let tx = db.transaction().unwrap();
    let unknown = restored_destination_in(&tx, vehicle, &original, &repaired, &stored).unwrap();
    assert_eq!(unknown.start_geofence.as_deref(), Some("Depot"));
}

#[test]
fn broken_drive_repair_plan_store_needs_attestation_and_changes_no_served_rows() {
    let (_directory, store) = try_test_store().unwrap();
    let rows = run(10, T0, 3);
    seed_imported(&store, &rows);
    store
        .record_drive_repair_index(SOURCE, VEHICLE, &index(rows.clone()), NOW)
        .unwrap();
    let before = served_rows(&store);

    let unknown = store.plan_drive_repairs(VEHICLE, NOW).unwrap();
    assert!(unknown.planned_keys.is_empty(), "unknown edit history is protected");
    assert_eq!(unknown.counts.refused.get("unknown_edit_history"), Some(&3));
    let refusals = |code: &str| std::collections::BTreeMap::from([(code.to_owned(), 3)]);
    assert_eq!(store.drive_repair_refusals(VEHICLE).unwrap(), refusals("unknown_edit_history"));

    assert_eq!(
        store
            .attest_unedited_drive_repair_candidates(VEHICLE, &ids(&rows), NOW)
            .unwrap(),
        4
    );
    let report = store.plan_drive_repairs(VEHICLE, NOW).unwrap();
    assert_eq!(report.planned_keys.len(), 1);
    assert_eq!(report.counts.planned_fragments, 3);
    assert_eq!(report.pages, 1);
    let again = store.plan_drive_repairs(VEHICLE, NOW).unwrap();
    assert_eq!(again.planned_keys, report.planned_keys, "a replay plans the same identity");
    let summary = store.drive_repair_summary(VEHICLE).unwrap();
    assert_eq!((summary.planned, summary.attested), (1, 4));
    assert_eq!(store.drive_repair_refusals(VEHICLE).unwrap(), refusals("not_applied"));
    assert_eq!(served_rows(&store), before, "planning changes no served row");

    // Undo suppresses the identity until an explicit retry.
    let key = report.planned_keys[0];
    assert!(store.undo_drive_repair_component(VEHICLE, &key, NOW).unwrap());
    let undone = store.plan_drive_repairs(VEHICLE, NOW).unwrap();
    assert!(undone.planned_keys.is_empty());
    assert_eq!(undone.counts.refused.get("suppressed"), Some(&3));
    assert_eq!(store.drive_repair_refusals(VEHICLE).unwrap(), refusals("suppressed"));
    assert!(store.retry_drive_repair_component(VEHICLE, &key).unwrap());
    assert_eq!(store.plan_drive_repairs(VEHICLE, NOW).unwrap().planned_keys, vec![key]);
}

#[test]
fn broken_drive_repair_plan_store_refuses_foreign_or_protected_members() {
    let rows = run(10, T0, 3);
    let vehicle = VEHICLE.to_string();
    let cases: [(&str, &str); 6] = [
        ("INSERT INTO import_seam_links(vehicle_id, entity, loser_id, winner_id, decided_seq)
          VALUES (?1, 'drive', 13, 13, 0)", "not_import_owned"),
        ("INSERT INTO import_seam_links(vehicle_id, entity, loser_id, winner_id, decided_seq)
          VALUES (?1, 'drive', 11, 1073741900, 0)", "not_import_owned"),
        ("DELETE FROM import_projection_rows WHERE vehicle_id = ?1 AND entity = 'position' AND entity_id = 120",
         "not_import_owned"),
        ("INSERT INTO lifecycle_open_rows(source_id, source_table, source_row_id, vehicle_id, car_id,
              domain, parent_source_row_id, row_json)
          VALUES ('00000000-0000-0000-0000-00000000000a', 'drives', 12, ?1, 1, 'drive', NULL, '{}')",
         "not_import_owned"),
        ("UPDATE materialised_positions SET position_id = 1073741999
          WHERE vehicle_id = ?1 AND position_id = 131", "not_import_owned"),
        ("INSERT INTO collection_coverage(seq, grant_digest, opened_at_ms, closed_at_ms, gaps_json,
              vehicle_ends_json, sealed)
          VALUES (1, 'grant', 1700000100000, 1700000200000, '[]', NULL, 'handback')
          -- ?1", "collection_coverage"),
    ];
    for (sql, expected) in cases {
        let (_directory, store) = try_test_store().unwrap();
        seed_imported(&store, &rows);
        store
            .record_drive_repair_index(SOURCE, VEHICLE, &index(rows.clone()), NOW)
            .unwrap();
        store
            .attest_unedited_drive_repair_candidates(VEHICLE, &ids(&rows), NOW)
            .unwrap();
        let connection = raw(&store);
        if sql.contains("?1") && !sql.contains("-- ?1") {
            connection.execute(sql, params![vehicle]).unwrap();
        } else {
            connection.execute_batch(sql).unwrap();
        }
        let report = store.plan_drive_repairs(VEHICLE, NOW).unwrap();
        assert!(report.planned_keys.is_empty(), "{expected}: {sql}");
        assert_eq!(report.counts.refused.get(expected), Some(&3), "{sql}: {:?}", report.counts);
    }

    // A human edit protects the component and supersedes its plan; an
    // attestation never overwrites it.
    let (_directory, store) = try_test_store().unwrap();
    seed_imported(&store, &rows);
    store
        .record_drive_repair_index(SOURCE, VEHICLE, &index(rows.clone()), NOW)
        .unwrap();
    store
        .attest_unedited_drive_repair_candidates(VEHICLE, &ids(&rows), NOW)
        .unwrap();
    assert_eq!(store.plan_drive_repairs(VEHICLE, NOW).unwrap().planned_keys.len(), 1);
    store
        .record_drive_edit_protection(VEHICLE, DriveRepairEntity::Drive, 13, DriveProtectionReason::Edit, NOW)
        .unwrap();
    assert_eq!(store.attest_unedited_drive_repair_candidates(VEHICLE, &[13], NOW).unwrap(), 0);
    let summary = store.drive_repair_summary(VEHICLE).unwrap();
    assert_eq!((summary.planned, summary.superseded, summary.protected), (0, 1, 1));
    let report = store.plan_drive_repairs(VEHICLE, NOW).unwrap();
    assert_eq!(report.counts.refused.get("protected"), Some(&3));
}

#[test]
fn broken_drive_repair_plan_store_protects_any_destination_sample() {
    let rows = run(10, T0, 3);
    let attested = |store: &HubStore| {
        seed_imported(store, &rows);
        store
            .record_drive_repair_index(SOURCE, VEHICLE, &index(rows.clone()), NOW)
            .unwrap();
        store
            .attest_unedited_drive_repair_candidates(VEHICLE, &ids(&rows), NOW)
            .unwrap();
    };
    // Position 131 is the last sample of destination drive 13. Protected
    // before planning, it refuses the whole component.
    let (_directory, store) = try_test_store().unwrap();
    attested(&store);
    store
        .record_drive_edit_protection(VEHICLE, DriveRepairEntity::Position, 131, DriveProtectionReason::Protect, NOW)
        .unwrap();
    let report = store.plan_drive_repairs(VEHICLE, NOW).unwrap();
    assert!(report.planned_keys.is_empty());
    assert_eq!(report.counts.refused.get("protected"), Some(&3), "{:?}", report.counts);

    // Protected after planning, it supersedes the planned component.
    let (_directory, store) = try_test_store().unwrap();
    attested(&store);
    assert_eq!(store.plan_drive_repairs(VEHICLE, NOW).unwrap().planned_keys.len(), 1);
    store
        .record_drive_edit_protection(VEHICLE, DriveRepairEntity::Position, 131, DriveProtectionReason::Protect, NOW)
        .unwrap();
    let summary = store.drive_repair_summary(VEHICLE).unwrap();
    assert_eq!((summary.planned, summary.superseded), (0, 1));
}

#[test]
fn broken_drive_repair_plan_store_reindex_invalidates_attestations() {
    let (_directory, store) = try_test_store().unwrap();
    let rows = run(10, T0, 3);
    seed_imported(&store, &rows);
    store
        .record_drive_repair_index(SOURCE, VEHICLE, &index(rows.clone()), NOW)
        .unwrap();
    store
        .attest_unedited_drive_repair_candidates(VEHICLE, &ids(&rows), NOW)
        .unwrap();
    assert_eq!(store.plan_drive_repairs(VEHICLE, NOW).unwrap().planned_keys.len(), 1);

    // An unchanged capture keeps everything.
    let unchanged = store
        .record_drive_repair_index(SOURCE, VEHICLE, &index(rows.clone()), NOW)
        .unwrap();
    assert_eq!((unchanged.unchanged, unchanged.changed, unchanged.removed), (4, 0, 0));
    assert_eq!(store.drive_repair_summary(VEHICLE).unwrap().planned, 1);

    // The source closed fragment 11 and deleted fragment 12.
    let mut changed = rows.clone();
    changed[0].end_ms = Some(T0 + 30_000);
    changed[0].distance_km = Some(0.2);
    changed.remove(1);
    let report = store
        .record_drive_repair_index(SOURCE, VEHICLE, &index(changed.clone()), NOW)
        .unwrap();
    assert_eq!((report.changed, report.removed, report.unchanged), (1, 1, 2));
    assert_eq!(report.superseded_components, 1);
    let summary = store.drive_repair_summary(VEHICLE).unwrap();
    assert_eq!((summary.planned, summary.superseded, summary.attested, summary.index_rows), (0, 1, 2, 3));
    assert!(
        store.plan_drive_repairs(VEHICLE, NOW).unwrap().planned_keys.is_empty(),
        "the remaining run is re-evaluated, never duplicated"
    );
}

#[test]
fn broken_drive_repair_plan_store_plans_nothing_from_an_invalidated_index() {
    let (_directory, store) = try_test_store().unwrap();
    let rows = run(10, T0, 3);
    seed_imported(&store, &rows);
    store
        .record_drive_repair_index(SOURCE, VEHICLE, &index(rows.clone()), NOW)
        .unwrap();
    store
        .attest_unedited_drive_repair_candidates(VEHICLE, &ids(&rows), NOW)
        .unwrap();
    // An import withdraws the index before it can commit; until it records
    // its own capture, nothing is planned from the old evidence.
    store.invalidate_drive_repair_index(VEHICLE).unwrap();
    let report = store.plan_drive_repairs(VEHICLE, NOW).unwrap();
    assert!(!report.index_present);
    assert!(report.planned_keys.is_empty());
    // The recorded capture restores planning; unchanged rows keep their
    // attestations.
    let recorded = store
        .record_drive_repair_index(SOURCE, VEHICLE, &index(rows.clone()), NOW)
        .unwrap();
    assert_eq!(recorded.unchanged, 4);
    assert_eq!(store.plan_drive_repairs(VEHICLE, NOW).unwrap().planned_keys.len(), 1);
}

#[test]
fn broken_drive_repair_plan_store_pages_runs_across_boundaries() {
    let (_directory, store) = try_test_store().unwrap();
    // 40 runs of five fragments and a destination: 240 rows over three
    // pages, with runs crossing every page boundary.
    let mut rows = Vec::new();
    for group in 0..40_i64 {
        let mut group_rows = run(1_000 + group * 10, T0 + group * 10_800_000, 5);
        group_rows[0].previous_unclosed = false;
        rows.extend(group_rows);
    }
    seed_imported(&store, &rows);
    store
        .record_drive_repair_index(SOURCE, VEHICLE, &index(rows.clone()), NOW + 200 * 3_600_000)
        .unwrap();
    store
        .attest_unedited_drive_repair_candidates(VEHICLE, &ids(&rows), NOW)
        .unwrap();
    let page = store.drive_repair_index_page(VEHICLE, None, 1_000).unwrap();
    assert_eq!(page.len(), 100, "pages never exceed the bound");
    let report = store.plan_drive_repairs(VEHICLE, NOW + 200 * 3_600_000).unwrap();
    assert_eq!(report.pages, 3);
    assert_eq!(report.planned_keys.len(), 40);
    assert_eq!(report.counts.candidates, 200);
    assert_eq!(report.counts.planned_fragments, 200);
}

/// REV-CX-RECHECK-T27 new P2: candidate evidence the prior Hub recorded
/// (e593e208: samples without `row_digest`) still reads after the upgrade,
/// with its stored digest, so a check plans before the next import.
#[test]
fn t27_r2_p2_existing_candidate_index_remains_readable_after_upgrade() {
    use sha2::{Digest, Sha256};
    #[derive(serde::Serialize)]
    struct PriorSample {
        position_id: i64,
        date_ms: i64,
        odometer_km: Option<f64>,
        speed_kmh: Option<i64>,
    }
    #[derive(serde::Serialize)]
    struct PriorInput {
        drive_id: i64,
        car_id: i64,
        start_ms: i64,
        end_ms: Option<i64>,
        distance_km: Option<f64>,
        duration_min: Option<i64>,
        sample_count: u32,
        first_sample: Option<PriorSample>,
        last_sample: Option<PriorSample>,
        previous_drive_id: Option<i64>,
        previous_unclosed: bool,
        next_drive_id: Option<i64>,
        gap_to_next: Option<GapEvidence>,
    }
    let prior_sample = |sample: Option<RepairSample>| {
        sample.map(|sample| PriorSample {
            position_id: sample.position_id,
            date_ms: sample.date_ms,
            odometer_km: sample.odometer_km,
            speed_kmh: sample.speed_kmh,
        })
    };
    let (_directory, store) = try_test_store().unwrap();
    let rows = run(10, T0, 3);
    seed_imported(&store, &rows);
    store
        .record_drive_repair_index(SOURCE, VEHICLE, &index(rows.clone()), NOW)
        .unwrap();
    let connection = raw(&store);
    for row in &rows {
        let json = serde_json::to_string(&PriorInput {
            drive_id: row.drive_id,
            car_id: row.car_id,
            start_ms: row.start_ms,
            end_ms: row.end_ms,
            distance_km: row.distance_km,
            duration_min: row.duration_min,
            sample_count: row.sample_count,
            first_sample: prior_sample(row.first_sample),
            last_sample: prior_sample(row.last_sample),
            previous_drive_id: row.previous_drive_id,
            previous_unclosed: row.previous_unclosed,
            next_drive_id: row.next_drive_id,
            gap_to_next: row.gap_to_next,
        })
        .unwrap();
        let mut hasher = Sha256::new();
        hasher.update(b"tesatlas-hub/drive-repair-input/v1\0");
        hasher.update(json.as_bytes());
        let digest: [u8; 32] = hasher.finalize().into();
        connection
            .execute(
                "UPDATE drive_repair_inputs SET evidence_json = ?3, input_digest = ?4
                  WHERE vehicle_id = ?1 AND drive_id = ?2",
                params![VEHICLE.to_string(), row.drive_id, json, digest.as_slice()],
            )
            .unwrap();
    }
    assert_eq!(ids(&store.drive_repair_index_page(VEHICLE, None, 100).expect("the prior rows read")), ids(&rows));
    assert_eq!(store.attest_unedited_drive_repair_candidates(VEHICLE, &ids(&rows), NOW).unwrap(), 4);
    let report = store.plan_drive_repairs(VEHICLE, NOW).expect("a check plans from the prior evidence");
    assert_eq!(report.planned_keys.len(), 1, "{:?}", report.counts);
}
