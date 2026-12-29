// SPDX-License-Identifier: AGPL-3.0-only

// A full compatibility lineage folded into a fresh base before an import
// adds to it. An import base is cut to fit under the protocol's pack
// ceiling, so a large history can leave its lineage only a few delta slots
// (the collector's compaction trigger sits eight below the ceiling). Import
// deltas are never compacted, so after a handful of changed imports every
// later import would need a new base, which DEC-103 refuses once the Hub has
// collected the vehicle: the history could then never move to a new head.
// The issue #106 fold carries the base, every delta and the Hub's own rows
// into one fresh base of fewer, larger packs, keeps the import's projection
// state on it, and leaves the old lineage an expiring checkpoint, so clients
// follow it through the signed rebase path. The import then decides on the
// fresh base as before.

fn transport_row_count(chunks: &[BuiltProjectionPack]) -> Result<u64, ProjectionPackError> {
    chunks.iter().try_fold(0_u64, |total, chunk| {
        total
            .checked_add(chunk.metadata.row_count)
            .ok_or(ProjectionPackError::ManifestTotalsOverflow)
    })
}

/// What one import published.
enum ImportPass {
    Captured(Box<CapturedSourceDbImport>),
    /// A changed full history snapshot needs room at the existing trigger.
    /// Nothing has been published. Retry with the ordinary pre-capture fold.
    ChangeAtFoldTrigger,
    /// A full import's successor did not fit the foldable lineage of
    /// `used` of `limit` packs; nothing was published.
    CapacityRefused {
        vehicle_id: Uuid,
        used: usize,
        limit: usize,
    },
}

impl From<CapturedSourceDbImport> for ImportPass {
    fn from(captured: CapturedSourceDbImport) -> Self {
        Self::Captured(Box::new(captured))
    }
}

#[allow(clippy::too_many_arguments)]
async fn import_with_fold_ceiling(
    store: &HubStore,
    source: &ReadOnlySource,
    password: &SourceDbPassword,
    cursor_key: &CursorKey,
    request: &SourceDbImportRequest,
    limits: SourceDbReadLimits,
    prepare_schema_22: bool,
    progress: SourceDbMigrationProgressReporter,
    cutover_policy: CaptureCutoverPolicy<'_>,
    fold_ceiling: usize,
) -> Result<CapturedSourceDbImport, SourceDbImportError> {
    // A full online history repeat with an identical fingerprint needs
    // no new slots. Delay this fold until a complete capture proves a
    // change. A changed, near-full history pays for one extra capture.
    // A real capacity refusal keeps its own single retry, even below the
    // trigger. Neither retry can defer the fold again.
    let mut defer_fold = matches!(
        cutover_policy,
        CaptureCutoverPolicy::HistorySnapshot | CaptureCutoverPolicy::HistoryRebuild { .. }
    );
    let mut folded = false;
    loop {
        let publication_gate = store.acquire_publication_gate().await?;
        // Boxed: the pass is a large future, and the fold loop around it
        // overflowed a 2 MiB test thread's stack in a debug build.
        let pass = Box::pin(import_pass(
            store,
            source,
            password,
            cursor_key,
            request,
            limits,
            prepare_schema_22,
            progress.clone(),
            cutover_policy,
            publication_gate,
            fold_ceiling,
            defer_fold,
        ));
        let (vehicle_id, used, limit) = match pass.await? {
            ImportPass::Captured(captured) => return Ok(*captured),
            ImportPass::ChangeAtFoldTrigger => {
                defer_fold = false;
                continue;
            }
            ImportPass::CapacityRefused {
                vehicle_id,
                used,
                limit,
            } => (vehicle_id, used, limit),
        };
        let publication_gate = store.acquire_publication_gate().await?;
        defer_fold = false;
        fold_once_after_capacity_refusal(
            store,
            &publication_gate,
            cursor_key,
            vehicle_id,
            used,
            limit,
            &mut folded,
        )?;
    }
}

/// What the fold step before an import did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LineageFoldBeforeImport {
    /// The lineage has room, or it is not an import successor's; nothing
    /// changed.
    NotNeeded,
    /// The served lineage of `before` packs is now a fresh base of `after`.
    Folded { before: usize, after: usize },
    /// The lineage is full but was not folded (an import holds it, the fold
    /// failed or would not shrink it); nothing changed and the import
    /// decides as before.
    Kept,
    /// The fresh base had no room to be written; nothing changed. An import
    /// that fits without the fold goes on; one that needs it names the space.
    ShortOfRoom { required: u64, available: u64 },
}

/// [`fold_full_lineage_before_import`] at the protocol's ceiling and the
/// fold's default limits: the step of a full import (a manual import or a
/// history rebuild, which run off the serving runtime). A bounded history
/// refresh never folds: it has a short deadline, and the fold reads and
/// writes the whole history; its refusal leads to a rebuild, which folds.
fn fold_full_lineage_for_import(
    store: &HubStore,
    publication_gate: &PublicationGate,
    cursor_key: &CursorKey,
    vehicle_id: Uuid,
    fold_ceiling: usize,
) -> Result<LineageFoldBeforeImport, SourceDbImportError> {
    fold_full_lineage_before_import(
        store,
        publication_gate,
        cursor_key,
        vehicle_id,
        fold_ceiling,
        crate::db::V2LineageRebaseLimits::default(),
    )
}

