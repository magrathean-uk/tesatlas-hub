// SPDX-License-Identifier: AGPL-3.0-only

#[cfg(unix)]
fn start_history_service_refresh(
    config: &HubConfig,
    store: &HubStore,
    admission: &std::sync::Arc<AdmittedUserHub>,
    maintenance: &tesatlas_hub::runtime::broken_drive_repair::MaintenanceExclusion,
) -> Option<tesatlas_hub::runtime::history_refresh::HistoryRefresh> {
    use std::sync::Arc;
    use tesatlas_hub::{
        legacy_owner_credentials::load_existing_cursor_key,
        runtime::{
            history_rebuild::{HistoryRebuilder, OverlayState, PackCatchUpOutcome, RebuildOutcome, RebuildWaiting},
            live_overlay::{self, LiveOverlay},
            history_refresh::{
                ATTENTION_RETRY, EARLIEST_REBUILD_RETRY, HistoryRefresh, HistoryRefreshOutcome,
                HistoryRefreshReason, HistoryRefreshTurn, Probing, RefreshMode, TailWatcher,
            },
        },
        source_db_import::{HistoryRefreshNotes, HistoryRefreshScope, refresh_selected_history_scoped},
    };

    let saved = match store.history_refresh_source() {
        Ok(Some(saved)) => Arc::new(saved),
        Ok(None) => return None,
        Err(_) => {
            tracing::warn!("could not read the saved history source");
            return None;
        }
    };
    let limits = config.import_source.read_limits().ok()?;
    let policy = config.import_source.full_rebuild_policy().ok()?;
    let mut rebuild_limits = limits;
    rebuild_limits.parallel_copy_lanes = derive_effective_import_profile(
        limits.parallel_copy_lanes,
        &config.import_source.performance_profile,
        &config.data_dir,
    )
    .map_or(limits.parallel_copy_lanes, |profile| profile.parallel_copy_lanes)
    .min(policy.parallel_copy_lanes);
    let saved_vehicle = saved.vehicle_id;
    let rebuilder = HistoryRebuilder::new(store.clone(), policy, || current_epoch_ms().unwrap_or(0));
    rebuilder.recover_after_restart();
    // The live overlay: a drive the recorder closes reaches a waiting App as a
    // small step of the served head instead of a rebuild.
    let overlay = match LiveOverlay::open(&config.data_dir.join("live-overlay")) {
        Ok(overlay) => {
            live_overlay::install(overlay.clone());
            Some(overlay)
        }
        Err(_) => {
            tracing::warn!("the live overlay is unavailable; App packs follow the rebuild schedule");
            None
        }
    };
    let data_dir = config.data_dir.clone();
    let store = store.clone();
    let admission = Arc::clone(admission);
    let exclusion = maintenance.clone();
    let probe_watcher = saved.source().ok().and_then(|source| {
        let password = read_migration_postgres_password(&saved.password_file).ok()?;
        Some(TailWatcher::new(source, password, saved.car_id, limits)
            .with_recorder_status(store.clone(), &saved))
    });
    let probing = probe_watcher.map(|probe| {
        let store = store.clone();
        Probing {
            probe,
            interval: config.history.probe_interval(),
            sweep_interval: config.history.integrity_sweep_interval(),
            vehicle_id: saved.vehicle_id,
            verified: Box::new(move || record_refresh_result(&store, HistoryRefreshOutcome::Current, None)),
        }
    });
    let attempt = move |stop: tokio_util::sync::CancellationToken, mode: RefreshMode| {
        let maintenance = exclusion.clone();
        let data_dir = data_dir.clone();
        let store = store.clone();
        let admission = Arc::clone(&admission);
        let saved = Arc::clone(&saved);
        let rebuilder = rebuilder.clone();
        let overlay = overlay.clone();
        async move {
            let result = async {
                let attention = |reason| (HistoryRefreshOutcome::NeedsAttention, reason);
                admission
                    .assert_sensitive_access()
                    .map_err(|_| attention(HistoryRefreshReason::AccessRefused))?;
                let source = saved
                    .source()
                    .map_err(|_| attention(HistoryRefreshReason::SavedSourceInvalid))?;
                let password = read_migration_postgres_password(&saved.password_file)
                    .map_err(|_| attention(HistoryRefreshReason::PasswordUnreadable))?;
                let cursor_key = load_existing_cursor_key(&data_dir)
                    .map_err(|_| attention(HistoryRefreshReason::CursorKeyUnavailable))?;
                let request = SourceDbImportRequest {
                    new_import_source: false,
                    source_key: saved.source_key.clone(),
                    scope: SourceDbImportScope::Selected(saved.car_id),
                    imported_at_ms: current_epoch_ms()
                        .map_err(|_| attention(HistoryRefreshReason::ClockUnavailable))?,
                };
                let scope = match mode {
                    RefreshMode::Sweep => HistoryRefreshScope::Full,
                    RefreshMode::Tail => HistoryRefreshScope::Tail,
                    RefreshMode::Recent => HistoryRefreshScope::Recent,
                };
                let mut notes = HistoryRefreshNotes::default();
                refresh_selected_history_scoped(
                    &store,
                    &source,
                    &password,
                    &cursor_key,
                    &request,
                    saved.vehicle_id,
                    limits,
                    scope,
                    &mut notes,
                    stop.clone(),
                )
                .await
                .map(|report| {
                    tesatlas_hub::runtime::history_refresh::record_rows_left_out(&store, &report);
                    (HistoryRefreshOutcome::Current, !report.skipped, notes.unexplained_edit)
                })
                .map_err(|error| {
                    let (outcome, reason) = history_refresh_refusal(&error);
                    (outcome, reason)
                })
            }
            .await;
            if stop.is_cancelled() && result.is_err() {
                return HistoryRefreshTurn::from(HistoryRefreshOutcome::NeedsAttention);
            }
            // A rebuild runs under this turn; one that only brings the App's
            // packs up to the JSON view (`yields`) gives way to a waiting
            // backup, one a refusal started does not.
            let rebuild = |reason: HistoryRefreshReason, yields: bool| {
                let (stop, maintenance, rebuilder) = (&stop, &maintenance, &rebuilder);
                let (data_dir, store, saved) = (&data_dir, &store, &saved);
                async move {
                    let token = stop.child_token();
                    let _mark = maintenance.mark_rebuild(token.clone(), yields);
                    rebuilder
                        .consider(reason, &token, |progress, token| {
                            rebuild_selected_history(
                                data_dir.clone(),
                                store.clone(),
                                Arc::clone(saved),
                                rebuild_limits,
                                progress,
                                token,
                            )
                        })
                        .await
                }
            };
            let wait_for_rebuild = |next_attempt_ms: i64| {
                let now = current_epoch_ms().unwrap_or(0);
                std::time::Duration::from_millis(u64::try_from(next_attempt_ms.saturating_sub(now)).unwrap_or(0))
            };
            let mut retry_after = None;
            let mut changed = false;
            let mut unexplained_edit = false;
            let (outcome, reason) = match result {
                Ok((outcome, applied, unexplained)) => {
                    changed = applied;
                    unexplained_edit = unexplained;
                    // The incremental path keeps the JSON read model current but
                    // not the App's sync packs, which stay at the last full
                    // import: bring them up with the same rate-limited rebuild,
                    // but only while an App device is paired to read them (a
                    // full import is hours of CPU and tens of GiB on a long
                    // history). A refusal-triggered rebuild does not wait for one.
                    let view_ahead = store.history_refresh_view_is_ahead(saved.vehicle_id).unwrap_or(false);
                    let app_paired = store.has_active_paired_device(current_epoch_ms().unwrap_or(0)).unwrap_or(true);
                    // With an App paired the overlay is brought up to the view
                    // on every turn: it also binds a newly published head.
                    let mut overlay_state = OverlayState::Unavailable;
                    if app_paired && let Some(overlay) = overlay.as_ref() {
                        let (state, published) = overlay_catch_up(overlay, &store, &data_dir, &saved, limits).await;
                        overlay_state = state;
                        // A step of a read model an earlier turn committed (the
                        // first pairing's catch-up, review H-9) is a change
                        // the waiting Apps must hear of, though this turn's
                        // refresh found the source unchanged.
                        changed |= published;
                    }
                    if view_ahead {
                        if app_paired {
                            // A paired device that reads only the physical
                            // head (a 1.3 or 1.4 request) still needs a new
                            // head for what the overlay serves to the others.
                            let head_readers = store
                                .has_active_paired_device_among(
                                    &live_overlay::head_only_readers(),
                                    current_epoch_ms().unwrap_or(0),
                                )
                                .unwrap_or(true);
                            let token = stop.child_token();
                            let _mark = maintenance.mark_rebuild(token.clone(), true);
                            let carried = rebuilder
                                .catch_up_sync_packs(overlay_state, head_readers, &token, |progress, token| {
                                    rebuild_selected_history(
                                        data_dir.clone(),
                                        store.clone(),
                                        Arc::clone(&saved),
                                        rebuild_limits,
                                        progress,
                                        token,
                                    )
                                })
                                .await;
                            // The source may stay quiet until the next integrity
                            // sweep even when the App still needs a fresh head.
                            match &carried {
                                PackCatchUpOutcome::Rebuild(RebuildOutcome::Deferred { next_attempt_ms }) => {
                                    retry_after = Some(wait_for_rebuild(*next_attempt_ms));
                                }
                                PackCatchUpOutcome::Rebuild(RebuildOutcome::Failed { retry_after: wait, .. }) => {
                                    retry_after = Some(*wait);
                                }
                                PackCatchUpOutcome::Rebuild(RebuildOutcome::Succeeded) => {
                                    changed = true;
                                    if let Some(overlay) = overlay.as_ref() {
                                        overlay_catch_up(overlay, &store, &data_dir, &saved, limits).await;
                                    }
                                }
                                PackCatchUpOutcome::Rebuild(RebuildOutcome::Interrupted) => {
                                    // Stopped, or yielded to a backup: it was
                                    // recorded as interrupted and runs again at
                                    // once, in the turn after the backup's. The
                                    // refresh that led here succeeded: record it.
                                    record_refresh_result(&store, outcome, None);
                                    let retry_after = (!stop.is_cancelled()).then_some(EARLIEST_REBUILD_RETRY);
                                    return HistoryRefreshTurn {
                                        outcome: HistoryRefreshOutcome::NeedsAttention,
                                        retry_after,
                                        changed,
                                        unexplained_edit: false,
                                    };
                                }
                                _ => {}
                            }
                        } else {
                            rebuilder.note_waiting(RebuildWaiting::NoPairedApp);
                            tracing::info!(
                                "the JSON view is ahead of the App's packs; no rebuild until an App device is paired"
                            );
                        }
                    } else {
                        rebuilder.note_current();
                    }
                    (outcome, None)
                }
                Err((outcome, reason)) => {
                    if outcome == HistoryRefreshOutcome::NeedsAttention {
                        tracing::warn!(
                            reason = reason.as_str(),
                            retry_in_s = ATTENTION_RETRY.as_secs(),
                            "history refresh needs attention; the published history is unchanged"
                        );
                    } else {
                        tracing::info!(reason = reason.as_str(), "history refresh could not reach the source; it will retry");
                    }
                    if outcome == HistoryRefreshOutcome::NeedsAttention && reason.routes_to_full_rebuild() {
                        // The history is behind its source from here until the
                        // rebuild publishes: say so while it runs.
                        record_refresh_result(&store, outcome, Some(reason));
                        match rebuild(reason, false).await {
                            RebuildOutcome::Succeeded => {
                                changed = true;
                                (HistoryRefreshOutcome::Current, None)
                            }
                            RebuildOutcome::Failed { failure, .. } => (failure.outcome, Some(failure.reason)),
                            RebuildOutcome::Interrupted => {
                                return HistoryRefreshTurn::from(HistoryRefreshOutcome::NeedsAttention);
                            }
                            RebuildOutcome::Deferred { next_attempt_ms } => {
                                let wait = wait_for_rebuild(next_attempt_ms);
                                retry_after = Some(wait);
                                tracing::info!(
                                    next_attempt_ms,
                                    wait_s = wait.as_secs(),
                                    "history rebuild deferred to its next scheduled time"
                                );
                                (outcome, Some(reason))
                            }
                            RebuildOutcome::NotRouted | RebuildOutcome::Disabled | RebuildOutcome::Busy => {
                                (outcome, Some(reason))
                            }
                        }
                    } else {
                        (outcome, Some(reason))
                    }
                }
            };
            // A completed import may need several bounded passes for a long
            // history. Keep going on a quiet source without advancing the
            // separate deadline the rebuilder enforces for another rebuild.
            if outcome == HistoryRefreshOutcome::Current
                && store
                    .drive_route_backfill_pending(saved.vehicle_id)
                    .unwrap_or(false)
            {
                retry_after = Some(retry_after.map_or(EARLIEST_REBUILD_RETRY, |wait| {
                    wait.min(EARLIEST_REBUILD_RETRY)
                }));
            }
            record_refresh_result(&store, outcome, reason);
            tracing::info!(?outcome, "history refresh finished");
            HistoryRefreshTurn { outcome, retry_after, changed, unexplained_edit }
        }
    };
    let vehicle_id = saved_vehicle;
    let refresh = match probing {
        Some(probing) => HistoryRefresh::start_probing(maintenance.clone(), probing, attempt),
        // No readable password for the probe: the earlier fixed cycle, whose
        // attempts report the same refusal until the file is readable.
        None => {
            HistoryRefresh::start(maintenance.clone(), move |stop| attempt(stop, RefreshMode::Sweep))
        }
    };
    live_overlay::forward_history_changes(refresh.change_feed(), vehicle_id);
    live_overlay::install_catch_up_wake(refresh.catch_up_handle());
    Some(refresh)
}

