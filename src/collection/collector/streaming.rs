// SPDX-License-Identifier: AGPL-3.0-only

use tracing::Instrument;

pub async fn run_address_enrichment_once(
    store: &HubStore,
    config: &HubConfig,
    _cursor_key: &CursorKey,
    _vehicles: &[Vehicle],
    now_ms: i64,
) -> Result<bool, CollectorError> {
    run_address_enrichment_once_with_runtime_admission(
        store,
        config,
        _cursor_key,
        _vehicles,
        now_ms,
        None,
    )
    .await
}

async fn run_address_enrichment_once_with_runtime_admission(
    store: &HubStore,
    config: &HubConfig,
    cursor_key: &CursorKey,
    vehicles: &[Vehicle],
    now_ms: i64,
    runtime_admission: Option<&Arc<crate::hub_user_process::AdmittedUserHub>>,
) -> Result<bool, CollectorError> {
    run_address_enrichment_once_guarded(
        store,
        config,
        cursor_key,
        vehicles,
        now_ms,
        runtime_admission,
        None,
    )
    .await
}

/// One enrichment step of a supervised run (B2 fix round, P3b fix 2, R-P3bF2-1): the
/// job's claim, the geocoder's cache write and the job's completion or retry are
/// separate store mutations, each preceded by the run's write guard, so a loss the
/// run observed during the lookup leaves the claimed job and the cache untouched.
async fn run_address_enrichment_once_guarded(
    store: &HubStore,
    config: &HubConfig,
    _cursor_key: &CursorKey,
    _vehicles: &[Vehicle],
    now_ms: i64,
    runtime_admission: Option<&Arc<crate::hub_user_process::AdmittedUserHub>>,
    write_guard: Option<&RunWriteGuard>,
) -> Result<bool, CollectorError> {
    #[cfg(test)]
    supervised_test_enrichment_gate().await;
    if !config.geocoder.enabled {
        return Ok(false);
    }
    check_optional_write(write_guard, "enrichment-claim")?;
    // C7 R61: a job is claimed only when a request could start now. While the
    // endpoint's slot is not free or the provider's refusal pause is in force the
    // jobs stay pending, untried and without an error.
    if lookup_gate(&config.geocoder, store, now_ms) != LookupGate::Open {
        return Ok(false);
    }
    // The queue is usually empty. Look at it read-only first, so a pass with nothing
    // to do does not take the catalogue's only write lock.
    if !store.address_enrichment_job_due(now_ms)? {
        return Ok(false);
    }
    let Some(job) = store.claim_address_enrichment_job(now_ms)? else {
        return Ok(false);
    };
    let mut from_cache = false;
    let result = match Geocoder::new(&config.geocoder) {
        Ok(geocoder) => {
            let point = Wgs84Point::new(job.latitude, job.longitude)
                .map_err(|_| GeocoderError::MalformedResponse)?;
            from_cache = store
                .cached_address(geocoder.lookup_binding(), point)
                .is_ok_and(|cached| cached.is_some());
            if let Some(write_guard) = write_guard {
                // The geocoder consults the guard before it sends and before it
                // caches the answer.
                geocoder
                    .reverse_cached_with_egress_guard(store, point, now_ms, write_guard)
                    .await
            } else if let Some(admission) = runtime_admission {
                let guard = AdmittedUserEgressGuard::new(Arc::clone(admission));
                geocoder
                    .reverse_cached_with_egress_guard(store, point, now_ms, &guard)
                    .await
            } else {
                #[cfg(any(not(target_os = "macos"), test))]
                {
                    geocoder
                        .reverse_cached_with_egress_guard(
                            store,
                            point,
                            now_ms,
                            &crate::geocoder::UnguardedEgress,
                        )
                        .await
                }
                #[cfg(all(target_os = "macos", not(test)))]
                {
                    Err(GeocoderError::EgressDenied)
                }
            }
        }
        Err(GeocoderError::Disabled) => {
            check_optional_write(write_guard, "enrichment-complete")?;
            store.complete_address_enrichment(&job, None, now_ms)?;
            return Ok(false);
        }
        Err(error) => Err(error),
    };
    crate::geocoder::note_lookup(&result, from_cache);
    match result {
        Ok(address) => {
            check_optional_write(write_guard, "enrichment-complete")?;
            store.complete_address_enrichment(&job, Some(&address.display_name), now_ms)?;
            Ok(true)
        }
        Err(
            GeocoderError::MalformedResponse | GeocoderError::NoResult | GeocoderError::Disabled,
        ) => {
            check_optional_write(write_guard, "enrichment-complete")?;
            store.complete_address_enrichment(&job, None, now_ms)?;
            Ok(false)
        }
        Err(GeocoderError::EgressDenied) => Err(CollectorError::SensitiveAccessUnavailable),
        Err(error) => {
            check_optional_write(write_guard, "enrichment-retry")?;
            store.retry_address_enrichment(&job, &error.to_string(), now_ms)?;
            Ok(false)
        }
    }
}

/// How long a supervised run leaves the address lookup alone after it failed. The
/// claim may have waited out SQLite's busy timeout, and a full volume stays full for
/// a while, so an attempt at every pass would only hold up the collection.
const ADDRESS_ENRICHMENT_RETRY_INTERVAL: Duration = Duration::from_secs(60);

/// The address lookup of a supervised run. An address is an optional addition to a
/// drive that is already stored, so a store fault ends neither the run nor its
/// streams: the job stays queued (a claimed one until its lease ends) and the lookup
/// waits for `not_before`. The loss of the admission and the end of the collection
/// window still end the run.
#[allow(clippy::too_many_arguments)]
async fn run_address_enrichment_supervised(
    store: &HubStore,
    config: &HubConfig,
    cursor_key: &CursorKey,
    vehicles: &[Vehicle],
    now_ms: i64,
    runtime_admission: Option<&Arc<crate::hub_user_process::AdmittedUserHub>>,
    write_guard: &RunWriteGuard,
    not_before: &mut Option<Instant>,
) -> Result<(), CollectorError> {
    if not_before.is_some_and(|at| loop_now() < at) {
        return Ok(());
    }
    match run_address_enrichment_once_guarded(
        store,
        config,
        cursor_key,
        vehicles,
        now_ms,
        runtime_admission,
        Some(write_guard),
    )
    .await
    {
        Ok(_) => Ok(()),
        Err(error) if ends_the_run(&error) => Err(error),
        Err(_) => {
            *not_before = Some(deadline_after(
                loop_now(),
                ADDRESS_ENRICHMENT_RETRY_INTERVAL,
            ));
            tracing::warn!(
                target: "collector.enrichment",
                reason = "address_lookup_failed",
                retry_seconds = ADDRESS_ENRICHMENT_RETRY_INTERVAL.as_secs(),
                "the address lookup failed; collection goes on and the job stays queued"
            );
            Ok(())
        }
    }
}

struct VehicleStreamRuntime {
    vehicle_id: VehicleId,
    power_gate: Arc<StreamPowerGate>,
    sensitive_access_failure: Arc<AtomicBool>,
    events: mpsc::Receiver<StreamEvent>,
    _shutdown: Option<oneshot::Sender<()>>,
    /// The quiet stop (#86), sent before the shutdown waits for the credential unit.
    quiet: Option<oneshot::Sender<()>>,
    task: Option<JoinHandle<Result<(), crate::tesla_stream::StreamSupervisorError>>>,
    /// Events already received on `events` and not yet handled, ahead of the queue: a
    /// a frame refused by the window (#85) or waiting for a busy writer (#332),
    /// then any events the orderly stop read ahead ([`HeldEvents`]).
    held_frame: Option<HeldEvents>,
}

/// The events a stream's runtime took off its queue and has not handled, ahead of the
/// rest of the queue. First comes a refused or waiting frame, then the events
/// the orderly stop read ahead to find the times of the frames it may drop (review
/// REV-CX-RECHECK-SSA, finding 3), in queue order.
#[derive(Default)]
struct HeldEvents {
    busy: Option<BusyFrameRetry>,
    refused: Option<(Box<crate::tesla_stream::StreamUpdate>, Instant)>,
    read_ahead: std::collections::VecDeque<StreamEvent>,
    /// The busy error the refused frame last yielded to a poll with.
    refusal: Option<CollectorError>,
}

// The scheduler has already accepted this frame. Persist it before
// processing the tail, without replaying its motion or health signals.
struct BusyFrameRetry {
    vehicle: VehicleId,
    due: Instant,
    deadline: Instant,
    // Remaining retries within the drain. Zero allows one attempt on
    // each subsequent turn, never another burst for this frame.
    remaining: u8,
}

impl BusyFrameRetry {
    fn for_due_poll(scheduler: &VehicleScheduler, now: Instant, remaining: u8) -> Option<Self> {
        if !scheduler.requests_allowed(now) {
            return None;
        }
        let (due, vehicle) = scheduler
            .vehicles
            .iter()
            .filter(|(_, car)| {
                matches!(car.phase, PollPhase::Charging | PollPhase::Online)
                    && car.hold == VehicleHold::None
                    && !car.in_flight
            })
            .filter_map(|(&id, car)| {
                let at = car.read_due_at(true)?;
                (at <= now).then_some((at, id))
            })
            .min()?;
        Some(Self {
            vehicle,
            due,
            // Bound an abandoned dispatch independently of the retry count.
            deadline: deadline_after(now, Duration::from_secs(15)),
            remaining,
        })
    }

    // An exhausted burst must yield even with no eligible poll. Keep the
    // accepted head and its bounded queue in the current run. An immediate
    // deadline makes the next drain eligible to retry without a poll reply.
    fn after_busy_begin(
        scheduler: &VehicleScheduler,
        vehicle: VehicleId,
        now: Instant,
        remaining: u8,
    ) -> Option<Self> {
        Self::for_due_poll(scheduler, now, remaining).or_else(|| {
            (remaining == 0).then_some(Self {
                vehicle,
                due: now,
                deadline: now,
                remaining,
            })
        })
    }

    // A drain can run before dispatch, and again while its request is
    // pending. A fixed delay can expire inside a single SQLite wait.
    fn awaiting_poll(&self, scheduler: &VehicleScheduler, now: Instant) -> bool {
        now < self.deadline
            && scheduler.requests_allowed(now)
            && scheduler.vehicles.get(&self.vehicle).is_some_and(|car| {
                car.hold == VehicleHold::None
                    && (car.in_flight || car.read_due_at(true) == Some(self.due))
            })
    }
}

impl HeldEvents {
    fn take_next(&mut self) -> Option<StreamEvent> {
        if let Some((update, queued_at)) = self.refused.take() {
            self.busy = None;
            return Some(StreamEvent::Telemetry { update, queued_at });
        }
        self.read_ahead.pop_front()
    }

    fn is_empty(&self) -> bool {
        self.refused.is_none() && self.read_ahead.is_empty()
    }

    /// The earliest observation time among the held frames, if any frame is held.
    fn first_frame_ms(&self) -> Option<i64> {
        let refused = self.refused.as_ref().map(|(update, _)| update.timestamp_ms);
        let read_ahead = self.read_ahead.iter().filter_map(|event| match event {
            StreamEvent::Telemetry { update, .. } => Some(update.timestamp_ms),
            _ => None,
        });
        refused.into_iter().chain(read_ahead).min()
    }
}

impl VehicleStreamRuntime {
    /// A blocked frame and the poll it yielded to, if any.
    fn busy_retry(&self) -> Option<&BusyFrameRetry> {
        self.held_frame.as_ref()?.busy.as_ref()
    }

    /// Process retained events before the queue.
    fn next_event(&mut self) -> Option<StreamEvent> {
        if let Some(held) = self.held_frame.as_mut() {
            let event = held.take_next();
            if held.is_empty() {
                self.held_frame = None;
            }
            if event.is_some() {
                return event;
            }
        }
        self.events.try_recv().ok()
    }

    /// Take every event queued now off the queue, behind the events already held and
    /// in the same order, so the orderly stop can see the times of the frames it may
    /// drop (review REV-CX-RECHECK-SSA, finding 3). The events are handled as if they
    /// were still queued.
    fn read_ahead(&mut self) {
        while let Ok(event) = self.events.try_recv() {
            self.held_frame
                .get_or_insert_with(HeldEvents::default)
                .read_ahead
                .push_back(event);
        }
    }

    /// A due snapshot can start a drive after movement already queued behind
    /// a blocked parked write. Look ahead without consuming the evidence or
    /// changing the order in which the normal drain will process it.
    fn motion_before_poll(&mut self) -> bool {
        let moving = |frame: &crate::tesla_stream::StreamUpdate| {
            FrameEvidence::from_stream(frame.shift_state.as_deref(), frame.speed, frame.power)
                .motion
        };
        let event_moves = |event: &StreamEvent| matches!(event, StreamEvent::Telemetry { update, .. } if moving(update));
        if let Some(held) = &self.held_frame
            && (held
                .refused
                .as_ref()
                .is_some_and(|(frame, _)| moving(frame))
                || held.read_ahead.iter().any(event_moves))
        {
            return true;
        }
        // Bound both work per turn and total read-ahead across retries.
        let queued = self.events.len();
        if queued == 0 {
            return false;
        }
        let held = self.held_frame.get_or_insert_with(HeldEvents::default);
        if queued
            > self
                .events
                .max_capacity()
                .saturating_sub(held.read_ahead.len())
        {
            return true;
        }
        for _ in 0..queued {
            let Ok(event) = self.events.try_recv() else {
                return true;
            };
            let blocks = event_moves(&event);
            held.read_ahead.push_back(event);
            if blocks {
                return true;
            }
        }
        false
    }

    /// Whether events are still queued, or read ahead and not yet handled.
    fn has_backlog(&self) -> bool {
        !self.events.is_empty()
            || self
                .held_frame
                .as_ref()
                .is_some_and(|held| !held.read_ahead.is_empty())
    }

    /// Whether nothing of this stream waits for the loop: no event is queued or held,
    /// its run goes on and it has not lost its credential access.
    fn is_quiet(&self) -> bool {
        self.held_frame.is_none()
            && self.events.is_empty()
            && !self.task.as_ref().is_some_and(JoinHandle::is_finished)
            && !self.sensitive_access_failure.load(Ordering::Acquire)
    }

