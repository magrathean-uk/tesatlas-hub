// SPDX-License-Identifier: AGPL-3.0-only

// A full sync history folded into a fresh base before an import: the
// "511 of 512 packs in use" refusal reproduced at small scale. A child module
// so it shares the import seam fixture.

use super::design_later_60::{assert_routes_agree, commit_captured_import};
use super::seam_physical_route::{history_stage, publish_physical};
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
    assert!(!fixture.store.v2_live_delta_history(&fixture.gate, vehicle_id).expect("live history"));
    assert!(live_heads(&fixture.store, vehicle_id).is_empty());
    let (h1, h2) = collect(&fixture);
    assert!(!live_heads(&fixture.store, vehicle_id).is_empty(), "collection published a live span");
    assert!(fixture.store.v2_live_delta_history(&fixture.gate, vehicle_id).expect("live history"));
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
        "full base must report the used slots and limit"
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
    assert!(live_heads(&fixture.store, vehicle_id).is_empty(), "the fold removed the live spans");
    assert!(fixture.store.v2_live_delta_history(&fixture.gate, vehicle_id).expect("folded live history"));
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

    assert!(live_heads(&fixture.store, vehicle_id).is_empty(), "the fold removed the live spans");
    let Fixture { _temporary, store, gate, .. } = fixture;
    drop(gate);
    drop(store);
    let restarted = HubStore::initialize(_temporary.path()).expect("restart store");
    let gate = restarted.try_acquire_publication_gate().expect("restart gate");
    assert!(live_heads(&restarted, vehicle_id).is_empty(), "restart did not restore the spans");
    assert!(restarted.v2_live_delta_history(&gate, vehicle_id).expect("live history after restart"));
}

/// The full import's loop: a capacity refusal folds the lineage and lets
/// the pass run once more; a second refusal in the same import stands; a
/// lineage that does not fold keeps the refusal without a second pass.
#[test]
fn a_full_imports_capacity_refusal_folds_once_and_runs_the_pass_again() {
    let fixture = fixture();
    let vehicle_id = fixture.binding.vehicle_id;
    collect(&fixture);
    let used = packs_in_use(&fixture);
    let step = |used, limit, folded: &mut bool| {
        fold_once_after_capacity_refusal(
            &fixture.store,
            &fixture.gate,
            &fixture.cursor_key,
            vehicle_id,
            used,
            limit,
            folded,
        )
    };
    let mut folded = false;
    step(used, used + 1, &mut folded).expect("the first refusal folds and the pass runs again");
    assert!(folded);
    assert_eq!(packs_in_use(&fixture), 1, "the lineage was folded between the passes");
    let again = step(1, 2, &mut folded).expect_err("a second refusal in the same import stands");
    assert!(matches!(again, SourceDbImportError::ImportBaseReplacementRefused { used: 1, limit: 2 }), "{again:?}");

    // A new import on the single-pack lineage: nothing to fold, so the
    // refusal stands at once.
    let mut folded = false;
    let stands = step(1, 1, &mut folded).expect_err("a single pack does not fold");
    assert!(matches!(stands, SourceDbImportError::ImportBaseReplacementRefused { used: 1, limit: 1 }), "{stands:?}");
    assert!(!folded);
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
        Ok(ImportPass::ChangeAtFoldTrigger) => panic!("a capacity refusal needs its own retry"),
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
    assert!(matches!(refused, SourceDbImportError::ImportBaseReplacementRefused { .. }), "expected a full base before folding");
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
            "{label} must report the used slots and limit"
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

/// The newest reviewed source set this build no longer imports from.
fn earlier_source_set() -> crate::source_db_schema::ReviewedSourceSet {
    *crate::source_db_schema::REVIEWED_SOURCE_SETS
        .iter()
        .find(|set| !set.is_current())
        .expect("an earlier reviewed source")
}

/// The pending intent, which must be recorded.
fn pending_intent(fixture: &Fixture) -> crate::db::ImportPublicationIntent {
    pending_intent_of(&fixture.store, fixture.binding.vehicle_id)
}

fn pending_intent_of(store: &HubStore, vehicle_id: Uuid) -> crate::db::ImportPublicationIntent {
    store
        .import_publication_intent(vehicle_id)
        .expect("intent lookup")
        .expect("a pending publication")
}

fn put_metadata(store: &HubStore, key: &str, value: &str) {
    store
        .open()
        .expect("catalogue")
        .execute("UPDATE hub_metadata SET value = ?2 WHERE key = ?1", params![key, value])
        .map(|changed| assert_eq!(changed, 1, "{key}"))
        .expect("metadata");
}

fn put_intent(store: &HubStore, vehicle_id: Uuid, intent: &crate::db::ImportPublicationIntent) {
    put_metadata(
        store,
        &format!("import_publication_intent:{vehicle_id}"),
        &serde_json::to_string(intent).expect("intent JSON"),
    );
}

fn captured_updates_path(store: &HubStore, vehicle_id: Uuid) -> std::path::PathBuf {
    let generation = pending_intent_of(store, vehicle_id).kept.archive.expect("archive").generation;
    import_publication_dir(store).join(import_publication_updates_name(vehicle_id, generation))
}

/// Rewrites the pending capture as an import that read `set` left it: only
/// the reviewed source it names, and the digest its intent records, change.
fn repin_capture(store: &HubStore, vehicle_id: Uuid, set: &crate::source_db_schema::ReviewedSourceSet) {
    let mut intent = pending_intent_of(store, vehicle_id);
    let path = captured_updates_path(store, vehicle_id);
    let mut facts: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&path).expect("facts")).expect("facts JSON");
    facts["pinned_source_revision"] = set.source_revision.into();
    facts["pinned_migration_set_sha256"] = set.migration_set_sha256.into();
    facts["observed_migration_count"] = set.migration_count.into();
    for version in [
        "observed_migration_version",
        "minimum_supported_migration_version",
        "maximum_validated_migration_version",
    ] {
        facts[version] = set.newest_migration.into();
    }
    let bytes = serde_json::to_vec(&facts).expect("facts bytes");
    std::fs::write(&path, &bytes).expect("rewrite the facts");
    intent.updates = Sha256Digest::of_bytes(&bytes).to_string();
    put_intent(store, vehicle_id, &intent);
}