/// One live overlay catch-up; any failure leaves the overlay out of the way of
/// the rebuild schedule.
async fn overlay_catch_up(
    overlay: &tesatlas_hub::runtime::live_overlay::LiveOverlay,
    store: &HubStore,
    data_dir: &std::path::Path,
    saved: &tesatlas_hub::runtime::history_refresh::HistoryRefreshSource,
    limits: tesatlas_hub::source_db_reader::SourceDbReadLimits,
) -> (tesatlas_hub::runtime::history_rebuild::OverlayState, bool) {
    use tesatlas_hub::runtime::{history_rebuild::OverlayState, live_overlay::RecorderRoutes};
    let unavailable = |what: &str| {
        tracing::warn!(what, "live overlay catch-up skipped");
        (OverlayState::Unavailable, false)
    };
    let Ok(cursor_key) = tesatlas_hub::legacy_owner_credentials::load_existing_cursor_key(data_dir) else {
        return unavailable("cursor key");
    };
    let (Ok(source), Ok(password)) = (saved.source(), read_migration_postgres_password(&saved.password_file)) else {
        return unavailable("recorder source");
    };
    let routes = RecorderRoutes::new(source, password, saved.car_id, limits);
    let now_ms = current_epoch_ms().unwrap_or(0);
    match overlay.catch_up(store, &cursor_key, saved.vehicle_id, &routes, now_ms).await {
        Ok(caught_up) => (caught_up.overlay_state(), caught_up.published_steps()),
        Err(_) => {
            tracing::warn!("live overlay catch-up failed; the next refresh can retry");
            (OverlayState::Unavailable, false)
        }
    }
}

