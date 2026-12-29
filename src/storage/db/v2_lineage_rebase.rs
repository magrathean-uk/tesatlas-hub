// SPDX-License-Identifier: AGPL-3.0-only

// The request for a fresh compatibility base (issue #106). A vehicle's 1.x
// compatibility lineage that has no collector-owned suffix left to compact
// cannot take another delta once it holds all the packs a client can hold.
// The collector records one request per vehicle, naming the head it saw, and
// keeps serving that head; a later step folds the lineage into one base. This
// file holds the request only: one `hub_metadata` row per vehicle, so it needs
// no schema step and travels with backups. This file is `include!`d into
// `db.rs`.

/// The `hub_metadata` key prefix of a vehicle's rebase request.
const V2_LINEAGE_REBASE_PREFIX: &str = "v2_lineage_rebase:";
/// The `hub_metadata` key prefix of the mark a swap leaves when the lineage it
/// retired held collector deltas: the fresh base holds their rows, and the
/// mark stands in for their spans as the vehicle's live history.
const V2_LINEAGE_REBASE_LIVE_PREFIX: &str = "v2_lineage_rebase_live:";
const V2_LINEAGE_REBASE_FORMAT: u32 = 1;
/// A transient failure waits one second, then doubles, up to one hour.
const V2_LINEAGE_REBASE_FIRST_DELAY_MS: i64 = 1_000;
const V2_LINEAGE_REBASE_LONGEST_DELAY_MS: i64 = 60 * 60 * 1_000;

fn v2_lineage_rebase_key(vehicle_id: Uuid) -> String {
    format!("{V2_LINEAGE_REBASE_PREFIX}{vehicle_id}")
}

/// Whether the request still waits for an attempt, or the head was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum V2LineageRebaseState {
    /// To be tried at `next_attempt_ms`.
    Requested,
    /// This head cannot be rebased (oversized, inexact or damaged); it is not
    /// tried again until the head changes.
    Refused,
}

/// The stored request: the head digest it names, its state and the earliest
/// time of the next attempt.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct V2LineageRebaseRequest {
    pub(crate) format: u32,
    /// The served head's digest (hex) at the time of the request.
    pub(crate) head_digest: String,
    pub(crate) state: V2LineageRebaseState,
    /// Why the collector asked, or why the head was refused.
    pub(crate) reason: String,
    pub(crate) next_attempt_ms: i64,
    /// Transient failures so far; the next delay doubles with it.
    #[serde(default)]
    pub(crate) attempts: u32,
}

impl V2LineageRebaseRequest {
    /// Due at its time. A time further ahead than the longest delay was written while
    /// the clock was wrong, so the request does not wait for it.
    fn is_due(&self, now_ms: i64) -> bool {
        let latest = now_ms.saturating_add(V2_LINEAGE_REBASE_LONGEST_DELAY_MS);
        self.state == V2LineageRebaseState::Requested
            && (self.next_attempt_ms <= now_ms || self.next_attempt_ms > latest)
    }

    /// Moves the next attempt out by the next doubled delay.
    fn defer(&mut self, now_ms: i64) {
        let delay = V2_LINEAGE_REBASE_FIRST_DELAY_MS
            .checked_shl(self.attempts.min(16))
            .unwrap_or(V2_LINEAGE_REBASE_LONGEST_DELAY_MS)
            .min(V2_LINEAGE_REBASE_LONGEST_DELAY_MS);
        self.attempts = self.attempts.saturating_add(1);
        self.next_attempt_ms = now_ms.saturating_add(delay);
    }
}

fn v2_lineage_rebase_request_in(
    connection: &Connection,
    vehicle_id: Uuid,
) -> Result<Option<V2LineageRebaseRequest>, StoreError> {
    Ok(metadata_value_in(connection, &v2_lineage_rebase_key(vehicle_id))?
        .and_then(|value| serde_json::from_str::<V2LineageRebaseRequest>(&value).ok())
        .filter(|request| request.format == V2_LINEAGE_REBASE_FORMAT))
}

/// Whether the vehicle has collector history in its served lineage: a live
/// delta span, or the mark of a swap that folded such deltas into its base
/// (REV-CX-ISS106 finding 6). Either fences the import base against
/// replacement.
fn v2_live_delta_history_in(connection: &Connection, vehicle_key: &str) -> Result<bool, StoreError> {
    let spans: bool = connection
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sync_live_delta_spans WHERE vehicle_id = ?1)",
            params![vehicle_key],
            |row| row.get(0),
        )
        .map_err(StoreError::Query)?;
    if spans {
        return Ok(true);
    }
    Ok(metadata_value_in(connection, &format!("{V2_LINEAGE_REBASE_LIVE_PREFIX}{vehicle_key}"))?.is_some())
}

fn put_v2_lineage_rebase_request_in(
    connection: &Connection,
    vehicle_id: Uuid,
    request: &V2LineageRebaseRequest,
) -> Result<(), StoreError> {
    let value = serde_json::to_string(request)
        .map_err(|error| StoreError::SyncMutation(format!("rebase request encoding: {error}")))?;
    put_metadata_in(connection, &v2_lineage_rebase_key(vehicle_id), &value)
}

impl HubStore {
    /// Probe the persistent collector-history fence while publication is gated.
    pub(crate) fn v2_live_delta_history(
        &self,
        _publication_gate: &PublicationGate,
        vehicle_id: Uuid,
    ) -> Result<bool, StoreError> {
        let connection = self.open_read_only_connection()?;
        connection.busy_timeout(Duration::ZERO).map_err(StoreError::Configure)?;
        v2_live_delta_history_in(&connection, &vehicle_id.to_string())
    }

    /// Records that the vehicle's served head needs a fresh base. Idempotent:
    /// a request, or a refusal, that already names this head digest is left
    /// as it is; one that names another head (or does not read back) is
    /// replaced by a new request that is due at `now_ms`. It changes no
    /// served lineage.
    pub(crate) fn request_v2_lineage_rebase(
        &self,
        vehicle_id: Uuid,
        head_digest: Sha256Digest,
        reason: &str,
        now_ms: i64,
    ) -> Result<V2LineageRebaseRequest, StoreError> {
        validate_timestamp("rebase request now_ms", now_ms)?;
        let head_digest = head_digest.to_string();
        let mut connection = self.open()?;
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(StoreError::Begin)?;
        if let Some(existing) = v2_lineage_rebase_request_in(&transaction, vehicle_id)?
            && existing.head_digest == head_digest
        {
            return Ok(existing);
        }
        let request = V2LineageRebaseRequest {
            format: V2_LINEAGE_REBASE_FORMAT,
            head_digest,
            state: V2LineageRebaseState::Requested,
            reason: reason.chars().filter(|c| !c.is_control()).take(64).collect(),
            next_attempt_ms: now_ms,
            attempts: 0,
        };
        put_v2_lineage_rebase_request_in(&transaction, vehicle_id, &request)?;
        transaction.commit().map_err(StoreError::Query)?;
        Ok(request)
    }

