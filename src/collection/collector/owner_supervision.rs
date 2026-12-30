// SPDX-License-Identifier: AGPL-3.0-only

/// Collection starts only inside an Open collection window (M04-T01). Before its
/// first store read or write, credential step or send, a run asks the window's
/// egress gate, the one authority every Tesla send asks: a closed window, a deadline
/// already passed or a parked provider refuses the start, so no lease is taken, no
/// gap, account or vehicle row is written and nothing is sent. The permit granted is
/// a stream permit, which the run holds for its whole life ([`WindowAuthority`]): the
/// window's close cancels it, and its absolute deadlines end it across a host sleep.
/// `endpoint` only selects the gate a test routed; production always asks the
/// process-wide gate.
fn require_open_collection_window(
    endpoint: &str,
    provider: crate::fleet_api::egress::Provider,
) -> Result<crate::fleet_api::egress::SendPermit, CollectorError> {
    crate::fleet_api::egress::ask(
        endpoint,
        provider,
        crate::fleet_api::egress::PermitKind::Stream,
    )
    .map_err(|refusal| {
        tracing::warn!(
            target: "collector.decision",
            code = refusal.code(),
            "collector start refused: the collection window is not open"
        );
        CollectorError::CollectionWindowClosed(refusal.code())
    })
}

/// [`require_open_collection_window`] for an admitted entry, before its credential
/// unit, vault or cursor key exists: the configured provider's gate is asked, and a
/// test routes it through the configured stream endpoint.
#[cfg(unix)]
fn require_open_collection_window_for(
    config: &HubConfig,
) -> Result<crate::fleet_api::egress::SendPermit, CollectorError> {
    if config.collector.provider == CollectorProvider::Fleet {
        return require_open_collection_window(
            crate::fleet_api::FleetRegion::NorthAmericaAndAsiaPacific.base_url(),
            crate::fleet_api::egress::Provider::Fleet,
        );
    }
    let endpoint = config
        .collector
        .stream_endpoint(StreamRegion::Global)
        .unwrap_or_else(|_| streaming_endpoint(StreamRegion::Global).to_owned());
    require_open_collection_window(&endpoint, crate::fleet_api::egress::Provider::Legacy)
}

/// Runs the orderly stop's `work` while the run's shutdown signal is still watched
/// (STREAM-STOP-ALLOWANCE; review REV-CX-SSA, finding 1): a run that another branch
/// ended first (its window closed, say), even with the signal ready as well, still
/// takes the signal's grant, which `grant` follows from then on. The signal is polled
/// ahead of the work, so a grant that is ready bounds the work's first check.
async fn watch_stop_grant<F, W>(
    work: W,
    mut shutdown: std::pin::Pin<&mut F>,
    seen: &mut bool,
    grant: &StopGrant,
) -> W::Output
where
    F: Future,
    F::Output: StopAllowance,
    W: Future,
{
    tokio::pin!(work);
    loop {
        tokio::select! {
            biased;
            allowance = shutdown.as_mut(), if !*seen => {
                *seen = true;
                grant.follow(allowance.into_grant());
            }
            done = &mut work => return done,
        }
    }
}

