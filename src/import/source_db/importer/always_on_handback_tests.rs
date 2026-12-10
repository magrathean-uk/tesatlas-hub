// SPDX-License-Identifier: AGPL-3.0-only

//! Always-on collection (`[collector] mode = "always_on"`, Linux): no window
//! hands coverage back, so the always-on controller seals what the collector
//! stored, and the handback publication brings it to 1.4 clients without an
//! import. Synthetic data only.

use super::*;

/// Always-on collection (High 1 of the always-on review): with no window, no
/// import and no rebase request, a drive the collector closes reaches an
/// existing and a newly paired 1.4 client once the always-on controller seals
/// it. Before the seal the publication answers `Current` and the client is
/// told `no_op`: the defect the seal removes.
#[test]
fn always_on_seal_brings_a_collected_drive_to_1_4_clients() {
    use crate::collection::window::{
        EgressGate, ManualClock, ManualProbe, MemoryAnchor, NoHighWater, Phase, WindowConfig,
        WindowController, WindowDeps,
    };
    use std::sync::Arc;
    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    publish_kept(&fixture, root.path(), "base", &base_history(), None);
    let env = paired(&fixture);
    let mut existing = PhysicalClient::bootstrap(&env, &fixture).expect("served after the import");
    assert_eq!(existing.mirror.drives.keys().copied().collect::<Vec<_>>(), vec![10]);
    assert_eq!(existing.sync(&env, &fixture), "no_op");

    // The Hub runs always-on collection from T on: no trust, grant or window.
    let clock = Arc::new(ManualClock::new(T / 1000));
    let data = fixture._temporary.path().to_path_buf();
    let hub = WindowController::start_always_on(
        WindowConfig {
            dir: data.join("window"),
            claim_path: data.join("claim/host-claim.lock"),
            host_id: "always-on-seal".to_owned(),
        },
        WindowDeps {
            clock: clock.clone(),
            anchor: Arc::new(MemoryAnchor::new()),
            probe: Arc::new(ManualProbe::new(0.0)),
            gate: EgressGate::new(clock.clone()),
            handback: Arc::new(NoHighWater),
        },
    );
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
              WHERE seq >= ?1",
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
