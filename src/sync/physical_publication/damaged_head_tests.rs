// SPDX-License-Identifier: AGPL-3.0-only

//! A missing or damaged pack of the current physical head stops neither an
//! import nor a hand-back: the head is restored from the same rows or replaced
//! by the next one.

use super::*;

#[derive(Debug, Clone, Copy)]
enum Damage {
    Flip,
    Truncate,
    Remove,
}

const DAMAGES: [Damage; 3] = [Damage::Flip, Damage::Truncate, Damage::Remove];

/// Damages the head's first pack and returns its path and original bytes.
fn damage_first_pack(
    store: &HubStore,
    head: &PendingPhysicalV3Admission,
    damage: Damage,
) -> (std::path::PathBuf, Vec<u8>) {
    let path = store.packs_dir().join("sha256").join(format!(
        "{}.sqlite.zst",
        head.manifest.chunks[0].sha256
    ));
    let original = std::fs::read(&path).expect("a pack of the head");
    match damage {
        Damage::Flip => {
            let mut bytes = original.clone();
            *bytes.last_mut().expect("a byte") ^= 1;
            std::fs::write(&path, bytes).expect("damage the pack");
        }
        Damage::Truncate => std::fs::write(&path, b"truncated").expect("truncate the pack"),
        Damage::Remove => std::fs::remove_file(&path).expect("remove the pack"),
    }
    (path, original)
}

/// The control head a client reads, with every pack of it hashed.
fn served_in_full(store: &HubStore, vehicle_id: Uuid) -> PendingPhysicalV3Admission {
    let served = store
        .pending_physical_v3_control_admission_for_vehicle(vehicle_id)
        .expect("the head is readable")
        .expect("a served head");
    assert_eq!(
        store
            .pending_physical_v3_admission_for_vehicle(vehicle_id)
            .expect("every pack verifies"),
        Some(served.clone())
    );
    assert_eq!(
        store.physical_v3_current_head_served(vehicle_id).expect("served"),
        Some(true)
    );
    served
}

#[tokio::test]
async fn new_rows_replace_a_head_with_a_damaged_pack() {
    for damage in DAMAGES {
        let temp = crate::private_tempdir().unwrap();
        let store = HubStore::initialize(temp.path().join("hub")).unwrap();
        let binding = registered_admission_binding(&store);
        let key = CursorKey::from_bytes([0x61; 32]);
        let first = publish_sealed_physical_v3_stage_at(
            &store,
            &key,
            binding.clone(),
            physical_stage(temp.path(), "first", &[10]),
            1_000,
        )
        .await
        .unwrap()
        .admission;
        damage_first_pack(&store, &first, damage);
        if !matches!(damage, Damage::Flip) {
            assert_eq!(
                store.physical_v3_current_head_served(binding.vehicle_id).unwrap(),
                Some(false),
                "{damage:?}: the next plan has to replace the head"
            );
            assert!(
                matches!(
                    store.physical_v3_intact_head_served(binding.vehicle_id),
                    Err(StoreError::PhysicalV3AdmissionConflict)
                ),
                "{damage:?}: a damaged head is no reason to undo the rows it holds"
            );
        }

        let next = publish_sealed_physical_v3_stage_at(
            &store,
            &key,
            binding.clone(),
            physical_stage(temp.path(), "next", &[10, 11]),
            2_000,
        )
        .await
        .unwrap_or_else(|error| panic!("{damage:?}: {error}"));
        assert_eq!(next.kind, PhysicalV3PublicationKind::Rotation, "{damage:?}");
        assert_eq!(next.admission.head_sequence, 2);
        assert_eq!(served_in_full(&store, binding.vehicle_id), next.admission);
        // The damaged head is gone, so nothing names the bad file any more.
        assert!(
            store
                .retained_physical_v3_admission_for_receipt_at(
                    binding.vehicle_id,
                    &first.receipt_id,
                    2_001,
                    false,
                )
                .unwrap()
                .is_none(),
            "{damage:?}: a damaged head is not kept for a rebase"
        );
        store
            .backup_to(&temp.path().join("backup"))
            .unwrap_or_else(|error| panic!("{damage:?}: a backup works again: {error}"));
    }
}

#[tokio::test]
async fn the_same_rows_restore_the_damaged_pack_of_their_head() {
    for damage in DAMAGES {
        let temp = crate::private_tempdir().unwrap();
        let store = HubStore::initialize(temp.path().join("hub")).unwrap();
        let binding = registered_admission_binding(&store);
        let key = CursorKey::from_bytes([0x62; 32]);
        let first = publish_sealed_physical_v3_stage_at(
            &store,
            &key,
            binding.clone(),
            physical_stage(temp.path(), "first", &[10]),
            1_000,
        )
        .await
        .unwrap()
        .admission;
        let (path, original) = damage_first_pack(&store, &first, damage);

        let again = publish_sealed_physical_v3_stage_at(
            &store,
            &key,
            binding.clone(),
            physical_stage(temp.path(), "again", &[10]),
            2_000,
        )
        .await
        .unwrap_or_else(|error| panic!("{damage:?}: {error}"));
        assert_eq!(again.kind, PhysicalV3PublicationKind::Unchanged, "{damage:?}");
        assert_eq!(again.admission, first, "clients keep the head they hold");
        assert_eq!(std::fs::read(&path).unwrap(), original, "{damage:?}");
        assert_eq!(served_in_full(&store, binding.vehicle_id), first);
    }
}

