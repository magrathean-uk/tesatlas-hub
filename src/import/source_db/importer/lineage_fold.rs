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
) -> Result<LineageFoldBeforeImport, SourceDbImportError> {
    fold_full_lineage_before_import(
        store,
        publication_gate,
        cursor_key,
        vehicle_id,
        ProtocolLimits::default().max_chunks,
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
/// import then decides on the lineage as it is.
fn fold_full_lineage_before_import(
    store: &HubStore,
    publication_gate: &PublicationGate,
    cursor_key: &CursorKey,
    vehicle_id: Uuid,
    max_chunks: usize,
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
        Err(error) => {
            tracing::warn!(%vehicle_id, %error, "the sync history's packs could not be counted; the import decides without a fold");
            return Ok(LineageFoldBeforeImport::Kept);
        }
    };
    if used < lineage_fold_trigger(max_chunks) {
        return Ok(LineageFoldBeforeImport::NotNeeded);
    }
    // A head already found unfoldable is not built again at every import.
    if store.v2_lineage_rebase_refused(vehicle_id, head)? {
        return Ok(LineageFoldBeforeImport::Kept);
    }
    tracing::info!(%vehicle_id, packs = used, limit = max_chunks, "the sync history is full; folding it into a fresh base before the import");
    let candidate = match store.build_v2_lineage_rebase(publication_gate, vehicle_id, cursor_key, limits, &|| false) {
        Ok(candidate) => candidate,
        Err(error) => {
            tracing::warn!(%vehicle_id, %error, "the full sync history could not be folded; the import decides without a fold");
            if error.refuses_lineage_rebase() {
                refuse_lineage_fold(store, vehicle_id, head, "import_fold_refused");
            }
            return Ok(LineageFoldBeforeImport::Kept);
        }
    };
    let after = candidate.packs.len();
    let committed = if after < used {
        store.commit_v2_lineage_rebase(publication_gate, &candidate).map(Some)
    } else {
        Ok(None)
    };
    match committed {
        Ok(Some(head_sequence)) => {
            tracing::info!(
                %vehicle_id,
                before = used,
                after,
                head_sequence,
                "folded the full sync history into a fresh base; clients follow it through the rebase path"
            );
            Ok(LineageFoldBeforeImport::Folded { before: used, after })
        }
        outcome => {
            if let Err(error) = &outcome {
                tracing::warn!(%vehicle_id, %error, "the fresh base was not served; the import decides without a fold");
            } else {
                tracing::info!(%vehicle_id, before = used, after, "a fresh base would not shrink the sync history; it is kept");
                refuse_lineage_fold(store, vehicle_id, head, "import_fold_not_smaller");
            }
            if let Err(error) = store.discard_v2_lineage_rebase(publication_gate, candidate) {
                tracing::warn!(%vehicle_id, %error, "fresh base candidate packs left for startup repair");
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
    if let Err(error) = recorded {
        tracing::warn!(%vehicle_id, %error, "the unfoldable sync history head was not recorded");
    }
}