/// A Hub that collected the vehicle, then committed an import whose
/// publication never finished, reopened by a build with a newer source pin.
fn interrupted_under_an_earlier_source(root: &std::path::Path) -> Fixture {
    let fixture = fixture();
    publish_physical(&fixture, history_stage(root, "base", &base_history()), None)
        .expect("base head")
        .expect("served base");
    collect(&fixture);
    let (_, stage, _) =
        commit_captured_import(&fixture, root, "earlier", &successor_history(), T + 3 * HOUR);
    drop(stage);
    repin_capture(&fixture.store, fixture.binding.vehicle_id, &earlier_source_set());
    restart(fixture)
}

fn restart(fixture: Fixture) -> Fixture {
    let Fixture { _temporary, store, binding, car, gate, cursor_key } = fixture;
    drop(gate);
    drop(store);
    let store = HubStore::initialize(_temporary.path()).expect("reopen the store");
    let gate = store.try_acquire_publication_gate().expect("reopened gate");
    Fixture { _temporary, store, binding, car, gate, cursor_key }
}

/// The start of the next import leaves the publication pending: this build
/// cannot finish it.
fn assert_still_refused(fixture: &Fixture, at: &str) {
    let outcomes = resume_import_publications(&fixture.store, &fixture.cursor_key, &fixture.gate).expect("resume");
    let [(vehicle, ImportPublicationOutcome::Refused(reason))] = outcomes.as_slice() else {
        panic!("{at}: the earlier capture is refused: {outcomes:?}");
    };
    assert_eq!(*vehicle, fixture.binding.vehicle_id);
    assert!(reason.contains("another reviewed source"), "{at}: {reason}");
    assert_eq!(
        fixture.store.physical_v3_current_head_served(*vehicle).expect("physical head"),
        Some(false),
        "{at}: only a new import makes the physical head ready"
    );
}

/// The pending publication's record, its capture files and the vehicle's
/// import revision: what a fold must not touch.
#[derive(Debug, PartialEq)]
struct Pending {
    intent: crate::db::ImportPublicationIntent,
    revision: Option<crate::db::PhysicalV3ImportRevision>,
    files: BTreeMap<std::path::PathBuf, Vec<u8>>,
}

fn pending(fixture: &Fixture) -> Pending {
    let directory = import_publication_dir(&fixture.store);
    Pending {
        intent: pending_intent(fixture),
        revision: fixture
            .store
            .physical_v3_import_revision(fixture.binding.vehicle_id)
            .expect("revision"),
        files: pack_files(&fixture.store)
            .into_iter()
            .filter(|path| path.starts_with(&directory))
            .map(|path| {
                let bytes = std::fs::read(&path).expect("capture file");
                (path, bytes)
            })
            .collect(),
    }
}

