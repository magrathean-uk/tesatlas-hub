// SPDX-License-Identifier: AGPL-3.0-only

// Coherent publication after an interrupted import (issue #60). Before an
// import's first catalogue commit it writes a private capture under the
// packs directory (the raw physical stage as a kept archive, the source
// sessions and the schema-2.2 source facts) and records an intent naming it.
// The commit makes the import the vehicle's import revision, which refuses
// every earlier physical head. Publication then adopts the capture as the
// kept replay base, publishes schema 2.2 and the physical head stamped with
// the revision, and clears the intent. A restart finishes a committed intent
// from the capture alone, under the publication gate; an uncommitted one is
// dropped, and a capture that cannot be used is refused, with the physical
// head kept refused until the next import.

// A SQLite stage can move with the import future. A shared reference
// cannot cross the asynchronous observation of the second snapshot.
fn standalone_cutover_digest(
    history: &Option<crate::source_db_stage::OwnedSourceDbStage>,
    policy: CaptureCutoverPolicy<'_>,
) -> Result<Option<Sha256Digest>, SourceDbImportError> {
    match (policy, history) {
        (CaptureCutoverPolicy::RequireSettled, Some(owned)) => {
            Ok(Some(owned.stage().sealed_content_digest()?))
        }
        _ => Ok(None),
    }
}

/// The active-session comparison cannot see edits to archived detached
/// positions. Compare the ordered row identities and values as well as
/// membership, even when every source watermark is unchanged.
fn require_same_standalone_history(
    captured: Option<Sha256Digest>,
    observed: Option<&crate::source_db_stage::SourceDbStage>,
) -> Result<(), SourceDbImportError> {
    let digest = crate::source_db_stage::SourceDbStage::sealed_content_digest;
    if captured != observed.map(digest).transpose()? {
        return Err(SourceDbImportError::CutoverUnsettled);
    }
    Ok(())
}

async fn observe_import_cutover(
    store: &HubStore,
    source: &ReadOnlySource,
    password: &SourceDbPassword,
    selected_car_id: i64,
    limits: SourceDbReadLimits,
    standalone_history: Option<Sha256Digest>,
) -> Result<SourceDbOpenSession, SourceDbImportError> {
    let dir = store.imports_dir();
    let observed =
        read_import_session(source, password, selected_car_id, limits, Some(&dir)).await?;
    require_same_standalone_history(
        standalone_history,
        observed.standalone.as_ref().map(|owned| owned.stage()),
    )?;
    Ok(observed.session)
}

struct ImportGenerationGuard<'a> {
    store: &'a HubStore,
    run_id: Option<Uuid>,
}

struct SourceDbIdentityRegistrationGuard<'a> {
    store: &'a HubStore,
    checkpoint: Option<SourceDbIdentityRegistrationCheckpoint>,
}

impl SourceDbIdentityRegistrationGuard<'_> {
    fn rollback(&mut self) -> Result<(), StoreError> {
        if let Some(checkpoint) = self.checkpoint.take() {
            self.store
                .rollback_source_db_identity_registration(&checkpoint)?;
        }
        Ok(())
    }

    fn disarm(&mut self) {
        self.checkpoint = None;
    }
}

impl Drop for SourceDbIdentityRegistrationGuard<'_> {
    fn drop(&mut self) {
        if let Some(checkpoint) = self.checkpoint.take()
            && let Err(_error) = self
                .store
                .rollback_source_db_identity_registration(&checkpoint)
        {
            tracing::error!("could not roll back unproved source database identity registration");
        }
    }
}

/// Delta packs are content-addressed files before their transaction commits.
/// Keep their ownership local to this importer so an error can never leave a
/// newly-written sparse successor available for accidental later adoption.
struct UnpublishedDirectDeltaPacks<'a> {
    store: &'a HubStore,
    publication_gate: &'a PublicationGate,
    chunks: Vec<BuiltProjectionPack>,
    published: bool,
}

impl<'a> UnpublishedDirectDeltaPacks<'a> {
    fn new(store: &'a HubStore, publication_gate: &'a PublicationGate) -> Self {
        Self {
            store,
            publication_gate,
            chunks: Vec::new(),
            published: false,
        }
    }

    fn push(&mut self, chunk: BuiltProjectionPack) {
        self.chunks.push(chunk);
    }

    fn published(&mut self) {
        self.published = true;
    }
}

impl Drop for UnpublishedDirectDeltaPacks<'_> {
    fn drop(&mut self) {
        if self.published {
            return;
        }
        for chunk in &self.chunks {
            if !chunk.may_remove_unpublished_file() {
                continue;
            }
            if let Err(_error) = self.store.remove_unretained_pack(
                self.publication_gate,
                chunk.metadata.sha256,
                &chunk.path,
            ) {
                tracing::warn!("could not durably remove unpublished direct source database delta pack");
            }
        }
    }
}

impl ImportGenerationGuard<'_> {
    fn disarm(&mut self) {
        self.run_id = None;
    }
}

impl Drop for ImportGenerationGuard<'_> {
    fn drop(&mut self) {
        if let Some(run_id) = self.run_id.take() {
            let _ = self.store.abort_import_generation(run_id);
        }
    }
}

include!("interrupted_import_room.rs");

/// The directory under the packs directory that holds import captures.
const IMPORT_PUBLICATION_DIRECTORY: &str = "import-publication";

fn import_publication_dir(store: &HubStore) -> std::path::PathBuf {
    store.packs_dir().join(IMPORT_PUBLICATION_DIRECTORY)
}

fn import_publication_updates_name(vehicle_id: Uuid, generation: Uuid) -> String {
    format!("{vehicle_id}.{generation}.updates.json")
}

/// The schema-2.2 source facts of one import, in a form that reads back.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
struct CapturedUpdatesV2_2 {
    postgres_snapshot_sha256: String,
    observed_migration_version: i64,
    observed_migration_count: usize,
    minimum_supported_migration_version: i64,
    maximum_validated_migration_version: i64,
    pinned_source_revision: String,
    pinned_migration_set_sha256: String,
    fingerprint: String,
    global_settings: crate::source_db_projection::SourceDbSettingsPhysicalV2_2,
    car: crate::source_db_projection::SourceDbCarPhysicalV2_2,
    car_settings: crate::source_db_projection::SourceDbCarSettingsPhysicalV2_2,
    updates: Vec<crate::source_db_projection::SourceDbUpdatePhysicalV2_2>,
}

impl CapturedUpdatesV2_2 {
    fn of(source: &DirectUpdatesSourceV2_2) -> Self {
        Self {
            postgres_snapshot_sha256: source.postgres_snapshot_sha256.clone(),
            observed_migration_version: source.schema.observed_migration_version,
            observed_migration_count: source.schema.observed_migration_count,
            minimum_supported_migration_version: source.schema.minimum_supported_migration_version,
            maximum_validated_migration_version: source.schema.maximum_validated_migration_version,
            pinned_source_revision: source.schema.pinned_source_revision.to_owned(),
            pinned_migration_set_sha256: source.schema.pinned_migration_set_sha256.to_owned(),
            fingerprint: source.schema.fingerprint.clone(),
            global_settings: source.global_settings.clone(),
            car: source.car.clone(),
            car_settings: source.car_settings.clone(),
            updates: source.updates.clone(),
        }
    }

    /// Whether the capture names exactly one reviewed source set, and one that
    /// this build no longer imports from.
    fn is_from_earlier_source(&self) -> bool {
        crate::source_db_schema::reviewed_source_set(&self.pinned_source_revision).is_some_and(|set| {
            !set.is_current()
                && self.minimum_supported_migration_version == set.newest_migration
                && self.maximum_validated_migration_version == set.newest_migration
                && u64::try_from(self.observed_migration_count).is_ok_and(|count| {
                    set.matches(
                        &self.pinned_migration_set_sha256,
                        count,
                        self.observed_migration_version,
                    )
                })
        })
    }

    /// The captured facts, only under the reviewed source this build pins.
    fn into_source(self) -> Result<DirectUpdatesSourceV2_2, String> {
        if self.pinned_source_revision != crate::source_db_schema::SOURCE_DB_V4_SOURCE_REVISION
            || self.pinned_migration_set_sha256
                != crate::source_db_schema::SOURCE_DB_V4_MIGRATION_SET_SHA256
        {
            return Err("the capture was made under another reviewed source".into());
        }
        Ok(DirectUpdatesSourceV2_2 {
            postgres_snapshot_sha256: self.postgres_snapshot_sha256,
            schema: crate::source_db_reader::SourceDbSchemaInfo {
                observed_migration_version: self.observed_migration_version,
                observed_migration_count: self.observed_migration_count,
                minimum_supported_migration_version: self.minimum_supported_migration_version,
                maximum_validated_migration_version: self.maximum_validated_migration_version,
                pinned_source_revision: crate::source_db_schema::SOURCE_DB_V4_SOURCE_REVISION,
                pinned_migration_set_sha256:
                    crate::source_db_schema::SOURCE_DB_V4_MIGRATION_SET_SHA256,
                fingerprint: self.fingerprint,
            },
            global_settings: self.global_settings,
            car: self.car,
            car_settings: self.car_settings,
            updates: self.updates,
        })
    }
}

/// A simulated crash at a named boundary of an import's publication (tests
/// catch the panic): `captured` after the intent is recorded, `committed`
/// after the lineage commit, `schema_22` after schema 2.2, `adopted` after
/// the kept record names the capture, `published` after the physical head.
fn import_publication_crash_point(point: &'static str) {
    #[cfg(test)]
    if IMPORT_PUBLICATION_CRASH_AT.with(|at| at.get() == Some(point)) {
        IMPORT_PUBLICATION_CRASH_AT.with(|at| at.set(None));
        panic!("simulated crash at import publication point {point}");
    }
    #[cfg(not(test))]
    let _ = point;
}

