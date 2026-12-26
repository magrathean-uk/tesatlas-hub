// SPDX-License-Identifier: AGPL-3.0-only

//! Whether a paired device can fetch a car's newest closed sessions, on the
//! states that stop it: a refused physical head (`Restates`, `Withheld`, a
//! publication still under way) and a full 1.x lineage.

use super::*;
use crate::db::{CarDelivery, DELIVERY_STALL_LIMIT_MS};
use crate::hub_pack::ProjectionPackWriter;
use std::path::Path;
use crate::runtime::recording_check::{self, Delivery};

#[path = "delivery_start_tests.rs"]
mod starts;

const RESTATES: &str = "plan_restates_import";
const NOT_PLANNED: &str = "head_not_planned";
/// The end of the first drive that [`collect`] seals.
const SEALED: i64 = T + 20 * MINUTE;
/// A pass after that drive.
const AFTER: i64 = T + 2 * HOUR;

fn state(fixture: &Fixture) -> CarDelivery {
    fixture.store.car_delivery(fixture.binding.vehicle_id).expect("delivery")
}

fn blocked(reason: &'static str, since: Option<i64>) -> CarDelivery {
    CarDelivery { fetchable: false, reason: Some(reason), not_since_ms: since }
}

const FETCHABLE: CarDelivery = CarDelivery { fetchable: true, reason: None, not_since_ms: None };

fn data_dir(fixture: &Fixture) -> std::path::PathBuf {
    fixture.store.database_path().parent().expect("data directory").to_path_buf()
}

fn queue_change(fixture: &Fixture, revision: i64) {
    fixture.store.open().expect("catalogue").execute(
        "INSERT INTO sync_mutations(vehicle_id, revision, entity, entity_id, car_id,
             operation, payload_json, published, claimed_until_ms)
         VALUES (?1, ?2, 'drive', 1, ?3, 'upsert', '{}', 0, 0)",
        params![fixture.binding.vehicle_id.to_string(), revision, CAR],
    ).expect("queued change");
}

fn v2_head_digest(fixture: &Fixture) -> Sha256Digest {
    fixture.store.v2_head(fixture.binding.vehicle_id).expect("head").expect("base").2
}

/// The outbox row of the car, claimed and failed as the replay does it.
fn fail_outbox(fixture: &Fixture, now_ms: i64) {
    fixture.store.open().expect("catalogue").execute(
        "INSERT INTO export_outbox(vehicle_id, dirty_revision, attempts, next_attempt_ms,
             claimed_until_ms, last_error) VALUES (?1, 1, 0, 0, 0, NULL)
         ON CONFLICT(vehicle_id) DO UPDATE SET next_attempt_ms = 0, claimed_until_ms = 0",
        params![fixture.binding.vehicle_id.to_string()],
    ).expect("outbox row");
    let claim = fixture.store.claim_export_outbox(now_ms).expect("claim").expect("due");
    fixture.store.fail_export_outbox(&claim, "publication_failed", now_ms).expect("failed");
}

fn pass_ended(fixture: &Fixture, refusal: Option<&'static str>, now_ms: i64) {
    let refusals: Vec<_> = refusal.map(|why| (fixture.binding.vehicle_id, why)).into_iter().collect();
    fixture.store.record_delivery_marks(Some(&refusals), now_ms).expect("marks");
}

fn marks(fixture: &Fixture) -> i64 {
    fixture.store.open().expect("catalogue").query_row(
        "SELECT COUNT(*) FROM hub_metadata WHERE key LIKE 'delivery_waiting:%'",
        [],
        |row| row.get(0),
    ).expect("marks")
}

/// `recording-check` on this Hub, as a continuous recorder, at `now_ms`.
fn check(fixture: &Fixture, now_ms: i64) -> (Delivery, Vec<&'static str>) {
    use std::os::unix::fs::PermissionsExt;
    let data = fixture.store.database_path().parent().expect("data directory").to_path_buf();
    let home = crate::private_tempdir().expect("config home");
    let path = home.path().join("config.toml");
    std::fs::write(
        &path,
        format!("data_dir = {data:?}\nbind = '127.0.0.1:18443'\n\n[collector]\ninterval_seconds = 300\n"),
    ).expect("config");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).expect("private");
    let mut config = crate::config::HubConfig::load(&path).expect("config");
    config.collector.mode = crate::config::CollectionMode::AlwaysOn;
    let report = recording_check::read(&fixture.store, &config, now_ms).expect("report");
    (report.delivery, report.delivery_reasons)
}

