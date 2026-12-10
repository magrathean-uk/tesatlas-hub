// SPDX-License-Identifier: AGPL-3.0-only

//! Always-on collection (`[collector] mode = "always_on"`, Linux): no window
//! hands coverage back, so the always-on controller seals what the collector
//! stored, and the handback publication brings it to 1.4 clients without an
//! import. Synthetic data only.

use super::*;

use crate::collection::window::{
    EgressGate, ManualClock, ManualProbe, MemoryAnchor, NoHighWater, Phase, WindowConfig,
    WindowController, WindowDeps,
};
use std::sync::Arc;

/// An always-on controller on the fixture's data directory, its clock at T.
fn always_on_hub(fixture: &Fixture, host: &str) -> (WindowController, Arc<ManualClock>) {
    let clock = Arc::new(ManualClock::new(T / 1000));
    let data = fixture._temporary.path().to_path_buf();
    let hub = WindowController::start_always_on(
        WindowConfig {
            dir: data.join("window"),
            claim_path: data.join("claim/host-claim.lock"),
            host_id: host.to_owned(),
        },
        WindowDeps {
            clock: clock.clone(),
            anchor: Arc::new(MemoryAnchor::new()),
            probe: Arc::new(ManualProbe::new(0.0)),
            gate: EgressGate::new(clock.clone()),
            handback: Arc::new(NoHighWater),
        },
    );
    (hub, clock)
}

/// Whether the store still holds Hub position `id`.
fn position_stored(fixture: &Fixture, id: i64) -> bool {
    fixture
        .store
        .open()
        .unwrap()
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM materialised_positions WHERE vehicle_id = ?1 AND position_id = ?2)",
            params![fixture.binding.vehicle_id.to_string(), id],
            |row| row.get(0),
        )
        .unwrap()
}

