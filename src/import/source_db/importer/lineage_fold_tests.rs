// SPDX-License-Identifier: AGPL-3.0-only

// A full sync history folded into a fresh base before an import: the
// "511 of 512 packs in use" refusal reproduced at small scale. A child module
// so it shares the import seam fixture.

use super::*;

/// What a client holds after applying every head of the served lineage.
fn client_of(store: &HubStore, vehicle_id: Uuid) -> Client {
    let mut client = Client::default();
    for (_, rows) in heads(store, vehicle_id) {
        client.apply(&rows);
    }
    client
}

/// One slot short of the lineage's ceiling, an import on a vehicle the Hub
/// has collected is refused as on the field Hub (used = limit - 1). Folding
/// the full lineage first leaves one fresh base that carries every row a
/// client held, the Hub's own drives included, and the same import then fits
/// under the same ceiling and keeps them.
#[test]
fn a_full_sync_history_is_folded_so_the_import_fits_and_keeps_the_hubs_rows() {
    let fixture = fixture();
    let vehicle_id = fixture.binding.vehicle_id;
    let (h1, h2) = collect(&fixture);
    let used = packs_in_use(&fixture);
    assert!(used > 1, "the Hub's collection added deltas to the base");
    let limit = used + 1;
    let projected = project_vehicle(&successor_history(), CAR).expect("projection");

    let refused = import_successor(&fixture, &projected, T + 3 * HOUR, limit)
        .expect_err("a full lineage refuses the import");
    assert!(
        matches!(
            refused,
            SourceDbImportError::ImportBaseReplacementRefused { used: reported, limit: ceiling }
                if reported == used && ceiling == limit
        ),
        "{refused:?}"
    );
    let held = client_of(&fixture.store, vehicle_id);
    assert!(held.drives.contains_key(&h1) && held.drives.contains_key(&h2));

    let folded = fold_full_lineage_before_import(
        &fixture.store,
        &fixture.gate,
        &fixture.cursor_key,
        vehicle_id,
        limit,
        crate::db::V2LineageRebaseLimits::default(),
    )
    .expect("fold");
    assert_eq!(folded, LineageFoldBeforeImport::Folded { before: used, after: 1 });
    let lineage = fixture
        .store
        .lineage_manifest_for_vehicle(vehicle_id)
        .expect("lineage")
        .expect("fresh base");
    assert!(lineage.deltas.is_empty(), "the fresh base has no deltas yet");
    assert_eq!(
        client_of(&fixture.store, vehicle_id),
        held,
        "a client bootstrapping the fresh base holds what the old lineage gave"
    );

    let published = import_successor(&fixture, &projected, T + 4 * HOUR, limit)
        .expect("the import fits on the fresh base under the same ceiling");
    assert!(packs_in_use(&fixture) <= limit);
    let after = fixture
        .store
        .lineage_manifest_for_vehicle(vehicle_id)
        .expect("lineage")
        .expect("lineage after the import");
    assert_eq!(after.base, lineage.base, "the import added deltas to the fresh base");
    assert_eq!(published.sequence, after.head_sequence);
    let drives = store_drives(&fixture.store, vehicle_id);
    assert!(drives.contains_key(&h1), "the Hub's window drive is kept");
    assert!(drives.contains_key(&12), "the import's new drive is stored");
    let client = client_of(&fixture.store, vehicle_id);
    client.assert_each_session_once("after the import on the fresh base");

    // The fold changes nothing about what the import does: the same Hub
    // collection and import on an unfolded lineage with room give the same
    // stored drives and positions and the same client mirror.
    let baseline = super::fixture();
    let baseline_vehicle = baseline.binding.vehicle_id;
    assert_eq!(collect(&baseline), (h1, h2));
    import_successor(&baseline, &projected, T + 4 * HOUR, ProtocolLimits::default().max_chunks)
        .expect("the import on a lineage with room");
    assert_eq!(drives, store_drives(&baseline.store, baseline_vehicle));
    assert_eq!(
        store_hub_positions(&fixture.store, vehicle_id),
        store_hub_positions(&baseline.store, baseline_vehicle)
    );
    assert_eq!(client, client_of(&baseline.store, baseline_vehicle));
}

/// A lineage with room is never folded, and neither is a full one whose
/// fresh base would not be smaller.
#[test]
fn a_lineage_with_room_or_no_smaller_fold_is_kept() {
    let fixture = fixture();
    let vehicle_id = fixture.binding.vehicle_id;
    collect(&fixture);
    let before = fixture.store.lineage_manifest_for_vehicle(vehicle_id).expect("lineage");
    let fold = |max_chunks| {
        fold_full_lineage_before_import(
            &fixture.store,
            &fixture.gate,
            &fixture.cursor_key,
            vehicle_id,
            max_chunks,
            crate::db::V2LineageRebaseLimits::default(),
        )
        .expect("fold step")
    };
    assert_eq!(fold(ProtocolLimits::default().max_chunks), LineageFoldBeforeImport::NotNeeded);
    assert_eq!(fixture.store.lineage_manifest_for_vehicle(vehicle_id).expect("lineage"), before);

    // Fold once, then ask again at the ceiling the fresh base already fills:
    // one pack cannot become fewer, so nothing changes.
    let used = packs_in_use(&fixture);
    assert!(matches!(fold(used + 1), LineageFoldBeforeImport::Folded { .. }));
    let folded = fixture.store.lineage_manifest_for_vehicle(vehicle_id).expect("lineage");
    let files = pack_files(&fixture.store);
    assert_eq!(fold(1), LineageFoldBeforeImport::Kept);
    assert_eq!(fixture.store.lineage_manifest_for_vehicle(vehicle_id).expect("lineage"), folded);
    assert_eq!(pack_files(&fixture.store), files, "the unused candidate was removed");
    let head = fixture.store.v2_head(vehicle_id).expect("head").expect("served head").2;
    assert!(
        fixture.store.v2_lineage_rebase_refused(vehicle_id, head).expect("request"),
        "the unfoldable head is recorded, so later imports skip the build"
    );
    assert_eq!(fold(1), LineageFoldBeforeImport::Kept);
}