    /// Keep a dequeued frame whose intake the window refused (issue #85), and in a
    /// direct recorder one whose write a busy catalogue writer did not let begin: the
    /// caller retries it, or a later stop stores it.
    fn hold_refused_frame(
        &mut self,
        scheduler: &VehicleScheduler,
        error: &CollectorError,
        update: Box<crate::tesla_stream::StreamUpdate>,
        queued_at: Instant,
    ) {
        let waits_for_writer = scheduler.is_direct_recorder() && busy_capture_begin(error);
        if waits_for_writer || matches!(error, CollectorError::CollectionWindowClosed(_)) {
            self.hold_front(update, queued_at);
        }
    }

    /// Put the dequeued frame ahead of any read-ahead and channel events.
    fn hold_front(&mut self, update: Box<crate::tesla_stream::StreamUpdate>, queued_at: Instant) {
        let held = self.held_frame.get_or_insert_with(HeldEvents::default);
        debug_assert!(held.refused.is_none());
        held.refused = Some((update, queued_at));
    }
}

impl Drop for VehicleStreamRuntime {
    fn drop(&mut self) {
        // `JoinHandle` detaches on drop.  Cancel instead: a detached stream
        // still has the credential manager and could outlive the collector.
        // The supervisor revokes `power_gate` synchronously on abort.
        if let Some(shutdown) = self._shutdown.take() {
            let _ = shutdown.send(());
            // The third production send of a stop signal (B2 fix round, P2, fourth
            // pass): witnessed like the others, so a path that must not signal
            // cannot do it through a drop.
            #[cfg(test)]
            supervised_test_log(LoopEvent::StopSignalSent {
                vehicle: self.vehicle_id.get(),
            });
        }
        if let Some(task) = self.task.as_ref() {
            task.abort();
        }
    }
}

/// The event channel of one stream run (C3 R28; C4 R49, R56 g): its capacity is
/// `STREAM_EVENT_CHANNEL_CAPACITY` (2048 frames, above the least
/// `K_STREAM_EVENT_CAPACITY` of 40), and the loop drains it at least every
/// `K_STREAM_DRAIN_CAP`.
fn new_stream_event_channel() -> (mpsc::Sender<StreamEvent>, mpsc::Receiver<StreamEvent>) {
    mpsc::channel(STREAM_EVENT_CHANNEL_CAPACITY)
}

#[cfg(test)]
#[allow(clippy::too_many_arguments)]
fn ensure_vehicle_stream(
    store: &HubStore,
    streams: &mut Vec<VehicleStreamRuntime>,
    vehicle_id: VehicleId,
    stream_vehicle_id: StreamVehicleId,
    auth: &CollectionAuth,
    client: &OwnerApi,
    health_timeout: Duration,
    stream_endpoint: Option<&str>,
    write_guard: Option<&RunWriteGuard>,
    telemetry_queued: Arc<tokio::sync::Notify>,
    short_wake_jitter: bool,
) -> bool {
    ensure_vehicle_stream_with_signal(store, streams, vehicle_id, stream_vehicle_id, auth, client,
        health_timeout, stream_endpoint, write_guard, telemetry_queued, short_wake_jitter, None)
}

#[allow(clippy::too_many_arguments)]
fn ensure_vehicle_stream_with_signal(
    store: &HubStore,
    streams: &mut Vec<VehicleStreamRuntime>,
    vehicle_id: VehicleId,
    stream_vehicle_id: StreamVehicleId,
    auth: &CollectionAuth,
    client: &OwnerApi,
    health_timeout: Duration,
    stream_endpoint: Option<&str>,
    write_guard: Option<&RunWriteGuard>,
    telemetry_queued: Arc<tokio::sync::Notify>,
    short_wake_jitter: bool,
    ready: Option<oneshot::Sender<()>>,
) -> bool {
    let CollectionAuth::Legacy {
        manager,
        fuse,
        refresh,
        region,
        ..
    } = auth;
    if refresh.has_sensitive_failure() {
        return false;
    }
    // Stream creation is synchronous at this call site. A contended fuse is
    // treated conservatively, so a sixth 401 cannot race a new stream.
    let Ok(fuse) = fuse.try_lock() else {
        return false;
    };
    if fuse.is_blown() {
        return false;
    }
    let refresh_failure = Some(Arc::clone(refresh));
    if streams.iter().any(|stream| stream.vehicle_id == vehicle_id) {
        return true;
    }
    let (events, receiver) = new_stream_event_channel();
    let power_gate = Arc::new(StreamPowerGate::default());
    let (shutdown, stop) = oneshot::channel();
    // Under test a run may be started by the test's own factory, after the checks
    // above: the loop's drains, stops and restarts then act on it as on any run.
    #[cfg(test)]
    let (stop, ready) = match supervised_test_stream_run(vehicle_id, &events, stop, ready) {
        Ok(task) => {
            streams.push(VehicleStreamRuntime {
                vehicle_id,
                power_gate,
                sensitive_access_failure: Arc::new(AtomicBool::new(false)),
                events: receiver,
                _shutdown: Some(shutdown),
                quiet: None,
                task: Some(task),
                held_frame: None,
            });
            return true;
        }
        Err(unused) => unused,
    };
    let endpoint = stream_endpoint
        .unwrap_or_else(|| streaming_endpoint(*region))
        .to_owned();
    #[cfg(not(test))]
    let supervisor_result = TeslaStreamSupervisor::new_legacy_auth(
        vehicle_id,
        stream_vehicle_id,
        Arc::clone(manager),
        *region,
        endpoint,
        client.legacy_auth_http_client(),
        events,
        store.clone(),
    );
    #[cfg(test)]
    let supervisor_result = TeslaStreamSupervisor::new_legacy_auth_for_test(
        vehicle_id,
        stream_vehicle_id,
        Arc::clone(manager),
        *region,
        endpoint,
        client.legacy_auth_http_client(),
        events,
    )
    .map(|supervisor| supervisor.with_audit_store(store.clone()));
    let supervisor = match supervisor_result {
        Ok(supervisor) => supervisor,
        Err(_) => {
            tracing::warn!("vehicle stream unavailable");
            return false;
        }
    };
    let mut supervisor = supervisor
        .with_health_timeout(health_timeout)
        .with_telemetry_wake(telemetry_queued)
        .with_power_gate(Arc::clone(&power_gate));
    // The run's audit rows are store mutations too (B2 fix round, P3b fix 2,
    // R-P3bF2-1): the stream's session and request receipts are written only while
    // the run's write guard allows.
    if let Some(guard) = write_guard {
        supervisor = supervisor.with_write_guard(guard.observer("stream-audit"));
    }
    let sensitive_access_failure = Arc::new(AtomicBool::new(false));
    let worker_sensitive_access_failure = Arc::clone(&sensitive_access_failure);
    let (quiet, quiet_stop) = oneshot::channel();
    let task = tokio::spawn(async move {
        let run = supervisor.run_with_first_attempt_signal(stop, Some(quiet_stop), short_wake_jitter, ready);
        tokio::pin!(run);
        let result = if let Some(refresh) = refresh_failure {
            tokio::select! {
                biased;
                () = refresh.wait_for_sensitive_failure() => {
                    Err(crate::tesla_stream::StreamSupervisorError::CredentialAuthorityUnavailable)
                }
                result = &mut run => result,
            }
        } else {
            run.await
        };
        if matches!(
            &result,
            Err(crate::tesla_stream::StreamSupervisorError::CredentialAuthorityUnavailable)
        ) {
            worker_sensitive_access_failure.store(true, Ordering::Release);
        }
        result
    }
    .instrument(tracing::Span::current()));
    streams.push(VehicleStreamRuntime {
        vehicle_id,
        power_gate,
        sensitive_access_failure,
        events: receiver,
        _shutdown: Some(shutdown),
        quiet: Some(quiet),
        task: Some(task),
        held_frame: None,
    });
    true
}

/// Sends every stream run the quiet stop (#86): a subscribed session stops reading
/// and sending at once, and no new attempt starts. Nothing goes on the wire, so it
/// may come before the credential unit's outcome is known; the ordinary stop
/// follows once it is.
fn quiet_all_streams(streams: &mut [VehicleStreamRuntime]) {
    for stream in streams.iter_mut() {
        if stream._shutdown.is_some() {
            #[cfg(test)]
            supervised_test_log(LoopEvent::QuietStopSent {
                vehicle: stream.vehicle_id.get(),
            });
            if let Some(quiet) = stream.quiet.take() {
                let _ = quiet.send(());
            }
        }
    }
}

/// Stop one car's stream (shutdown signal, at most 5 s for the run to end, then an
/// abort). It returns only once the task has ended, so no second run for the car
/// starts before its previous run has. The events still queued when the task ended
/// stay in its runtime, never dropped: the caller stores the frames among them and
/// removes the runtime (C3 R36, lossless storage).
async fn disconnect_vehicle_stream(streams: &mut [VehicleStreamRuntime], vehicle_id: VehicleId) {
    for stream in streams
        .iter_mut()
        .filter(|stream| stream.vehicle_id == vehicle_id)
    {
        if let Some(shutdown) = stream._shutdown.take() {
            let _ = shutdown.send(());
            #[cfg(test)]
            supervised_test_log(LoopEvent::StopSignalSent {
                vehicle: stream.vehicle_id.get(),
            });
        }
    }
    let deadline = Instant::now() + STREAM_SHUTDOWN_TIMEOUT;
    join_or_abort_selected_at(streams, &[vehicle_id], deadline).await;
}

/// Remove the runtimes of the stopped `selected` cars, except one that holds a frame
/// the closed window refused (issue #85): it stays, with the rest of its queue, for
/// the shutdown stop to store.
fn remove_stopped_streams(streams: &mut Vec<VehicleStreamRuntime>, selected: &[VehicleId]) {
    streams.retain(|stream| {
        !selected.contains(&stream.vehicle_id) || stream.held_frame.is_some()
    });
}

/// Store the frames among events a stopped stream left queued (C3 R36: frames
/// already queued when a stream is stopped are stored too). A frame the closed window
/// refuses is held, and the frames behind it stay queued (issue #85). The control events
/// among them (healthy, outage, offline, rejection) describe a run that is over
/// and change nothing.
///
/// In a direct recorder a frame that meets a busy catalogue writer is retried like one
/// of a running stream ([`retry_busy_stream_frame`]). The orderly stop has no time for
/// that and sets it aside with the rest.
///
/// Every frame is its own transaction, so a run's write guard (`write_fence`, set by the
/// final stop's budget) is looked at immediately before each one: the first frame that
/// finds it refuse is not written, nor is any later one, and the stop is the sensitive
/// failure (B2 fix round, P2, fourth pass; P3b fix 2: the guard is the fence and the
/// retained admission).
///
/// The orderly stop also gives `stop_time` (STREAM-PACE, review finding 5): a frame
/// found at or after its end of frame writes is not written, nor is any frame behind it; they are
/// noted in `unwritten`, and the stop records them as a gap from the first unwritten
/// frame of all its streams in one write ([`record_stream_stop_gap`]).
async fn store_queued_stream_frames(
    store: &HubStore,
    scheduler: &mut VehicleScheduler,
    stream: &mut VehicleStreamRuntime,
    projection_car_ids: &mut HashMap<VehicleId, StreamContext>,
    write_fence: Option<&RunWriteGuard>,
    stop_time: Option<&StreamStopTime>,
    unwritten: &mut UnwrittenFrames,
) -> Result<(), CollectorError> {
    while let Some(event) = stream.next_event() {
        if let StreamEvent::Telemetry { update, queued_at } = event {
            if frame_writes_fenced(write_fence) {
                return Err(CollectorError::SensitiveAccessUnavailable);
            }
            if stop_writes_spent(scheduler, stop_time) {
                set_aside_unwritten_stream_frames(stream, &update, unwritten);
                return Ok(());
            }
            if let Err(error) = process_stream_telemetry_inner(
                store,
                scheduler,
                stream.vehicle_id,
                &update,
                queued_at,
                projection_car_ids,
                false,
            ) {
                if stop_time.is_some() && matches!(&error, CollectorError::Store(_)) {
                    set_aside_unwritten_stream_frames(stream, &update, unwritten);
                    unwritten.store_failed = true;
                    return Err(error);
                }
                stream.hold_refused_frame(scheduler, &error, update, queued_at);
                retry_busy_stream_frame(
                    store,
                    scheduler,
                    stream,
                    projection_car_ids,
                    Some(error),
                    false,
                )
                .await?;
            }
        }
    }
    Ok(())
}

/// Whether the orderly stop's time for frame writes, if it has one, is spent, by the
/// grant as it stands now (STREAM-STOP-ALLOWANCE).
fn stop_writes_spent(scheduler: &VehicleScheduler, stop_time: Option<&StreamStopTime>) -> bool {
    stop_time.is_some_and(|stop| scheduler.clock.mono_now() >= stop.limits().frames_until)
}

/// How long after [`STREAM_STOP_WRITE_ALLOWANCE`] the orderly stop may still start its
/// one gap write (STREAM-PACE, re-check finding 1): the frame commit already running
/// at the cut-off may end late, and the write may wait up to the store's five-second
/// busy timeout, so a write started by 22 s ends by 27 s, inside the collector's 30 s
/// allowance (measured from the moment the collector saw the stop) with room for the
/// lease release. Later, the gap is not written and the stop is not recorded.
const STREAM_STOP_GAP_WRITE_GRACE: Duration = Duration::from_secs(2);

/// What the stop's gap write must find left of the granted stop allowance when it
/// starts (STREAM-STOP-ALLOWANCE): the store's five-second busy timeout, which the
/// write may wait, and three seconds for the lease release and the joins. With the
/// default allowance this is the 22 s start of [`STREAM_STOP_GAP_WRITE_GRACE`].
const STREAM_STOP_GAP_WRITE_RESERVE: Duration = crate::runtime::operator::authority::COLLECTOR_STOP_WAIT
    .saturating_sub(STREAM_STOP_WRITE_ALLOWANCE)
    .saturating_sub(STREAM_STOP_GAP_WRITE_GRACE);