#[cfg(test)]
thread_local! {
    /// PG-1: the next resume sweep fails (a store error).
    pub(super) static RESUME_FAILS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    pub(super) static IMPORT_PUBLICATION_CRASH_AT: std::cell::Cell<Option<&'static str>> =
        const { std::cell::Cell::new(None) };
}

fn sync_directory(path: &std::path::Path) -> Result<(), String> {
    std::fs::File::open(path)
        .and_then(|directory| directory.sync_all())
        .map_err(|error| error.to_string())
}

/// Removes the capture files no pending publication holds (an interrupted
/// capture, or one whose intent was resolved), then what an interrupted
/// capture left in the capture staging folder. The caller holds the gate.
fn sweep_import_publication_files(store: &HubStore) {
    let (Ok(holds), Ok(Some(candidates))) = (
        store.import_publication_holds(),
        store.handback_candidate_files(),
    ) else {
        return;
    };
    let directory = import_publication_dir(store);
    let relative = std::path::Path::new(IMPORT_PUBLICATION_DIRECTORY);
    if let Ok(entries) = std::fs::read_dir(&directory) {
        let mut removed = false;
        for entry in entries.flatten() {
            let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            let Some((vehicle_id, generation)) = crate::db::capture_file_owner(&name) else {
                continue;
            };
            if holds.holds(vehicle_id, generation) || candidates.contains(&relative.join(&name)) {
                continue;
            }
            if entry.file_type().is_ok_and(|kind| kind.is_file())
                && std::fs::remove_file(entry.path()).is_ok()
            {
                removed = true;
            }
        }
        if removed {
            let _ = sync_directory(&directory);
        }
    }
    sweep_capture_staging(
        &directory.join(".staging"),
        &relative.join(".staging"),
        &candidates,
    );
}

/// Removes the compacted candidates (`<uuid>.sqlite` and SQLite's side
/// files) an interrupted capture left in the capture staging folder, which
/// no intent ever names. A capture writes its candidate only while it holds
/// the publication gate and removes it before the capture returns, and every
/// sweep runs under that gate. A handback reservation also holds the exact
/// names it lists. Other names are left.
fn sweep_capture_staging(
    staging: &std::path::Path,
    relative: &std::path::Path,
    candidates: &std::collections::HashSet<std::path::PathBuf>,
) {
    let Ok(entries) = std::fs::read_dir(staging) else {
        return;
    };
    let mut removed = false;
    for entry in entries.flatten() {
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        if capture_candidate(&name)
            && !candidates.contains(&relative.join(&name))
            && entry.file_type().is_ok_and(|kind| kind.is_file())
            && std::fs::remove_file(entry.path()).is_ok()
        {
            removed = true;
        }
    }
    if removed {
        let _ = sync_directory(staging);
    }
}

/// Whether `name` is a compacted candidate or one of SQLite's side files.
fn capture_candidate(name: &str) -> bool {
    crate::db::sqlite_base_name(name)
        .strip_suffix(".sqlite")
        .is_some_and(|id| id.len() == 36 && Uuid::parse_str(id).is_ok())
}

/// Names the scratch folder in which earlier versions opened an archived
/// capture again. Only the sweep still needs it.
const HISTORY_POSITION_REUSE_PREFIX: &str = "history-position-reuse-";

/// Removes the source captures and scratch folders that killed imports left
/// in the imports staging folder. A capture is removed when its import ends,
/// so only a kill leaves one, and no later run takes it up again: an
/// interrupted publication is finished from the packs directory. Every
/// import holds the publication gate for as long as it owns a capture here,
/// so under the gate none is in use. Other names are left.
fn sweep_abandoned_captures(store: &HubStore, _publication_gate: &PublicationGate) {
    let staging = store.imports_dir().join(".staging");
    if !std::fs::symlink_metadata(&staging).is_ok_and(|metadata| metadata.is_dir()) {
        return;
    }
    sweep_capture_staging(&staging, Path::new(".staging"), &Default::default());
    let Ok(entries) = std::fs::read_dir(&staging) else {
        return;
    };
    for entry in entries.flatten() {
        let scratch = entry
            .file_name()
            .to_str()
            .is_some_and(|name| name.starts_with(HISTORY_POSITION_REUSE_PREFIX));
        if scratch
            && entry.file_type().is_ok_and(|kind| kind.is_dir())
            && let Err(error) = std::fs::remove_dir_all(entry.path())
        {
            tracing::warn!(kind = ?error.kind(), "could not remove an interrupted import's scratch folder");
        }
    }
}

/// What a killed import left is settled before the next one captures. Its marked
/// captures go first. Its interrupted publication is then finished (or dropped,
/// or refused) before the new import may record its own (issue #60). The sweep
/// takes the unmarked captures and scratch folders of earlier versions.
fn settle_interrupted_imports(
    store: &HubStore,
    cursor_key: &CursorKey,
    publication_gate: &PublicationGate,
) -> Result<(), SourceDbImportError> {
    crate::source_db_stage::reclaim_direct_captures(store, publication_gate)?;
    resume_import_publications(store, cursor_key, publication_gate)?;
    sweep_abandoned_captures(store, publication_gate);
    Ok(())
}

/// Staged positions the route check decodes at a time.
const ROUTE_CHECK_PAGE: u32 = 4_096;

/// The drives whose stored route differs from the positions this import
/// captured. Only an import without a source checkpoint asks: the others
/// compare their checkpoint with the one the routes were read at.
fn unproved_drive_routes(
    store: &HubStore,
    publication_gate: &PublicationGate,
    binding: &ProjectionBinding,
    stage: &SourceDbStage,
) -> Result<Vec<i64>, SourceDbImportError> {
    let Some(mut check) = store.stored_route_check(publication_gate, binding.vehicle_id)? else {
        return Ok(Vec::new());
    };
    let mut after_id = 0;
    loop {
        let page = stage.page::<crate::source_db_projection::SourceDbPositionPhysicalV2_2>(
            SourceDbStageTable::Positions, after_id, ROUTE_CHECK_PAGE,
        )?;
        for row in page.rows.into_iter().filter(|row| row.value.drive_id.is_some()) {
            let position = crate::source_db_reader::compatibility_position_from_stage(row.value)?;
            if let Some(position) = crate::source_db_projection::project_position(
                &position, binding.selected_car_id, true,
            )? {
                check.observe(&position)?;
            }
        }
        let Some(next) = page.next_after_id else { break };
        after_id = next;
    }
    Ok(check.unproved(store)?)
}

/// Writes the import's capture durably and records its intent, before the
/// import's first commit (issue #60). A failure leaves nothing named and the
/// import must not commit.
#[allow(clippy::too_many_arguments)]
fn capture_import_publication(
    store: &HubStore,
    publication_gate: &PublicationGate,
    run_id: Uuid,
    binding: &ProjectionBinding,
    stage: &SourceDbStage,
    drives: &[ProjectionDrive],
    charges: &[ProjectionCharge],
    updates: &DirectUpdatesSourceV2_2,
    position_checkpoint: Option<crate::source_db_reader::SourceDbPositionCheckpoint>,
) -> Result<crate::db::ImportPublicationIntent, SourceDbImportError> {
    let vehicle_id = binding.vehicle_id;
    let unproved_routes = if position_checkpoint.is_none() {
        unproved_drive_routes(store, publication_gate, binding, stage)?
    } else {
        Vec::new()
    };
    sweep_import_publication_files(store);
    // A run that failed after its capture had moved to the kept directory
    // left files there that no record names.
    if let Ok(record) = store.physical_v3_kept(vehicle_id) {
        remove_superseded_kept_files(store, vehicle_id, record.as_ref());
    }
    let directory = import_publication_dir(store);
    let generation = Uuid::new_v4();
    // A refusal for lack of room keeps its type, so it keeps its reason.
    let mut short_of_room = None;
    let written = (|| -> Result<crate::db::ImportPublicationIntent, String> {
        let source = serde_json::to_vec(&KeptPhysicalSource {
            binding: binding.clone(),
            drives: drives.to_vec(),
            charges: charges.to_vec(),
        })
        .map_err(|error| error.to_string())?;
        let updates_bytes =
            serde_json::to_vec(&CapturedUpdatesV2_2::of(updates)).map_err(|error| error.to_string())?;
        let receipt = stage
            .write_import_archive(
                &directory,
                &kept_archive_name(vehicle_id, generation),
                kept_archive_identity(binding),
            )
            .map_err(|error| {
                let reason = error.to_string();
                if matches!(error, crate::source_db_stage::SourceDbStageError::InsufficientFreeSpace { .. }) {
                    short_of_room = Some(error);
                }
                reason
            })?;
        write_private_file(
            &directory.join(kept_generation_source_name(vehicle_id, generation)),
            &source,
        )?;
        write_private_file(
            &directory.join(import_publication_updates_name(vehicle_id, generation)),
            &updates_bytes,
        )?;
        sync_directory(&directory)?;
        let intent = crate::db::ImportPublicationIntent {
            run_id,
            binding: binding.clone(),
            kept: crate::db::PhysicalV3Kept {
                stage: receipt.logical.to_string(),
                source: Sha256Digest::of_bytes(&source).to_string(),
                archive: Some(crate::db::PhysicalV3KeptArchive {
                    generation,
                    format: receipt.format,
                    digest: receipt.digest.to_string(),
                    bytes: receipt.bytes,
                    decoded_bytes: receipt.decoded_bytes,
                }),
            },
            updates: Sha256Digest::of_bytes(&updates_bytes).to_string(),
            route_append: None,
            position_checkpoint,
            completed_dates: Some(crate::db::CompletedHistoryDates {
                drive_end_ms: drives.iter().map(|drive| drive.end_date_ms).max(),
                charge_end_ms: charges.iter().filter_map(|charge| charge.end_date_ms).max(),
            }),
            unproved_routes,
            committed: false,
            superseding: None,
        };
        store
            .record_import_publication_intent(publication_gate, &intent)
            .map_err(|error| error.to_string())?;
        Ok(intent)
    })();
    match written {
        Ok(intent) => {
            import_publication_crash_point("captured");
            Ok(intent)
        }
        Err(reason) => {
            sweep_import_publication_files(store);
            Err(short_of_room.map_or(SourceDbImportError::PublicationCapture { vehicle_id, reason }, Into::into))
        }
    }
}