#[test]
fn a_published_head_is_fetchable_and_a_publication_under_way_only_waits() {
    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    publish_kept(&fixture, root.path(), "base", &base_history(), None);
    let _env = paired(&fixture);
    assert_eq!(state(&fixture), FETCHABLE);
    pass_ended(&fixture, None, T - HOUR);

    collect(&fixture);
    fixture.store.record_delivery_marks(None, AFTER - HOUR).expect("marks");
    assert_eq!(state(&fixture), blocked("head_refused", Some(AFTER - HOUR)), "not yet published");
    assert_eq!(check(&fixture, AFTER - HOUR), (Delivery::Waiting, vec![]));

    assert_eq!(handback(&fixture), published(PhysicalV3PublicationKind::Rotation));
    pass_ended(&fixture, None, AFTER);
    assert_eq!(state(&fixture), FETCHABLE);
    assert_eq!(marks(&fixture), 0);
    assert_eq!(check(&fixture, AFTER), (Delivery::Ok, vec![]));
}

#[test]
fn a_head_that_is_not_planned_is_marked_once_and_cleared_when_it_is_published() {
    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    publish_kept(&fixture, root.path(), "base", &base_history(), None);
    pass_ended(&fixture, None, T - HOUR);
    collect(&fixture);
    let vehicle = fixture.binding.vehicle_id;
    let kept = fixture.store.physical_v3_kept(vehicle).expect("kept").expect("record");
    let source = kept_source_path(&fixture.store, vehicle, &kept);
    let bytes = std::fs::read(&source).expect("kept source");
    std::fs::remove_file(&source).expect("remove");
    assert!(matches!(handback(&fixture), HandbackPhysicalOutcome::Withheld(_)));

    pass_ended(&fixture, Some(NOT_PLANNED), AFTER);
    pass_ended(&fixture, Some(NOT_PLANNED), AFTER + MINUTE);
    assert_eq!(state(&fixture), blocked(NOT_PLANNED, Some(AFTER)), "since the pass noticed");
    assert_eq!(check(&fixture, AFTER + DELIVERY_STALL_LIMIT_MS + 1).0, Delivery::NoPairedDevice);
    let _env = paired(&fixture);
    assert_eq!(check(&fixture, AFTER + DELIVERY_STALL_LIMIT_MS).0, Delivery::Waiting);
    assert_eq!(
        check(&fixture, AFTER + DELIVERY_STALL_LIMIT_MS + 1),
        (Delivery::Stalled, vec!["delivery_stalled"]),
    );

    std::fs::write(&source, bytes).expect("restore");
    assert_eq!(handback(&fixture), published(PhysicalV3PublicationKind::Rotation));
    pass_ended(&fixture, None, AFTER + HOUR);
    assert_eq!(state(&fixture), FETCHABLE);
    assert_eq!(marks(&fixture), 0);
}

/// The owner names a place where an imported drive began. The stored row then
/// differs from the frozen source copy, so every later plan restates it.
/// Returns the new place.
fn relabelled_imported_drive(fixture: &Fixture, root: &Path) -> i64 {
    let mut drives = base_history().drives;
    let mut imported = source_drive(11, T - 2 * HOUR, T - HOUR);
    imported.start_position_id = Some(1101);
    imported.end_position_id = Some(1102);
    drives.push(imported);
    let source = history(
        drives,
        vec![
            source_position(1101, Some(11), T - 2 * HOUR),
            source_position(1102, Some(11), T - HOUR),
        ],
    );
    publish_kept(fixture, root, "base", &base_history(), None);
    import_drives(fixture, root, "import", &source, T - 30 * MINUTE);
    pass_ended(fixture, None, T - 30 * MINUTE);
    let place = fixture.store.save_geofence(
        fixture.binding.vehicle_id,
        None,
        crate::source_db_projection::SourceDbGeofence {
            id: 0,
            name: "Synthetic".into(),
            latitude: Some(47.5),
            longitude: Some(19.0),
            radius_m: Some(200.0),
            billing_type: None,
            cost_per_unit: None,
            session_fee: None,
        },
        false,
    ).expect("geofence");
    let label: Option<String> = fixture.store.open().expect("catalogue").query_row(
        "SELECT json_extract(drive_json, '$.start_geofence') FROM materialised_drives
          WHERE vehicle_id = ?1 AND drive_id = 11",
        params![fixture.binding.vehicle_id.to_string()],
        |row| row.get(0),
    ).expect("imported drive");
    assert_eq!(label.as_deref(), Some("Synthetic"), "the imported drive was relabelled");
    collect(fixture);
    place.id
}

