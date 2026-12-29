// SPDX-License-Identifier: AGPL-3.0-only

// How a tick runs its requests, commits their results, and starts the stream of a car
// it has just confirmed driving without waiting for another car's reply (issue #523).

/// What a tick needs to start a stream while its other requests are pending: the
/// loop's own credential path and client, as [`reconcile_streams`] uses them.
struct StreamStarter<'a> {
    auth: &'a CollectionAuth,
    client: &'a OwnerApi,
    health_timeout: Duration,
    stream_endpoint: &'a str,
}

impl StreamStarter<'_> {
    /// Start `vehicle`'s stream ([`ensure_vehicle_stream`]).
    fn start(
        &self,
        store: &HubStore,
        scheduler: &VehicleScheduler,
        streams: &mut Vec<VehicleStreamRuntime>,
        budget: &DrainBudget,
        vehicle: &Vehicle,
        short_wake_jitter: bool,
    ) {
        // Carry the existing Hub label into the stream task, never a Tesla id.
        let span =
            tracing::info_span!(target: "collector.decision", "legacy_stream", vehicle = %scheduler.hub_label(vehicle.id));
        let _entered = span.enter();
        ensure_vehicle_stream(
            store,
            streams,
            vehicle.id,
            vehicle.stream_id,
            self.auth,
            self.client,
            self.health_timeout,
            Some(self.stream_endpoint),
            scheduler.write_guard(),
            Arc::clone(&budget.telemetry_queued),
            short_wake_jitter,
        );
    }
}

/// How long one tick holds its unsent requests back, in all, for the streams it starts.
/// The stream needs the start delay (at most one second) and a connect; a stream that
/// takes longer waits for the credential like any other.
const K_FIRST_STREAM_WAIT: Duration = Duration::from_secs(2);

/// Start the first stream of `id`, a car the tick has just confirmed driving, before
/// the tick sends another car's request (issue #523). Every Owner request holds the
/// credential until its reply, and a stream needs the same credential to subscribe, so
/// a stream started behind a slow read would still wait for it. What the tick holds
/// commits first. `wait_left` is what the tick may still wait. Returns `false` when that commit failed: the tick then ends (C3 R6),
/// with no stream started and no further request sent.
async fn start_first_stream(
    run: &mut TickRun<'_>,
    pump: &mut StreamPump<'_>,
    starter: &StreamStarter<'_>,
    id: VehicleId,
    wait_left: &mut Duration,
) -> Result<bool, CollectorError> {
    // A batch that waits for a busy writer cannot commit yet.
    if run.batch.unstored.is_some()
        || !run.scheduler.first_driving_stream_due(id, pump.streams)
        || !stream_start_allowed(starter.auth)
    {
        return Ok(true);
    }
    run.batch.waiting = pump.waiting_cars(run.scheduler);
    let unsent = run.scheduler.withhold_unsent_wake_reads();
    let now = run.scheduler.clock.mono_now();
    if matches!(run.commit_now(now).await?, TickOutcome::Failed) {
        return Ok(false);
    }
    run.scheduler.restore_wake_reads(unsent);
    // The commit can wait for the publication gate: look at the car again.
    let Some(vehicle) = run
        .scheduler
        .vehicles()
        .into_iter()
        .find(|vehicle| vehicle.id == id)
        .filter(|_| run.scheduler.first_driving_stream_due(id, pump.streams))
    else {
        return Ok(true);
    };
    let short_wake_jitter = run.scheduler.start_stream_in_tick(id);
    starter.start(
        pump.store,
        run.scheduler,
        pump.streams,
        pump.budget,
        &vehicle,
        short_wake_jitter,
    );
    // Until the stream is subscribed, has failed or has had its time.
    let began = Instant::now();
    let until = deadline_after(began, *wait_left);
    while pump.awaits_first_health(run.scheduler, id) && Instant::now() < until {
        tokio::select! {
            () = tokio::time::sleep_until(pump.deadline().min(until)) => {}
            () = pump.budget.telemetry_queued.notified() => {}
        }
        pump.drain(run.scheduler).await?;
        tokio::task::yield_now().await;
    }
    *wait_left = wait_left.saturating_sub(began.elapsed());
    Ok(true)
}

/// [`drive_requests_with_streams`] for a tick that starts no stream of its own.
async fn drive_requests<Handle>(
    run: &mut TickRun<'_>,
    requests: Vec<TickFuture<'_>>,
    pump: Option<StreamPump<'_>>,
    handle: Handle,
) -> Result<ReadFlow, CollectorError>
where
    Handle: FnMut(
        &mut TickRun<'_>,
        TickKey,
        Result<TickPayload, CollectorError>,
        Instant,
    ) -> Result<ReadFlow, CollectorError>,
{
    drive_requests_with_streams(run, requests, pump, None, handle).await
}

