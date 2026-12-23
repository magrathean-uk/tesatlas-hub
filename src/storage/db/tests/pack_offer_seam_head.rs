// SPDX-License-Identifier: AGPL-3.0-only

//! A pack offer rechecks that the head is still served in the transaction that
//! records it: a hand-back that changes the coverage in between offers nothing.

use super::*;

const SOURCE: &str = "pack-offer-seam-head";

fn candidate(
    temporary: &std::path::Path,
    store: &HubStore,
    name: &str,
    chunks: u32,
    head_sequence: u64,
) -> crate::sync::physical_fragments::StagedPhysicalProjectionV3 {
    crate::sync::physical_fragments::tests::public_admission_candidate_fixture_for_source_and_sequence(
        &temporary.join(name),
        store,
        &CursorKey::from_bytes([31; 32]),
        chunks,
        SOURCE,
        head_sequence,
    )
    .1
}

/// Closes one more window with coverage of every vehicle, which changes the
/// closed-coverage digest the planned head was bound to.
fn close_window(store: &HubStore, seq: i64) {
    store
        .open()
        .expect("catalogue")
        .execute(
            "INSERT INTO collection_coverage(seq, grant_digest, opened_at_ms, closed_at_ms,
                                             gaps_json, vehicle_ends_json, sealed)
             VALUES(?1, 'grant', ?2, ?3, '[]', NULL, 'handback')",
            params![seq, seq * 10_000, seq * 10_000 + 5_000],
        )
        .expect("closed window");
}

/// A head planned with the closed coverage the store holds now: served.
fn planned_head(
    temporary: &std::path::Path,
    store: &HubStore,
    gate: &PublicationGate,
) -> PendingPhysicalV3Admission {
    close_window(store, 1);
    let head = store
        .stage_pending_physical_v3_admission(gate, candidate(temporary, store, "h", 2, 1))
        .expect("head");
    store
        .record_physical_v3_seam_planned(gate, head.vehicle_id, head.snapshot_id)
        .expect("planned with the coverage");
    assert!(store.physical_v3_admission_served(head.vehicle_id, head.snapshot_id).expect("served"));
    head
}

#[test]
fn offer_rechecks_coverage_after_selecting_a_seam_head() {
    let (temporary, store) = try_test_store().unwrap();
    let gate = store.try_acquire_publication_gate().unwrap();
    let head = planned_head(temporary.path(), &store, &gate);
    drop(gate);
    let device = |name| {
        let invite = store.create_pairing(name, 30_000, i64::MAX).unwrap();
        store
            .claim_pairing(invite.pairing_id, invite.secret(), name, 30_001)
            .unwrap()
            .device_id
    };
    let before = device("first");
    let after = device("second");
    let digest = head.manifest.chunks[0].sha256;
    let record = |device| {
        store
            .record_pack_offers_at(
                device,
                head.vehicle_id,
                &head.receipt_id,
                &[PackOffer {
                    digest,
                    kind: PackOfferKind::Physical,
                }],
                30_002,
            )
            .unwrap()
    };
    assert_eq!(record(before), PackOfferRecord::Recorded);
    assert!(
        store
            .physical_v3_admission_served(head.vehicle_id, head.snapshot_id)
            .unwrap()
    );
    close_window(&store, 2);
    assert!(
        !store
            .physical_v3_admission_served(head.vehicle_id, head.snapshot_id)
            .unwrap()
    );
    assert_eq!(record(after), PackOfferRecord::HeadMoved);
    let offered = |device| {
        store
            .offered_pack_for_digest_at(device, digest, 30_003)
            .unwrap()
            .is_some()
    };
    assert!(!offered(after));
    assert!(offered(before));
}

#[test]
fn a_failed_handback_after_the_offer_check_rolls_back_lease_and_bundle_selection() {
    let (temporary, store) = try_test_store().unwrap();
    let gate = store.try_acquire_publication_gate().unwrap();
    let head = planned_head(temporary.path(), &store, &gate);
    drop(gate);
    let invite = store.create_pairing("seam", 30_000, i64::MAX).unwrap();
    let device = store
        .claim_pairing(invite.pairing_id, invite.secret(), "seam", 30_001)
        .unwrap()
        .device_id;
    let digest = head.manifest.chunks[0].sha256;
    let record = || {
        store
            .record_response_offers_at(
                device,
                head.vehicle_id,
                OfferHead {
                    receipt_id: &head.receipt_id,
                    bootstrap: Some(BundleShape::HeadBound),
                },
                &[PackOffer {
                    digest,
                    kind: PackOfferKind::Physical,
                }],
                30_002,
            )
            .unwrap()
    };
    FAILED_HAND_BACK_BEFORE_OFFER_COMMIT.set(Some(2));
    let outcome = record();
    assert!(FAILED_HAND_BACK_BEFORE_OFFER_COMMIT.take().is_none());
    assert!(store.collection_coverage_unreconciled().unwrap());
    close_window(&store, 2);
    assert!(!store.collection_coverage_unreconciled().unwrap());
    assert_eq!(outcome, PackOfferRecord::HeadMoved);
    assert!(
        store
            .offered_pack_for_digest_at(device, digest, 30_003)
            .unwrap()
            .is_none()
    );
    assert!(
        recorded_bundle_shape(
            &store.open().unwrap(),
            device,
            head.vehicle_id,
            head.snapshot_id
        )
        .unwrap()
        .is_none()
    );
}