async fn run_supervised_with_access<F>(
    store: &HubStore,
    config: &HubConfig,
    cadence: CollectorCadence,
    client: OwnerApi,
    auth: CollectionAuth,
    stream_endpoint: String,
    cursor_key: CursorKey,
    ready: Option<oneshot::Sender<CursorKey>>,
    write_guard: RunWriteGuard,
    shutdown: F,
) -> Result<(), CollectorError>
where
    F: Future,
    F::Output: StopAllowance,
{
    // Nothing of the run happens outside an Open window (M04-T01): this is its first
    // step, before the credential unit is touched or the store read. The run holds
    // the window from here to its end: every write boundary and every lease renewal
    // re-checks it, and the run ends when it ends (review round 2, finding 2).
    // The window's grant sequence is read before and after the permit (M04-T11):
    // equal reads name the window the permit belongs to, whose intake latencies the
    // run records.
    let window_seq = intake_window_seq();
    write_guard.window().hold(require_open_collection_window(
        &stream_endpoint,
        crate::fleet_api::egress::Provider::Legacy,
    )?);
    if let Some(seq) = window_seq.filter(|seq| intake_window_seq() == Some(*seq)) {
        write_guard.hold_intake_window(seq);
    }
    let window = write_guard.window().clone();
    // The run's write guard exists before the credential unit and the cursor key (B2
    // fix round, P3b fix 3, R-P3bF3-1): the entry point made it, and it has been
    // consulted at every write since. The renewal revalidates the retained admission
    // before every write (R47, B2 clarification 3) and, after a denial, writes nothing
    // more, and every store mutation of the run is preceded by the same guard.
    let runtime_admission = write_guard.admission.clone();
    let admission_fence = write_guard.fence.clone();
    // The credential unit shares the guard (B2 fix round, P3b fix 1, R-P3bF-1; fix 2):
    // every step by which it persists or writes refuses once the supervisor has
    // observed the loss, or the retained admission is gone now, even when the
    // admission passes again. It is shared before the start application below, which
    // may write the account's status row.
    let CollectionAuth::Legacy { manager, refresh, .. } = &auth;
    manager
        .lock()
        .await
        .share_loss_fence(write_guard.observer("credential"));
    require_supervised_vehicle_lineage(store)?;
    // The previous run's last heartbeat is the start of its downtime gap (C3 R8),
    // and this run's lease replaces it, so read it first.
    let previous_heartbeat_ms = store
        .supervised_collector_lease_status()?
        .map(|lease| lease.heartbeat_at_ms);
    write_guard.check("start-lease")?;
    let collector_lease = store
        .acquire_admitted_collector_lease(current_epoch_millis()?, runtime_admission.as_deref())?;
    // Prove identity before the start transaction can reset any refusal. The
    // lease guard remains the first start boundary, including on admission loss.
    write_guard.check("credential-identity")?;
    let credential_identity = manager.lock().await.collector_credential_identity()
        .map_err(CollectorError::from).map_err(normalize_sensitive_access_error)?;
    // C3 R7 step 1 and R8: reset a stored refusal when the mode or the
    // configuration changed, and close or record the downtime gap, before any
    // other start step.
    write_guard.check("start-run")?;
    #[cfg(target_os = "linux")]
    let recording_store =
        store.for_recording_run(config.collector.mode == crate::config::CollectionMode::AlwaysOn);
    #[cfg(target_os = "linux")]
    let store = &recording_store;
    let collector_start = start_collector_run_with_identity(
        store,
        config,
        &cadence,
        &stream_endpoint,
        previous_heartbeat_ms,
        &credential_identity,
    )?;
    // C5 R57 step 6 and the B2 clarification: the credential unit was built before
    // this start path ran, so it is told here whether C3 reset a refusal and what
    // its account row holds now.
    let applied = {
        let mut manager = manager.lock().await;
        // C5 R33a: the unit's shutdown flag is held outside its lock, so the run can
        // raise it the moment its shutdown begins.
        refresh.register_shutdown(manager.shutdown_flag());
        manager.apply_collector_start(&collector_start.credential_view())
    };
    let (mut workers, collector_state, mut startup_result) =
        RunWorkers::start(store, config, collector_lease, &cursor_key, &write_guard).await;
    let terrain_wake = workers.terrain.wake.clone();
    // A unit that could not finish its start ends the run here, through the
    // ordinary stop, which releases the lease.
    if startup_result.is_ok() {
        startup_result = applied.map_err(CollectorError::from);
    }
    if startup_result.is_ok() && workers.heartbeat_task.is_finished() {
        startup_result = Err(CollectorError::SupervisedHeartbeatTask);
    }
    if startup_result.is_ok() {
        startup_result = assert_runtime_sensitive_access(runtime_admission.as_deref());
    }
    if startup_result.is_ok()
        && let CollectionAuth::Legacy { manager, .. } = &auth
    {
        startup_result = manager
            .lock()
            .await
            .assert_sensitive_access()
            .map_err(CollectorError::from)
            .map_err(normalize_sensitive_access_error);
    }
    if startup_result.is_ok() {
        startup_result = workers.terrain.start();
    }
    // C5 R26: no token request is sent at start. An imported pair is refreshed
    // when the first Owner API request or stream admission needs a token, so a
    // collector that C3 has stopped sends none at all.
    if startup_result.is_ok() {
        startup_result = workers.check_running();
    }
    if startup_result.is_ok() {
        startup_result = assert_runtime_sensitive_access(runtime_admission.as_deref());
    }
    if startup_result.is_ok()
        && let CollectionAuth::Legacy { manager, .. } = &auth
    {
        startup_result = manager
            .lock()
            .await
            .assert_sensitive_access()
            .map_err(CollectorError::from)
            .map_err(normalize_sensitive_access_error);
    }
    let resident_control_socket = if startup_result.is_ok()
        && matches!(&auth, CollectionAuth::Legacy { allow_refresh: true, .. })
    {
        ResidentControlSocket::bind_for_run(&config.data_dir)
    } else {
        None
    };
    if startup_result.is_ok()
        && let Some(ready) = ready
    {
        startup_result = ready
            .send(cursor_key.clone())
            .map_err(|_| CollectorError::SupervisedStartupReadyDropped);
    }
    let mut scheduler =
        VehicleScheduler::new_for_mode(cadence, collector_start.mode, Instant::now());
    scheduler.continuous_recording =
        config.collector.mode == crate::config::CollectionMode::AlwaysOn;
    scheduler.fast_charge_default = config.collector.fast_charge_default;
    scheduler.guard_writes_with(write_guard.clone());
    // C3 R2: every read of time in the loop goes through the scheduler's clock.
    let clock = Arc::clone(&scheduler.clock);
    scheduler.load(&collector_start.snapshot, clock.mono_now());
    // C3 R25: the Owner-wire requests are counted by category, never billed.
    let ledger = scheduler.request_ledger();
    // C3 R28: Legacy has the Tesla stream; Provider has a stream only when the
    // owner configured its URL (a provider must not be sent to Tesla's host);
    // Fleet polling has none and never reaches this loop.
    scheduler.set_stream_delivery(
        collector_start.mode == crate::config::CollectorMode::Legacy
            || config.collector.stream_endpoint_override.is_some(),
    );
    let mut identities = IdentityCache::default();
    let mut next_status_refresh = clock.mono_now();
    // The owner's unapplied actions, read at each settings refresh and applied in
    // the next tick (C3 R65).
    let mut owner_actions: Vec<OwnerActionRow> = Vec::new();
    let mut streams = Vec::new();
    // What the drains made while Owner API or credential work waited found, settled
    // at the loop's next drain (C3 R11, C4 R56 g).
    let mut pending_drain = StreamDrainResult::default();
    // The previous drain's instant, shared by every wait of the loop (C3 R2, R11).
    let mut drain_budget = DrainBudget::new(Instant::now());
    // Every drain of the run writes its frames only while the guard allows.
    drain_budget.guard_writes_with(write_guard.clone());
    // C5 R43: the account is stopped for good until the owner acts (a sign-out
    // or a configuration error); the loop then sends nothing. A stream rejection
    // is never a stop by itself: the credential unit confirms it first (R40).
    let mut logical_legacy_sign_out = false;
    let mut stream_projection_car_ids = HashMap::new();
    let mut next_stream_export_replay = Instant::now();
    let mut next_enrichment = None;

    // The time the supervisor grants the stop (STREAM-STOP-ALLOWANCE): the grant the
    // shutdown signal carries, followed from the moment the signal is read, whichever
    // branch ended the run; until then the collector's default. The signal stays
    // pinned for the whole run, so the orderly stop still reads it when another branch
    // ended the run first (review REV-CX-SSA, finding 1).
    let stop_grant = StopGrant::default();
    let mut shutdown_seen = false;
    tokio::pin!(shutdown);
    let (mut collection_result, heartbeat_finished, terrain_finished) = {
        let resident_control_loop = async {
            match resident_control_socket {
                Some(socket) => socket.serve_refusals().await,
                None => std::future::pending::<Result<(), CollectorError>>().await,
            }
        };
        tokio::pin!(resident_control_loop);
        let collection_loop = async {
            startup_result?;
            let mut vehicle_reader =
                store.configured_vehicle_reader(scheduler.is_direct_recorder());
            // What consecutive isolated wakes in a due batch may still wait, together.
            const WAKE_BATCH_WAIT: Duration = Duration::from_secs(2);
            let mut wake_wait_left = WAKE_BATCH_WAIT;
            'collection: loop {
                supervised_loop_iteration();
                // The test seam may hold the loop here, pending, so that another arm of
                // the supervisor's wait is the one that is ready.
                supervised_test_gate("iteration-top").await;
                let iteration_started = loop_now();
                // C5 R28, R39, R44a: a stopped or waiting credential unit reads the
                // stored generation every 60 s, and a unit with nothing to hand out
                // yet is asked to refresh now.
                // The refresh it may start can take tens of seconds; the stream
                // queues are drained meanwhile (C3 R11, C4 R56 g).
                let confirmations = StreamPump {
                    store,
                    streams: &mut streams,
                    projection_car_ids: &mut stream_projection_car_ids,
                    pending: &mut pending_drain,
                    budget: &mut drain_budget,
                }
                .while_waiting(&mut scheduler, async {
                    maintain_legacy_credential(&client, &auth).await;
                    // The confirmation count and answers are taken once, here, where
                    // waiting for the fuse is pumped too (a confirmation holds it for
                    // tens of seconds), and applied synchronously below.
                    take_confirmation_outcomes(&auth).await
                })
                .await?;
                count_confirmation_reads(confirmations.reads, &ledger);
                apply_confirmation_answers(
                    confirmations.answers,
                    &mut scheduler,
                    clock.mono_now(),
                );
                // C5 R43, R47, C3 R47, R48: the unit's stop or refusal, reached
                // outside any request, is the account's state within one iteration,
                // and a lifted stop collects again.
                let credential_stopped = apply_credential_state(
                    &auth,
                    &mut scheduler,
                    &collector_state,
                    clock.mono_now(),
                );
                if credential_stopped && !logical_legacy_sign_out {
                    vehicle_reader.release();
                    stop_all_streams_and_store(
                        store,
                        &mut scheduler,
                        &mut streams,
                        &mut stream_projection_car_ids,
                        &mut pending_drain,
                        &mut drain_budget,
                    )
                    .await?;
                }
                logical_legacy_sign_out = credential_stopped;
                if logical_legacy_sign_out {
                    // The process remains alive, and the credential unit
                    // authoritatively fences every later Owner/stream action. The
                    // account is in `CredentialStop` (C3 R47), which sends nothing
                    // but still goes round the loop's own work.
                    let wait = run_credential_stop_iteration(
                        store,
                        &mut scheduler,
                        &mut identities,
                        &cursor_key,
                        &terrain_wake,
                        cadence.offline_drive_timeout,
                        &mut next_status_refresh,
                        &mut owner_actions,
                        &auth,
                    )
                    .await?;
                    cadence_sleep(wait).await;
                    continue;
                }
                // Read on every pass, before anything of it can write: the store refuses
                // a row of a car the owner has just removed, which would end the run.
                let configured_vehicles = vehicle_reader.read()?;
                apply_settings_and_stop_streams(
                    store,
                    &mut scheduler,
                    &mut streams,
                    &configured_vehicles,
                    &mut stream_projection_car_ids,
                    &mut pending_drain,
                    &mut drain_budget,
                )
                .await?;
                let stream_drain = drain_streams_now(
                    &mut drain_budget,
                    &mut pending_drain,
                    store,
                    &mut scheduler,
                    &mut streams,
                    &mut stream_projection_car_ids,
                )
                .await?;
                // C3 R28, R36: a run that ended with an error leaves its runtime
                // behind until the loop removes it (its next run is spaced by the
                // scheduler), and the gates the drain's events asked to revoke are
                // revoked before anything is sent.
                for vehicle_id in &stream_drain.ended {
                    stop_vehicle_stream(
                        store,
                        &mut scheduler,
                        &mut streams,
                        *vehicle_id,
                        &mut stream_projection_car_ids,
                    )
                    .await?;
                }
                apply_gate_revocations(&mut scheduler, &streams);
                reconcile_streams(
                    store,
                    &mut scheduler,
                    &mut streams,
                    &auth,
                    &client,
                    cadence.stream_health_timeout,
                    &stream_endpoint,
                    &mut stream_projection_car_ids,
                    &mut pending_drain,
                    &mut drain_budget,
                )
                .await?;
                let transition = stream_drain.transition;
                let stream_confirmations = StreamPump {
                    store,
                    streams: &mut streams,
                    projection_car_ids: &mut stream_projection_car_ids,
                    pending: &mut pending_drain,
                    budget: &mut drain_budget,
                }
                .while_waiting(&mut scheduler, async {
                    refresh_after_stream_authentication_rejection(&client, &auth, transition)
                        .await?;
                    let outcomes = if transition == StreamAuthenticationTransition::Rejected {
                        Some(take_confirmation_outcomes(&auth).await)
                    } else {
                        None
                    };
                    Ok::<_, CollectorError>(outcomes)
                })
                .await??;
                if let Some(confirmations) = stream_confirmations {
                    // Apply the confirmation's wait before planning any more Owner requests.
                    count_confirmation_reads(confirmations.reads, &ledger);
                    apply_confirmation_answers(
                        confirmations.answers,
                        &mut scheduler,
                        clock.mono_now(),
                    );
                }
                if let Some(error) = stream_drain.terminal_error {
                    return Err(error);
                }
                if stream_drain.backlog && !scheduler.has_due_stream_fallback(clock.mono_now()) {
                    // Drain a noisy stream to below the bounded queue before
                    // beginning Owner API, projection, or enrichment work.
                    // A proven stream outage is the exception: its Owner API
                    // fallback must not starve behind the same backlog it is
                    // meant to cover.
                    tokio::task::yield_now().await;
                    continue;
                }
                // C3 R2: a host sleep is recorded as a gap and a backward wall step
                // is logged once, before this iteration plans anything.
                scheduler.observe_clock(clock.mono_now());
                refresh_status_inputs(
                    store,
                    &mut scheduler,
                    &mut next_status_refresh,
                    &mut owner_actions,
                );

                // One tick (C3 R5): the list, the targeted checks and the reads of
                // this iteration, committed in one transaction.
                let tick_now = clock.mono_now();
                if !scheduler.owner_work_due(None, tick_now) {
                    wake_wait_left = WAKE_BATCH_WAIT;
                }
                scheduler.begin_tick();
                // C3 R65: the owner's actions apply inside the tick, so the
                // transaction that stores their effects also marks them applied.
                if !owner_actions.is_empty() {
                    // An ordinary retry does not lift Owner API refused (M04-T01): the
                    // credential unit's refusal is left in place too, so nothing is
                    // sent. Only a fresh sign-in or a configuration change lifts it.
                    if !scheduler.owner_api_refused()
                        && owner_actions
                            .iter()
                            .any(|action| action.kind == OwnerActionKind::RetryCollection)
                    {
                        // A retry may start a refresh; the queues are drained
                        // meanwhile (C3 R11, C4 R56 g).
                        StreamPump {
                            store,
                            streams: &mut streams,
                            projection_car_ids: &mut stream_projection_car_ids,
                            pending: &mut pending_drain,
                            budget: &mut drain_budget,
                        }
                        .while_waiting(&mut scheduler, retry_legacy_credential(&auth))
                        .await?;
                    }
                    scheduler.apply_owner_actions(&owner_actions, tick_now);
                    owner_actions.clear();
                }
                let mut requests_sent = false;
                let mut signed_out = false;
                let mut isolated_wake = None;
                let tick_wrote: bool;
                let mut disconnect_after: Vec<VehicleId> = Vec::new();
                {
                    let mut run = TickRun {
                        scheduler: &mut scheduler,
                        identities: &mut identities,
                        commit: TickCommit {
                            store,
                            cursor_key: &cursor_key,
                            provider: CollectorProvider::Legacy,
                            offline_drive_timeout: cadence.offline_drive_timeout,
                        },
                        batch: TickBatch::default(),
                        terrain_wake: &terrain_wake,
                        any_wrote: false,
                    };
                    // C3 R40: a drive whose car has been silent for more than `T_gap`
                    // is closed by a Hub event in this tick's transaction, whatever
                    // the car's phase, hold, account state or wait.
                    plan_no_data_events(store, run.scheduler, &mut run.batch)?;
                    if run.scheduler.discovery_due(tick_now) {
                        requests_sent = true;
                        // C3 R48 (c): a plain 403 on the list asks for one refresh and
                        // resends the list once; a 403 to the resent list refuses.
                        // The probe of a refused account asks for no check of
                        // a plain 403. A 401 to it can still cause the
                        // credential unit's one forced refresh and resend.
                        let owner_wire = run.scheduler.mode.is_owner_wire()
                            && !run.scheduler.owner_api_refused();
                        let list_log = RequestLog::for_account(run.scheduler);
                        let list_started = list_log.clock.mono_now();
                        // C3 R11, C4 R56 g: the stream queues are drained while the
                        // list (and the refresh it may ask for) is pending.
                        let checked = list_with_stream_drain(
                            StreamPump {
                                store,
                                streams: &mut streams,
                                projection_car_ids: &mut stream_projection_car_ids,
                                pending: &mut pending_drain,
                                budget: &mut drain_budget,
                            },
                            &mut *run.scheduler,
                            &client,
                            &auth,
                            owner_wire,
                            &ledger,
                        )
                        .await?;
                        list_log.emit("list", RequestKind::List, list_started, &checked.result);
                        let refused_after_check = checked.refused_after_check;
                        if checked.sent {
                            run.scheduler.refusal_probe_sent(clock.mono_now());
                        }
                        match checked.result {
                            Ok(vehicles) => {
                                // The list is stored in this tick's transaction, and
                                // only when it differs from the last one stored
                                // (C3 R53, M04-T01): an unchanged poll writes nothing
                                // outside its tick.
                                run.batch.inventory = run.identities.inventory_to_store(&vehicles);
                                let vehicles = filter_configured_vehicles_with_identity(
                                    store,
                                    vehicles,
                                    &configured_vehicles,
                                    CollectorProvider::Legacy,
                                )?;
                                report_successful_owner_api_request(&collector_state);
                                let list_time = clock.mono_now();
                                let received_at_ms = clock.wall_now_ms()?;
                                let candidates =
                                    run.scheduler.accept_discovery(vehicles, list_time);
                                // Name the cars the list introduced, so their rows
                                // can be written in this tick.
                                disconnect_after.extend(
                                    run.scheduler
                                        .apply_control_settings(&configured_vehicles, list_time),
                                );
                                run.batch.admit_discoveries(
                                    candidates,
                                    received_at_ms,
                                    list_time,
                                );
                                run.batch.note_result(list_time);
                            }
                            Err(error) => {
                                if loses_sensitive_access(&error) {
                                    // The process is no longer the admitted Hub
                                    // instance (C3 R47, B2 clarification): not an
                                    // account state. The run ends at once, with no
                                    // stop, no `auth_terminal` gap and no further
                                    // collector write; the next admitted start
                                    // records the downtime (R8).
                                    report_terminal_auth_failure(&collector_state, &error);
                                    return Err(error);
                                }
                                report_terminal_auth_failure(&collector_state, &error);
                                if is_credential_stop(&error) {
                                    let stopped_at = run.scheduler.clock.mono_now();
                                    run.scheduler.enter_credential_stop(stopped_at);
                                    signed_out = true;
                                } else {
                                    let delay = if refused_after_check {
                                        run.scheduler.list_refused_after_check(clock.mono_now())
                                    } else {
                                        run.scheduler
                                            .discovery_failed_for_error(&error, clock.mono_now())
                                    };
                                    tracing::warn!(
                                        retry_seconds = delay.as_secs(),
                                        "Owner API discovery failed; backing off"
                                    );
                                }
                            }
                        }
                    }
                    if !signed_out {
                        let work_now = clock.mono_now();
                        let (checks, probes, due) = run
                            .scheduler
                            .due_owner_batch(work_now, &mut streams);
                        isolated_wake = run.scheduler.owner_isolated_in_flight
                            .filter(|id| due.contains(id));
                        requests_sent |=
                            !checks.is_empty() || !probes.is_empty() || !due.is_empty();
                        let client_ref = &client;
                        let auth_ref = &auth;
                        let ledger_ref = &ledger;
                        let mut requests: Vec<TickFuture<'_>> = Vec::new();
                        // C3 R25: the month rolls over before the tick counts anything.
                        run.scheduler.refresh_month(work_now);
                        for (vehicle_id, kind) in probes {
                            // C3 R25: a record probe is a `state` request, a read probe a
                            // `data` request.
                            let category = match kind {
                                ProbeKind::ServiceRecord => RequestCategory::State,
                                ProbeKind::Read => RequestCategory::Data,
                            };
                            let log = RequestLog::for_vehicle(run.scheduler);
                            // C5 R39, Codex R08: the credential unit decides at the
                            // request's own start whether it may go, and the request is
                            // counted when it is really sent. A wait or a stop leaves it
                            // unsent, uncounted and still due, with no failure.
                            requests.push(Box::pin(logged_request(log, async move {
                                let accounting = Some(RequestAccounting {
                                    ledger: ledger_ref,
                                    category,
                                });
                                let result = match kind {
                                    // The record probe is non-waking: it asks only
                                    // whether the car is in service (R52).
                                    ProbeKind::ServiceRecord => vehicle_probe_counted(
                                        client_ref, auth_ref, vehicle_id, accounting,
                                    )
                                    .await
                                    .map(TickPayload::InService),
                                    // A paused car's probe is a read, sent only while
                                    // the car is listed online (R51).
                                    ProbeKind::Read => vehicle_data_counted(
                                        client_ref, auth_ref, vehicle_id, None, accounting,
                                    )
                                    .await
                                    .map(TickPayload::Data),
                                };
                                (TickKey::Probe(vehicle_id, kind), result)
                            })));
                        }
                        for vehicle_id in checks {
                            // C3 R25: a targeted record check is a `state` request.
                            let log = RequestLog::for_vehicle(run.scheduler);
                            requests.push(Box::pin(logged_request(log, async move {
                                let result = vehicle_state_counted(
                                    client_ref,
                                    auth_ref,
                                    vehicle_id,
                                    Some(RequestAccounting {
                                        ledger: ledger_ref,
                                        category: RequestCategory::State,
                                    }),
                                )
                                .await
                                .map(TickPayload::State);
                                (TickKey::Check(vehicle_id), result)
                            })));
                        }
                        apply_gate_revocations(run.scheduler, &streams);
                        for vehicle_id in due {
                            // C3 R36: a read made due by stream evidence while the
                            // car is Suspended rests on the live stream: the car's
                            // gate goes to the read, which checks `is_confirmed()` at
                            // send time. A gated read of a car whose stream is gone
                            // has no gate to confirm it and is not sent.
                            let gated = run.scheduler.requires_live_stream_power_gate(vehicle_id);
                            let power_gate = if gated {
                                streams
                                    .iter()
                                    .find(|stream| stream.vehicle_id == vehicle_id)
                                    .map(|stream| Arc::clone(&stream.power_gate))
                            } else {
                                None
                            };
                            requests.push(owner_read_future(
                                run.scheduler,
                                vehicle_id,
                                gated,
                                power_gate,
                                client_ref,
                                auth_ref,
                                ledger_ref,
                            ));
                        }
                        // The result handler revokes gates through these handles, so
                        // the queues can be lent to the pump while requests are
                        // pending (C3 R11, C4 R56 g).
                        let gates = stream_gates(&streams);
                        let flow = drive_requests(
                            &mut run,
                            requests,
                            Some(StreamPump {
                                store,
                                streams: &mut streams,
                                projection_car_ids: &mut stream_projection_car_ids,
                                pending: &mut pending_drain,
                                budget: &mut drain_budget,
                            }),
                            |run: &mut TickRun<'_>, key, result, now| {
                                match (key, result) {
                                    (TickKey::Check(vehicle_id), Ok(TickPayload::State(state))) => {
                                        report_successful_owner_api_request(&collector_state);
                                        let received_at_ms = clock.wall_now_ms()?;
                                        let candidates = run
                                            .scheduler
                                            .accept_vehicle_state(vehicle_id, state, now);
                                        if !candidates.is_empty() {
                                            run.batch.admit_discoveries(
                                                candidates,
                                                received_at_ms,
                                                clock.mono_now(),
                                            );
                                        }
                                    }
                                    (
                                        TickKey::Probe(vehicle_id, _),
                                        Ok(TickPayload::InService(in_service)),
                                    ) => {
                                        report_successful_owner_api_request(&collector_state);
                                        // C3 R52: the car is in service still, or it left.
                                        run.scheduler.probe_finished(
                                            vehicle_id,
                                            ProbeOutcome::InService(in_service),
                                            now,
                                        );
                                    }
                                    (
                                        TickKey::Probe(vehicle_id, _),
                                        Ok(TickPayload::Data(snapshot)),
                                    ) => {
                                        report_successful_owner_api_request(&collector_state);
                                        // C3 R51, R52: a probe read that succeeded ends
                                        // the hold, and its snapshot is stored as any
                                        // read's.
                                        let vehicle = run.scheduler.vehicle_record(vehicle_id);
                                        let req_not_unlocked =
                                            vehicle.as_ref().is_none_or(|vehicle| {
                                                vehicle.settings.req_not_unlocked
                                            });
                                        let received_at_ms = run.reply_received_at_ms()?;
                                        let reply = read_reply_phase(
                                            run.commit.store,
                                            run.scheduler,
                                            run.commit.provider,
                                            vehicle_id,
                                            &snapshot,
                                            received_at_ms,
                                            req_not_unlocked,
                                        );
                                        run.scheduler.probe_finished(
                                            vehicle_id,
                                            ProbeOutcome::Read(reply),
                                            now,
                                        );
                                        revoke_requested_gates(run.scheduler, &gates);
                                        if let Some(vehicle) = vehicle {
                                            run.batch.admit_snapshot(
                                                SnapshotItem {
                                                    vehicle,
                                                    snapshot,
                                                    received_at_ms,
                                                },
                                                clock.mono_now(),
                                            );
                                        }
                                    }
                                    (
                                        TickKey::Read(vehicle_id),
                                        Ok(TickPayload::Data(snapshot)),
                                    ) => {
                                        report_successful_owner_api_request(&collector_state);
                                        let vehicle = run
                                            .scheduler
                                            .vehicles()
                                            .into_iter()
                                            .find(|vehicle| vehicle.id == vehicle_id);
                                        let req_not_unlocked =
                                            vehicle.as_ref().is_none_or(|vehicle| {
                                                vehicle.settings.req_not_unlocked
                                            });
                                        let received_at_ms = run.reply_received_at_ms()?;
                                        let reply = read_reply_phase(
                                            run.commit.store,
                                            run.scheduler,
                                            run.commit.provider,
                                            vehicle_id,
                                            &snapshot,
                                            received_at_ms,
                                            req_not_unlocked,
                                        );
                                        run.scheduler
                                            .vehicle_read_succeeded(vehicle_id, reply, now);
                                        // Entering Suspended revokes the car's gate (R36).
                                        revoke_requested_gates(run.scheduler, &gates);
                                        if let Some(vehicle) = vehicle {
                                            run.batch.admit_snapshot(
                                                SnapshotItem {
                                                    vehicle,
                                                    snapshot,
                                                    received_at_ms,
                                                },
                                                clock.mono_now(),
                                            );
                                        }
                                    }
                                    (key, Err(error)) => {
                                        if loses_sensitive_access(&error) {
                                            // C3 R47, B2 clarification: as for the list;
                                            // the run ends and `drive_requests` stores
                                            // nothing.
                                            return Err(error);
                                        }
                                        report_terminal_auth_failure(&collector_state, &error);
                                        if is_credential_stop(&error) {
                                            run.scheduler.enter_credential_stop(now);
                                            logical_legacy_sign_out = true;
                                            return Ok(ReadFlow::SignedOut);
                                        }
                                        match key {
                                            TickKey::Read(vehicle_id) => {
                                                let effect =
                                                    run.scheduler.vehicle_failed_for_error(
                                                        vehicle_id, &error, now,
                                                    );
                                                // C3 R52: a car Tesla refuses as in service gets
                                                // its Hub event in this tick's transaction, once
                                                // per entry.
                                                if effect == FailureEffect::ServiceEntered {
                                                    push_service_refused_event(run, vehicle_id);
                                                }
                                                // A gated read the gate refused sent no request
                                                // and is no failure (R36); an in-service refusal
                                                // is a hold, not a failure.
                                                if !is_stream_power_not_confirmed(&error)
                                                    && !is_vehicle_in_service(&error)
                                                {
                                                    run.batch.failures.push(
                                                        VehicleCollectionFailure {
                                                            vehicle_id,
                                                            error:
                                                                owner_failure_for_collector_error(
                                                                    error,
                                                                ),
                                                        },
                                                    );
                                                }
                                            }
                                            TickKey::Check(vehicle_id) => {
                                                run.scheduler.offline_state_failed_for_error(
                                                    vehicle_id, &error, now,
                                                );
                                            }
                                            TickKey::Probe(vehicle_id, _) => {
                                                if run.scheduler.probe_finished(
                                                    vehicle_id,
                                                    ProbeOutcome::Failed(&error),
                                                    now,
                                                ) {
                                                    push_service_refused_event(run, vehicle_id);
                                                }
                                            }
                                        }
                                    }
                                    _ => {}
                                }
                                Ok(ReadFlow::Continue)
                            },
                        )
                        .await?;
                        if flow == ReadFlow::SignedOut {
                            signed_out = true;
                        }
                    } else {
                        run.commit_now(clock.mono_now()).await?;
                    }
                    tick_wrote = run.any_wrote;
                }
                supervised_tick_completed(scheduler.account.state.code()).await;
                if signed_out {
                    vehicle_reader.release();
                    // The process remains alive, but the blown legacy fuse
                    // authoritatively fences every later Owner/stream action.
                    logical_legacy_sign_out = true;
                    stop_all_streams_and_store(
                        store,
                        &mut scheduler,
                        &mut streams,
                        &mut stream_projection_car_ids,
                        &mut pending_drain,
                        &mut drain_budget,
                    )
                    .await?;
                    continue 'collection;
                }
                stop_vehicle_streams(
                    store,
                    &mut scheduler,
                    &mut streams,
                    &disconnect_after,
                    &mut stream_projection_car_ids,
                    &mut pending_drain,
                    &mut drain_budget,
                )
                .await?;
                // What the drains made while the tick's requests were pending: a run
                // that ended is removed now, so a later run can start (C3 R28), and a
                // terminal error ends the run. A rejection stays pending and is
                // settled at the next drain.
                settle_pending_stream_drain(
                    store,
                    &mut scheduler,
                    &mut streams,
                    &mut stream_projection_car_ids,
                    &mut pending_drain,
                )
                .await?;
                // C3 R28: streams start for cars the tick found online and stop for
                // cars it found asleep; the gates the tick asked to revoke are
                // revoked.
                apply_gate_revocations(&mut scheduler, &streams);
                // Other work may have become due while the wake's read was pending.
                if let Some(wake) = isolated_wake
                    && scheduler.owner_work_due(Some(wake), clock.mono_now())
                {
                    scheduler.owner_normal_batch_next = true;
                }
                let WakeReady(first_wake) = reconcile_streams(
                    store,
                    &mut scheduler,
                    &mut streams,
                    &auth,
                    &client,
                    cadence.stream_health_timeout,
                    &stream_endpoint,
                    &mut stream_projection_car_ids,
                    &mut pending_drain,
                    &mut drain_budget,
                )
                .await?;
                if let (Some(wake), Some((stream, ready))) = (isolated_wake, first_wake)
                    && wake == stream
                    && scheduler.vehicles.get(&wake)
                        .is_some_and(|car| car.phase == PollPhase::Driving)
                {
                    StreamPump {
                        store,
                        streams: &mut streams,
                        projection_car_ids: &mut stream_projection_car_ids,
                        pending: &mut pending_drain,
                        budget: &mut drain_budget,
                    }
                    .while_waiting(&mut scheduler, async {
                        let started = Instant::now();
                        let _ = timeout(wake_wait_left, ready).await;
                        wake_wait_left = wake_wait_left.saturating_sub(started.elapsed());
                    })
                    .await?;
                }
                if tick_wrote || requests_sent {
                    publish_collector_status(scheduler.status(clock.mono_now()));
                }

                if stream_drain.backlog {
                    // After the outage fallback has had one chance to persist
                    // a current snapshot, return directly to the stream queue.
                    // Publication and enrichment can wait until the bounded
                    // receiver has caught up.
                    tokio::task::yield_now().await;
                    continue;
                }

                // C3 R11: wait for the earliest due action, never less than
                // `K_LOOP_FLOOR` after an iteration that sent nothing and wrote
                // nothing.
                let wait = scheduler.next_wait(clock.mono_now(), !(requests_sent || tick_wrote));
                let vehicles = scheduler.vehicles();
                assert_run_may_write("before-enrichment", &write_guard).await?;
                // Enrichment, export replay and the sleep are all waits the stream
                // queues are drained through, at the shared deadline (C3 R2, R11,
                // C4 R56 g): the interval between two drains does not grow by what the
                // tail of an iteration takes.
                let enrichment_now = clock.wall_now_ms()?;
                StreamPump {
                    store,
                    streams: &mut streams,
                    projection_car_ids: &mut stream_projection_car_ids,
                    pending: &mut pending_drain,
                    budget: &mut drain_budget,
                }
                .while_waiting(
                    &mut scheduler,
                    run_address_enrichment_supervised(
                        store,
                        config,
                        &cursor_key,
                        &vehicles,
                        enrichment_now,
                        runtime_admission.as_ref(),
                        &write_guard,
                        &mut next_enrichment,
                    ),
                )
                .await??;
                let export_now = clock.mono_now();
                if streams.is_empty() || export_now >= next_stream_export_replay {
                    assert_run_may_write("before-export-replay", &write_guard).await?;
                    let replay_now = clock.wall_now_ms()?;
                    let defer_live_compaction = !streams.is_empty();
                    let replayed = StreamPump {
                        store,
                        streams: &mut streams,
                        projection_car_ids: &mut stream_projection_car_ids,
                        pending: &mut pending_drain,
                        budget: &mut drain_budget,
                    }
                    .while_waiting(
                        &mut scheduler,
                        replay_export_outbox_guarded(
                            store,
                            &cursor_key,
                            &vehicles,
                            replay_now,
                            defer_live_compaction,
                            Some(&write_guard),
                        ),
                    )
                    .await??;
                    // A replay the publication gate put off (COLLECT-GATE) stays due:
                    // the next iteration tries it again, and the loop polls meanwhile.
                    if replayed.is_some() {
                        next_stream_export_replay = export_now + STREAM_EXPORT_REPLAY_INTERVAL;
                    }
                }
                // The sleep ends by the shared drain deadline, and an iteration that
                // did nothing still lasts the loop floor, whatever drained meanwhile
                // (R11: earlier draining never permits an early empty iteration).
                end_iteration_sleep(
                    StreamPump {
                        store,
                        streams: &mut streams,
                        projection_car_ids: &mut stream_projection_car_ids,
                        pending: &mut pending_drain,
                        budget: &mut drain_budget,
                    },
                    &mut scheduler,
                    wait,
                    iteration_started,
                    !(requests_sent || tick_wrote),
                )
                .await?;
            }
            #[allow(unreachable_code)]
            Ok::<(), CollectorError>(())
        };
        tokio::pin!(collection_loop);
        let legacy_refresh_failure = wait_for_legacy_refresh_sensitive_failure(&auth);
        tokio::pin!(legacy_refresh_failure);
        // The retained admission is watched whatever the loop waits for: a denial
        // ends the run within a second, even while a request or an exchange is held
        // (R47, B2 clarification 3).
        let admission_lost = async {
            match runtime_admission.as_deref() {
                Some(admission) => {
                    admission.wait_until_invalid().await;
                }
                None => std::future::pending::<()>().await,
            }
        };
        tokio::pin!(admission_lost);
        supervised_test_gate("supervisor-select").await;
        // The window the run holds is watched whatever the loop waits for: its close,
        // or its deadline found passed after a host sleep, ends the run at once, and
        // only the orderly stop's authorised writes follow (M04-T01).
        let window_ended = window.ended();
        tokio::pin!(window_ended);
        tokio::select! {
            biased;
            () = &mut admission_lost => (
                Err(CollectorError::SensitiveAccessUnavailable),
                false,
                false,
            ),
            () = &mut window_ended => (
                Err(CollectorError::CollectionWindowClosed("window_closed")),
                false,
                false,
            ),
            result = &mut legacy_refresh_failure => (result, false, false),
            result = &mut resident_control_loop => (result, false, false),
            result = &mut collection_loop => (result, false, false),
            allowance = &mut shutdown => {
                shutdown_seen = true;
                stop_grant.follow(allowance.into_grant());
                (Ok(()), false, false)
            }
            result = &mut workers.heartbeat_task => {
                let result = result
                    .map_err(|_| CollectorError::SupervisedHeartbeatTask)
                    .and_then(|result| result);
                #[cfg(test)]
                supervised_test_log(LoopEvent::RenewalEnded);
                (result, true, false)
            }
            result = workers.terrain.wait_until_exit() => {
                (result, false, true)
            }
        }
    };
    #[cfg(test)]
    supervised_test_log(LoopEvent::SupervisorSelected {
        by_renewal: heartbeat_finished,
        ok: collection_result.is_ok(),
    });

    // The collector's stop allowance runs from about here: the orderly stop writes
    // queued frames for STREAM_STOP_WRITE_ALLOWANCE of it at most (STREAM-PACE), less
    // when the supervisor granted less, and starts its gap write only while the
    // granted time still holds the write (STREAM-STOP-ALLOWANCE). The grant is read at
    // each check against this one start (review REV-CX-SSA, findings 1 and 2).
    let stop_time = StreamStopTime::begin(scheduler.clock.mono_now(), stop_grant.clone());
    // C5 R33a: no new token request starts from the moment the run decided to
    // end, whatever ended it. A stream's credential check that already owns the
    // manager would otherwise start one while the rest of the shutdown runs.
    {
        let CollectionAuth::Legacy { refresh, .. } = &auth;
        refresh.raise_shutdown();
    }
    // The loss of the retained admission is one monotonic fact for the whole
    // shutdown (R47, R8, B2 clarification 3): the run's own result, the credential
    // unit's shutdown outcome and the check at each write boundary all feed it, and
    // nothing erases it. The check here catches a denial the supervisor met before
    // it noticed the loss itself, as an orderly shutdown that wins the race.
    let mut loss = AdmissionLoss::with_fence(admission_fence);
    loss.note_result(&collection_result);
    loss.check(runtime_admission.as_deref());
    // C3 R8: the run's last rows and its `hub_stopped` gap, in one transaction,
    // before the lease is released. Not after the loss of the process's sensitive
    // access: the admission that guards the store is what failed, so no collector
    // write follows it, and the next admitted start records the downtime.
    // The gap starts no later than the last durable evidence of a car whose stream
    // still holds queued frames, nor than the earliest of those frames, which the stop
    // may yet drop (STREAM-PACE, re-check finding 1; REV-CX-RECHECK-SSA finding 3); a
    // queue of control events alone moves nothing (its new finding). The stop's own
    // gap write moves it once the frames are written.
    let mut stop = if loss.observed() {
        StopRecord::Unrecorded
    } else {
        let queued_from_ms =
            queued_stream_frames_floor_ms(&mut streams, &stream_projection_car_ids, &scheduler);
        if queued_from_ms.is_some() {
            drain_budget.settle_stop_gap();
        }
        finish_collector_run_from(store, &mut scheduler, queued_from_ms)
    };
    drain_budget.note_stop_record(stop);
    // The renewal is fenced and joined at once when the run has lost its admission
    // or its stop went unrecorded, before any of the cleanup below can wait: a lease
    // that is retained to expire must not be renewed by the process that gave it up
    // (R8, B2 clarification 3). A loss that a later outcome first reveals does the
    // same where it is merged.
    workers.heartbeat_running = !heartbeat_finished;
    workers.fence_renewal(&mut collection_result, &mut loss, stop == StopRecord::Unrecorded).await;

    // Dropping the active collection future stops new work. If the loss is already
    // observed, close sockets before joining the refresh task. Otherwise join
    // first: a concurrent helper/persistence failure must win over an orderly
    // shutdown so the sender cannot issue an unsubscribe after that authority has
    // been revoked.
    if loss.observed() {
        loss.merge(&mut collection_result, Err(CollectorError::SensitiveAccessUnavailable));
        if let Err(error) = &collection_result {
            report_terminal_auth_failure(&collector_state, error);
        }
        abort_and_clear_manual_probe_streams_without_egress(&mut streams).await;
    }
    // #86: the streams go quiet before the wait, with no unsubscribe until the
    // credential outcome is known.
    quiet_all_streams(&mut streams);
    #[cfg(test)]
    supervised_test_log(LoopEvent::CleanupWaiting);
    // The retained admission is watched while the credential unit is waited for
    // (R8, B2 clarification 3): a denial that arrives meanwhile is noted, and the
    // renewal is fenced and joined at once, while the unit's work is still held, and
    // the wait goes on.
    let (refresh_result, shutdown_result) = {
        let cleanup = async {
            let refresh_result = wait_for_legacy_refresh_before_owner(&auth).await;
            let shutdown_result = shutdown_legacy_refresh(&auth).await;
            (refresh_result, shutdown_result)
        };
        tokio::pin!(cleanup);
        match runtime_admission.as_deref() {
            Some(admission) if !loss.observed() => {
                let lost = async {
                    supervised_test_gate("cleanup-watch").await;
                    admission.wait_until_invalid().await
                };
                tokio::pin!(lost);
                tokio::select! {
                    biased;
                    cleaned = &mut cleanup => cleaned,
                    _ = &mut lost => {
                        loss.note();
                        workers.fence_renewal(&mut collection_result, &mut loss, false).await;
                        cleanup.await
                    }
                }
            }
            _ => cleanup.await,
        }
    };
    loss.merge(&mut collection_result, refresh_result);
    loss.merge(&mut collection_result, shutdown_result);
    workers.fence_renewal(&mut collection_result, &mut loss, false).await;
    // Revalidate before the streams' final frames are written.
    supervised_test_gate("before-final-frames").await;
    loss.check(runtime_admission.as_deref());
    if loss.observed() {
        if let Err(error) = &collection_result {
            report_terminal_auth_failure(&collector_state, error);
        }
        workers.fence_renewal(&mut collection_result, &mut loss, false).await;
        abort_and_clear_manual_probe_streams_without_egress(&mut streams).await;
    } else {
        // The orderly stop stores the frames the streams left queued (C3 R36), with
        // the loop's drain deadline kept while the runs wind down. The retained
        // admission is watched all the while: a denial drops the stop (the runs'
        // handles stay with their runtimes) and the runs are aborted locally, with
        // no frame written and no further signal sent.
        let stopped = {
            let admission_gone = async {
                match runtime_admission.as_deref() {
                    Some(admission) => {
                        admission.wait_until_invalid().await;
                    }
                    None => std::future::pending::<()>().await,
                }
            };
            tokio::pin!(admission_gone);
            // The shared fence is watched as well: a denial that only the renewal
            // met stays decisive when the admission passes again, and the stop's
            // frame writes check it (B2 fix round, P2, third pass).
            let shared_fence = loss.fence.clone();
            // The stop's frame writes are authorised shutdown operations (C3 R36):
            // they keep the admission check but not the window's, which may be what
            // ended the run (M04-T01).
            drain_budget.guard_writes_with(write_guard.for_shutdown());
            scheduler.guard_writes_with(write_guard.for_shutdown());
            drain_budget.limit_stop_writes(stop_time);
            let fence_set = shared_fence.wait_set();
            tokio::pin!(fence_set);
            let stop_streams = watch_stop_grant(
                stop_all_streams_and_store(
                    store,
                    &mut scheduler,
                    &mut streams,
                    &mut stream_projection_car_ids,
                    &mut pending_drain,
                    &mut drain_budget,
                ),
                shutdown.as_mut(),
                &mut shutdown_seen,
                &stop_grant,
            );
            tokio::pin!(stop_streams);
            tokio::select! {
                biased;
                () = &mut admission_gone => None,
                () = &mut fence_set => None,
                stored = &mut stop_streams => Some(stored),
            }
        };
        match stopped {
            Some(stored) => {
                if let Some(error) = pending_drain.terminal_error.take() {
                    loss.merge(&mut collection_result, Err(error));
                }
                // A frame-write boundary of the stop met the shared fence: that loss
                // is the run's result like any other (B2 fix round, P2, third pass).
                loss.merge(&mut collection_result, stored);
                // A stop gap write that was due and did not commit leaves the stop
                // unrecorded: the lease is retained to expire (re-check finding 1).
                stop = drain_budget.stop_record(stop);
                workers.fence_renewal(&mut collection_result, &mut loss, stop == StopRecord::Unrecorded).await;
                if loss.observed()
                    && let Err(error) = &collection_result
                {
                    report_terminal_auth_failure(&collector_state, error);
                }
                workers.fence_renewal(&mut collection_result, &mut loss, false).await;
            }
            None => {
                loss.note();
                loss.merge(&mut collection_result, Err(CollectorError::SensitiveAccessUnavailable));
                if let Err(error) = &collection_result {
                    report_terminal_auth_failure(&collector_state, error);
                }
                workers.fence_renewal(&mut collection_result, &mut loss, false).await;
                abort_and_clear_manual_probe_streams_without_egress(&mut streams).await;
            }
        }
    }
    // Stream tasks are joined and the refresh worker is stopped above. Drop the
    // last Owner API pool and credential authority before reporting collector
    // shutdown, so Serve cannot return with an idle outbound connection alive.
    drop(client);
    drop(auth);
    workers
        .finish(
            store,
            collection_result,
            terrain_finished,
            stop,
            loss,
            runtime_admission.as_deref(),
            &write_guard.replay_job,
        )
        .await
}