#[test]
fn a_geofence_on_an_imported_drive_leaves_the_head_refused_after_every_seal() {
    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    let place = relabelled_imported_drive(&fixture, root.path());
    assert_eq!(handback(&fixture), HandbackPhysicalOutcome::Restates);
    assert_eq!(handback(&fixture), HandbackPhysicalOutcome::Restates);
    pass_ended(&fixture, Some(RESTATES), AFTER);
    assert_eq!(state(&fixture), blocked(RESTATES, Some(AFTER)));

    // The imported drive had no place name, so deleting the new place restores it.
    fixture.store.delete_geofence(fixture.binding.vehicle_id, place).expect("delete");
    assert!(matches!(handback(&fixture), HandbackPhysicalOutcome::Published(_)));
    assert!(state(&fixture).fetchable, "{:?}", state(&fixture));
}

/// The refusal reaches the mark through the service's own pass.
#[test]
fn a_publication_pass_notes_why_a_head_was_not_planned() {
    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    relabelled_imported_drive(&fixture, root.path());
    let data = data_dir(&fixture);
    crate::legacy_owner_credentials::load_or_create_cursor_key(&data).expect("cursor key");
    let (store, vehicle) = (fixture.store.clone(), fixture.binding.vehicle_id);
    drop(fixture.gate);
    crate::runtime::operator::authority::publish_window_after_handback(&data);
    let delivery = store.car_delivery(vehicle).expect("delivery");
    assert_eq!(delivery.reason, Some(RESTATES));
    assert!(delivery.not_since_ms.is_some());
}

#[test]
fn a_full_lineage_with_queued_changes_is_not_fetchable() {
    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    publish_kept(&fixture, root.path(), "base", &base_history(), None);
    let vehicle = fixture.binding.vehicle_id;
    let head = fixture.store.v2_head(vehicle).expect("head").expect("base").2;
    fixture.store.request_v2_lineage_rebase(vehicle, head, "no_compaction_plan", T).expect("request");
    assert_eq!(state(&fixture), FETCHABLE, "nothing is queued");

    fixture.store.open().expect("catalogue").execute(
        "INSERT INTO sync_mutations(vehicle_id, revision, entity, entity_id, car_id,
             operation, payload_json, published, claimed_until_ms)
         VALUES (?1, 900001, 'drive', 1, ?2, 'upsert', '{}', 0, 0)",
        params![vehicle.to_string(), CAR],
    ).expect("queued change");
    pass_ended(&fixture, None, T);
    assert_eq!(state(&fixture), blocked("lineage_full", Some(T)));

    fixture.store.refuse_v2_lineage_rebase(vehicle, head, "oversized").expect("refused");
    pass_ended(&fixture, None, T + MINUTE);
    assert_eq!(state(&fixture), blocked("fresh_base_refused", Some(T)), "the same wait");
}

#[test]
fn a_publication_pass_marks_the_cars_it_leaves_blocked() {
    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    publish_kept(&fixture, root.path(), "base", &base_history(), None);
    let vehicle = fixture.binding.vehicle_id;
    let head = fixture.store.v2_head(vehicle).expect("head").expect("base").2;
    fixture.store.request_v2_lineage_rebase(vehicle, head, "no_compaction_plan", T).expect("request");
    fixture.store.open().expect("catalogue").execute(
        "INSERT INTO sync_mutations(vehicle_id, revision, entity, entity_id, car_id,
             operation, payload_json, published, claimed_until_ms)
         VALUES (?1, 900001, 'drive', 1, ?2, 'upsert', '{}', 0, 0)",
        params![vehicle.to_string(), CAR],
    ).expect("queued change");
    let data = fixture.store.database_path().parent().expect("data directory").to_path_buf();
    crate::runtime::operator::authority::publish_window_after_handback(&data);
    assert!(state(&fixture).not_since_ms.is_some(), "{:?}", state(&fixture));
}