#[tokio::test]
async fn a_handback_restores_or_replaces_a_head_with_a_damaged_pack() {
    for damage in DAMAGES {
        for (updates, kind) in [
            (&[10][..], PhysicalV3PublicationKind::Unchanged),
            (&[10, 11][..], PhysicalV3PublicationKind::Rotation),
        ] {
            let temp = crate::private_tempdir().unwrap();
            let store = HubStore::initialize(temp.path().join("hub")).unwrap();
            let binding = registered_admission_binding(&store);
            let key = CursorKey::from_bytes([0x63; 32]);
            let first = publish_sealed_physical_v3_stage_at(
                &store,
                &key,
                binding.clone(),
                physical_stage(temp.path(), "first", &[10]),
                1_000,
            )
            .await
            .unwrap()
            .admission;
            damage_first_pack(&store, &first, damage);

            let stage = physical_stage(temp.path(), "handback", updates);
            let scratch = private_scratch(&store);
            let built = build_handback_head(&store, &key, binding.clone(), &stage, &scratch, 2_000)
                .unwrap_or_else(|error| panic!("{damage:?}: {error}"));
            stage.discard().unwrap();
            let gate = store.acquire_publication_gate().await.unwrap();
            let published = built
                .publish(&store, &gate, binding.vehicle_id, 2_000)
                .unwrap_or_else(|error| panic!("{damage:?}: {error}"));
            assert_eq!(published.kind, kind, "{damage:?}");
            if kind == PhysicalV3PublicationKind::Unchanged {
                assert_eq!(published.admission, first);
            }
            assert_eq!(served_in_full(&store, binding.vehicle_id), published.admission);
        }
    }
}

fn private_scratch(store: &HubStore) -> std::path::PathBuf {
    use std::os::unix::fs::DirBuilderExt;
    let staging = store.packs_dir().join(".staging");
    crate::hub_pack::ensure_private_staging_directory(&staging).unwrap();
    let scratch = staging.join(format!("handback-{}", Uuid::new_v4()));
    std::fs::DirBuilder::new().mode(0o700).create(&scratch).unwrap();
    scratch
}

#[tokio::test]
async fn a_handback_takes_over_the_stable_chunks_of_unchanged_months() {
    TEST_STABLE_CHUNKS.with(|enabled| enabled.set(Some(true)));
    let temp = crate::private_tempdir().unwrap();
    let store = HubStore::initialize(temp.path().join("hub")).unwrap();
    let binding = registered_admission_binding(&store);
    let key = CursorKey::from_bytes([0x64; 32]);
    publish_sealed_physical_v3_stage_at(
        &store,
        &key,
        binding.clone(),
        month_stage(temp.path(), "first", 6),
        1_000,
    )
    .await
    .unwrap();
    assert_eq!(store.physical_v3_stable_inputs(binding.vehicle_id).unwrap().len(), 6);

    let stage = month_stage(temp.path(), "second", 7);
    let scratch = private_scratch(&store);
    let built = build_handback_head(&store, &key, binding.clone(), &stage, &scratch, 2_000).unwrap();
    stage.discard().unwrap();
    let written = built
        .stable
        .as_ref()
        .expect("stable chunks")
        .chunks
        .iter()
        .filter(|chunk| chunk.path.starts_with(&scratch))
        .count();
    assert_eq!(written, 2, "only the roots chunk and the new month are built");
    let gate = store.acquire_publication_gate().await.unwrap();
    let published = built.publish(&store, &gate, binding.vehicle_id, 2_000).unwrap();
    // This reads every chunk, so none of the shared files was moved away.
    let chunks = store
        .physical_v3_stable_chunks(binding.vehicle_id, published.admission.snapshot_id)
        .unwrap()
        .expect("the new head has its stable chunks");
    assert_eq!(chunks.len(), 8);
    TEST_STABLE_CHUNKS.with(|enabled| enabled.set(None));
}

#[tokio::test]
async fn a_failed_stage_removal_changes_no_publication_outcome() {
    use crate::durability_fault::{DurabilityFaultPoint, inject};

    let temp = crate::private_tempdir().unwrap();
    let store = HubStore::initialize(temp.path().join("hub")).unwrap();
    let binding = registered_admission_binding(&store);
    let key = CursorKey::from_bytes([0x65; 32]);
    let first = {
        let _fault = inject(DurabilityFaultPoint::StageDiscardUnlink);
        publish_sealed_physical_v3_stage_at(
            &store,
            &key,
            binding.clone(),
            physical_stage(temp.path(), "first", &[10]),
            1_000,
        )
        .await
    }
    .expect("a published head is reported as published");
    assert_eq!(served_in_full(&store, binding.vehicle_id), first.admission);

    let foreign = ProjectionBinding { installation_id: Uuid::from_u128(7), ..binding };
    let refused = {
        let _fault = inject(DurabilityFaultPoint::StageDiscardUnlink);
        publish_sealed_physical_v3_stage_at(
            &store,
            &key,
            foreign,
            physical_stage(temp.path(), "foreign", &[10, 11]),
            2_000,
        )
        .await
    };
    assert!(
        matches!(
            refused,
            Err(SourceDbPhysicalPublicationError::Store(StoreError::PhysicalV3AdmissionInvalid))
        ),
        "the reason the head was not published is kept: {refused:?}"
    );
}
