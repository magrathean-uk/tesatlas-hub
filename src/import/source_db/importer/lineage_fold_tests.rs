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

/// A fold with no room to write the fresh base changes nothing and does not
/// stop an import by itself. An import that needs the fold names the space,
/// not the full history, and folds once there is room.
#[test]
fn a_fold_short_of_room_names_the_space() {
    let fixture = fixture();
    let vehicle_id = fixture.binding.vehicle_id;
    collect(&fixture);
    let used = packs_in_use(&fixture);
    let before = fixture.store.lineage_manifest_for_vehicle(vehicle_id).expect("lineage");
    let head = fixture.store.v2_head(vehicle_id).expect("head").expect("served head").2;
    let mut folded = false;

    crate::hub_pack::TEST_PACK_SPACE.set(Some(|_| 0));
    let before_import = fold_full_lineage_before_import(
        &fixture.store,
        &fixture.gate,
        &fixture.cursor_key,
        vehicle_id,
        used,
        crate::db::V2LineageRebaseLimits::default(),
    );
    let refused = fold_once_after_capacity_refusal(
        &fixture.store,
        &fixture.gate,
        &fixture.cursor_key,
        vehicle_id,
        used,
        used + 1,
        &mut folded,
    );
    crate::hub_pack::TEST_PACK_SPACE.set(None);

    assert!(
        matches!(before_import, Ok(LineageFoldBeforeImport::ShortOfRoom { .. })),
        "{before_import:?}"
    );
    let refused = refused.expect_err("the import cannot go on without the fold");
    assert!(
        matches!(
            refused,
            SourceDbImportError::Pack(crate::hub_pack::ProjectionPackError::InsufficientFreeSpace { .. })
        ),
        "{refused:?}"
    );
    assert!(!folded);
    assert_eq!(fixture.store.lineage_manifest_for_vehicle(vehicle_id).expect("lineage"), before);
    assert!(!fixture.store.v2_lineage_rebase_refused(vehicle_id, head).expect("request"));
    assert!(matches!(fold_after_refusal(&fixture), LineageFoldBeforeImport::Folded { .. }));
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

/// Both publication boundaries can leave a committed capture for an older
/// build. A published head must not stop the replacement import folding.
#[test]
fn earlier_capture_interrupted_after_adoption_or_publication_allows_fold() {
    for point in ["adopted", "published"] {
        let root = crate::private_tempdir().expect("stage root");
        let fixture = fixture();
        let vehicle = fixture.binding.vehicle_id;
        publish_physical(&fixture, history_stage(root.path(), "base", &base_history()), None)
            .expect("base head")
            .expect("served base");
        collect(&fixture);
        let (intent, stage, seam) =
            commit_captured_import(&fixture, root.path(), point, &successor_history(), T + 3 * HOUR);
        IMPORT_PUBLICATION_CRASH_AT.with(|at| at.set(Some(point)));
        let crashed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            finish_import_physical(
                &fixture.store, &fixture.cursor_key, &fixture.gate, &intent, Some(stage), Some(&seam),
            )
        }));
        assert!(crashed.is_err(), "{point}: interrupted before clearing intent");
        let revision = fixture.store.physical_v3_import_revision(vehicle).expect("revision").expect("recorded");
        assert_eq!(revision.run_id, intent.run_id);
        assert_eq!(revision.kept, intent.kept.archive.as_ref().map(|archive| archive.generation));
        assert_eq!(revision.head.is_some(), point == "published", "{point}");
        assert_eq!(revision.completed_dates, intent.completed_dates);
        assert_eq!(fixture.store.physical_v3_kept(vehicle).expect("kept"), Some(intent.kept.clone()));

        let held_before_repin = client_of(&fixture.store, vehicle);
        let served_before_repin = fixture.store.physical_v3_current_head_served(vehicle).expect("physical head");
        repin_capture(&fixture.store, vehicle, &earlier_source_set());
        assert_eq!(fixture.store.physical_v3_kept(vehicle).expect("kept"), Some(intent.kept.clone()));
        assert_eq!(client_of(&fixture.store, vehicle), held_before_repin, "{point}: repinning preserves history");
        assert_eq!(fixture.store.physical_v3_current_head_served(vehicle).expect("physical head"), served_before_repin);
        let fixture = restart(fixture);
        let outcomes = resume_import_publications(&fixture.store, &fixture.cursor_key, &fixture.gate).expect("resume");
        assert!(matches!(outcomes.as_slice(), [(_, ImportPublicationOutcome::Refused(reason))]
            if reason.contains("another reviewed source")), "{point}: {outcomes:?}");
        let before = pending(&fixture);
        let held = client_of(&fixture.store, vehicle);
        let used = packs_in_use(&fixture);
        let projected = project_vehicle(&later_history(), CAR).expect("projection");
        let refused = import_successor(&fixture, &projected, T + 6 * HOUR, used).expect_err("no slot is left");
        assert!(matches!(refused, SourceDbImportError::ImportBaseReplacementRefused { .. }), "{point}: expected a full base before folding");
        assert_eq!(pending(&fixture), before, "{point}: the refused import restores the intent");
        assert_eq!(fold_after_refusal(&fixture), LineageFoldBeforeImport::Folded { before: used, after: 1 }, "{point}");
        assert_eq!(pending(&fixture), before, "{point}: the fold preserves the intent and revision");
        assert_eq!(client_of(&fixture.store, vehicle), held, "{point}: the fold preserves history");
    }
}