/// The pack count at which a lineage is folded before an import: the
/// collector's compaction trigger, eight below `max_chunks`.
fn lineage_fold_trigger(max_chunks: usize) -> usize {
    max_chunks.saturating_sub(max_chunks.min(8))
}

/// Folds the vehicle's served compatibility lineage into a fresh base when it
/// holds at least [`lineage_fold_trigger`] packs of `max_chunks`, under the
/// import's publication gate and before the import reserves its sequence or
/// begins its generation. Only an import successor's lineage (one with import
/// projection state) is folded; a first import, a window rebind and the
/// legacy bridge replace their lineage anyway. A fold that fails, or would
/// not leave fewer packs, changes nothing served and is not an error: the
/// import then decides on the lineage as it is. A pending publication refuses
/// the fold, unless its verified capture is from an earlier reviewed source.
fn fold_full_lineage_before_import(
    store: &HubStore,
    publication_gate: &PublicationGate,
    cursor_key: &CursorKey,
    vehicle_id: Uuid,
    max_chunks: usize,
    limits: crate::db::V2LineageRebaseLimits,
) -> Result<LineageFoldBeforeImport, SourceDbImportError> {
    fold_lineage_from(
        store,
        publication_gate,
        cursor_key,
        vehicle_id,
        lineage_fold_trigger(max_chunks),
        limits,
    )
}

/// The fewest packs a fold can shrink: one pack cannot become fewer.
const LINEAGE_FOLD_MINIMUM_PACKS: usize = 2;

/// Folds the served lineage once a full import was refused for capacity
/// (`ImportBaseReplacementRefused`), whatever its pack count: the refusal
/// proves the coming import needs more slots than the lineage has left, so
/// the trigger, which only guesses at that need, does not apply (a 503-pack
/// lineage whose import needs ten batches is refused below the 504 trigger).
/// Under the publication gate, with nothing of the refused run left
/// reserved; the import then runs again on the fresh base.
fn fold_lineage_after_capacity_refusal(
    store: &HubStore,
    publication_gate: &PublicationGate,
    cursor_key: &CursorKey,
    vehicle_id: Uuid,
) -> Result<LineageFoldBeforeImport, SourceDbImportError> {
    fold_lineage_from(
        store,
        publication_gate,
        cursor_key,
        vehicle_id,
        LINEAGE_FOLD_MINIMUM_PACKS,
        crate::db::V2LineageRebaseLimits::default(),
    )
}

/// After a full import pass was refused for capacity
/// ([`ImportPass::CapacityRefused`], `used` of `limit` packs): `Ok` when
/// the lineage was folded and the pass may run once more on the fresh base;
/// the refusal when it was already folded for this import or does not fold.
fn fold_once_after_capacity_refusal(
    store: &HubStore,
    publication_gate: &PublicationGate,
    cursor_key: &CursorKey,
    vehicle_id: Uuid,
    used: usize,
    limit: usize,
    folded: &mut bool,
) -> Result<(), SourceDbImportError> {
    let refused = SourceDbImportError::ImportBaseReplacementRefused { used, limit };
    if *folded {
        return Err(refused);
    }
    match fold_lineage_after_capacity_refusal(store, publication_gate, cursor_key, vehicle_id)? {
        LineageFoldBeforeImport::Folded { .. } => {
            *folded = true;
            Ok(())
        }
        LineageFoldBeforeImport::ShortOfRoom { required, available } => {
            Err(ProjectionPackError::InsufficientFreeSpace { required, available }.into())
        }
        LineageFoldBeforeImport::NotNeeded | LineageFoldBeforeImport::Kept => Err(refused),
    }
}

/// Check the threshold on an import successor without rebuilding any packs.
/// A single pack cannot shrink. Skip previously refused heads as well.
fn lineage_can_fold(
    store: &HubStore,
    vehicle_id: Uuid,
    minimum: usize,
) -> Result<bool, SourceDbImportError> {
    let Some((_, _, head)) = store.v2_head(vehicle_id)? else {
        return Ok(false);
    };
    if !store.source_db_import_projection_state_exists(vehicle_id)? {
        return Ok(false);
    }
    let Ok(used) = store.v2_lineage_pack_count(vehicle_id) else {
        return Ok(false);
    };
    Ok(used >= minimum.max(LINEAGE_FOLD_MINIMUM_PACKS)
        && !store.v2_lineage_rebase_refused(vehicle_id, head)?)
}

