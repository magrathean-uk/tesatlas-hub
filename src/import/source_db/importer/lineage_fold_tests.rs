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

/// The full import's loop: a capacity refusal folds the lineage and runs the
/// pass once more; a second refusal stands; a lineage that does not fold
/// keeps the refusal without a second pass.
#[test]
fn a_full_imports_capacity_refusal_folds_once_and_runs_the_pass_again() {
    let fixture = fixture();
    let vehicle_id = fixture.binding.vehicle_id;
    collect(&fixture);
    let used = packs_in_use(&fixture);
    // The loop takes the publication gate itself, as the importer does.
    let Fixture { _temporary, store, cursor_key, gate, .. } = fixture;
    drop(gate);
    let packs_in_use = |store: &HubStore| {
        let lineage = store.lineage_manifest_for_vehicle(vehicle_id).expect("lineage").expect("lineage");
        lineage.base.packs.len() + lineage.deltas.len()
    };
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().expect("runtime");
    let passes = std::cell::Cell::new(0);
    let refused_once = async |_| {
        passes.set(passes.get() + 1);
        if passes.get() == 1 {
            Ok(ImportPass::CapacityRefused { vehicle_id, used, limit: used + 1 })
        } else {
            Err(SourceDbImportError::HistoryRefreshTimedOut)
        }
    };
    let second = runtime.block_on(import_passes_with_capacity_fold(
        &store,
        &cursor_key,
        SourceDbMigrationProgressReporter::default(),
        refused_once,
    ));
    assert!(matches!(second, Err(SourceDbImportError::HistoryRefreshTimedOut)), "{second:?}");
    assert_eq!(passes.get(), 2, "the pass ran again after the fold");
    assert_eq!(packs_in_use(&store), 1, "the lineage was folded between the passes");

    // Refused again on the fresh base: the refusal stands, no third pass.
    passes.set(0);
    let always_refused = async |_| {
        passes.set(passes.get() + 1);
        Ok(ImportPass::CapacityRefused { vehicle_id, used: 1, limit: 1 })
    };
    let stands = runtime.block_on(import_passes_with_capacity_fold(
        &store,
        &cursor_key,
        SourceDbMigrationProgressReporter::default(),
        always_refused,
    ));
    assert!(matches!(stands, Err(SourceDbImportError::ImportBaseReplacementRefused { used: 1, limit: 1 })), "{stands:?}");
    assert_eq!(passes.get(), 1, "a single-pack lineage does not fold, so the pass does not run again");
}

/// What [`route_capacity_refusal`] made of a refusal: the original refusal,
/// `TooManyChanges`, or a full import's request to fold and run again.
fn capacity_route(fixture: &Fixture, used: usize, limit: usize, bounded_refresh: bool) -> String {
    match route_capacity_refusal(&fixture.store, fixture.binding.vehicle_id, used, limit, bounded_refresh) {
        Ok(ImportPass::CapacityRefused { vehicle_id, used: u, limit: l }) => {
            assert_eq!((vehicle_id, u, l), (fixture.binding.vehicle_id, used, limit));
            "fold and run again".to_owned()
        }
        Ok(ImportPass::Captured(_)) => panic!("a refusal captured an import"),
        Err(SourceDbImportError::Direct(SourceDbDirectError::HistoryCheckpointRequired(
            HistoryRefreshLimit::TooManyChanges,
        ))) => "too many changes".to_owned(),
        Err(SourceDbImportError::ImportBaseReplacementRefused { used: u, limit: l }) => {
            assert_eq!((u, l), (used, limit));
            "refused".to_owned()
        }
        Err(other) => panic!("unexpected route {other:?}"),
    }
}