/// Records a refresh's result for the status and freshness readers; a
/// failure to write it is logged, never fatal.
#[cfg(unix)]
fn record_refresh_result(
    store: &HubStore,
    outcome: tesatlas_hub::runtime::history_refresh::HistoryRefreshOutcome,
    reason: Option<tesatlas_hub::runtime::history_refresh::HistoryRefreshReason>,
) {
    if current_epoch_ms().ok().is_none_or(|now| store.record_history_refresh_result(outcome, reason, now).is_err()) {
        tracing::warn!("could not record the history refresh result");
    }
}

/// One background full rebuild through the existing history-only pipeline
/// (what `migrate --history-only` runs). It checks the room first, then runs
/// on its own low-priority thread and runtime; the published history is not
/// touched until the pipeline's own atomic publication.
#[cfg(unix)]
async fn rebuild_selected_history(
    data_dir: PathBuf,
    store: HubStore,
    saved: std::sync::Arc<tesatlas_hub::runtime::history_refresh::HistoryRefreshSource>,
    limits: tesatlas_hub::source_db_reader::SourceDbReadLimits,
    progress: tesatlas_hub::runtime::history_rebuild::RebuildProgressSink,
    stop: tokio_util::sync::CancellationToken,
) -> tesatlas_hub::runtime::history_rebuild::RebuildRun {
    use tesatlas_hub::runtime::history_rebuild::{LiveSourceRows, read_live_source_rows, run_after_start_preflight};

    // The source's rows now: a stored checkpoint lags a source that grew. The
    // read is short, stops with the rebuild, and falls back to the catalogue
    // estimate; a source that answers neither leaves the checkpoint's count,
    // and the run itself then reports why it cannot read.
    let credentials = saved.source().ok().zip(read_migration_postgres_password(&saved.password_file).ok());
    let live_rows = match credentials {
        Some((source, password)) => read_live_source_rows(&source, &password, saved.car_id, limits, &stop).await,
        None => LiveSourceRows::Unknown,
    };
    let preflight_store = store.clone();
    let vehicle_id = saved.vehicle_id;
    let minimum = limits.minimum_free_bytes;
    run_after_start_preflight(preflight_store, vehicle_id, data_dir.clone(), live_rows, minimum, move || {
        run_selected_history_pipeline(data_dir, store, saved, limits, progress, stop)
    })
    .await
}

