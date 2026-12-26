// SPDX-License-Identifier: AGPL-3.0-only

/// How long the refresh may spend reading and comparing the checkpoint, and
/// re-projecting a bounded change into the read model.
const HISTORY_REFRESH_CHECKPOINT_DEADLINE: std::time::Duration = std::time::Duration::from_secs(15 * 60);

/// How much of the source a refresh digests to find what changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HistoryRefreshScope {
    /// The whole checkpoint: every position and charge sample range. It finds
    /// any edit, anywhere, and is what the integrity sweep runs.
    Full,
    /// The tail probe saw an append (or a small-table change) and no edit of
    /// a position or charge sample. Digest the tail and check a bounded
    /// number of earlier drive ends for late additions. Anything it cannot
    /// apply incrementally goes to the full path.
    Tail,
    /// The probe saw an edit or deletion of a position or charge sample, which
    /// a v4.5 recorder's elevation back-fill makes of most drives: the last few
    /// ranges of both are digested again. An edit nothing there explains is an
    /// older row; the refresh says so in its [`HistoryRefreshNotes`] and the
    /// caller runs the full comparison.
    Recent,
}

/// How many of the last position and charge ranges (256 IDs each) a scope
/// digests again: just the last one for an append, a few more for an edit.
const TAIL_WINDOW_RANGES: i32 = 1;
const RECENT_WINDOW_RANGES: i32 = 64;

impl HistoryRefreshScope {
    fn window_ranges(self) -> i32 {
        match self {
            Self::Full | Self::Tail => TAIL_WINDOW_RANGES,
            Self::Recent => RECENT_WINDOW_RANGES,
        }
    }
}

/// What a refresh noticed besides its result.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HistoryRefreshNotes {
    /// The checkpoint comparison found no comparable basis (none stored, or
    /// another basis or projector revision).
    pub basis_changed: bool,
    /// A `Recent` refresh found no changed position or charge range: whatever
    /// the recorder's edit counters counted was older than its window (or was
    /// already absorbed).
    pub unexplained_edit: bool,
}

/// [`refresh_selected_history_scoped`] with the full checkpoint.
#[allow(clippy::too_many_arguments)]
pub async fn refresh_selected_history(
    store: &HubStore,
    source: &ReadOnlySource,
    password: &SourceDbPassword,
    cursor_key: &CursorKey,
    request: &SourceDbImportRequest,
    vehicle_id: Uuid,
    limits: SourceDbReadLimits,
    stop: tokio_util::sync::CancellationToken,
) -> Result<SourceDbImportReport, SourceDbImportError> {
    refresh_selected_history_scoped(
        store, source, password, cursor_key, request, vehicle_id, limits, HistoryRefreshScope::Full,
        &mut HistoryRefreshNotes::default(), stop,
    )
    .await
}

/// What an incremental view refresh did (H6 P2): rows read from the source
/// by kind, the sessions it re-projected and the read-model rows it wrote.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct HistoryViewRefreshStats {
    pub(crate) checkpoint_rows: usize,
    pub(crate) reads: crate::source_db_direct::DirectViewReads,
    pub(crate) affected_drives: usize,
    pub(crate) affected_charging_processes: usize,
    pub(crate) writes: crate::db::HistoryViewWrites,
}

/// The refresh fast path. A fresh checkpoint of the source (position ranges,
/// charge ranges, the smaller tables, sessions, schema and projector
/// revision) is compared with the basis of the published view: the committed
/// one, or the one the incremental view path last brought the view to.
/// Equal: the published history is current; nothing is captured, projected
/// or published. A bounded change: only the affected sessions are read and
/// re-projected into the read model, from the same exported snapshot.
/// `None` sends the refresh down the full path, which also resumes a pending
/// publication and names any refusal.
async fn refresh_if_source_unchanged(
    store: &HubStore,
    source: &ReadOnlySource,
    password: &SourceDbPassword,
    request: &SourceDbImportRequest,
    vehicle_id: Uuid,
    limits: SourceDbReadLimits,
    scope: HistoryRefreshScope,
    notes: &mut HistoryRefreshNotes,
    route_append: &mut Option<crate::source_db_reader::VerifiedRouteAppend>,
) -> Result<Option<SourceDbImportReport>, SourceDbImportError> {
    // Prefer publishing every layer, including the App's packs, whenever
    // the bounded full path can handle the history.
    Ok(refresh_from_checkpoint(
        store, source, password, request, vehicle_id, limits, limits.maximum_rows, scope, notes, route_append,
    )
        .await?
        .map(|(report, _)| report))
}