fn fold_after_refusal(fixture: &Fixture) -> LineageFoldBeforeImport {
    fold_lineage_after_capacity_refusal(
        &fixture.store,
        &fixture.gate,
        &fixture.cursor_key,
        fixture.binding.vehicle_id,
    )
    .expect("fold step")
}

/// [`successor_history`] with one more drive, as the source has it by the
/// time of the fresh import.
fn later_history() -> SourceDbHistory {
    let mut history = successor_history();
    history.drives.push(source_drive(14, T + 5 * HOUR, T + 5 * HOUR + 10 * MINUTE));
    history.positions.push(source_position(1401, Some(14), T + 5 * HOUR + 5 * MINUTE));
    history
}

/// Issue #501: an import committed under the previous recorder release and
/// was interrupted before its physical head. After the upgrade its capture
/// can only be replaced, and the full sync history refuses the import that
/// would replace it. The refusal folds the lineage beside the pending
/// publication, which stays as it was until the fresh import commits.
#[test]
fn a_full_import_folds_beside_a_pending_capture_from_an_earlier_source() {
    let root = crate::private_tempdir().expect("stage root");
    let fixture = interrupted_under_an_earlier_source(root.path());
    let vehicle_id = fixture.binding.vehicle_id;
    assert_still_refused(&fixture, "after the upgrade");
    let before = pending(&fixture);
    assert_eq!(before.files.len(), 3, "the archive, its sessions and the facts");
    let held = client_of(&fixture.store, vehicle_id);
    let drives = store_drives(&fixture.store, vehicle_id);
    let positions = store_hub_positions(&fixture.store, vehicle_id);
    assert!(!positions.is_empty(), "the Hub collected rows of its own");

    // The fresh import captures, is refused for capacity and aborts, which
    // puts the committed intent back.
    let used = packs_in_use(&fixture);
    let limit = used + 1;
    let history = later_history();
    let projected = project_vehicle(&history, CAR).expect("projection");
    let refused = import_successor(&fixture, &projected, T + 6 * HOUR, used).expect_err("no slot is left");
    assert!(matches!(refused, SourceDbImportError::ImportBaseReplacementRefused { .. }), "expected a full base before folding");
    assert_eq!(pending(&fixture), before);

    assert_eq!(fold_after_refusal(&fixture), LineageFoldBeforeImport::Folded { before: used, after: 1 });
    assert_eq!(pending(&fixture), before, "the fold leaves the publication as it was");
    assert_eq!(client_of(&fixture.store, vehicle_id), held);
    assert_eq!(store_drives(&fixture.store, vehicle_id), drives);
    assert_eq!(store_hub_positions(&fixture.store, vehicle_id), positions);
    assert_still_refused(&fixture, "after the fold");

    // A restart between the fold and the retry changes nothing either.
    let fixture = restart(fixture);
    assert_still_refused(&fixture, "after the restart");
    assert_eq!(pending(&fixture), before);
    assert_eq!(client_of(&fixture.store, vehicle_id), held);
    assert_eq!(packs_in_use(&fixture), 1);

    for (name, at_ms) in [("fresh", T + 7 * HOUR), ("repeated", T + 8 * HOUR)] {
        let (intent, stage, seam) = commit_captured_import(&fixture, root.path(), name, &history, at_ms);
        finish_import_physical(
            &fixture.store, &fixture.cursor_key, &fixture.gate, &intent, Some(stage), Some(&seam),
        )
        .expect(name);
        assert!(packs_in_use(&fixture) <= limit, "{name}: it fits under the same ceiling");
        assert_routes_agree(&fixture, name);
        assert_eq!(fixture.store.physical_v3_current_head_served(vehicle_id).expect("head"), Some(true));
        assert!(
            resume_import_publications(&fixture.store, &fixture.cursor_key, &fixture.gate).expect("resume").is_empty(),
            "{name}: nothing is pending"
        );
        let client = client_of(&fixture.store, vehicle_id);
        client.assert_each_session_once(name);
        assert!(client.drives.contains_key(&14), "{name}");
        assert_eq!(client.drives.len(), held.drives.len() + 1, "{name}: only the new drive was added");
        assert_eq!(store_hub_positions(&fixture.store, vehicle_id), positions, "{name}: the Hub's rows are kept");
    }
}

