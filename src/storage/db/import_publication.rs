// SPDX-License-Identifier: AGPL-3.0-only

// An import's publication intent and the import revision its physical head
// must carry (issue #60). Before an import's first catalogue commit it writes
// a private capture (its raw physical stage as a kept archive, its source
// sessions and its schema-2.2 source facts) and records an intent naming it.
// The commit that consumes the import's generation marks that intent
// committed and makes the run the vehicle's import revision in the same
// transaction, so every earlier physical head is refused from that commit
// on. A physical head is served again only once a publication stamps it
// with that revision. A restart finishes a committed intent from its capture
// alone; an uncommitted one is dropped.

/// What an import recorded before its first commit, so a restart can finish
/// its schema-2.2 and physical publication without the source (issue #60).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct ImportPublicationIntent {
    /// The import generation whose commit makes this capture current.
    pub(crate) run_id: Uuid,
    pub(crate) binding: ProjectionBinding,
    /// The capture's kept pair: the raw physical stage as a kept archive
    /// and the source sessions, as the vehicle's kept record will name them.
    pub(crate) kept: PhysicalV3Kept,
    /// SHA-256 of the captured schema-2.2 source facts.
    pub(crate) updates: String,
    /// Bounded source-position ranges read from the same exported snapshot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) position_checkpoint: Option<crate::source_db_reader::SourceDbPositionCheckpoint>,
    /// Only this refresh checked the prior prefix. A restarted publication
    /// must invalidate the whole changed range as before.
    #[serde(skip)]
    pub(crate) route_append: Option<crate::source_db_reader::VerifiedRouteAppend>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) completed_dates: Option<CompletedHistoryDates>,
    /// Without a checkpoint: the drives whose stored route is not what this
    /// import captured. The commit that consumes `run_id` drops those routes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) unproved_routes: Vec<i64>,
    /// Set by the commit that consumed `run_id`.
    #[serde(default)]
    pub(crate) committed: bool,
    /// The vehicle's committed intent this still-staging run would replace
    /// (issue #60 review, finding 4): it stays live until this run commits,
    /// and an abort, or a restart before that commit, puts it back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) superseding: Option<Box<ImportPublicationIntent>>,
}

/// The vehicle's import revision (issue #60): the last committed import with
/// a publication intent, the kept generation adopted for it, and the physical
/// head published for it. While a revision is recorded only `head` is served.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct PhysicalV3ImportRevision {
    pub(crate) run_id: Uuid,
    #[serde(default)]
    pub(crate) kept: Option<Uuid>,
    #[serde(default)]
    pub(crate) head: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) completed_dates: Option<CompletedHistoryDates>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct CompletedHistoryDates {
    pub(crate) drive_end_ms: Option<i64>,
    pub(crate) charge_end_ms: Option<i64>,
}

/// Verified objects and predecessor metadata for a single history import.
/// Its immutable files are already durable. Only the finaliser may switch
/// the catalogue to these objects.
pub(crate) struct PreparedHistorySuccessor<'a> {
    pub(crate) intent: &'a ImportPublicationIntent,
    pub(crate) expected_kept: Option<PhysicalV3Kept>,
    pub(crate) expected_manifest: Option<Uuid>,
    pub(crate) updates: crate::updates_delivery::BuiltProductionUpdates,
    pub(crate) physical: PreparedHistoryPhysicalHead,
    pub(crate) coverage: Option<String>,
    pub(crate) repair_layer: Option<PhysicalV3RepairLayer>,
    pub(crate) repair_pre_rows: Vec<([u8; 32], crate::import::broken_drive_repair::layer::ComponentPreRows)>,
}

impl PreparedHistorySuccessor<'_> {
    fn check_predecessor(&self, transaction: &Transaction<'_>, run: Uuid, binding: &ProjectionBinding) -> Result<(), StoreError> {
        if self.intent.run_id != run || &self.intent.binding != binding {
            return Err(StoreError::ImportGenerationConflict);
        }
        let current = transaction.query_row(
            "SELECT snapshot_id FROM sync_manifests WHERE vehicle_id = ?1
              AND json_extract(manifest_json, '$.mode') = 'full_snapshot'
             ORDER BY head_sequence DESC LIMIT 1",
            [binding.vehicle_id.to_string()],
            |row| row.get::<_, String>(0),
        ).optional().map_err(StoreError::Query)?;
        if current != self.expected_manifest.map(|id| id.to_string()) {
            return Err(StoreError::ImportGenerationConflict);
        }
        Ok(())
    }

    fn write(&self, store: &HubStore, transaction: &Transaction<'_>) -> Result<(), StoreError> {
        let vehicle = self.intent.binding.vehicle_id;
        let snapshot = self.physical.publication().admission.snapshot_id;
        if let crate::updates_delivery::BuiltProductionUpdates::New(candidate) = &self.updates {
            publish_schema_22_manifest_in(transaction, &candidate.manifest)?;
        }
        for (key, before) in &self.repair_pre_rows {
            if !HubStore::record_drive_repair_pre_rows_in(transaction, vehicle, key, before)? {
                return Err(StoreError::ImportGenerationConflict);
            }
        }
        self.physical.write(transaction, store.packs_dir())?;
        if let Some(coverage) = &self.coverage {
            HubStore::record_physical_v3_seam_planned_in(transaction, vehicle, snapshot, coverage)?;
        }
        HubStore::record_physical_v3_repair_layer_in(transaction, vehicle, snapshot, self.repair_layer.as_ref())?;
        finish_history_import_revision_in(transaction, self.intent, self.expected_kept.as_ref(), snapshot)?;
        if !store.physical_v3_admission_served_in(transaction, vehicle, snapshot)? {
            return Err(StoreError::ImportGenerationConflict);
        }
        Ok(())
    }
}

const IMPORT_PUBLICATION_INTENT_PREFIX: &str = "import_publication_intent:";

/// Marks a still-staging import generation that changes history without a
/// recovery capture (a compatibility import, review finding 3); its value is
/// the vehicle. Every marker is stale once the store reopens, as its run is.
const UNCAPTURED_IMPORT_PREFIX: &str = "import_publication_uncaptured:";