/// The full import pipeline of [`rebuild_selected_history`], once its start
/// check has passed.
#[cfg(unix)]
async fn run_selected_history_pipeline(
    data_dir: PathBuf,
    store: HubStore,
    saved: std::sync::Arc<tesatlas_hub::runtime::history_refresh::HistoryRefreshSource>,
    limits: tesatlas_hub::source_db_reader::SourceDbReadLimits,
    progress: tesatlas_hub::runtime::history_rebuild::RebuildProgressSink,
    stop: tokio_util::sync::CancellationToken,
) -> tesatlas_hub::runtime::history_rebuild::RebuildRun {
    use tesatlas_hub::runtime::{
        history_rebuild::{LowPriorityRun, RebuildFailure, RebuildRun, run_at_low_priority},
        history_refresh::{HistoryRefreshOutcome, HistoryRefreshReason},
    };
    let failure = |outcome, reason, error: String| RebuildRun::Failed(RebuildFailure { outcome, reason, error });
    let attention = |reason, error: String| failure(HistoryRefreshOutcome::NeedsAttention, reason, error);
    let prepared = (|| -> Result<_, (HistoryRefreshReason, String)> {
        let source = saved
            .source()
            .map_err(|_| (HistoryRefreshReason::SavedSourceInvalid, "saved source invalid".to_owned()))?;
        let password = read_migration_postgres_password(&saved.password_file)
            .map_err(|_| (HistoryRefreshReason::PasswordUnreadable, "password unreadable".to_owned()))?;
        let cursor_key = tesatlas_hub::legacy_owner_credentials::load_existing_cursor_key(&data_dir)
            .map_err(|_| (HistoryRefreshReason::CursorKeyUnavailable, "cursor key unavailable".to_owned()))?;
        store
            .check_import_source_key(&saved.source_key, false)
            .map_err(|error| (HistoryRefreshReason::ImportFailed, error.to_string()))?;
        let imported_at_ms = current_epoch_ms()
            .map_err(|_| (HistoryRefreshReason::ClockUnavailable, "clock unavailable".to_owned()))?;
        Ok((source, password, cursor_key, imported_at_ms))
    })();
    let (source, password, cursor_key, imported_at_ms) = match prepared {
        Ok(prepared) => prepared,
        Err((reason, error)) => return attention(reason, error),
    };
    let request = SourceDbImportRequest {
        new_import_source: false,
        source_key: saved.source_key.clone(),
        scope: SourceDbImportScope::Selected(saved.car_id),
        imported_at_ms,
    };
    let reporter = SourceDbMigrationProgressReporter::new(move |event: SourceDbMigrationProgressEvent| {
        progress.update(event.phase, event.completed_rows, event.total_rows);
    });
    let counted = store.clone();
    let run = run_at_low_priority(stop, move |stop, priority| async move {
        tracing::info!(
            cpu_lowered = priority.cpu_lowered,
            io_lowered = priority.io_lowered,
            parallel_copy_lanes = limits.parallel_copy_lanes,
            "history rebuild running the full import pipeline"
        );
        tesatlas_hub::source_db_import::rebuild_selected_history_with_routes(
            &store,
            &source,
            &password,
            &cursor_key,
            &request,
            limits,
            reporter,
            &stop,
        )
        .await
    })
    .await;
    match run {
        LowPriorityRun::Done(Ok(selected)) => {
            tracing::info!(
                projected_rows = selected.import.projected_rows,
                cutover_unsettled = selected.import.cutover_unsettled,
                "history rebuild published a new history"
            );
            if selected.import.cutover_unsettled {
                tracing::warn!("history changed during rebuild; a later refresh can catch up");
            }
            tesatlas_hub::runtime::history_refresh::record_rows_left_out(&counted, &selected.import);
            RebuildRun::Succeeded
        }
        LowPriorityRun::Done(Err(error)) => {
            let (outcome, reason) = history_refresh_refusal(&error);
            failure(outcome, reason, error.to_string())
        }
        LowPriorityRun::Stopped => RebuildRun::Interrupted,
        LowPriorityRun::Lost => attention(HistoryRefreshReason::ImportFailed, "rebuild thread stopped".to_owned()),
    }
}