/// Ordinary short histories publish the App's packs on the full path.
/// Only at an import seam can a short history need the view because
/// the archive trails too far behind the current checkpoint.
pub(crate) fn use_history_view(
    store: &HubStore,
    binding: &ProjectionBinding,
    current: &crate::source_db_reader::SourceDbPositionCheckpoint,
    full_path_rows: usize,
) -> Result<bool, StoreError> {
    if current.history_rows() > full_path_rows {
        return Ok(true);
    }
    Ok(store.import_seam_present(binding.vehicle_id)?
        && store.history_position_checkpoint(binding)?.is_none_or(|committed| {
            current.reusable_change_count(&committed).is_none()
        }))
}

/// `basis_changed` is set when `None` means that no comparable basis exists
/// (none stored, or another basis or projector revision), as opposed to a
/// change the bounded refresh could not take.
#[allow(clippy::too_many_arguments)]
async fn refresh_from_checkpoint(
    store: &HubStore,
    source: &ReadOnlySource,
    password: &SourceDbPassword,
    request: &SourceDbImportRequest,
    vehicle_id: Uuid,
    limits: SourceDbReadLimits,
    full_path_rows: usize,
    scope: HistoryRefreshScope,
    notes: &mut HistoryRefreshNotes,
    route_append: &mut Option<crate::source_db_reader::VerifiedRouteAppend>,
) -> Result<Option<(SourceDbImportReport, Option<HistoryViewRefreshStats>)>, SourceDbImportError> {
    let selected_car_id = selected_car_id(request)?;
    let Some((binding, stored)) = store.history_refresh_basis(vehicle_id)? else {
        tracing::info!("history refresh has no committed checkpoint to compare; reading the whole history");
        notes.basis_changed = true;
        return Ok(None);
    };
    if !stored.has_refresh_basis()
        || binding.selected_car_id != selected_car_id
        || binding.installation_id != store.installation_id()?
    {
        tracing::info!("history refresh has no comparable refresh basis; reading the whole history");
        notes.basis_changed = true;
        return Ok(None);
    }
    let started = std::time::Instant::now();
    let car = read_selected_car(source, password, selected_car_id, limits).await?;
    let descriptor = SourceDescriptor::new(IMPORT_SOURCE_KIND, request.source_key.clone());
    if store.history_vehicle_for_source(&descriptor, &stable_vehicle_key_for_car(&car)?)? != Some(vehicle_id) {
        return Err(SourceDbDirectError::HistoryCheckpointRequired(HistoryRefreshLimit::DifferentHistory).into());
    }
    let (lease, selected_car_id_i16, schema) =
        crate::source_db_reader::open_exported_snapshot_lease(source, password, selected_car_id, limits).await?;
    let checkpoint = match scope {
        HistoryRefreshScope::Full => {
            crate::source_db_reader::read_source_db_position_checkpoint(
                &lease, source, password, selected_car_id_i16, limits, &schema.fingerprint,
            )
            .await
        }
        HistoryRefreshScope::Tail | HistoryRefreshScope::Recent => {
            crate::source_db_reader::read_source_db_tail_checkpoint(
                &lease, source, password, selected_car_id_i16, limits, &schema.fingerprint, &stored,
                scope.window_ranges(),
            )
            .await
        }
    };
    let current = match checkpoint {
        Ok(current) => current,
        Err(error) => {
            let _ = lease.finish().await;
            tracing::warn!(%error, "history refresh could not read the source checkpoint; reading the whole history");
            return Ok(None);
        }
    };
    let changes = current.refresh_changes(&stored);
    if scope == HistoryRefreshScope::Recent
        && changes.as_ref().is_some_and(|changes| changes.position_ranges == 0 && changes.charge_ranges == 0)
    {
        notes.unexplained_edit = true;
    }
    // A bounded change is read from the very snapshot the checkpoint saw, so
    // the new basis describes exactly what the view now shows.
    let subset = match &changes {
        Some(changes) if !changes.is_empty() => {
            tracing::info!(
                changed_position_ranges = changes.position_ranges,
                changed_charge_ranges = changes.charge_ranges,
                changed_tables = changes.tables.len(),
                affected_drives = changes.drives.len(),
                affected_charging_processes = changes.charging_processes.len(),
                changed_addresses = changes.addresses.len(),
                checkpoint_rows = current.basis_rows(),
                duration_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
                "history refresh found source changes"
            );
            if use_history_view(store, &binding, &current, full_path_rows)? {
                read_history_view_change(
                    store, source, password, &lease, selected_car_id, selected_car_id_i16, limits, vehicle_id, changes,
                )
                .await
            } else {
                // A neighbouring drive can share the range of an append.
                // Prove the prefix before closing this checkpoint's snapshot.
                *route_append = current
                    .verify_route_append(&stored, changes, lease.client(), selected_car_id_i16, limits)
                    .await
                    .unwrap_or_else(|error| {
                        tracing::warn!(%error, "could not verify the appended positions; invalidating the whole range");
                        None
                    });
                None
            }
        }
        _ => None,
    };
    if let Err(error) = lease.finish().await {
        tracing::warn!(%error, "history refresh could not close the source snapshot; reading the whole history");
        return Ok(None);
    }
    let duration_ms = || u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    let (snapshot_id, head_sequence, _) = store
        .v2_head(vehicle_id)?
        .ok_or(StoreError::LineageCatalogConflict)?;
    let report = |projection, projected_rows, skipped| -> Result<SourceDbImportReport, SourceDbImportError> {
        Ok(SourceDbImportReport {
            source_id: binding.account_id,
            vehicle_id,
            snapshot_id,
            sequence: u64::try_from(head_sequence).map_err(|_| StoreError::InvalidStoredSequence)?,
            projection,
            projected_rows,
            skipped,
            cutover_unsettled: false,
            seam_skipped: SourceDbSeamSkipped::default(),
        })
    };
    match changes {
        Some(changes) if changes.is_empty() => {
            tracing::info!(
                checkpoint_rows = current.basis_rows(),
                projected_rows = 0,
                duration_ms = duration_ms(),
                "history refresh found the source unchanged; the published history is current"
            );
            record_table_digests(store, vehicle_id, &stored, &current).await;
            Ok(Some((report(ProjectionReport::default(), 0, true)?, None)))
        }
        Some(changes) => {
            let Some(subset) = subset else {
                // The full path that follows publishes the sessions, not
                // their routes: drop the routes of the drives this change
                // names, so none is served stale before the backfill reads it
                // again. (A failure here only leaves the route as it was.)
                let invalidated = route_append.as_ref()
                    .and_then(|proof| current.changed_routes(&stored, Some(proof)))
                    .unwrap_or(changes.drives);
                if !invalidated.is_empty() {
                    match store.acquire_publication_gate().await {
                        Ok(gate) => discard_changed_routes(store, &gate, vehicle_id, &invalidated),
                        Err(error) => tracing::warn!(%error, "history refresh could not drop changed drive routes"),
                    }
                }
                return Ok(None);
            };
            let gate = store.acquire_publication_gate().await?;
            let committed = commit_history_view_change(
                store,
                &gate,
                &changes.drives,
                crate::db::HistoryViewCommit {
                    vehicle_id,
                    compared: &stored,
                    current: &current,
                    car: &subset.car,
                    drive_ids: &subset.drive_ids,
                    drives: &subset.drives,
                    charge_ids: &subset.charge_ids,
                    charges: &subset.charges,
                    charge_samples: &subset.charge_samples,
                    open_charges: &subset.open_charges,
                    open_charge_samples: &subset.open_charge_samples,
                    routes: &subset.routes,
                    unrouted: &subset.unrouted,
                    positions_changed: &subset.positions_changed,
                    positions_rewritten: subset.positions_rewritten,
                },
            )?;
            let writes = match committed {
                Ok(writes) => writes,
                Err(refused) => {
                    tracing::info!(?refused, "history refresh could not apply the change incrementally; reading the whole history");
                    return Ok(None);
                }
            };
            let stats = HistoryViewRefreshStats {
                checkpoint_rows: current.basis_rows(),
                reads: subset.reads,
                affected_drives: subset.drive_ids.len(),
                affected_charging_processes: subset.charge_ids.len(),
                writes,
            };
            tracing::info!(
                checkpoint_rows = stats.checkpoint_rows,
                session_rows = stats.reads.session_rows,
                related_positions = stats.reads.related_positions,
                route_positions = stats.reads.route_positions,
                charge_samples = stats.reads.charge_samples,
                affected_drives = stats.affected_drives,
                affected_charging_processes = stats.affected_charging_processes,
                changed_tables = ?changes.tables,
                projected_rows = writes.rows(),
                duration_ms = duration_ms(),
                "history refresh re-projected the changed sessions into the read model; the published history is current"
            );
            let projection = ProjectionReport {
                completed_drives: u64::try_from(subset.drives.len()).unwrap_or(u64::MAX),
                projected_charges: u64::try_from(subset.charges.len()).unwrap_or(u64::MAX),
                projected_charge_samples: u64::try_from(subset.charge_samples.len()).unwrap_or(u64::MAX),
                ..ProjectionReport::default()
            };
            Ok(Some((report(projection, writes.rows(), false)?, Some(stats))))
        }
        None => {
            tracing::info!(duration_ms = duration_ms(), "history refresh basis revision differs; reading the whole history");
            notes.basis_changed = true;
            Ok(None)
        }
    }
}

