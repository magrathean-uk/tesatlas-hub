// SPDX-License-Identifier: AGPL-3.0-only

// The whole life of `serve`: its admission, the parts it starts in order, the
// listener they run beside, and their stop within one shutdown budget.

/// What a started Serve runs beside its listener. The fields are in the
/// reverse of their start order, so that a Serve dropped without
/// [`stop_serve`] ends the part it started last first.
#[cfg(unix)]
struct RunningServe {
    channel: operator::channel::ChannelServer,
    supervisor: operator::authority::SupervisorThread,
    repair_schedule: std::sync::Arc<tesatlas_hub::runtime::broken_drive_repair::RepairScheduler>,
    backup_schedule: std::sync::Arc<tesatlas_hub::runtime::backup_schedule::BackupScheduler>,
    authority: std::sync::Arc<tesatlas_hub::collection::window::WindowController>,
    diagnostics_worker: std::sync::Arc<tesatlas_hub::runtime::shutdown::TrackedWorker>,
    shutdown_budget: std::sync::Arc<ShutdownBudget>,
}

/// Runs `serve` on the opened store until it is stopped or its admission ends.
#[cfg(unix)]
async fn run_serve(
    store: HubStore,
    config: HubConfig,
    config_sha256: tesatlas_hub::protocol::Sha256Digest,
    config_path: &Path,
    admission: Option<std::sync::Arc<AdmittedUserHub>>,
    serve_start: Option<StartPhases>,
    catalogue_checkpoint: &mut CatalogueCheckpointGuard,
) -> Result<(), Box<dyn std::error::Error>> {
    #[allow(unused_mut)]
    let mut phases = serve_start.ok_or("Serve reached runtime without its start phases")?;
    // One idle connection keeps the catalogue's shared memory
    // mapped for the start and the life of Serve, so every later
    // open of this process reuses it rather than truncating and
    // rebuilding it (M08-T32, guest run P6j).
    let catalogue_hold = store.hold_catalogue()?;
    // The owner's hand-back: a start that does not collect
    // always-on ends the store's recording, a history-only
    // Hub's too (it starts no window controller), so its
    // history refresh imports the source again.
    operator::authority::require_recorder_handback_at_start(&config)?;
    if config.is_history_only() {
        let admission = admission.ok_or("Serve reached runtime without user admission")?;
        let budget = tesatlas_hub::runtime::shutdown::ShutdownBudget::process();
        let outcome = run_history_only_service(
            store, &config, config_sha256, admission, std::sync::Arc::clone(&budget),
        ).await;
        drop(catalogue_hold);
        let checkpointed = catalogue_checkpoint.finish_within(&budget);
        outcome?;
        if !checkpointed? {
            return Err("history-only Hub final checkpoint did not finish".into());
        }
        return Ok(());
    }
    #[cfg(target_os = "macos")]
    let (summary_now_ms, admitted_idle) = {
        store.checkpoint_catalogue_for_immutable_read()?;
        phases.phase("wal_checkpoint");
        let development_mode =
            tesatlas_hub::macos_launch_agent::development_serve_mode(
                tesatlas_hub::platform::name_migration::env::var_os(
                    tesatlas_hub::macos_launch_agent::DEVELOPMENT_SERVE_ENV,
                )
                .as_deref(),
                tesatlas_hub::platform::name_migration::env::var_os(
                    tesatlas_hub::macos_launch_agent::DEVELOPMENT_SERVE_MODE_ENV,
                )
                .as_deref(),
            )?;
        // M02-T21: whether the production admission starts this
        // Hub idle (never configured).
        let admitted_idle = development_mode.is_none()
            && tesatlas_hub::macos_launch_agent::hub_is_never_configured(&config)?;
        tesatlas_hub::macos_launch_agent::preflight_hub_for_serve(
            &config,
            development_mode,
        )?;
        // A Hub the full production admission passed is set up:
        // recorded outside its catalogue (DEC-116, finding 2).
        if development_mode.is_none() && !admitted_idle {
            tesatlas_hub::storage::setup_marker::record(
                &config.data_dir,
                store.installation_id()?,
            )?;
        }
        // The Fixture mode serves the fixture's own measurement
        // time (C6 R28 (c)); every other mode keeps the system clock.
        let summary_now_ms = tesatlas_hub::macos_launch_agent::fixture_summary_now_ms(
            development_mode,
            &config.data_dir,
        )?;
        phases.phase("admission");
        (summary_now_ms, admitted_idle)
    };
    #[cfg(not(target_os = "macos"))]
    let (summary_now_ms, admitted_idle): (Option<i64>, bool) = (None, false);
    // A test build's journey doubles put the stream double in the
    // served configuration (test builds only).
    #[cfg(feature = "journey-doubles")]
    let config = {
        let mut config = config;
        if let Some(doubles) = journey_doubles::active()? {
            doubles.apply(&mut config);
        }
        config
    };
    let admission =
        admission.ok_or("Serve reached runtime without user admission")?;
    admission.assert_sensitive_access()?;
    use tokio::signal::unix::{SignalKind, signal};
    let mut sigterm = signal(SignalKind::terminate())?;

    let (running, recovery, on_listening) =
        start_serve(&store, &config, config_path, &admission, phases, admitted_idle)?;
    let shutdown_budget = std::sync::Arc::clone(&running.shutdown_budget);
    let stop_supervisor = running.supervisor.stopper();
    let quiesce_backup = std::sync::Arc::clone(&running.backup_schedule);
    let quiesce_repair = std::sync::Arc::clone(&running.repair_schedule);
    let recovery_stop = if recovery.pending() {
        tracing::warn!(
            "this Hub's signed data has no cursor key; the API starts after restore-recovery-credentials"
        );
        tokio::select! {
            () = recovery.restored() => None,
            error = admission.wait_until_invalid() => {
                Some(Err(std::io::Error::other(error)))
            }
            _ = tokio::signal::ctrl_c() => Some(Ok(())),
            _ = sigterm.recv() => Some(Ok(())),
        }
    } else {
        None
    };
    if recovery_stop.is_some() {
        shutdown_budget.begin();
        quiesce_backup.request_stop();
        quiesce_repair.request_stop();
        stop_supervisor(&shutdown_budget);
    }
    let control_budget = std::sync::Arc::clone(&shutdown_budget);
    let server_config = config;
    let server_admission = std::sync::Arc::clone(&admission);
    let control_admission = std::sync::Arc::clone(&admission);
    let serve_result = if let Some(stopped) = recovery_stop {
        stopped
    } else {
        run_macos_serve_supervisor_within(
            std::sync::Arc::clone(&shutdown_budget),
            false,
            |_ready, _shutdown| async { Ok(()) },
            move |cursor_key, shutdown| async move {
                server::serve_for_admitted_user_at(
                    store,
                    &server_config,
                    config_sha256,
                    server_admission,
                    cursor_key,
                    summary_now_ms,
                    Some(on_listening),
                    async move {
                        let _ = shutdown.await;
                    },
                )
                .await
            },
            async move {
                let control = tokio::select! {
                    error = control_admission.wait_until_invalid() => {
                        MacServeControl::AdmissionInvalidated(std::io::Error::other(error))
                    }
                    _ = tokio::signal::ctrl_c() => MacServeControl::Shutdown,
                    _ = sigterm.recv() => MacServeControl::Shutdown,
                };
                // Accept the stop: operator admission closes
                // (the budget is stopping), new backups are
                // refused and the window supervisor stops its
                // collector, all before the listener drains.
                control_budget.begin();
                quiesce_backup.request_stop();
                quiesce_repair.request_stop();
                stop_supervisor(&control_budget);
                control
            },
        )
        .await
    };
    stop_serve(running, catalogue_hold, catalogue_checkpoint, serve_result).await
}