fn uncaptured_import_key(run_id: Uuid) -> String {
    format!("{UNCAPTURED_IMPORT_PREFIX}{run_id}")
}

fn import_publication_intent_key(vehicle_id: Uuid) -> String {
    format!("{IMPORT_PUBLICATION_INTENT_PREFIX}{vehicle_id}")
}

fn physical_v3_import_revision_key(vehicle_id: Uuid) -> String {
    format!("physical_v3_import_revision:{vehicle_id}")
}

fn history_position_checkpoint_key(vehicle_id: Uuid) -> String {
    format!("history_position_checkpoint:{vehicle_id}")
}

#[derive(serde::Serialize, serde::Deserialize)]
struct CommittedHistoryPositionCheckpoint {
    run_id: Uuid,
    binding: ProjectionBinding,
    kept: PhysicalV3Kept,
    checkpoint: crate::source_db_reader::SourceDbPositionCheckpoint,
}

fn metadata_value_in(connection: &Connection, key: &str) -> Result<Option<String>, StoreError> {
    connection
        .query_row(
            "SELECT value FROM hub_metadata WHERE key = ?1",
            params![key],
            |row| row.get(0),
        )
        .optional()
        .map_err(StoreError::Query)
}

fn put_metadata_in(connection: &Connection, key: &str, value: &str) -> Result<(), StoreError> {
    connection
        .execute(
            "INSERT INTO hub_metadata(key, value) VALUES(?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )
        .map_err(StoreError::Query)?;
    Ok(())
}

/// Every recorded intent, by vehicle; one that does not read back is `None`.
fn import_publication_intents_in(
    connection: &Connection,
) -> Result<Vec<(Uuid, Option<ImportPublicationIntent>)>, StoreError> {
    let mut statement = connection
        .prepare("SELECT key, value FROM hub_metadata WHERE key LIKE 'import_publication_intent:%' ORDER BY key")
        .map_err(StoreError::Query)?;
    let rows = statement
        .query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)))
        .map_err(StoreError::Query)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(StoreError::Query)?;
    Ok(rows
        .into_iter()
        .filter_map(|(key, value)| {
            let vehicle_id = key.strip_prefix(IMPORT_PUBLICATION_INTENT_PREFIX)?.parse().ok()?;
            Some((vehicle_id, serde_json::from_str(&value).ok()))
        })
        .collect())
}

fn physical_v3_import_revision_in(
    connection: &Connection,
    vehicle_id: Uuid,
) -> Result<Option<PhysicalV3ImportRevision>, StoreError> {
    metadata_value_in(connection, &physical_v3_import_revision_key(vehicle_id))?
        .map(|value| {
            serde_json::from_str(&value).map_err(|_| StoreError::PhysicalV3AdmissionConflict)
        })
        .transpose()
}

fn put_physical_v3_import_revision_in(
    connection: &Connection,
    vehicle_id: Uuid,
    revision: &PhysicalV3ImportRevision,
) -> Result<(), StoreError> {
    let value = serde_json::to_string(revision).map_err(StoreError::SerializeLifecycleRow)?;
    put_metadata_in(connection, &physical_v3_import_revision_key(vehicle_id), &value)
}

/// In the transaction that consumes import generation `run_id`: an intent
/// naming the run is marked committed and the run becomes its vehicle's
/// import revision, so every earlier physical head is stale from this commit.
/// A run marked uncaptured that `changes_history` becomes the revision too,
/// with no head: every earlier head stays refused until the next import that
/// records a capture publishes one. The stored routes the import could not
/// prove go in the same commit, or all of them when it kept no capture.
fn commit_import_publication_revision_in(
    connection: &Connection,
    run_id: Uuid,
    changes_history: bool,
) -> Result<(), StoreError> {
    let uncaptured = metadata_value_in(connection, &uncaptured_import_key(run_id))?;
    if uncaptured.is_some() {
        connection
            .execute(
                "DELETE FROM hub_metadata WHERE key = ?1",
                params![uncaptured_import_key(run_id)],
            )
            .map_err(StoreError::Query)?;
    }
    let mut superseded = None;
    if let Some(vehicle) = uncaptured.filter(|_| changes_history) {
        let vehicle_id = vehicle
            .parse::<Uuid>()
            .map_err(|_| StoreError::ImportGenerationConflict)?;
        superseded = physical_v3_import_revision_in(connection, vehicle_id)?
            .map(|previous| (vehicle_id, previous.run_id));
        invalidate_retained_drive_routes_in(connection, vehicle_id, None, None)?;
        put_physical_v3_import_revision_in(
            connection,
            vehicle_id,
            &PhysicalV3ImportRevision {
                run_id,
                kept: None,
                head: None,
                completed_dates: None,
            },
        )?;
    }
    for (vehicle_id, intent) in import_publication_intents_in(connection)? {
        let Some(mut intent) = intent else {
            continue;
        };
        if intent.run_id != run_id {
            // Restart would discard this publication. Release its backup
            // hold in the same transaction that supersedes its revision.
            // A staged, inconsistent or unreadable intent stays protected.
            if superseded == Some((vehicle_id, intent.run_id))
                && intent.binding.vehicle_id == vehicle_id
                && intent.committed
                && intent.superseding.is_none()
            {
                connection
                    .execute(
                        "DELETE FROM hub_metadata WHERE key = ?1",
                        params![import_publication_intent_key(vehicle_id)],
                    )
                    .map_err(StoreError::Query)?;
            }
            continue;
        }
        intent.committed = true;
        intent.superseding = None;
        let unproved = std::mem::take(&mut intent.unproved_routes);
        delete_drive_routes_in(connection, &vehicle_id.to_string(), &unproved)?;
        let value = serde_json::to_string(&intent).map_err(StoreError::SerializeLifecycleRow)?;
        put_metadata_in(connection, &import_publication_intent_key(vehicle_id), &value)?;
        put_physical_v3_import_revision_in(
            connection,
            vehicle_id,
            &PhysicalV3ImportRevision {
                run_id,
                kept: None,
                head: None,
                completed_dates: intent.completed_dates,
            },
        )?;
    }
    Ok(())
}