/// Move the durable capture files before the catalogue can name them as kept.
/// A retry accepts an exact generation already moved to the kept directory.
fn install_import_publication_capture_files(
    store: &HubStore,
    _publication_gate: &PublicationGate,
    intent: &crate::db::ImportPublicationIntent,
) -> Result<(), String> {
    let vehicle_id = intent.binding.vehicle_id;
    let archive = intent
        .kept
        .archive
        .as_ref()
        .ok_or_else(|| "the capture names no kept archive".to_owned())?;
    let from = import_publication_dir(store);
    let to = physical_kept_dir(store);
    crate::source_db_stage::ensure_replay_directory(&to).map_err(|error| error.to_string())?;
    for name in [
        kept_archive_name(vehicle_id, archive.generation),
        kept_generation_source_name(vehicle_id, archive.generation),
    ] {
        let source = from.join(&name);
        let target = to.join(&name);
        match std::fs::symlink_metadata(&source) {
            Ok(metadata) if metadata.is_file() => {
                std::fs::rename(&source, &target).map_err(|error| error.to_string())?;
            }
            Ok(_) => return Err(format!("the capture file {name} is not a regular file")),
            Err(_) if std::fs::symlink_metadata(&target).is_ok_and(|meta| meta.is_file()) => {}
            Err(_) => return Err(format!("the capture file {name} is missing")),
        }
    }
    sync_directory(&to)?;
    sync_directory(&from)?;
    import_publication_crash_point("moved");
    Ok(())
}

/// Makes a committed import's capture the vehicle's kept replay base, then
/// returns the kept stage's recorded digest.
fn adopt_import_publication_capture(
    store: &HubStore,
    publication_gate: &PublicationGate,
    intent: &crate::db::ImportPublicationIntent,
) -> Result<String, String> {
    let vehicle_id = intent.binding.vehicle_id;
    let current = store
        .physical_v3_kept(vehicle_id)
        .map_err(|error| error.to_string())?;
    if current.as_ref() != Some(&intent.kept) {
        install_import_publication_capture_files(store, publication_gate, intent)?;
    }
    if !store
        .adopt_import_publication_kept(
            publication_gate,
            vehicle_id,
            current.as_ref(),
            &intent.kept,
            intent.run_id,
        )
        .map_err(|error| error.to_string())?
    {
        return Err("the kept record changed while the capture was adopted".into());
    }
    import_publication_crash_point("adopted");
    remove_superseded_kept_files(store, vehicle_id, Some(&intent.kept));
    Ok(intent.kept.stage.clone())
}

/// Publishes the physical head of a committed import, stamped with its
/// revision, then clears its intent: a withheld head clears it too, leaving
/// every earlier head refused.
#[allow(clippy::too_many_arguments)]
fn publish_import_physical(
    store: &HubStore,
    cursor_key: &CursorKey,
    publication_gate: &PublicationGate,
    intent: &crate::db::ImportPublicationIntent,
    stage: crate::source_db_stage::OwnedSourceDbStage,
    seam: Option<&crate::import::source_db::seam::SeamPackPlan>,
    adopted: Option<&str>,
    stored: Option<&crate::db::ImportSeamStoredRows>,
) -> Result<Option<crate::physical_publication::PhysicalV3Publication>, SourceDbImportError> {
    let publication = publish_planned_physical_route_with_stored_rows(
        store,
        cursor_key,
        intent.binding.clone(),
        Some(stage),
        publication_gate,
        seam,
        None,
        adopted,
        Some(intent.run_id),
        stored,
    )?;
    import_publication_crash_point("published");
    store.clear_import_publication_intent(
        publication_gate,
        intent.binding.vehicle_id,
        Some(intent.run_id),
    )?;
    sweep_import_publication_files(store);
    Ok(publication)
}

/// The physical half of a committed import's publication in its own run:
/// the capture is adopted, then the head is published from the stage the
/// import holds. A failed adoption leaves the intent and the capture where
/// they are, wherever the files were moved to, and the publication
/// unresolved: the next start, window close or import adopts it again
/// before it resolves the publication.
fn finish_import_physical(
    store: &HubStore,
    cursor_key: &CursorKey,
    publication_gate: &PublicationGate,
    intent: &crate::db::ImportPublicationIntent,
    stage: Option<crate::source_db_stage::OwnedSourceDbStage>,
    seam: Option<&crate::import::source_db::seam::SeamPackPlan>,
) -> Result<Option<crate::physical_publication::PhysicalV3Publication>, SourceDbImportError> {
    let vehicle_id = intent.binding.vehicle_id;
    let adopted = match adopt_import_publication_capture(store, publication_gate, intent) {
        Ok(stage) => Some(stage),
        Err(reason) => {
            tracing::warn!(
                "the import's capture was not kept; the 1.4 head stays refused until the \
                 publication is finished from the capture"
            );
            return Err(SourceDbImportError::PublicationAdoption { vehicle_id, reason });
        }
    };
    match stage {
        Some(stage) => publish_import_physical(
            store,
            cursor_key,
            publication_gate,
            intent,
            stage,
            seam,
            adopted.as_deref(),
            None,
        ),
        None => {
            store.clear_import_publication_intent(publication_gate, vehicle_id, Some(intent.run_id))?;
            sweep_import_publication_files(store);
            Ok(None)
        }
    }
}

/// What a restart did with one vehicle's recorded import publication.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ImportPublicationOutcome {
    /// The import never committed: its intent and capture were dropped and
    /// the heads it would have replaced stand.
    Abandoned,
    /// Schema 2.2 and the physical head were finished from the capture;
    /// `None` when the physical head was withheld (it stays refused).
    Finished(Option<crate::physical_publication::PhysicalV3PublicationKind>),
    /// The capture cannot finish the publication: the physical head stays
    /// refused until the next import of the vehicle. The reason names what
    /// failed. A lack of room leaves the capture pending for a later attempt.
    Refused(ImportRefusal),
}

/// Why a capture did not finish its publication: the text that names what
/// failed, marked when it was for lack of room. Logs never carry the text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ImportRefusal {
    text: String,
    pub(crate) short_of_room: bool,
}

impl std::ops::Deref for ImportRefusal {
    type Target = str;

    fn deref(&self) -> &str {
        &self.text
    }
}

impl std::fmt::Display for ImportRefusal {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.text)
    }
}

impl From<String> for ImportRefusal {
    fn from(text: String) -> Self {
        Self { text, short_of_room: false }
    }
}

impl From<&str> for ImportRefusal {
    fn from(text: &str) -> Self {
        text.to_owned().into()
    }
}

impl From<KeptOpenError> for ImportRefusal {
    fn from(error: KeptOpenError) -> Self {
        Self { short_of_room: error.short_of_room.is_some(), text: error.text }
    }
}

/// A refused schema-2.2 publication. Its error carries only a message, whose
/// first field the pack converter reserves for a machine-readable reason.
fn schema_22_refusal(error: &crate::updates_delivery::UpdatesDeliveryError) -> ImportRefusal {
    ImportRefusal {
        text: format!("the schema-2.2 publication: {error}"),
        short_of_room: error
            .message
            .split_once(": ")
            .is_some_and(|(code, _)| code == "insufficient_free_space"),
    }
}

fn warn_import_publication_short_of_room() {
    tracing::warn!(
        reason = "insufficient_free_space",
        "an interrupted import's publication was not finished; its capture stays pending until there is free room"
    );
}

/// Finishes, under the publication gate the caller holds, every import
/// publication an interrupted run left (issue #60): from its capture alone,
/// never the source. A refusal of one vehicle does not stop the next.
pub(crate) fn resume_import_publications(
    store: &HubStore,
    cursor_key: &CursorKey,
    publication_gate: &PublicationGate,
) -> Result<Vec<(Uuid, ImportPublicationOutcome)>, SourceDbImportError> {
    #[cfg(test)]
    if RESUME_FAILS.with(|fails| fails.replace(false)) {
        return Err(StoreError::InvalidImportGeneration.into());
    }
    let mut outcomes = Vec::new();
    for (vehicle_id, intent) in store.import_publication_intents()? {
        let outcome = match intent {
            None => ImportPublicationOutcome::Refused(
                "the import's publication intent does not read back".into(),
            ),
            Some(intent) => checked_resume_outcome(resume_import_publication(
                store, cursor_key, publication_gate, intent,
            ))?,
        };
        match &outcome {
            ImportPublicationOutcome::Refused(refusal) if refusal.short_of_room => {
                warn_import_publication_short_of_room()
            }
            ImportPublicationOutcome::Refused(_) => tracing::warn!(
                "an interrupted import's publication cannot be finished from its capture; the \
                 1.4 head stays refused until the next import"
            ),
            ImportPublicationOutcome::Abandoned => tracing::info!(outcome = "abandoned", "an interrupted import's publication"),
            ImportPublicationOutcome::Finished(None) => tracing::info!(outcome = "finished_without_physical_head", "an interrupted import's publication"),
            ImportPublicationOutcome::Finished(Some(kind)) => tracing::info!(outcome = "finished", ?kind, "an interrupted import's publication"),
        }
        outcomes.push((vehicle_id, outcome));
    }
    sweep_import_publication_files(store);
    Ok(outcomes)
}

