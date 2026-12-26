// SPDX-License-Identifier: AGPL-3.0-only

//! The running service notes when a car's wait to be fetched begins: at the
//! seal that starts it, and by its own look between seals. These tests need
//! the gate open, which macOS keeps shut. Synthetic data only.
#![cfg(not(target_os = "macos"))]

use uuid::Uuid;

use super::always_on::{always_on, hub_drive, seals};
use super::import_seam_coverage::{data_dir, raw, store_with_vehicles};
use super::support::{Rig, T0};
use crate::collection::window::Phase;
use crate::db::{DELIVERY_STALL_LIMIT_MS, HubStore};

const HOUR_MS: i64 = 60 * 60 * 1000;

#[test]
fn a_drive_sealed_hours_after_it_ended_waits_from_the_seal() {
    let rig = Rig::new();
    let (store, _a, b) = store_with_vehicles(&rig);
    let db = || raw(&data_dir(&rig));
    let vehicle: Uuid = b.parse().unwrap();
    let start = T0 * 1000;
    let hub = always_on(&rig);
    assert_eq!(hub.tick(), Ok(Phase::Open));

    hub_drive(&db(), &b, 1, start + 60_000, start + 100_000);
    rig.clock.advance(6 * 60 * 60);
    assert_eq!(hub.tick(), Ok(Phase::Open));
    assert!(hub.take_coverage_sealed());
    let sealed_at = start + 6 * HOUR_MS;
    let delivery = store.car_delivery(vehicle).expect("delivery");
    assert_eq!(delivery.not_since_ms, Some(sealed_at), "{delivery:?}");
    assert!(!delivery.stalled(sealed_at + DELIVERY_STALL_LIMIT_MS));
    assert!(delivery.stalled(sealed_at + DELIVERY_STALL_LIMIT_MS + 1));
}

#[test]
fn a_wait_that_cannot_be_noted_stops_no_seal_and_is_noted_by_a_later_look() {
    let rig = Rig::new();
    let (store, _a, b) = store_with_vehicles(&rig);
    let db = || raw(&data_dir(&rig));
    let vehicle: Uuid = b.parse().unwrap();
    let start = T0 * 1000;
    let hub = always_on(&rig);
    assert_eq!(hub.tick(), Ok(Phase::Open));
    db().execute_batch(
        "CREATE TRIGGER deny_delivery BEFORE INSERT ON hub_metadata
          WHEN NEW.key LIKE 'delivery_%' BEGIN SELECT RAISE(ABORT, 'denied'); END;",
    )
    .unwrap();

    hub_drive(&db(), &b, 1, start + 60_000, start + 100_000);
    rig.clock.advance(120);
    assert_eq!(hub.tick(), Ok(Phase::Open));
    assert!(hub.take_coverage_sealed());
    assert_eq!(seals(&db()).len(), 1);
    let since = |store: &HubStore| store.car_delivery(vehicle).expect("delivery").not_since_ms;
    assert_eq!(since(&store), None);

    db().execute_batch("DROP TRIGGER deny_delivery").unwrap();
    rig.clock.advance(5 * 60);
    assert_eq!(hub.tick(), Ok(Phase::Open));
    assert!(!hub.take_coverage_sealed(), "nothing new to seal");
    assert_eq!(since(&store), Some(start + (120 + 5 * 60) * 1000));
}

/// Two minutes after the first tick's look, the next periodic one is not due.
#[test]
fn a_seal_is_looked_at_before_the_next_periodic_look() {
    let rig = Rig::new();
    let (store, _a, b) = store_with_vehicles(&rig);
    let db = || raw(&data_dir(&rig));
    let vehicle: Uuid = b.parse().unwrap();
    let start = T0 * 1000;
    let hub = always_on(&rig);
    assert_eq!(hub.tick(), Ok(Phase::Open));

    hub_drive(&db(), &b, 1, start + 60_000, start + 100_000);
    rig.clock.advance(120);
    assert_eq!(hub.tick(), Ok(Phase::Open));
    assert!(hub.take_coverage_sealed());
    let delivery = store.car_delivery(vehicle).expect("delivery");
    assert_eq!(delivery.not_since_ms, Some(start + 120_000), "{delivery:?}");
}