/// In the transaction that aborts import generation `run_id`: its intent, if
/// it never committed, goes with it, and the committed intent it would have
/// replaced is put back.
fn drop_uncommitted_import_publication_intent_in(
    connection: &Connection,
    run_id: Uuid,
) -> Result<(), StoreError> {
    connection
        .execute(
            "DELETE FROM hub_metadata WHERE key = ?1",
            params![uncaptured_import_key(run_id)],
        )
        .map_err(StoreError::Query)?;
    // The repair capture it staged for its commit (M03-T27d) goes too.
    connection
        .execute(
            "DELETE FROM hub_metadata WHERE key = ?1",
            params![drive_repair_import_capture_key(run_id)],
        )
        .map_err(StoreError::Query)?;
    for (vehicle_id, intent) in import_publication_intents_in(connection)? {
        if let Some(intent) = intent.filter(|intent| intent.run_id == run_id && !intent.committed) {
            restore_superseded_import_publication_intent_in(connection, vehicle_id, intent)?;
        }
    }
    Ok(())
}

/// Replaces the vehicle's uncommitted `intent` with the committed intent it
/// superseded, or removes it when it superseded none. Returns the intent put
/// back.
fn restore_superseded_import_publication_intent_in(
    connection: &Connection,
    vehicle_id: Uuid,
    intent: ImportPublicationIntent,
) -> Result<Option<ImportPublicationIntent>, StoreError> {
    let key = import_publication_intent_key(vehicle_id);
    match intent.superseding {
        Some(previous) => {
            let value =
                serde_json::to_string(&previous).map_err(StoreError::SerializeLifecycleRow)?;
            put_metadata_in(connection, &key, &value)?;
            Ok(Some(*previous))
        }
        None => {
            connection
                .execute("DELETE FROM hub_metadata WHERE key = ?1", params![key])
                .map_err(StoreError::Query)?;
            Ok(None)
        }
    }
}

/// Whether the vehicle's import revision admits `snapshot_id` (issue #60):
/// with no revision recorded every head is; with one, only the head
/// published for it. A revision that does not read back admits none.
fn physical_v3_import_revision_serves_in(
    connection: &Connection,
    vehicle_id: Uuid,
    snapshot_id: Uuid,
) -> bool {
    match physical_v3_import_revision_in(connection, vehicle_id) {
        Ok(None) => true,
        Ok(Some(revision)) => revision.head == Some(snapshot_id),
        Err(_) => false,
    }
}

/// Bind the physical head to the exact import revision in the caller's transaction.
fn stamp_physical_v3_import_head_in(
    connection: &Connection,
    vehicle_id: Uuid,
    snapshot_id: Uuid,
    run_id: Uuid,
) -> Result<bool, StoreError> {
    let Some(mut revision) = physical_v3_import_revision_in(connection, vehicle_id)? else {
        return Ok(false);
    };
    if revision.run_id != run_id {
        return Ok(false);
    }
    revision.head = Some(snapshot_id);
    put_physical_v3_import_revision_in(connection, vehicle_id, &revision)?;
    Ok(true)
}

fn adopt_import_publication_kept_in(
    connection: &Connection,
    vehicle_id: Uuid,
    expected: Option<&PhysicalV3Kept>,
    kept: &PhysicalV3Kept,
    run_id: Uuid,
) -> Result<bool, StoreError> {
    let key = physical_v3_kept_key(vehicle_id);
    let current = metadata_value_in(connection, &key)?
        .map(|value| {
            serde_json::from_str::<PhysicalV3Kept>(&value)
                .map_err(|_| StoreError::PhysicalV3AdmissionConflict)
        })
        .transpose()?;
    if current.as_ref() != Some(kept) {
        if current.as_ref() != expected {
            return Ok(false);
        }
        let value = serde_json::to_string(kept).map_err(StoreError::SerializeLifecycleRow)?;
        put_metadata_in(connection, &key, &value)?;
        connection
            .execute(
                "DELETE FROM hub_metadata WHERE key = ?1",
                params![physical_v3_handback_plan_key(vehicle_id)],
            )
            .map_err(StoreError::Query)?;
    }
    if let Some(mut revision) = physical_v3_import_revision_in(connection, vehicle_id)?
        && revision.run_id == run_id
    {
        revision.kept = kept.archive.as_ref().map(|archive| archive.generation);
        put_physical_v3_import_revision_in(connection, vehicle_id, &revision)?;
    }
    Ok(true)
}

/// Finish an already-consumed import in the same transaction as its heads.
/// The caller made the exact kept files named by the intent durable first.
fn finish_history_import_revision_in(
    connection: &Connection,
    intent: &ImportPublicationIntent,
    expected: Option<&PhysicalV3Kept>,
    snapshot_id: Uuid,
) -> Result<(), StoreError> {
    let vehicle_id = intent.binding.vehicle_id;
    let key = import_publication_intent_key(vehicle_id);
    let recorded = metadata_value_in(connection, &key)?
        .and_then(|value| serde_json::from_str::<ImportPublicationIntent>(&value).ok())
        .filter(|recorded| {
            recorded.committed
                && recorded.run_id == intent.run_id
                && recorded.binding == intent.binding
                && recorded.kept == intent.kept
                && recorded.updates == intent.updates
                && recorded.position_checkpoint == intent.position_checkpoint
                && recorded.completed_dates == intent.completed_dates
        })
        .ok_or(StoreError::ImportGenerationConflict)?;
    if !stamp_physical_v3_import_head_in(connection, vehicle_id, snapshot_id, recorded.run_id)?
        || !adopt_import_publication_kept_in(
            connection,
            vehicle_id,
            expected,
            &recorded.kept,
            recorded.run_id,
        )?
    {
        return Err(StoreError::ImportGenerationConflict);
    }
    // Before the new checkpoint replaces the prior basis: the stored source
    // routes this revision may have changed are dropped.
    invalidate_retained_drive_routes_in(
        connection, vehicle_id, recorded.position_checkpoint.as_ref(), intent.route_append.as_ref(),
    )?;
    let checkpoint_key = history_position_checkpoint_key(vehicle_id);
    if let Some(checkpoint) = recorded.position_checkpoint {
        let value = serde_json::to_string(&CommittedHistoryPositionCheckpoint {
            run_id: recorded.run_id,
            binding: recorded.binding,
            kept: recorded.kept,
            checkpoint,
        })
        .map_err(StoreError::SerializeLifecycleRow)?;
        put_metadata_in(connection, &checkpoint_key, &value)?;
    } else {
        connection
            .execute("DELETE FROM hub_metadata WHERE key = ?1", params![checkpoint_key])
            .map_err(StoreError::Query)?;
    }
    connection
        .execute("DELETE FROM hub_metadata WHERE key = ?1", params![key])
        .map_err(StoreError::Query)?;
    Ok(())
}

