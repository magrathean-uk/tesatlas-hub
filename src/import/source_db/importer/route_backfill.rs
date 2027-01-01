// SPDX-License-Identifier: AGPL-3.0-only

// The drive-route backfill: drives the read model holds without a stored route
// (everything a full import published, and any drive whose route the
// incremental view discarded) get theirs read from the source, newest first,
// a bounded amount per refresh. A drive over the limit for one drive stays
// without a route and gives way to the others. The source is read on one
// exported snapshot and never written; a failure here never fails the refresh
// that ran it.

/// Run the service's full rebuild and start restoring any routes the new
/// publication invalidated. A quiet recorder may give the probe no reason
/// to schedule another comparison until the next integrity sweep. The
/// standalone snapshot import still uses just its original source snapshot.
/// `stop` ends the import at its next step before the commit. After it, it
/// ends only the backfill: the history is published, and the report says so.
#[allow(clippy::too_many_arguments)]
pub async fn rebuild_selected_history_with_routes(
    store: &HubStore,
    source: &ReadOnlySource,
    password: &SourceDbPassword,
    cursor_key: &CursorKey,
    request: &SourceDbImportRequest,
    limits: SourceDbReadLimits,
    progress: SourceDbMigrationProgressReporter,
    stop: &tokio_util::sync::CancellationToken,
) -> Result<SourceDbSelectedImportReport, SourceDbImportError> {
    if !source.verifies_history_role() || request.new_import_source {
        return Err(SourceDbDirectError::HistoryCheckpointRequired(
            HistoryRefreshLimit::DifferentHistory,
        )
        .into());
    }
    let captured = import_from_postgres_with_updates_capture_policy(
        store, source, password, cursor_key, request, limits, true, progress,
        CaptureCutoverPolicy::HistoryRebuild { stop },
    )
    .await?;
    let selected = finish_selected_schema_22_publication(store, cursor_key, captured)?;
    let backfill = backfill_drive_routes(
        store,
        source,
        password,
        request,
        selected.import.vehicle_id,
        limits,
        stop,
    );
    // Asked for the stop first, so a stopped run returns at its next poll.
    tokio::select! {
        biased;
        () = stop.cancelled() => {}
        _ = backfill => {}
    }
    Ok(selected)
}

/// How long, and how many positions, one refresh spends on the backfill. A
/// history of twelve million positions is filled over many refreshes, newest
/// drives first.
const ROUTE_BACKFILL_DEADLINE: std::time::Duration = std::time::Duration::from_secs(45);
const ROUTE_BACKFILL_POSITIONS: usize = 1_500_000;
/// The most positions one batch of drives may hold. After a larger batch the
/// newest drive is read alone and the later batches of the pass are smaller.
const ROUTE_BACKFILL_BATCH_POSITIONS: usize = 300_000;
const ROUTE_BACKFILL_SINGLE_DRIVE_POSITIONS: usize = 500_000;

/// The bounds of one pass; the tests use smaller ones.
#[derive(Debug, Clone, Copy)]
struct RouteBackfillBounds {
    deadline: std::time::Duration,
    positions: usize,
    batch_positions: usize,
    single_drive_positions: usize,
}

const ROUTE_BACKFILL_BOUNDS: RouteBackfillBounds = RouteBackfillBounds {
    deadline: ROUTE_BACKFILL_DEADLINE,
    positions: ROUTE_BACKFILL_POSITIONS,
    batch_positions: ROUTE_BACKFILL_BATCH_POSITIONS,
    single_drive_positions: ROUTE_BACKFILL_SINGLE_DRIVE_POSITIONS,
};

/// Routes written by this pass.
async fn backfill_drive_routes(
    store: &HubStore,
    source: &ReadOnlySource,
    password: &SourceDbPassword,
    request: &SourceDbImportRequest,
    vehicle_id: Uuid,
    limits: SourceDbReadLimits,
    stop: &tokio_util::sync::CancellationToken,
) -> u64 {
    backfill_drive_routes_within(store, source, password, request, vehicle_id, limits, stop, ROUTE_BACKFILL_BOUNDS).await
}