/// The import's own free-space refusals, on whichever layer raised them.
#[cfg(unix)]
fn import_short_of_room(error: &tesatlas_hub::source_db_import::SourceDbImportError) -> bool {
    use tesatlas_hub::{
        db::StoreError,
        hub_pack::ProjectionPackError,
        import_projection_state::SourceDbProjectionStateError,
        physical_fragments::SourceDbPhysicalFragmentError,
        physical_publication::SourceDbPhysicalPublicationError,
        source_db_direct::SourceDbDirectError,
        source_db_fragments::SourceDbFragmentError,
        source_db_import::SourceDbImportError,
        source_db_reader::SourceDbReaderError,
        source_db_stage::SourceDbStageError,
    };
    fn store_short_of_room(error: &StoreError) -> bool {
        matches!(error,
            StoreError::SourceDbProjectionState(SourceDbProjectionStateError::InsufficientFreeSpace { .. })
                | StoreError::PhysicalV3Pack(ProjectionPackError::InsufficientFreeSpace { .. })
        )
    }
    if let SourceDbImportError::Store(error)
        | SourceDbImportError::Direct(SourceDbDirectError::Store(error))
        | SourceDbImportError::PhysicalPublication(SourceDbPhysicalPublicationError::Store(error)) = error
    {
        return store_short_of_room(error);
    }
    matches!(
        error,
        SourceDbImportError::Pack(ProjectionPackError::InsufficientFreeSpace { .. })
            | SourceDbImportError::Stage(SourceDbStageError::InsufficientFreeSpace { .. })
            | SourceDbImportError::Reader(SourceDbReaderError::Stage(
                SourceDbStageError::InsufficientFreeSpace { .. }
            ))
            | SourceDbImportError::Direct(SourceDbDirectError::Pack(
                ProjectionPackError::InsufficientFreeSpace { .. }
            ))
            | SourceDbImportError::Direct(SourceDbDirectError::Reader(SourceDbReaderError::Stage(
                SourceDbStageError::InsufficientFreeSpace { .. }
            )))
            | SourceDbImportError::PhysicalPublication(
                SourceDbPhysicalPublicationError::Pack(ProjectionPackError::InsufficientFreeSpace { .. })
                    | SourceDbPhysicalPublicationError::Stage(SourceDbStageError::InsufficientFreeSpace { .. })
                    | SourceDbPhysicalPublicationError::Fragment(
                        SourceDbPhysicalFragmentError::Pack(ProjectionPackError::InsufficientFreeSpace { .. })
                            | SourceDbPhysicalFragmentError::Stage(SourceDbStageError::InsufficientFreeSpace { .. })
                    )
            )
            | SourceDbImportError::Fragments(
                SourceDbFragmentError::Pack(ProjectionPackError::InsufficientFreeSpace { .. })
                    | SourceDbFragmentError::Stage(SourceDbStageError::InsufficientFreeSpace { .. })
                    | SourceDbFragmentError::ProjectionState(SourceDbProjectionStateError::InsufficientFreeSpace { .. })
            )
            | SourceDbImportError::Direct(SourceDbDirectError::Fragment(
                SourceDbFragmentError::Pack(ProjectionPackError::InsufficientFreeSpace { .. })
                    | SourceDbFragmentError::Stage(SourceDbStageError::InsufficientFreeSpace { .. })
                    | SourceDbFragmentError::ProjectionState(SourceDbProjectionStateError::InsufficientFreeSpace { .. })
            ))
            | SourceDbImportError::ProjectionState(SourceDbProjectionStateError::InsufficientFreeSpace { .. })
            | SourceDbImportError::Direct(SourceDbDirectError::ProjectionState(
                SourceDbProjectionStateError::InsufficientFreeSpace { .. }
            ))
    )
}

/// The changed rows outgrew the import's working file, on whichever layer
/// wrote it.
#[cfg(unix)]
fn import_over_working_file_limit(error: &tesatlas_hub::source_db_import::SourceDbImportError) -> bool {
    use tesatlas_hub::{
        db::StoreError,
        import_projection_state::SourceDbProjectionStateError,
        physical_publication::SourceDbPhysicalPublicationError,
        source_db_direct::SourceDbDirectError,
        source_db_fragments::SourceDbFragmentError,
        source_db_import::SourceDbImportError,
    };
    let state = match error {
        SourceDbImportError::ProjectionState(state)
        | SourceDbImportError::Direct(SourceDbDirectError::ProjectionState(state))
        | SourceDbImportError::Fragments(SourceDbFragmentError::ProjectionState(state))
        | SourceDbImportError::Direct(SourceDbDirectError::Fragment(SourceDbFragmentError::ProjectionState(state)))
        | SourceDbImportError::Store(StoreError::SourceDbProjectionState(state))
        | SourceDbImportError::Direct(SourceDbDirectError::Store(StoreError::SourceDbProjectionState(state)))
        | SourceDbImportError::PhysicalPublication(SourceDbPhysicalPublicationError::Store(
            StoreError::SourceDbProjectionState(state),
        )) => state,
        _ => return false,
    };
    matches!(
        state,
        SourceDbProjectionStateError::StateFileLimitExceeded { .. }
            | SourceDbProjectionStateError::ChangedPayloadLimitExceeded { .. }
    )
}