/// Always-on collection (High 1 of the always-on review): with no window, no
/// import and no rebase request, a drive the collector closes reaches an
/// existing and a newly paired 1.4 client once the always-on controller seals
/// it. Before the seal the publication answers `Current` and the client is
/// told `no_op`: the defect the seal removes.
#[test]
fn always_on_seal_brings_a_collected_drive_to_1_4_clients() {
    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    publish_kept(&fixture, root.path(), "base", &base_history(), None);
    let env = paired(&fixture);
    let mut existing = PhysicalClient::bootstrap(&env, &fixture).expect("served after the import");
    assert_eq!(existing.mirror.drives.keys().copied().collect::<Vec<_>>(), vec![10]);
    assert_eq!(existing.sync(&env, &fixture), "no_op");

    // The Hub runs always-on collection from T on: no trust, grant or window.
    let (hub, clock) = always_on_hub(&fixture, "always-on-seal");
    assert_eq!(hub.tick(), Ok(Phase::Open));
    assert!(!hub.take_coverage_sealed(), "nothing collected yet, nothing sealed");

    // The collector closes a drive; the next check seals it and the
    // publication plans a head with it.
    let h1 = HUB_ID_BASE + 50;
    hub_rows(
        &fixture,
        &[(h1, T + 10 * MINUTE, T + 40 * MINUTE)],
        &[(HUB_ID_BASE + 50, h1, T + 20 * MINUTE)],
    );
    clock.advance(45 * 60);
    assert_eq!(hub.tick(), Ok(Phase::Open));
    assert!(hub.take_coverage_sealed(), "the closed drive is sealed");
    let (opened, closed, digest): (i64, i64, String) = fixture
        .store
        .open()
        .unwrap()
        .query_row(
            "SELECT opened_at_ms, closed_at_ms, grant_digest FROM collection_coverage
              WHERE seq >= ?1 AND sealed = 'handback'",
            [crate::db::ALWAYS_ON_COVERAGE_SEQ_BASE],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .expect("one always-on coverage row");
    assert_eq!((opened, closed, digest.as_str()), (T, T + 45 * MINUTE, "always-on"));
    assert_eq!(handback(&fixture), published(PhysicalV3PublicationKind::Rotation));
    assert_eq!(existing.sync(&env, &fixture), "physical_changed_set");
    assert_eq!(existing.mirror.drives.keys().copied().collect::<Vec<_>>(), vec![10, h1]);

    // A second drive, with the head now planned with the sealed coverage.
    // Unsealed, the publication answers Current and the phone is told
    // nothing changed: the defect of the review.
    let h2 = HUB_ID_BASE + 60;
    hub_rows(
        &fixture,
        &[(h2, T + HOUR, T + HOUR + 20 * MINUTE)],
        &[(HUB_ID_BASE + 60, h2, T + HOUR + 10 * MINUTE)],
    );
    assert_eq!(handback(&fixture), HandbackPhysicalOutcome::Current, "unsealed, the head stays current");
    assert_eq!(existing.sync(&env, &fixture), "no_op", "unsealed, the phone is told nothing changed");

    // The next check seals it; the next 1.4 request returns a changed set
    // with the drive and its position.
    clock.advance(45 * 60);
    assert_eq!(hub.tick(), Ok(Phase::Open));
    assert!(hub.take_coverage_sealed(), "the second drive is sealed");
    assert_eq!(handback(&fixture), published(PhysicalV3PublicationKind::Rotation));
    assert_eq!(existing.sync(&env, &fixture), "physical_changed_set");
    assert_eq!(existing.mirror.drives.keys().copied().collect::<Vec<_>>(), vec![10, h1, h2]);
    assert_eq!(
        existing.mirror.positions.get(&(HUB_ID_BASE + 60)),
        Some(&(Some(h2), T + HOUR + 10 * MINUTE))
    );
    // A phone paired after the seal gets the new head too.
    let newly = paired(&fixture);
    let fresh = PhysicalClient::bootstrap(&newly, &fixture).expect("new head served");
    assert_eq!(fresh.mirror, existing.mirror);

    // Nothing new: the next check seals nothing and the head stays current.
    clock.advance(10 * 60);
    assert_eq!(hub.tick(), Ok(Phase::Open));
    assert!(!hub.take_coverage_sealed());
    assert_eq!(handback(&fixture), HandbackPhysicalOutcome::Current);
    assert_eq!(existing.sync(&env, &fixture), "no_op");
}

/// H1 of the second always-on review, first recipe: a drive is sealed, then
/// the collector stores the next drive before the handback publication plans
/// the head. The publication must not remove the new drive's position (it is
/// outside coverage only because its seal is still to come); the next seal
/// brings it to the phone.
#[test]
fn always_on_handback_keeps_what_was_collected_after_the_seal() {
    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    publish_kept(&fixture, root.path(), "base", &base_history(), None);
    let env = paired(&fixture);
    let mut existing = PhysicalClient::bootstrap(&env, &fixture).expect("served after the import");
    let (hub, clock) = always_on_hub(&fixture, "always-on-late-drive");
    assert_eq!(hub.tick(), Ok(Phase::Open));

    let (h1, h2) = (HUB_ID_BASE + 50, HUB_ID_BASE + 60);
    hub_rows(&fixture, &[(h1, T + 10 * MINUTE, T + 40 * MINUTE)], &[(h1, h1, T + 20 * MINUTE)]);
    clock.advance(45 * 60);
    assert_eq!(hub.tick(), Ok(Phase::Open));
    assert!(hub.take_coverage_sealed(), "the first drive is sealed");
    // The next drive reaches the store before the publication runs.
    hub_rows(
        &fixture,
        &[(h2, T + 50 * MINUTE, T + 70 * MINUTE)],
        &[(h2, h2, T + 60 * MINUTE)],
    );
    assert!(position_stored(&fixture, h2));
    assert_eq!(handback(&fixture), published(PhysicalV3PublicationKind::Rotation));
    assert!(position_stored(&fixture, h2), "the handback removed a position the Hub collected");
    assert_eq!(existing.sync(&env, &fixture), "physical_changed_set");
    assert_eq!(existing.mirror.drives.keys().copied().collect::<Vec<_>>(), vec![10, h1]);

    clock.advance(45 * 60);
    assert_eq!(hub.tick(), Ok(Phase::Open));
    assert!(hub.take_coverage_sealed(), "the second drive is sealed");
    assert_eq!(handback(&fixture), published(PhysicalV3PublicationKind::Rotation));
    assert_eq!(existing.sync(&env, &fixture), "physical_changed_set");
    assert_eq!(existing.mirror.drives.keys().copied().collect::<Vec<_>>(), vec![10, h1, h2]);
    assert_eq!(existing.mirror.positions.get(&h2), Some(&(Some(h2), T + 60 * MINUTE)));
    let fresh = PhysicalClient::bootstrap(&paired(&fixture), &fixture).expect("new head served");
    assert_eq!(fresh.mirror, existing.mirror);
}

/// H1 of the second always-on review, second recipe: the controller reads
/// whole seconds, and a drive closed in that second has its last position a
/// moment past it. The seal must hold that position, or the handback removes
/// it as outside coverage.
#[test]
fn always_on_seal_holds_a_last_position_inside_the_sealing_second() {
    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    publish_kept(&fixture, root.path(), "base", &base_history(), None);
    let env = paired(&fixture);
    let mut existing = PhysicalClient::bootstrap(&env, &fixture).expect("served after the import");
    let (hub, clock) = always_on_hub(&fixture, "always-on-same-second");
    assert_eq!(hub.tick(), Ok(Phase::Open));

    let h1 = HUB_ID_BASE + 50;
    let last = T + 45 * MINUTE + 1;
    hub_rows(
        &fixture,
        &[(h1, T + 10 * MINUTE, last)],
        &[(h1, h1, T + 20 * MINUTE), (h1 + 1, h1, last)],
    );
    clock.advance(45 * 60);
    assert_eq!(hub.tick(), Ok(Phase::Open));
    assert!(hub.take_coverage_sealed());
    assert_eq!(handback(&fixture), published(PhysicalV3PublicationKind::Rotation));
    assert!(position_stored(&fixture, h1 + 1), "the handback removed the drive's last position");
    assert_eq!(existing.sync(&env, &fixture), "physical_changed_set");
    assert_eq!(existing.mirror.positions.get(&(h1 + 1)), Some(&(Some(h1), last)));
}