/// Any other 1.x publication failure runs no hand-back pass: the failure itself
/// notes the wait, and a new observation that resets the error does not end it.
#[test]
fn a_publication_that_keeps_failing_is_not_fetchable() {
    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    publish_kept(&fixture, root.path(), "base", &base_history(), None);
    queue_change(&fixture, 900001);
    assert_eq!(state(&fixture), FETCHABLE, "queued, nothing has failed");

    fail_outbox(&fixture, T);
    assert_eq!(state(&fixture), blocked("publication_failed", Some(T)));
    fixture.store.open().expect("catalogue")
        .execute("UPDATE export_outbox SET last_error = NULL", [])
        .expect("as a new observation leaves it");
    assert_eq!(state(&fixture), blocked("publication_failed", Some(T)));
    fail_outbox(&fixture, T + MINUTE);
    assert_eq!(state(&fixture), blocked("publication_failed", Some(T)), "the same wait");
    pass_ended(&fixture, None, T + MINUTE);
    assert_eq!(state(&fixture), blocked("publication_failed", Some(T)));

    fixture.store.open().expect("catalogue")
        .execute("UPDATE sync_mutations SET published = 1", [])
        .expect("published");
    assert_eq!(state(&fixture), FETCHABLE);
}

/// No pass runs when a pack disappears: the service's own look notes it.
#[test]
fn a_missing_pack_stalls_without_a_publication_pass() {
    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    let head = publish_kept(&fixture, root.path(), "base", &base_history(), None);
    let _env = paired(&fixture);
    let pack = ProjectionPackWriter::new(fixture.store.packs_dir())
        .content_path(head.admission.manifest.chunks[0].sha256);
    std::fs::remove_file(&pack).expect("pack file");

    fixture.store.record_delivery_marks(None, AFTER).expect("marks");
    assert_eq!(state(&fixture), blocked("head_refused", Some(AFTER)));
    assert_eq!(check(&fixture, AFTER + DELIVERY_STALL_LIMIT_MS), (Delivery::Waiting, vec![]));
    assert_eq!(
        check(&fixture, AFTER + DELIVERY_STALL_LIMIT_MS + MINUTE),
        (Delivery::Stalled, vec!["delivery_stalled"]),
    );
    pass_ended(&fixture, None, AFTER + MINUTE);
    assert_eq!(state(&fixture), blocked("head_refused", Some(AFTER)), "a pass keeps the start");
}

#[test]
fn a_restored_pack_leaves_no_old_start_for_the_same_head() {
    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    let head = publish_kept(&fixture, root.path(), "base", &base_history(), None);
    let _env = paired(&fixture);
    let pack = ProjectionPackWriter::new(fixture.store.packs_dir())
        .content_path(head.admission.manifest.chunks[0].sha256);
    let bytes = std::fs::read(&pack).expect("pack file");
    std::fs::remove_file(&pack).expect("remove");
    pass_ended(&fixture, None, T + HOUR - MINUTE);
    std::fs::write(&pack, bytes).expect("restore");

    collect(&fixture);
    fixture.store.record_delivery_marks(None, T + HOUR).expect("marks");
    assert_eq!(state(&fixture), blocked("head_refused", Some(T + HOUR)));
    assert_eq!(check(&fixture, T + HOUR), (Delivery::Waiting, vec![]));
}

/// The 1.4 head and the 1.x history each keep their own start.
#[test]
fn a_drive_that_closes_does_not_restart_a_failing_publication() {
    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    publish_kept(&fixture, root.path(), "base", &base_history(), None);
    pass_ended(&fixture, None, T - HOUR);
    queue_change(&fixture, 900001);
    fail_outbox(&fixture, T);
    assert_eq!(state(&fixture), blocked("publication_failed", Some(T)));

    collect_unpublished(&fixture);
    assert_eq!(state(&fixture), blocked("publication_failed", Some(T)), "the older wait");
    fail_outbox(&fixture, T + MINUTE);
    assert_eq!(handback(&fixture), published(PhysicalV3PublicationKind::Rotation));
    pass_ended(&fixture, None, T + 2 * MINUTE);
    assert_eq!(state(&fixture), blocked("publication_failed", Some(T)));
}