/// The files a pending import publication still needs (issue #60): by
/// vehicle and capture generation (after adoption the archive and source
/// sessions keep that generation in the kept directory), and the vehicles
/// whose intent does not read back, every capture and kept file of which is
/// held. An intent row that names no vehicle holds every file.
#[derive(Debug, Default)]
pub(crate) struct ImportPublicationHolds {
    generations: std::collections::BTreeSet<(Uuid, Uuid)>,
    vehicles: std::collections::BTreeSet<Uuid>,
    all: bool,
}

impl ImportPublicationHolds {
    /// Whether every file of `vehicle_id` is held.
    pub(crate) fn holds_vehicle(&self, vehicle_id: Uuid) -> bool {
        self.all || self.vehicles.contains(&vehicle_id)
    }

    /// Whether the files of capture `generation` of `vehicle_id` are held.
    pub(crate) fn holds(&self, vehicle_id: Uuid, generation: Uuid) -> bool {
        self.holds_vehicle(vehicle_id) || self.generations.contains(&(vehicle_id, generation))
    }

    /// Whether any publication of `vehicle_id` is pending.
    pub(crate) fn pending(&self, vehicle_id: Uuid) -> bool {
        self.holds_vehicle(vehicle_id)
            || self.generations.iter().any(|(vehicle, _)| *vehicle == vehicle_id)
    }

    fn hold(&mut self, vehicle_id: Uuid, intent: &ImportPublicationIntent) {
        match &intent.kept.archive {
            Some(archive) => {
                self.generations.insert((vehicle_id, archive.generation));
            }
            None => {
                self.vehicles.insert(vehicle_id);
            }
        }
        if let Some(previous) = &intent.superseding {
            self.hold(vehicle_id, previous);
        }
    }
}

/// What every pending import publication of `connection`'s catalogue holds.
pub(crate) fn import_publication_holds_in(
    connection: &Connection,
) -> Result<ImportPublicationHolds, StoreError> {
    let mut statement = connection
        .prepare(
            "SELECT key, value FROM hub_metadata WHERE key LIKE 'import_publication_intent:%' \
             ORDER BY key",
        )
        .map_err(StoreError::Query)?;
    let rows = statement
        .query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)))
        .map_err(StoreError::Query)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(StoreError::Query)?;
    let mut holds = ImportPublicationHolds::default();
    for (key, value) in rows {
        let Some(vehicle_id) = key
            .strip_prefix(IMPORT_PUBLICATION_INTENT_PREFIX)
            .filter(|id| id.len() == 36)
            .and_then(|id| id.parse::<Uuid>().ok())
        else {
            holds.all = true;
            continue;
        };
        match serde_json::from_str::<ImportPublicationIntent>(&value) {
            Ok(intent) => holds.hold(vehicle_id, &intent),
            Err(_) => {
                holds.vehicles.insert(vehicle_id);
            }
        }
    }
    Ok(holds)
}

/// The holds that remain once a restart has dropped every uncommitted intent:
/// an intent that never committed holds only the committed one it superseded.
fn committed_import_publication_holds_in(
    connection: &Connection,
) -> Result<ImportPublicationHolds, StoreError> {
    // A row that names no vehicle holds every file, as in the sweep.
    let mut holds = ImportPublicationHolds {
        all: import_publication_holds_in(connection)?.all,
        ..Default::default()
    };
    for (vehicle_id, intent) in import_publication_intents_in(connection)? {
        match intent {
            None => {
                holds.vehicles.insert(vehicle_id);
            }
            Some(intent) if intent.committed => holds.hold(vehicle_id, &intent),
            Some(intent) => {
                if let Some(previous) = intent.superseding.as_ref().filter(|previous| previous.committed) {
                    holds.hold(vehicle_id, previous);
                }
            }
        }
    }
    Ok(holds)
}

/// Refuses a new backup while an import's publication is pending (issue #60):
/// an intent its commit made current, or one that does not read back, names
/// a capture under `packs/import-publication` that no backup carries, so a
/// restored Hub could neither finish that publication nor serve the older
/// head. An intent of a run that never committed changes no route and is
/// dropped at the restored Hub's next start.
pub(crate) fn require_no_pending_import_publication_in(
    connection: &Connection,
) -> Result<(), StoreError> {
    let mut statement = connection
        .prepare(
            "SELECT key, value FROM hub_metadata WHERE key LIKE 'import_publication_intent:%' \
             ORDER BY key",
        )
        .map_err(StoreError::Query)?;
    let rows = statement
        .query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)))
        .map_err(StoreError::Query)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(StoreError::Query)?;
    for (key, value) in rows {
        let staging_only = matches!(
            serde_json::from_str::<ImportPublicationIntent>(&value),
            Ok(intent) if !intent.committed && intent.superseding.is_none()
        );
        if !staging_only {
            let vehicle_id = key
                .strip_prefix(IMPORT_PUBLICATION_INTENT_PREFIX)
                .and_then(|id| id.parse().ok())
                .unwrap_or_else(Uuid::nil);
            return Err(StoreError::BackupImportPublicationPending(vehicle_id));
        }
    }
    Ok(())
}