/// A candidate must not overwrite metadata that changed after its build.
#[test]
fn earlier_adopted_capture_swap_rejects_changed_metadata_and_duplicate_intent() {
    for point in ["adopted", "published"] {
        // The interrupted publication is built once per point; each change
        // is made to its own copy.
        let root = crate::private_tempdir().expect("stage root");
        let start = fixture();
        let vehicle = start.binding.vehicle_id;
        publish_physical(&start, history_stage(root.path(), "base", &base_history()), None)
            .expect("base head").expect("served base");
        collect(&start);
        let (intent, stage, seam) =
            commit_captured_import(&start, root.path(), point, &successor_history(), T + 3 * HOUR);
        IMPORT_PUBLICATION_CRASH_AT.with(|at| at.set(Some(point)));
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            finish_import_physical(&start.store, &start.cursor_key, &start.gate, &intent, Some(stage), Some(&seam))
        })).is_err(), "{point}: interruption");
        let held = client_of(&start.store, vehicle);
        let served = start.store.physical_v3_current_head_served(vehicle).expect("physical head");
        repin_capture(&start.store, vehicle, &earlier_source_set());
        assert_eq!(start.store.physical_v3_kept(vehicle).expect("kept"), Some(intent.kept.clone()));
        assert_eq!(client_of(&start.store, vehicle), held, "{point}: repinning preserves history");
        assert_eq!(start.store.physical_v3_current_head_served(vehicle).expect("physical head"), served);
        for change in ["unadopted", "generation", "kept", "head", "duplicate"] {
            let fixture = copied_fixture(&start);
            let intent = pending_intent(&fixture);
            assert_eq!(pending_capture_from_earlier_source(&fixture.store, &fixture.gate, vehicle).expect("capture"),
                Some(intent.clone()), "{point}: valid capture");
            let mut revision = fixture.store.physical_v3_import_revision(vehicle).expect("revision").expect("recorded");
            assert_eq!(revision.kept, intent.kept.archive.as_ref().map(|archive| archive.generation));
            let candidate = fixture.store.build_v2_lineage_rebase(&fixture.gate, vehicle, &fixture.cursor_key,
                crate::db::V2LineageRebaseLimits::default(), &|| false).expect("candidate");
            let duplicate_key = format!("import_publication_intent:{}", vehicle.simple());
            match change {
                "unadopted" => revision.kept = None,
                "generation" => revision.kept = Some(Uuid::new_v4()),
                "head" => revision.head = Some(Uuid::new_v4()),
                "kept" => {
                    let mut kept = intent.kept.clone();
                    kept.source = Sha256Digest::of_bytes(b"replacement source").to_string();
                    put_metadata(&fixture.store, &format!("physical_v3_kept:{vehicle}"),
                        &serde_json::to_string(&kept).expect("kept JSON"));
                }
                "duplicate" => {
                    fixture.store.open().expect("catalogue").execute(
                        "INSERT INTO hub_metadata (key, value) VALUES (?1, ?2)",
                        params![duplicate_key, serde_json::to_string(&intent).expect("intent JSON")],
                    ).expect("duplicate intent");
                }
                _ => unreachable!(),
            }
            if matches!(change, "unadopted" | "generation" | "head") {
                put_metadata(&fixture.store, &format!("physical_v3_import_revision:{vehicle}"),
                    &serde_json::to_string(&revision).expect("revision JSON"));
            }
            let before = pending(&fixture);
            let kept = fixture.store.physical_v3_kept(vehicle).expect("current kept");
            let lineage = fixture.store.lineage_manifest_for_vehicle(vehicle).expect("lineage");
            let held = client_of(&fixture.store, vehicle);
            let served = fixture.store.physical_v3_current_head_served(vehicle).expect("physical head");
            let result = fixture.store.commit_v2_lineage_rebase_beside(&fixture.gate, &candidate, Some(&intent));
            assert!(matches!(result, Err(StoreError::LineageCatalogConflict)), "{point}/{change}: {result:?}");
            fixture.store.discard_v2_lineage_rebase(&fixture.gate, candidate).expect("discard candidate");
            if change == "duplicate" {
                assert_eq!(fold_after_refusal(&fixture), LineageFoldBeforeImport::Kept, "{point}: duplicate intent");
                let value: String = fixture.store.open().expect("catalogue").query_row(
                    "SELECT value FROM hub_metadata WHERE key = ?1", params![duplicate_key], |row| row.get(0),
                ).expect("duplicate remains");
                assert_eq!(value, serde_json::to_string(&intent).expect("intent JSON"));
            }
            assert_eq!(pending(&fixture), before, "{point}/{change}: current revision and capture survive");
            assert_eq!(fixture.store.physical_v3_kept(vehicle).expect("kept"), kept, "{point}/{change}");
            assert_eq!(fixture.store.lineage_manifest_for_vehicle(vehicle).expect("lineage"), lineage, "{point}/{change}");
            assert_eq!(client_of(&fixture.store, vehicle), held, "{point}/{change}: served history survives");
            assert_eq!(fixture.store.physical_v3_current_head_served(vehicle).expect("physical head"), served, "{point}/{change}");
        }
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
    // The interrupted import is built once; each case changes its own copy.
    let root = crate::private_tempdir().expect("stage root");
    let start = interrupted_under_an_earlier_source(root.path());
    for (name, unverified, change) in cases {
        let fixture = copied_fixture(&start);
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

#[test]
fn earlier_capture_guard_rejects_mismatched_version_bounds_with_matching_digest() {
    for field in ["minimum_supported_migration_version", "maximum_validated_migration_version"] {
        let root = crate::private_tempdir().expect("stage root");
        let fixture = interrupted_under_an_earlier_source(root.path());
        let vehicle = fixture.binding.vehicle_id;
        let verified = pending_capture_from_earlier_source(&fixture.store, &fixture.gate, vehicle)
            .expect("valid capture check");
        assert_eq!(verified, Some(pending_intent(&fixture)), "{field}: valid capture before changing bounds");
        let path = captured_updates_path(&fixture.store, vehicle);
        let mut facts: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).expect("facts"))
            .expect("facts JSON");
        facts[field] = (earlier_source_set().newest_migration - 1).into();
        let bytes = serde_json::to_vec(&facts).expect("facts bytes");
        std::fs::write(path, &bytes).expect("changed facts");
        let mut intent = pending_intent(&fixture);
        intent.updates = Sha256Digest::of_bytes(&bytes).to_string();
        put_intent(&fixture.store, vehicle, &intent);
        let before = pending(&fixture);
        let lineage = fixture.store.lineage_manifest_for_vehicle(vehicle).expect("lineage");
        let result = pending_capture_from_earlier_source(&fixture.store, &fixture.gate, vehicle);
        assert!(!matches!(result, Ok(Some(_))), "{field}: mismatched bound must be refused: {result:?}");
        assert_eq!(fold_after_refusal(&fixture), LineageFoldBeforeImport::Kept, "{field}");
        assert_eq!(pending(&fixture), before, "{field}: pending capture stays intact");
        assert_eq!(fixture.store.lineage_manifest_for_vehicle(vehicle).expect("lineage"), lineage, "{field}");
    }
}