    /// Marks the request that names `head_digest` refused for `reason`, so it
    /// is not tried again until the head changes. A request for another head
    /// is left as it is. The step that attempts a rebase calls this.
    pub(crate) fn refuse_v2_lineage_rebase(
        &self,
        vehicle_id: Uuid,
        head_digest: Sha256Digest,
        reason: &str,
    ) -> Result<bool, StoreError> {
        let head_digest = head_digest.to_string();
        let mut connection = self.open()?;
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(StoreError::Begin)?;
        let Some(mut request) = v2_lineage_rebase_request_in(&transaction, vehicle_id)? else {
            return Ok(false);
        };
        if request.head_digest != head_digest {
            return Ok(false);
        }
        request.state = V2LineageRebaseState::Refused;
        request.reason = reason.chars().filter(|c| !c.is_control()).take(64).collect();
        put_v2_lineage_rebase_request_in(&transaction, vehicle_id, &request)?;
        transaction.commit().map_err(StoreError::Query)?;
        Ok(true)
    }

    /// Whether the vehicle's request names `head_digest` and was refused:
    /// that head cannot take a fresh base, so the importer does not fold it
    /// again until the head changes.
    pub(crate) fn v2_lineage_rebase_refused(
        &self,
        vehicle_id: Uuid,
        head_digest: Sha256Digest,
    ) -> Result<bool, StoreError> {
        let head_digest = head_digest.to_string();
        Ok(v2_lineage_rebase_request_in(&self.open_read_only_connection()?, vehicle_id)?.is_some_and(
            |request| request.state == V2LineageRebaseState::Refused && request.head_digest == head_digest,
        ))
    }

    /// The vehicle's stored request, when there is one that reads back.
    #[cfg(test)]
    pub(crate) fn v2_lineage_rebase_request(
        &self,
        vehicle_id: Uuid,
    ) -> Result<Option<V2LineageRebaseRequest>, StoreError> {
        let connection = self.open_read_only_connection()?;
        v2_lineage_rebase_request_in(&connection, vehicle_id)
    }

    /// Pushes the next attempt of every request that is due out by its next
    /// doubled delay and returns how many it moved. The publication thread
    /// calls it when it cannot attempt the requests at all (no cursor key, a
    /// busy gate), so a due request is asked for again at a growing interval,
    /// not at every supervisor step.
    pub(crate) fn defer_due_v2_lineage_rebases(&self, now_ms: i64) -> Result<usize, StoreError> {
        validate_timestamp("rebase request now_ms", now_ms)?;
        let mut connection = self.open()?;
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(StoreError::Begin)?;
        let mut deferred = 0;
        for (vehicle_id, mut request) in v2_lineage_rebase_requests_in(&transaction)? {
            if !request.is_due(now_ms) {
                continue;
            }
            request.defer(now_ms);
            put_v2_lineage_rebase_request_in(&transaction, vehicle_id, &request)?;
            deferred += 1;
        }
        transaction.commit().map_err(StoreError::Query)?;
        Ok(deferred)
    }
}

/// Every request that reads back, by vehicle.
fn v2_lineage_rebase_requests_in(
    connection: &Connection,
) -> Result<Vec<(Uuid, V2LineageRebaseRequest)>, StoreError> {
    let mut statement = connection
        .prepare("SELECT key, value FROM hub_metadata WHERE key LIKE 'v2_lineage_rebase:%' ORDER BY key")
        .map_err(StoreError::Query)?;
    let rows = statement
        .query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)))
        .map_err(StoreError::Query)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(StoreError::Query)?;
    Ok(rows
        .into_iter()
        .filter_map(|(key, value)| {
            let vehicle_id = key.strip_prefix(V2_LINEAGE_REBASE_PREFIX)?.parse().ok()?;
            let request = serde_json::from_str::<V2LineageRebaseRequest>(&value).ok()?;
            (request.format == V2_LINEAGE_REBASE_FORMAT).then_some((vehicle_id, request))
        })
        .collect())
}

/// Whether the store in `data_dir` holds a request that is due at `now_ms`.
/// It opens the catalogue read-only and writes nothing; a store that is
/// absent, not readable or without the table has none, and so has one whose
/// catalogue path the store's own admission refuses (a symlink, a foreign
/// owner or mode), as the read-only opener does (REV-CX-ISS106 finding 7).
pub fn v2_lineage_rebase_due(data_dir: &Path, now_ms: i64) -> bool {
    lineage_publication_due(data_dir, now_ms, false)
}

/// Check a new recorder car and state transitions such as sleep that can
/// follow the last session. Use the same read-only probe and publication
/// backoff. Neither a state transition nor a probe seals any coverage.
pub(crate) fn lineage_publication_due(data_dir: &Path, now_ms: i64, bootstrap: bool) -> bool {
    lineage_publication_probe(data_dir, now_ms, bootstrap).0
}

/// [`lineage_publication_due`], and with `bootstrap` the imported heads that
/// a recorded parked position now refuses, on the same connection. The caller
/// decides whether it has already tried those heads.
pub(crate) fn lineage_publication_probe(
    data_dir: &Path,
    now_ms: i64,
    bootstrap: bool,
) -> (bool, Vec<(Uuid, String)>) {
    let none = (false, Vec::new());
    let database = data_dir.join("hub.sqlite");
    if !matches!(admit_catalogue_paths(&database), Ok(CatalogueAdmission::Admitted)) {
        return none;
    }
    let Ok(connection) = Connection::open_with_flags(
        &database,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    ) else {
        return none;
    };
    if connection.busy_timeout(Duration::from_secs(1)).is_err() {
        return none;
    }
    let due = v2_lineage_rebase_requests_in(&connection)
        .is_ok_and(|requests| requests.iter().any(|(_, request)| request.is_due(now_ms)))
        || (bootstrap && recorder_bootstrap_due_in(&connection, now_ms));
    let imported = if bootstrap {
        recorder_unplanned_imported_heads_in(&connection).unwrap_or_default()
    } else {
        Vec::new()
    };
    (due, imported)
}

// The fresh base itself (issue #106, task b). Under the publication gate the
// served lineage is folded with the client application rule (base packs,
// then every delta in sequence order; the last mention of a key wins and a
// tombstone removes it; repeated base rows must be identical) into a scratch
// file, written as self-contained schema-2.1 packs, read back against the
// fold and signed. Nothing served changes: the catalogue is only read, and
// the candidate's packs are unreferenced until a swap catalogues them.

/// The rows of one fresh-base pack unless the receiver profile is lower.
const V2_LINEAGE_REBASE_ROWS_PER_PACK: u64 = 100_000;

/// The receiver profile a fresh base must fit and its target rows per pack.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct V2LineageRebaseLimits {
    pub(crate) protocol: ProtocolLimits,
    pub(crate) rows_per_pack: u64,
}

impl Default for V2LineageRebaseLimits {
    fn default() -> Self {
        Self {
            protocol: ProtocolLimits::default(),
            rows_per_pack: V2_LINEAGE_REBASE_ROWS_PER_PACK,
        }
    }
}