const _: () = assert!(STREAM_STOP_GAP_WRITE_RESERVE.as_secs() == 8);

/// The orderly stop's time limits on the scheduler's clock (STREAM-STOP-ALLOWANCE):
/// the end of its frame writes, and the latest start of its one gap write, or `None`
/// when the granted allowance is too short to hold that write at all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct StreamStopLimits {
    frames_until: Instant,
    gap_write_by: Option<Instant>,
}

/// The limits of an orderly stop that began at `stop_began` with `granted` of the
/// supervisor's allowance left (`None`: the collector's default, the supervisor's
/// [`COLLECTOR_STOP_WAIT`](crate::runtime::operator::authority::COLLECTOR_STOP_WAIT)).
/// Frames are written while the grant less the teardown reserve lasts, never longer
/// than [`STREAM_STOP_WRITE_ALLOWANCE`]; the gap write starts no later than
/// [`STREAM_STOP_GAP_WRITE_GRACE`] after that, and only while
/// [`STREAM_STOP_GAP_WRITE_RESERVE`] of the grant remains. The default gives today's
/// 20 s and 22 s.
fn stream_stop_limits(stop_began: Instant, granted: Option<Duration>) -> StreamStopLimits {
    let default = crate::runtime::operator::authority::COLLECTOR_STOP_WAIT;
    let granted = granted.unwrap_or(default).min(default);
    let frames = granted
        .saturating_sub(crate::runtime::shutdown::TEARDOWN_RESERVE)
        .min(STREAM_STOP_WRITE_ALLOWANCE);
    let gap_write_by = granted
        .checked_sub(STREAM_STOP_GAP_WRITE_RESERVE)
        .map(|latest| stop_began + latest.min(frames + STREAM_STOP_GAP_WRITE_GRACE));
    StreamStopLimits {
        frames_until: stop_began + frames,
        gap_write_by,
    }
}

/// The orderly stop's time (STREAM-STOP-ALLOWANCE): its start on the scheduler's clock
/// and on the system clock, read together, and the supervisor's grant, which is read at
/// every check. The grant is measured from that one start (review REV-CX-SSA, finding
/// 2), so no delay in delivering it lengthens it, and a deadline given or shortened
/// while the stop runs bounds every check after it (finding 1).
#[derive(Clone, Debug)]
struct StreamStopTime {
    began: Instant,
    began_at: std::time::Instant,
    grant: StopGrant,
}

impl StreamStopTime {
    /// A stop beginning now, at `began` on the scheduler's clock.
    fn begin(began: Instant, grant: StopGrant) -> Self {
        Self {
            began,
            began_at: std::time::Instant::now(),
            grant,
        }
    }

    /// A stop beginning at `began` with `granted` of the supervisor's allowance left
    /// (`None`: the default), measured from the same moment.
    #[cfg(test)]
    fn granted(began: Instant, granted: Option<Duration>) -> Self {
        let began_at = std::time::Instant::now();
        let grant = granted.map_or_else(StopGrant::default, |granted| StopGrant::within(began_at + granted));
        Self {
            began,
            began_at,
            grant,
        }
    }

    /// The stop's limits by the grant as it stands now.
    fn limits(&self) -> StreamStopLimits {
        let granted = self
            .grant
            .deadline()
            .map(|deadline| deadline.saturating_duration_since(self.began_at));
        stream_stop_limits(self.began, granted)
    }
}

/// The frames the orderly stop could not write, over every stream it stops:
/// the earliest timestamp, its vehicle, their count and whether a store write failed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct UnwrittenFrames {
    first: Option<(i64, VehicleId)>,
    count: usize,
    store_failed: bool,
}

impl UnwrittenFrames {
    fn note(&mut self, vehicle_id: VehicleId, timestamp_ms: i64) {
        if self.first.is_none_or(|(first_ms, _)| timestamp_ms < first_ms) {
            self.first = Some((timestamp_ms, vehicle_id));
        }
        self.count += 1;
    }
}

/// The orderly stop's gap (STREAM-PACE, re-check finding 1): whether the stop record
/// started its `hub_stopped` gap early (`settle`), the frames left unwritten, and
/// whether a gap write that was due did not commit (`unrecorded`). An unrecorded gap
/// makes the stop unrecorded for the lease decision ([`DrainBudget::stop_record`]).
#[derive(Clone, Copy, Debug, Default)]
struct StreamStopGap {
    settle: bool,
    unwritten: UnwrittenFrames,
    unrecorded: bool,
    /// The stop record written before the frames did not commit (review REV-CX-SSA,
    /// finding 4): a gap write the grant cannot hold then leaves no stop recorded.
    record_missing: bool,
}

/// `first` and every frame still queued behind it, none of them written (STREAM-PACE,
/// review finding 5): they are noted for the stop's one gap write.
fn set_aside_unwritten_stream_frames(
    stream: &mut VehicleStreamRuntime,
    first: &crate::tesla_stream::StreamUpdate,
    unwritten: &mut UnwrittenFrames,
) {
    unwritten.note(stream.vehicle_id, first.timestamp_ms);
    while let Some(event) = stream.next_event() {
        if let StreamEvent::Telemetry { update, .. } = event {
            unwritten.note(stream.vehicle_id, update.timestamp_ms);
        }
    }
}

/// The orderly stop's one gap write, for all its streams (STREAM-PACE, re-check
/// finding 1), made only while the stop allowance remains: it starts no later than
/// the latest start [`stream_stop_limits`] gives by the grant as it stands at the
/// write, and the loss fence is looked at immediately before it. When the granted
/// allowance cannot hold the write it is not tried: the stop record written before,
/// if it committed, stays as it is, the stop counts as unrecorded and the log says why
/// (STREAM-STOP-ALLOWANCE; review REV-CX-SSA, finding 4). It moves the open `hub_stopped` gap to the first
/// unwritten frame, or forward to the stop time from the last durable frame the stop
/// record started it at. Until it commits, the gap stays where the stop record put it
/// (never later than the first frame that could be dropped) and the stop counts as
/// unrecorded, so the lease is left to expire.
fn record_stream_stop_gap(
    store: &HubStore,
    scheduler: &VehicleScheduler,
    write_fence: Option<&RunWriteGuard>,
    stop_time: &StreamStopTime,
    gap: &mut StreamStopGap,
) -> Result<(), CollectorError> {
    let first = gap.unwritten.first;
    if !gap.settle && first.is_none() {
        return Ok(());
    }
    gap.unrecorded = true;
    let Some(write_by) = stop_time.limits().gap_write_by else {
        if gap.record_missing {
            tracing::warn!(
                unwritten = gap.unwritten.count,
                reserve_ms = STREAM_STOP_GAP_WRITE_RESERVE.as_millis() as u64,
                diagnosis = "stream_stop_allowance_too_short",
                "the stop allowance the supervisor granted is too short for the stream stop \
                 gap write, and the stop record before it did not commit: no stop is \
                 recorded and the lease is left to expire"
            );
        } else {
            tracing::warn!(
                unwritten = gap.unwritten.count,
                reserve_ms = STREAM_STOP_GAP_WRITE_RESERVE.as_millis() as u64,
                diagnosis = "stream_stop_allowance_too_short",
                "the stop allowance the supervisor granted is too short for the stream stop \
                 gap write; the earlier stop record stands and the stop counts as unrecorded"
            );
        }
        return Ok(());
    };
    if scheduler.clock.mono_now() >= write_by {
        tracing::warn!(
            unwritten = gap.unwritten.count,
            diagnosis = "stream_stop_allowance_spent",
            "the stop allowance was spent before the stream stop gap could be recorded"
        );
        return Ok(());
    }
    if frame_writes_fenced(write_fence) {
        return Err(CollectorError::SensitiveAccessUnavailable);
    }
    if let Err(error) =
        store.settle_stream_stop_gap(first.map(|(first_ms, _)| first_ms), scheduler.wall_or_last())
    {
        tracing::warn!(
            unwritten = gap.unwritten.count,
            diagnosis = "stream_stop_gap_unrecorded",
            "the stream stop gap could not be recorded"
        );
        return Err(error.into());
    }
    gap.unrecorded = false;
    if let Some((first_ms, vehicle_id)) = first {
        let diagnosis = if gap.unwritten.store_failed {
            "stream_stop_frame_write_failed"
        } else {
            "stream_stop_allowance_spent"
        };
        tracing::warn!(
            unwritten = gap.unwritten.count,
            first_unwritten_ms = first_ms,
            diagnosis,
            "Tesla stream frames left unwritten at the stop were recorded as a gap"
        );
        #[cfg(test)]
        supervised_test_log(LoopEvent::UnwrittenFramesRecorded {
            vehicle: vehicle_id.get(),
            first_ms,
            unwritten: gap.unwritten.count,
        });
        #[cfg(not(test))]
        let _ = vehicle_id;
    }
    Ok(())
}

/// The earliest time the orderly stop's record may start its gap at, over the cars
/// whose streams still hold queued frames (STREAM-PACE, re-check finding 1): the stop
/// may yet drop those frames. Each such car gives its last durable frame of this run,
/// or, with none stored yet, its latest stored observation (review REV-CX-SSA, finding
/// 3), and the earliest of the frames it holds: the queue is read ahead for their own
/// observation times, which can precede the car's last poll (review REV-CX-RECHECK-SSA,
/// finding 3). A queue holding only control events adds nothing, as no frame of it can
/// be dropped (review REV-CX-RECHECK-SSA, new finding). A car with no stored
/// observation adds only its frames: the handback does not count it covered (#102).
fn queued_stream_frames_floor_ms(
    streams: &mut [VehicleStreamRuntime],
    projection_car_ids: &HashMap<VehicleId, StreamContext>,
    scheduler: &VehicleScheduler,
) -> Option<i64> {
    let mut floor: Option<i64> = None;
    for stream in streams.iter_mut() {
        stream.read_ahead();
        let Some(first_frame_ms) = stream.held_frame.as_ref().and_then(HeldEvents::first_frame_ms) else {
            continue;
        };
        let durable = projection_car_ids
            .get(&stream.vehicle_id)
            .and_then(|context| context.last_stream_timestamp_ms);
        let stored = if durable.is_none() {
            scheduler
                .vehicles
                .get(&stream.vehicle_id)
                .and_then(|vehicle| vehicle.last_stored_obs_ms)
        } else {
            None
        };
        floor = [floor, Some(first_frame_ms), durable, stored].into_iter().flatten().min();
    }
    floor
}

/// Stop one car's stream and store the frames it left queued (C3 R28, R36).
async fn stop_vehicle_stream(
    store: &HubStore,
    scheduler: &mut VehicleScheduler,
    streams: &mut Vec<VehicleStreamRuntime>,
    vehicle_id: VehicleId,
    projection_car_ids: &mut HashMap<VehicleId, StreamContext>,
) -> Result<(), CollectorError> {
    disconnect_vehicle_stream(streams, vehicle_id).await;
    let mut result = Ok(());
    for stream in streams
        .iter_mut()
        .filter(|stream| stream.vehicle_id == vehicle_id)
    {
        let stored = store_queued_stream_frames(
            store,
            scheduler,
            stream,
            projection_car_ids,
            None,
            None,
            &mut UnwrittenFrames::default(),
        )
        .await;
        if result.is_ok() {
            result = stored;
        }
    }
    remove_stopped_streams(streams, &[vehicle_id]);
    result
}

/// Poll the tasks of the `selected` cars' runs where they are, and be ready once none
/// is left. A task's handle stays in its runtime until the task has ended (it is
/// cleared only when the join returned), so whoever drops this wait, or the future that
/// holds it, leaves the handle to [`VehicleStreamRuntime`]'s own `Drop`, which aborts
/// the task: a stopped run never outlives the collector with the credential manager,
/// whatever cancels the stop (B2 fix round, P2).
fn poll_selected_tasks(
    streams: &mut [VehicleStreamRuntime],
    selected: &[VehicleId],
    context: &mut std::task::Context<'_>,
) -> std::task::Poll<()> {
    let mut pending = false;
    for stream in streams
        .iter_mut()
        .filter(|stream| selected.contains(&stream.vehicle_id))
    {
        let Some(task) = stream.task.as_mut() else {
            continue;
        };
        if std::pin::Pin::new(task).poll(context).is_ready() {
            // The run's own result is not read: a stop the collector asked for is
            // not an error of the run.
            stream.task = None;
        } else {
            pending = true;
        }
    }
    if pending {
        std::task::Poll::Pending
    } else {
        std::task::Poll::Ready(())
    }
}

/// Wait until every `selected` run's task has ended.
async fn join_selected_tasks(streams: &mut [VehicleStreamRuntime], selected: &[VehicleId]) {
    std::future::poll_fn(|context| poll_selected_tasks(streams, selected, context)).await;
}

/// Ask every `selected` run's task to abort (it has ended once its handle is joined).
fn abort_selected_tasks(streams: &[VehicleStreamRuntime], selected: &[VehicleId]) {
    for stream in streams
        .iter()
        .filter(|stream| selected.contains(&stream.vehicle_id))
    {
        if let Some(task) = stream.task.as_ref() {
            task.abort();
        }
    }
}

/// Wait for the `selected` runs' tasks to end by `deadline` and abort the ones that
/// have not, then join the abort: every task has ended when this returns, so no second
/// run of its car can overlap it. The handles stay owned by their runtimes meanwhile.
async fn join_or_abort_selected_at(
    streams: &mut [VehicleStreamRuntime],
    selected: &[VehicleId],
    deadline: Instant,
) {
    if tokio::time::timeout_at(deadline, join_selected_tasks(streams, selected))
        .await
        .is_err()
    {
        abort_selected_tasks(streams, selected);
        join_selected_tasks(streams, selected).await;
    }
}

/// Whether any `selected` run still holds a task that has not been joined.
fn selected_tasks_remain(streams: &[VehicleStreamRuntime], selected: &[VehicleId]) -> bool {
    streams
        .iter()
        .any(|stream| selected.contains(&stream.vehicle_id) && stream.task.is_some())
}