/// A catalogue row that contradicts the current physical head is this
/// vehicle's alone: it refuses the vehicle's publication, as it does in a
/// handback, and never the import or repair of another one.
fn checked_resume_outcome(
    result: Result<ImportPublicationOutcome, SourceDbImportError>,
) -> Result<ImportPublicationOutcome, SourceDbImportError> {
    match result {
        Err(error) if handback_admission_conflict(&error) => Ok(ImportPublicationOutcome::Refused(
            "the current physical head failed admission".into(),
        )),
        other => other,
    }
}

fn resume_import_publication(
    store: &HubStore,
    cursor_key: &CursorKey,
    publication_gate: &PublicationGate,
    intent: crate::db::ImportPublicationIntent,
) -> Result<ImportPublicationOutcome, SourceDbImportError> {
    let vehicle_id = intent.binding.vehicle_id;
    if !intent.committed {
        // The run never committed: its intent goes, and a committed intent
        // it would have replaced is back and finished now (review finding 4).
        return match store.restore_superseded_import_publication_intent(
            publication_gate,
            vehicle_id,
            intent.run_id,
        )? {
            Some(previous) if previous.committed => {
                resume_import_publication(store, cursor_key, publication_gate, previous)
            }
            _ => Ok(ImportPublicationOutcome::Abandoned),
        };
    }
    let current = store
        .physical_v3_import_revision(vehicle_id)?
        .is_some_and(|revision| revision.run_id == intent.run_id);
    if !current {
        store.clear_import_publication_intent(publication_gate, vehicle_id, Some(intent.run_id))?;
        return Ok(ImportPublicationOutcome::Abandoned);
    }
    let refused = |reason: String| Ok(ImportPublicationOutcome::Refused(reason.into()));
    let (updates, source) = match read_import_publication_capture(store, &intent) {
        Ok(capture) => capture,
        Err(reason) => return refused(reason),
    };

    // Schema 2.2, as the import's own run publishes it after its commit.
    let Some((base_snapshot_id, head_sequence, _)) = store.v2_head(vehicle_id)? else {
        return refused("the committed import's lineage is gone".into());
    };
    let head_sequence =
        u64::try_from(head_sequence).map_err(|_| StoreError::InvalidStoredSequence)?;
    let expected = match production_updates_head(store, vehicle_id) {
        Ok(expected) => expected,
        Err(error) => return refused(format!("the schema-2.2 head: {error}")),
    };
    if let Err(error) = publish_production_updates_schema_22_with_gate(
        store,
        cursor_key,
        &intent.binding,
        updates,
        publication_gate,
        &expected,
        Some((base_snapshot_id, head_sequence)),
    ) {
        return Ok(ImportPublicationOutcome::Refused(schema_22_refusal(&error)));
    }
    import_publication_crash_point("schema_22");

    // The seam the committed lineage proved, planned again from the same
    // source sessions: the commit already applied it, so nothing restates.
    // The publication gate serialises publishers. A collector can still
    // commit a new journey before the captured stage is opened. Keep the
    // projected rows read by this decision until its head is built.
    let (seam, stored) = if store.import_seam_present(vehicle_id)? {
        let (run, applied, rows) = store.import_seam_for_handback_with_stored_rows(
            publication_gate,
            vehicle_id,
            intent.binding.selected_car_id,
            &source.drives,
            &source.charges,
        )?;
        if !applied {
            return refused("the import's seam plan now restates an imported row".into());
        }
        (Some(run.ahead.packs), Some(rows))
    } else {
        (None, None)
    };
    #[cfg(test)]
    if let Some(tick) = AFTER_HANDBACK_SEAM.with(|hook| hook.borrow_mut().take()) {
        tick();
    }
    let adopted = match adopt_import_publication_capture(store, publication_gate, &intent) {
        Ok(stage) => stage,
        Err(reason) => return refused(format!("the capture was not adopted: {reason}")),
    };
    let (working, _) = match open_kept_working(store, vehicle_id, &intent.kept, &intent.binding) {
        Ok(opened) => opened,
        Err(error) => return Ok(ImportPublicationOutcome::Refused(error.into())),
    };
    match publish_import_physical(
        store,
        cursor_key,
        publication_gate,
        &intent,
        working,
        seam.as_ref(),
        Some(&adopted),
        stored.as_ref(),
    ) {
        Ok(publication) => Ok(ImportPublicationOutcome::Finished(
            publication.map(|publication| publication.kind),
        )),
        Err(SourceDbImportError::PhysicalPublication(
            crate::physical_publication::SourceDbPhysicalPublicationError::Stage(error),
        )) => Ok(ImportPublicationOutcome::Refused(ImportRefusal {
            text: format!("the captured stage: {error}"),
            short_of_room: matches!(error, crate::source_db_stage::SourceDbStageError::InsufficientFreeSpace { .. }),
        })),
        Err(error) => Err(error),
    }
}

/// The capture's schema-2.2 facts, for the reviewed source this build pins,
/// and its source sessions, both checked against the intent.
fn read_import_publication_capture(
    store: &HubStore,
    intent: &crate::db::ImportPublicationIntent,
) -> Result<(DirectUpdatesSourceV2_2, KeptPhysicalSource), String> {
    let (updates, source) = read_import_publication_files(store, intent)?;
    let updates = updates
        .into_source()
        .map_err(|reason| format!("the captured schema-2.2 facts: {reason}"))?;
    Ok((updates, source))
}

/// The vehicle's pending publication, when it is a committed import captured
/// under an earlier reviewed source (issue #501). This build can never finish
/// it, only replace it, so a full import may fold the lineage beside it. Every
/// capture file is checked against its record first; the swap checks that the
/// publication is still the vehicle's current import revision. The error is a
/// fixed text for the log: it names no vehicle and no file.
fn pending_capture_from_earlier_source(
    store: &HubStore,
    _publication_gate: &PublicationGate,
    vehicle_id: Uuid,
) -> Result<Option<crate::db::ImportPublicationIntent>, &'static str> {
    let intent = store
        .import_publication_intent(vehicle_id)
        .map_err(|_| "its record could not be read")?;
    let Some(intent) = intent.filter(|intent| intent.committed && intent.superseding.is_none()) else {
        return Ok(None);
    };
    const FACTS: &str = "its source facts or sessions are missing or differ from their record";
    const ARCHIVE: &str = "its archive could not be decoded and checked";
    let archive = intent.kept.archive.as_ref().ok_or(FACTS)?;
    let updates_file = fold_capture_file(store, &import_publication_updates_name(vehicle_id, archive.generation))
        .map_err(|_| FACTS)?;
    let source_file = fold_capture_file(store, &kept_generation_source_name(vehicle_id, archive.generation))
        .map_err(|_| FACTS)?;
    if updates_file.identity == source_file.identity {
        return Err(FACTS);
    }
    let updates_identity = updates_file.identity;
    let source_identity = source_file.identity;
    let updates_bytes = updates_file.read().map_err(|_| FACTS)?;
    if Sha256Digest::of_bytes(&updates_bytes).to_string() != intent.updates {
        return Err(FACTS);
    }
    let updates: CapturedUpdatesV2_2 = serde_json::from_slice(&updates_bytes).map_err(|_| FACTS)?;
    let source_bytes = source_file.read().map_err(|_| FACTS)?;
    if Sha256Digest::of_bytes(&source_bytes).to_string() != intent.kept.source {
        return Err(FACTS);
    }
    let source: KeptPhysicalSource = serde_json::from_slice(&source_bytes).map_err(|_| FACTS)?;
    if source.binding != intent.binding {
        return Err(FACTS);
    }
    if !updates.is_from_earlier_source() {
        return Ok(None);
    }
    let name = kept_archive_name(vehicle_id, archive.generation);
    let (directory, identity) = fold_capture_location(store, &name).map_err(|_| ARCHIVE)?;
    if identity == updates_identity || identity == source_identity {
        return Err(ARCHIVE);
    }
    // Decoding authenticates the archive's bytes, binding and rows. The copy
    // goes to the imports folder, where the next import reclaims it if this
    // one is killed.
    SourceDbStage::decode_kept_archive_into_with_identity(
        directory,
        &name,
        crate::source_db_stage::KeptArchiveExpected {
            identity: kept_archive_identity(&intent.binding),
            logical: &intent.kept.stage,
            digest: &archive.digest,
            bytes: archive.bytes,
            decoded_bytes: archive.decoded_bytes,
        },
        Some(&store.imports_dir()),
        Some(identity),
    )
    .and_then(SourceDbStage::discard)
    .map_err(|_| "its archive could not be decoded and checked")?;
    Ok(Some(intent))
}

/// Locate exactly one singly linked regular member across the publication folders.
fn fold_capture_location(store: &HubStore, name: &str) -> Result<(std::path::PathBuf, (u64, u64)), ()> {
    use std::os::unix::fs::MetadataExt;
    let mut found = None;
    for directory in [import_publication_dir(store), physical_kept_dir(store)] {
        match std::fs::symlink_metadata(&directory) {
            Ok(metadata) if metadata.is_dir() => {},
            Ok(_) => return Err(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(_) => return Err(()),
        }
        let metadata = match std::fs::symlink_metadata(directory.join(name)) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(_) => return Err(()),
        };
        if found.is_some() || !metadata.is_file() || metadata.nlink() != 1 {
            return Err(());
        }
        found = Some((directory, (metadata.dev(), metadata.ino())));
    }
    found.ok_or(())
}

