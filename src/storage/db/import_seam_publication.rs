// SPDX-License-Identifier: AGPL-3.0-only

// The import seam staged ahead of the packs and published with them
// (M03-T19, review REV-CX-M03-T16 finding 4). Nothing of the seam is applied
// before publication: the planner works the seam out in a transaction it
// rolls back, with the sync it would journal, and the importer writes that
// sync as live packs ahead of its own. Publication applies the seam, proves
// it journals exactly the staged sync, and makes both visible under one head.

/// One live delta the import seam publishes with its import: a run of the
/// vehicle's waiting sync mutations, in revision order, and the typed rows
/// they publish. The rows are spooled to disk as they are staged (#53), so a
/// staged seam holds no projected batch in memory; [`StagedSeamSync::rows`]
/// reads one back when its pack is written or its journal run compared.
#[derive(Debug, Clone)]
pub(crate) struct StagedSeamSync {
    pub(crate) from_revision: i64,
    pub(crate) to_revision: i64,
    rows: SpooledSeamRows,
}

impl StagedSeamSync {
    /// The sync mutations it publishes; the sequence advances by as many.
    pub(crate) fn mutation_count(&self) -> u64 {
        u64::try_from(self.to_revision - self.from_revision + 1).unwrap_or(0)
    }

    /// The rows, as live publication builds them, read back from the spool;
    /// the importer sets the sequence and parent when it writes the pack.
    pub(crate) fn rows(&self) -> Result<ProjectionDelta, StoreError> {
        self.rows.read()
    }
}

impl PartialEq for StagedSeamSync {
    fn eq(&self, other: &Self) -> bool {
        self.from_revision == other.from_revision
            && self.to_revision == other.to_revision
            && matches!((self.rows(), other.rows()), (Ok(left), Ok(right)) if left == right)
    }
}

/// A run of waiting sync mutations and the rows they project, held only
/// while that one batch is spooled or compared (#53).
struct ProjectedSeamBatch {
    from_revision: i64,
    to_revision: i64,
    rows: ProjectionDelta,
}

/// Where one staging spools its projected batches: an anonymous temporary
/// file, gone once the last staged batch that refers to it is dropped.
struct SeamRowsSpool {
    file: std::sync::Arc<std::fs::File>,
    length: u64,
}

/// One staged batch's rows in its staging's spool.
#[derive(Debug, Clone)]
struct SpooledSeamRows {
    spool: std::sync::Arc<std::fs::File>,
    offset: u64,
    length: usize,
}

impl SeamRowsSpool {
    fn new() -> Result<Self, StoreError> {
        Ok(Self {
            file: std::sync::Arc::new(tempfile::tempfile().map_err(StoreError::CreateImportSpool)?),
            length: 0,
        })
    }

    fn spool(&mut self, rows: &ProjectionDelta) -> Result<SpooledSeamRows, StoreError> {
        use std::io::Write as _;
        let bytes = serde_json::to_vec(rows).map_err(StoreError::SerializeLifecycleRow)?;
        (&*self.file)
            .write_all(&bytes)
            .map_err(StoreError::CreateImportSpool)?;
        let spooled = SpooledSeamRows {
            spool: std::sync::Arc::clone(&self.file),
            offset: self.length,
            length: bytes.len(),
        };
        self.length = u64::try_from(bytes.len())
            .ok()
            .and_then(|written| self.length.checked_add(written))
            .ok_or(StoreError::ImportGenerationConflict)?;
        Ok(spooled)
    }
}

impl SpooledSeamRows {
    fn read(&self) -> Result<ProjectionDelta, StoreError> {
        use std::os::unix::fs::FileExt as _;
        let mut bytes = vec![0; self.length];
        self.spool
            .read_exact_at(&mut bytes, self.offset)
            .map_err(StoreError::InspectImportSpool)?;
        serde_json::from_slice(&bytes).map_err(StoreError::DeserializeLifecycleRow)
    }
}