/// Stop the runs of `vehicle_ids` together and store the frames they left (C3 R28,
/// R36, B2 clarification 3). Every selected run is signalled before any is joined, and
/// their five-second deadlines run concurrently, so n stuck runs cost five seconds,
/// not 5n. While they wind down the loop keeps draining: the continuing streams
/// completely, and the selected ones for their telemetry only (their control events
/// describe a run that is ending and must not re-admit it). A run that is still
/// alive at its deadline is aborted and joined, and a runtime is removed only after
/// its task has ended, so no replacement of it starts early. What the drains found
/// (a rejection, an ended run, a terminal error) goes to `pending` for the loop's
/// next settlement.
async fn stop_vehicle_streams(
    store: &HubStore,
    scheduler: &mut VehicleScheduler,
    streams: &mut Vec<VehicleStreamRuntime>,
    vehicle_ids: &[VehicleId],
    projection_car_ids: &mut HashMap<VehicleId, StreamContext>,
    pending: &mut StreamDrainResult,
    budget: &mut DrainBudget,
) -> Result<(), CollectorError> {
    let selected: Vec<VehicleId> = {
        let mut selected = Vec::new();
        for id in vehicle_ids {
            if !selected.contains(id) && streams.iter().any(|stream| stream.vehicle_id == *id) {
                selected.push(*id);
            }
        }
        selected
    };
    if selected.is_empty() {
        return Ok(());
    }
    let now = scheduler.clock.mono_now();
    for id in &selected {
        scheduler.stream_session_ended(*id, now);
    }
    // Every signal goes out before any join.
    for stream in streams
        .iter_mut()
        .filter(|stream| selected.contains(&stream.vehicle_id))
    {
        if let Some(shutdown) = stream._shutdown.take() {
            let _ = shutdown.send(());
            #[cfg(test)]
            supervised_test_log(LoopEvent::StopSignalSent {
                vehicle: stream.vehicle_id.get(),
            });
        }
    }
    let deadline = Instant::now() + stream_shutdown_timeout();
    // The handles stay in their runtimes while the runs wind down, so a stop that is
    // dropped half way leaves them to the runtimes' `Drop` (abort) and not detached.
    let mut overdue_handled = false;
    while selected_tasks_remain(streams, &selected) {
        let drain_at = budget.deadline();
        enum Step {
            Drain,
            Joined,
            Overdue,
        }
        let step = {
            let joined = join_selected_tasks(streams, &selected);
            tokio::pin!(joined);
            tokio::select! {
                biased;
                () = tokio::time::sleep_until(deadline), if !overdue_handled => Step::Overdue,
                () = &mut joined => Step::Joined,
                () = tokio::time::sleep_until(drain_at) => Step::Drain,
            }
        };
        match step {
            Step::Joined => {}
            Step::Overdue => {
                // Abort what is still alive; the loop then joins the aborts, still
                // draining at the shared deadline.
                overdue_handled = true;
                abort_selected_tasks(streams, &selected);
            }
            Step::Drain => {
                // The test seam may hold a stop's drain before it writes anything.
                supervised_test_gate("stop-drain").await;
                if budget.writes_fenced() {
                    // The run's admission was lost while the stop waited: no frame
                    // is written, the runs this call is stopping end here.
                    abort_selected_tasks(streams, &selected);
                    join_selected_tasks(streams, &selected).await;
                    return Err(CollectorError::SensitiveAccessUnavailable);
                }
                budget.mark();
                let drained = match drain_stream_events_while_stopping(
                    store,
                    scheduler,
                    streams,
                    projection_car_ids,
                    &selected,
                    budget.write_fence.as_ref(),
                    budget.stop_time.as_ref(),
                )
                .await
                {
                    Ok(drained) => drained,
                    Err(error) => {
                        // The runs this call is stopping are aborted and joined: none
                        // may outlive it with the credential manager.
                        abort_selected_tasks(streams, &selected);
                        join_selected_tasks(streams, &selected).await;
                        return Err(error);
                    }
                };
                apply_gate_revocations(scheduler, streams);
                budget.note_backlog(drained.backlog);
                pending.absorb(drained);
            }
        }
    }
    // The tasks have ended, so their bounded queues are stable: store what they hold,
    // unless the run's admission was lost since (the queued frames are dropped with
    // their runtimes).
    if budget.writes_fenced() {
        streams.retain(|stream| !selected.contains(&stream.vehicle_id));
        return Err(CollectorError::SensitiveAccessUnavailable);
    }
    let mut result = Ok(());
    for stream in streams
        .iter_mut()
        .filter(|stream| selected.contains(&stream.vehicle_id))
    {
        let stored = store_queued_stream_frames(
            store,
            scheduler,
            stream,
            projection_car_ids,
            budget.write_fence.as_ref(),
            budget.stop_time.as_ref(),
            &mut budget.stop_gap.unwritten,
        )
        .await;
        if result.is_ok() {
            result = stored;
        }
    }
    // The orderly stop records the gap of all its streams in one write (re-check
    // finding 1).
    if let Some(stop_time) = budget.stop_time.as_ref() {
        let recorded = record_stream_stop_gap(
            store,
            scheduler,
            budget.write_fence.as_ref(),
            stop_time,
            &mut budget.stop_gap,
        );
        if result.is_ok() {
            result = recorded;
        }
    }
    remove_stopped_streams(streams, &selected);
    result
}

/// Stop every stream (the orderly stop, or a credential stop) and store the frames
/// they left queued (C3 R28, R36, B2 clarification 3). It is the same stop as a
/// settings stop: every signal first, concurrent deadlines, and the loop keeps its
/// drain deadline while the runs wind down (`stop_vehicle_streams`).
async fn stop_all_streams_and_store(
    store: &HubStore,
    scheduler: &mut VehicleScheduler,
    streams: &mut Vec<VehicleStreamRuntime>,
    projection_car_ids: &mut HashMap<VehicleId, StreamContext>,
    pending: &mut StreamDrainResult,
    budget: &mut DrainBudget,
) -> Result<(), CollectorError> {
    let ids: Vec<VehicleId> = streams.iter().map(|stream| stream.vehicle_id).collect();
    let result = stop_vehicle_streams(
        store,
        scheduler,
        streams,
        &ids,
        projection_car_ids,
        pending,
        budget,
    )
    .await;
    // A runtime that held no task is gone with the rest; one holding a frame the
    // closed window refused stays for the shutdown stop (issue #85).
    streams.retain(|stream| stream.held_frame.is_some());
    result
}

/// The streams of cars that are not among `configured` (the cars the scheduler
/// holds), which the caller stops. The caller reads the set before this awaits, so
/// no borrow of the scheduler is held across the stops.
fn streams_not_in_scheduler(
    streams: &[VehicleStreamRuntime],
    configured: &HashSet<VehicleId>,
) -> Vec<VehicleId> {
    streams
        .iter()
        .map(|stream| stream.vehicle_id)
        .filter(|vehicle_id| !configured.contains(vehicle_id))
        .collect()
}

/// Whether an error is Tesla saying the car is in service (C3 R42, R52): a 405
/// whose error text says so, on either wire. It is the `InService` class of the
/// one classifier, so the rule has one home.
fn is_vehicle_in_service(error: &CollectorError) -> bool {
    classify(
        error,
        RequestKind::Read,
        crate::config::CollectorMode::Legacy,
    ) == ErrorClass::InService
}

