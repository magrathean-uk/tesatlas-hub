// SPDX-License-Identifier: AGPL-3.0-only

/// How long the refresh may spend reading and comparing the checkpoint, and
/// re-projecting a bounded change into the read model.
const HISTORY_REFRESH_CHECKPOINT_DEADLINE: std::time::Duration = std::time::Duration::from_secs(15 * 60);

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
    basis_changed: &mut bool,
) -> Result<Option<SourceDbImportReport>, SourceDbImportError> {
    // A history the bounded full path can still read publishes every layer,
    // the App's packs included; only a larger one takes the incremental view.
    Ok(refresh_from_checkpoint(
        store, source, password, request, vehicle_id, limits, limits.maximum_rows, basis_changed,
    )
        .await?
        .map(|(report, _)| report))
}

/// `full_path_rows`: a changed history of at most this many source rows is
/// left to the full path, which also publishes the App's layers.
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
    basis_changed: &mut bool,
) -> Result<Option<(SourceDbImportReport, Option<HistoryViewRefreshStats>)>, SourceDbImportError> {
    let selected_car_id = selected_car_id(request)?;
    let Some((binding, stored)) = store.history_refresh_basis(vehicle_id)? else {
        tracing::info!("history refresh has no committed checkpoint to compare; reading the whole history");
        *basis_changed = true;
        return Ok(None);
    };
    if !stored.has_refresh_basis()
        || binding.selected_car_id != selected_car_id
        || binding.installation_id != store.installation_id()?
    {
        tracing::info!("history refresh has no comparable refresh basis; reading the whole history");
        *basis_changed = true;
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
    let current = match crate::source_db_reader::read_source_db_position_checkpoint(
        &lease, source, password, selected_car_id_i16, limits, &schema.fingerprint,
    )
    .await
    {
        Ok(current) => current,
        Err(error) => {
            let _ = lease.finish().await;
            tracing::warn!(%error, "history refresh could not read the source checkpoint; reading the whole history");
            return Ok(None);
        }
    };
    let changes = current.refresh_changes(&stored);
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
            if current.history_rows() <= full_path_rows {
                None
            } else {
                read_history_view_change(
                    store, source, password, &lease, selected_car_id, selected_car_id_i16, limits, vehicle_id, changes,
                )
                .await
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
            Ok(Some((report(ProjectionReport::default(), 0, true)?, None)))
        }
        Some(changes) => {
            let Some(subset) = subset else {
                return Ok(None);
            };
            let gate = store.acquire_publication_gate().await?;
            let committed = store.commit_history_view_refresh(
                &gate,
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
            *basis_changed = true;
            Ok(None)
        }
    }
}

/// Read and re-project the sessions a bounded change affects, on the
/// checkpoint's exported snapshot. `None` takes the full path: the change is
/// out of bounds, touches what the read model cannot take incrementally (a
/// geofence, which every session and the published geofences show), the
/// vehicle's read model holds Hub rows, or the source read failed.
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