impl HubStore {
    /// Remember the source accepted by the history-only importer. The URL is
    /// password-free and the path names a file the owner already selected.
    #[cfg(unix)]
    pub fn record_history_refresh_source(
        &self,
        source: Option<&crate::runtime::history_refresh::HistoryRefreshSource>,
        at_ms: i64,
    ) -> Result<(), StoreError> {
        use crate::runtime::history_refresh::{HistoryRefreshOutcome, HistoryRefreshState};
        let mut connection = self.open()?;
        let transaction = connection.transaction().map_err(StoreError::Begin)?;
        if let Some(source) = source {
            source.source().map_err(|_| StoreError::ImportGenerationConflict)?;
            let source = serde_json::to_string(source).map_err(StoreError::SerializeLifecycleRow)?;
            put_metadata_in(&transaction, "history_refresh_source", &source)?;
        } else {
            transaction.execute("DELETE FROM hub_metadata WHERE key = 'history_refresh_source'", [])
                .map_err(StoreError::Query)?;
        }
        let state = serde_json::to_string(&HistoryRefreshState {
            outcome: HistoryRefreshOutcome::Current,
            last_success_ms: Some(at_ms),
            reason: None,
        }).map_err(StoreError::SerializeLifecycleRow)?;
        put_metadata_in(&transaction, "history_refresh_state", &state)?;
        transaction.commit().map_err(StoreError::LifecycleWrite)
    }

    #[cfg(unix)]
    pub fn history_refresh_source(
        &self,
    ) -> Result<Option<crate::runtime::history_refresh::HistoryRefreshSource>, StoreError> {
        metadata_value_in(&self.open_read_only_connection()?, "history_refresh_source")?
            .map(|value| serde_json::from_str(&value).map_err(|_| StoreError::ImportGenerationConflict))
            .transpose()
    }

    #[cfg(unix)]
    pub fn history_refresh_state(
        &self,
    ) -> Result<Option<crate::runtime::history_refresh::HistoryRefreshState>, StoreError> {
        metadata_value_in(&self.open_read_only_connection()?, "history_refresh_state")?
            .map(|value| serde_json::from_str(&value).map_err(|_| StoreError::ImportGenerationConflict))
            .transpose()
    }

    /// [`Self::record_source_recorder_observation_until`] without a clock.
    #[cfg(test)]
    pub(crate) fn record_source_recorder_observation(
        &self,
        vehicle_id: Uuid,
        source_key: &str,
        at_ms: i64,
    ) -> Result<(), StoreError> {
        self.record_source_recorder_observation_until(vehicle_id, source_key, at_ms, i64::MAX)
    }

    /// Retain the latest observation seen by a source probe. This is
    /// status evidence only. It does not move any import or lifecycle cursor.
    /// A time after `latest_ms`, the newest one the caller's clock allows, is
    /// not kept, and a kept one that is after it gives way to an earlier time.
    pub(crate) fn record_source_recorder_observation_until(
        &self,
        vehicle_id: Uuid,
        source_key: &str,
        at_ms: i64,
        latest_ms: i64,
    ) -> Result<(), StoreError> {
        validate_timestamp("source recorder observation", at_ms)?;
        if at_ms > latest_ms {
            return Ok(());
        }
        self.open()?
            .execute(
                "INSERT INTO hub_metadata(key, value)
                 SELECT ?5 || ?1 || ':' || source_id, ?2 FROM source_identities
                  WHERE source_kind = ?3 AND source_key = ?4
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value
                 WHERE CAST(excluded.value AS INTEGER) > CAST(hub_metadata.value AS INTEGER)
                    OR CAST(hub_metadata.value AS INTEGER) > ?6",
                params![
                    vehicle_id.to_string(), at_ms.to_string(), IMPORT_SOURCE_KIND, source_key,
                    RECORDER_OBSERVATION_PREFIX, latest_ms,
                ],
            )
            .map_err(StoreError::Query)?;
        Ok(())
    }

    /// The newest observation of the recorder that is not after `latest_ms`:
    /// one row dated ahead must not hide that the recorder has stopped.
    pub(crate) fn recorder_observation(
        &self,
        source: crate::runtime::recorder_freshness::RecorderSource,
        vehicle_id: Option<Uuid>,
        latest_ms: i64,
    ) -> Result<(crate::runtime::recorder_freshness::RecorderSource, Option<i64>), StoreError> {
        use crate::runtime::recorder_freshness::RecorderSource;
        let mut connection = self.open_read_only_connection()?;
        let transaction = connection.transaction().map_err(StoreError::Begin)?;
        // A history-only restart does not hand recording back to the source.
        // Read the mark and both clocks from the same vehicle-scoped snapshot.
        if metadata_value_in(&transaction, ALWAYS_ON_RECORDER_KEY)?.is_some() {
            let own = hub_recorder_observation_in(&transaction, vehicle_id, latest_ms)?;
            let imported = history_source_observation_in(&transaction, vehicle_id, None, latest_ms)?;
            return Ok((RecorderSource::HubCollector, own.max(imported)));
        }
        let last = match source {
            RecorderSource::HubCollector => hub_recorder_observation_in(&transaction, vehicle_id, latest_ms)?,
            RecorderSource::HistoryOnly => {
                let saved = metadata_value_in(&transaction, "history_refresh_source")?
                    .map(|value| serde_json::from_str::<crate::runtime::history_refresh::HistoryRefreshSource>(&value)
                        .map_err(|_| StoreError::ImportGenerationConflict))
                    .transpose()?;
                if let Some(saved) = saved.filter(|saved| vehicle_id.is_none_or(|id| id == saved.vehicle_id)) {
                    let descriptor = SourceDescriptor::new(IMPORT_SOURCE_KIND, saved.source_key);
                    match find_source(&transaction, &descriptor)? {
                        Some(source) => history_source_observation_in(&transaction, Some(saved.vehicle_id), Some(source.source_id), latest_ms)?,
                        None => None,
                    }
                } else {
                    history_source_observation_in(&transaction, vehicle_id, None, latest_ms)?
                }
            }
            RecorderSource::Windows => history_source_observation_in(&transaction, vehicle_id, None, latest_ms)?,
        };
        Ok((source, last))
    }