struct FoldCaptureFile {
    file: std::fs::File,
    identity: (u64, u64),
}

impl FoldCaptureFile {
    fn read(mut self) -> Result<Vec<u8>, ()> {
        use std::io::Read;
        let mut bytes = Vec::new();
        self.file.read_to_end(&mut bytes).map_err(|_| ())?;
        Ok(bytes)
    }
}

fn fold_capture_file(store: &HubStore, name: &str) -> Result<FoldCaptureFile, ()> {
    use std::os::unix::fs::MetadataExt;
    let (directory, identity) = fold_capture_location(store, name)?;
    let dir = rustix::fs::open(&directory,
        rustix::fs::OFlags::DIRECTORY | rustix::fs::OFlags::NOFOLLOW | rustix::fs::OFlags::CLOEXEC,
        rustix::fs::Mode::empty()).map_err(|_| ())?;
    let file = std::fs::File::from(rustix::fs::openat(&dir, name,
        rustix::fs::OFlags::RDONLY | rustix::fs::OFlags::NOFOLLOW | rustix::fs::OFlags::NONBLOCK | rustix::fs::OFlags::CLOEXEC,
        rustix::fs::Mode::empty()).map_err(|_| ())?);
    let opened = file.metadata().map_err(|_| ())?;
    if !opened.is_file() || opened.nlink() != 1 || identity != (opened.dev(), opened.ino()) {
        return Err(());
    }
    Ok(FoldCaptureFile { file, identity })
}

/// The capture's files as their intent records them, whichever reviewed
/// source they were read from.
fn read_import_publication_files(
    store: &HubStore,
    intent: &crate::db::ImportPublicationIntent,
) -> Result<(CapturedUpdatesV2_2, KeptPhysicalSource), String> {
    let vehicle_id = intent.binding.vehicle_id;
    let archive = intent
        .kept
        .archive
        .as_ref()
        .ok_or("the capture names no kept archive")?;
    // The capture's files, wherever an earlier attempt left them.
    let read_capture = |name: String| -> Result<Vec<u8>, String> {
        let captured = import_publication_dir(store).join(&name);
        let kept = physical_kept_dir(store).join(&name);
        std::fs::read(&captured)
            .or_else(|_| std::fs::read(&kept))
            .map_err(|error| format!("the capture file {name}: {error}"))
    };
    let updates = match read_capture(import_publication_updates_name(
        vehicle_id,
        archive.generation,
    )) {
        Ok(bytes) if Sha256Digest::of_bytes(&bytes).to_string() == intent.updates => bytes,
        Ok(_) => return Err("the captured schema-2.2 facts differ from their record".into()),
        Err(reason) => return Err(reason),
    };
    let updates = match serde_json::from_slice::<CapturedUpdatesV2_2>(&updates)
    {
        Ok(updates) => updates,
        Err(error) => return Err(format!("the captured schema-2.2 facts: {error}")),
    };
    let source = match read_capture(kept_generation_source_name(vehicle_id, archive.generation)) {
        Ok(bytes) if Sha256Digest::of_bytes(&bytes).to_string() == intent.kept.source => bytes,
        Ok(_) => return Err("the captured source sessions differ from their record".into()),
        Err(reason) => return Err(reason),
    };
    let source = match serde_json::from_slice::<KeptPhysicalSource>(&source) {
        Ok(source) if source.binding == intent.binding => source,
        Ok(_) => return Err("the captured source sessions name another binding".into()),
        Err(error) => return Err(format!("the captured source sessions: {error}")),
    };

    Ok((updates, source))
}

#[cfg(test)]
thread_local! {
    static AFTER_RESUME_BUILD: std::cell::RefCell<Option<Box<dyn FnMut()>>> =
        const { std::cell::RefCell::new(None) };
    static ON_RESUME_FINAL: std::cell::RefCell<Option<Box<dyn FnOnce()>>> =
        const { std::cell::RefCell::new(None) };
}

struct ResumeImportBasis {
    physical: crate::db::PlanBasis,
    legacy: (Uuid, i64, Sha256Digest),
    updates_head: Option<crate::updates_delivery::ProductionUpdatesHead>,
    next_sequence: u64,
}

struct ResumeImportBuild {
    source: KeptPhysicalSource,
    updates: Option<crate::updates_delivery::BuiltProductionUpdates>,
    seam: Result<ResumeImportSeam, String>,
}

struct ResumeImportSeam {
    packs: crate::import::source_db::seam::SeamPackPlan,
    physical: Result<ResumeImportPhysical, ResumeImportPhysicalError>,
}

enum ResumeImportPhysicalError {
    Unplannable(String),
    Refused(String),
    /// Refused for lack of room, with the typed error that names it.
    ShortOfRoom(Box<SourceDbImportError>),
}

struct ResumeImportPhysical {
    planned: HandbackStagePlan,
    head: Option<crate::physical_publication::BuiltHandbackHead>,
    working: crate::source_db_stage::OwnedSourceDbStage,
    month_for: Option<crate::db::PendingPhysicalV3Admission>,
}

/// The service has the run lock and can drop the publication gate during
/// recovery. A direct import already owns the gate across its pass and uses
/// the caller-held resume path.
fn resume_import_publications_in_handback(
    store: &HubStore,
    cursor_key: &CursorKey,
    run: &HandbackRunGuard<'_>,
    clock: &HandbackGateClock<'_>,
) -> Result<Vec<(Uuid, ImportPublicationOutcome)>, SourceDbImportError> {
    #[cfg(test)]
    if RESUME_FAILS.with(|fails| fails.replace(false)) {
        return Err(StoreError::InvalidImportGeneration.into());
    }
    let vehicles = {
        let Some(gate) = clock.acquire(store)? else {
            return Ok(Vec::new());
        };
        let intents = store.import_publication_intents()?;
        sweep_import_publication_files(store);
        drop(gate);
        intents
    };
    let mut outcomes = Vec::new();
    for (vehicle, _) in vehicles {
        if clock.stopped() {
            break;
        }
        let outcome = checked_resume_outcome(resume_import_publication_in_handback(
            store, cursor_key, run, clock, vehicle,
        ))?;
        if matches!(&outcome, ImportPublicationOutcome::Refused(refusal) if refusal.short_of_room) {
            warn_import_publication_short_of_room();
        }
        outcomes.push((vehicle, outcome));
    }
    Ok(outcomes)
}