/// Append the `service_refused` Hub event for a car that entered service mode with
/// this tick (C3 R52, C1 R15): it joins the tick's batch, so the intake and the
/// projection store it in the tick transaction with the hold that caused it. The
/// time is the Hub's wall clock at the decision; C1 closes the open drive and charge
/// at their last evidence.
fn push_service_refused_event(run: &mut TickRun<'_>, vehicle_id: VehicleId) {
    if let Some(vehicle) = run.scheduler.vehicle_record(vehicle_id) {
        let observed_at_ms = run.scheduler.wall_or_last();
        run.batch.hub_events.push(HubEventItem {
            vehicle,
            event: HUB_EVENT_SERVICE_REFUSED,
            observed_at_ms,
        });
    }
}

/// The owner's unapplied actions, read at a settings refresh (C3 R65). A read that
/// fails is logged and skipped: the rows stay in the table and the next refresh
/// reads them again.
fn read_owner_actions(store: &HubStore) -> Vec<OwnerActionRow> {
    match store.pending_collector_owner_actions() {
        Ok(records) => records
            .iter()
            .filter_map(OwnerActionRow::from_record)
            .collect(),
        Err(_) => {
            tracing::warn!("owner actions could not be read");
            Vec::new()
        }
    }
}

/// The tick's list with the refusal check of R48 (c), while the stream queues are
/// drained at least every `K_STREAM_DRAIN_CAP` (C3 R11; C4 R56 g). The list may wait
/// for a token exchange of tens of seconds (C5 R33), far more than the 10 s C4
/// waits for room in a queue, so nothing may wait for it before draining.
async fn list_with_stream_drain(
    mut pump: StreamPump<'_>,
    scheduler: &mut VehicleScheduler,
    client: &OwnerApi,
    auth: &CollectionAuth,
    owner_wire: bool,
    ledger: &RequestLedger,
) -> Result<CheckedList, CollectorError> {
    pump.while_waiting(
        scheduler,
        list_vehicles_with_refusal_check(client, auth, owner_wire, ledger),
    )
    .await
}