#[test]
fn earlier_capture_guard_rejects_duplicate_or_linked_capture_files() {
    // The interrupted import is built once; each case changes its own copy.
    let root = crate::private_tempdir().expect("stage root");
    let start = interrupted_under_an_earlier_source(root.path());
    for moved in [false, true] {
        for index in 0..3 {
            for linked in [false, true] {
                let fixture = copied_fixture(&start);
                let outside = crate::private_tempdir().expect("link target directory");
                let vehicle = fixture.binding.vehicle_id;
                let intent = pending_intent(&fixture);
                let generation = intent.kept.archive.as_ref().expect("archive").generation;
                let names = [kept_archive_name(vehicle, generation),
                    kept_generation_source_name(vehicle, generation),
                    import_publication_updates_name(vehicle, generation)];
                let captured = import_publication_dir(&fixture.store);
                let kept = physical_kept_dir(&fixture.store);
                std::fs::create_dir_all(&kept).expect("kept directory");
                std::fs::set_permissions(&kept, std::os::unix::fs::PermissionsExt::from_mode(0o700))
                    .expect("private kept directory");
                if moved {
                    for name in &names {
                        std::fs::rename(captured.join(name), kept.join(name)).expect("move capture");
                    }
                }
                let label = format!("moved={moved}, file={index}, linked={linked}");
                assert_eq!(
                    pending_capture_from_earlier_source(&fixture.store, &fixture.gate, vehicle).expect("valid capture"),
                    Some(intent), "{label}: capture is valid before adding a duplicate or link"
                );
                let (source, other) = if moved { (&kept, &captured) } else { (&captured, &kept) };
                let path = source.join(&names[index]);
                if linked {
                    let target = outside.path().join("synthetic-capture-file");
                    std::fs::rename(&path, &target).expect("move synthetic file");
                    std::os::unix::fs::symlink(&target, &path).expect("link synthetic file");
                } else {
                    std::fs::copy(&path, other.join(&names[index])).expect("duplicate capture file");
                }
                let before = pending(&fixture);
                let files = pack_files(&fixture.store);
                let lineage = fixture.store.lineage_manifest_for_vehicle(vehicle).expect("lineage");
                let result = pending_capture_from_earlier_source(&fixture.store, &fixture.gate, vehicle);
                assert!(!matches!(result, Ok(Some(_))), "{label}: ambiguous or linked capture: {result:?}");
                assert_eq!(fold_after_refusal(&fixture), LineageFoldBeforeImport::Kept, "{label}");
                assert_eq!(pending(&fixture), before, "{label}: pending capture stays intact");
                assert_eq!(pack_files(&fixture.store), files, "{label}: files stay in place");
                assert_eq!(fixture.store.lineage_manifest_for_vehicle(vehicle).expect("lineage"), lineage, "{label}");
            }
        }
    }
}