fn resume_import_publication_in_handback(
    store: &HubStore,
    cursor_key: &CursorKey,
    run: &HandbackRunGuard<'_>,
    clock: &HandbackGateClock<'_>,
    vehicle: Uuid,
) -> Result<ImportPublicationOutcome, SourceDbImportError> {
    use ImportPublicationOutcome::{Abandoned, Refused};

    let stopped = || Refused("import publication stopped or the gate wait expired".into());
    for _ in 0..3 {
        let now = handback_clock_ms()?;
        let run_id = Uuid::new_v4();
        let relative = PathBuf::from(format!(".staging/handback-{run_id}"));
        let mut scratch = HandbackScratch {
            path: store.packs_dir().join(&relative),
            created: false,
        };
        let (intent, basis) = {
            let Some(gate) = clock.acquire(store)? else {
                return Ok(stopped());
            };
            // The header distinguishes a malformed record from one a competing
            // publisher completed before PREFLIGHT took the gate.
            let physical = store.plan_basis(vehicle)?;
            let Some(intent) = physical.import_intent.clone() else {
                return Ok(if physical.import_publication_pending {
                    Refused("the import's publication intent does not read back".into())
                } else {
                    Abandoned
                });
            };
            if !intent.committed {
                if store
                    .restore_superseded_import_publication_intent(&gate, vehicle, intent.run_id)?
                    .is_some_and(|previous| previous.committed)
                {
                    continue;
                }
                sweep_import_publication_files(store);
                return Ok(Abandoned);
            }
            if physical
                .import_revision
                .as_ref()
                .is_none_or(|revision| revision.run_id != intent.run_id)
            {
                store.clear_import_publication_intent(&gate, vehicle, Some(intent.run_id))?;
                sweep_import_publication_files(store);
                return Ok(Abandoned);
            }
            if physical.binding.as_ref() != Some(&intent.binding) || !physical.vehicle_active {
                return Ok(Refused(
                    "the capture no longer has its active projection binding".into(),
                ));
            }
            if physical.coverage_unreconciled {
                return Ok(Refused(
                    "the collection coverage has not been reconciled".into(),
                ));
            }
            let Some(legacy) = store.v2_head(vehicle)? else {
                return Ok(Refused("the committed import's lineage is gone".into()));
            };
            let updates_head = match production_updates_head(store, vehicle) {
                Ok(head) => head,
                Err(error) => return Ok(Refused(format!("the schema-2.2 head: {error}").into())),
            };
            let next_sequence = store.next_full_snapshot_sequence_preview(vehicle)?;
            store.record_handback_candidate(
                run,
                &gate,
                vehicle,
                &crate::db::HandbackCandidate {
                    run_id,
                    started_at_ms: now,
                    files: vec![relative],
                },
            )?;
            (
                intent,
                ResumeImportBasis {
                    physical,
                    legacy,
                    updates_head,
                    next_sequence,
                },
            )
        };

        let mut built = clock.build(|| {
            scratch.create().map_err(ImportRefusal::from).and_then(|()| {
                build_resumed_import(store, cursor_key, &intent, &basis, &scratch.path, now)
            })
        });
        if clock.stopped() {
            return Ok(stopped());
        }
        if built.is_ok() {
            #[cfg(test)]
            AFTER_RESUME_BUILD.with(|hook| {
                if let Some(probe) = hook.borrow_mut().as_mut() {
                    probe();
                }
            });
            import_publication_crash_point("resume-built");
            handback_crash_point("resume-built");
        }

        let result = (|| -> Result<Option<ImportPublicationOutcome>, SourceDbImportError> {
            let Some(gate) = clock.acquire(store)? else {
                return Ok(Some(stopped()));
            };
            if store.plan_basis(vehicle)? != basis.physical
                || store.v2_head(vehicle)? != Some(basis.legacy)
            {
                return Ok(None);
            }
            match production_updates_head(store, vehicle) {
                Ok(current) if current == basis.updates_head => {}
                Ok(_) => return Ok(None),
                Err(error) => return Ok(Some(Refused(format!("the schema-2.2 head: {error}").into()))),
            }
            let build = match &mut built {
                Ok(build) => build,
                Err(reason) => return Ok(Some(Refused(reason.clone()))),
            };
            if let Some(sequence) = build
                .updates
                .as_ref()
                .and_then(|updates| updates.sequence_to_reserve())
                && store.next_full_snapshot_sequence_preview(vehicle)? != sequence
            {
                return Ok(None);
            }
            #[cfg(test)]
            if let Some(probe) = ON_RESUME_FINAL.with(|hook| hook.borrow_mut().take()) {
                probe();
            }
            finish_resumed_import(
                store,
                run,
                &gate,
                run_id,
                &intent,
                &basis.physical,
                build,
                now,
            )
        })();
        if !clock.stopped()
            && let Ok(Some(ImportPublicationOutcome::Finished(Some(_)))) = result
            && let Ok(build) = &mut built
            && let Ok(seam) = &mut build.seam
            && let Ok(physical) = &mut seam.physical
            && let Some(admission) = physical.month_for.take()
        {
            let month = clock.build(|| {
                crate::sync::prepared_map::build_selected_month(
                    store, cursor_key, physical.working.stage_mut(), &admission, now, &scratch.path,
                )
            });
            if !clock.stopped() && let Err(_reason) = finish_prepared_month(
                store,
                cursor_key,
                clock,
                &admission,
                month.map_err(|error| error.to_string()),
            ) {
                tracing::warn!("optional prepared month is unavailable after import recovery");
            }
        }
        drop(built);
        let sweep = result.is_err() || matches!(result, Ok(Some(Refused(_))));
        let cleaned =
            cleanup_handback_attempt(store, run, clock, vehicle, run_id, &mut scratch, sweep);
        match result? {
            Some(outcome) => return Ok(outcome),
            None if !cleaned => return Ok(stopped()),
            None => continue,
        }
    }
    Ok(Refused(
        "the import publication went stale three times".into(),
    ))
}

fn build_resumed_import(
    store: &HubStore,
    cursor_key: &CursorKey,
    intent: &crate::db::ImportPublicationIntent,
    basis: &ResumeImportBasis,
    scratch: &Path,
    now: i64,
) -> Result<ResumeImportBuild, ImportRefusal> {
    let vehicle = intent.binding.vehicle_id;
    let (updates, source) = read_import_publication_capture(store, intent)?;
    let sequence = u64::try_from(basis.legacy.1).map_err(|error| error.to_string())?;
    let updates = crate::updates_delivery::build_interrupted_import_updates(
        store,
        cursor_key,
        &intent.binding,
        updates,
        &basis.updates_head,
        (basis.legacy.0, sequence),
        scratch,
        basis.next_sequence,
    )
    .map_err(|error| schema_22_refusal(&error))?;

    let seam = match store.dry_run_handback_with_rows(
        vehicle,
        intent.binding.selected_car_id,
        &source.drives,
        &source.charges,
    ) {
        Ok((dry, _))
            if !dry.ahead.restated_drives.is_empty() || !dry.ahead.restated_charges.is_empty() =>
        {
            Err("the import's seam plan now restates an imported row".into())
        }
        Ok((dry, stored)) => {
            let active = store
                .drive_repair_active_layer(vehicle)
                .map_err(|error| error.to_string())?;
            let pre_rows = active
                .iter()
                .flat_map(|active| &active.components)
                .map(|component| (&component.component_key, &component.before));
            if active.as_ref().map(|active| active.layer.layer.as_str())
                != basis.physical.repair_layer.as_deref()
                || !pre_rows.eq(basis
                    .physical
                    .repair_pre_rows
                    .iter()
                    .map(|(key, before)| (key, before)))
            {
                return Err("the repair layer changed during recovery".into());
            }
            let packs = dry.ahead.packs;
            let physical = build_resumed_import_physical(
                store,
                cursor_key,
                intent,
                &basis.physical,
                scratch,
                now,
                &packs,
                &stored,
                active,
                None,
            );
            Ok(ResumeImportSeam { packs, physical })
        }
        Err(error) => Err(error.to_string()),
    };
    Ok(ResumeImportBuild {
        source,
        updates: Some(updates),
        seam,
    })
}

#[allow(clippy::too_many_arguments)]
fn build_resumed_import_physical(
    store: &HubStore,
    cursor_key: &CursorKey,
    intent: &crate::db::ImportPublicationIntent,
    basis: &crate::db::PlanBasis,
    scratch: &Path,
    now: i64,
    packs: &crate::import::source_db::seam::SeamPackPlan,
    stored: &crate::db::ImportSeamStoredRows,
    active: Option<crate::db::ActiveDriveRepairLayer>,
    captured_stage: Option<crate::source_db_stage::OwnedSourceDbStage>,
) -> Result<ResumeImportPhysical, ResumeImportPhysicalError> {
    use ResumeImportPhysicalError::{Refused, ShortOfRoom, Unplannable};

    let mut working = if let Some(mut stage) = captured_stage {
        let digest = stage.stage_mut().sealed_content_digest()
            .map_err(|error| Refused(error.to_string()))?;
        if digest.to_string() != intent.kept.stage {
            return Err(Refused("the retained stage does not match the durable import capture".into()));
        }
        stage
    } else {
        let vehicle = intent.binding.vehicle_id;
        let archive = intent.kept.archive.as_ref().ok_or_else(|| {
            Refused("the capture does not name a kept archive".into())
        })?;
        let captured = import_publication_dir(store);
        let directory = if captured.join(kept_archive_name(vehicle, archive.generation)).exists() {
            captured
        } else {
            physical_kept_dir(store)
        };
        open_archived_working_in_scratch(
            &directory, &intent.kept, archive, &intent.binding, scratch,
        ).map_err(|error| match error.short_of_room {
            Some(space) => ShortOfRoom(Box::new(space.into())),
            None => Refused(error.text),
        })?
    };
    let planned = plan_handback_stage(
        store,
        &intent.binding,
        working.stage_mut(),
        basis,
        packs,
        stored,
        active,
    )
    .map_err(|error| match error {
        PhysicalPlanError::Unplannable(reason) => Unplannable(reason),
        PhysicalPlanError::Stage(error @ crate::source_db_stage::SourceDbStageError::InsufficientFreeSpace { .. }) => {
            ShortOfRoom(Box::new(error.into()))
        }
        error => Refused(format!("the captured stage plan: {error:?}")),
    })?;
    let head = if planned.stale_repairs.is_empty() {
        Some(
            crate::physical_publication::build_handback_head(
                store,
                cursor_key,
                intent.binding.clone(),
                working.stage_mut(),
                scratch,
                now,
            )
            .map_err(head_build_refusal)?,
        )
    } else {
        None
    };
    Ok(ResumeImportPhysical {
        planned,
        head,
        working,
        month_for: None,
    })
}

fn head_build_refusal(
    error: crate::physical_publication::SourceDbPhysicalPublicationError,
) -> ResumeImportPhysicalError {
    use crate::hub_pack::ProjectionPackError;
    use crate::physical_fragments::SourceDbPhysicalFragmentError;
    use crate::physical_publication::SourceDbPhysicalPublicationError as Publication;
    use crate::source_db_stage::SourceDbStageError;
    match error {
        Publication::Pack(ProjectionPackError::InsufficientFreeSpace { .. })
        | Publication::Stage(SourceDbStageError::InsufficientFreeSpace { .. })
        | Publication::Fragment(
            SourceDbPhysicalFragmentError::Pack(ProjectionPackError::InsufficientFreeSpace { .. })
            | SourceDbPhysicalFragmentError::Stage(SourceDbStageError::InsufficientFreeSpace { .. }),
        ) => ResumeImportPhysicalError::ShortOfRoom(Box::new(error.into())),
        error => ResumeImportPhysicalError::Refused(error.to_string()),
    }
}

/// M03-T26: keep the repair candidate index captured with a published or
/// promoted import. The import has already committed and withdrew the
/// previous index before it could commit, so a failure here leaves no index
/// to plan from until a later import records one; it is logged without row
/// values.
fn record_repair_candidates(
    store: &HubStore,
    source_id: Uuid,
    vehicle_id: Uuid,
    packs: &mut StagedProjectionPacks,
    at_ms: i64,
) {
    let Some(index) = packs.repair_candidates.take() else {
        return;
    };
    if let Err(_error) = store.record_drive_repair_index(source_id, vehicle_id, &index, at_ms) {
        tracing::warn!("drive repair candidate index was not recorded");
    }
}