impl V2LineageRebaseLimits {
    /// The most base packs that leave the new lineage below the collector's
    /// compaction trigger (`max_chunks - 8`) with one change after it.
    pub(crate) fn base_pack_limit(&self) -> usize {
        let trigger = self
            .protocol
            .max_chunks
            .saturating_sub(self.protocol.max_chunks.min(8));
        trigger.saturating_sub(1)
    }
}

/// A verified fresh base for one vehicle, not yet served. `expected` is the
/// served lineage it was folded from, for the swap's compare-and-swap; the
/// packs are unreferenced until that swap, and
/// [`HubStore::discard_v2_lineage_rebase`] removes those this build created.
#[derive(Debug)]
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) struct V2LineageRebaseCandidate {
    pub(crate) vehicle_id: Uuid,
    pub(crate) expected: LineageManifestV2,
    pub(crate) binding: ProjectionBinding,
    /// Exact import revision observed before building the candidate.
    import_revision: Option<String>,
    /// Signed full-snapshot manifest of the new base, sequence
    /// `{sequence, sequence}`; ISS106c reserves that marker in the swap.
    pub(crate) manifest: SyncManifest,
    pub(crate) packs: Vec<crate::hub_pack::BuiltProjectionPack>,
    /// Rows per table of the fold the packs reproduce.
    pub(crate) rows: crate::hub_pack::LineageFoldCounts,
}

impl From<crate::hub_pack::LineageFoldError> for StoreError {
    fn from(error: crate::hub_pack::LineageFoldError) -> Self {
        match error {
            crate::hub_pack::LineageFoldError::Damaged(message) => {
                StoreError::LineageRebaseDamaged(message)
            }
            crate::hub_pack::LineageFoldError::Inexact(message) => {
                StoreError::LineageRebaseInexact(message)
            }
            crate::hub_pack::LineageFoldError::Scratch(error) => StoreError::LineageRebasePack(error),
            crate::hub_pack::LineageFoldError::Stopped => StoreError::LineageRebaseStopped,
        }
    }
}

impl StoreError {
    /// Whether this failure refuses the head for good (oversized, inexact or
    /// damaged), so the request is marked refused; every other failure of a
    /// rebase attempt is transient and the request is deferred.
    pub(crate) fn refuses_lineage_rebase(&self) -> bool {
        matches!(
            self,
            StoreError::LineageRebaseOversized { .. }
                | StoreError::LineageRebaseInexact(..)
                | StoreError::LineageRebaseDamaged(..)
        )
    }
}

/// A pack the writer refuses for its content cannot hold the fold as it is;
/// any other writer failure (space, I/O) is worth retrying.
fn lineage_rebase_pack_error(error: ProjectionPackError) -> StoreError {
    match error {
        ProjectionPackError::Invalid(_)
        | ProjectionPackError::TooManyRows
        | ProjectionPackError::Protocol(_) => StoreError::LineageRebaseInexact(error.to_string()),
        other => StoreError::LineageRebasePack(other),
    }
}

/// A served pack that is not on disk, or not its catalogued length, is
/// damage of the head wherever a rebase meets it (REV-CX-ISS106 finding 8).
fn lineage_rebase_missing_pack(error: StoreError) -> StoreError {
    match error {
        StoreError::LineagePackNotReady => {
            StoreError::LineageRebaseDamaged("a served pack is missing".to_owned())
        }
        other => other,
    }
}