/// One scheduled `vehicle_data` read of the Owner loop (C3 R25, R36). `gated` is
/// whether the read rests on the live stream (made due by stream evidence while the
/// car is Suspended), and `power_gate` is that car's gate, absent when its stream is
/// gone. The gate is checked before the read is admitted: a gated read whose gate is
/// missing, revoked or not confirmed sends nothing and counts nothing, so the car
/// stays Suspended and no failure is counted. A read that passed the check and is
/// refused at the last moment (the gate is rechecked at send time) takes its start
/// back.
fn owner_read_future<'a>(
    scheduler: &mut VehicleScheduler,
    vehicle_id: VehicleId,
    gated: bool,
    power_gate: Option<Arc<StreamPowerGate>>,
    client: &'a OwnerApi,
    auth: &'a CollectionAuth,
    ledger: &'a RequestLedger,
) -> TickFuture<'a> {
    let gate_refuses = gated
        && !power_gate
            .as_ref()
            .is_some_and(|gate| gate.is_confirmed());
    if gate_refuses {
        return Box::pin(async move {
            (
                TickKey::Read(vehicle_id),
                Err(CollectorError::OwnerApi(
                    OwnerApiError::StreamPowerNotConfirmed,
                )),
            )
        });
    }
    let log = RequestLog::for_vehicle(scheduler);
    // C5 R39, Codex R08: the credential unit decides at the read's own start whether
    // it may go, and the read is counted when it is really sent. A wait or a stop
    // leaves it unsent, uncounted and still due, with no failure, and so does a
    // read the gate refuses at the last moment (R25, R36).
    Box::pin(logged_request(log, async move {
        let result = vehicle_data_counted(
            client,
            auth,
            vehicle_id,
            power_gate.as_deref(),
            Some(RequestAccounting {
                ledger,
                category: RequestCategory::Data,
            }),
        )
        .await
        .map(TickPayload::Data);
        (TickKey::Read(vehicle_id), result)
    }))
}