#[cfg(unix)]
fn history_refresh_refusal(
    error: &tesatlas_hub::source_db_import::SourceDbImportError,
) -> (
    tesatlas_hub::runtime::history_refresh::HistoryRefreshOutcome,
    tesatlas_hub::runtime::history_refresh::HistoryRefreshReason,
) {
    use tesatlas_hub::{
        runtime::history_refresh::{HistoryRefreshOutcome, HistoryRefreshReason},
        source_db_direct::{HistoryRefreshLimit, SourceDbDirectError},
        source_db_import::SourceDbImportError,
    };
    let attention = |reason| (HistoryRefreshOutcome::NeedsAttention, reason);
    // The import checks the room its pack and stage writers need before it
    // writes; a short volume is named, whichever path ran.
    if import_short_of_room(error) {
        return attention(HistoryRefreshReason::InsufficientFreeSpace);
    }
    if import_over_working_file_limit(error) {
        return attention(HistoryRefreshReason::WorkingFileLimit);
    }
    let reader = match error {
        // UpdatesDeliveryError exposes only a message. The pack converter
        // reserves the first field for a machine-readable reason.
        SourceDbImportError::Schema22Preparation(error)
        | SourceDbImportError::Schema22PostCommit { source: error, .. }
            if error.message.split_once(": ").is_some_and(|(code, detail)| {
                code == HistoryRefreshReason::InsufficientFreeSpace.as_str() && !detail.trim().is_empty()
            }) =>
        {
            return attention(HistoryRefreshReason::InsufficientFreeSpace);
        }
        SourceDbImportError::Reader(reader)
        | SourceDbImportError::Direct(SourceDbDirectError::Reader(reader)) => reader,
        SourceDbImportError::Direct(SourceDbDirectError::HistoryCheckpointRequired(limit)) => {
            return attention(match limit {
                HistoryRefreshLimit::DifferentHistory => HistoryRefreshReason::DifferentHistory,
                HistoryRefreshLimit::NoStoredCheckpoint => HistoryRefreshReason::NoStoredCheckpoint,
                HistoryRefreshLimit::CheckpointUnavailable => {
                    HistoryRefreshReason::CheckpointUnavailable
                }
                HistoryRefreshLimit::HistoryTooLarge => HistoryRefreshReason::HistoryTooLarge,
                HistoryRefreshLimit::TooManyChanges => HistoryRefreshReason::TooManyChanges,
                HistoryRefreshLimit::BasisChanged => HistoryRefreshReason::BasisChanged,
            });
        }
        SourceDbImportError::HistoryRefreshTimedOut => {
            return attention(HistoryRefreshReason::RefreshTimedOut);
        }
        SourceDbImportError::Direct(SourceDbDirectError::Postgres(error)) => {
            return if error.is_closed() || error.code().is_none() {
                (HistoryRefreshOutcome::SourceUnavailable, HistoryRefreshReason::ImportFailed)
            } else {
                attention(HistoryRefreshReason::SourceRefused)
            };
        }
        _ => return attention(HistoryRefreshReason::ImportFailed),
    };
    let unavailable = (HistoryRefreshOutcome::SourceUnavailable, HistoryRefreshReason::ImportFailed);
    match reader {
        SourceDbReaderError::ConnectTimedOut | SourceDbReaderError::SourceReplyTimedOut => unavailable,
        SourceDbReaderError::SourceIo(error)
            if !matches!(
                error.kind(),
                std::io::ErrorKind::InvalidData | std::io::ErrorKind::InvalidInput
            ) =>
        {
            unavailable
        }
        SourceDbReaderError::Postgres(error) if error.is_closed() || error.code().is_none() => {
            unavailable
        }
        SourceDbReaderError::Postgres(_) => attention(HistoryRefreshReason::SourceRefused),
        SourceDbReaderError::SourceTlsDeclined => attention(HistoryRefreshReason::SourceTlsDeclined),
        SourceDbReaderError::Schema(_) => attention(HistoryRefreshReason::SourceSchemaUnsupported),
        _ => attention(HistoryRefreshReason::ImportFailed),
    }
}

#[cfg(all(test, unix))]
mod history_refresh_source_error_tests {
    use super::history_refresh_refusal;
    use std::io;
    use tesatlas_hub::{
        runtime::history_refresh::HistoryRefreshOutcome, source_db_import::SourceDbImportError,
        source_db_reader::SourceDbReaderError,
    };

    fn outcome_for_source_io(kind: io::ErrorKind) -> HistoryRefreshOutcome {
        history_refresh_refusal(&SourceDbImportError::Reader(SourceDbReaderError::SourceIo(
            io::Error::new(kind, "fixture"),
        )))
        .0
    }

    /// N2: a refresh that succeeded and then yielded its rebuild to a backup
    /// is still recorded, so last success and the status stay honest.
    #[test]
    fn a_recorded_current_refresh_advances_the_last_success() {
        use std::os::unix::fs::PermissionsExt;
        let directory = tempfile::Builder::new()
            .permissions(std::fs::Permissions::from_mode(0o700))
            .tempdir()
            .expect("private Hub directory");
        let store = super::HubStore::initialize(directory.path()).expect("store");
        super::record_refresh_result(&store, HistoryRefreshOutcome::NeedsAttention, None);
        let before = store.history_refresh_state().expect("state").expect("recorded");
        assert_eq!(before.last_success_ms, None);
        super::record_refresh_result(&store, HistoryRefreshOutcome::Current, None);
        let after = store.history_refresh_state().expect("state").expect("recorded");
        assert_eq!(after.outcome, HistoryRefreshOutcome::Current);
        assert!(after.last_success_ms.is_some());
    }