#[cfg(test)]
thread_local! {
    static REBASE_FAIL_ENLARGED_WRITE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// A writer refusal at a target above the requested one: the pack outgrew a
/// byte or row ceiling, so no larger cut fits either.
fn lineage_rebase_pack_capacity_error(error: &ProjectionPackError) -> bool {
    use crate::protocol::ProtocolError;
    match error {
        ProjectionPackError::TooManyRows => true,
        ProjectionPackError::Protocol(error) => matches!(
            error,
            ProtocolError::CompressedSizeOutOfBounds(_)
                | ProtocolError::UncompressedSizeOutOfBounds(_)
                | ProtocolError::RowCountOutOfBounds(_)
                | ProtocolError::PackTooLarge
        ),
        // SQLITE_FULL also means a temporary shortage of disk or quota.
        // Preflight cannot guarantee either during the write. Only refuse
        // this head for a measured row or byte limit above.
        _ => false,
    }
}

impl HubStore {
    /// Folds the vehicle's served compatibility lineage into a verified,
    /// signed candidate base whose decoded rows equal the fold, or refuses:
    /// `LineageRebaseOversized` (more packs than [`V2LineageRebaseLimits::
    /// base_pack_limit`]), `LineageRebaseInexact` (repeated base rows that
    /// differ, a fold that is not one car's representable history, or a
    /// readback that differs) or `LineageRebaseDamaged` (a served pack that is
    /// missing or fails its digest, length or layout). `stop` is asked between
    /// packs; it ends the build with `LineageRebaseStopped`. The caller holds
    /// the publication gate; nothing in the catalogue is written, and on any
    /// failure the packs this build created are removed.
    pub(crate) fn build_v2_lineage_rebase(
        &self,
        publication_gate: &PublicationGate,
        vehicle_id: Uuid,
        cursor_key: &CursorKey,
        limits: V2LineageRebaseLimits,
        stop: &dyn Fn() -> bool,
    ) -> Result<V2LineageRebaseCandidate, StoreError> {
        let import_revision = metadata_value_in(
            &self.open_read_only_connection()?,
            &physical_v3_import_revision_key(vehicle_id),
        )?;
        let expected = self
            .lineage_manifest_for_vehicle_with_verification(
                vehicle_id,
                LineagePackVerification::MetadataOnly,
            )
            .map_err(lineage_rebase_missing_pack)?
            .ok_or(StoreError::LineageCatalogConflict)?;
        let binding = self.v2_projection_binding(vehicle_id)?;
        if expected.vehicle_id != binding.vehicle_id
            || expected.installation_id != binding.installation_id
            || expected.account_id != binding.account_id
            || expected.generation != binding.generation
        {
            return Err(StoreError::LineageCatalogConflict);
        }
        if expected.schema != crate::protocol::HUB_PROJECTION_SCHEMA_V1
            && expected.schema != HUB_PROJECTION_SCHEMA_V2
        {
            return Err(StoreError::LineageRebaseInexact(format!(
                "schema {}.{} has no typed fold",
                expected.schema.major, expected.schema.minor
            )));
        }
        let mut fold = crate::hub_pack::LineageFold::create(&self.packs_dir, binding.clone())?;
        let content_path = |pack: &TransportPack| {
            self.packs_dir
                .join("sha256")
                .join(format!("{}.sqlite.zst", pack.sha256))
        };
        for pack in &expected.base.packs {
            if stop() {
                return Err(StoreError::LineageRebaseStopped);
            }
            self.verify_lineage_pack_metadata(pack).map_err(|_| {
                StoreError::LineageRebaseDamaged(format!("pack {} is not readable", pack.sha256))
            })?;
            fold.apply_base_pack(pack, &content_path(pack))?;
        }
        for delta in &expected.deltas {
            if stop() {
                return Err(StoreError::LineageRebaseStopped);
            }
            self.verify_lineage_pack_metadata(&delta.pack).map_err(|_| {
                StoreError::LineageRebaseDamaged(format!(
                    "pack {} is not readable",
                    delta.pack.sha256
                ))
            })?;
            fold.apply_delta_pack(&delta.pack, &content_path(&delta.pack))?;
        }
        let rows = fold.finish()?;
        let sequence = self.next_full_snapshot_sequence_preview(vehicle_id)?;
        let range = SequenceRange {
            from_exclusive: sequence,
            to_inclusive: sequence,
        };
        let snapshot_id = Uuid::new_v4();
        let writer = ProjectionPackWriter::with_limits(self.packs_dir.clone(), limits.protocol);
        let pack_limit = limits.base_pack_limit();
        let mut packs: Vec<crate::hub_pack::BuiltProjectionPack> = Vec::new();
        // Cuts the fold at `target` rows a pack and writes the first
        // `write_limit` fragments; the rest are counted, so a refusal names
        // the exact number of packs. Returns the fragments the cut needs.
        // `oversized` is the refusal a capacity failure of a raised target
        // becomes.
        let cut = |target: u64,
                   write_limit: usize,
                   oversized: Option<usize>,
                   packs: &mut Vec<crate::hub_pack::BuiltProjectionPack>|
         -> Result<usize, StoreError> {
            let mut needed = 0_usize;
            fold.for_each_fragment(target, |fragment| {
                if stop() {
                    return Err(StoreError::LineageRebaseStopped);
                }
                needed += 1;
                if needed > write_limit {
                    return Ok(());
                }
                let request = ProjectionPackRequest {
                    pack_id: Uuid::new_v4(),
                    snapshot_id,
                    ordinal: u32::try_from(needed - 1).map_err(|_| StoreError::SequenceTooLarge)?,
                    binding: binding.clone(),
                    sequence: range,
                    snapshot: &fragment.snapshot,
                };
                let write = || {
                    #[cfg(test)]
                    if oversized.is_some() && REBASE_FAIL_ENLARGED_WRITE.replace(false) {
                        return Err(ProjectionPackError::Insert(rusqlite::Error::SqliteFailure(
                            rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_FULL),
                            None,
                        )));
                    }
                    writer.write_full_snapshot_with_states_and_updates(
                        &request,
                        &fragment.states,
                        &fragment.updates,
                    )
                };
                let built = write()
                    .map_err(|error| {
                        if let Some((digest, path)) = error.installed_object()
                            && self.remove_unretained_pack(publication_gate, digest, path).is_err()
                        {
                            tracing::warn!("failed rebase pack left for repair");
                        }
                        match oversized {
                            Some(needed) if lineage_rebase_pack_capacity_error(&error) => {
                                StoreError::LineageRebaseOversized {
                                    needed,
                                    limit: pack_limit,
                                }
                            }
                            _ => lineage_rebase_pack_error(error),
                        }
                    })?;
                packs.push(built);
                Ok(())
            })?;
            Ok(needed)
        };
        // A history that needs more packs than a base may hold at the
        // requested target is cut again at doubled targets, up to the
        // receiver's row ceiling, as the importer's fragmenter does; the
        // raised cuts only count until one fits (REV-CX-ISS106 finding 4).
        let ceiling = limits.protocol.max_rows_per_pack.max(limits.rows_per_pack);
        let mut needed = 0_usize;
        let written = (|| -> Result<(), StoreError> {
            let mut target = limits.rows_per_pack;
            needed = cut(target, pack_limit, None, &mut packs)?;
            if needed <= pack_limit || target >= ceiling {
                return Ok(());
            }
            let requested = needed;
            self.remove_rebase_candidate_packs(publication_gate, &packs)?;
            packs.clear();
            while needed > pack_limit && target < ceiling {
                target = target.saturating_mul(2).min(ceiling);
                needed = cut(target, 0, None, &mut packs)?;
            }
            if needed <= pack_limit {
                needed = cut(target, pack_limit, Some(requested), &mut packs)?;
            }
            Ok(())
        })();
        let verified = written
            .and_then(|()| {
                if needed > pack_limit {
                    return Err(StoreError::LineageRebaseOversized {
                        needed,
                        limit: pack_limit,
                    });
                }
                let located = packs
                    .iter()
                    .map(|pack| (pack.metadata.clone(), pack.path.clone()))
                    .collect::<Vec<_>>();
                fold.verify_readback(&located, stop)?;
                let total_rows = packs.iter().try_fold(0_u64, |total, pack| {
                    total
                        .checked_add(pack.metadata.row_count)
                        .ok_or(StoreError::SequenceTooLarge)
                })?;
                crate::hub_pack::signed_full_snapshot_manifest_with_limits(
                    &binding,
                    snapshot_id,
                    range,
                    &packs,
                    total_rows,
                    cursor_key,
                    limits.protocol,
                )
                .map_err(|error| match error {
                    ProjectionPackError::TooManyChunks
                    | ProjectionPackError::Protocol(
                        crate::protocol::ProtocolError::LineageAggregateLimitExceeded,
                    ) => StoreError::LineageRebaseOversized {
                        needed,
                        limit: pack_limit,
                    },
                    other => lineage_rebase_pack_error(other),
                })
            });
        match verified {
            Ok(manifest) => Ok(V2LineageRebaseCandidate {
                vehicle_id,
                expected,
                binding,
                import_revision,
                manifest,
                packs,
                rows,
            }),
            Err(error) => {
                if self.remove_rebase_candidate_packs(publication_gate, &packs).is_err() {
                    tracing::warn!("fresh base candidate packs left for startup repair");
                }
                Err(error)
            }
        }
    }

    /// Removes the packs a candidate created (never one it reused) while the
    /// caller holds the publication gate. Nothing served changes.
    pub(crate) fn discard_v2_lineage_rebase(
        &self,
        publication_gate: &PublicationGate,
        candidate: V2LineageRebaseCandidate,
    ) -> Result<(), StoreError> {
        self.remove_rebase_candidate_packs(publication_gate, &candidate.packs)
    }

    fn remove_rebase_candidate_packs(
        &self,
        publication_gate: &PublicationGate,
        packs: &[crate::hub_pack::BuiltProjectionPack],
    ) -> Result<(), StoreError> {
        let mut first_error = None;
        for pack in packs.iter().filter(|pack| pack.may_remove_unpublished_file()) {
            if let Err(error) =
                self.remove_unretained_pack(publication_gate, pack.metadata.sha256, &pack.path)
            {
                first_error.get_or_insert(error);
            }
        }
        first_error.map_or(Ok(()), Err)
    }

    /// The full-snapshot marker the next reservation would hand out, read
    /// without reserving it. Under the publication gate no other reservation
    /// can take it; the swap reserves it in its own transaction.
    pub(crate) fn next_full_snapshot_sequence_preview(
        &self,
        vehicle_id: Uuid,
    ) -> Result<u64, StoreError> {
        next_full_snapshot_sequence_in(&self.open_read_only_connection()?, vehicle_id)
    }
}