/// One iteration of a signed-out account (C3 R47): `CredentialStop` sends nothing,
/// but the loop still reads the settings and the owner's actions (a "retry
/// collection" is applied and marked), watches the clock (R2), closes drives that
/// lost their evidence (R40), stores the scheduler's rows (the `auth_terminal` gap,
/// R8) and publishes its status. Returns how long the loop then waits (R11).
#[allow(clippy::too_many_arguments)]
async fn run_credential_stop_iteration(
    store: &HubStore,
    scheduler: &mut VehicleScheduler,
    identities: &mut IdentityCache,
    cursor_key: &CursorKey,
    terrain_wake: &mpsc::Sender<()>,
    offline_drive_timeout: Duration,
    next_status_refresh: &mut Instant,
    owner_actions: &mut Vec<OwnerActionRow>,
    auth: &CollectionAuth,
) -> Result<Duration, CollectorError> {
    let configured = store.configured_tesla_vehicles()?;
    scheduler.apply_control_settings(&configured, scheduler.clock.mono_now());
    scheduler.observe_clock(scheduler.clock.mono_now());
    refresh_status_inputs(store, scheduler, next_status_refresh, owner_actions);
    let tick_now = scheduler.clock.mono_now();
    scheduler.begin_tick();
    if !owner_actions.is_empty() {
        // An ordinary retry does not lift Owner API refused (M04-T01).
        if scheduler.owner_api_refused() {
            scheduler.apply_owner_actions(owner_actions, tick_now);
        } else {
            apply_owner_actions_with_credentials(scheduler, auth, owner_actions, tick_now).await;
        }
        owner_actions.clear();
    }
    let wrote = {
        let mut run = TickRun {
            scheduler,
            identities,
            commit: TickCommit {
                store,
                cursor_key,
                provider: CollectorProvider::Legacy,
                offline_drive_timeout,
            },
            batch: TickBatch::default(),
            terrain_wake,
            any_wrote: false,
        };
        plan_no_data_events(store, run.scheduler, &mut run.batch)?;
        let now = run.scheduler.clock.mono_now();
        run.commit_now(now).await?;
        run.any_wrote
    };
    let now = scheduler.clock.mono_now();
    if wrote {
        publish_collector_status(scheduler.status(now));
    }
    Ok(scheduler.next_wait(now, !wrote))
}

/// The settings refresh's reads (C3 R11, R65): at most once per
/// `CONTROL_SETTINGS_REFRESH`, the count of unnotified gaps for the status and the
/// owner's unapplied actions, which the next tick applies.
fn refresh_status_inputs(
    store: &HubStore,
    scheduler: &mut VehicleScheduler,
    next_status_refresh: &mut Instant,
    owner_actions: &mut Vec<OwnerActionRow>,
) {
    let now = scheduler.clock.mono_now();
    if now < *next_status_refresh {
        return;
    }
    *next_status_refresh = now + settings_refresh_interval();
    supervised_settings_refresh();
    match store.collection_gap_counts() {
        Ok((_, unnotified)) => scheduler.set_alert_gap_count(unnotified),
        Err(_) => {
            tracing::warn!("collection gap counts could not be read");
        }
    }
    *owner_actions = read_owner_actions(store);
    supervised_settings_refresh_completed();
}

/// The export replay job of a run, while one is on its blocking thread. The job
/// outlives the loop that started it, so the run's last step waits for it here. The
/// publication gate cannot tell the job from another holder, such as a hand-back
/// publication that keeps the gate for a long time.
#[derive(Clone, Debug, Default)]
struct ReplayJob(Arc<tokio::sync::Mutex<()>>);

impl ReplayJob {
    /// Mark the job as running until the returned mark is dropped.
    async fn begin(&self) -> tokio::sync::OwnedMutexGuard<()> {
        Arc::clone(&self.0).lock_owned().await
    }

    /// Resolves once no job is running.
    async fn finished(&self) {
        drop(self.0.lock().await);
    }
}

/// The background tasks of one supervised run, Owner or Fleet: the renewal of its
/// lease and its terrain worker. Both runs start, check, fence and finish them here.
struct RunWorkers {
    lease: SupervisedCollectorLease,
    heartbeat_task: JoinHandle<Result<(), CollectorError>>,
    heartbeat_shutdown: Option<oneshot::Sender<()>>,
    heartbeat_running: bool,
    terrain: TerrainWorker,
}

impl RunWorkers {
    /// Start both under the run's write guard and wait until the terrain worker is
    /// initialised. Returns them with the sender of the lease's collector state and
    /// the outcome of that initialisation.
    async fn start(
        store: &HubStore,
        config: &HubConfig,
        lease: SupervisedCollectorLease,
        cursor_key: &CursorKey,
        write_guard: &RunWriteGuard,
    ) -> (
        Self,
        watch::Sender<SupervisedCollectorState>,
        Result<(), CollectorError>,
    ) {
        let (state, state_rx) = watch::channel(SupervisedCollectorState::Active);
        let (heartbeat_shutdown, heartbeat_stop) = oneshot::channel();
        let heartbeat_interval = supervised_heartbeat_interval();
        let heartbeat_task = tokio::spawn(supervised_test_scoped(
            run_supervised_collector_heartbeat_with(
                store.clone(),
                lease,
                state_rx,
                heartbeat_stop,
                heartbeat_interval,
                Arc::new(SystemCollectorClock),
                write_guard.admission.clone(),
                write_guard.fence.clone(),
                write_guard.window().clone(),
            ),
        ));
        let mut terrain = terrain_worker::spawn_terrain_worker(
            config.data_dir.clone(),
            config.terrain.clone(),
            cursor_key.clone(),
            write_guard.clone(),
            store.clone(),
        );
        let initialized = terrain.wait_until_initialized().await;
        terrain.log_status_phase();
        let workers = Self {
            lease,
            heartbeat_task,
            heartbeat_shutdown: Some(heartbeat_shutdown),
            heartbeat_running: true,
            terrain,
        };
        (workers, state, initialized)
    }

    /// Neither task has ended; the error names the one that has.
    fn check_running(&self) -> Result<(), CollectorError> {
        if self.heartbeat_task.is_finished() {
            return Err(CollectorError::SupervisedHeartbeatTask);
        }
        if self.terrain.task.is_finished() {
            return Err(CollectorError::TerrainWorkerTask);
        }
        Ok(())
    }

    /// [`fence_renewal_if_due`] on this run's renewal.
    async fn fence_renewal(
        &mut self,
        collection_result: &mut Result<(), CollectorError>,
        loss: &mut AdmissionLoss,
        unrecorded: bool,
    ) {
        fence_renewal_if_due(
            &mut self.heartbeat_task,
            &mut self.heartbeat_shutdown,
            &mut self.heartbeat_running,
            collection_result,
            loss,
            unrecorded,
        )
        .await;
    }

    /// Stop the terrain worker, then the last step of the run
    /// ([`finish_supervised_collector`]).
    #[allow(clippy::too_many_arguments)]
    async fn finish(
        self,
        store: &HubStore,
        mut collection_result: Result<(), CollectorError>,
        terrain_finished: bool,
        stop: StopRecord,
        mut loss: AdmissionLoss,
        admission: Option<&crate::hub_user_process::AdmittedUserHub>,
        replay_job: &ReplayJob,
    ) -> Result<(), CollectorError> {
        let Self {
            lease,
            mut heartbeat_task,
            mut heartbeat_shutdown,
            mut heartbeat_running,
            terrain,
        } = self;
        let terrain_result = terrain.shutdown(terrain_finished).await;
        loss.merge(&mut collection_result, terrain_result);
        fence_renewal_if_due(
            &mut heartbeat_task,
            &mut heartbeat_shutdown,
            &mut heartbeat_running,
            &mut collection_result,
            &mut loss,
            false,
        )
        .await;
        finish_supervised_collector(
            store,
            lease,
            collection_result,
            &mut heartbeat_task,
            heartbeat_shutdown,
            !heartbeat_running,
            stop,
            loss,
            admission,
            replay_job,
        )
        .await
    }
}

/// The last step of a supervised run: stop the renewal, drain the publication the run
/// itself started, and release the lease (C3 R8, B2 clarification 3).
///
/// The lease is released only after a recorded ordinary stop and only if no loss of
/// the retained admission was observed at any point, including after a successful
/// stop, during the credential unit's completion or while a publication drains. A
/// stop that was skipped or failed, or an observed loss, retains the lease to expire:
/// the invalidated process writes no replacement gap, and the next admitted start
/// reads the retained heartbeat before it replaces the expired authority.
///
/// Renewal stops differently by case. After an ordinary recorded stop with the
/// admission intact it keeps renewing while the already-started publication drains,
/// so a long drain cannot let the lease lapse under a process that is still writing.
/// After an unrecorded stop or an observed loss it is fenced and joined at once,
/// before the drain is waited for. A loss that arises during the drain fences and
/// joins it the moment it is seen and stays decisive. The publication drain itself
/// is preserved in every case.
#[allow(clippy::too_many_arguments)]
async fn finish_supervised_collector(
    store: &HubStore,
    collector_lease: SupervisedCollectorLease,
    mut collection_result: Result<(), CollectorError>,
    heartbeat_task: &mut JoinHandle<Result<(), CollectorError>>,
    heartbeat_shutdown: Option<oneshot::Sender<()>>,
    heartbeat_finished: bool,
    stop: StopRecord,
    mut loss: AdmissionLoss,
    admission: Option<&crate::hub_user_process::AdmittedUserHub>,
    replay_job: &ReplayJob,
) -> Result<(), CollectorError> {
    loss.note_result(&collection_result);
    let mut heartbeat_shutdown = heartbeat_shutdown;
    let mut heartbeat_running = !heartbeat_finished;
    // The admission is revalidated here whatever the stop or the renewal came to.
    loss.check(admission);
    // Fence the renewal before anything waits for the drain.
    fence_renewal_if_due(
        heartbeat_task,
        &mut heartbeat_shutdown,
        &mut heartbeat_running,
        &mut collection_result,
        &mut loss,
        stop == StopRecord::Unrecorded,
    )
    .await;
    // The loop starts at most one blocking replay at a time, and none after it has
    // stopped, so the lease's removal cannot precede that job's commit. The retained
    // admission is watched while the drain is waited for, whatever the renewal or the
    // stop record came to: a denial is noted the moment it is seen, ahead of a job
    // that ends at the same time, and the drain goes on.
    let drained = replay_job.finished();
    tokio::pin!(drained);
    match admission {
        Some(admission) => {
            let lost = admission.wait_until_invalid();
            tokio::pin!(lost);
            tokio::select! {
                biased;
                _ = &mut lost => {
                    // The loss arose while a publication drains: fence and join the
                    // renewal now, and keep draining.
                    loss.note();
                    fence_renewal_if_due(
                        heartbeat_task,
                        &mut heartbeat_shutdown,
                        &mut heartbeat_running,
                        &mut collection_result,
                        &mut loss,
                        false,
                    )
                    .await;
                    drained.await;
                }
                () = &mut drained => {}
            }
        }
        None => drained.await,
    }
    // After the drain: the admission is revalidated, the renewal that kept the
    // lease alive while the drain lasted is stopped (its shutdown arm does not look
    // at the admission), and the admission is revalidated again after the join, with
    // nothing awaited between that check and the release: a denial during the join
    // must retain the lease. A recorded stop that met no denial releases; anything
    // else retains the lease.
    loss.check(admission);
    join_supervised_heartbeat(
        heartbeat_task,
        &mut heartbeat_shutdown,
        &mut heartbeat_running,
        &mut collection_result,
        &mut loss,
    )
    .await;
    let lost_after_join = loss.check(admission);
    let releasable = stop == StopRecord::Recorded && !lost_after_join;
    let release_result = if releasable {
        store
            .release_supervised_collector_lease(collector_lease)
            .map_err(CollectorError::from)
    } else {
        Ok(())
    };
    if collection_result.is_ok() {
        collection_result = release_result;
    }
    // A loss observed at any point stays the run's result, whatever else came after.
    if loss.observed() {
        loss.merge(
            &mut collection_result,
            Err(CollectorError::SensitiveAccessUnavailable),
        );
    }
    collection_result
}