/// Where a capacity refusal of a direct successor (`used` of `limit` packs)
/// goes. On a lineage that cannot fold it stands. A bounded history refresh
/// never folds (its deadline is short), so it names the refusal
/// `TooManyChanges`, which leads to the full rebuild that does. A full
/// import hands it back to its caller to fold and run once more.
fn route_capacity_refusal(
    store: &HubStore,
    vehicle_id: Uuid,
    used: usize,
    limit: usize,
    bounded_refresh: bool,
) -> Result<ImportPass, SourceDbImportError> {
    let refused = SourceDbImportError::ImportBaseReplacementRefused { used, limit };
    if !lineage_can_fold(store, vehicle_id, LINEAGE_FOLD_MINIMUM_PACKS)? {
        return Err(refused);
    }
    if bounded_refresh {
        tracing::info!(packs = used, limit, "the sync history is full; the refresh leaves the fold to a full rebuild");
        return Err(SourceDbDirectError::HistoryCheckpointRequired(HistoryRefreshLimit::TooManyChanges).into());
    }
    Ok(ImportPass::CapacityRefused { vehicle_id, used, limit })
}

/// Folds the served lineage when it holds at least `minimum_packs` packs;
/// see [`fold_full_lineage_before_import`].
fn fold_lineage_from(
    store: &HubStore,
    publication_gate: &PublicationGate,
    cursor_key: &CursorKey,
    vehicle_id: Uuid,
    minimum_packs: usize,
    limits: crate::db::V2LineageRebaseLimits,
) -> Result<LineageFoldBeforeImport, SourceDbImportError> {
    let Some((_, _, head)) = store.v2_head(vehicle_id)? else {
        return Ok(LineageFoldBeforeImport::NotNeeded);
    };
    if !store.source_db_import_projection_state_exists(vehicle_id)? {
        return Ok(LineageFoldBeforeImport::NotNeeded);
    }
    let used = match store.v2_lineage_pack_count(vehicle_id) {
        Ok(used) => used,
        Err(_) => {
            tracing::warn!("the sync history's packs could not be counted; the import decides without a fold");
            return Ok(LineageFoldBeforeImport::Kept);
        }
    };
    if used < minimum_packs {
        return Ok(LineageFoldBeforeImport::NotNeeded);
    }
    // A head already found unfoldable is not built again at every import.
    if store.v2_lineage_rebase_refused(vehicle_id, head)? {
        return Ok(LineageFoldBeforeImport::Kept);
    }
    // A publication captured under an earlier recorder release stays pending
    // until an import replaces it, so it must not keep that import out (issue
    // #501). Any other pending publication still refuses the swap.
    let stale = pending_capture_from_earlier_source(store, publication_gate, vehicle_id)
        .unwrap_or_else(|reason| {
            tracing::warn!(reason, "the pending import capture was not verified; it keeps the sync history from folding");
            None
        });
    tracing::info!(packs = used, "the sync history is full; folding it into a fresh base before the import");
    let candidate = match store.build_v2_lineage_rebase(publication_gate, vehicle_id, cursor_key, limits, &|| false) {
        Ok(candidate) => candidate,
        Err(StoreError::LineageRebasePack(ProjectionPackError::InsufficientFreeSpace { required, available })) => {
            tracing::warn!(
                reason = "insufficient_free_space",
                "the full sync history could not be folded for lack of free space"
            );
            return Ok(LineageFoldBeforeImport::ShortOfRoom { required, available });
        }
        Err(error) => {
            tracing::warn!("the full sync history could not be folded; the import decides without a fold");
            if error.refuses_lineage_rebase() {
                refuse_lineage_fold(store, vehicle_id, head, "import_fold_refused");
            }
            return Ok(LineageFoldBeforeImport::Kept);
        }
    };
    let after = candidate.packs.len();
    let committed = if after < used {
        store
            .commit_v2_lineage_rebase_beside(publication_gate, &candidate, stale.as_ref())
            .map(Some)
    } else {
        Ok(None)
    };
    match committed {
        Ok(Some(head_sequence)) => {
            tracing::info!(
                before = used,
                after,
                head_sequence,
                "folded the full sync history into a fresh base; clients follow it through the rebase path"
            );
            Ok(LineageFoldBeforeImport::Folded { before: used, after })
        }
        outcome => {
            if outcome.is_err() {
                tracing::warn!("the fresh base was not served; the import decides without a fold");
            } else {
                tracing::info!(before = used, after, "a fresh base would not shrink the sync history; it is kept");
                refuse_lineage_fold(store, vehicle_id, head, "import_fold_not_smaller");
            }
            if store.discard_v2_lineage_rebase(publication_gate, candidate).is_err() {
                tracing::warn!("fresh base candidate packs left for startup repair");
            }
            Ok(LineageFoldBeforeImport::Kept)
        }
    }
}

/// Records that the served head cannot be folded, through the issue #106
/// request row (a request, then its refusal), so later imports skip the
/// build until the head changes. Best effort: a failure is only logged.
fn refuse_lineage_fold(store: &HubStore, vehicle_id: Uuid, head: Sha256Digest, reason: &str) {
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .and_then(|elapsed| i64::try_from(elapsed.as_millis()).ok())
        .unwrap_or(0);
    let recorded = store
        .request_v2_lineage_rebase(vehicle_id, head, reason, now_ms)
        .and_then(|_| store.refuse_v2_lineage_rebase(vehicle_id, head, reason));
    if recorded.is_err() {
        tracing::warn!("the unfoldable sync history head was not recorded");
    }
}