/// The full-snapshot marker the next reservation would hand out in
/// `connection`'s catalogue, as `next_full_snapshot_sequence_while_gated`
/// computes it.
fn next_full_snapshot_sequence_in(connection: &Connection, vehicle_id: Uuid) -> Result<u64, StoreError> {
    let next_counter: Option<i64> = connection
        .query_row(
            "SELECT next_sequence FROM vehicle_snapshot_sequences WHERE vehicle_id = ?1",
            params![vehicle_id.to_string()],
            |row| row.get(0),
        )
        .optional()
        .map_err(StoreError::Query)?;
    let catalog_head: Option<i64> = connection
        .query_row(
            "SELECT MAX(head_sequence) FROM (
                SELECT head_sequence FROM sync_manifests WHERE vehicle_id = ?1
                UNION ALL
                SELECT head_sequence FROM sync_heads WHERE vehicle_id = ?1
             )",
            params![vehicle_id.to_string()],
            |row| row.get(0),
        )
        .map_err(StoreError::Query)?;
    catalog_head
        .unwrap_or(0)
        .max(next_counter.unwrap_or(1).saturating_sub(1))
        .checked_add(1)
        .and_then(|sequence| u64::try_from(sequence).ok())
        .filter(|sequence| *sequence >= 1)
        .ok_or(StoreError::SequenceExhausted)
}

// The swap and the attempt (issue #106, task c). Under the publication gate
// the hand-back publication thread takes each due request, builds the fresh
// base (task b) and swaps it in one IMMEDIATE transaction: compare-and-swap
// on the folded lineage, the old lineage into an expiring checkpoint, the new
// base catalogued with the same binding, the import's projection state kept
// on the new base, the outbox made due and the request removed. The queued
// changes then publish as delta 1 on the new base through the collector's
// usual path; the swap consumes none of them.

/// What one attempt at a due rebase request did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum V2LineageRebaseOutcome {
    /// The fresh base serves at this head sequence; the old lineage is an
    /// expiring checkpoint.
    Rebased { head_sequence: u64 },
    /// An import publication is pending or an import generation is staging
    /// for the vehicle; the request was deferred.
    Withheld,
    /// The served head cannot be rebased (the reason code); it is not tried
    /// again until the head changes.
    Refused(&'static str),
    /// A transient failure (I/O, free space, stop, a head that moved); the
    /// request was deferred.
    Deferred(String),
    /// Another request replaced the one being settled; it is left unchanged.
    Superseded,
    /// The vehicle needs no fresh base any more (no served head, or one below
    /// the compaction trigger); the request was removed.
    Dropped,
}

/// The reason code a refusal records.
fn v2_lineage_rebase_refusal_code(error: &StoreError) -> &'static str {
    match error {
        StoreError::LineageRebaseOversized { .. } => "lineage_rebase_oversized",
        StoreError::LineageRebaseInexact(..) => "lineage_rebase_inexact",
        _ => "lineage_rebase_damaged",
    }
}

/// Whether an import holds the vehicle's lineage: a pending import
/// publication (issue #60) or an import generation still staging. Either may
/// publish on the served base, so the rebase waits for it.
fn v2_lineage_rebase_withheld_in(connection: &Connection, vehicle_id: Uuid) -> Result<bool, StoreError> {
    let holds = import_publication_holds_in(connection)?;
    if holds.all || holds.pending(vehicle_id) {
        return Ok(true);
    }
    import_generation_staging_in(connection, vehicle_id)
}

/// Whether an import generation of the vehicle is still staging.
fn import_generation_staging_in(connection: &Connection, vehicle_id: Uuid) -> Result<bool, StoreError> {
    connection
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM import_generations
                            WHERE vehicle_id = ?1 AND status = 'staging')",
            params![vehicle_id.to_string()],
            |row| row.get(0),
        )
        .map_err(StoreError::ImportGeneration)
}

/// Whether anything but the publication `stale` holds the vehicle's lineage
/// (issue #501). `stale` must still be recorded exactly as the caller read it,
/// committed under `binding`, replacing nothing, and name the vehicle's
/// current import revision, unchanged since the candidate was built. An
/// adopted capture is safe only if the kept record still names that capture.
fn v2_lineage_rebase_withheld_beside_in(
    connection: &Connection,
    binding: &ProjectionBinding,
    stale: &ImportPublicationIntent,
    expected_revision: Option<&str>,
) -> Result<bool, StoreError> {
    let vehicle_id = binding.vehicle_id;
    if import_publication_holds_in(connection)?.all {
        return Ok(true);
    }
    let recorded = metadata_value_in(connection, &import_publication_intent_key(vehicle_id))?
        .and_then(|value| serde_json::from_str::<ImportPublicationIntent>(&value).ok());
    // A second key can parse as the same vehicle (for example, an uppercase
    // UUID). It is a separate hold even when it names the same generation.
    if import_publication_intents_in(connection)?
        .iter()
        .filter(|(vehicle, _)| *vehicle == vehicle_id)
        .count() != 1
    {
        return Ok(true);
    }
    let revision_value = metadata_value_in(connection, &physical_v3_import_revision_key(vehicle_id))?;
    if revision_value.as_deref() != expected_revision {
        return Ok(true);
    }
    let Some(value) = revision_value else {
        return Ok(true);
    };
    // Do not treat a newer or damaged revision format as one we understand.
    let fields = serde_json::from_str::<serde_json::Value>(&value).ok();
    if !fields.as_ref().and_then(|value| value.as_object()).is_some_and(|fields| {
        fields.keys().all(|key| matches!(key.as_str(), "run_id" | "kept" | "head" | "completed_dates"))
            && fields.get("completed_dates").is_none_or(|dates| {
                dates.is_null() || dates.as_object().is_some_and(|dates| {
                    dates.keys().all(|key| matches!(key.as_str(), "drive_end_ms" | "charge_end_ms"))
                })
            })
    }) {
        return Ok(true);
    }
    let revision: PhysicalV3ImportRevision = serde_json::from_str(&value)
        .map_err(|_| StoreError::PhysicalV3AdmissionConflict)?;
    let capture_generation = stale.kept.archive.as_ref().map(|archive| archive.generation);
    if recorded.as_ref() != Some(stale)
        || !stale.committed
        || stale.superseding.is_some()
        || &stale.binding != binding
        || revision.run_id != stale.run_id
        || (revision.head.is_some() && (revision.kept.is_none() || revision.kept != capture_generation))
        || revision.completed_dates != stale.completed_dates
        || (revision.kept.is_some() && revision.kept != capture_generation)
    {
        return Ok(true);
    }
    if revision.kept.is_some() {
        let kept = metadata_value_in(connection, &physical_v3_kept_key(vehicle_id))?
            .and_then(|value| serde_json::from_str::<PhysicalV3Kept>(&value).ok());
        if kept.as_ref() != Some(&stale.kept) {
            return Ok(true);
        }
    }
    import_generation_staging_in(connection, vehicle_id)
}