/// The seam a direct successor stages ahead of its packs: the part of the
/// plan the packs carry, and the sync published with them.
#[derive(Debug, Clone)]
pub(crate) struct StagedImportSeam {
    pub(crate) ahead: ImportSeamAhead,
    pub(crate) sync: Vec<StagedSeamSync>,
}

/// The seam a publication applies (M03-T16, M03-T19): the pack plan digest it
/// must find again, the source charges, their preserved prices, and the staged
/// sync it publishes (`None` when the seam was applied ahead in store tests).
#[derive(Debug, Clone, Copy)]
pub(crate) struct ImportSeamPublication<'a> {
    pub(crate) digest: [u8; 32],
    pub(crate) charges: &'a [crate::hub_pack::ProjectionCharge],
    pub(crate) prices: Option<&'a ImportChargePrices>,
    pub(crate) staged: Option<&'a [StagedSeamSync]>,
}

/// The stored rows a vehicle's physical 1.4 target takes from the Hub's
/// side once the seam is applied (M03-T21): every stored drive and charge
/// (the importer keeps those the plan does not pack from the source) and
/// every Hub-range position and charge sample.
#[derive(Debug, Default, Clone, PartialEq)]
pub(crate) struct ImportSeamStoredRows {
    pub(crate) drives: Vec<ProjectionDrive>,
    pub(crate) charges: Vec<crate::hub_pack::ProjectionCharge>,
    pub(crate) positions: Vec<crate::hub_pack::ProjectionPosition>,
    pub(crate) charge_samples: Vec<crate::hub_pack::ProjectionChargeSample>,
}

