// SPDX-License-Identifier: AGPL-3.0-only

//! When a wait begins: when the running service first notices it, never at a
//! time read back from the store.

use super::*;

const WEEK: i64 = 7 * 24 * HOUR;

/// The running service's own look between publications.
fn notice(fixture: &Fixture, now_ms: i64) {
    fixture.store.record_delivery_marks(None, now_ms).expect("marks");
}

/// Waiting at `since` and until the limit has passed, then stalled.
fn assert_stalls_after(fixture: &Fixture, since: i64) {
    assert_eq!(state(fixture).not_since_ms, Some(since));
    assert_eq!(check(fixture, since + DELIVERY_STALL_LIMIT_MS), (Delivery::Waiting, vec![]));
    assert_eq!(
        check(fixture, since + DELIVERY_STALL_LIMIT_MS + 1),
        (Delivery::Stalled, vec!["delivery_stalled"]),
    );
}

#[test]
fn a_session_sealed_hours_after_it_ended_waits_from_when_it_is_noticed() {
    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    publish_kept(&fixture, root.path(), "base", &base_history(), None);
    let _env = paired(&fixture);
    notice(&fixture, T - HOUR);
    collect(&fixture);
    let sealed_at = SEALED + 14 * HOUR;
    assert_eq!(state(&fixture), blocked("head_refused", None), "nothing has noticed it");
    assert_eq!(check(&fixture, sealed_at), (Delivery::Waiting, vec![]));

    notice(&fixture, sealed_at);
    assert_stalls_after(&fixture, sealed_at);
}

#[test]
fn a_pack_hidden_a_week_after_it_was_served_waits_first() {
    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    let head = publish_kept(&fixture, root.path(), "base", &base_history(), None);
    let _env = paired(&fixture);
    notice(&fixture, T);
    let pack = ProjectionPackWriter::new(fixture.store.packs_dir())
        .content_path(head.admission.manifest.chunks[0].sha256);
    std::fs::remove_file(&pack).expect("pack file");

    assert_eq!(check(&fixture, T + WEEK), (Delivery::Waiting, vec![]));
    notice(&fixture, T + WEEK);
    assert_stalls_after(&fixture, T + WEEK);
}

#[test]
fn a_car_never_published_waits_from_when_it_is_noticed() {
    let fixture = fixture();
    let _env = paired(&fixture);
    fixture.store.open().expect("catalogue")
        .execute("DELETE FROM sync_manifests", [])
        .expect("never published");
    fixture.store.open().expect("catalogue").execute(
        "INSERT INTO materialised_drives(vehicle_id, drive_id, car_id, drive_json)
         VALUES (?1, 900, ?2, ?3)",
        params![fixture.binding.vehicle_id.to_string(), CAR, format!(r#"{{"end_date_ms":{T}}}"#)],
    ).expect("closed drive");
    assert_eq!(state(&fixture), blocked("not_published", None));
    assert_eq!(check(&fixture, T + WEEK), (Delivery::Waiting, vec![]));
    notice(&fixture, T + WEEK);
    assert_stalls_after(&fixture, T + WEEK);
}

/// An import stores a charge that is still open, without an end. There is
/// nothing to deliver until it closes.
#[test]
fn a_charge_that_is_still_open_starts_no_wait() {
    let fixture = fixture();
    let _env = paired(&fixture);
    let vehicle = fixture.binding.vehicle_id;
    let db = fixture.store.open().expect("catalogue");
    db.execute("DELETE FROM sync_manifests", []).expect("never published");
    // The fixture's base holds one closed drive, which alone would be awaited.
    assert_eq!(db.execute("DELETE FROM materialised_drives", []).expect("no closed drive"), 1);
    db.execute(
        "INSERT INTO materialised_charges(vehicle_id, charge_id, car_id, charge_json)
         VALUES (?1, 900, ?2, '{\"end_date_ms\":null}')",
        params![vehicle.to_string(), CAR],
    ).expect("open charge");
    assert!(fixture.store.unpublished_cars_with_sessions().expect("cars").is_empty());
    notice(&fixture, T);
    assert_eq!(state(&fixture), FETCHABLE);
    assert_eq!(marks(&fixture), 0);
    assert_eq!(check(&fixture, T + WEEK), (Delivery::Ok, vec![]));

    db.execute(
        "UPDATE materialised_charges SET charge_json = ?1",
        params![format!(r#"{{"end_date_ms":{}}}"#, T + WEEK)],
    ).expect("closed");
    assert_eq!(fixture.store.unpublished_cars_with_sessions().expect("cars"), vec![vehicle]);
    notice(&fixture, T + WEEK);
    assert_stalls_after(&fixture, T + WEEK);
}

#[test]
fn a_wait_that_cannot_be_noted_stops_no_publication() {
    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    publish_kept(&fixture, root.path(), "base", &base_history(), None);
    collect(&fixture);
    fixture.store.open().expect("catalogue").execute_batch(
        "CREATE TRIGGER deny_delivery BEFORE INSERT ON hub_metadata
          WHEN NEW.key LIKE 'delivery_%' BEGIN SELECT RAISE(ABORT, 'denied'); END;",
    ).expect("trigger");
    assert_eq!(handback(&fixture), published(PhysicalV3PublicationKind::Rotation));
    assert!(state(&fixture).fetchable, "{:?}", state(&fixture));
}