/// Only the two projection heads and the bridge reference the base snapshot.
/// Their rows refer to the vehicle, so moving those three references before
/// retirement keeps the inventory in place, including the older row layout.
const REBASE_IMPORT_HEADS: [&str; 3] = [
    crate::db::import_table_names::import_projection_heads_table!(),
    crate::db::import_table_names::import_projection_state_heads_table!(),
    crate::db::import_table_names::import_projection_state_bridges_table!(),
];

fn move_rebased_import_heads_in_transaction(
    transaction: &Transaction<'_>,
    vehicle_key: &str,
    from: Uuid,
    to: Uuid,
    sequence: i64,
) -> Result<(), StoreError> {
    // The replacement base is published later in this same immediate
    // transaction. Keep foreign keys enforced at commit. SQLite resets
    // deferral on commit or rollback; never clear it between statements.
    let enabled: bool = transaction
        .query_row("PRAGMA foreign_keys", [], |row| row.get(0))
        .map_err(StoreError::LineageCatalog)?;
    if !enabled {
        return Err(StoreError::LineageCatalogConflict);
    }
    transaction
        .pragma_update(None, "defer_foreign_keys", true)
        .map_err(StoreError::LineageCatalog)?;
    let old = from.to_string();
    let new = to.to_string();
    for table in REBASE_IMPORT_HEADS {
        transaction
            .execute(
                &format!(
                    "UPDATE main.\"{table}\" SET base_snapshot_id = ?3, head_sequence = ?4
                     WHERE vehicle_id = ?1 AND base_snapshot_id = ?2"
                ),
                params![vehicle_key, old, new, sequence],
            )
            .map_err(StoreError::LineageCatalog)?;
        // An absent head is valid. A mismatched one must never follow the
        // old base's ON DELETE CASCADE or be adopted by another vehicle.
        let conflict: bool = transaction
            .query_row(
                &format!(
                    "SELECT EXISTS(SELECT 1 FROM main.\"{table}\"
                     WHERE base_snapshot_id = ?2
                        OR (vehicle_id = ?1 AND (base_snapshot_id <> ?3 OR head_sequence <> ?4))
                        OR (vehicle_id <> ?1 AND base_snapshot_id = ?3))"
                ),
                params![vehicle_key, old, new, sequence],
                |row| row.get(0),
            )
            .map_err(StoreError::LineageCatalog)?;
        if conflict {
            return Err(StoreError::LineageCatalogConflict);
        }
    }
    Ok(())
}

/// The swap, as one step of `transaction`; commits nothing. Returns the new
/// head sequence. Every refusal leaves the transaction to roll back. `stale`
/// is the one pending import publication the swap may leave pending.
fn swap_v2_lineage_rebase_in_transaction(
    transaction: &Transaction<'_>,
    candidate: &V2LineageRebaseCandidate,
    stale: Option<&ImportPublicationIntent>,
) -> Result<u64, StoreError> {
    let vehicle_id = candidate.vehicle_id;
    let vehicle_key = vehicle_id.to_string();
    let manifest = &candidate.manifest;
    let expected = &candidate.expected;
    if manifest.vehicle_id != vehicle_id
        || expected.vehicle_id != vehicle_id
        || candidate.binding.vehicle_id != vehicle_id
        || manifest.snapshot_id == expected.base.snapshot_id
        || manifest.head_sequence <= expected.head_sequence
    {
        return Err(StoreError::LineageCatalogConflict);
    }
    let withheld = match stale {
        Some(stale) => v2_lineage_rebase_withheld_beside_in(
            transaction, &candidate.binding, stale, candidate.import_revision.as_deref(),
        )?,
        None => v2_lineage_rebase_withheld_in(transaction, vehicle_id)?,
    };
    if withheld {
        return Err(StoreError::LineageCatalogConflict);
    }
    // The marker the build signed must still be the next one; reserve it.
    let sequence = manifest.head_sequence;
    if next_full_snapshot_sequence_in(transaction, vehicle_id)? != sequence {
        return Err(StoreError::LineageCatalogConflict);
    }
    let head_sequence = i64::try_from(sequence).map_err(|_| StoreError::SequenceTooLarge)?;
    transaction
        .execute(
            "INSERT INTO vehicle_snapshot_sequences (vehicle_id, next_sequence)
             VALUES (?1, ?2)
             ON CONFLICT(vehicle_id) DO UPDATE SET
                next_sequence = MAX(vehicle_snapshot_sequences.next_sequence, excluded.next_sequence)",
            params![
                vehicle_key.as_str(),
                head_sequence.checked_add(1).ok_or(StoreError::SequenceExhausted)?
            ],
        )
        .map_err(StoreError::Query)?;
    move_rebased_import_heads_in_transaction(
        transaction,
        &vehicle_key,
        expected.base.snapshot_id,
        manifest.snapshot_id,
        head_sequence,
    )?;
    // The spans of folded collector deltas go with them; their mark stays.
    let live_history = v2_live_delta_history_in(transaction, &vehicle_key)?;
    // Compare-and-swap on the folded lineage, then its checkpoint.
    retire_rebased_lineage_in_transaction(transaction, expected, &candidate.binding)?;
    if live_history {
        put_metadata_in(
            transaction,
            &format!("{V2_LINEAGE_REBASE_LIVE_PREFIX}{vehicle_key}"),
            "1",
        )?;
    }
    publish_manifest_in_transaction(transaction, manifest, Some(&candidate.binding))?;
    // The source fingerprint an import recorded stays current on the base
    // that holds its rows.
    transaction
        .execute(
            "UPDATE snapshot_fingerprints SET snapshot_id = ?2, head_sequence = ?3
              WHERE vehicle_id = ?1 AND snapshot_id = ?4",
            params![
                vehicle_key.as_str(),
                manifest.snapshot_id.to_string(),
                head_sequence,
                expected.base.snapshot_id.to_string(),
            ],
        )
        .map_err(StoreError::PublishManifest)?;
    // The queued changes are due at once, as delta 1 on the new base.
    transaction
        .execute(
            "UPDATE export_outbox SET next_attempt_ms = 0, attempts = 0, last_error = NULL
              WHERE vehicle_id = ?1",
            params![vehicle_key.as_str()],
        )
        .map_err(StoreError::Query)?;
    transaction
        .execute(
            "DELETE FROM hub_metadata WHERE key = ?1",
            params![v2_lineage_rebase_key(vehicle_id)],
        )
        .map_err(StoreError::Query)?;
    Ok(sequence)
}