    /// Published records and the pending marker come from one SQLite snapshot.
    #[cfg(unix)]
    pub fn history_freshness(
        &self,
        binding: Option<&ProjectionBinding>,
        now_ms: i64,
    ) -> Result<crate::runtime::history_refresh::HistoryFreshness, StoreError> {
        use crate::runtime::history_refresh::{FRESHNESS_INTERVAL, HistoryFreshness, HistoryRefreshState};
        let mut connection = self.open_read_only_connection()?;
        let transaction = connection.transaction().map_err(StoreError::Begin)?;
        let state = metadata_value_in(&transaction, "history_refresh_state")?
            .map(|value| serde_json::from_str::<HistoryRefreshState>(&value)
                .map_err(|_| StoreError::ImportGenerationConflict))
            .transpose()?;
        let last_success_ms = state.as_ref().and_then(|state| state.last_success_ms);
        let freshness_ms = i64::try_from(FRESHNESS_INTERVAL.as_millis()).expect("short history interval");
        let (importing, observed, completed) = if let Some(binding) = binding {
            let importing = transaction.query_row(
                "SELECT EXISTS(SELECT 1 FROM import_generations
                    WHERE vehicle_id = ?1 AND car_id = ?2 AND status = 'staging')",
                params![binding.vehicle_id.to_string(), binding.selected_car_id],
                |row| row.get(0),
            ).map_err(StoreError::Query)?;
            let observed = history_source_observation_in(
                &transaction,
                Some(binding.vehicle_id),
                Some(binding.account_id),
                now_ms.saturating_add(crate::runtime::recorder_freshness::RECORDER_CLOCK_SKEW_MS),
            )?;
            // The incremental history view (H6 P2) may show newer sessions
            // than the last import revision.
            let completed = match history_refresh_view_completed_dates_in(&transaction, binding.vehicle_id)? {
                Some(dates) => Some(dates),
                None => physical_v3_import_revision_in(&transaction, binding.vehicle_id)?
                    .filter(|revision| revision.head.is_some())
                    .and_then(|revision| revision.completed_dates),
            };
            (importing, observed, completed)
        } else {
            let staging = transaction.query_row(
                "SELECT EXISTS(SELECT 1 FROM import_generations WHERE status = 'staging')",
                [],
                |row| row.get(0),
            ).map_err(StoreError::Query)?;
            (staging, None, None)
        };
        Ok(HistoryFreshness {
            outcome: state.as_ref().map(|state| state.outcome),
            reason: state.as_ref().and_then(|state| state.reason),
            stale: last_success_ms.is_none_or(|last| now_ms.saturating_sub(last) > freshness_ms),
            importing,
            last_source_observation_ms: observed,
            last_success_ms,
            latest_drive_end_ms: completed.and_then(|dates| dates.drive_end_ms),
            latest_charge_end_ms: completed.and_then(|dates| dates.charge_end_ms),
            rebuild: None,
        })
    }

    #[cfg(unix)]
    pub fn record_history_refresh_result(
        &self,
        outcome: crate::runtime::history_refresh::HistoryRefreshOutcome,
        reason: Option<crate::runtime::history_refresh::HistoryRefreshReason>,
        at_ms: i64,
    ) -> Result<(), StoreError> {
        use crate::runtime::history_refresh::{HistoryRefreshOutcome, HistoryRefreshState};
        let mut connection = self.open()?;
        let transaction = connection.transaction().map_err(StoreError::Begin)?;
        let last_success_ms = if outcome == HistoryRefreshOutcome::Current {
            Some(at_ms)
        } else {
            metadata_value_in(&transaction, "history_refresh_state")?
                .and_then(|value| serde_json::from_str::<HistoryRefreshState>(&value).ok())
                .and_then(|state| state.last_success_ms)
        };
        let reason = reason.filter(|_| outcome == HistoryRefreshOutcome::NeedsAttention);
        let value = serde_json::to_string(&HistoryRefreshState { outcome, last_success_ms, reason })
            .map_err(StoreError::SerializeLifecycleRow)?;
        put_metadata_in(&transaction, "history_refresh_state", &value)?;
        transaction.commit().map_err(StoreError::LifecycleWrite)
    }

    /// Every recorded import publication intent, by vehicle; one that does
    /// not read back is `None`.
    pub(crate) fn import_publication_intents(
        &self,
    ) -> Result<Vec<(Uuid, Option<ImportPublicationIntent>)>, StoreError> {
        import_publication_intents_in(&self.open_read_only_connection()?)
    }

    /// What every pending import publication holds back from the sweeps.
    pub(crate) fn import_publication_holds(&self) -> Result<ImportPublicationHolds, StoreError> {
        import_publication_holds_in(&self.open_read_only_connection()?)
    }

    /// The vehicle's recorded intent, if any; one that does not read back
    /// is refused.
    pub(crate) fn import_publication_intent(
        &self,
        vehicle_id: Uuid,
    ) -> Result<Option<ImportPublicationIntent>, StoreError> {
        metadata_value_in(
            &self.open_read_only_connection()?,
            &import_publication_intent_key(vehicle_id),
        )?
        .map(|value| {
            serde_json::from_str(&value).map_err(|_| StoreError::PhysicalV3AdmissionConflict)
        })
        .transpose()
    }

    /// Records `intent` for its still-staging import generation. A committed
    /// intent of the vehicle that is still recorded (its publication was
    /// refused) is kept inside it until this run commits; any other earlier
    /// intent is replaced: the caller resolved it first.
    pub(crate) fn record_import_publication_intent(
        &self,
        _publication_gate: &PublicationGate,
        intent: &ImportPublicationIntent,
    ) -> Result<(), StoreError> {
        if intent.committed || intent.superseding.is_some() {
            return Err(StoreError::ImportGenerationConflict);
        }
        let vehicle_id = intent.binding.vehicle_id;
        let mut connection = self.open()?;
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(StoreError::Begin)?;
        let staging: bool = transaction
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM import_generations
                                WHERE run_id = ?1 AND vehicle_id = ?2 AND status = 'staging')",
                params![intent.run_id.to_string(), vehicle_id.to_string()],
                |row| row.get(0),
            )
            .map_err(StoreError::Query)?;
        if !staging {
            return Err(StoreError::ImportGenerationNotFound);
        }
        let key = import_publication_intent_key(vehicle_id);
        let earlier = metadata_value_in(&transaction, &key)?
            .and_then(|value| serde_json::from_str::<ImportPublicationIntent>(&value).ok());
        let superseding = earlier.and_then(|earlier| {
            if earlier.committed {
                Some(Box::new(earlier))
            } else {
                earlier.superseding
            }
        });
        let recorded = ImportPublicationIntent {
            superseding,
            ..intent.clone()
        };
        let value = serde_json::to_string(&recorded).map_err(StoreError::SerializeLifecycleRow)?;
        put_metadata_in(&transaction, &key, &value)?;
        transaction.commit().map_err(StoreError::LifecycleWrite)
    }

    /// Marks still-staging import generation `run_id` of `vehicle_id` as one
    /// that changes history without a recovery capture, before its first
    /// commit (review finding 3): that commit then refuses every earlier
    /// physical head until the next import that records a capture.
    pub(crate) fn record_uncaptured_import_publication(
        &self,
        _publication_gate: &PublicationGate,
        run_id: Uuid,
        vehicle_id: Uuid,
    ) -> Result<(), StoreError> {
        let mut connection = self.open()?;
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(StoreError::Begin)?;
        let staging: bool = transaction
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM import_generations
                                WHERE run_id = ?1 AND vehicle_id = ?2 AND status = 'staging')",
                params![run_id.to_string(), vehicle_id.to_string()],
                |row| row.get(0),
            )
            .map_err(StoreError::Query)?;
        if !staging {
            return Err(StoreError::ImportGenerationNotFound);
        }
        put_metadata_in(&transaction, &uncaptured_import_key(run_id), &vehicle_id.to_string())?;
        transaction.commit().map_err(StoreError::LifecycleWrite)
    }

    /// For an intent whose run never committed: puts back the committed
    /// intent it superseded, or removes it. Returns the intent put back,
    /// which the caller then resolves.
    pub(crate) fn restore_superseded_import_publication_intent(
        &self,
        _publication_gate: &PublicationGate,
        vehicle_id: Uuid,
        run_id: Uuid,
    ) -> Result<Option<ImportPublicationIntent>, StoreError> {
        let mut connection = self.open()?;
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(StoreError::Begin)?;
        let Some(intent) =
            metadata_value_in(&transaction, &import_publication_intent_key(vehicle_id))?
                .and_then(|value| serde_json::from_str::<ImportPublicationIntent>(&value).ok())
                .filter(|intent| intent.run_id == run_id && !intent.committed)
        else {
            return Ok(None);
        };
        let restored = restore_superseded_import_publication_intent_in(&transaction, vehicle_id, intent)?;
        transaction.commit().map_err(StoreError::LifecycleWrite)?;
        Ok(restored)
    }

    /// Clears the vehicle's intent once its outcome is resolved: only the
    /// intent of `run_id`, or with `None` whatever is recorded (an intent
    /// that does not read back). Returns whether one was cleared.
    pub(crate) fn clear_import_publication_intent(
        &self,
        _publication_gate: &PublicationGate,
        vehicle_id: Uuid,
        run_id: Option<Uuid>,
    ) -> Result<bool, StoreError> {
        let mut connection = self.open()?;
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(StoreError::Begin)?;
        let key = import_publication_intent_key(vehicle_id);
        let Some(value) = metadata_value_in(&transaction, &key)? else {
            return Ok(false);
        };
        if let Some(run_id) = run_id {
            let named = serde_json::from_str::<ImportPublicationIntent>(&value)
                .is_ok_and(|intent| intent.run_id == run_id);
            if !named {
                return Ok(false);
            }
        }
        transaction
            .execute("DELETE FROM hub_metadata WHERE key = ?1", params![key])
            .map_err(StoreError::Query)?;
        transaction.commit().map_err(StoreError::LifecycleWrite)?;
        Ok(true)
    }

    /// The vehicle's import revision, if one is recorded.
    pub(crate) fn physical_v3_import_revision(
        &self,
        vehicle_id: Uuid,
    ) -> Result<Option<PhysicalV3ImportRevision>, StoreError> {
        physical_v3_import_revision_in(&self.open_read_only_connection()?, vehicle_id)
    }

    /// Return only a checkpoint for the current, published import revision.
    /// Existing catalogues and aborted imports may have no usable checkpoint.
    pub(crate) fn history_position_checkpoint(
        &self,
        binding: &ProjectionBinding,
    ) -> Result<Option<crate::source_db_reader::SourceDbPositionCheckpoint>, StoreError> {
        Ok(self.history_position_archive(binding)?.map(|(checkpoint, _)| checkpoint))
    }

    /// The committed checkpoint of the vehicle's published import revision
    /// and the binding it was read under, while no import publication is
    /// pending for the vehicle. A refresh compares a fresh source checkpoint
    /// with it to prove the published history current without a capture.
    #[cfg(test)]
    pub(crate) fn history_refresh_checkpoint(
        &self,
        vehicle_id: Uuid,
    ) -> Result<Option<(ProjectionBinding, crate::source_db_reader::SourceDbPositionCheckpoint)>, StoreError> {
        let mut connection = self.open_read_only_connection()?;
        let transaction = connection.transaction().map_err(StoreError::Begin)?;
        history_refresh_checkpoint_in(&transaction, vehicle_id)
    }

    pub(crate) fn history_position_archive(
        &self,
        binding: &ProjectionBinding,
    ) -> Result<Option<(crate::source_db_reader::SourceDbPositionCheckpoint, PhysicalV3Kept)>, StoreError> {
        let mut connection = self.open_read_only_connection()?;
        let transaction = connection.transaction().map_err(StoreError::Begin)?;
        let vehicle = binding.vehicle_id;
        let Some(revision) = physical_v3_import_revision_in(&transaction, vehicle)? else {
            return Ok(None);
        };
        let checkpoint = metadata_value_in(&transaction, &history_position_checkpoint_key(vehicle))?
            .and_then(|value| serde_json::from_str::<CommittedHistoryPositionCheckpoint>(&value).ok())
            .filter(|recorded| {
                &recorded.binding == binding
                    && recorded.run_id == revision.run_id
                    && revision.head.is_some()
                    && revision.kept.is_some()
                    && recorded.kept.archive.as_ref().map(|archive| archive.generation) == revision.kept
            });
        let Some(checkpoint) = checkpoint else {
            return Ok(None);
        };
        let current_kept = metadata_value_in(&transaction, &physical_v3_kept_key(vehicle))?
            .and_then(|value| serde_json::from_str::<PhysicalV3Kept>(&value).ok());
        Ok((current_kept.as_ref() == Some(&checkpoint.kept))
            .then_some((checkpoint.checkpoint, checkpoint.kept)))
    }

    /// Makes a committed import's capture the vehicle's kept record in one
    /// transaction: only while the record is `expected`, clearing the
    /// recorded plan inputs, and noting the kept generation on the import
    /// revision while that revision is still `run_id`. Returns whether the
    /// record was replaced (or already was `kept`).
    pub(crate) fn adopt_import_publication_kept(
        &self,
        _publication_gate: &PublicationGate,
        vehicle_id: Uuid,
        expected: Option<&PhysicalV3Kept>,
        kept: &PhysicalV3Kept,
        run_id: Uuid,
    ) -> Result<bool, StoreError> {
        let mut connection = self.open()?;
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(StoreError::Begin)?;
        if !adopt_import_publication_kept_in(&transaction, vehicle_id, expected, kept, run_id)? {
            return Ok(false);
        }
        transaction.commit().map_err(StoreError::LifecycleWrite)?;
        Ok(true)
    }

    /// Stamps `snapshot_id` as the physical head of import revision `run_id`,
    /// before it is published, while that is still the vehicle's revision.
    /// Returns whether it was stamped.
    pub(crate) fn stamp_physical_v3_import_head(
        &self,
        _publication_gate: &PublicationGate,
        vehicle_id: Uuid,
        snapshot_id: Uuid,
        run_id: Uuid,
    ) -> Result<bool, StoreError> {
        let mut connection = self.open()?;
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(StoreError::Begin)?;
        if !stamp_physical_v3_import_head_in(&transaction, vehicle_id, snapshot_id, run_id)? {
            return Ok(false);
        }
        transaction.commit().map_err(StoreError::LifecycleWrite)?;
        Ok(true)
    }
}