#[cfg(test)]
type StoredRowsHook = Box<dyn FnMut(&'static str)>;

#[cfg(test)]
thread_local! {
    static IMPORT_SEAM_STORED_ROWS_HOOK: std::cell::RefCell<Option<StoredRowsHook>> =
        std::cell::RefCell::new(None);
}

/// Test seam: run `hook` on this thread after each table of
/// [`HubStore::import_seam_stored_rows`] is read, with the table's label
/// (`drives`, `charges`, `positions`).
#[cfg(test)]
pub(crate) fn set_import_seam_stored_rows_hook(hook: Option<StoredRowsHook>) {
    IMPORT_SEAM_STORED_ROWS_HOOK.with(|slot| *slot.borrow_mut() = hook);
}

#[cfg(test)]
fn run_stored_rows_hook(after: &'static str) {
    // Taken out while it runs, so the hook may use the store.
    if let Some(mut hook) = IMPORT_SEAM_STORED_ROWS_HOOK.with(|slot| slot.borrow_mut().take()) {
        hook(after);
        IMPORT_SEAM_STORED_ROWS_HOOK.with(|slot| {
            let mut slot = slot.borrow_mut();
            if slot.is_none() {
                *slot = Some(hook);
            }
        });
    }
}

/// The most sync mutations one staged live delta publishes, as one live
/// publication turn claims.
const STAGED_SEAM_SYNC_LIMIT: usize = 10_000;
test_limit!(staged_seam_sync_limit, TEST_STAGED_SEAM_SYNC_LIMIT: usize = STAGED_SEAM_SYNC_LIMIT);
impl HubStore {
    /// Stages the import seam of a direct successor (M03-T19): the seam
    /// [`HubStore::apply_import_seam_ahead_of_packs`] would apply, worked out
    /// from one snapshot without writing (PG-2), with every sync mutation
    /// the vehicle would then have waiting, as the typed rows they publish.
    /// Nothing in the store changes.
    ///
    /// With `decided`, `None` comes back when the store no longer gives the
    /// dry run the routing decision rested on (DEC-103).
    pub(crate) fn stage_import_seam_ahead_of_packs(
        &self,
        _publication_gate: &PublicationGate,
        vehicle_id: Uuid,
        car_id: i64,
        drives: &[ProjectionDrive],
        charges: &[crate::hub_pack::ProjectionCharge],
        decided: Option<&ImportSeamDryRun>,
    ) -> Result<Option<StagedImportSeam>, StoreError> {
        let binding = self.v2_projection_binding(vehicle_id)?;
        let mut staged = None;
        self.import_seam_ahead_of_packs(
            vehicle_id,
            car_id,
            drives,
            charges,
            false,
            |transaction, journal, run| {
                staged = None;
                if decided.is_none_or(|decided| decided == run) {
                    staged = Some(StagedImportSeam {
                        ahead: run.ahead.clone(),
                        sync: staged_seam_sync_with_journal(
                            transaction,
                            vehicle_id,
                            &binding,
                            journal,
                        )?,
                    });
                }
                Ok(false)
            },
        )?;
        Ok(staged)
    }

    /// The rows of [`ImportSeamStoredRows`] for one vehicle, as the store
    /// holds them now, in id order. The four tables are read in one read
    /// transaction (one snapshot), so a writer committing between two reads
    /// (a collector tick adds a charge sample and its charging process
    /// together) never gives a result that mixes two commits.
    pub(crate) fn import_seam_stored_rows(
        &self,
        vehicle_id: Uuid,
    ) -> Result<ImportSeamStoredRows, StoreError> {
        let mut connection = self.open_read_only_connection()?;
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Deferred)
            .map_err(StoreError::Begin)?;
        import_seam_stored_rows_in_transaction(&transaction, vehicle_id, &SeamEffects::default())
    }

    /// Whether the vehicle has any of the seam: coverage, a window, a
    /// Hub-range row or a recorded decision. A publication route that does
    /// not plan the seam is refused for such a vehicle.
    pub(crate) fn import_seam_present(&self, vehicle_id: Uuid) -> Result<bool, StoreError> {
        let connection = self.open_read_only_connection()?;
        import_seam_present_in_connection(&connection, &vehicle_id.to_string())
    }

    /// The import seam's lens for a successor capture of one vehicle
    /// (M03-T19), read before the source is: its coverage, its Hub sessions
    /// and its recorded seam decisions. A vehicle whose coverage cannot be
    /// read yet gets an empty lens; its plan refuses later.
    pub(crate) fn import_seam_capture_lens(
        &self,
        vehicle_id: Uuid,
    ) -> Result<crate::import::source_db::seam::SeamCaptureLens, StoreError> {
        use crate::import::source_db::seam::{HubCoverage, SeamCaptureLens, SeamLinks};
        let connection = self.open()?;
        let vehicle_key = vehicle_id.to_string();
        let Ok(coverage) = HubCoverage::for_store(&connection, &vehicle_key) else {
            return Ok(SeamCaptureLens::default());
        };
        let prior_drives = durable_prior_imported_drive_ids_in_transaction(&connection, &vehicle_key)?;
        let mut hub =
            import_seam_hub_drives_in_connection(&connection, &vehicle_key, &coverage, &prior_drives)?
                .rows;
        let prior_charges = durable_prior_imported_ids_in_connection(
            &connection,
            &vehicle_key,
            SourceDbProjectionStateEntity::Charge,
        )?;
        import_seam_hub_charges_in_connection(
            &connection,
            &vehicle_key,
            &coverage,
            &prior_charges,
            &mut hub,
        )?;
        let links = SeamLinks {
            drives: seam_links_in_connection(&connection, &vehicle_key, "drive")?,
            charges: seam_links_in_connection(&connection, &vehicle_key, "charge")?,
        };
        Ok(SeamCaptureLens::new(&coverage, &hub, &links))
    }

    /// Reserves the next full-snapshot sequence above `floor` as well: the
    /// staged seam's live deltas take the sequences up to `floor` before
    /// they are catalogued.
    pub(crate) fn reserve_full_snapshot_sequence_after(
        &self,
        publication_gate: &PublicationGate,
        vehicle_id: Uuid,
        floor: u64,
    ) -> Result<u64, StoreError> {
        let floor_i64 = i64::try_from(floor).map_err(|_| StoreError::SequenceTooLarge)?;
        let next = floor_i64.checked_add(1).ok_or(StoreError::SequenceExhausted)?;
        self.open()?
            .execute(
                "INSERT INTO vehicle_snapshot_sequences (vehicle_id, next_sequence)
                 VALUES (?1, ?2)
                 ON CONFLICT(vehicle_id) DO UPDATE SET
                    next_sequence = MAX(vehicle_snapshot_sequences.next_sequence, excluded.next_sequence)",
                params![vehicle_id.to_string(), next],
            )
            .map_err(StoreError::Query)?;
        let reserved = self.reserve_next_full_snapshot_sequence(publication_gate, vehicle_id)?;
        if reserved <= floor {
            return Err(StoreError::LineageCatalogConflict);
        }
        Ok(reserved)
    }

    /// The importer's successor publication with its staged seam (M03-T19):
    /// as [`HubStore::finalize_import_generation_delta_successors_with_projection_state_and_seam_plan`],
    /// and in the same transaction the seam is applied, its journal proved to
    /// be `staged`, and the staged live deltas (the first of `deltas`) are
    /// catalogued with the import's, under one head.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn finalize_import_generation_delta_successors_with_staged_seam(
        &self,
        run_id: Uuid,
        source_id: Uuid,
        vehicle_id: Uuid,
        car_id: i64,
        updated_at_ms: i64,
        deltas: &[LineageDelta],
        cursor_key: &CursorKey,
        terminal_cursor: &OpaqueCursor,
        fingerprint: Sha256Digest,
        geofences: &[crate::source_db_projection::SourceDbGeofence],
        projection_state: &SourceDbProjectionState,
        materialised_car: &ProjectionCar,
        materialised_drives: &[ProjectionDrive],
        materialised_charges: &[crate::hub_pack::ProjectionCharge],
        standalone_history: Option<&crate::source_db_stage::SourceDbStage>,
        charge_sample_stage: Option<&crate::source_db_stage::SourceDbStage>,
        pack_plan: &crate::import::source_db::seam::SeamPackPlan,
        sample_stage_planned: bool,
        seam_digest: [u8; 32],
        prices: &ImportChargePrices,
        staged: &[StagedSeamSync],
        history: Option<&PreparedHistorySuccessor<'_>>,
    ) -> Result<(), StoreError> {
        if deltas.len() <= staged.len() {
            return Err(StoreError::LineageCatalogConflict);
        }
        self.finalize_import_generation_delta_successors_with_projection_state_inner(
            run_id,
            source_id,
            vehicle_id,
            car_id,
            updated_at_ms,
            deltas,
            cursor_key,
            terminal_cursor,
            fingerprint,
            geofences,
            projection_state,
            Some(DirectImportMaterialisation {
                car: materialised_car,
                drives: materialised_drives,
                charges: Some(materialised_charges),
                standalone_history,
                charge_sample_stage,
                sample_pack_plan: Some(pack_plan),
                sample_stage_planned,
            }),
            false,
            Some(ImportSeamPublication {
                digest: seam_digest,
                charges: materialised_charges,
                prices: Some(prices),
                staged: Some(staged),
            }),
            history,
        )
    }
}