/// The Owner API error inside a collector error, if it holds one (C3 R42): the
/// bare error and the one a credential-fused request wraps.
fn owner_api_error(error: &CollectorError) -> Option<&OwnerApiError> {
    match error {
        CollectorError::OwnerApi(error)
        | CollectorError::OwnerApiAuth(OwnerApiAuthError::Owner(error)) => Some(error),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum StreamAuthenticationTransition {
    #[default]
    NoChange,
    Rejected,
    Authenticated,
}

#[cfg(test)]
async fn drain_stream_events(
    store: &HubStore,
    scheduler: &mut VehicleScheduler,
    streams: &mut [VehicleStreamRuntime],
) -> Result<StreamAuthenticationTransition, CollectorError> {
    let mut projection_car_ids = HashMap::new();
    let result =
        drain_stream_events_with_cache(store, scheduler, streams, &mut projection_car_ids).await?;
    if let Some(error) = result.terminal_error {
        Err(error)
    } else {
        Ok(result.transition)
    }
}

#[derive(Default)]
struct StreamDrainResult {
    transition: StreamAuthenticationTransition,
    backlog: bool,
    terminal_error: Option<CollectorError>,
    /// The cars whose stream run ended with an error that is not terminal (C3
    /// R28, C4 R56 e): the scheduler has counted it and set the run spacing, and the
    /// loop removes the ended runtime so a later run can start.
    ended: Vec<VehicleId>,
}

impl StreamDrainResult {
    /// Whether the drains left nothing for the loop to act on.
    fn is_settled(&self) -> bool {
        self.transition == StreamAuthenticationTransition::NoChange
            && !self.backlog
            && self.terminal_error.is_none()
            && self.ended.is_empty()
    }

    /// Folds the result of a later drain into this one: a rejection outranks an
    /// authentication, the ended runs add up, the first terminal error stays, and
    /// the backlog is the later drain's.
    fn absorb(&mut self, later: StreamDrainResult) {
        use StreamAuthenticationTransition::{Authenticated, NoChange, Rejected};
        self.transition = match (self.transition, later.transition) {
            (Rejected, _) | (_, Rejected) => Rejected,
            (Authenticated, _) | (_, Authenticated) => Authenticated,
            (NoChange, NoChange) => NoChange,
        };
        self.ended.extend(later.ended);
        if self.terminal_error.is_none() {
            self.terminal_error = later.terminal_error;
        }
        self.backlog = later.backlog;
    }
}

/// The stream queues, lent to a wait on Owner API or credential work so the events
/// keep being committed meanwhile (C3 R11; C4 R56 g). C4 waits 10 s for room in a
/// queue of 40 and then ends the run, so a REST or authentication wait that
/// lasted tens of seconds (a list, a refresh, a confirmation read) would lose
/// the stream's telemetry if nothing drained meanwhile. Each drain stores the
/// telemetry and notes the evidence exactly as the loop's own drain does; what
/// the loop must act on (an ended run, a rejection, a terminal error) is kept in
/// `pending` and settled at the loop's next drain.
struct StreamPump<'a> {
    store: &'a HubStore,
    streams: &'a mut [VehicleStreamRuntime],
    projection_car_ids: &'a mut HashMap<VehicleId, StreamContext>,
    pending: &'a mut StreamDrainResult,
    /// The instant of the previous drain, shared by every wait of the loop.
    budget: &'a mut DrainBudget,
}

/// The shared drain deadline (C3 R2, R11, C4 R56 g, B2 clarification 3). The bound
/// of `K_STREAM_DRAIN_CAP` is measured between consecutive drains, whatever the loop
/// waited for in between: a list, a read, a credential, enrichment, export replay, a
/// stream stop or the ordinary sleep. Every path records the instant just before it
/// drains, and the next drain is due at that instant plus the cap, so one wait
/// starting late in the interval cannot push the next drain a whole cap further out.
/// An expired deadline is serviced at once when a wait begins.
///
/// It reads the async runtime's monotonic timer, which paused test time moves, and
/// not the scheduler's clock: a narrow exception, because only the runtime's timer
/// can wake the loop. Due times, persisted values and the R40 evidence ages still
/// read the scheduler's clock.
#[derive(Clone, Debug)]
struct DrainBudget {
    // Shared only by the current run. A permit also survives a send
    // just before the scheduler begins waiting.
    telemetry_queued: Arc<tokio::sync::Notify>,
    last: Instant,
    /// A backlog stayed in a queue: the next drain is due now.
    backlog: bool,
    /// The run's write guard, once the loop guards its frame writes with it (B2 fix
    /// round, P2, third pass; P3b fix 2: the fence and the retained admission): a
    /// drain that finds it refuse writes no frame.
    write_fence: Option<RunWriteGuard>,
    /// The orderly stop's time, whose limits end its frame writes (STREAM-PACE, review
    /// finding 5) and its gap write's start (STREAM-STOP-ALLOWANCE): no frame is
    /// written at or after the end of frame writes.
    stop_time: Option<StreamStopTime>,
    /// The orderly stop's gap (STREAM-PACE, re-check finding 1).
    stop_gap: StreamStopGap,
    /// The instant of every drain, for the tests that prove the interval between
    /// two of them.
    #[cfg(test)]
    marks: Vec<Instant>,
}

/// Whether a drain's write `guard`, if it has one, refuses: the frame about to be
/// written must not be (every frame is a transaction of its own).
fn frame_writes_fenced(guard: Option<&RunWriteGuard>) -> bool {
    guard.is_some_and(|guard| guard.refused("stream-frame"))
}

impl DrainBudget {
    fn new(now: Instant) -> Self {
        Self {
            telemetry_queued: Arc::default(),
            last: now,
            backlog: false,
            write_fence: None,
            stop_time: None,
            stop_gap: StreamStopGap::default(),
            #[cfg(test)]
            marks: Vec::new(),
        }
    }

    /// Guard the frame writes of every later drain with the run's write guard.
    fn guard_writes_with(&mut self, guard: impl Into<RunWriteGuard>) {
        self.write_fence = Some(guard.into());
    }

    /// Bound the frame writes of every later drain, and the gap write, by the limits of
    /// `stop` (the orderly stop), read at each check (STREAM-STOP-ALLOWANCE).
    fn limit_stop_writes(&mut self, stop: StreamStopTime) {
        self.stop_time = Some(stop);
    }

    /// The stop record written before the frames (review REV-CX-SSA, finding 4): the
    /// gap write's diagnostics say whether one stands.
    fn note_stop_record(&mut self, stop: StopRecord) {
        self.stop_gap.record_missing = stop == StopRecord::Unrecorded;
    }

    /// The stop record started its gap at a last durable frame, so the stop's gap
    /// write is due even with every frame written (re-check finding 1).
    fn settle_stop_gap(&mut self) {
        self.stop_gap.settle = true;
    }

    /// The stop record the lease decision reads (re-check finding 1): a stop gap write
    /// that was due and did not commit makes a recorded stop unrecorded.
    fn stop_record(&self, stop: StopRecord) -> StopRecord {
        if self.stop_gap.unrecorded {
            StopRecord::Unrecorded
        } else {
            stop
        }
    }

    /// Whether the write guard refuses: no frame may be written after it.
    fn writes_fenced(&self) -> bool {
        frame_writes_fenced(self.write_fence.as_ref())
    }

    /// A drain starts now: call it immediately before draining.
    fn mark(&mut self) {
        self.last = Instant::now();
        self.backlog = false;
        #[cfg(test)]
        {
            self.marks.push(self.last);
            supervised_test_log(LoopEvent::Drain(self.last));
        }
    }

    /// Record a drain as having begun at `at` (the tests place one in the past).
    #[cfg(test)]
    fn mark_at_for_test(&mut self, at: Instant) {
        self.last = at;
        self.backlog = false;
        self.marks.push(at);
    }

    /// What the drain that just ran left: a backlog needs the next drain at once.
    fn note_backlog(&mut self, backlog: bool) {
        self.backlog = backlog;
    }

    /// When the next drain is due.
    fn deadline(&self) -> Instant {
        if self.backlog {
            self.last
        } else {
            deadline_after(self.last, K_STREAM_DRAIN_CAP)
        }
    }

    /// How much of the interval is left at `now`; zero once the deadline has passed.
    fn remaining(&self, now: Instant) -> Duration {
        self.deadline().saturating_duration_since(now)
    }
}

/// How long the loop's ordinary sleep lasts (C3 R2, R11, B2 clarification 3): the
/// planned wait, ended by the shared drain deadline when streams are running, so a
/// tail of enrichment and replay cannot stretch the interval between two drains. A
/// shorter planned wait is kept, an expired deadline gives zero and no stream leaves
/// the wait unchanged.
fn drain_bounded_sleep(planned: Duration, remaining: Duration, has_streams: bool) -> Duration {
    if has_streams {
        planned.min(remaining)
    } else {
        planned
    }
}

/// What is left of the loop floor in an iteration that did nothing (C3 R11, B2
/// clarification 3): two such iterations start at least `K_LOOP_FLOOR` apart, whatever
/// drained or ended the sleep meanwhile. An iteration that did work has no floor.
fn idle_floor_remaining(started: Instant, now: Instant, idle: bool) -> Duration {
    if idle {
        K_LOOP_FLOOR.saturating_sub(now.saturating_duration_since(started))
    } else {
        Duration::ZERO
    }
}

impl StreamPump<'_> {
    /// Whether there is any queue to drain.
    fn armed(&self) -> bool {
        !self.streams.is_empty()
    }

    /// When the next drain is due (see [`DrainBudget`]).
    fn deadline(&self) -> Instant {
        self.budget.deadline()
    }

    /// Whether a backlog asks for the next drain at once.
    fn backlog(&self) -> bool {
        self.budget.backlog
    }

    /// Whether the loop has nothing to do for its streams: every queue is empty and
    /// every run goes on, and no earlier drain left anything for the loop's next pass.
    fn is_quiet(&self) -> bool {
        !self.backlog()
            && self.pending.is_settled()
            && self.streams.iter().all(VehicleStreamRuntime::is_quiet)
    }

    /// One drain, with the gate revocations it asks for applied at once. The
    /// budget records the instant first, and what the drain left decides when the
    /// next one is due: at once while a backlog remains, else at the cap.
    async fn drain(&mut self, scheduler: &mut VehicleScheduler) -> Result<(), CollectorError> {
        self.budget.mark();
        let drained = drain_stream_events_with_cache(
            self.store,
            scheduler,
            self.streams,
            self.projection_car_ids,
        )
        .await?;
        apply_gate_revocations(scheduler, self.streams);
        self.budget.note_backlog(drained.backlog);
        self.pending.absorb(drained);
        Ok(())
    }

    /// A completed read of `vehicle_id` and a frame can be ready together, and
    /// [`Self::while_waiting`] takes the read first. Store what that car's stream
    /// holds before the read is judged, in as many ordinary drains as those events
    /// fill. Only a stored frame is noted, so a duplicate or late one cannot
    /// overrule a Park. A writer that is still busy keeps its frames for a later
    /// drain and returns its error: the reply cannot yet be judged against them.
    async fn drain_before_reply(
        &mut self,
        scheduler: &mut VehicleScheduler,
        vehicle_id: VehicleId,
    ) -> Result<Option<CollectorError>, CollectorError> {
        let waiting: usize = self
            .streams
            .iter()
            .filter(|stream| stream.vehicle_id == vehicle_id)
            .map(|stream| {
                let held = stream.held_frame.as_ref().map_or(0, |held| {
                    usize::from(held.refused.is_some()) + held.read_ahead.len()
                });
                held + stream.events.len()
            })
            .sum();
        for _ in 0..waiting.div_ceil(MAX_STREAM_EVENTS_PER_DRAIN) {
            // A write that yielded to a poll stops every drain until that poll is
            // handled. Try each such head once, without spending its retries.
            for stream in self.streams.iter_mut() {
                if stream.busy_retry().is_none() {
                    continue;
                }
                let id = stream.vehicle_id;
                let (update, queued_at) = stream
                    .held_frame
                    .as_ref()
                    .and_then(|held| held.refused.as_ref())
                    .expect("retained busy frame");
                match off_worker(|| {
                    store_accepted_frame(
                        self.store,
                        scheduler,
                        id,
                        update,
                        *queued_at,
                        self.projection_car_ids,
                    )
                }) {
                    Ok(_) => {
                        let _ = stream.next_event();
                    }
                    Err(error) if busy_capture_begin(&error) => return Ok(Some(error)),
                    Err(error) => {
                        if !matches!(error, CollectorError::CollectionWindowClosed(_)) {
                            let _ = stream.next_event();
                        }
                        return Err(error);
                    }
                }
            }
            self.drain(scheduler).await?;
            if let Some(stream) = self.streams.iter_mut().find(|s| s.busy_retry().is_some()) {
                return Ok(stream.held_frame.as_mut().and_then(|held| held.refusal.take()));
            }
        }
        Ok(None)
    }

    /// Before an ending run commits its replies, give queued frames one ordinary
    /// pass if a car with a reply has some. It has the stop's time (the one given,
    /// else the default from now), so it starts no retries: a failed write ends it,
    /// and a busy frame stays for the orderly stop. A run's end it settles is kept
    /// in `pending`. Only a loss of sensitive access is returned: nothing may be
    /// committed.
    async fn store_before_last_commit(
        &mut self,
        scheduler: &mut VehicleScheduler,
        replies: &[SnapshotItem],
    ) -> Result<(), CollectorError> {
        let lost = |pump: &Self| {
            pump.pending.terminal_error.as_ref().is_some_and(loses_sensitive_access)
                || pump.streams.iter().any(|stream| stream.sensitive_access_failure.load(Ordering::Acquire))
        };
        if lost(self) {
            return Err(CollectorError::SensitiveAccessUnavailable);
        }
        let queued_for_reply = self.streams.iter().any(|stream| {
            (stream.held_frame.is_some() || !stream.events.is_empty())
                && (replies.iter().any(|item| item.vehicle.id == stream.vehicle_id)
                    || scheduler.held_polls.iter().any(|held| held.item.vehicle.id == stream.vehicle_id))
        });
        // Another car's busy head must not prevent the pass. The stop deadline
        // still applies, and the first failed write ends it without a retry loop.
        if !queued_for_reply {
            return Ok(());
        }
        let stop_time = self.budget.stop_time.clone().unwrap_or_else(|| {
            StreamStopTime::begin(scheduler.clock.mono_now(), StopGrant::default())
        });
        self.budget.mark();
        let drained = drain_stream_events_while_stopping(
            self.store,
            scheduler,
            self.streams,
            self.projection_car_ids,
            &[],
            None,
            Some(&stop_time),
        )
        .await;
        // A failed pass leaves its revocations to apply too.
        apply_gate_revocations(scheduler, self.streams);
        match drained {
            Ok(drained) => {
                self.budget.note_backlog(drained.backlog);
                self.pending.absorb(drained);
            }
            Err(error) if loses_sensitive_access(&error) => return Err(error),
            Err(error) => {
                tracing::warn!(error_class = error.class(), "a queued frame was not stored before the last commit");
            }
        }
        if lost(self) {
            return Err(CollectorError::SensitiveAccessUnavailable);
        }
        Ok(())
    }

    /// While a poll is held, the cars with events still to handle: a car's own
    /// motion may stay queued after the busy head ahead of it has cleared.
    fn waiting_cars(&self, scheduler: &VehicleScheduler) -> Vec<VehicleId> {
        if scheduler.held_polls.is_empty() {
            return Vec::new();
        }
        self.streams
            .iter()
            .filter(|stream| stream.held_frame.is_some() || !stream.events.is_empty())
            .map(|stream| stream.vehicle_id)
            .collect()
    }

    /// Waits for `work` while draining incoming telemetry and servicing the shared deadline.
    /// An expired deadline takes priority when the wait begins. If a drain leaves a
    /// backlog, poll `work` before the next batch.
    /// `work` must not use the scheduler. A store fault ends the wait and drops
    /// `work`. The credential unit finishes its own tasks (C5 R15a).
    async fn while_waiting<T>(
        &mut self,
        scheduler: &mut VehicleScheduler,
        work: impl Future<Output = T>,
    ) -> Result<T, CollectorError> {
        if !self.armed() {
            return Ok(work.await);
        }
        tokio::pin!(work);
        // The test seam logs the first time this work is left pending: a wait that
        // reaches its work before its drain has not serviced the deadline first.
        #[cfg(test)]
        let mut work = PendingLogged::new(work);
        let mut drained_backlog = false;
        loop {
            let drain_at = self.deadline();
            tokio::select! {
                biased;
                () = tokio::time::sleep_until(drain_at), if !drained_backlog => {}
                output = &mut work => return Ok(output),
                () = tokio::time::sleep_until(drain_at), if drained_backlog => {}
                () = self.budget.telemetry_queued.notified() => {}
            }
            self.drain(scheduler).await?;
            drained_backlog = self.backlog();
            if drained_backlog {
                tokio::task::yield_now().await;
            }
        }
    }
}

/// The sleep that ends an iteration (C3 R2, R11, B2 clarification 3): the planned
/// wait, ended by the shared drain deadline while a stream has something for the loop,
/// so what the tail of the iteration took does not stretch the interval between two
/// drains; and, after an iteration that did nothing, the rest of the loop floor, waited
/// with the queues drained at their deadline. Earlier draining therefore never lets an
/// empty iteration start closer than `K_LOOP_FLOOR` to the previous one.
///
/// While every stream is quiet the planned wait goes on past the drain deadlines: a
/// look at the empty queues in memory stands for the drain. A parked, silent car would
/// otherwise cost a whole iteration, with its store reads, every `K_STREAM_DRAIN_CAP`.
async fn end_iteration_sleep(
    mut pump: StreamPump<'_>,
    scheduler: &mut VehicleScheduler,
    mut planned: Duration,
    started: Instant,
    idle: bool,
) -> Result<(), CollectorError> {
    loop {
        let began = loop_now();
        let sleep_for = drain_bounded_sleep(planned, pump.budget.remaining(began), pump.armed());
        #[cfg(test)]
        let drain_mark = pump.budget.last;
        if !sleep_for.is_zero() {
            // Keep the scheduled wake and the idle floor. A stream frame can
            // commit during this wait without starting a new provider poll.
            let sleep = cadence_sleep(sleep_for);
            tokio::pin!(sleep);
            loop {
                tokio::select! {
                    biased;
                    () = &mut sleep => break,
                    () = pump.budget.telemetry_queued.notified(), if pump.armed() => {
                        pump.drain(scheduler).await?;
                    }
                }
            }
        }
        let ended = loop_now();
        #[cfg(test)]
        {
            supervised_test_iteration_slept(IterationSleep {
                planned,
                armed: pump.armed(),
                drain_mark,
                began,
                slept_for: sleep_for,
                ended,
                queued: pump.streams.iter().map(|stream| stream.events.len()).sum(),
            });
            supervised_test_log(LoopEvent::SleepEnded(ended));
        }
        planned = planned.saturating_sub(ended.saturating_duration_since(began));
        if planned.is_zero() || !pump.armed() || !pump.is_quiet() {
            break;
        }
        // The queues are empty now, so the next look is due one interval from here.
        pump.budget.mark();
    }
    let floor_left = idle_floor_remaining(started, loop_now(), idle);
    if !floor_left.is_zero() {
        pump.while_waiting(scheduler, cadence_sleep(floor_left)).await?;
    }
    Ok(())
}

/// The loop's own drain at the top of an iteration (C3 R11): it records the shared
/// instant like every other drain.
async fn drain_streams_now(
    budget: &mut DrainBudget,
    pending: &mut StreamDrainResult,
    store: &HubStore,
    scheduler: &mut VehicleScheduler,
    streams: &mut [VehicleStreamRuntime],
    projection_car_ids: &mut HashMap<VehicleId, StreamContext>,
) -> Result<StreamDrainResult, CollectorError> {
    budget.mark();
    let drained =
        drain_stream_events_with_cache(store, scheduler, streams, projection_car_ids).await?;
    budget.note_backlog(drained.backlog);
    // Fold in time order. The settings pass can see a queued tail before
    // this drain yields to a due poll. Restoring that old backlog would
    // make the loop skip dispatch until the driving stream fell silent.
    pending.absorb(drained);
    Ok(std::mem::take(pending))
}

