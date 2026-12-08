// SPDX-License-Identifier: AGPL-3.0-only

/// How long the refresh may spend reading and comparing the checkpoint.
const HISTORY_REFRESH_CHECKPOINT_DEADLINE: std::time::Duration = std::time::Duration::from_secs(15 * 60);

/// The refresh fast path. When a fresh checkpoint of the source (position
/// ranges, charge ranges, the smaller tables, schema and projector revision)
/// equals the one committed with the published import revision, the published
/// history is already the projection of this source: nothing is captured,
/// projected or published, and the refresh reads only checkpoint rows.
/// `None` sends the refresh down the full path, which also resumes a pending
/// publication and names any refusal.
async fn refresh_if_source_unchanged(
    store: &HubStore,
    source: &ReadOnlySource,
    password: &SourceDbPassword,
    request: &SourceDbImportRequest,
    vehicle_id: Uuid,
    limits: SourceDbReadLimits,
) -> Result<Option<SourceDbImportReport>, SourceDbImportError> {
    let selected_car_id = selected_car_id(request)?;
    let Some((binding, stored)) = store.history_refresh_checkpoint(vehicle_id)? else {
        tracing::info!("history refresh has no committed checkpoint to compare; reading the whole history");
        return Ok(None);
    };
    if !stored.has_refresh_basis()
        || binding.selected_car_id != selected_car_id
        || binding.installation_id != store.installation_id()?
    {
        tracing::info!("history refresh has no comparable refresh basis; reading the whole history");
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
    let read = crate::source_db_reader::read_source_db_position_checkpoint(
        &lease, source, password, selected_car_id_i16, limits, &schema.fingerprint,
    )
    .await;
    let finished = lease.finish().await;
    let current = match (read, finished) {
        (Ok(current), Ok(())) => current,
        (Err(error), _) | (_, Err(error)) => {
            tracing::warn!(%error, "history refresh could not read the source checkpoint; reading the whole history");
            return Ok(None);
        }
    };
    let duration_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    match current.refresh_changes(&stored) {
        Some(changes) if changes.is_empty() => {
            let (snapshot_id, head_sequence, _) = store
                .v2_head(vehicle_id)?
                .ok_or(StoreError::LineageCatalogConflict)?;
            tracing::info!(
                checkpoint_rows = current.basis_rows(),
                projected_rows = 0,
                duration_ms,
                "history refresh found the source unchanged; the published history is current"
            );
            Ok(Some(SourceDbImportReport {
                source_id: binding.account_id,
                vehicle_id,
                snapshot_id,
                sequence: u64::try_from(head_sequence).map_err(|_| StoreError::InvalidStoredSequence)?,
                projection: ProjectionReport::default(),
                projected_rows: 0,
                skipped: true,
                cutover_unsettled: false,
                seam_skipped: SourceDbSeamSkipped::default(),
            }))
        }
        Some(changes) => {
            tracing::info!(
                changed_position_ranges = changes.position_ranges,
                changed_charge_ranges = changes.charge_ranges,
                changed_tables = changes.tables,
                affected_drives = changes.drives.len(),
                affected_charging_processes = changes.charging_processes.len(),
                checkpoint_rows = current.basis_rows(),
                duration_ms,
                "history refresh found source changes"
            );
            Ok(None)
        }
        None => {
            tracing::info!(duration_ms, "history refresh basis revision differs; reading the whole history");
            Ok(None)
        }
    }
}