/// An unchanged completed-history fingerprint deliberately skips lineage
/// publication, but the bounded source pass may still have observed a newer
/// open drive, charge, or state tail. Retain no candidate pack and atomically
/// make that reconciled tail durable before consuming the generation.
#[allow(clippy::too_many_arguments)]
fn promote_unchanged_direct_import(
    store: &HubStore,
    publication_gate: &PublicationGate,
    run_id: Uuid,
    source_id: Uuid,
    vehicle_id: Uuid,
    car_id: i64,
    updated_at_ms: i64,
    direct: &mut StagedProjectionPacks,
    materialisation: Option<crate::db::DirectImportMaterialisation<'_>>,
    history: Option<&crate::db::PreparedHistorySuccessor<'_>>,
) -> Result<crate::db::OpenSessionSeedReport, SourceDbImportError> {
    // A full direct capture cannot become a delta. Keep the candidate from
    // removing the files on drop, then remove only packs which no catalogue
    // entry references before the no-publication generation promotion.
    direct.keep_chunks();
    discard_unpublished_chunks(store, publication_gate, &direct.chunks)?;
    let promoted = match materialisation {
        Some(materialisation) => store.promote_import_generation_with_charge_history(
            publication_gate,
            run_id,
            source_id,
            vehicle_id,
            car_id,
            updated_at_ms,
            materialisation,
            history,
        )?,
        None => {
            store.promote_import_generation(run_id, source_id, vehicle_id, car_id, updated_at_ms)?
        }
    };
    record_repair_candidates(store, source_id, vehicle_id, direct, updated_at_ms);
    Ok(promoted)
}

struct PreparedHistoryCatchup<'a> {
    transaction: crate::db::PreparedHistorySuccessor<'a>,
    working: crate::source_db_stage::OwnedSourceDbStage,
    scratch: tempfile::TempDir,
    now_ms: i64,
}

struct HistoryCatchupInput<'a> {
    intent: &'a crate::db::ImportPublicationIntent,
    legacy_head: (Uuid, i64, Sha256Digest),
    updates: &'a DirectUpdatesSourceV2_2,
    drives: &'a [ProjectionDrive],
    charges: &'a [ProjectionCharge],
    stage: Option<crate::source_db_stage::OwnedSourceDbStage>,
    policy: CaptureCutoverPolicy<'a>,
}

/// Capture one direct source snapshot for either the normal import path or
/// the one-time inventory-only compatibility bridge. The bridge deliberately
/// uses initial-state capture and a retired physical fragment layout, but it
/// never writes a candidate pack.
#[allow(clippy::too_many_arguments)]
async fn capture_direct_import_snapshot(
    store: &HubStore,
    publication_gate: &PublicationGate,
    run_id: Uuid,
    source: &ReadOnlySource,
    password: &SourceDbPassword,
    selected_car_id: i64,
    limits: SourceDbReadLimits,
    binding: ProjectionBinding,
    capture_snapshot_id: Uuid,
    capture_range: SequenceRange,
    source_id: Uuid,
    vehicle_id: Uuid,
    successor: bool,
    fold_probe: bool,
    window_rebind: bool,
    legacy_bridge: bool,
    capture_physical: bool,
    cutover_policy: CaptureCutoverPolicy<'_>,
    progress: SourceDbMigrationProgressReporter,
) -> Result<DirectSnapshotCapture, SourceDbDirectError> {
    let writer = ProjectionPackWriter::new(store.packs_dir())
        .with_minimum_free_bytes(limits.minimum_free_bytes);
    let imports_dir = store.imports_dir();
    let stage_capture = if capture_physical {
        DirectStageCapture::PhysicalHistory(&imports_dir)
    } else {
        DirectStageCapture::ChargeSamples(&imports_dir)
    };
    if legacy_bridge {
        return capture_direct_snapshot_for_legacy_bridge(
            source,
            password,
            selected_car_id,
            limits,
            &writer,
            binding,
            capture_snapshot_id,
            capture_range,
            stage_capture,
            progress,
            |state_limits| {
                direct_projection_state_capture(
                    store,
                    publication_gate,
                    run_id,
                    vehicle_id,
                    source_id,
                    selected_car_id,
                    false,
                    state_limits,
                )
            },
        )
        .await;
    }
    let capture_factory =
        |state_limits| -> Result<SourceDbProjectionStateCapture, SourceDbDirectError> {
            let capture = direct_projection_state_capture(
                store,
                publication_gate,
                run_id,
                vehicle_id,
                source_id,
                selected_car_id,
                successor,
                state_limits,
            )?;
            if window_rebind {
                return Ok(capture.with_rebind_seam_lens(store.import_seam_capture_lens(vehicle_id)?));
            }
            Ok(capture)
        };
    if successor {
        let mode = match cutover_policy {
            CaptureCutoverPolicy::HistoryRefresh { .. } => SuccessorCaptureMode::Bounded,
            CaptureCutoverPolicy::HistorySnapshot | CaptureCutoverPolicy::HistoryRebuild { .. } => {
                // A fold probe cannot publish its capture: unchanged history
                // promotes the existing head, and changed history aborts before
                // publication. The gate keeps the positive fold proof valid.
                // Otherwise, retain the full candidate if the fence cannot be read.
                if fold_probe || store.v2_live_delta_history(publication_gate, vehicle_id).unwrap_or(false) {
                    SuccessorCaptureMode::Disposable
                } else {
                    SuccessorCaptureMode::Full
                }
            }
            _ => SuccessorCaptureMode::Full,
        };
        let position_reuse = if capture_physical && source.verifies_history_role() {
            prepare_history_position_reuse(
                store, &binding, (mode == SuccessorCaptureMode::Bounded).then_some(limits.maximum_stage_bytes),
            )
        } else {
            None
        };
        capture_direct_successor_diff_with_projection_state(
            source,
            password,
            selected_car_id,
            limits,
            &writer,
            binding,
            capture_snapshot_id,
            capture_range,
            stage_capture,
            position_reuse,
            mode,
            progress,
            capture_factory,
        )
        .await
    } else {
        write_direct_full_snapshot_with_projection_state(
            source,
            password,
            selected_car_id,
            limits,
            &writer,
            binding,
            capture_snapshot_id,
            capture_range,
            stage_capture,
            window_rebind,
            progress,
            capture_factory,
        )
        .await
    }
}

fn prepare_history_position_reuse(
    store: &HubStore,
    binding: &ProjectionBinding,
    maximum_archive_bytes: Option<u64>,
) -> Option<crate::source_db_reader::HistoryPositionArchive> {
    let load = || {
        let Some((checkpoint, kept)) = store.history_position_archive(binding)
            .map_err(|error| error.to_string())? else {
            return Ok(None);
        };
        let Some(archive) = kept.archive.clone().filter(|archive| {
            maximum_archive_bytes.is_none_or(|maximum| archive.decoded_bytes <= maximum && archive.bytes <= maximum)
        }) else {
            return Ok(None);
        };
        let kept_dir = physical_kept_dir(store);
        let imports_dir = store.imports_dir();
        let binding = binding.clone();
        let open = move |checkpoint| {
            let load = || {
                let stage = SourceDbStage::decode_kept_archive_into(
                    &kept_dir,
                    &kept_archive_name(binding.vehicle_id, archive.generation),
                    crate::source_db_stage::KeptArchiveExpected {
                        identity: kept_archive_identity(&binding),
                        logical: &kept.stage,
                        digest: &archive.digest,
                        bytes: archive.bytes,
                        decoded_bytes: archive.decoded_bytes,
                    },
                    Some(&imports_dir),
                )?;
                Ok::<_, crate::source_db_stage::SourceDbStageError>(crate::source_db_reader::HistoryPositionReuse {
                    checkpoint,
                    stage: crate::source_db_stage::OwnedSourceDbStage::new(stage),
                })
            };
            load().map_err(|_error| {
                tracing::warn!("verified position checkpoint stage unavailable");
            }).ok()
        };
        Ok::<_, String>(Some(crate::source_db_reader::HistoryPositionArchive {
            checkpoint,
            open: Box::new(open),
        }))
    };
    match load() {
        Ok(prior) => prior,
        Err(_error) => {
            tracing::warn!("verified position checkpoint metadata unavailable");
            None
        }
    }
}

impl PreparedHistoryCatchup<'_> {
    fn finish(
        mut self,
        store: &HubStore,
        cursor_key: &CursorKey,
    ) -> (ProductionUpdatesPublication, crate::physical_publication::PhysicalV3Publication) {
        let physical = self.transaction.physical.publication().clone();
        if let Err(_error) = crate::sync::prepared_map::publish_selected_month(
            store, cursor_key, self.working.stage_mut(), &physical.admission, self.now_ms,
        ) {
            tracing::warn!("optional prepared month is unavailable after history import");
        }
        drop(self.working);
        drop(self.scratch);
        let intent = self.transaction.intent;
        remove_superseded_kept_files(store, intent.binding.vehicle_id, Some(&intent.kept));
        sweep_import_publication_files(store);
        let updates = match self.transaction.updates {
            crate::updates_delivery::BuiltProductionUpdates::Unchanged(publication) => *publication,
            crate::updates_delivery::BuiltProductionUpdates::New(candidate) => candidate.publication,
        };
        (updates, physical)
    }
}

fn finish_history_catchup(
    prepared: Option<PreparedHistoryCatchup<'_>>,
    store: &HubStore,
    cursor_key: &CursorKey,
) -> (Option<ProductionUpdatesPublication>, Option<crate::physical_publication::PhysicalV3Publication>) {
    if let Some(prepared) = prepared {
        let (updates, physical) = prepared.finish(store, cursor_key);
        (Some(updates), Some(physical))
    } else {
        (None, None)
    }
}