/// A fold beside a pending publication that ends before its swap commits
/// leaves the old lineage and the publication, and the next one succeeds.
#[test]
fn an_interrupted_fold_beside_a_pending_capture_changes_nothing() {
    let root = crate::private_tempdir().expect("stage root");
    let fixture = interrupted_under_an_earlier_source(root.path());
    let vehicle_id = fixture.binding.vehicle_id;
    let before = pending(&fixture);
    let lineage = fixture.store.lineage_manifest_for_vehicle(vehicle_id).expect("lineage");
    let candidate = fixture
        .store
        .build_v2_lineage_rebase(
            &fixture.gate, vehicle_id, &fixture.cursor_key, crate::db::V2LineageRebaseLimits::default(), &|| false,
        )
        .expect("candidate");
    fixture
        .store
        .rolled_back_v2_lineage_rebase(&fixture.gate, &candidate, Some(&before.intent))
        .expect("the swap runs up to its commit");
    drop(candidate);
    let fixture = restart(fixture);
    assert_eq!(pending(&fixture), before);
    assert_eq!(fixture.store.lineage_manifest_for_vehicle(vehicle_id).expect("lineage"), lineage);
    assert_still_refused(&fixture, "after the interrupted fold");
    assert!(matches!(fold_after_refusal(&fixture), LineageFoldBeforeImport::Folded { after: 1, .. }));
    assert_eq!(pending(&fixture), before);
}

/// Going back to the build that made the capture still finishes it from the
/// capture alone, on the folded lineage.
#[test]
fn the_earlier_build_finishes_its_capture_on_the_folded_lineage() {
    let root = crate::private_tempdir().expect("stage root");
    let fixture = interrupted_under_an_earlier_source(root.path());
    assert!(matches!(fold_after_refusal(&fixture), LineageFoldBeforeImport::Folded { .. }));
    repin_capture(&fixture.store, fixture.binding.vehicle_id, &crate::source_db_schema::CURRENT_REVIEWED_SOURCE_SET);
    let fixture = restart(fixture);
    let outcomes =
        resume_import_publications(&fixture.store, &fixture.cursor_key, &fixture.gate).expect("resume");
    assert!(matches!(outcomes.as_slice(), [(_, ImportPublicationOutcome::Finished(Some(_)))]), "{outcomes:?}");
    assert_routes_agree(&fixture, "after going back");
}