    #[test]
    fn transient_source_io_resumes_the_timed_offline_retry() {
        for kind in [
            io::ErrorKind::ConnectionRefused,
            io::ErrorKind::TimedOut,
            io::ErrorKind::NotFound,
            io::ErrorKind::Other,
        ] {
            assert_eq!(
                outcome_for_source_io(kind),
                HistoryRefreshOutcome::SourceUnavailable,
                "source I/O {kind:?} must resume scheduled retry"
            );
        }
    }

    #[test]
    fn malformed_or_invalid_source_io_needs_owner_attention() {
        for kind in [io::ErrorKind::InvalidData, io::ErrorKind::InvalidInput] {
            assert_eq!(
                outcome_for_source_io(kind),
                HistoryRefreshOutcome::NeedsAttention
            );
        }
    }

    #[test]
    fn schema_22_pack_space_refusal_uses_only_the_leading_machine_code() {
        use tesatlas_hub::{
            hub_pack::ProjectionPackError,
            runtime::history_refresh::HistoryRefreshReason,
            updates_delivery::UpdatesDeliveryError,
        };
        use uuid::Uuid;

        let space: UpdatesDeliveryError = ProjectionPackError::InsufficientFreeSpace {
            required: 2, available: 1,
        }.into();
        let other: UpdatesDeliveryError = ProjectionPackError::CapacityOverflow.into();
        // Callers can construct an arbitrary message. Require a complete leading field.
        for (error, reason) in [
            (space, HistoryRefreshReason::InsufficientFreeSpace),
            (other, HistoryRefreshReason::ImportFailed),
            (UpdatesDeliveryError { message: "not enough free space".into() }, HistoryRefreshReason::ImportFailed),
            (UpdatesDeliveryError { message: "other: insufficient_free_space: detail".into() }, HistoryRefreshReason::ImportFailed),
            (UpdatesDeliveryError { message: "insufficient_free_space_extra: detail".into() }, HistoryRefreshReason::ImportFailed),
            (UpdatesDeliveryError { message: "insufficient_free_space:   ".into() }, HistoryRefreshReason::ImportFailed),
            (UpdatesDeliveryError { message: "insufficient_free_space:detail".into() }, HistoryRefreshReason::ImportFailed),
        ] {
            for wrapped in [
                SourceDbImportError::Schema22Preparation(error.clone()),
                SourceDbImportError::Schema22PostCommit {
                    vehicle_id: Uuid::nil(), legacy_snapshot_id: Uuid::nil(), source: error,
                },
            ] {
                assert_eq!(history_refresh_refusal(&wrapped), (HistoryRefreshOutcome::NeedsAttention, reason));
            }
        }
    }

    #[test]
    fn a_volume_short_of_room_is_named_on_every_layer_that_checks_it() {
        use tesatlas_hub::{
            db::StoreError,
            hub_pack::ProjectionPackError,
            runtime::history_refresh::HistoryRefreshReason,
            import_projection_state::SourceDbProjectionStateError,
            physical_fragments::SourceDbPhysicalFragmentError,
            physical_publication::SourceDbPhysicalPublicationError,
            source_db_direct::SourceDbDirectError,
            source_db_fragments::SourceDbFragmentError,
            source_db_stage::SourceDbStageError,
        };
        let pack = || ProjectionPackError::InsufficientFreeSpace { required: 2, available: 1 };
        let stage = || SourceDbStageError::InsufficientFreeSpace { required: 2, available: 1 };
        let state = || SourceDbProjectionStateError::InsufficientFreeSpace { required: 2, available: 1 };
        for error in [
            SourceDbImportError::Fragments(SourceDbFragmentError::Pack(pack())),
            SourceDbImportError::Pack(pack()),
            SourceDbImportError::Stage(stage()),
            SourceDbImportError::Direct(SourceDbDirectError::Pack(pack())),
            SourceDbImportError::Reader(SourceDbReaderError::Stage(stage())),
            SourceDbImportError::Direct(SourceDbDirectError::Reader(SourceDbReaderError::Stage(stage()))),
            SourceDbImportError::PhysicalPublication(SourceDbPhysicalPublicationError::Pack(pack())),
            SourceDbImportError::PhysicalPublication(SourceDbPhysicalPublicationError::Stage(stage())),
            SourceDbImportError::PhysicalPublication(SourceDbPhysicalPublicationError::Fragment(
                SourceDbPhysicalFragmentError::Pack(pack()),
            )),
            SourceDbImportError::PhysicalPublication(SourceDbPhysicalPublicationError::Fragment(
                SourceDbPhysicalFragmentError::Stage(stage()),
            )),
            SourceDbImportError::Store(StoreError::SourceDbProjectionState(state())),
            SourceDbImportError::Direct(SourceDbDirectError::Store(StoreError::SourceDbProjectionState(state()))),
            SourceDbImportError::PhysicalPublication(SourceDbPhysicalPublicationError::Store(
                StoreError::PhysicalV3Pack(pack()),
            )),
            SourceDbImportError::Fragments(SourceDbFragmentError::Stage(stage())),
            SourceDbImportError::Fragments(SourceDbFragmentError::ProjectionState(state())),
            SourceDbImportError::Direct(SourceDbDirectError::Fragment(SourceDbFragmentError::Pack(pack()))),
            SourceDbImportError::Direct(SourceDbDirectError::Fragment(SourceDbFragmentError::Stage(stage()))),
            SourceDbImportError::Direct(SourceDbDirectError::Fragment(SourceDbFragmentError::ProjectionState(state()))),
            SourceDbImportError::ProjectionState(state()),
            SourceDbImportError::Direct(SourceDbDirectError::ProjectionState(state())),
        ] {
            assert!(super::import_short_of_room(&error), "{error}");
            assert_eq!(
                history_refresh_refusal(&error),
                (HistoryRefreshOutcome::NeedsAttention, HistoryRefreshReason::InsufficientFreeSpace),
                "{error}"
            );
        }
        // Capacity, generic I/O and fragment failures do not prove a short volume.
        for error in [
            SourceDbImportError::Pack(ProjectionPackError::CapacityOverflow),
            SourceDbImportError::Store(StoreError::WriteRefused("fixture")),
            SourceDbImportError::Fragments(SourceDbFragmentError::Stage(SourceDbStageError::Durability(
                io::Error::other("fixture"),
            ))),
            SourceDbImportError::Direct(SourceDbDirectError::Fragment(SourceDbFragmentError::Pack(
                ProjectionPackError::InstalledThenFailed {
                    path: "fixture".into(),
                    sha256: tesatlas_hub::protocol::Sha256Digest::from_bytes([0; 32]),
                    source: Box::new(ProjectionPackError::Durability(io::Error::other("fixture"))),
                },
            ))),
            SourceDbImportError::Fragments(SourceDbFragmentError::ProjectionState(
                SourceDbProjectionStateError::StateCapacityOverflow,
            )),
        ] {
            assert!(!super::import_short_of_room(&error), "{error}");
            assert_eq!(history_refresh_refusal(&error).1, HistoryRefreshReason::ImportFailed, "{error}");
        }
    }