/// Starts everything Serve runs beside its listener, in order. Also returns
/// the recovery the listener waits for, and what runs once it is bound.
#[cfg(unix)]
fn start_serve(
    store: &HubStore,
    config: &HubConfig,
    config_path: &Path,
    admission: &std::sync::Arc<AdmittedUserHub>,
    mut phases: StartPhases,
    admitted_idle: bool,
) -> Result<
    (
        RunningServe,
        std::sync::Arc<operator::authority::RecoveryGate>,
        server::ListeningHook,
    ),
    Box<dyn std::error::Error>,
> {
    // The service holds the window authority: one controller on
    // the process-wide egress gate. The collector runs only inside
    // an Open window, under the supervisor; the API is served
    // whatever the collector does (design 2.8, ruling R5). Its
    // credential status is read once the listener is bound, and
    // the collector is held until then (M08-T32).
    // Issue #51: after the listener is bound, one tracked worker
    // logs the inventory and then reconciles the pack store in
    // the background (orphan final names, missing or damaged
    // objects). It then stays to free the packs of expired heads.
    // Starting it never waits for it, and the service stop
    // cancels and joins it within the shutdown budget.
    let diagnostics_worker = std::sync::Arc::new(
        tesatlas_hub::runtime::shutdown::TrackedWorker::new("pack reconciliation"),
    );
    // A data-only restore leaves signed data without its cursor
    // key: the service then waits in its recovery state, before
    // the API could create a new key, until the operator's
    // restore-recovery-credentials restores it (review finding 2).
    let recovery = operator::authority::RecoveryGate::new(
        operator::authority::credential_recovery_pending(&config.data_dir),
    );
    let (authority, resumed) = if config.collector.mode
        == tesatlas_hub::config::CollectionMode::AlwaysOn
    {
        // Always-on collection (non-macOS builds; the
        // configuration refuses it on macOS): no window authority
        // is needed, the collector runs from service start.
        (
            operator::authority::start_always_on_authority(&config.data_dir)?,
            None,
        )
    } else {
        let (authority, resumed) =
            start_window_authority(&config.data_dir, &operator_home()?)?;
        (authority, Some(resumed))
    };
    tracing::info!(
        collection_mode = config.collector.mode.code(),
        window = ?authority.status().phase,
        resumed = ?resumed,
        provider = ?config.collector.provider,
        interval_seconds = config.collector.interval_seconds,
        bind = %config.bind,
        source_db_current_enabled = config.import_source.current.is_some(),
        "Hub serve starting"
    );
    // Repair passes and backups take turns (REV-CX-T28).
    let maintenance =
        tesatlas_hub::runtime::broken_drive_repair::MaintenanceExclusion::default();
    let backup_schedule =
        start_backup_schedule(config, store, &recovery, &maintenance)?;
    let repair_schedule = start_repair_schedule(
        config,
        store,
        &authority,
        &maintenance,
        &recovery,
    )?;
    let collector_slot = ServiceCollectorSlot::new(
        tokio::runtime::Handle::current(),
        store.clone(),
        config.clone(),
        std::sync::Arc::clone(admission),
        std::sync::Arc::clone(&recovery),
    )
    .held_until_status_known();
    let supervisor = operator::authority::SupervisorThread::spawn(
        std::sync::Arc::clone(&authority),
        collector_slot.clone(),
    )?;
    let held_collector = collector_slot.clone();
    let collector_status_kick = supervisor.reload_kicker();
    // One shutdown budget for the whole stop (issue #38): it
    // starts on the first accepted stop, during the recovery
    // wait too, and every stage below takes from it. Accepting
    // the stop closes operator admission at once.
    let shutdown_budget = tesatlas_hub::runtime::shutdown::ShutdownBudget::process();
    let channel = operator::channel::ChannelServer::bind(
        &config.data_dir,
        std::sync::Arc::new(operator::authority::OperatorService::new(
            std::sync::Arc::clone(&authority),
            std::sync::Arc::new(HubServiceBackend {
                store: store.clone(),
                data_dir: config.data_dir.clone(),
                config: config.clone(),
                admission: std::sync::Arc::clone(admission),
                backup: std::sync::Arc::clone(&backup_schedule),
                repair: operator::authority::RepairControl::new(
                    store.clone(),
                    config.data_dir.clone(),
                    std::sync::Arc::clone(&repair_schedule),
                ),
                custody: tesatlas_hub::collection::window::CredentialCustody::process_wide().clone(),
                kick: supervisor.kicker(),
                reload_kick: supervisor.reload_kicker(),
                config_path: config_path.to_path_buf(),
                admitted_idle,
                collector: collector_slot,
                fleet_sign_in: Default::default(),
            }),
            supervisor.kicker(),
            window_trust_authority(authority.host_id())?,
            &config.data_dir,
        )
        .with_recovery(std::sync::Arc::clone(&recovery))
        .with_shutdown(std::sync::Arc::clone(&shutdown_budget))),
    )?;
    phases.phase("operator_channel");
    // Once the listener is bound and accepting, on a blocking
    // task, never delaying serving: the collector's credential
    // status, which then releases the held collector, and the
    // runtime inventory, which counts every observation and pack
    // reference, so its cost grows with the store (M08-T22).
    let on_listening: server::ListeningHook = {
        let store = store.clone();
        let config = config.clone();
        let worker = std::sync::Arc::clone(&diagnostics_worker);
        let repair_ready = std::sync::Arc::clone(&repair_schedule);
        Box::new(move || {
            phases.phase("bind");
            // Repairs start only once the API is served.
            repair_ready.mark_ready();
            drop(tokio::task::spawn_blocking(move || {
                match collector_can_start(&store, &config) {
                    Ok(collector_ready) => {
                        phases.phase("credential_status");
                        tracing::info!(collector_ready, "collector credential status read");
                        if collector_ready {
                            // Once per start: a clamped stream
                            // timeout or an ignored key (C3 R21).
                            config.collector.log_start_notices();
                        }
                    }
                    Err(error) => {
                        phases.phase("credential_status");
                        tracing::warn!(%error, "collector credential status unavailable; each collector start reads it again");
                    }
                }
                // Each collector start reads the status again
                // itself; the hold only kept that read behind the
                // listener.
                held_collector.status_known();
                collector_status_kick();
                let started = worker.start(move |cancelled| {
                    log_runtime_inventory(&store, &config);
                    if !cancelled() {
                        log_pack_reconciliation(&store, cancelled);
                    }
                    run_storage_reclaim(
                        &store, STORAGE_RECLAIM_POLL, STORAGE_RECLAIM_SWEEP, cancelled,
                    );
                });
                if let Err(error) = started {
                    tracing::warn!(%error, "pack reconciliation did not start");
                }
            }));
        })
    };
    Ok((
        RunningServe {
            channel,
            supervisor,
            repair_schedule,
            backup_schedule,
            authority,
            diagnostics_worker,
            shutdown_budget,
        },
        recovery,
        on_listening,
    ))
}