/// Everything else that is pending still stops the fold, and the fold leaves
/// the lineage and the pack files as they were.
#[test]
fn only_a_verified_current_capture_from_an_earlier_source_lets_the_lineage_fold() {
    type Change = fn(&Fixture);
    let cases: [(&str, Option<&str>, Change); 11] = [
        ("a capture this build can finish", None, |fixture| {
            repin_capture(&fixture.store, fixture.binding.vehicle_id, &crate::source_db_schema::CURRENT_REVIEWED_SOURCE_SET);
        }),
        ("an unknown source", None, |fixture| {
            repin_capture(&fixture.store, fixture.binding.vehicle_id, &crate::source_db_schema::ReviewedSourceSet {
                source_revision: "0000000000000000000000000000000000000000",
                ..earlier_source_set()
            });
        }),
        ("a source with another set's migrations", None, |fixture| {
            repin_capture(&fixture.store, fixture.binding.vehicle_id, &crate::source_db_schema::ReviewedSourceSet {
                migration_count: earlier_source_set().migration_count + 1,
                ..earlier_source_set()
            });
        }),
        ("changed facts", Some("its source facts or sessions are missing or differ from their record"), |fixture| {
            let path = captured_updates_path(&fixture.store, fixture.binding.vehicle_id);
            let mut bytes = std::fs::read(&path).expect("facts");
            bytes.push(b' ');
            std::fs::write(&path, bytes).expect("changed facts");
        }),
        ("a damaged archive", Some("its archive could not be decoded and checked"), |fixture| {
            let intent = pending_intent(fixture);
            let archive = intent.kept.archive.as_ref().expect("archive");
            let path = import_publication_dir(&fixture.store)
                .join(kept_archive_name(fixture.binding.vehicle_id, archive.generation));
            let mut bytes = std::fs::read(&path).expect("archive");
            *bytes.last_mut().expect("archive bytes") ^= 1;
            std::fs::write(&path, bytes).expect("damaged archive");
        }),
        ("missing source sessions", Some("its source facts or sessions are missing or differ from their record"), |fixture| {
            let intent = pending_intent(fixture);
            let archive = intent.kept.archive.as_ref().expect("archive");
            std::fs::remove_file(
                import_publication_dir(&fixture.store)
                    .join(kept_generation_source_name(fixture.binding.vehicle_id, archive.generation)),
            )
            .expect("sessions removed");
        }),
        ("a changed binding", Some("its source facts or sessions are missing or differ from their record"), |fixture| {
            let mut intent = pending_intent(fixture);
            intent.binding.generation += 1;
            put_intent(&fixture.store, fixture.binding.vehicle_id, &intent);
        }),
        ("another import revision", None, |fixture| {
            let vehicle_id = fixture.binding.vehicle_id;
            let mut revision =
                fixture.store.physical_v3_import_revision(vehicle_id).expect("revision").expect("recorded");
            revision.run_id = Uuid::new_v4();
            put_metadata(
                &fixture.store,
                &format!("physical_v3_import_revision:{vehicle_id}"),
                &serde_json::to_string(&revision).expect("revision JSON"),
            );
        }),
        ("an import still staging", None, |fixture| {
            begin_run(fixture, T + 6 * HOUR);
        }),
        ("an uncommitted import over it", None, |fixture| {
            let previous = pending_intent(fixture);
            let mut intent = previous.clone();
            intent.run_id = Uuid::new_v4();
            intent.committed = false;
            intent.superseding = Some(Box::new(previous));
            put_intent(&fixture.store, fixture.binding.vehicle_id, &intent);
        }),
        ("an unreadable record", Some("its record could not be read"), |fixture| {
            put_metadata(
                &fixture.store,
                &format!("import_publication_intent:{}", fixture.binding.vehicle_id),
                "{\"pending\":true}",
            );
        }),
    ];
    for (name, unverified, change) in cases {
        let root = crate::private_tempdir().expect("stage root");
        let fixture = interrupted_under_an_earlier_source(root.path());
        let vehicle_id = fixture.binding.vehicle_id;
        change(&fixture);
        let lineage = fixture.store.lineage_manifest_for_vehicle(vehicle_id).expect("lineage");
        let files = pack_files(&fixture.store);
        let checked = pending_capture_from_earlier_source(&fixture.store, &fixture.gate, vehicle_id);
        assert_eq!(checked.err(), unverified, "{name}: the log gets a fixed reason");
        assert_eq!(fold_after_refusal(&fixture), LineageFoldBeforeImport::Kept, "{name}");
        assert_eq!(fixture.store.lineage_manifest_for_vehicle(vehicle_id).expect("lineage"), lineage, "{name}");
        assert_eq!(pack_files(&fixture.store), files, "{name}: the unused base was removed");
        assert_ne!(
            fixture.store.physical_v3_current_head_served(vehicle_id).expect("physical head"),
            Some(true),
            "{name}"
        );
    }
}

/// The swap itself compares the publication and its binding again, and
/// routine maintenance keeps waiting for it.
#[test]
fn the_swap_rechecks_the_pending_capture_and_maintenance_still_waits() {
    let root = crate::private_tempdir().expect("stage root");
    let fixture = interrupted_under_an_earlier_source(root.path());
    let vehicle_id = fixture.binding.vehicle_id;
    let recorded = pending_intent(&fixture);
    let limits = crate::db::V2LineageRebaseLimits::default();
    let candidate = fixture
        .store
        .build_v2_lineage_rebase(&fixture.gate, vehicle_id, &fixture.cursor_key, limits, &|| false)
        .expect("candidate");
    let refuses = |stale: Option<&crate::db::ImportPublicationIntent>, at: &str| {
        let swapped = fixture.store.commit_v2_lineage_rebase_beside(&fixture.gate, &candidate, stale);
        assert!(matches!(swapped, Err(StoreError::LineageCatalogConflict)), "{at}: {swapped:?}");
    };
    refuses(None, "a pending publication nobody verified");
    let mut other = recorded.clone();
    other.updates = Sha256Digest::of_bytes(b"other facts").to_string();
    refuses(Some(&other), "a record that changed after its check");
    let mut rebound = recorded.clone();
    rebound.binding.generation += 1;
    put_intent(&fixture.store, vehicle_id, &rebound);
    refuses(Some(&rebound), "a publication under another binding");
    put_intent(&fixture.store, vehicle_id, &recorded);
    fixture.store.discard_v2_lineage_rebase(&fixture.gate, candidate).expect("discard");

    let head = fixture.store.v2_head(vehicle_id).expect("head").expect("served head").2;
    fixture.store.request_v2_lineage_rebase(vehicle_id, head, "test", 0).expect("request");
    let outcomes = fixture
        .store
        .rebase_due_v2_lineages(&fixture.gate, &fixture.cursor_key, T, limits, &|| false)
        .expect("maintenance");
    assert!(
        matches!(outcomes.as_slice(), [(_, crate::db::V2LineageRebaseOutcome::Withheld)]),
        "{outcomes:?}"
    );
    assert_eq!(pending_intent(&fixture), recorded);
}