#[test]
fn earlier_capture_guard_accepts_capture_after_safe_move() {
    let root = crate::private_tempdir().expect("stage root");
    let fixture = interrupted_under_an_earlier_source(root.path());
    let vehicle = fixture.binding.vehicle_id;
    let intent = pending_intent(&fixture);
    assert_eq!(pending_capture_from_earlier_source(&fixture.store, &fixture.gate, vehicle).expect("capture"),
        Some(intent.clone()), "capture is valid before moving its kept pair");
    install_import_publication_capture_files(&fixture.store, &fixture.gate, &intent).expect("move kept pair");
    let before = pending(&fixture);
    install_import_publication_capture_files(&fixture.store, &fixture.gate, &intent)
        .expect("a retry adopts the already moved pair");
    assert_eq!(pending_capture_from_earlier_source(&fixture.store, &fixture.gate, vehicle).expect("moved capture"),
        Some(intent), "the moved pair remains valid");
    assert!(matches!(fold_after_refusal(&fixture), LineageFoldBeforeImport::Folded { .. }));
    assert_eq!(pending(&fixture), before, "fold preserves the pending capture");
}

#[test]
fn earlier_capture_guard_swap_rejects_same_run_with_changed_head_or_dates() {
    for changed_head in [true, false] {
        let root = crate::private_tempdir().expect("stage root");
        let fixture = interrupted_under_an_earlier_source(root.path());
        let vehicle = fixture.binding.vehicle_id;
        let intent = pending_intent(&fixture);
        assert_eq!(pending_capture_from_earlier_source(&fixture.store, &fixture.gate, vehicle).expect("capture"),
            Some(intent.clone()), "head={changed_head}: capture is valid before revision changes");
        let mut revision = fixture.store.physical_v3_import_revision(vehicle).expect("revision").expect("recorded");
        assert_eq!(revision.run_id, intent.run_id, "head={changed_head}: revision starts at the capture run");
        assert_eq!(revision.head, None, "head={changed_head}: revision starts pending");
        assert_eq!(revision.completed_dates, intent.completed_dates, "head={changed_head}: dates start at the capture dates");
        let candidate = fixture.store.build_v2_lineage_rebase(&fixture.gate, vehicle, &fixture.cursor_key,
            crate::db::V2LineageRebaseLimits::default(), &|| false).expect("candidate");
        if changed_head {
            revision.head = Some(Uuid::new_v4());
        } else {
            revision.completed_dates = Some(crate::db::CompletedHistoryDates {
                drive_end_ms: Some(T + 9 * HOUR), charge_end_ms: None,
            });
        }
        put_metadata(&fixture.store, &format!("physical_v3_import_revision:{vehicle}"),
            &serde_json::to_string(&revision).expect("revision JSON"));
        let before = pending(&fixture);
        let lineage = fixture.store.lineage_manifest_for_vehicle(vehicle).expect("lineage");
        let result = fixture.store.commit_v2_lineage_rebase_beside(&fixture.gate, &candidate, Some(&intent));
        assert!(matches!(result, Err(StoreError::LineageCatalogConflict)), "head={changed_head}: {result:?}");
        fixture.store.discard_v2_lineage_rebase(&fixture.gate, candidate).expect("discard candidate");
        assert_eq!(pending(&fixture), before, "head={changed_head}: revision and capture stay intact");
        assert_eq!(fixture.store.lineage_manifest_for_vehicle(vehicle).expect("lineage"), lineage, "head={changed_head}");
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

#[test]
fn earlier_capture_guard_log_excludes_private_values() {
    let root = crate::private_tempdir().expect("stage root");
    let fixture = interrupted_under_an_earlier_source(root.path());
    let vehicle_id = fixture.binding.vehicle_id;
    let path = captured_updates_path(&fixture.store, vehicle_id);
    let filename = path.file_name().expect("capture filename").to_string_lossy().into_owned();
    std::fs::remove_file(&path).expect("remove capture");
    let fallback = physical_kept_dir(&fixture.store).join(&filename);
    if fallback.exists() {
        std::fs::remove_file(fallback).expect("remove fallback capture");
    }
    let detail = match pending_capture_from_earlier_source(&fixture.store, &fixture.gate, vehicle_id) {
        Err(detail) => detail,
        Ok(_) => panic!("the missing capture must be refused"),
    };
    let safe_reason = "its source facts or sessions are missing or differ from their record";
    assert_eq!(detail, safe_reason);
    assert!(!detail.contains(&filename), "the refusal omits the private capture name");
    let raw_error = std::fs::File::open(&path).expect_err("missing capture").to_string();
    let lineage = fixture.store.lineage_manifest_for_vehicle(vehicle_id).expect("lineage");
    let packs = || -> BTreeMap<_, _> {
        pack_files(&fixture.store).into_iter().map(|path| {
            let bytes = std::fs::read(&path).expect("pack bytes");
            (path, bytes)
        }).collect()
    };
    let before = packs();
    let log = crate::test_log_capture::during(|| {
        assert_eq!(fold_after_refusal(&fixture), LineageFoldBeforeImport::Kept);
    });
    assert!(log.lines().any(|line| line.contains("WARN")
        && line.contains("the pending import capture was not verified")
        && line.contains(safe_reason)), "{log}");
    for private in [vehicle_id.to_string(), filename, fixture._temporary.path().display().to_string(), raw_error] {
        assert!(!log.contains(&private), "private value appeared in log: {log}");
    }
    assert_eq!(fixture.store.lineage_manifest_for_vehicle(vehicle_id).expect("lineage"), lineage);
    assert_eq!(packs(), before, "retained pack files and contents are unchanged");
}