/// The rows of [`ImportSeamStoredRows`] for one vehicle as `connection`'s
/// transaction reads them, in id order, with `effects` (a seam plan's
/// changes worked out but not written) applied: one snapshot for all four
/// tables, so a writer committing between two reads never gives a result
/// that mixes two commits.
fn import_seam_stored_rows_in_transaction(
    connection: &Connection,
    vehicle_id: Uuid,
    effects: &SeamEffects,
) -> Result<ImportSeamStoredRows, StoreError> {
    use crate::db::hub_ids::{HUB_ID_BASE, HUB_ID_MAX};
    fn rows<T: DeserializeOwned>(
        connection: &Connection,
        sql: &str,
        vehicle: &str,
        changes: &SeamRowChanges,
    ) -> Result<Vec<T>, StoreError> {
        let mut statement = connection.prepare(sql).map_err(StoreError::Query)?;
        let stored = statement
            .query_map(params![vehicle, HUB_ID_BASE, HUB_ID_MAX], |row| {
                Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(StoreError::Query)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(StoreError::Query)?;
        stored
            .into_iter()
            .filter_map(|(id, json)| match changes.get(&id) {
                None => Some(json),
                Some(changed) => changed.as_ref().map(|(_, json)| json.clone()),
            })
            .map(|json| serde_json::from_str(&json).map_err(StoreError::DeserializeLifecycleRow))
            .collect()
    }
    let vehicle = vehicle_id.to_string();
    let drives = rows(
        connection,
        "SELECT drive_id, drive_json FROM materialised_drives
          WHERE vehicle_id = ?1 AND ?2 <= ?3 ORDER BY drive_id",
        &vehicle,
        &effects.drives,
    )?;
    #[cfg(test)]
    run_stored_rows_hook("drives");
    let charges = rows(
        connection,
        "SELECT charge_id, charge_json FROM materialised_charges
          WHERE vehicle_id = ?1 AND ?2 <= ?3 ORDER BY charge_id",
        &vehicle,
        &effects.charges,
    )?;
    #[cfg(test)]
    run_stored_rows_hook("charges");
    let positions = rows(
        connection,
        "SELECT position_id, position_json FROM materialised_positions
          WHERE vehicle_id = ?1 AND position_id BETWEEN ?2 AND ?3 ORDER BY position_id",
        &vehicle,
        &effects.positions,
    )?;
    #[cfg(test)]
    run_stored_rows_hook("positions");
    let charge_samples = rows(
        connection,
        "SELECT sample_id, sample_json FROM materialised_charge_samples
          WHERE vehicle_id = ?1 AND sample_id BETWEEN ?2 AND ?3 ORDER BY sample_id",
        &vehicle,
        &effects.charge_samples,
    )?;
    Ok(ImportSeamStoredRows {
        drives,
        charges,
        positions,
        charge_samples,
    })
}

/// Every waiting sync mutation of the vehicle, in revision order, as the
/// staged live deltas that publish them (rows read through `connection`).
/// The journal is read one batch at a time and each projected batch is
/// spooled before the next is read (#53): only the batch being projected is
/// held in memory, as journal entries and as rows.
fn staged_seam_sync_in_transaction(
    connection: &Connection,
    vehicle_id: Uuid,
    binding: &ProjectionBinding,
) -> Result<Vec<StagedSeamSync>, StoreError> {
    staged_seam_sync_with_journal(connection, vehicle_id, binding, &[])
}

/// As [`staged_seam_sync_in_transaction`], with `journal` (mutations a seam
/// plan would journal, in revision order after every waiting one) waiting
/// too.
fn staged_seam_sync_with_journal(
    connection: &Connection,
    vehicle_id: Uuid,
    binding: &ProjectionBinding,
    journal: &[SyncMutation],
) -> Result<Vec<StagedSeamSync>, StoreError> {
    let mut spool: Option<SeamRowsSpool> = None;
    let mut staged = Vec::new();
    for_each_staged_seam_sync_batch_with(connection, vehicle_id, binding, journal, |batch| {
        #[cfg(test)]
        record_staged_seam_resident_rows(projection_delta_rows(&batch.rows));
        if spool.is_none() {
            spool = Some(SeamRowsSpool::new()?);
        }
        let Some(spool) = spool.as_mut() else {
            return Err(StoreError::ImportGenerationConflict);
        };
        staged.push(StagedSeamSync {
            from_revision: batch.from_revision,
            to_revision: batch.to_revision,
            rows: spool.spool(&batch.rows)?,
        });
        Ok(())
    })?;
    Ok(staged)
}

/// The number of staged batches the vehicle's waiting journal makes, read
/// without loading it.
fn staged_seam_sync_batch_count(
    connection: &Connection,
    vehicle_id: Uuid,
) -> Result<usize, StoreError> {
    let waiting: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM sync_mutations WHERE vehicle_id = ?1 AND published = 0",
            params![vehicle_id.to_string()],
            |row| row.get(0),
        )
        .map_err(StoreError::Query)?;
    let waiting = usize::try_from(waiting).map_err(|_| StoreError::InvalidStoredSequence)?;
    Ok(waiting.div_ceil(staged_seam_sync_limit()))
}

/// Streams the vehicle's waiting sync mutations in revision order, projecting
/// each run of at most [`STAGED_SEAM_SYNC_LIMIT`] as one staged live delta
/// and handing it to `each` before the next run is read (#53).
fn for_each_staged_seam_sync_batch(
    connection: &Connection,
    vehicle_id: Uuid,
    binding: &ProjectionBinding,
    each: impl FnMut(ProjectedSeamBatch) -> Result<(), StoreError>,
) -> Result<(), StoreError> {
    for_each_staged_seam_sync_batch_with(connection, vehicle_id, binding, &[], each)
}

/// As [`for_each_staged_seam_sync_batch`], with `journal` following the
/// stored waiting mutations in the same runs.
fn for_each_staged_seam_sync_batch_with(
    connection: &Connection,
    vehicle_id: Uuid,
    binding: &ProjectionBinding,
    journal: &[SyncMutation],
    mut each: impl FnMut(ProjectedSeamBatch) -> Result<(), StoreError>,
) -> Result<(), StoreError> {
    let mut statement = connection
        .prepare(
            "SELECT revision, entity, entity_id, car_id, operation, payload_json
               FROM sync_mutations WHERE vehicle_id = ?1 AND published = 0
              ORDER BY revision",
        )
        .map_err(StoreError::Query)?;
    let mut rows = statement
        .query(params![vehicle_id.to_string()])
        .map_err(StoreError::Query)?;
    let mut batch = Vec::new();
    while let Some(row) = rows.next().map_err(StoreError::Query)? {
        batch.push(SyncMutation {
            vehicle_id,
            revision: row.get(0).map_err(StoreError::Query)?,
            entity: row.get(1).map_err(StoreError::Query)?,
            entity_id: row.get(2).map_err(StoreError::Query)?,
            car_id: row.get(3).map_err(StoreError::Query)?,
            operation: row.get(4).map_err(StoreError::Query)?,
            payload_json: row.get(5).map_err(StoreError::Query)?,
        });
        if batch.len() == staged_seam_sync_limit() {
            each(project_staged_seam_sync_batch(&batch, binding)?)?;
            batch.clear();
        }
    }
    for mutation in journal {
        batch.push(mutation.clone());
        if batch.len() == staged_seam_sync_limit() {
            each(project_staged_seam_sync_batch(&batch, binding)?)?;
            batch.clear();
        }
    }
    if !batch.is_empty() {
        each(project_staged_seam_sync_batch(&batch, binding)?)?;
    }
    Ok(())
}

#[cfg(test)]
thread_local! {
    /// Test only (#53): the most journal entries one staged-seam read held
    /// at once on this thread.
    static STAGED_SEAM_SYNC_PEAK_ENTRIES: std::cell::Cell<usize> =
        const { std::cell::Cell::new(0) };
}

/// The most journal entries a staged-seam read has held at once on this
/// thread since the last call, which resets it.
#[cfg(test)]
pub(crate) fn take_staged_seam_sync_peak_entries() -> usize {
    STAGED_SEAM_SYNC_PEAK_ENTRIES.with(|peak| peak.replace(0))
}

#[cfg(test)]
thread_local! {
    /// Test only (#53): the most projected rows staging has held in memory
    /// at once on this thread (the batch being projected and every staged
    /// batch kept so far).
    static STAGED_SEAM_SYNC_PEAK_RESIDENT_ROWS: std::cell::Cell<usize> =
        const { std::cell::Cell::new(0) };
}

#[cfg(test)]
fn record_staged_seam_resident_rows(rows: usize) {
    STAGED_SEAM_SYNC_PEAK_RESIDENT_ROWS.with(|peak| peak.set(peak.get().max(rows)));
}

/// The most projected rows staging has held in memory at once on this
/// thread since the last call, which resets it.
#[cfg(test)]
pub(crate) fn take_staged_seam_sync_peak_resident_rows() -> usize {
    STAGED_SEAM_SYNC_PEAK_RESIDENT_ROWS.with(|peak| peak.replace(0))
}

#[cfg(test)]
fn projection_delta_rows(delta: &ProjectionDelta) -> usize {
    delta.cars.len()
        + delta.car_settings.len()
        + delta.drives.len()
        + delta.positions.len()
        + delta.charges.len()
        + delta.charge_samples.len()
        + delta.states.len()
        + delta.updates.len()
        + delta.tombstones.len()
}

fn project_staged_seam_sync_batch(
    chunk: &[SyncMutation],
    binding: &ProjectionBinding,
) -> Result<ProjectedSeamBatch, StoreError> {
    #[cfg(test)]
    STAGED_SEAM_SYNC_PEAK_ENTRIES.with(|peak| peak.set(peak.get().max(chunk.len())));
    if chunk
        .windows(2)
        .any(|pair| pair[1].revision != pair[0].revision + 1)
    {
        return Err(StoreError::ImportGenerationConflict);
    }
    let (Some(first), Some(last)) = (chunk.first(), chunk.last()) else {
        return Err(StoreError::ImportGenerationConflict);
    };
    Ok(ProjectedSeamBatch {
        from_revision: first.revision,
        to_revision: last.revision,
        rows: HubStore::project_sync_mutations(
            chunk,
            binding.clone(),
            SequenceRange {
                from_exclusive: 0,
                to_inclusive: 0,
            },
            Sha256Digest::from_bytes([0; 32]),
        )?,
    })
}

/// Publication's half of the seam before its deltas are catalogued
/// (M03-T19): applies the seam's Hub side, then proves the journal holds
/// exactly the staged sync, run for run and row for row, each run carried by
/// the delta at its index with one sequence per mutation. Any difference
/// refuses ([`StoreError::ImportGenerationConflict`]): the store changed
/// after the seam was staged.
fn apply_staged_import_seam_in_transaction(
    transaction: &Transaction<'_>,
    vehicle_id: Uuid,
    drives: &[ProjectionDrive],
    seam: ImportSeamPublication<'_>,
    deltas: &[LineageDelta],
    binding: &ProjectionBinding,
) -> Result<(), StoreError> {
    let Some(staged) = seam.staged else {
        return Ok(());
    };
    let vehicle_key = vehicle_id.to_string();
    let prior = durable_prior_imported_drive_ids_in_transaction(transaction, &vehicle_key)?;
    let (_, plan) =
        import_seam_plan_in_transaction(transaction, vehicle_id, drives, seam.charges, &prior)?;
    if plan.changes_the_store() {
        apply_import_seam_hub_side_in_transaction(transaction, vehicle_id, &plan)?;
        apply_import_seam_to_charges_in_transaction(
            transaction,
            vehicle_id,
            &plan,
            seam.charges,
            false,
        )?;
    }
    if staged_seam_sync_batch_count(transaction, vehicle_id)? != staged.len()
        || deltas.len() < staged.len()
    {
        return Err(StoreError::ImportGenerationConflict);
    }
    // The journal is compared one batch at a time against the staged batch
    // at its index (#53): only that batch's range and rows are held.
    let mut index = 0_usize;
    for_each_staged_seam_sync_batch(transaction, vehicle_id, binding, |found| {
        let (Some(expected), Some(delta)) = (staged.get(index), deltas.get(index)) else {
            return Err(StoreError::ImportGenerationConflict);
        };
        index += 1;
        let expected_rows = expected.rows()?;
        let mut rows = found.rows;
        rows.binding = expected_rows.binding.clone();
        rows.sequence = expected_rows.sequence;
        rows.parent_digest = expected_rows.parent_digest;
        if found.from_revision != expected.from_revision
            || found.to_revision != expected.to_revision
            || rows != expected_rows
        {
            return Err(StoreError::ImportGenerationConflict);
        }
        if delta.to_sequence.checked_sub(delta.from_sequence) != Some(expected.mutation_count()) {
            return Err(StoreError::LineageCatalogConflict);
        }
        Ok(())
    })?;
    if index != staged.len() {
        return Err(StoreError::ImportGenerationConflict);
    }
    Ok(())
}

/// Publication's half of the seam once its deltas are catalogued
/// (M03-T19): the staged sync is published under the staged live deltas.
fn publish_staged_import_seam_in_transaction(
    transaction: &Transaction<'_>,
    vehicle_id: Uuid,
    seam: Option<ImportSeamPublication<'_>>,
    deltas: &[LineageDelta],
) -> Result<(), StoreError> {
    let Some(staged) = seam.and_then(|seam| seam.staged) else {
        return Ok(());
    };
    for (expected, delta) in staged.iter().zip(deltas) {
        transaction
            .execute(
                "UPDATE sync_mutations SET published = 1, claimed_until_ms = 0
                  WHERE vehicle_id = ?1 AND revision BETWEEN ?2 AND ?3",
                params![
                    vehicle_id.to_string(),
                    expected.from_revision,
                    expected.to_revision
                ],
            )
            .map_err(StoreError::LineageCatalog)?;
        insert_live_delta_span_in_transaction(
            transaction,
            &SyncMutationClaim {
                vehicle_id,
                from_revision: expected.from_revision,
                to_revision: expected.to_revision,
                mutations: Vec::new(),
            },
            delta,
        )?;
    }
    Ok(())
}

/// Publication plans the seam again (M03-T16) and refuses unless the pack
/// plan is the one the packs were written from; returns the plan for the
/// charges' publication.
fn replan_import_seam_in_transaction<'a>(
    transaction: &Transaction<'_>,
    vehicle_id: Uuid,
    car_id: i64,
    drives: &[ProjectionDrive],
    seam: Option<ImportSeamPublication<'a>>,
) -> Result<
    Option<(
        crate::import::source_db::seam::SeamPlan,
        &'a [crate::hub_pack::ProjectionCharge],
    )>,
    StoreError,
> {
    let Some(seam) = seam else {
        return Ok(None);
    };
    validate_import_seam_charges(seam.charges, car_id)?;
    let prior = durable_prior_imported_drive_ids_in_transaction(transaction, &vehicle_id.to_string())?;
    let (coverage, plan) =
        import_seam_plan_in_transaction(transaction, vehicle_id, drives, seam.charges, &prior)?;
    let planned = crate::import::source_db::seam::SeamPackPlan::for_plan(&coverage, &plan);
    if planned.digest() != seam.digest {
        return Err(StoreError::ImportGenerationConflict);
    }
    // Pricing a charge at its current total can change the owner marker
    // without adding a journal entry. Prove the pack prices under the write lock.
    if let Some(prices) = seam.prices
        && &import_charge_prices_in(transaction, vehicle_id, seam.charges, &planned)? != prices
    {
        return Err(StoreError::ImportGenerationConflict);
    }
    Ok(Some((plan, seam.charges)))
}