/// Issue #501 through the import itself: the earlier import read the recorder
/// and committed, its publication never ran, and the next full import meets a
/// full sync history. It folds, publishes both routes and then repeats without
/// a change.
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture"]
async fn full_import_at_the_fold_trigger_replaces_a_capture_from_an_earlier_source() {
    // Without the history role a run commits before it publishes the physical
    // head, which is the gap an interruption can fall into.
    let source = ReadOnlySource::parse(
        &std::env::var("TESATLAS_HUB_W07_TEST_SOURCE").expect("synthetic source URL"),
    )
    .expect("source");
    let password = SourceDbPassword::from_bytes(b"fixture-password").expect("password");
    let root = crate::private_tempdir().expect("store root");
    let store = HubStore::initialize(root.path().join("hub")).expect("store");
    let cursor_key = CursorKey::from_bytes([157; 32]);
    let request = SourceDbImportRequest {
        new_import_source: false,
        source_key: "earlier-capture-at-fold-trigger".into(),
        scope: SourceDbImportScope::Selected(101),
        imported_at_ms: T,
    };
    let limits = SourceDbReadLimits {
        maximum_rows: 64,
        maximum_stage_bytes: 16 * 1024 * 1024,
        minimum_free_bytes: 0,
        ..SourceDbReadLimits::default()
    };
    let capture = |ceiling| {
        import_with_fold_ceiling(
            &store, &source, &password, &cursor_key, &request, limits, true, Default::default(),
            CaptureCutoverPolicy::HistorySnapshot, ceiling,
        )
    };
    let finish = |captured| {
        finish_selected_schema_22_publication(&store, &cursor_key, captured).expect("publication")
    };
    let (owner, connection) = tokio_postgres::Config::new()
        .host_path(std::env::var("TESATLAS_HUB_W07_TEST_SOCKET").expect("fixture owner socket"))
        .port(source.port())
        .dbname("source_fixture")
        .user("fixture_owner")
        .connect(tokio_postgres::NoTls)
        .await
        .expect("fixture owner");
    let owner_connection = tokio::spawn(connection);
    let edit = |sql: &'static str| {
        let owner = &owner;
        async move { assert_eq!(owner.execute(sql, &[]).await.expect("edit"), 1) }
    };

    let vehicle_id = finish(capture(512).await.expect("first import")).import.vehicle_id;
    let retired = || -> i64 {
        store
            .open()
            .expect("catalogue")
            .query_row(
                "SELECT COUNT(*) FROM sync_retired_lineages WHERE vehicle_id = ?1",
                [vehicle_id.to_string()],
                |row| row.get(0),
            )
            .expect("retired lineages")
    };
    edit("UPDATE public.positions SET latitude = latitude + 0.000001 WHERE id = 1301").await;
    let interrupted = capture(512).await.expect("second import commits");
    assert!(!interrupted.report.skipped);
    drop(interrupted);
    assert!(pending_intent_of(&store, vehicle_id).committed);
    repin_capture(&store, vehicle_id, &earlier_source_set());

    edit("UPDATE public.charging_processes SET charge_energy_added = 6.5 WHERE id = 1201").await;
    let used = store.v2_lineage_pack_count(vehicle_id).expect("packs");
    let ceiling = used + 8;
    assert!(used > 1 && lineage_fold_trigger(ceiling) == used);
    assert!(!finish(capture(ceiling).await.expect("fresh import")).import.skipped);
    assert_eq!(retired(), 1, "the full lineage was folded beside the pending capture");
    assert_eq!(store.import_publication_intent(vehicle_id).expect("intent"), None);
    assert_eq!(store.physical_v3_current_head_served(vehicle_id).expect("physical head"), Some(true));
    let served = client_of(&store, vehicle_id);
    assert!(finish(capture(ceiling).await.expect("repeat")).import.skipped);
    assert_eq!(client_of(&store, vehicle_id), served);
    assert_eq!(retired(), 1);
    store.quick_check().expect("catalogue check");
    drop(owner);
    owner_connection.await.expect("fixture task").expect("fixture owner closed");
}