/// Fence and join the renewal when the run has lost its admission or its stop went
/// unrecorded (`unrecorded`): the renewal then writes nothing more, and the lease is
/// left to expire. It does nothing while neither holds, or once the renewal has been
/// joined.
async fn fence_renewal_if_due(
    heartbeat_task: &mut JoinHandle<Result<(), CollectorError>>,
    heartbeat_shutdown: &mut Option<oneshot::Sender<()>>,
    heartbeat_running: &mut bool,
    collection_result: &mut Result<(), CollectorError>,
    loss: &mut AdmissionLoss,
    unrecorded: bool,
) {
    if *heartbeat_running && (unrecorded || loss.observed()) {
        join_supervised_heartbeat(
            heartbeat_task,
            heartbeat_shutdown,
            heartbeat_running,
            collection_result,
            loss,
        )
        .await;
    }
}

/// Stop the heartbeat task and join it, once, folding its result into the run's.
async fn join_supervised_heartbeat(
    heartbeat_task: &mut JoinHandle<Result<(), CollectorError>>,
    heartbeat_shutdown: &mut Option<oneshot::Sender<()>>,
    heartbeat_running: &mut bool,
    collection_result: &mut Result<(), CollectorError>,
    loss: &mut AdmissionLoss,
) {
    if !*heartbeat_running {
        return;
    }
    *heartbeat_running = false;
    if let Some(shutdown) = heartbeat_shutdown.take() {
        let _ = shutdown.send(());
    }
    let joined = heartbeat_task
        .await
        .map_err(|_| CollectorError::SupervisedHeartbeatTask)
        .and_then(|result| result);
    #[cfg(test)]
    supervised_test_log(LoopEvent::RenewalJoined);
    loss.merge(collection_result, joined);
}

#[cfg(test)]
async fn run_supervised_collector_heartbeat(
    store: HubStore,
    lease: SupervisedCollectorLease,
    state: watch::Receiver<SupervisedCollectorState>,
    shutdown: oneshot::Receiver<()>,
    interval: Duration,
) -> Result<(), CollectorError> {
    run_supervised_collector_heartbeat_with(
        store,
        lease,
        state,
        shutdown,
        interval,
        Arc::new(SystemCollectorClock),
        None,
        AdmissionFence::default(),
        WindowAuthority::default(),
    )
    .await
}

/// Whether the renewal may write now: the run's loss fact is the first word (an
/// observed loss is irreversible, whatever a later revalidation says), then the
/// retained admission is revalidated, and its own denial sets the fence.
fn assert_renewal_allowed(
    admission: Option<&crate::hub_user_process::AdmittedUserHub>,
    fence: &AdmissionFence,
) -> Result<(), CollectorError> {
    if fence.is_set() {
        return Err(CollectorError::SensitiveAccessUnavailable);
    }
    assert_runtime_sensitive_access(admission).inspect_err(|_| {
        fence.set();
        #[cfg(test)]
        supervised_test_log(LoopEvent::RenewalDenied);
    })
}

/// The heartbeat with its two seams: the wall time of every renewal comes from
/// the collector clock (advancing Tokio's timer alone does not move a stored
/// lease), and an admitted runtime is revalidated before each renewal, so a
/// process that lost its admission writes nothing more and ends with the
/// sensitive-access failure (R47, B2 clarification). The `fence` is the run's
/// monotonic loss fact: a loss the supervisor observed ends the renewal at its next
/// step even when a later revalidation passes again.
#[allow(clippy::too_many_arguments)]
async fn run_supervised_collector_heartbeat_with(
    store: HubStore,
    lease: SupervisedCollectorLease,
    mut state: watch::Receiver<SupervisedCollectorState>,
    mut shutdown: oneshot::Receiver<()>,
    interval: Duration,
    clock: Arc<dyn CollectorClock>,
    admission: Option<Arc<crate::hub_user_process::AdmittedUserHub>>,
    fence: AdmissionFence,
    window: WindowAuthority,
) -> Result<(), CollectorError> {
    let mut ticker = tokio::time::interval(interval);
    ticker.set_missed_tick_behavior(MissedTickBehavior::Skip);
    loop {
        tokio::select! {
            // The window the run holds ends the renewal (M04-T01): no renewal is
            // written once it has closed or its deadline has passed.
            () = window.ended() => {
                return Err(CollectorError::CollectionWindowClosed("window_closed"));
            }
            // The test seam may hold a renewal candidate before it is ready (the
            // shutdown arm stays pollable meanwhile); nothing in production.
            () = async { ticker.tick().await; supervised_test_gate("renewal-candidate").await } => {
                assert_renewal_allowed(admission.as_deref(), &fence)?;
                window.check()?;
                renew_supervised_collector_heartbeat_at(
                    &store,
                    lease,
                    *state.borrow_and_update(),
                    clock.wall_now_ms()?,
                )?;
            }
            changed = async {
                let changed = state.changed().await;
                supervised_test_gate("renewal-candidate").await;
                changed
            } => {
                if changed.is_err() {
                    return Ok(());
                }
                assert_renewal_allowed(admission.as_deref(), &fence)?;
                window.check()?;
                renew_supervised_collector_heartbeat_at(
                    &store,
                    lease,
                    *state.borrow_and_update(),
                    clock.wall_now_ms()?,
                )?;
            }
            _ = &mut shutdown => return Ok(()),
        }
    }
}

fn renew_supervised_collector_heartbeat_at(
    store: &HubStore,
    lease: SupervisedCollectorLease,
    state: SupervisedCollectorState,
    now_ms: i64,
) -> Result<(), CollectorError> {
    match store.heartbeat_supervised_collector_lease(lease, state, now_ms) {
        Ok(()) => Ok(()),
        Err(StoreError::SupervisedCollectorLeaseWrite(error)) => {
            if error.sqlite_error_code() == Some(rusqlite::ErrorCode::DiskFull) {
                tracing::warn!(target: "recorder.capacity", "collector heartbeat could not be stored because the volume is full");
            } else {
                tracing::warn!("supervised collector heartbeat write deferred");
            }
            Ok(())
        }
        Err(error) => Err(error.into()),
    }
}

fn set_supervised_collector_state(
    sender: &watch::Sender<SupervisedCollectorState>,
    next: SupervisedCollectorState,
) {
    sender.send_if_modified(|current| {
        if *current == next {
            false
        } else {
            *current = next;
            true
        }
    });
}

fn report_terminal_auth_failure(
    state: &watch::Sender<SupervisedCollectorState>,
    error: &CollectorError,
) {
    if is_terminal_auth_failure(error) {
        set_supervised_collector_state(state, SupervisedCollectorState::AuthenticationTerminal);
    }
}

/// A request succeeded: the lease is active (C5 R43: it is `auth_terminal` only
/// while the account is signed out, and a signed-out account sends nothing).
fn report_successful_owner_api_request(state: &watch::Sender<SupervisedCollectorState>) {
    set_supervised_collector_state(state, SupervisedCollectorState::Active);
}

/// Whether an error puts the lease in `auth_terminal` (C5 R43): the loss of the
/// authority to use the credential, a sign-out, and the old typed statuses.
fn is_terminal_auth_failure(error: &CollectorError) -> bool {
    legacy_auth_error_of(error).is_some_and(LegacyAuthError::is_signed_out)
        || matches!(
        error,
        CollectorError::OwnerApi(OwnerApiError::HttpStatus(401 | 403))
            | CollectorError::FleetApi(FleetApiError::HttpStatus(401))
            | CollectorError::OwnerApiAuth(OwnerApiAuthError::NotSignedIn)
            | CollectorError::OwnerApiAuth(OwnerApiAuthError::Owner(OwnerApiError::HttpStatus(
                403
            )))
    ) || is_sensitive_access_failure(error)
        || matches!(error, CollectorError::FleetCredential(error) if error.is_admission_loss())
}

#[cfg(test)]
async fn replay_export_outbox(
    store: &HubStore,
    cursor_key: &CursorKey,
    vehicles: &[Vehicle],
    now_ms: i64,
) -> Result<usize, CollectorError> {
    replay_export_outbox_with_compaction_deferral(store, cursor_key, vehicles, now_ms, false).await
}

#[cfg(test)]
async fn replay_export_outbox_with_compaction_deferral(
    store: &HubStore,
    cursor_key: &CursorKey,
    vehicles: &[Vehicle],
    now_ms: i64,
    defer_live_compaction: bool,
) -> Result<usize, CollectorError> {
    replay_export_outbox_guarded(
        store,
        cursor_key,
        vehicles,
        now_ms,
        defer_live_compaction,
        None,
    )
    .await
    .map(|replayed| replayed.unwrap_or(0))
}

/// The export replay of a supervised run (B2 fix round, P3b fix 2, R-P3bF2-1): the
/// outbox claim, the sync claim, the pack output, the catalogue commit and every
/// release, completion and failure are separate store mutations, each preceded by
/// the run's write guard inside the blocking worker, with no await between the guard
/// and the mutation. A refused write leaves the claims as they are: the cleanup is a
/// mutation too.
///
/// The replay never waits for the publication gate (COLLECT-GATE): an empty outbox
/// needs no gate, and when another holder (a hand-back publication) has it the
/// replay is put off and `None` is returned, so the loop's next poll is not held
/// behind that holder. The caller tries again on a later iteration. Otherwise the
/// gate and the run's [`ReplayJob`] are taken before the job is spawned, so the stop
/// waits for the job.
async fn replay_export_outbox_guarded(
    store: &HubStore,
    cursor_key: &CursorKey,
    vehicles: &[Vehicle],
    now_ms: i64,
    defer_live_compaction: bool,
    guard: Option<&RunWriteGuard>,
) -> Result<Option<usize>, CollectorError> {
    #[cfg(test)]
    let replay_seam = supervised_test_replay_begun();
    #[cfg(test)]
    if let Some(seam) = &replay_seam {
        while seam.replay_hold_before_worker.load(Ordering::SeqCst) {
            sleep(Duration::from_millis(5)).await;
        }
    }
    let outcome: Result<Option<usize>, CollectorError> = async {
        if store.export_outbox_vehicle_page(None, 1)?.is_empty() {
            return Ok(Some(0));
        }
        let running = match guard {
            Some(guard) => Some(guard.replay_job.begin().await),
            None => None,
        };
        let publication_gate = match store.try_acquire_publication_gate() {
            Ok(gate) => gate,
            Err(crate::db::StoreError::PublicationGateBusy) => {
                tracing::debug!(
                    target: "collector.decision",
                    "export replay deferred: the publication gate is held"
                );
                return Ok(None);
            }
            Err(error) => return Err(error.into()),
        };
        let store = store.clone();
        let cursor_key = cursor_key.clone();
        let vehicles = vehicles.to_vec();
        let guard = guard.cloned();
        #[cfg(test)]
        let job_seam = replay_seam.clone();
        tokio::task::spawn_blocking(move || {
            let _running = running;
            #[cfg(test)]
            REPLAY_TEST_SEAM.with(|cell| *cell.borrow_mut() = job_seam);
            replay_export_outbox_blocking(
                &store,
                &publication_gate,
                &cursor_key,
                &vehicles,
                now_ms,
                defer_live_compaction,
                guard.as_ref(),
            )
        })
        .await
        .map_err(|_| CollectorError::ExportPublicationTask)?
        .map(Some)
    }
    .await;
    #[cfg(test)]
    if let Some(seam) = &replay_seam {
        seam.replay_completed.fetch_add(1, Ordering::SeqCst);
    }
    // A supervised run has already committed the observation. Its durable
    // outbox can retry even if a pack, the gate or the retry write failed.
    // Direct replays still return the original error to their caller.
    match outcome {
        Err(error @ (CollectorError::Store(_) | CollectorError::Projection(_))) if guard.is_some() => {
            check_optional_write(guard, "export-deferred")?;
            tracing::warn!(
                target: "collector.publication",
                reason = "publication_failed",
                error_class = error.class(),
                "export replay failed; outstanding work stays queued"
            );
            Ok(Some(0))
        }
        result => result,
    }
}

test_limit!(replay_lineage_max_chunks, REPLAY_LINEAGE_MAX_CHUNKS: usize = ProtocolLimits::default().max_chunks);

/// The limits the export replay holds a car's 1.x compatibility lineage to.
fn replay_lineage_limits() -> ProtocolLimits {
    ProtocolLimits {
        max_chunks: replay_lineage_max_chunks(),
        ..ProtocolLimits::default()
    }
}