/// Run a tick's requests concurrently and commit under the bound of C3 R5. Each
/// request resolves to a key and a result; `handle` applies one result to the
/// scheduler and the batch (the caller's code: its effects on streams and state
/// are its own) and returns whether to go on. The batch commits once, when the
/// last request has completed (M04-T01, review round 2 finding 4: one transaction
/// per tick, also when one car answers late; each request is bounded by the
/// request timeout). With no requests the batch commits at once, so a list's
/// result and the scheduler's own changes are stored.
///
/// With a `starter`, the first stream of a car just confirmed driving does not wait for
/// the replies still to come ([`start_first_stream`]): the tick commits what it holds,
/// and once more at its end.
async fn drive_requests_with_streams<Handle>(
    run: &mut TickRun<'_>,
    requests: Vec<TickFuture<'_>>,
    mut pump: Option<StreamPump<'_>>,
    starter: Option<StreamStarter<'_>>,
    mut handle: Handle,
) -> Result<ReadFlow, CollectorError>
where
    Handle: FnMut(
        &mut TickRun<'_>,
        TickKey,
        Result<TickPayload, CollectorError>,
        Instant,
    ) -> Result<ReadFlow, CollectorError>,
{
    use futures_util::StreamExt;
    let mut pending: futures_util::stream::FuturesUnordered<TickFuture<'_>> =
        requests.into_iter().collect();
    let mut wait_left = K_FIRST_STREAM_WAIT;
    // Keep draining between request results. A ready result gets a turn even
    // if a stream's queue remains backlogged.
    while !pending.is_empty() {
        let completed = match pump.as_mut() {
            Some(pump) => pump.while_waiting(run.scheduler, pending.next()).await?,
            None => pending.next().await,
        };
        if let Some((key, result)) = completed {
            // Only a reply with a send time can be overtaken by a frame.
            let read = match (key, &result) {
                (TickKey::Read(id) | TickKey::Probe(id, _), Ok(TickPayload::Data(data)))
                    if data.sent_at.is_some() =>
                {
                    Some(id)
                }
                _ => None,
            };
            // Taken before the drain, which can wait for a busy writer.
            let received_ms = read.map(|_| run.scheduler.clock.wall_now_ms());
            let drained = match (pump.as_mut(), read) {
                (Some(pump), Some(id)) => pump
                    .drain_before_reply(run.scheduler, id)
                    .await
                    .map(|busy| run.batch.unstored = run.batch.unstored.take().or(busy)),
                _ => Ok(()),
            };
            // C3 R2: time is read through the scheduler's clock seam.
            let now = run.scheduler.clock.mono_now();
            run.batch.note_result(now);
            run.batch.reply_received_ms = received_ms;
            // A drain fault still keeps the reply: it ends the run below.
            let flow = handle(run, key, result, now);
            let flow = drained.and(flow);
            if let Some(pump) = pump.as_ref() {
                // Entering Suspended revokes the car's gate (R36).
                apply_gate_revocations(run.scheduler, pump.streams);
            }
            let rate_limit_active = if run.scheduler.mode.is_owner_wire() {
                run.scheduler.wait_running(WaitReason::RateLimited, now)
            } else {
                run.scheduler.provider_deadline().is_some_and(|until| until > now)
            };
            match flow {
                Ok(ReadFlow::Continue) if !rate_limit_active => {
                    if let (Some(pump), Some(starter)) = (pump.as_mut(), starter.as_ref())
                        && let TickKey::Read(id) | TickKey::Probe(id, _) = key
                        && !pending.is_empty()
                        && !start_first_stream(run, pump, starter, id, &mut wait_left).await?
                    {
                        drop(pending);
                        run.scheduler.release_in_flight();
                        return Ok(ReadFlow::Continue);
                    }
                }
                Ok(flow) => {
                    // The Owner fuse or Fleet manager holds later requests until
                    // the current answer returns. Commit the received results and
                    // account state, then drop pending requests and release the cars
                    // so they can be scheduled again.
                    run.batch.waiting = pump.as_ref().map(|p| p.waiting_cars(run.scheduler)).unwrap_or_default();
                    run.commit_now(now).await?;
                    drop(pending);
                    run.scheduler.release_in_flight();
                    return Ok(flow);
                }
                Err(error) => {
                    // A result that ends the run must not hide the error that
                    // ended it. The loss of the process's sensitive access (R47,
                    // B2 clarification) writes nothing: the admission that
                    // guards the store is what failed. Any other error that ends
                    // a run keeps the snapshots already received in this tick:
                    // they are stored, best effort, and the error that ended
                    // collection is reported, not a store fault met on the way
                    // out.
                    if !loses_sensitive_access(&error) {
                        run.batch.unstored = None; // No later tick can store a held poll.
                        if let Some(p) = pump.as_mut() { p.store_before_last_commit(run.scheduler, &run.batch.snapshots).await?; }
                        let _ = run.commit_now(now).await;
                    }
                    return Err(error);
                }
            }
        }
    }
    let now = run.scheduler.clock.mono_now();
    run.batch.waiting = pump.as_ref().map(|p| p.waiting_cars(run.scheduler)).unwrap_or_default();
    run.commit_now(now).await?;
    Ok(ReadFlow::Continue)
}