// Each key ends with the vehicle and source UUIDs, separated by a colon.
const RECORDER_OBSERVATION_PREFIX: &str = "recorder_source_observation:";

// The record types only the Hub's own Tesla reads and stream write, as an SQL
// list. `recorder_progress` reads the same rows.
macro_rules! hub_record_types_sql {
    () => {
        "('owner_api_vehicle_data_v1', 'fleet_api_vehicle_data_v1', 'tesla_stream_update_v1', \
          'owner_api_discovery_v1', 'fleet_api_discovery_v1')"
    };
}

fn hub_recorder_observation_in(
    connection: &Connection,
    vehicle_id: Option<Uuid>,
    latest_ms: i64,
) -> Result<Option<i64>, StoreError> {
    connection.query_row(
        concat!(
            "SELECT MAX(o.observed_at_ms) FROM current_observations o
             JOIN vehicles v ON v.vehicle_id = o.vehicle_id
             WHERE v.retired_at_ms IS NULL AND (?1 IS NULL OR o.vehicle_id = ?1)
               AND o.observed_at_ms <= ?2
               AND o.record_type IN ",
            hub_record_types_sql!()
        ),
        params![vehicle_id.map(|id| id.to_string()), latest_ms],
        |row| row.get(0),
    ).map_err(StoreError::Query)
}