fn replay_export_outbox_blocking(
    store: &HubStore,
    publication_gate: &crate::db::PublicationGate,
    cursor_key: &CursorKey,
    vehicles: &[Vehicle],
    now_ms: i64,
    defer_live_compaction: bool,
    guard: Option<&RunWriteGuard>,
) -> Result<usize, CollectorError> {
    // A vehicle whose compaction waits for the streams to stop keeps its place at the
    // head of the outbox. Its claim is held until the pass has found a vehicle it can
    // publish, so it does not keep the others waiting.
    let mut deferred = Vec::new();
    let claim = loop {
        check_optional_write(guard, "export-claim")?;
        let Some(claim) = store.claim_export_outbox(now_ms)? else {
            break None;
        };
        #[cfg(test)]
        supervised_test_replay_claimed();
        if defer_live_compaction && store.vehicle_has_v2_base(claim.vehicle_id)? {
            let pack_count = store.v2_lineage_pack_count(claim.vehicle_id)?;
            if live_delta_compaction_required(pack_count, replay_lineage_limits()) {
                tracing::info!(
                    pack_count,
                    "deferred derived lineage compaction until active streams stop"
                );
                deferred.push(claim);
                continue;
            }
        }
        break Some(claim);
    };
    for waiting in &deferred {
        check_optional_write(guard, "export-release")?;
        store.release_export_outbox(waiting)?;
    }
    let Some(claim) = claim else {
        return Ok(0);
    };
    if store.vehicle_has_v2_base(claim.vehicle_id)? {
        check_optional_write(guard, "export-sync-claim")?;
        let pending = match store.claim_sync_mutations(claim.vehicle_id, now_ms, 10_000) {
            Ok(pending) => pending,
            Err(error) => {
                check_optional_write(guard, "export-failure-claim")?;
                store.fail_export_outbox(&claim, "publication_failed", now_ms)?;
                note_vehicle_failure("publication_failed", error.into())?;
                return Ok(0);
            }
        };
        let Some(sync_claim) = pending else {
            if store.has_unpublished_sync_mutations(claim.vehicle_id)? {
                check_optional_write(guard, "export-release")?;
                store.release_export_outbox(&claim)?;
                return Ok(0);
            }
            check_optional_write(guard, "export-complete")?;
            store.complete_export_outbox(&claim)?;
            return Ok(0);
        };
        return match publish_v2_delta_guarded(
            store,
            publication_gate,
            cursor_key,
            &sync_claim,
            guard,
        ) {
            Ok(()) => {
                // A single outbox revision can represent more mutations than
                // one bounded claim. Keep it scheduled until every mutation
                // is durably published; otherwise the first 10,000 rows would
                // consume the outbox row and strand the remainder forever.
                if store.has_unpublished_sync_mutations(claim.vehicle_id)? {
                    check_optional_write(guard, "export-release")?;
                    store.release_export_outbox(&claim)?;
                } else {
                    check_optional_write(guard, "export-complete")?;
                    store.complete_export_outbox(&claim)?;
                }
                Ok(1)
            }
            Err(error) => {
                // The cleanup writes are mutations like any other: after the loss
                // the claims stay as they are and the next start reclaims them.
                check_optional_write(guard, "export-failure-release-sync")?;
                store.release_sync_mutations(&sync_claim)?;
                check_optional_write(guard, "export-failure-delta")?;
                // A lineage at the packs a client can hold is not a fault of the
                // run: the old head keeps serving, the mutations stay queued
                // and the rebase request is already recorded (issue #106).
                if matches!(
                    error,
                    CollectorError::Store(StoreError::LineageCapacityExhausted)
                ) {
                    store.fail_export_outbox(&claim, "lineage_capacity_exhausted", now_ms)?;
                    tracing::warn!(
                        "the 1.x compatibility lineage is full; pending changes stay queued \
                         until a fresh base is published"
                    );
                    return Ok(0);
                }
                store.fail_export_outbox(&claim, "publication_failed", now_ms)?;
                Err(error)
            }
        };
    }
    let Some(source_key) = store.source_vehicle_key(claim.vehicle_id)? else {
        check_optional_write(guard, "export-failure-identity")?;
        store.fail_export_outbox(&claim, "vehicle_identity_missing", now_ms)?;
        return Ok(0);
    };
    let source_key_number = source_key
        .strip_prefix("eid:")
        .or_else(|| source_key.strip_prefix("vid:"))
        .unwrap_or(&source_key);
    let Ok(source_vehicle_id) = source_key_number.parse::<u64>() else {
        check_optional_write(guard, "export-failure-identity")?;
        store.fail_export_outbox(&claim, "vehicle_identity_invalid", now_ms)?;
        return Ok(0);
    };
    let Some(vehicle) = vehicles
        .iter()
        .find(|vehicle| vehicle.id.get() == source_vehicle_id)
    else {
        check_optional_write(guard, "export-failure-identity")?;
        store.fail_export_outbox(&claim, "vehicle_not_discovered", now_ms)?;
        return Ok(0);
    };
    let collection = ManualCollection {
        vehicles: vec![vehicle.clone()],
        snapshots: vec![],
        failures: vec![],
    };
    match publish_compatibility_snapshots_for_provider_guarded(
        store,
        publication_gate,
        cursor_key,
        &collection,
        now_ms,
        CollectorProvider::Legacy,
        guard,
    ) {
        Ok(_) => {
            check_optional_write(guard, "export-complete")?;
            store.complete_export_outbox(&claim)?;
            Ok(1)
        }
        // The loss of the run is the run's result, not a failed publication.
        Err(error) if ends_the_run(&error) => Err(error),
        Err(error) => {
            check_optional_write(guard, "export-failure-publication")?;
            store.fail_export_outbox(&claim, "publication_failed", now_ms)?;
            tracing::warn!(
                target: "collector.publication",
                error_class = error.class(),
                "the first publication of a car failed; the work is retained"
            );
            Ok(0)
        }
    }
}

/// Tests only: the publication of a claim under a publication gate of its own
/// (every production publisher passes the gate it holds, M04-T07).
#[cfg(test)]
fn publish_v2_delta(
    store: &HubStore,
    cursor_key: &CursorKey,
    claim: &crate::db::SyncMutationClaim,
) -> Result<(), CollectorError> {
    let publication_gate = store.try_acquire_publication_gate()?;
    publish_v2_delta_guarded(store, &publication_gate, cursor_key, claim, None)
}

/// A failure after the delta or compaction pack write removes the unretained pack it
/// wrote, under the publication gate the caller must hold (M04-T07, the rule of
/// `discard_failed_publication_pack`): no caller can skip the cleanup.
fn publish_v2_delta_guarded(
    store: &HubStore,
    publication_gate: &crate::db::PublicationGate,
    cursor_key: &CursorKey,
    claim: &crate::db::SyncMutationClaim,
    guard: Option<&RunWriteGuard>,
) -> Result<(), CollectorError> {
    compact_v2_lineage_if_needed_guarded(
        store,
        publication_gate,
        cursor_key,
        claim.vehicle_id,
        guard,
    )?;
    let (base_snapshot_id, head_sequence, parent_digest) = store
        .v2_head(claim.vehicle_id)?
        .ok_or_else(|| CollectorError::Store(StoreError::LineageCatalogConflict))?;
    let from_sequence = u64::try_from(head_sequence)
        .map_err(|_| CollectorError::Store(StoreError::InvalidStoredSequence))?;
    let to_sequence = from_sequence
        .checked_add(
            u64::try_from(claim.mutations.len()).map_err(|_| StoreError::SequenceTooLarge)?,
        )
        .ok_or_else(|| CollectorError::Store(StoreError::SequenceTooLarge))?;
    let binding = store.v2_projection_binding(claim.vehicle_id)?;
    let sequence = SequenceRange {
        from_exclusive: from_sequence,
        to_inclusive: to_sequence,
    };
    let ordinal = store.next_v2_pack_ordinal(base_snapshot_id)?;
    let delta =
        store.projection_delta_for_mutations(claim, binding.clone(), sequence, parent_digest)?;
    let request = ProjectionDeltaPackRequest {
        pack_id: Uuid::new_v4(),
        snapshot_id: base_snapshot_id,
        ordinal,
        delta: &delta,
    };
    // The pack file is output of the run: written only while the guard allows.
    check_optional_write(guard, "export-delta-pack")?;
    let built = ProjectionPackWriter::new(store.packs_dir())
        .write_delta(&request)
        .map_err(|error| discard_installed_pack_of_failed_write(store, publication_gate, error, guard))?;
    let committed = (|| -> Result<(), CollectorError> {
        let chain_digest = canonical_delta_chain_digest(parent_digest, built.metadata.sha256);
        let lineage_delta = LineageDelta {
            from_sequence,
            to_sequence,
            parent_chain_digest: parent_digest,
            chain_digest,
            pack_digest: built.metadata.sha256,
            pack: built.metadata.clone(),
        };
        let terminal_cursor = OpaqueCursor::issue(
            cursor_key,
            CursorClaims {
                protocol: PROTOCOL_V1,
                schema: HUB_PROJECTION_SCHEMA_V2,
                installation_id: binding.installation_id,
                account_id: binding.account_id,
                vehicle_id: binding.vehicle_id,
                generation: binding.generation,
                sequence: to_sequence,
            },
        )
        .map_err(StoreError::Manifest)?;
        check_optional_write(guard, "export-delta-commit")?;
        store.commit_v2_delta_claim(claim, &lineage_delta, cursor_key, &terminal_cursor)?;
        Ok(())
    })();
    if let Err(error) = &committed {
        discard_failed_publication_pack(store, publication_gate, &built, error, guard);
    }
    committed
}

fn compact_v2_lineage_if_needed_guarded(
    store: &HubStore,
    publication_gate: &crate::db::PublicationGate,
    cursor_key: &CursorKey,
    vehicle_id: Uuid,
    guard: Option<&RunWriteGuard>,
) -> Result<(), CollectorError> {
    compact_v2_lineage_if_needed_with_limits_guarded(
        store,
        publication_gate,
        cursor_key,
        vehicle_id,
        replay_lineage_limits(),
        guard,
    )
}

/// Tests only: a compaction under a publication gate of its own.
#[cfg(test)]
fn compact_v2_lineage_if_needed_with_limits(
    store: &HubStore,
    cursor_key: &CursorKey,
    vehicle_id: Uuid,
    limits: ProtocolLimits,
) -> Result<(), CollectorError> {
    let publication_gate = store.try_acquire_publication_gate()?;
    compact_v2_lineage_if_needed_with_limits_guarded(
        store,
        &publication_gate,
        cursor_key,
        vehicle_id,
        limits,
        None,
    )
}

fn compact_v2_lineage_if_needed_with_limits_guarded(
    store: &HubStore,
    publication_gate: &crate::db::PublicationGate,
    cursor_key: &CursorKey,
    vehicle_id: Uuid,
    limits: ProtocolLimits,
    guard: Option<&RunWriteGuard>,
) -> Result<(), CollectorError> {
    let pack_count = store.v2_lineage_pack_count(vehicle_id)?;
    // Preserve enough headroom that a failed or temporarily unavailable
    // compaction does not make an otherwise valid lineage unservable. The
    // hard pre-commit validation remains the final authority at 512.
    if !live_delta_compaction_required(pack_count, limits) {
        return Ok(());
    }
    let _work = guard
        .and_then(|guard| guard.progress.as_deref())
        .map(LoopProgress::local_store_work);
    let Some(plan) = store.plan_live_delta_compaction(vehicle_id)? else {
        request_v2_lineage_rebase(store, vehicle_id, "no_compaction_plan", guard)?;
        if pack_count.saturating_add(1) > limits.max_chunks {
            return Err(StoreError::LineageCapacityExhausted.into());
        }
        return Ok(());
    };
    let binding = store.v2_projection_binding(vehicle_id)?;
    let projection = store.projection_delta_for_compaction(&plan, binding.clone())?;
    check_optional_write(guard, "export-compaction-pack")?;
    let built = match ProjectionPackWriter::new(store.packs_dir()).write_delta(
        &ProjectionDeltaPackRequest {
            pack_id: Uuid::new_v4(),
            snapshot_id: plan.base_snapshot_id,
            ordinal: plan.first_ordinal,
            delta: &projection,
        },
    ) {
        Ok(built) => built,
        Err(error) if may_defer_compaction_capacity_error(&error, pack_count, limits) => {
            request_v2_lineage_rebase(store, vehicle_id, "compaction_pack_oversized", guard)?;
            tracing::warn!(
                pack_count,
                %error,
                "deferred oversized lineage compaction while aggregate slots remain"
            );
            return Ok(());
        }
        Err(error) if is_compaction_pack_capacity_error(&error) => {
            request_v2_lineage_rebase(store, vehicle_id, "compaction_pack_oversized", guard)?;
            return Err(StoreError::LineageCapacityExhausted.into());
        }
        Err(error) => {
            return Err(discard_installed_pack_of_failed_write(
                store,
                publication_gate,
                error,
                guard,
            ));
        }
    };
    let committed = (|| -> Result<(), CollectorError> {
        let chain_digest = canonical_delta_chain_digest(plan.anchor_digest, built.metadata.sha256);
        let compacted = LineageDelta {
            from_sequence: plan.anchor_sequence,
            to_sequence: plan.head_sequence,
            parent_chain_digest: plan.anchor_digest,
            chain_digest,
            pack_digest: built.metadata.sha256,
            pack: built.metadata.clone(),
        };
        let terminal_cursor = OpaqueCursor::issue(
            cursor_key,
            CursorClaims {
                protocol: PROTOCOL_V1,
                schema: HUB_PROJECTION_SCHEMA_V2,
                installation_id: binding.installation_id,
                account_id: binding.account_id,
                vehicle_id: binding.vehicle_id,
                generation: binding.generation,
                sequence: plan.head_sequence,
            },
        )
        .map_err(StoreError::Manifest)?;
        check_optional_write(guard, "export-compaction-commit")?;
        store.commit_live_delta_compaction(&plan, &compacted, cursor_key, &terminal_cursor)?;
        Ok(())
    })();
    // A deferred commit fails too: the pack it wrote is not retained either.
    if let Err(error) = &committed {
        discard_failed_publication_pack(store, publication_gate, &built, error, guard);
    }
    let replaced = plan.replaced_spans.len();
    match committed {
        Ok(()) => {}
        Err(CollectorError::Store(error))
            if is_compaction_catalog_capacity_error(&error)
                && pack_count.saturating_add(1) <= limits.max_chunks =>
        {
            request_v2_lineage_rebase(store, vehicle_id, "compaction_catalogue_oversized", guard)?;
            tracing::warn!(
                pack_count,
                %error,
                "deferred aggregate-oversized lineage compaction while a slot remains"
            );
            return Ok(());
        }
        Err(CollectorError::Store(error)) if is_compaction_catalog_capacity_error(&error) => {
            request_v2_lineage_rebase(store, vehicle_id, "compaction_catalogue_oversized", guard)?;
            return Err(StoreError::LineageCapacityExhausted.into());
        }
        Err(error) => return Err(error),
    }
    tracing::info!(
        replaced_delta_packs = replaced,
        compacted_delta_packs = 1,
        "compacted collector-owned V2 lineage suffix"
    );
    Ok(())
}