/// H2 (review of 10 December 2026): a lineage below the fold trigger can
/// still be refused, as a 503-pack lineage of 512 is when its import needs
/// ten batches (503 + 10 > 512, 503 < 504). The trigger does not fire, so the
/// full import's refusal itself folds the lineage and the import runs again
/// on the fresh base, where it fits. At fixture scale: the trigger at the
/// protocol's ceiling does not fire on this lineage, the import is refused
/// at a ceiling it does not fit, and the refusal's fold lets it through.
#[test]
fn a_capacity_refusal_below_the_fold_trigger_folds_and_the_import_runs_again() {
    // The reviewer's numbers: below the trigger, yet ten batches do not fit.
    let ceiling = ProtocolLimits::default().max_chunks;
    assert_eq!(ceiling, 512);
    assert!(503 < lineage_fold_trigger(ceiling) && 503 + 10 > ceiling);

    let fixture = fixture();
    let vehicle_id = fixture.binding.vehicle_id;
    let (h1, h2) = collect(&fixture);
    let held = client_of(&fixture.store, vehicle_id);
    let held_before = |drive: &i64| held.drives.contains_key(drive);
    let used = packs_in_use(&fixture);
    assert!(used < lineage_fold_trigger(ceiling));
    assert_eq!(
        fold_full_lineage_before_import(
            &fixture.store,
            &fixture.gate,
            &fixture.cursor_key,
            vehicle_id,
            ceiling,
            crate::db::V2LineageRebaseLimits::default(),
        )
        .expect("fold step"),
        LineageFoldBeforeImport::NotNeeded,
        "below the trigger the step before the import does not fold"
    );
    let limit = used + 1;
    let projected = project_vehicle(&successor_history(), CAR).expect("projection");
    let refused = import_successor(&fixture, &projected, T + 3 * HOUR, limit).expect_err("the import does not fit");
    assert!(matches!(refused, SourceDbImportError::ImportBaseReplacementRefused { .. }), "{refused:?}");
    // At the reviewer's numbers too, the full import's refusal on a foldable
    // lineage asks for the fold rather than standing.
    assert_eq!(capacity_route(&fixture, 503, ceiling, false), "fold and run again");
    assert_eq!(capacity_route(&fixture, used, limit, false), "fold and run again");

    let folded = fold_lineage_after_capacity_refusal(&fixture.store, &fixture.gate, &fixture.cursor_key, vehicle_id)
        .expect("fold after the refusal");
    assert_eq!(folded, LineageFoldBeforeImport::Folded { before: used, after: 1 });
    import_successor(&fixture, &projected, T + 4 * HOUR, limit).expect("the import runs again and fits");
    let drives = store_drives(&fixture.store, vehicle_id);
    assert!(drives.contains_key(&h1) && drives.contains_key(&12));
    assert!(held_before(&h2), "the Hub's drives were served before the fold");
    client_of(&fixture.store, vehicle_id).assert_each_session_once("after the import that ran again");
}

/// H3 (review of 10 December 2026): a bounded history refresh never folds,
/// so its capacity refusal on a foldable lineage is `TooManyChanges`, which
/// routes to the full rebuild that folds, not `ImportFailed`. Both of the
/// reviewer's cases: a full lineage (512 of 512, no slot left) and one slot
/// short (511 of 512 with a two-batch change); and the rebuild's full import
/// then fits after its fold.
#[test]
fn a_bounded_refresh_capacity_refusal_on_a_foldable_lineage_goes_to_the_full_rebuild() {
    use crate::runtime::history_refresh::HistoryRefreshReason;
    assert!(HistoryRefreshReason::TooManyChanges.routes_to_full_rebuild());
    assert!(!HistoryRefreshReason::ImportFailed.routes_to_full_rebuild());
    let ceiling = ProtocolLimits::default().max_chunks;
    for (label, slots) in [("512 of 512", 0usize), ("511 of 512", 1)] {
        let fixture = fixture();
        let vehicle_id = fixture.binding.vehicle_id;
        collect(&fixture);
        let used = packs_in_use(&fixture);
        let limit = used + slots;
        let projected = project_vehicle(&successor_history(), CAR).expect("projection");
        let refused = import_successor(&fixture, &projected, T + 3 * HOUR, limit)
            .expect_err("a change of two or more batches does not fit");
        assert!(
            matches!(refused, SourceDbImportError::ImportBaseReplacementRefused { used: u, limit: l } if u == used && l == limit),
            "{label}: {refused:?}"
        );
        assert_eq!(capacity_route(&fixture, used, limit, true), "too many changes", "{label}");
        assert_eq!(capacity_route(&fixture, ceiling - slots, ceiling, true), "too many changes", "{label}");

        // The rebuild's full import: refused, folded, run again.
        assert_eq!(capacity_route(&fixture, used, limit, false), "fold and run again", "{label}");
        assert!(matches!(
            fold_lineage_after_capacity_refusal(&fixture.store, &fixture.gate, &fixture.cursor_key, vehicle_id)
                .expect("fold"),
            LineageFoldBeforeImport::Folded { .. }
        ));
        import_successor(&fixture, &projected, T + 4 * HOUR, used + 1).expect("the rebuild's import fits after the fold");

        // A lineage that cannot fold keeps the plain refusal on both paths.
        let single = super::fixture();
        assert_eq!(capacity_route(&single, 1, 1, true), "refused", "{label}: an unfolded base of one pack");
    }
}