fn history_source_observation_in(
    connection: &Connection,
    vehicle_id: Option<Uuid>,
    source_id: Option<Uuid>,
    latest_ms: i64,
) -> Result<Option<i64>, StoreError> {
    connection.query_row(
        "WITH observations AS (
             SELECT vehicle_id, source_id, max_timestamp_ms AS at_ms FROM lifecycle_source_watermarks
             UNION ALL
             SELECT vehicle_id, source_id, observed_at_ms FROM current_observations
              WHERE record_type = ?4
             UNION ALL
             SELECT substr(key, length(?5) + 1, 36), substr(key, length(?5) + 38),
                    CAST(value AS INTEGER)
               FROM hub_metadata WHERE key GLOB (?5 || '*')
         )
         SELECT MAX(o.at_ms) FROM observations o
           JOIN sources s ON s.source_id = o.source_id
           JOIN vehicles v ON v.vehicle_id = o.vehicle_id
          WHERE v.retired_at_ms IS NULL AND s.source_kind = ?3
            AND (?1 IS NULL OR o.vehicle_id = ?1)
            AND (?2 IS NULL OR o.source_id = ?2)
            AND o.at_ms <= ?6",
        params![
            vehicle_id.map(|id| id.to_string()),
            source_id.map(|id| id.to_string()),
            IMPORT_SOURCE_KIND,
            crate::collection::source_db_current::SOURCE_DB_POSITION_RECORD_TYPE,
            RECORDER_OBSERVATION_PREFIX,
            latest_ms,
        ],
        |row| row.get(0),
    ).map_err(StoreError::Query)
}

/// The committed checkpoint of the vehicle's published import revision and
/// the binding it was read under, while no import publication is pending.
fn history_refresh_checkpoint_in(
    connection: &Connection,
    vehicle_id: Uuid,
) -> Result<Option<(ProjectionBinding, crate::source_db_reader::SourceDbPositionCheckpoint)>, StoreError> {
    if metadata_value_in(connection, &import_publication_intent_key(vehicle_id))?.is_some() {
        return Ok(None);
    }
    let Some(revision) = physical_v3_import_revision_in(connection, vehicle_id)? else {
        return Ok(None);
    };
    let Some(recorded) = metadata_value_in(connection, &history_position_checkpoint_key(vehicle_id))?
        .and_then(|value| serde_json::from_str::<CommittedHistoryPositionCheckpoint>(&value).ok())
        .filter(|recorded| {
            recorded.binding.vehicle_id == vehicle_id
                && recorded.run_id == revision.run_id
                && revision.head.is_some()
                && revision.kept.is_some()
                && recorded.kept.archive.as_ref().map(|archive| archive.generation) == revision.kept
        })
    else {
        return Ok(None);
    };
    let current_kept = metadata_value_in(connection, &physical_v3_kept_key(vehicle_id))?
        .and_then(|value| serde_json::from_str::<PhysicalV3Kept>(&value).ok());
    Ok((current_kept.as_ref() == Some(&recorded.kept)).then_some((recorded.binding, recorded.checkpoint)))
}