#[allow(clippy::too_many_arguments)]
fn prepare_history_catchup<'a>(
    store: &HubStore,
    cursor_key: &CursorKey,
    gate: &PublicationGate,
    input: &mut HistoryCatchupInput<'a>,
    seam: Option<&crate::import::source_db::seam::SeamPackPlan>,
    replacing_base: bool,
) -> Result<PreparedHistoryCatchup<'a>, SourceDbImportError> {
    use std::os::unix::fs::PermissionsExt;

    let HistoryCatchupInput { intent, legacy_head, updates, drives, charges, policy, .. } = *input;
    policy.check()?;
    let vehicle_id = intent.binding.vehicle_id;
    let failure = |reason| SourceDbImportError::HistoryPublicationPreparation { vehicle_id, reason };
    let now_ms = handback_clock_ms()?;
    let staging = store.packs_dir().join(".staging");
    crate::hub_pack::ensure_private_staging_directory(&staging)?;
    let scratch = tempfile::Builder::new()
        .prefix("history-import-")
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir_in(&staging)
        .map_err(|error| failure(error.to_string()))?;
    let basis = store.plan_basis(vehicle_id)?;
    let (dry, stored) = store.dry_run_handback_with_rows(
        vehicle_id, intent.binding.selected_car_id, drives, charges,
    )?;
    let packs = seam.unwrap_or(&dry.ahead.packs);
    let active = store.drive_repair_active_layer(vehicle_id)?;
    let physical = build_resumed_import_physical(
        store, cursor_key, intent, &basis, scratch.path(), now_ms, packs, &stored, active,
        input.stage.take(),
    ).map_err(|error| match error {
        ResumeImportPhysicalError::ShortOfRoom(error) => *error,
        ResumeImportPhysicalError::Unplannable(reason) | ResumeImportPhysicalError::Refused(reason) => failure(reason),
    })?;
    let head = physical.head.ok_or_else(|| failure("the physical import plan no longer matches the active repair".into()))?;
    policy.check()?;
    let physical_head = head.install_for_history_import(store, gate, now_ms)?;
    let current_manifest = store.manifest_for_vehicle(vehicle_id)?;
    let expected_manifest = current_manifest.as_ref().map(|manifest| manifest.snapshot_id);
    let sequence = u64::try_from(legacy_head.1).map_err(|_| StoreError::InvalidStoredSequence)?;
    let updates = crate::updates_delivery::build_history_import_updates(
        store, gate, cursor_key, &intent.binding, updates.clone(), (legacy_head.0, sequence),
        !replacing_base, scratch.path(),
    ).map_err(SourceDbImportError::Schema22Preparation)?
        .install_interrupted_import_pack(store, gate)
        .map_err(SourceDbImportError::Schema22Preparation)?;
    if let crate::updates_delivery::BuiltProductionUpdates::New(candidate) = &updates {
        let current_updates = current_manifest.as_ref().filter(|manifest| {
            manifest.schema == crate::protocol::HUB_PROJECTION_SCHEMA_V3
        }).map(|manifest| manifest.snapshot_id);
        store.prepare_schema_22_manifest_pair(gate, &candidate.manifest, &candidate.noop, current_updates)?;
    }
    let expected_kept = store.physical_v3_kept(vehicle_id)?;
    // The time limit is most likely to be reached here, after the head was
    // built. Check it before the capture leaves the folder that is swept.
    policy.check()?;
    install_import_publication_capture_files(store, gate, intent).map_err(failure)?;
    Ok(PreparedHistoryCatchup {
        transaction: crate::db::PreparedHistorySuccessor {
            intent,
            expected_kept,
            expected_manifest,
            updates,
            physical: physical_head,
            coverage: basis.seam_present.then(|| crate::db::coverage_digest(packs.coverage().intervals())),
            repair_layer: physical.planned.layer,
            repair_pre_rows: physical.planned.first,
        },
        working: physical.working,
        scratch,
        now_ms,
    })
}

#[allow(clippy::too_many_arguments)]
fn finish_resumed_import(
    store: &HubStore,
    run: &HandbackRunGuard<'_>,
    gate: &PublicationGate,
    run_id: Uuid,
    intent: &crate::db::ImportPublicationIntent,
    basis: &crate::db::PlanBasis,
    build: &mut ResumeImportBuild,
    now: i64,
) -> Result<Option<ImportPublicationOutcome>, SourceDbImportError> {
    let vehicle = intent.binding.vehicle_id;
    let final_now = handback_clock_ms()?;
    let physical = build
        .seam
        .as_ref()
        .ok()
        .and_then(|seam| seam.physical.as_ref().ok());
    if let Some(physical) = physical
        && !physical.planned.stale_repairs.is_empty()
    {
        let superseded = store.supersede_stale_drive_repairs(
            gate,
            vehicle,
            &physical.planned.stale_repairs,
            final_now,
        )?;
        if superseded.len() != physical.planned.stale_repairs.len() {
            return Err(StoreError::ImportGenerationConflict.into());
        }
        return Ok(None);
    }
    let head = physical.and_then(|physical| physical.head.as_ref());
    if let Some(head) = head
        && head.recover_unrelated_rotation(store, gate, vehicle, final_now)?
    {
        return Ok(None);
    }
    let span = physical.and_then(|physical| physical.planned.facts.as_ref()?.span);
    if basis.seam_present
        && let Ok(seam) = &build.seam
        && !store.commit_handback_seam(
            gate,
            vehicle,
            intent.binding.selected_car_id,
            &build.source.drives,
            &build.source.charges,
            &seam.packs,
            span,
        )?
    {
        return Ok(None);
    }
    let updates = build
        .updates
        .take()
        .expect("the resumed schema-2.2 head was built");
    let mut names = head.map_or_else(Vec::new, |head| head.shared_names());
    names.extend(updates.shared_name());
    if !names.is_empty() {
        store.extend_handback_candidate(run, gate, vehicle, run_id, names)?;
    }
    if let Some(sequence) = updates.sequence_to_reserve()
        && store.reserve_next_full_snapshot_sequence(gate, vehicle)? != sequence
    {
        return Err(StoreError::ImportGenerationConflict.into());
    }
    if let Err(error) = updates.publish_interrupted_import(store, gate) {
        return Ok(Some(ImportPublicationOutcome::Refused(schema_22_refusal(&error))));
    }
    import_publication_crash_point("schema_22");
    // Ordinary resume finishes schema 2.2 even when the seam refuses the
    // physical publication. A restatement leaves the capture and intent pending.
    let seam = match &mut build.seam {
        Ok(seam) => seam,
        Err(reason) => return Ok(Some(ImportPublicationOutcome::Refused(reason.as_str().into()))),
    };
    let adopted = match adopt_import_publication_capture(store, gate, intent) {
        Ok(adopted) => adopted,
        Err(reason) => {
            return Ok(Some(ImportPublicationOutcome::Refused(
                format!("the capture was not adopted: {reason}").into(),
            )));
        }
    };
    let physical = match &mut seam.physical {
        Ok(physical) => physical,
        Err(ResumeImportPhysicalError::Refused(reason)) => {
            return Ok(Some(ImportPublicationOutcome::Refused(reason.as_str().into())));
        }
        Err(ResumeImportPhysicalError::ShortOfRoom(error)) => {
            return Ok(Some(ImportPublicationOutcome::Refused(ImportRefusal {
                text: error.to_string(),
                short_of_room: true,
            })));
        }
        Err(ResumeImportPhysicalError::Unplannable(_reason)) => {
            tracing::warn!("the recovered import's physical 1.4 head is unplannable");
            import_publication_crash_point("published");
            store.clear_import_publication_intent(gate, vehicle, Some(intent.run_id))?;
            sweep_import_publication_files(store);
            return Ok(Some(ImportPublicationOutcome::Finished(None)));
        }
    };
    let head = physical.head.take().expect("the resumed physical head was built");
    let snapshot = head.snapshot_id;
    if basis.seam_present {
        let coverage = crate::db::coverage_digest(seam.packs.coverage().intervals());
        store.record_physical_v3_seam_planned_with_coverage(gate, vehicle, snapshot, &coverage)?;
    }
    store.stamp_physical_v3_import_head(gate, vehicle, snapshot, intent.run_id)?;
    store.record_physical_v3_repair_layer(gate, vehicle, snapshot, physical.planned.layer.as_ref())?;
    for (key, before) in &physical.planned.first {
        if !store.record_drive_repair_pre_rows(gate, vehicle, key, before)? {
            return Err(StoreError::ImportGenerationConflict.into());
        }
    }
    let published = head.publish(store, gate, vehicle, final_now)?;
    import_publication_crash_point("published");
    store.clear_import_publication_intent(gate, vehicle, Some(intent.run_id))?;
    sweep_import_publication_files(store);
    if let Some(facts) = &physical.planned.facts {
        let inputs = handback_plan_inputs_layered(
            handback_plan_inputs(
                &adopted,
                &intent.binding,
                &seam.packs,
                facts.span,
                &facts.stored,
                now,
            ),
            layer_identity(physical.planned.layer.as_ref()),
        );
        let record = crate::db::PhysicalV3HandbackPlan {
            snapshot_id: snapshot.to_string(),
            span: facts.span,
            inputs,
            prepared: false,
        };
        if let Err(_error) = store.record_physical_v3_handback_plan(gate, vehicle, Some(&record)) {
            tracing::warn!("the recovered import's head plan was not recorded");
        }
    }
    physical.month_for = Some(published.admission);
    Ok(Some(ImportPublicationOutcome::Finished(Some(
        published.kind,
    ))))
}