/// An unchanged source whose stored basis lacks the value digests (an
/// earlier build stored it) or holds legacy ones the rows no longer have (a
/// restore gave the enums new OIDs) gets them recorded once, so the next
/// restore of the same rows is no change either and a downgrade still reads
/// `tables` as current. One small store write; nothing is rebuilt or
/// published, and a failure leaves the basis as it was.
async fn record_table_digests(
    store: &HubStore,
    vehicle_id: Uuid,
    stored: &crate::source_db_reader::SourceDbPositionCheckpoint,
    current: &crate::source_db_reader::SourceDbPositionCheckpoint,
) {
    let Some(refreshed) = stored.with_table_digests_of(current) else {
        return;
    };
    let recorded = match store.acquire_publication_gate().await {
        Ok(gate) => store.record_history_refresh_table_digests(&gate, vehicle_id, stored, &refreshed),
        Err(error) => Err(error),
    };
    match recorded {
        Ok(true) => tracing::info!("history refresh recorded the source's table digests by value"),
        Ok(false) => tracing::info!("history refresh basis moved; its table digests are recorded by the next refresh"),
        Err(error) => tracing::warn!(%error, "history refresh could not record the source's table digests"),
    }
}

fn discard_changed_routes(store: &HubStore, gate: &PublicationGate, vehicle_id: Uuid, drives: &[i64]) {
    if let Err(error) = store.discard_drive_routes(gate, vehicle_id, drives) {
        tracing::warn!(%error, "history refresh could not drop changed drive routes");
    }
}