impl HubStore {
    /// Serves `candidate` in place of the lineage it was folded from, in one
    /// IMMEDIATE transaction, and returns the new head sequence. It refuses
    /// with `LineageCatalogConflict`, changing nothing, when the served
    /// lineage, its binding or the next full-snapshot marker is no longer
    /// what the build saw, or when an import holds the vehicle. The caller
    /// holds the publication gate and discards the candidate on a refusal.
    pub(crate) fn commit_v2_lineage_rebase(
        &self,
        publication_gate: &PublicationGate,
        candidate: &V2LineageRebaseCandidate,
    ) -> Result<u64, StoreError> {
        self.commit_v2_lineage_rebase_beside(publication_gate, candidate, None)
    }

    /// [`Self::commit_v2_lineage_rebase`] for a full import that has verified
    /// the capture of the pending publication `stale` and cannot finish it
    /// (issue #501). The swap leaves that publication, its capture and the
    /// physical head's admission as they are, and refuses if anything else
    /// holds the vehicle or `stale` is no longer what the caller verified.
    pub(crate) fn commit_v2_lineage_rebase_beside(
        &self,
        _publication_gate: &PublicationGate,
        candidate: &V2LineageRebaseCandidate,
        stale: Option<&ImportPublicationIntent>,
    ) -> Result<u64, StoreError> {
        let mut connection = self.open()?;
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(StoreError::Begin)?;
        let sequence = swap_v2_lineage_rebase_in_transaction(&transaction, candidate, stale)?;
        transaction.commit().map_err(StoreError::LineageCatalog)?;
        Ok(sequence)
    }

    /// The swap run to its last statement and rolled back, as a crash before
    /// its commit leaves the catalogue.
    #[cfg(test)]
    pub(crate) fn rolled_back_v2_lineage_rebase(
        &self,
        _publication_gate: &PublicationGate,
        candidate: &V2LineageRebaseCandidate,
        stale: Option<&ImportPublicationIntent>,
    ) -> Result<u64, StoreError> {
        let mut connection = self.open()?;
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(StoreError::Begin)?;
        let sequence = swap_v2_lineage_rebase_in_transaction(&transaction, candidate, stale)?;
        transaction.rollback().map_err(StoreError::LineageCatalog)?;
        Ok(sequence)
    }

    /// Whether an import base publication on the vehicle is refused by the
    /// unplanned-seam guard (design M03-SEAM-R3).
    #[cfg(test)]
    pub(crate) fn unplanned_import_seam_refused(&self, vehicle_id: Uuid) -> Result<bool, StoreError> {
        let connection = self.open()?;
        match refuse_unplanned_import_seam_in_transaction(&connection, &vehicle_id.to_string()) {
            Ok(()) => Ok(false),
            Err(StoreError::ImportGenerationConflict) => Ok(true),
            Err(other) => Err(other),
        }
    }

    /// Attempts every rebase request that is due at `now_ms`, one vehicle
    /// after another, under the caller's publication gate. A refusal of the
    /// head (oversized, inexact, damaged) marks the request refused; any
    /// transient failure defers it by the doubled delay. `stop` is asked
    /// between vehicles and inside each build.
    pub(crate) fn rebase_due_v2_lineages(
        &self,
        publication_gate: &PublicationGate,
        cursor_key: &CursorKey,
        now_ms: i64,
        limits: V2LineageRebaseLimits,
        stop: &dyn Fn() -> bool,
    ) -> Result<Vec<(Uuid, V2LineageRebaseOutcome)>, StoreError> {
        validate_timestamp("rebase request now_ms", now_ms)?;
        let due = v2_lineage_rebase_requests_in(&self.open_read_only_connection()?)?
            .into_iter()
            .filter(|(_, request)| request.is_due(now_ms))
            .collect::<Vec<_>>();
        let mut outcomes = Vec::with_capacity(due.len());
        for (vehicle_id, request) in due {
            if stop() {
                break;
            }
            let outcome = self.rebase_v2_lineage(
                publication_gate,
                vehicle_id,
                &request,
                cursor_key,
                now_ms,
                limits,
                stop,
            )?;
            outcomes.push((vehicle_id, outcome));
        }
        Ok(outcomes)
    }

    #[allow(clippy::too_many_arguments)]
    fn rebase_v2_lineage(
        &self,
        publication_gate: &PublicationGate,
        vehicle_id: Uuid,
        request: &V2LineageRebaseRequest,
        cursor_key: &CursorKey,
        now_ms: i64,
        limits: V2LineageRebaseLimits,
        stop: &dyn Fn() -> bool,
    ) -> Result<V2LineageRebaseOutcome, StoreError> {
        if v2_lineage_rebase_withheld_in(&self.open_read_only_connection()?, vehicle_id)? {
            self.defer_v2_lineage_rebase(vehicle_id, now_ms)?;
            return Ok(V2LineageRebaseOutcome::Withheld);
        }
        let Some((_, _, head)) = self.v2_head(vehicle_id)? else {
            self.drop_v2_lineage_rebase(vehicle_id, &request.head_digest)?;
            return Ok(V2LineageRebaseOutcome::Dropped);
        };
        let packs = match self.v2_lineage_pack_count(vehicle_id).map_err(lineage_rebase_missing_pack) {
            Ok(packs) => packs,
            Err(error) => {
                if error.refuses_lineage_rebase() && request.head_digest != head.to_string() {
                    self.retarget_v2_lineage_rebase(vehicle_id, request, head)?;
                }
                return self.settle_failed_v2_lineage_rebase(vehicle_id, head, now_ms, error);
            }
        };
        let trigger = limits
            .protocol
            .max_chunks
            .saturating_sub(limits.protocol.max_chunks.min(8));
        if packs < trigger {
            self.drop_v2_lineage_rebase(vehicle_id, &request.head_digest)?;
            return Ok(V2LineageRebaseOutcome::Dropped);
        }
        if request.head_digest != head.to_string() {
            // The head moved since the request (a lost swap, or more
            // publications into the slots left); the lineage still needs a
            // fresh base, so the request now names the served head.
            self.retarget_v2_lineage_rebase(vehicle_id, request, head)?;
        }
        let candidate =
            match self.build_v2_lineage_rebase(publication_gate, vehicle_id, cursor_key, limits, stop) {
                Ok(candidate) => candidate,
                Err(error) => return self.settle_failed_v2_lineage_rebase(vehicle_id, head, now_ms, error),
            };
        // A stop during the readback's last pack, or after it, still wins
        // over the swap (REV-CX-ISS106 finding 2).
        let committed = if stop() {
            Err(StoreError::LineageRebaseStopped)
        } else if candidate.expected.head_digest == head {
            self.commit_v2_lineage_rebase(publication_gate, &candidate)
        } else {
            Err(StoreError::LineageCatalogConflict)
        };
        match committed {
            Ok(head_sequence) => Ok(V2LineageRebaseOutcome::Rebased { head_sequence }),
            Err(error) => {
                if self.discard_v2_lineage_rebase(publication_gate, candidate).is_err() {
                    tracing::warn!("fresh base candidate packs left for startup repair");
                }
                self.settle_failed_v2_lineage_rebase(vehicle_id, head, now_ms, error)
            }
        }
    }