/// The car's discovery row, as the collector's last account list left it.
fn discovered(fixture: &Fixture, received_at_ms: i64) {
    fixture.store.open().expect("catalogue").execute(
        "INSERT INTO current_observations(vehicle_id, record_type, observation_id, source_id,
             observed_at_ms, received_at_ms, payload_sha256, payload_json)
         SELECT vehicle_id, 'owner_api_discovery_v1', 900, source_id, ?2, ?2, zeroblob(32), '{}'
           FROM vehicles WHERE vehicle_id = ?1",
        params![fixture.binding.vehicle_id.to_string(), received_at_ms],
    ).expect("discovery");
}

fn closed_drive(fixture: &Fixture, end_ms: i64) {
    fixture.store.open().expect("catalogue").execute(
        "INSERT INTO materialised_drives(vehicle_id, drive_id, car_id, drive_json)
         VALUES (?1, 900, ?2, ?3)",
        params![fixture.binding.vehicle_id.to_string(), CAR, format!(r#"{{"end_date_ms":{end_ms}}}"#)],
    ).expect("closed drive");
}

fn full_lineage(fixture: &Fixture) {
    fixture.store
        .request_v2_lineage_rebase(fixture.binding.vehicle_id, v2_head_digest(fixture), "no_compaction_plan", T)
        .expect("request");
    queue_change(fixture, 900001);
}

/// A wait first noted by a slow clock moves at the next look. A stored
/// discovery is no floor for it.
#[test]
fn a_wait_noted_by_a_slow_clock_moves_at_the_next_look() {
    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    publish_kept(&fixture, root.path(), "base", &base_history(), None);
    let _env = paired(&fixture);
    discovered(&fixture, T - MINUTE);
    full_lineage(&fixture);
    pass_ended(&fixture, None, T - 30 * 24 * HOUR);
    assert_eq!(state(&fixture), blocked("lineage_full", Some(T - 30 * 24 * HOUR)));
    pass_ended(&fixture, None, T);
    assert_eq!(state(&fixture), blocked("lineage_full", Some(T)));
    assert_eq!(check(&fixture, T), (Delivery::Waiting, vec![]));
}

/// A drive closed while the clock ran ahead keeps its end. It is no floor.
#[test]
fn a_session_dated_ahead_does_not_postpone_a_wait() {
    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    publish_kept(&fixture, root.path(), "base", &base_history(), None);
    let _env = paired(&fixture);
    closed_drive(&fixture, T + 30 * 24 * HOUR);
    full_lineage(&fixture);
    pass_ended(&fixture, None, T);
    assert_eq!(state(&fixture), blocked("lineage_full", Some(T)));
}

/// A discovery stored while the clock ran ahead, and never replaced.
#[test]
fn a_discovery_dated_ahead_does_not_postpone_a_wait() {
    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    publish_kept(&fixture, root.path(), "base", &base_history(), None);
    let _env = paired(&fixture);
    discovered(&fixture, T + 30 * 24 * HOUR);
    full_lineage(&fixture);
    for look in 0..=19 {
        pass_ended(&fixture, None, T + look * 5 * MINUTE);
    }
    assert_eq!(state(&fixture), blocked("lineage_full", Some(T)));
    assert_eq!(
        check(&fixture, T + DELIVERY_STALL_LIMIT_MS + 1),
        (Delivery::Stalled, vec!["delivery_stalled"]),
    );
}

/// The Hub was off, or the clock was corrected, between two looks.
#[test]
fn time_that_nothing_observed_does_not_count() {
    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    publish_kept(&fixture, root.path(), "base", &base_history(), None);
    let _env = paired(&fixture);
    full_lineage(&fixture);
    pass_ended(&fixture, None, T);
    let back = T + 10 * HOUR;
    pass_ended(&fixture, None, back);
    assert_eq!(state(&fixture), blocked("lineage_full", Some(back)));
    assert_eq!(check(&fixture, back), (Delivery::Waiting, vec![]));
    // Time observed before a second gap still counts.
    pass_ended(&fixture, None, back + 10 * MINUTE);
    pass_ended(&fixture, None, back + 10 * HOUR);
    assert_eq!(state(&fixture), blocked("lineage_full", Some(back + 10 * HOUR - 10 * MINUTE)));
}

#[test]
fn looks_every_five_minutes_stall_on_time() {
    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    publish_kept(&fixture, root.path(), "base", &base_history(), None);
    let _env = paired(&fixture);
    full_lineage(&fixture);
    for look in 0..=19 {
        pass_ended(&fixture, None, T + look * 5 * MINUTE);
    }
    assert_eq!(state(&fixture), blocked("lineage_full", Some(T)));
    assert_eq!(
        check(&fixture, T + DELIVERY_STALL_LIMIT_MS + 1),
        (Delivery::Stalled, vec!["delivery_stalled"]),
    );
}

#[test]
fn a_pack_lost_under_a_refused_head_keeps_the_start() {
    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    let head = publish_kept(&fixture, root.path(), "base", &base_history(), None);
    let pack = ProjectionPackWriter::new(fixture.store.packs_dir())
        .content_path(head.admission.manifest.chunks[0].sha256);
    let bytes = std::fs::read(&pack).expect("pack file");
    collect(&fixture);
    pass_ended(&fixture, None, AFTER);
    std::fs::remove_file(&pack).expect("remove");
    pass_ended(&fixture, None, AFTER + 5 * MINUTE);
    assert_eq!(state(&fixture), blocked("head_refused", Some(AFTER)), "the pack is lost");
    std::fs::write(&pack, bytes).expect("restore");
    assert_eq!(state(&fixture), blocked("head_refused", Some(AFTER)), "read before a look");
    pass_ended(&fixture, None, AFTER + 10 * MINUTE);
    assert_eq!(state(&fixture), blocked("head_refused", Some(AFTER)), "the pack is back");
}

/// The pass stops at an error that is no refusal of the car's head.
#[test]
fn a_publication_pass_that_fails_notes_a_recorded_car_without_a_head() {
    let (fixture, _base) = window_only_fixture();
    let vehicle = fixture.binding.vehicle_id;
    fixture.store.open().expect("catalogue").execute_batch(
        "CREATE TRIGGER deny_car_key BEFORE INSERT ON hub_metadata
          WHEN NEW.key LIKE 'recorder_physical_car:%' BEGIN SELECT RAISE(ABORT, 'denied'); END;",
    ).expect("trigger");
    let data = data_dir(&fixture);
    crate::legacy_owner_credentials::load_or_create_cursor_key(&data).expect("cursor key");
    let store = fixture.store.clone();
    drop(fixture.gate);
    crate::runtime::operator::authority::publish_window_after_handback(&data);
    assert_eq!(store.physical_v3_current_head_served(vehicle).expect("head"), None);
    let delivery = store.car_delivery(vehicle).expect("delivery");
    assert_eq!(delivery.reason, Some(NOT_PLANNED), "{delivery:?}");
    let since = delivery.not_since_ms.expect("noted");
    assert!(!delivery.stalled(since + DELIVERY_STALL_LIMIT_MS));
    assert!(delivery.stalled(since + DELIVERY_STALL_LIMIT_MS + 1));
}

fn remove_files(directory: &Path) {
    for entry in std::fs::read_dir(directory).expect("directory") {
        let path = entry.expect("entry").path();
        if path.is_dir() {
            remove_files(&path);
        } else {
            std::fs::remove_file(path).expect("remove");
        }
    }
}

/// A pass that stops before it plans says nothing about a head that exists,
/// also when it is repeated, or runs after a restart.
#[test]
fn a_failed_pass_keeps_why_a_recorded_head_is_not_served() {
    let (fixture, _base) = window_only_fixture();
    let vehicle = fixture.binding.vehicle_id;
    // A car the Hub records itself has no kept stage: only the service's
    // hand-back plans its head.
    let (fixture, outcome) = split_handback(fixture, || {});
    assert!(matches!(outcome, HandbackPhysicalOutcome::Published(_)), "{outcome:?}");
    assert_eq!(fixture.store.physical_v3_current_head_served(vehicle).expect("head"), Some(true));
    assert!(fixture.store.recorder_physical_vehicles().expect("recorded").contains(&vehicle));
    remove_files(fixture.store.packs_dir());
    fixture.store.record_delivery_marks(None, AFTER).expect("marks");
    assert_eq!(state(&fixture), blocked("head_refused", Some(AFTER)));

    let failed = |store: &crate::db::HubStore, now_ms: i64| {
        store.record_delivery_marks_after_pass(None, false, now_ms).expect("marks");
    };
    failed(&fixture.store, AFTER + MINUTE);
    failed(&fixture.store, AFTER + 2 * MINUTE);
    assert_eq!(state(&fixture), blocked("head_refused", Some(AFTER)));
    let restarted = crate::db::HubStore::open_existing(data_dir(&fixture)).expect("store");
    failed(&restarted, AFTER + 3 * MINUTE);
    assert_eq!(state(&fixture), blocked("head_refused", Some(AFTER)));

    // What a pass that did plan said stays too.
    pass_ended(&fixture, Some(RESTATES), AFTER + 4 * MINUTE);
    failed(&restarted, AFTER + 5 * MINUTE);
    assert_eq!(state(&fixture), blocked(RESTATES, Some(AFTER)));
}

#[test]
fn a_car_without_a_head_is_unmarked_by_a_pass_that_does_not_refuse_it() {
    let fixture = fixture();
    let vehicle = fixture.binding.vehicle_id;
    collect(&fixture);
    fixture.store.open().expect("catalogue")
        .execute("UPDATE sync_mutations SET published = 1", [])
        .expect("nothing queued");
    assert_eq!(fixture.store.physical_v3_current_head_served(vehicle).expect("head"), None);
    pass_ended(&fixture, Some(NOT_PLANNED), AFTER);
    assert_eq!(state(&fixture), blocked(NOT_PLANNED, Some(AFTER)));
    // A pass that stopped before it looked keeps the wait.
    fixture.store.record_delivery_marks(None, AFTER + MINUTE).expect("marks");
    assert_eq!(state(&fixture), blocked(NOT_PLANNED, Some(AFTER)));
    pass_ended(&fixture, None, AFTER + HOUR);
    assert_eq!(state(&fixture), FETCHABLE);
    assert_eq!(marks(&fixture), 0);
}

#[test]
fn a_request_for_an_older_head_blocks_nothing() {
    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    publish_kept(&fixture, root.path(), "base", &base_history(), None);
    let older = Sha256Digest::of_bytes(b"an older head");
    fixture.store
        .request_v2_lineage_rebase(fixture.binding.vehicle_id, older, "no_compaction_plan", T)
        .expect("request");
    queue_change(&fixture, 900001);
    assert_eq!(state(&fixture), FETCHABLE);
    pass_ended(&fixture, None, T);
    assert_eq!(marks(&fixture), 0);
}

#[test]
fn a_clock_that_is_wrong_neither_ages_nor_freezes_a_wait() {
    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    publish_kept(&fixture, root.path(), "base", &base_history(), None);
    fixture.store
        .request_v2_lineage_rebase(fixture.binding.vehicle_id, v2_head_digest(&fixture), "no_compaction_plan", T)
        .expect("request");
    queue_change(&fixture, 900001);
    // Noted by a clock far ahead, then by the corrected one.
    pass_ended(&fixture, None, T + 30 * 24 * HOUR);
    pass_ended(&fixture, None, T);
    assert_eq!(state(&fixture), blocked("lineage_full", Some(T)));
    // Backwards, as after a start without a clock battery: the start moves
    // with the clock, and back again with it.
    pass_ended(&fixture, None, T - 12 * HOUR);
    assert_eq!(state(&fixture), blocked("lineage_full", Some(T - 12 * HOUR)));
    pass_ended(&fixture, None, T);
    assert_eq!(state(&fixture), blocked("lineage_full", Some(T)));
}

#[test]
fn an_import_that_frees_a_car_ends_its_wait() {
    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    publish_kept(&fixture, root.path(), "base", &base_history(), None);
    pass_ended(&fixture, None, T - HOUR);
    collect(&fixture);
    pass_ended(&fixture, None, AFTER);
    assert_eq!(state(&fixture), blocked("head_refused", Some(AFTER)));
    import_drives(&fixture, root.path(), "again", &base_history(), AFTER + MINUTE);
    assert!(state(&fixture).fetchable, "{:?}", state(&fixture));
    assert_eq!(marks(&fixture), 0, "no pass has run since");
}

#[test]
fn without_a_paired_device_an_unreadable_car_fails_nothing() {
    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    publish_kept(&fixture, root.path(), "base", &base_history(), None);
    fixture.store.open().expect("catalogue")
        .execute("UPDATE pending_physical_v3_admissions SET manifest_json = x'0000'", [])
        .expect("damaged");
    assert!(fixture.store.car_delivery(fixture.binding.vehicle_id).is_err());
    assert_eq!(check(&fixture, T), (Delivery::NoPairedDevice, vec![]));
    let _env = paired(&fixture);
    assert_eq!(check(&fixture, T), (Delivery::Unknown, vec!["delivery_unreadable"]));
}