/// Stops what [`start_serve`] started and reports how Serve ended.
#[cfg(unix)]
async fn stop_serve(
    running: RunningServe,
    catalogue_hold: tesatlas_hub::db::CatalogueHold,
    catalogue_checkpoint: &mut CatalogueCheckpointGuard,
    serve_result: std::io::Result<()>,
) -> Result<(), Box<dyn std::error::Error>> {
    let RunningServe {
        channel,
        supervisor,
        repair_schedule,
        backup_schedule,
        authority,
        diagnostics_worker,
        shutdown_budget,
    } = running;
    // The operator channel, the backup schedule and the window
    // supervisor (with its collector and handback publications)
    // stop together, each within what is left of the budget.
    shutdown_budget.begin();
    backup_schedule.request_stop();
    repair_schedule.request_stop();
    diagnostics_worker.request_stop();
    let backup_budget = std::sync::Arc::clone(&shutdown_budget);
    let supervisor_budget = std::sync::Arc::clone(&shutdown_budget);
    let diagnostics_budget = std::sync::Arc::clone(&shutdown_budget);
    let repair_budget = std::sync::Arc::clone(&shutdown_budget);
    let (channel_stop, backup_stop, supervisor_stop, diagnostics_stop, repair_stop) = tokio::join!(
        tokio::task::spawn_blocking(move || drop(channel)),
        tokio::task::spawn_blocking(move || backup_schedule.stop_within(&backup_budget)),
        tokio::task::spawn_blocking(move || supervisor.stop_within(&supervisor_budget)),
        tokio::task::spawn_blocking(move || diagnostics_worker.stop_within(&diagnostics_budget)),
        tokio::task::spawn_blocking(move || repair_schedule.stop_within(&repair_budget)),
    );
    drop(authority);
    drop(catalogue_hold);
    let mut cleanup_errors = Vec::new();
    if let Err(error) = channel_stop {
        cleanup_errors.push(format!("operator channel stop failed: {error}"));
    }
    for stop in [backup_stop, supervisor_stop, diagnostics_stop, repair_stop] {
        match stop {
            Ok(Ok(())) => {}
            Ok(Err(timeout)) => cleanup_errors.push(timeout.to_string()),
            Err(error) => cleanup_errors.push(format!("a shutdown stage failed: {error}")),
        }
    }
    for error in &cleanup_errors {
        tracing::warn!(%error, "Hub serve shutdown stage");
    }
    // The final checkpoint runs only with budget left; the stop
    // is reported clean only after it succeeded.
    let checkpointed = catalogue_checkpoint.finish_within(&shutdown_budget);
    match (&serve_result, cleanup_errors.is_empty(), &checkpointed) {
        (Ok(()), true, Ok(true)) => tracing::info!("Hub serve stopped cleanly"),
        (Err(error), _, _) => tracing::error!(%error, "Hub serve stopped unexpectedly"),
        (Ok(()), _, Err(error)) => {
            tracing::error!(%error, "Hub serve stopped; the final checkpoint failed")
        }
        (Ok(()), _, _) => tracing::warn!(
            "Hub serve stopped within its shutdown budget, not cleanly; the store recovers at its next open"
        ),
    }
    serve_result?;
    checkpointed?;
    if !cleanup_errors.is_empty() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::TimedOut,
            cleanup_errors.join("; "),
        )
        .into());
    }
    Ok(())
}