/// Settles what the drains made while requests were pending (C3 R28): a run that
/// ended is removed, so a later run can start once the scheduler's spacing allows,
/// and a terminal error ends the collector. A rejection stays in `pending`: the
/// loop's next drain folds it in and sends it to the credential unit.
async fn settle_pending_stream_drain(
    store: &HubStore,
    scheduler: &mut VehicleScheduler,
    streams: &mut Vec<VehicleStreamRuntime>,
    projection_car_ids: &mut HashMap<VehicleId, StreamContext>,
    pending: &mut StreamDrainResult,
) -> Result<(), CollectorError> {
    for vehicle_id in std::mem::take(&mut pending.ended) {
        stop_vehicle_stream(store, scheduler, streams, vehicle_id, projection_car_ids).await?;
    }
    match pending.terminal_error.take() {
        Some(error) => Err(error),
        None => Ok(()),
    }
}

/// The decision-log event of a stream outage (C3 R9, R10, R28): one INFO event at
/// the first unhealthy event of an outage, with the car's Hub id (never a Tesla
/// id), the phase, the time to the car's next action and the facts of the report.
/// `source` names what ended the stream's health: an event, the end of a run, or
/// silence while Driving.
fn report_stream_outage(
    scheduler: &VehicleScheduler,
    vehicle_id: VehicleId,
    source: &'static str,
    outage: StreamOutage,
    now: Instant,
) {
    let StreamOutage::Active(outage) = outage else {
        return;
    };
    tracing::info!(
        target: "collector.decision",
        from = outage.phase.code(),
        to = outage.phase.code(),
        reason = "stream_outage",
        next_in_ms = scheduler.next_action_in_ms(vehicle_id, now),
        gated = outage.live_power_gate,
        source,
        consecutive_failures = outage.consecutive_failures,
        outage_ms = u64::try_from(outage.outage_duration.as_millis()).unwrap_or(u64::MAX),
        owner_api_fallback_scheduled = outage.owner_api_fallback_scheduled,
        owner_api_fallback_after_ms = ?outage.owner_api_fallback_after
            .map(|delay| u64::try_from(delay.as_millis()).unwrap_or(u64::MAX)),
        suspended = outage.suspended,
        "collector transition"
    );
}

/// The decision-log event of a stream recovery (C3 R9, R10): one INFO event at the
/// first healthy event after an outage.
fn report_stream_recovery(
    scheduler: &VehicleScheduler,
    vehicle_id: VehicleId,
    recovery: StreamRecovery,
    now: Instant,
) {
    let StreamRecovery::Recovered(recovery) = recovery else {
        return;
    };
    let phase = scheduler
        .vehicles
        .get(&vehicle_id)
        .map_or(PollPhase::Unknown, |vehicle| vehicle.phase);
    tracing::info!(
        target: "collector.decision",
        from = phase.code(),
        to = phase.code(),
        reason = "stream_recovered",
        next_in_ms = scheduler.next_action_in_ms(vehicle_id, now),
        gated = false,
        failures = recovery.failures,
        outage_ms = u64::try_from(recovery.outage_duration.as_millis()).unwrap_or(u64::MAX),
        "collector transition"
    );
}

/// The stream of a car is unhealthy (C3 R28, R36): its power gate is revoked and
/// the outage, if it is the first of its run, is reported once.
fn note_stream_unhealthy(
    scheduler: &mut VehicleScheduler,
    vehicle_id: VehicleId,
    source: &'static str,
    now: Instant,
) {
    scheduler.revoke_gate(vehicle_id);
    let outage = scheduler.stream_unhealthy(vehicle_id, now);
    report_stream_outage(scheduler, vehicle_id, source, outage, now);
}

/// A stream end may ask for one non-waking check per car per minute. Keep the
/// clock in the scheduler, so a new session or run cannot reset the limit.
fn schedule_stream_state_check(scheduler: &mut VehicleScheduler, id: VehicleId, now: Instant) {
    let Some(vehicle) = scheduler.vehicles.get_mut(&id) else {
        return;
    };
    if vehicle.is_inactive()
        || matches!(vehicle.phase, PollPhase::Asleep | PollPhase::Offline)
        || (vehicle.stream_state_check_pending && vehicle.next_check_due.is_some())
    {
        return;
    }
    let due = vehicle
        .last_stream_state_check
        .map_or(now, |last| now.max(last + Duration::from_secs(60)));
    vehicle.stream_state_check_pending = true;
    scheduler.schedule_offline_state_fetch(id, due);
}

/// One stream event (C3 R36), the scheduler's side of the stream:
/// - `Healthy`: the stream is healthy, and the first one after an outage reports
///   the recovery; it is not use evidence by itself (the `Telemetry` that follows
///   is judged), and it proves the stream authenticated;
/// - `Telemetry`: the stream is healthy, the frame is stored for every car except a
///   Disabled or Removed one, and it is judged as evidence (motion, parked power);
///   a frame also proves the stream authenticated;
/// - `VehicleOffline`: the stream is unhealthy, its power gate is revoked and a
///   targeted non-waking state check is due now;
/// - `TransportUnavailable`, `ProtocolViolation`, `AuthRejected`: the power gate is
///   revoked and the stream is in outage; `AuthRejected` also tells the caller
///   through `authentication_rejected`, which goes to the credential unit as
///   evidence, not a verdict (C4 R46, R56 c).
///
/// The scheduler only records which gates must be revoked; the loop applies them
/// before the next request is built (`apply_gate_revocations`). Every event of
/// every kind is idempotent (C3 R10, C4 R56 f).
fn process_stream_event(
    store: &HubStore,
    scheduler: &mut VehicleScheduler,
    stream: &mut VehicleStreamRuntime,
    event: StreamEvent,
    projection_car_ids: &mut HashMap<VehicleId, StreamContext>,
    authentication_rejected: &mut bool,
    authenticated: &mut bool,
) -> Result<(), CollectorError> {
    let vehicle_id = stream.vehicle_id;
    let now = scheduler.clock.mono_now();
    match event {
        StreamEvent::Healthy => {
            *authenticated = true;
            let recovery = scheduler.stream_healthy(vehicle_id, now);
            report_stream_recovery(scheduler, vehicle_id, recovery, now);
            scheduler.stream_unproven(vehicle_id, now);
            #[cfg(test)]
            supervised_test_log(LoopEvent::HealthyProcessed(Instant::now()));
        }
        StreamEvent::Telemetry { update, queued_at } => {
            *authenticated = true;
            scheduler.stream_fresh_sample(vehicle_id);
            let recovery = scheduler.stream_healthy(vehicle_id, now);
            report_stream_recovery(scheduler, vehicle_id, recovery, now);
            if let Err(error) = process_stream_telemetry_with_cache(
                store,
                scheduler,
                vehicle_id,
                &update,
                queued_at,
                projection_car_ids,
            ) {
                stream.hold_refused_frame(scheduler, &error, update, queued_at);
                return Err(error);
            }
        }
        StreamEvent::VehicleOffline => {
            scheduler.stream_session_ended(vehicle_id, now);
            // The session has ended even when a targeted state check still
            // reports the car online. Start driving fallback immediately.
            note_stream_unhealthy(scheduler, vehicle_id, "vehicle_unavailable", now);
            schedule_stream_state_check(scheduler, vehicle_id, now);
        }
        StreamEvent::TransportUnavailable => {
            scheduler.note_short_recovery(vehicle_id, now);
            note_stream_unhealthy(scheduler, vehicle_id, "transport_unavailable", now);
            // A single disconnect leaves sleep policy alone. After another
            // failed attempt, preserve existing polling or ask for a bounded
            // non-waking state check before resuming a suspended vehicle.
            if let Some(vehicle) = scheduler.vehicles.get_mut(&vehicle_id) {
                let stream = &mut vehicle.stream;
                stream.transport_failures = stream.transport_failures.saturating_add(1);
                if stream.transport_failures >= 2 && !stream.unusable {
                    match vehicle.phase {
                        PollPhase::Online => stream.unusable = true,
                        PollPhase::Suspended => {
                            schedule_stream_state_check(scheduler, vehicle_id, now)
                        }
                        _ => {}
                    }
                }
            }
        }
        StreamEvent::ProtocolViolation => {
            scheduler.stream_session_ended(vehicle_id, now);
            scheduler.stream_unusable(vehicle_id);
            note_stream_unhealthy(scheduler, vehicle_id, "protocol_violation", now);
        }
        StreamEvent::AuthRejected => {
            scheduler.stream_session_ended(vehicle_id, now);
            *authentication_rejected = true;
            scheduler.stream_unusable(vehicle_id);
            note_stream_unhealthy(scheduler, vehicle_id, "authentication_rejected", now);
            #[cfg(test)]
            supervised_test_log(LoopEvent::RejectionProcessed);
        }
    }
    Ok(())
}