    /// Records a failed attempt: refused for the head when the failure
    /// refuses it, otherwise deferred.
    fn settle_failed_v2_lineage_rebase(
        &self,
        vehicle_id: Uuid,
        head: Sha256Digest,
        now_ms: i64,
        error: StoreError,
    ) -> Result<V2LineageRebaseOutcome, StoreError> {
        if error.refuses_lineage_rebase() {
            let code = v2_lineage_rebase_refusal_code(&error);
            tracing::warn!(%code, "the compatibility lineage cannot take a fresh base");
            if self.refuse_v2_lineage_rebase(vehicle_id, head, code)? {
                return Ok(V2LineageRebaseOutcome::Refused(code));
            }
            return Ok(V2LineageRebaseOutcome::Superseded);
        }
        tracing::info!("the fresh compatibility base waits for another attempt");
        self.defer_v2_lineage_rebase(vehicle_id, now_ms)?;
        Ok(V2LineageRebaseOutcome::Deferred(error.to_string()))
    }

    /// Defers the vehicle's request, when it is still a request, by its next
    /// doubled delay.
    fn defer_v2_lineage_rebase(&self, vehicle_id: Uuid, now_ms: i64) -> Result<(), StoreError> {
        let mut connection = self.open()?;
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(StoreError::Begin)?;
        if let Some(mut request) = v2_lineage_rebase_request_in(&transaction, vehicle_id)?
            && request.state == V2LineageRebaseState::Requested
        {
            request.defer(now_ms);
            put_v2_lineage_rebase_request_in(&transaction, vehicle_id, &request)?;
        }
        transaction.commit().map_err(StoreError::Query)
    }

    /// Makes the vehicle's request, still naming `request`'s head, name the
    /// served head instead; its state, reason and schedule are kept.
    fn retarget_v2_lineage_rebase(
        &self,
        vehicle_id: Uuid,
        request: &V2LineageRebaseRequest,
        head: Sha256Digest,
    ) -> Result<(), StoreError> {
        let mut connection = self.open()?;
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(StoreError::Begin)?;
        if let Some(mut stored) = v2_lineage_rebase_request_in(&transaction, vehicle_id)?
            && stored.head_digest == request.head_digest
        {
            stored.head_digest = head.to_string();
            put_v2_lineage_rebase_request_in(&transaction, vehicle_id, &stored)?;
        }
        transaction.commit().map_err(StoreError::Query)
    }

    /// Removes the vehicle's request when it still names `head_digest`.
    fn drop_v2_lineage_rebase(&self, vehicle_id: Uuid, head_digest: &str) -> Result<(), StoreError> {
        let mut connection = self.open()?;
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(StoreError::Begin)?;
        if v2_lineage_rebase_request_in(&transaction, vehicle_id)?
            .is_some_and(|stored| stored.head_digest == head_digest)
        {
            transaction
                .execute(
                    "DELETE FROM hub_metadata WHERE key = ?1",
                    params![v2_lineage_rebase_key(vehicle_id)],
                )
                .map_err(StoreError::Query)?;
        }
        transaction.commit().map_err(StoreError::Query)
    }
}

#[cfg(test)]
mod lineage_rebase_fold_tests {
    use super::*;

    include!("tests/lineage_rebase_fold.rs");

    #[test]
    fn rebase_failed_install_removes_new_object() {
        let temporary = crate::private_tempdir().expect("temporary store");
        let store = HubStore::initialize(temporary.path()).expect("store");
        let (_, lineage) = fold_test_imported_base(&store, false, |car_id| {
            fold_test_base_fragments(car_id, false)
        });
        let files = fold_test_files(&store);

        let gate = store.try_acquire_publication_gate().expect("publication gate");
        let fault = crate::durability_fault::inject(
            crate::durability_fault::DurabilityFaultPoint::PackFinalDirectoryFsync,
        );
        let error = store
            .build_v2_lineage_rebase(
                &gate,
                lineage.vehicle_id,
                &fold_test_key(),
                V2LineageRebaseLimits::default(),
                &|| false,
            )
            .expect_err("directory sync failure");
        drop(fault);

        assert!(matches!(
            error,
            StoreError::LineageRebasePack(ProjectionPackError::InstalledThenFailed { .. })
        ));
        assert_eq!(fold_test_files(&store), files);
        assert_eq!(
            store.lineage_manifest_for_vehicle(lineage.vehicle_id).unwrap().as_ref(),
            Some(&lineage)
        );
    }

    #[test]
    fn stale_rebase_request_is_settled_for_current_damaged_head() {
        let temporary = crate::private_tempdir().expect("temporary store");
        let store = HubStore::initialize(temporary.path()).expect("store");
        let (_, lineage) = fold_test_imported_base(&store, false, |car_id| {
            fold_test_base_fragments(car_id, false)
        });
        let now_ms = 2_000;
        let stale = V2LineageRebaseRequest {
            format: V2_LINEAGE_REBASE_FORMAT,
            head_digest: Sha256Digest::of_bytes(b"older head").to_string(),
            state: V2LineageRebaseState::Requested,
            reason: "fixture".to_owned(),
            next_attempt_ms: now_ms,
            attempts: 0,
        };
        let mut connection = store.open().expect("catalogue");
        let transaction = connection.transaction().expect("transaction");
        put_v2_lineage_rebase_request_in(&transaction, lineage.vehicle_id, &stale)
            .expect("stale request");
        transaction.commit().expect("request commit");
        fs::remove_file(
            store
                .packs_dir()
                .join("sha256")
                .join(format!("{}.sqlite.zst", lineage.base.packs[0].sha256)),
        )
        .expect("missing served pack");

        let gate = store.try_acquire_publication_gate().expect("publication gate");
        store
            .rebase_due_v2_lineages(
                &gate,
                &fold_test_key(),
                now_ms,
                V2LineageRebaseLimits::default(),
                &|| false,
            )
            .expect("rebase step");
        let settled = store
            .v2_lineage_rebase_request(lineage.vehicle_id)
            .expect("request read")
            .expect("request retained");
        assert_eq!(settled.head_digest, lineage.head_digest.to_string());
        assert_eq!(settled.state, V2LineageRebaseState::Refused);
        assert!(!settled.is_due(now_ms));

        let replacement = store
            .request_v2_lineage_rebase(
                lineage.vehicle_id,
                Sha256Digest::of_bytes(b"replacement head"),
                "replacement",
                now_ms,
            )
            .expect("replacement request");
        let outcome = store
            .settle_failed_v2_lineage_rebase(
                lineage.vehicle_id,
                lineage.head_digest,
                now_ms,
                StoreError::LineageRebaseDamaged("fixture".to_owned()),
            )
            .expect("superseded settlement");
        assert_eq!(outcome, V2LineageRebaseOutcome::Superseded);
        assert_eq!(
            store
                .v2_lineage_rebase_request(lineage.vehicle_id)
                .expect("request read"),
            Some(replacement)
        );
    }
}