/// A seam refusal sends the change to the same full path as a refused
/// subset read. Drop only the checkpoint's changed routes under the gate
/// we already hold. A moved basis belongs to a newer publication.
pub(crate) fn commit_history_view_change(
    store: &HubStore,
    gate: &PublicationGate,
    changed_drives: &[i64],
    commit: crate::db::HistoryViewCommit<'_>,
) -> Result<Result<crate::db::HistoryViewWrites, crate::db::HistoryViewRefused>, StoreError> {
    let vehicle_id = commit.vehicle_id;
    let result = store.commit_history_view_refresh(gate, commit)?;
    if matches!(result, Err(crate::db::HistoryViewRefused::Refused("import_seam"))) && !changed_drives.is_empty() {
        discard_changed_routes(store, gate, vehicle_id, changed_drives);
    }
    Ok(result)
}

/// Read and re-project the sessions a bounded change affects, on the
/// checkpoint's exported snapshot. `None` takes the full path: the change is
/// out of bounds, touches what the read model cannot take incrementally (a
/// geofence, which every session and the published geofences show), the
/// vehicle has a repair layer, or the source read failed. Ownership at a
/// hand-back is checked on the expanded subset inside the view commit.
#[allow(clippy::too_many_arguments)]
async fn read_history_view_change(
    store: &HubStore,
    source: &ReadOnlySource,
    password: &SourceDbPassword,
    lease: &crate::source_db_reader::ExportedSnapshotLease,
    selected_car_id: i64,
    selected_car_id_i16: i16,
    limits: SourceDbReadLimits,
    vehicle_id: Uuid,
    changes: &crate::source_db_reader::SourceDbRefreshChanges,
) -> Option<crate::source_db_direct::DirectViewSubset> {
    if !changes.within_incremental_bounds() {
        tracing::info!("history refresh change exceeds the incremental bounds; reading the whole history");
        return None;
    }
    if changes.tables.iter().any(|table| table == crate::source_db_schema::SourceTable::Geofences.name()) {
        tracing::info!("history refresh found changed geofences; reading the whole history");
        return None;
    }
    match store.history_view_refresh_refusal(vehicle_id) {
        Ok(None) => (),
        Ok(Some(reason)) => {
            tracing::info!(reason, "history refresh cannot change this read model incrementally; reading the whole history");
            return None;
        }
        Err(error) => {
            tracing::warn!(%error, "history refresh could not check the read model; reading the whole history");
            return None;
        }
    }
    let read = async {
        let lane = crate::source_db_reader::open_snapshot_capture_lane(source, password, lease.snapshot_id(), limits)
            .await?;
        let subset = crate::source_db_direct::read_direct_view_subset(
            lane.client(), selected_car_id, selected_car_id_i16, limits, changes,
        )
        .await;
        let finished = lane.finish().await;
        let subset = subset?;
        finished?;
        Ok::<_, SourceDbDirectError>(subset)
    };
    match read.await {
        Ok(Some(subset)) => Some(subset),
        Ok(None) => {
            tracing::info!("history refresh change affects too many sessions; reading the whole history");
            None
        }
        Err(error) => {
            tracing::warn!(%error, "history refresh could not read the changed sessions; reading the whole history");
            None
        }
    }
}