/// A busy BEGIN took no write lock and changed no rows. Leave the frame on
/// the runtime across each wait so a cancelled drain can still settle it
/// during shutdown. Recheck the write guard on every attempt. Never repeat
/// a failed write or commit. SQLite already waits five seconds per BEGIN.
async fn retry_busy_stream_frame(
    store: &HubStore,
    scheduler: &mut VehicleScheduler,
    stream: &mut VehicleStreamRuntime,
    projection_car_ids: &mut HashMap<VehicleId, StreamContext>,
    error: Option<CollectorError>,
    allow_poll: bool,
) -> Result<(), CollectorError> {
    let mut refusal = None;
    if let Some(first) = error {
        if !scheduler.is_direct_recorder()
            || !busy_capture_begin(&first)
            || stream
                .held_frame
                .as_ref()
                .is_none_or(|held| held.refused.is_none())
        {
            return Err(first);
        }
        tracing::warn!("continuous recorder waiting for a busy catalogue writer");
        refusal = Some(first);
    }
    let mut remaining = stream.busy_retry().map_or(7, |retry| retry.remaining);
    loop {
        // A blocked writer affects every car. Let the ordinary dispatcher
        // collect a due snapshot before another five-second BEGIN. Keep
        // the same retry budget across turns and through the request pump.
        let now = scheduler.clock.mono_now();
        if refusal.is_some()
            && allow_poll
            && let Some(retry) =
                BusyFrameRetry::after_busy_begin(scheduler, stream.vehicle_id, now, remaining)
        {
            let head = stream.held_frame.as_mut().expect("retained busy frame");
            tracing::debug!(remaining, "yielding a busy stream write to the scheduler");
            head.busy = Some(retry);
            head.refusal = refusal;
            return Ok(());
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
        let (update, queued_at) = stream
            .held_frame
            .as_ref()
            .and_then(|h| h.refused.as_ref())
            .expect("retained busy frame");
        remaining = remaining.saturating_sub(1);
        let vehicle_id = stream.vehicle_id;
        // The write may wait out SQLite's busy timeout. Hand the worker's other
        // tasks (heartbeat, request pump) to another thread meanwhile.
        match off_worker(|| {
            store_accepted_frame(
                store,
                scheduler,
                vehicle_id,
                update,
                *queued_at,
                projection_car_ids,
            )
        }) {
            Ok(_) => {
                // Only this head has settled. Leave the queued tail in order.
                let _ = stream.next_event();
                return Ok(());
            }
            Err(next) if busy_capture_begin(&next) => {
                // Only the active dispatcher can keep a busy head between
                // turns. Never extend a stop or a finished stream tail.
                if remaining == 0 && !allow_poll {
                    return Err(next);
                }
                refusal = Some(next);
            }
            Err(next) => {
                // Keep a window refusal for the orderly stop as on first intake.
                // A failed write must never be retried as an unstarted one.
                if !matches!(next, CollectorError::CollectionWindowClosed(_)) {
                    let _ = stream.next_event();
                }
                return Err(next);
            }
        }
    }
}

/// Run a blocking catalogue write without holding a multi-thread worker: tokio
/// moves the worker's queued tasks elsewhere for the duration. The borrowed
/// scheduler and stream cannot cross to `spawn_blocking`, and a current-thread
/// runtime (tests) has no other worker, so it runs the call in place.
fn off_worker<T>(work: impl FnOnce() -> T) -> T {
    match tokio::runtime::Handle::try_current().map(|handle| handle.runtime_flavor()) {
        Ok(tokio::runtime::RuntimeFlavor::MultiThread) => tokio::task::block_in_place(work),
        _ => work(),
    }
}

/// How a stream run's end is handled (C3 R28; C4 R12, R56 e).
enum StreamRunEnd {
    /// The credential authority is unavailable: the collector stops, as before.
    Terminal(CollectorError),
    /// Any other end: the next run waits out the run spacing; `audit` says the run
    /// ended because a receipt could not be written.
    Spaced { audit: bool },
}

/// Classify the end of a stream run's task. Only `CredentialAuthorityUnavailable`
/// is terminal (the sensitive-access flag keeps stopping the collector, IF c1).
/// Every other end, an error of C4 R12 (`EventQueueFull`, `EventReceiverClosed`,
/// `Audit`), a panic, a cancellation or a normal return that C3 did not ask for,
/// is not cured by an immediate retry, so it is spaced: a normal return nobody
/// asked for would otherwise restart in a tight loop.
fn classify_stream_run_end(
    result: Result<Result<(), crate::tesla_stream::StreamSupervisorError>, JoinError>,
) -> StreamRunEnd {
    match classify_stream_task_result(result) {
        CollectorError::StreamTask(StreamTaskOutcome::Supervisor(
            error @ crate::tesla_stream::StreamSupervisorError::CredentialAuthorityUnavailable,
        )) => StreamRunEnd::Terminal(CollectorError::StreamTask(StreamTaskOutcome::Supervisor(
            error,
        ))),
        CollectorError::StreamTask(StreamTaskOutcome::Supervisor(
            crate::tesla_stream::StreamSupervisorError::Audit(_),
        )) => StreamRunEnd::Spaced { audit: true },
        _ => StreamRunEnd::Spaced { audit: false },
    }
}

async fn drain_stream_events_with_cache(
    store: &HubStore,
    scheduler: &mut VehicleScheduler,
    streams: &mut [VehicleStreamRuntime],
    projection_car_ids: &mut HashMap<VehicleId, StreamContext>,
) -> Result<StreamDrainResult, CollectorError> {
    drain_stream_events_while_stopping(store, scheduler, streams, projection_car_ids, &[], None, None)
        .await
}

/// One drain while the runs of `stopping` wind down (C3 R28, R36, B2 clarification
/// 3): the other streams are drained as ever, and a stopping run contributes its
/// telemetry frames only, each stored once by the ordinary rule (so a Disabled or
/// Removed car's frames are not), while its control events change nothing: they
/// describe a run that is ending and must not mark it healthy or re-admit it.
///
/// Once the orderly stop's end of frame writes is reached nothing more is taken from
/// any queue (STREAM-PACE, review finding 5): what is left there goes to the stop's
/// final store, which records it as a gap. A finished run's queue is drained in the
/// same bounded batches as any other, and its end is settled once the queue is empty,
/// so a long tail does not hold the loop from its other work.
async fn drain_stream_events_while_stopping(
    store: &HubStore,
    scheduler: &mut VehicleScheduler,
    streams: &mut [VehicleStreamRuntime],
    projection_car_ids: &mut HashMap<VehicleId, StreamContext>,
    stopping: &[VehicleId],
    write_fence: Option<&RunWriteGuard>,
    stop_time: Option<&StreamStopTime>,
) -> Result<StreamDrainResult, CollectorError> {
    let mut authentication_rejected = false;
    let mut authenticated = false;
    let mut terminal_error = None;
    let mut ended = Vec::new();
    let allow_poll = stop_time.is_none() && stopping.is_empty();
    let now = scheduler.clock.mono_now();
    let mut yielding = allow_poll
        && streams.iter().any(|stream| {
            stream
                .busy_retry()
                .is_some_and(|retry| retry.awaiting_poll(scheduler, now))
        });
    for stream in streams.iter_mut() {
        let winding_down = stopping.contains(&stream.vehicle_id);
        for _ in 0..MAX_STREAM_EVENTS_PER_DRAIN {
            if yielding || stop_writes_spent(scheduler, stop_time) {
                break;
            }
            if allow_poll && stream.busy_retry().is_some() {
                if frame_writes_fenced(write_fence) {
                    return Err(CollectorError::SensitiveAccessUnavailable);
                }
                retry_busy_stream_frame(store, scheduler, stream, projection_car_ids, None, true)
                    .await?;
                yielding = stream.busy_retry().is_some();
                continue;
            }
            let Some(event) = stream.next_event() else {
                break;
            };
            // Each frame is its own transaction: the run's loss fence is looked at
            // immediately before each one (B2 fix round, P2, fourth pass).
            if matches!(event, StreamEvent::Telemetry { .. }) && frame_writes_fenced(write_fence) {
                return Err(CollectorError::SensitiveAccessUnavailable);
            }
            if winding_down {
                if let StreamEvent::Telemetry { update, queued_at } = event
                    && let Err(error) = process_stream_telemetry_inner(
                        store,
                        scheduler,
                        stream.vehicle_id,
                        &update,
                        queued_at,
                        projection_car_ids,
                        false,
                    )
                {
                    stream.hold_refused_frame(scheduler, &error, update, queued_at);
                    if stop_time.is_some() {
                        return Err(error);
                    }
                    retry_busy_stream_frame(
                        store,
                        scheduler,
                        stream,
                        projection_car_ids,
                        Some(error),
                        false,
                    )
                    .await?;
                }
                continue;
            }
            if let Err(error) = process_stream_event(
                store,
                scheduler,
                stream,
                event,
                projection_car_ids,
                &mut authentication_rejected,
                &mut authenticated,
            ) {
                if stop_time.is_some() {
                    return Err(error);
                }
                retry_busy_stream_frame(
                    store,
                    scheduler,
                    stream,
                    projection_car_ids,
                    Some(error),
                    allow_poll,
                )
                .await?;
                yielding = stream.busy_retry().is_some();
            }
        }
        // Once the producer has finished, its bounded queue is stable. Its end is
        // settled only when the queue is empty (the last telemetry and authentication
        // transition reach the caller first); until then the next drains take the
        // tail in the bounded batches above, and the backlog makes them due at once.
        // Completion is sampled before emptiness (re-check finding 3): an event the
        // producer queued and then exited after is still in the queue when it is read.
        let finished = !winding_down && stream.task.as_ref().is_some_and(JoinHandle::is_finished);
        #[cfg(test)]
        run_end_sampled_test_hook();
        if finished && stream.held_frame.is_none() && stream.events.is_empty() {
            let task = stream
                .task
                .take()
                .expect("finished stream task remains owned until consumed");
            match classify_stream_run_end(task.await) {
                StreamRunEnd::Terminal(error) => {
                    if terminal_error.is_none() {
                        terminal_error = Some(error);
                    }
                    #[cfg(test)]
                    supervised_test_log(LoopEvent::TerminalRunSettled);
                }
                StreamRunEnd::Spaced { audit } => {
                    // The run is over: it is an outage for cadence, its gate is
                    // revoked, and the next run waits (C3 R28, R36).
                    let now = scheduler.clock.mono_now();
                    note_stream_unhealthy(scheduler, stream.vehicle_id, "run_ended", now);
                    if audit {
                        let _ = scheduler.stream_audit_failed(stream.vehicle_id);
                    }
                    scheduler.stream_task_ended(stream.vehicle_id, now);
                    ended.push(stream.vehicle_id);
                }
            }
        }
        if stream.sensitive_access_failure.load(Ordering::Acquire) {
            terminal_error = Some(CollectorError::SensitiveAccessUnavailable);
        }
    }
    // A Driving stream that falls silent with no event is an outage for cadence,
    // reported once (C3 R28).
    let now = scheduler.clock.mono_now();
    for vehicle_id in scheduler.silent_drive_streams(now) {
        note_stream_unhealthy(scheduler, vehicle_id, "frame_silence", now);
    }
    // The in-process source of the audit readiness code (C3 R28).
    store.set_stream_audit_failed_cars(scheduler.stream_audit_failed_count());
    let transition = if authentication_rejected {
        // A rejection wins when the same drain sees both events: a success on
        // one stream cannot authenticate another rejected stream.
        StreamAuthenticationTransition::Rejected
    } else if authenticated {
        StreamAuthenticationTransition::Authenticated
    } else {
        StreamAuthenticationTransition::NoChange
    };
    Ok(StreamDrainResult {
        transition,
        backlog: !yielding && streams.iter().any(VehicleStreamRuntime::has_backlog),
        terminal_error,
        ended,
    })
}

#[cfg(test)]
tokio::task_local! {
    /// Run between a drain's sample of a producer's completion and its look at the
    /// queue (re-check finding 3 test).
    static RUN_END_SAMPLED_TEST_HOOK: Arc<dyn Fn() + Send + Sync>;
}

#[cfg(test)]
fn run_end_sampled_test_hook() {
    let _ = RUN_END_SAMPLED_TEST_HOOK.try_with(|hook| hook());
}

/// Take the whole queued tail of every run whose producer has finished through the
/// normal event handler (STREAM-PACE, re-check finding 2), while its car is still
/// eligible: the loop calls it right before a settings refresh may disable or remove
/// the car, whose stop would then refuse the frames. Completion is sampled before the
/// queue is read. The run's end is settled by the next drain, which finds it empty.
async fn drain_finished_stream_tails(
    store: &HubStore,
    scheduler: &mut VehicleScheduler,
    streams: &mut [VehicleStreamRuntime],
    projection_car_ids: &mut HashMap<VehicleId, StreamContext>,
) -> Result<StreamDrainResult, CollectorError> {
    let mut authentication_rejected = false;
    let mut authenticated = false;
    for stream in streams.iter_mut() {
        if !stream.task.as_ref().is_some_and(JoinHandle::is_finished) {
            continue;
        }
        while let Some(event) = stream.next_event() {
            if let Err(error) = process_stream_event(
                store,
                scheduler,
                stream,
                event,
                projection_car_ids,
                &mut authentication_rejected,
                &mut authenticated,
            ) {
                retry_busy_stream_frame(
                    store,
                    scheduler,
                    stream,
                    projection_car_ids,
                    Some(error),
                    false,
                )
                .await?;
            }
        }
    }
    let transition = if authentication_rejected {
        StreamAuthenticationTransition::Rejected
    } else if authenticated {
        StreamAuthenticationTransition::Authenticated
    } else {
        StreamAuthenticationTransition::NoChange
    };
    Ok(StreamDrainResult {
        transition,
        backlog: streams.iter().any(VehicleStreamRuntime::has_backlog),
        terminal_error: None,
        ended: Vec::new(),
    })
}

/// Apply the stored car settings and stop the streams of the cars they disable or
/// remove (C3 R28), after the finished runs' tails are stored while their cars are
/// still eligible (STREAM-PACE, re-check finding 2).
async fn apply_settings_and_stop_streams(
    store: &HubStore,
    scheduler: &mut VehicleScheduler,
    streams: &mut Vec<VehicleStreamRuntime>,
    configured: &[(Uuid, i64, crate::hub_pack::ProjectionCarSettings)],
    projection_car_ids: &mut HashMap<VehicleId, StreamContext>,
    pending: &mut StreamDrainResult,
    budget: &mut DrainBudget,
) -> Result<(), CollectorError> {
    let tails = drain_finished_stream_tails(store, scheduler, streams, projection_car_ids).await?;
    pending.absorb(tails);
    let settings_stops = scheduler.apply_control_settings(configured, scheduler.clock.mono_now());
    stop_vehicle_streams(
        store,
        scheduler,
        streams,
        &settings_stops,
        projection_car_ids,
        pending,
        budget,
    )
    .await
}

/// Revoke the power gates the scheduler asked for (C3 R36), through `revoke`.
fn apply_gate_revocations_with(
    scheduler: &mut VehicleScheduler,
    mut revoke: impl FnMut(VehicleId),
) {
    for vehicle_id in scheduler.take_gate_revocations() {
        revoke(vehicle_id);
    }
}

/// Revoke the power gates of the streams the scheduler asked for (C3 R36). C3
/// calls exactly two things on a gate, `revoke` here and `is_confirmed` at the
/// send time of a gated read, and never `observe` (C4 R50, R56 i). The loop calls
/// it after every stream drain, after every result that may enter Suspended and
/// before it builds a read.
fn apply_gate_revocations(scheduler: &mut VehicleScheduler, streams: &[VehicleStreamRuntime]) {
    apply_gate_revocations_with(scheduler, |vehicle_id| {
        for stream in streams
            .iter()
            .filter(|stream| stream.vehicle_id == vehicle_id)
        {
            stream.power_gate.revoke();
        }
    });
}

/// The gates of the running streams, kept apart from the streams themselves so a
/// handler can revoke while the queues are lent out.
fn stream_gates(streams: &[VehicleStreamRuntime]) -> Vec<(VehicleId, Arc<StreamPowerGate>)> {
    streams
        .iter()
        .map(|stream| (stream.vehicle_id, Arc::clone(&stream.power_gate)))
        .collect()
}

/// [`apply_gate_revocations`] over [`stream_gates`].
fn revoke_requested_gates(
    scheduler: &mut VehicleScheduler,
    gates: &[(VehicleId, Arc<StreamPowerGate>)],
) {
    apply_gate_revocations_with(scheduler, |vehicle_id| {
        for (_, gate) in gates.iter().filter(|(id, _)| *id == vehicle_id) {
            gate.revoke();
        }
    });
}

/// The car whose first driving read was isolated, and the signal that its
/// stream has subscribed or its first attempt has ended.
struct WakeReady(Option<(VehicleId, oneshot::Receiver<()>)>);

/// Stop and start the streams as the scheduler says (C3 R28): the cars whose stream
/// is no longer wanted, or that have left the scheduler, are stopped together
/// (`stop_vehicle_streams`: every signal first, concurrent five-second deadlines,
/// abort and join before a runtime is removed, so no second run for a car starts
/// before its previous run has ended), and a stream is started for every car that
/// should have one and has none.
#[allow(clippy::too_many_arguments)]
async fn reconcile_streams(
    store: &HubStore,
    scheduler: &mut VehicleScheduler,
    streams: &mut Vec<VehicleStreamRuntime>,
    auth: &CollectionAuth,
    client: &OwnerApi,
    health_timeout: Duration,
    stream_endpoint: &str,
    projection_car_ids: &mut HashMap<VehicleId, StreamContext>,
    pending: &mut StreamDrainResult,
    budget: &mut DrainBudget,
) -> Result<WakeReady, CollectorError> {
    // A stream of a car that has left the scheduler is not wanted either.
    let configured = scheduler
        .vehicles()
        .into_iter()
        .map(|vehicle| vehicle.id)
        .collect::<HashSet<_>>();
    let mut stops = streams_not_in_scheduler(streams, &configured);
    stops.extend(scheduler.streams_to_stop());
    stop_vehicle_streams(
        store,
        scheduler,
        streams,
        &stops,
        projection_car_ids,
        pending,
        budget,
    )
    .await?;
    // Limit the shorter delay to one start per reconciliation. Keep
    // the normal spread when the service starts a fleet together.
    let mut used_short_jitter = false;
    let mut first_wake = None;
    let mut vehicles = scheduler.vehicles();
    if let Some(wake) = scheduler.owner_isolated_in_flight {
        vehicles.sort_by_key(|vehicle| vehicle.id != wake);
    }
    for vehicle in vehicles {
        let short_wake_jitter = scheduler.take_wake_stream_start(vehicle.id) && !used_short_jitter;
        if scheduler.should_start_stream(vehicle.id) {
            used_short_jitter |= short_wake_jitter;
            // An isolated driving read may need to hand the credential to its
            // stream before the next read, even when normal jitter applies.
            let signal_attempt = scheduler.owner_normal_batch_next
                && scheduler.owner_isolated_in_flight == Some(vehicle.id)
                && scheduler.vehicles.get(&vehicle.id)
                    .is_some_and(|car| car.phase == PollPhase::Driving);
            let span =
                tracing::info_span!(target: "collector.decision", "legacy_stream");
            let _entered = span.enter();
            let (ready, receiver) = oneshot::channel();
            let started = ensure_vehicle_stream_with_signal(
                store,
                streams,
                vehicle.id,
                vehicle.stream_id,
                auth,
                client,
                health_timeout,
                Some(stream_endpoint),
                scheduler.write_guard(),
                Arc::clone(&budget.telemetry_queued),
                short_wake_jitter,
                signal_attempt.then_some(ready),
            );
            if signal_attempt && started {
                first_wake = Some((vehicle.id, receiver));
            }
        }
    }
    Ok(WakeReady(first_wake))
}

/// Store one stream frame and judge it as evidence (C3 R36): the scheduler first
/// says whether the frame is stored (every frame of a car that is not Disabled or
/// Removed, whatever its holds, account state or wait: a REST failure says nothing
/// about the stream's data, and frames already queued when a stream is stopped are
/// stored too) and notes the stream healthy, then the frame is judged as evidence
/// (motion, parked power, gear P after Driving). A stored frame is the car's latest
/// observation for R40.
fn process_stream_telemetry_with_cache(
    store: &HubStore,
    scheduler: &mut VehicleScheduler,
    vehicle_id: VehicleId,
    update: &crate::tesla_stream::StreamUpdate,
    queued_at: Instant,
    projection_car_ids: &mut HashMap<VehicleId, StreamContext>,
) -> Result<bool, CollectorError> {
    process_stream_telemetry_inner(
        store,
        scheduler,
        vehicle_id,
        update,
        queued_at,
        projection_car_ids,
        true,
    )
}

/// [`process_stream_telemetry_with_cache`], where `marks_healthy` says whether the
/// frame also shows the car's stream connected and fresh. The frames of a run that is
/// being stopped, and of the queue it left, are stored and judged but mark nothing
/// healthy (B2 round 3, C4R3-N2): their stream is over, and the scheduler would
/// otherwise plan the car's next read at the slower stream interval until the next
/// reconcile.
///
/// `queued_at` is when the session accepted the frame, before it waited in the
/// Hub's queue: its queue lag runs from there, and so does its intake latency
/// (M04-T11), to the return of the frame's commit.
fn process_stream_telemetry_inner(
    store: &HubStore,
    scheduler: &mut VehicleScheduler,
    vehicle_id: VehicleId,
    update: &crate::tesla_stream::StreamUpdate,
    queued_at: Instant,
    projection_car_ids: &mut HashMap<VehicleId, StreamContext>,
    marks_healthy: bool,
) -> Result<bool, CollectorError> {
    let now = scheduler.clock.mono_now();
    let persist = if marks_healthy {
        scheduler.should_persist_stream_telemetry(vehicle_id, update.power, now)
    } else {
        scheduler.should_persist_stopping_stream_telemetry(vehicle_id)
    };
    scheduler.schedule_stream_evidence(
        vehicle_id,
        update.shift_state.as_deref(),
        update.speed,
        update.power,
        now,
    );
    if !persist {
        return Ok(false);
    }
    store_accepted_frame(
        store,
        scheduler,
        vehicle_id,
        update,
        queued_at,
        projection_car_ids,
    )
}

/// Retry only persistence. The scheduler has already judged the evidence.
fn store_accepted_frame(
    store: &HubStore,
    scheduler: &mut VehicleScheduler,
    vehicle_id: VehicleId,
    update: &crate::tesla_stream::StreamUpdate,
    queued_at: Instant,
    projection_car_ids: &mut HashMap<VehicleId, StreamContext>,
) -> Result<bool, CollectorError> {
    let queue_lag = scheduler
        .clock
        .mono_now()
        .saturating_duration_since(queued_at);
    if let std::collections::hash_map::Entry::Vacant(entry) = projection_car_ids.entry(vehicle_id) {
        // The car's identity is registered with its own store mutations: each is
        // preceded by the run's write guard (B2 fix round, P3b fix 2, R-P3bF2-1).
        let context = stream_context(store, vehicle_id, scheduler.write_guard())?;
        entry.insert(context);
    }
    // The frame itself is a transaction of its own.
    scheduler.check_write("stream-frame-intake")?;
    let context = projection_car_ids
        .get_mut(&vehicle_id)
        .expect("stream context is present after insertion");
    let intake = FrameIntake {
        accepted_at: queued_at,
        clock: scheduler.clock.as_ref(),
        guard: scheduler.write_guard(),
    };
    let stored = persist_stream_update_with_projection(
        store,
        vehicle_id,
        update,
        Some((context, queue_lag, intake)),
    )?;
    if stored {
        scheduler.note_observation_stored(vehicle_id, scheduler.wall_or_last());
        scheduler.note_stored_motion(vehicle_id, update, queued_at);
    }
    Ok(stored)
}

#[cfg(test)]
fn persist_stream_update(
    store: &HubStore,
    vehicle_id: VehicleId,
    update: &crate::tesla_stream::StreamUpdate,
) -> Result<bool, CollectorError> {
    persist_stream_update_with_projection(store, vehicle_id, update, None)
}

/// A frame's intake latency (M04-T11): when the Hub accepted it, the clock its
/// commit is read on and the run that records it.
struct FrameIntake<'a> {
    accepted_at: Instant,
    clock: &'a dyn CollectorClock,
    guard: Option<&'a RunWriteGuard>,
}