/// Asks for a fresh compatibility base for the vehicle's served head (issue
/// #106): one idempotent `hub_metadata` row, no change to what is served. A
/// request that cannot be written is logged and never fails the publication
/// that asked: the next replay asks again. It is an independent mutation, so
/// the run's write guard is asked first: a fenced run writes no request.
fn request_v2_lineage_rebase(
    store: &HubStore,
    vehicle_id: Uuid,
    reason: &str,
    guard: Option<&RunWriteGuard>,
) -> Result<(), CollectorError> {
    check_optional_write(guard, "export-rebase-request")?;
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .and_then(|elapsed| i64::try_from(elapsed.as_millis()).ok())
        .unwrap_or(0);
    let requested = store.v2_head(vehicle_id).and_then(|head| match head {
        Some((_, _, head_digest)) => store
            .request_v2_lineage_rebase(vehicle_id, head_digest, reason, now_ms)
            .map(|_| ()),
        None => Ok(()),
    });
    if requested.is_err() {
        tracing::warn!("the request for a fresh compatibility base was not recorded");
    }
    Ok(())
}

fn live_delta_compaction_required(pack_count: usize, limits: ProtocolLimits) -> bool {
    let trigger = limits.max_chunks.saturating_sub(limits.max_chunks.min(8));
    pack_count.saturating_add(1) > trigger
}

fn is_compaction_pack_capacity_error(error: &ProjectionPackError) -> bool {
    matches!(
        error,
        ProjectionPackError::TooManyRows
            | ProjectionPackError::Protocol(
                ProtocolError::CompressedSizeOutOfBounds(_)
                    | ProtocolError::UncompressedSizeOutOfBounds(_)
                    | ProtocolError::RowCountOutOfBounds(_)
                    | ProtocolError::PackTooLarge
            )
    )
}

fn may_defer_compaction_capacity_error(
    error: &ProjectionPackError,
    pack_count: usize,
    limits: ProtocolLimits,
) -> bool {
    is_compaction_pack_capacity_error(error) && pack_count.saturating_add(1) <= limits.max_chunks
}

fn is_compaction_catalog_capacity_error(error: &StoreError) -> bool {
    matches!(
        error,
        StoreError::Manifest(ProtocolError::LineageAggregateLimitExceeded)
    )
}

// Publication independent of collection (G2-6 6A S9, C-7). A Hub whose collector
// does not run still holds derived work that must reach the lineage: the v74
// step marks the vehicles of a retired consumer in the export outbox.
// `serve_for_admitted_user`
// starts one task that walks the outbox in bounded keyset pages and publishes
// each v2-based vehicle's unpublished mutations one bounded claim at a time.
// It claims, completes and fails no outbox row; ordinary replay completes an empty
// row when a collector next runs.

/// Timing and bounds of the collector-less publication task.
#[derive(Debug, Clone, Copy)]
pub(crate) struct PublicationDrainConfig {
    /// The first wait after a failed pass; it doubles up to `retry_max`.
    pub(crate) retry_initial: Duration,
    pub(crate) retry_max: Duration,
    /// The wait between passes that had nothing to publish.
    pub(crate) idle: Duration,
    /// The most mutations one claim takes.
    pub(crate) claim_limit: usize,
    /// The most outbox vehicles one page holds.
    pub(crate) page_limit: usize,
}

impl Default for PublicationDrainConfig {
    fn default() -> Self {
        Self {
            retry_initial: Duration::from_secs(1),
            retry_max: Duration::from_secs(60),
            idle: Duration::from_secs(30),
            claim_limit: SYNC_CLAIM_MUTATION_LIMIT,
            page_limit: crate::db::EXPORT_OUTBOX_VEHICLE_PAGE,
        }
    }
}

/// What one pass over the export outbox did.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PublicationPass {
    /// Vehicles seen across all pages.
    pub(crate) vehicles_seen: usize,
    /// Mutations published.
    pub(crate) published: usize,
    /// Vehicles without a v2 base: left to the snapshot-producing paths.
    pub(crate) skipped_without_base: usize,
    /// Vehicles whose publication failed this pass; their work is retained.
    pub(crate) failed: usize,
    /// The stop signal ended the pass early.
    pub(crate) stopped: bool,
}

/// Whether the task was told to stop (or its owner is gone).
fn publication_stop_requested(stop: &watch::Receiver<bool>) -> bool {
    *stop.borrow() || stop.has_changed().is_err()
}

/// Wait for `duration` or for the stop signal. Returns whether to stop.
async fn publication_wait(stop: &mut watch::Receiver<bool>, duration: Duration) -> bool {
    if publication_stop_requested(stop) {
        return true;
    }
    tokio::select! {
        () = sleep(duration) => false,
        _ = stop.changed() => true,
    }
}

/// A vehicle's own failure (a store read or a publication turn): log it once
/// with a fixed reason and error class, then let the pass go on. Only
/// the loss of sensitive access or a closed window ends the run.
fn note_vehicle_failure(
    reason: &'static str,
    error: CollectorError,
) -> Result<(), CollectorError> {
    if ends_the_run(&error) {
        return Err(error);
    }
    tracing::warn!(
        target: "collector.publication",
        reason,
        error_class = error.class(),
        "publication of a vehicle failed; the work is retained"
    );
    Ok(())
}

/// One pass: every page of the export outbox, every v2-based vehicle with
/// unpublished work, one bounded claim per turn, with a stop check and a yield
/// between turns. A vehicle that is skipped or fails (a store read or a
/// publication turn) is counted, logged once and never hides a later one; only
/// a pass-level error (the page read, the gate, the clock, the task, lost
/// access) ends the pass, and the caller logs it once.
async fn drain_pending_publication_pass(
    store: &HubStore,
    cursor_key: &CursorKey,
    admission: Option<&Arc<crate::hub_user_process::AdmittedUserHub>>,
    stop: &mut watch::Receiver<bool>,
    config: &PublicationDrainConfig,
) -> Result<PublicationPass, CollectorError> {
    let mut pass = PublicationPass::default();
    let mut after: Option<Uuid> = None;
    let page_limit = config.page_limit.clamp(1, crate::db::EXPORT_OUTBOX_VEHICLE_PAGE);
    loop {
        if publication_stop_requested(stop) {
            pass.stopped = true;
            break;
        }
        assert_runtime_sensitive_access(admission.map(|admission| &**admission))?;
        let page = store.export_outbox_vehicle_page(after, page_limit)?;
        if page.is_empty() {
            break;
        }
        for vehicle_id in &page {
            pass.vehicles_seen += 1;
            match store.vehicle_has_v2_base(*vehicle_id) {
                Ok(true) => {}
                Ok(false) => {
                    pass.skipped_without_base += 1;
                    continue;
                }
                Err(error) => {
                    note_vehicle_failure("publication_read_failed", error.into())?;
                    pass.failed += 1;
                    continue;
                }
            }
            let mut failed = false;
            loop {
                if publication_stop_requested(stop) {
                    pass.stopped = true;
                    break;
                }
                assert_runtime_sensitive_access(admission.map(|admission| &**admission))?;
                match store.has_unpublished_sync_mutations(*vehicle_id) {
                    Ok(true) => {}
                    Ok(false) => break,
                    Err(error) => {
                        note_vehicle_failure("publication_read_failed", error.into())?;
                        failed = true;
                        break;
                    }
                }
                let gate = tokio::select! {
                    gate = store.acquire_publication_gate() => gate?,
                    _ = stop.changed() => {
                        pass.stopped = true;
                        break;
                    }
                };
                let turn_store = store.clone();
                let turn_key = cursor_key.clone();
                let vehicle = *vehicle_id;
                let claim_limit = config.claim_limit;
                let now_ms = current_epoch_millis()?;
                // The turn runs to completion on a blocking thread and is awaited
                // here, never abandoned: a stop signal is honoured between turns.
                let turn = tokio::task::spawn_blocking(move || {
                    publish_unpublished_sync_mutations(
                        &turn_store,
                        &turn_key,
                        vehicle,
                        now_ms,
                        &gate,
                        claim_limit,
                    )
                })
                .await
                .map_err(|_| CollectorError::ExportPublicationTask)?;
                match turn {
                    Ok(turn) => {
                        pass.published += turn.published;
                        if !turn.more {
                            break;
                        }
                        tokio::task::yield_now().await;
                    }
                    Err(error) => {
                        note_vehicle_failure("publication_failed", error)?;
                        store.note_publication_failure(*vehicle_id, now_ms);
                        failed = true;
                        break;
                    }
                }
            }
            if failed {
                pass.failed += 1;
            }
            if pass.stopped {
                break;
            }
        }
        if pass.stopped || page.len() < page_limit {
            break;
        }
        after = page.last().copied();
    }
    Ok(pass)
}

/// The task body: passes until stopped. A pass in which a vehicle failed, or
/// that ended in a pass-level error, waits with a bounded doubling backoff and
/// tries again; an idle pass waits `idle`. A vehicle's failure was logged when it
/// happened; a pass-level error is logged here, once per backoff step.
async fn run_publication_drain(
    store: HubStore,
    cursor_key: CursorKey,
    admission: Option<Arc<crate::hub_user_process::AdmittedUserHub>>,
    mut stop: watch::Receiver<bool>,
    config: PublicationDrainConfig,
) -> Result<(), CollectorError> {
    let mut backoff = config.retry_initial;
    loop {
        if publication_stop_requested(&stop) {
            return Ok(());
        }
        match drain_pending_publication_pass(
            &store,
            &cursor_key,
            admission.as_ref(),
            &mut stop,
            &config,
        )
        .await
        {
            Ok(pass) if pass.stopped => return Ok(()),
            Ok(pass) if pass.failed > 0 => {
                if publication_wait(&mut stop, backoff).await {
                    return Ok(());
                }
                backoff = backoff.saturating_mul(2).min(config.retry_max);
            }
            Ok(pass) if pass.published > 0 => {
                backoff = config.retry_initial;
                tokio::task::yield_now().await;
            }
            Ok(_) => {
                backoff = config.retry_initial;
                if publication_wait(&mut stop, config.idle).await {
                    return Ok(());
                }
            }
            Err(error) if loses_sensitive_access(&error) => return Err(error),
            Err(_) => {
                tracing::warn!(
                    target: "collector.publication",
                    reason = "publication_pass_failed",
                    backoff_ms = u64::try_from(backoff.as_millis()).unwrap_or(u64::MAX),
                    "collector-less publication pass failed; trying again after the backoff"
                );
                if publication_wait(&mut stop, backoff).await {
                    return Ok(());
                }
                backoff = backoff.saturating_mul(2).min(config.retry_max);
            }
        }
    }
}

/// The running collector-less publication task and its stop signal. Dropping it
/// signals the task to stop after its current bounded turn; [`Self::stop_and_join`]
/// also waits for the task to end.
pub(crate) struct PublicationDrain {
    stop: watch::Sender<bool>,
    task: Option<JoinHandle<Result<(), CollectorError>>>,
}

impl PublicationDrain {
    pub(crate) fn spawn(
        store: HubStore,
        cursor_key: CursorKey,
        admission: Option<Arc<crate::hub_user_process::AdmittedUserHub>>,
        config: PublicationDrainConfig,
    ) -> Self {
        let (stop, stopped) = watch::channel(false);
        #[cfg(test)]
        store.instrumentation().note_publication_task_start();
        let task = tokio::spawn(async move {
            #[cfg(test)]
            let exit_store = store.clone();
            let result = run_publication_drain(store, cursor_key, admission, stopped, config).await;
            #[cfg(test)]
            exit_store.instrumentation().note_publication_task_exit();
            result
        });
        Self {
            stop,
            task: Some(task),
        }
    }

    /// Signal the task to stop and wait for it to end. An active turn finishes
    /// first, so no blocking publication operation outlives the call.
    pub(crate) async fn stop_and_join(mut self) -> Result<(), CollectorError> {
        let _ = self.stop.send(true);
        let Some(task) = self.task.take() else {
            return Ok(());
        };
        match task.await {
            Ok(result) => result,
            Err(_) => Err(CollectorError::ExportPublicationTask),
        }
    }
}

impl Drop for PublicationDrain {
    fn drop(&mut self) {
        let _ = self.stop.send(true);
    }
}

#[cfg(test)]
mod lineage_rebase_tests {
    use super::*;
    use rusqlite::{OptionalExtension, params};

    include!("../../storage/db/tests/lineage_rebase.rs");
}