    #[test]
    fn a_working_file_limit_is_told_apart_from_a_full_disk() {
        use tesatlas_hub::{
            db::StoreError,
            import_projection_state::SourceDbProjectionStateError,
            runtime::history_refresh::HistoryRefreshReason,
            source_db_direct::SourceDbDirectError,
        };
        for state in [
            || SourceDbProjectionStateError::StateFileLimitExceeded { maximum: 1 },
            || SourceDbProjectionStateError::ChangedPayloadLimitExceeded { maximum: 1 },
        ] {
            for error in [
                SourceDbImportError::ProjectionState(state()),
                SourceDbImportError::Direct(SourceDbDirectError::ProjectionState(state())),
                SourceDbImportError::Direct(SourceDbDirectError::Store(StoreError::SourceDbProjectionState(state()))),
            ] {
                assert_eq!(
                    history_refresh_refusal(&error),
                    (HistoryRefreshOutcome::NeedsAttention, HistoryRefreshReason::WorkingFileLimit),
                    "{error}"
                );
            }
        }
    }

    #[test]
    fn every_bounded_refresh_refusal_names_its_reason() {
        use tesatlas_hub::{
            runtime::history_refresh::HistoryRefreshReason,
            source_db_direct::{HistoryRefreshLimit, SourceDbDirectError},
            source_db_schema::SchemaCompatibilityError,
        };
        for (limit, reason) in [
            (HistoryRefreshLimit::DifferentHistory, HistoryRefreshReason::DifferentHistory),
            (HistoryRefreshLimit::NoStoredCheckpoint, HistoryRefreshReason::NoStoredCheckpoint),
            (HistoryRefreshLimit::CheckpointUnavailable, HistoryRefreshReason::CheckpointUnavailable),
            (HistoryRefreshLimit::HistoryTooLarge, HistoryRefreshReason::HistoryTooLarge),
            (HistoryRefreshLimit::TooManyChanges, HistoryRefreshReason::TooManyChanges),
            (HistoryRefreshLimit::BasisChanged, HistoryRefreshReason::BasisChanged),
        ] {
            assert_eq!(
                history_refresh_refusal(&SourceDbImportError::Direct(
                    SourceDbDirectError::HistoryCheckpointRequired(limit)
                )),
                (HistoryRefreshOutcome::NeedsAttention, reason)
            );
        }
        assert_eq!(
            history_refresh_refusal(&SourceDbImportError::HistoryRefreshTimedOut),
            (HistoryRefreshOutcome::NeedsAttention, HistoryRefreshReason::RefreshTimedOut)
        );
        assert_eq!(
            history_refresh_refusal(&SourceDbImportError::Reader(SourceDbReaderError::SourceTlsDeclined)),
            (HistoryRefreshOutcome::NeedsAttention, HistoryRefreshReason::SourceTlsDeclined)
        );
        // A recorder release before or after the one this build reads.
        for error in [
            SchemaCompatibilityError::LegacyMigration { found: 1, minimum: 2 },
            SchemaCompatibilityError::UnreviewedMigration { found: 2, maximum: 1 },
        ] {
            let refusal = history_refresh_refusal(&SourceDbImportError::Reader(SourceDbReaderError::Schema(error)));
            assert_eq!(refusal, (HistoryRefreshOutcome::NeedsAttention, HistoryRefreshReason::SourceSchemaUnsupported));
            assert!(tesatlas_hub::runtime::telemetry::KNOWN_CODES.contains(&refusal.1.as_str()));
        }
        assert_eq!(
            history_refresh_refusal(&SourceDbImportError::InvalidSelectedCarId),
            (HistoryRefreshOutcome::NeedsAttention, HistoryRefreshReason::ImportFailed)
        );
    }
}