/// A stream frame's commit: the writer's transaction (in a test, with the time the
/// test gives it), timed on the collector's clock (STREAM-PACE). A commit slower than
/// [`STREAM_SLOW_COMMIT_WARN_MS`] is logged with its duration and whether it flushed
/// the drive's cache, at most once per [`STREAM_SLOW_COMMIT_WARN_INTERVAL`]; the
/// longest since the last lag report goes with that report. Returns the result with
/// the instant the commit returned, sampled before any log line is written, so a
/// blocked log write never counts as intake latency (review finding 6).
fn commit_stream_frame(
    context: &mut StreamContext,
    input: &ObservationInput,
    received_at_ms: i64,
    car_id: i64,
    clock: &dyn CollectorClock,
) -> (Result<StreamObservationResult, StoreError>, Instant) {
    let started = clock.mono_now();
    let result = context.writer.accept(input, received_at_ms, car_id);
    #[cfg(test)]
    let _ = SUPERVISED_COLLECTOR_TEST_SEAM.try_with(|seam| seam.stream_commit_hook());
    let committed_at = clock.mono_now();
    let flushed = context.writer.last_commit_flushed();
    context.note_commit(committed_at, committed_at.saturating_duration_since(started), flushed);
    (result, committed_at)
}

struct StreamContext {
    source_id: Uuid,
    registered_vehicle_id: Uuid,
    selected_car_id: i64,
    writer: StreamObservationWriter,
    last_stream_timestamp_ms: Option<i64>,
    queue_lagging: bool,
    /// The longest frame commit since the last lag warning or recovery line.
    longest_commit_ms: u64,
    /// When this car last logged a slow commit, and the slow commits not logged since.
    last_slow_commit_warning: Option<Instant>,
    slow_commits_suppressed: u64,
}

impl StreamContext {
    /// Note a commit that returned at `at` after `elapsed`. A slow one is logged when
    /// this car logged none in the last [`STREAM_SLOW_COMMIT_WARN_INTERVAL`]; the others
    /// are counted and the next line carries the count it suppressed.
    fn note_commit(&mut self, at: Instant, elapsed: Duration, flushed: bool) {
        let commit_ms = u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX);
        self.longest_commit_ms = self.longest_commit_ms.max(commit_ms);
        if commit_ms <= STREAM_SLOW_COMMIT_WARN_MS {
            return;
        }
        if self
            .last_slow_commit_warning
            .is_some_and(|last| at.saturating_duration_since(last) < STREAM_SLOW_COMMIT_WARN_INTERVAL)
        {
            self.slow_commits_suppressed = self.slow_commits_suppressed.saturating_add(1);
            return;
        }
        self.last_slow_commit_warning = Some(at);
        let suppressed = std::mem::take(&mut self.slow_commits_suppressed);
        tracing::warn!(
            commit_ms,
            flushed,
            suppressed,
            diagnosis = "slow_stream_commit",
            "Tesla stream frame commit was slow"
        );
    }

    fn report_ingestion_health(&mut self, observed_at_ms: i64, queue_lag: Duration) {
        if let Some(previous) = self.last_stream_timestamp_ms {
            let source_gap_ms = observed_at_ms.saturating_sub(previous);
            if source_gap_ms >= STREAM_SOURCE_GAP_WARN_MS {
                tracing::warn!(
                    source_gap_ms,
                    previous_observed_at_ms = previous,
                    observed_at_ms,
                    diagnosis = "upstream_stream_gap",
                    "Tesla stream resumed after a source timestamp gap"
                );
            }
        }
        // A committed gap fill does not move the stream frontier backwards.
        self.last_stream_timestamp_ms = Some(
            self.last_stream_timestamp_ms
                .map_or(observed_at_ms, |last| last.max(observed_at_ms)),
        );

        let queue_lag_ms = i64::try_from(queue_lag.as_millis()).unwrap_or(i64::MAX);
        if queue_lag_ms >= STREAM_QUEUE_LAG_WARN_MS && !self.queue_lagging {
            self.queue_lagging = true;
            let longest_commit_ms = std::mem::take(&mut self.longest_commit_ms);
            tracing::warn!(
                queue_lag_ms,
                longest_commit_ms,
                diagnosis = "local_stream_processing_lag",
                "Tesla stream ingestion queue is falling behind"
            );
        } else if queue_lag_ms <= STREAM_QUEUE_LAG_RECOVERED_MS && self.queue_lagging {
            self.queue_lagging = false;
            let longest_commit_ms = std::mem::take(&mut self.longest_commit_ms);
            tracing::info!(
                queue_lag_ms,
                longest_commit_ms,
                "Tesla stream ingestion processing lag recovered"
            );
        }
    }
}

fn stream_context(
    store: &HubStore,
    vehicle_id: VehicleId,
    guard: Option<&RunWriteGuard>,
) -> Result<StreamContext, CollectorError> {
    let received_at_ms = current_epoch_millis()?;
    check_optional_write(guard, "stream-context-source")?;
    let source = store.register_source(
        &SourceDescriptor::new(STREAM_SOURCE_KIND, STREAM_SOURCE_KEY),
        received_at_ms,
    )?;
    check_optional_write(guard, "stream-context-vehicle")?;
    let registered = store.register_vehicle(
        &VehicleDescriptor::new(source.source_id, vehicle_id.get().to_string())
            .with_tesla_identity(Some(vehicle_id.get() as i64), None),
        received_at_ms,
    )?;
    let last_stream_timestamp_ms = store.stream_watermark(registered.vehicle_id)?;
    check_optional_write(guard, "stream-context-car-id")?;
    let selected_car_id =
        projection_car_id_for_vehicle(store, registered.vehicle_id, vehicle_id.get())?;
    Ok(StreamContext {
        source_id: source.source_id,
        registered_vehicle_id: registered.vehicle_id,
        selected_car_id,
        writer: store.stream_observation_writer()?,
        last_stream_timestamp_ms,
        queue_lagging: false,
        longest_commit_ms: 0,
        last_slow_commit_warning: None,
        slow_commits_suppressed: 0,
    })
}

fn persist_stream_update_with_projection(
    store: &HubStore,
    vehicle_id: VehicleId,
    update: &crate::tesla_stream::StreamUpdate,
    mut context: Option<(&mut StreamContext, Duration, FrameIntake<'_>)>,
) -> Result<bool, CollectorError> {
    let received_at_ms = current_epoch_millis()?;
    let maximum = received_at_ms.saturating_add(K_SKEW_MS);
    if update.timestamp_ms < K_EARLIEST_MS || update.timestamp_ms > maximum {
        tracing::debug!(
            reason = "clock_or_future_timestamp",
            "stream frame rejected"
        );
        return Ok(false);
    }
    let (source_id, registered_vehicle_id, pack_car_id) =
        if let Some((context, _, _)) = context.as_ref() {
            (
                context.source_id,
                context.registered_vehicle_id,
                context.selected_car_id,
            )
        } else {
            let source = store.register_source(
                &SourceDescriptor::new(STREAM_SOURCE_KIND, STREAM_SOURCE_KEY),
                received_at_ms,
            )?;
            let registered = store.register_vehicle(
                &VehicleDescriptor::new(source.source_id, vehicle_id.get().to_string())
                    .with_tesla_identity(Some(vehicle_id.get() as i64), None),
                received_at_ms,
            )?;
            (
                source.source_id,
                registered.vehicle_id,
                projection_car_id_for_vehicle(store, registered.vehicle_id, vehicle_id.get())?,
            )
        };
    let input = ObservationInput {
        source_id,
        vehicle_id: registered_vehicle_id,
        observed_at_ms: update.timestamp_ms,
        payload: stream_observation_payload(update),
    };
    let result = if let Some((context, queue_lag, intake)) = context.as_mut() {
        // The intake latency ends when the commit returned (M04-T11), sampled before
        // any log line, bookkeeping or the health report below.
        let (result, committed_at) =
            commit_stream_frame(context, &input, received_at_ms, pack_car_id, intake.clock);
        let result = result?;
        if matches!(result, StreamObservationResult::Committed { .. }) {
            if let Some(guard) = intake.guard {
                guard.record_intake(committed_at.saturating_duration_since(intake.accepted_at));
                if context.writer.last_commit_closed_session()
                    && let Some(progress) = &guard.progress
                {
                    progress.session_closed.store(true, Ordering::Release);
                }
            }
            context.report_ingestion_health(update.timestamp_ms, *queue_lag);
        }
        result
    } else {
        store.accept_stream_observation_and_lifecycle(&input, received_at_ms, pack_car_id)?
    };
    #[cfg(test)]
    if matches!(result, StreamObservationResult::Committed { .. }) {
        supervised_test_log(LoopEvent::FrameCommitted {
            vehicle: vehicle_id.get(),
            observed_at_ms: update.timestamp_ms,
        });
        supervised_test_frame_committed(update.timestamp_ms);
    }
    if matches!(result, StreamObservationResult::IgnoredDuplicate) {
        tracing::debug!(
            reason = "non_monotonic_timestamp",
            "stream frame rejected"
        );
        return Ok(false);
    }
    Ok(true)
}