#[allow(clippy::too_many_arguments)]
async fn backfill_drive_routes_within(
    store: &HubStore,
    source: &ReadOnlySource,
    password: &SourceDbPassword,
    request: &SourceDbImportRequest,
    vehicle_id: Uuid,
    limits: SourceDbReadLimits,
    stop: &tokio_util::sync::CancellationToken,
    bounds: RouteBackfillBounds,
) -> u64 {
    let Ok(selected_car_id) = selected_car_id(request) else {
        return 0;
    };
    if !matches!(store.can_backfill_drive_routes(vehicle_id), Ok(true)) {
        return 0;
    }
    match store.drive_ids_missing_route(vehicle_id, 1) {
        Ok(missing) if !missing.is_empty() => (),
        _ => return 0,
    }
    let started = std::time::Instant::now();
    let pass = async {
        // The snapshot covers every batch, including drives we have not yet
        // looked up. Remember the import and the last route invalidation
        // before opening it. An import or a refresh may publish a correction,
        // or drop the routes it names, while this pass is reading the recorder.
        let revision = || {
            let run = store.physical_v3_import_revision(vehicle_id)?.map(|row| row.run_id);
            Ok::<_, StoreError>((run, store.drive_route_invalidation(vehicle_id)?))
        };
        let started_on = revision()?;
        let (lease, selected_car_id_i16, _schema) =
            crate::source_db_reader::open_exported_snapshot_lease(source, password, selected_car_id, limits).await?;
        let lane = crate::source_db_reader::open_snapshot_capture_lane(source, password, lease.snapshot_id(), limits).await;
        let lane = match lane {
            Ok(lane) => lane,
            Err(error) => {
                let _ = lease.finish().await;
                return Err(error.into());
            }
        };
        let mut written = 0_u64;
        let mut read = 0_usize;
        let mut batch_drives = crate::db::DRIVE_ROUTE_BACKFILL_DRIVES;
        let mut oversized = false;
        let outcome: Result<(), SourceDbImportError> = async {
            while !stop.is_cancelled() && started.elapsed() < bounds.deadline && read < bounds.positions {
                // One oversized drive read again is enough for a pass.
                let mut drives = store.next_drive_routes_to_read(vehicle_id, batch_drives, !oversized)?;
                drives.sort_unstable();
                let Some(&newest) = drives.last() else {
                    break;
                };
                let mut dropped = 0;
                let mut batch = None;
                if drives.len() > 1 {
                    batch = crate::source_db_direct::read_direct_drive_routes(
                        lane.client(), selected_car_id, selected_car_id_i16, &drives, limits, bounds.batch_positions,
                    )
                    .await?;
                    if batch.is_none() {
                        // The next drives are about as long: the same batch
                        // size would read and drop as many rows every turn.
                        batch_drives = (batch_drives / 2).max(1);
                        dropped = bounds.batch_positions;
                    }
                }
                if batch.is_none() {
                    batch = crate::source_db_direct::read_direct_drive_routes(
                        lane.client(), selected_car_id, selected_car_id_i16, &[newest], limits,
                        bounds.single_drive_positions,
                    )
                    .await?;
                }
                let Some(routes) = batch else {
                    // Older drives still get their turn, in this pass while
                    // its bounds allow and in the next ones, which leave this
                    // drive for last.
                    tracing::warn!("a drive's route is too large for the backfill; it stays without one");
                    store.defer_oversized_route(vehicle_id, newest)?;
                    oversized = true;
                    read += dropped + bounds.single_drive_positions;
                    continue;
                };
                read += dropped + routes.iter().map(|(_, route)| route.len()).sum::<usize>().max(1);
                let gate = store.acquire_publication_gate().await?;
                // Only an import or refresh of this car supersedes this
                // snapshot. Check under the same gate that protects the write.
                if revision()? != started_on {
                    break;
                }
                let stored = store.commit_drive_routes(&gate, vehicle_id, &routes)?;
                written += stored;
                if stored == 0 {
                    // Nothing took (the read model changed under the pass, or a
                    // repair layer now shapes it): the next refresh decides.
                    break;
                }
            }
            Ok(())
        }
        .await;
        let _ = lane.finish().await;
        let _ = lease.finish().await;
        outcome.map(|()| written)
    };
    match pass.await {
        Ok(written) => {
            if written > 0 {
                tracing::info!(
                    routes = written,
                    duration_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
                    "history refresh stored drive routes in the read model"
                );
            }
            written
        }
        Err(_) => {
            tracing::warn!("history refresh could not store drive routes; the next refresh tries again");
            0
        }
    }
}
