// SPDX-License-Identifier: AGPL-3.0-only

// The first stream of a car just confirmed driving starts before the tick sends
// another car's request (issue #523): after its wake is committed, on the one Owner
// credential, and with a bounded cost to the other car. Synthetic data only; loopback.

fn driving_fields() -> Value {
    let mut fields = parked_fields();
    fields["drive_state"] = json!({"shift_state": "D", "speed": 30, "power": 9});
    fields
}

/// Cars asleep since `t0` that a list has just named online: all are due.
struct WakeBed {
    pump: PumpBed,
    auth: CollectionAuth,
    client: OwnerApi,
    seam: Arc<SupervisedCollectorTestSeam>,
    /// The commits seen at each stream admission.
    commits_at_start: Arc<Mutex<Vec<usize>>>,
}

impl WakeBed {
    /// `healthy`: the injected runs report healthy 300 ms after they start.
    fn new(healthy: bool) -> Self {
        Self::with_cars(healthy, 2)
    }

    fn with_cars(healthy: bool, cars: u64) -> Self {
        crate::crypto::install_default_provider();
        let seam = Arc::new(SupervisedCollectorTestSeam::default());
        let commits_at_start = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&commits_at_start);
        seam.inject_stream_runs(Arc::new(move |injection: StreamInjection| {
            seen.lock().unwrap().push(injection.seam.tick_commits());
            tokio::spawn(async move {
                let StreamInjection { events, mut stop, .. } = injection;
                sleep(Duration::from_millis(300)).await;
                if healthy {
                    let _ = events.send(StreamEvent::Healthy).await;
                }
                let _ = (&mut stop).await;
                Ok(())
            })
        }));
        let mut pump = PumpBed::new();
        pump.scheduler.continuous_recording = true;
        pump.scheduler.vehicles.clear();
        let list = |state: &str| (1..=cars).map(|id| core_vehicle(id, state)).collect::<Vec<_>>();
        pump.scheduler.accept_discovery(list("asleep"), pump.t0);
        for id in 1..=cars {
            let registered = pump
                .identities
                .resolve(&pump.store, CollectorProvider::Legacy, &core_vehicle(id, "asleep"), CORE_W0)
                .expect("identity");
            pump.scheduler.vehicles.get_mut(&core_id(id)).unwrap().hub_id = Some(registered.hub_id);
        }
        // The tick opens on the sleeping cars, and its list finds them awake.
        pump.scheduler.begin_tick();
        pump.scheduler.accept_discovery(list("online"), pump.t0);
        let due = (1..=cars).map(core_id).collect::<Vec<_>>();
        assert_eq!(pump.scheduler.due_vehicles(pump.t0), due);
        let base = url::Url::parse("http://127.0.0.1:9/").unwrap();
        Self {
            pump,
            auth: auth_for(&base, false),
            client: OwnerApi::for_fake_http(base, Duration::from_secs(1)).unwrap(),
            seam,
            commits_at_start,
        }
    }

    /// A read of `id` that takes the credential unit as an Owner request does, notes
    /// when it was sent, and answers `after` later.
    fn read(&self, id: u64, fields: Value, after: Duration, sent: &Arc<Mutex<Vec<(u64, Instant)>>>) -> TickFuture<'static> {
        let CollectionAuth::Legacy { manager, fuse, .. } = &self.auth;
        let (manager, fuse, sent) = (Arc::clone(manager), Arc::clone(fuse), Arc::clone(sent));
        Box::pin(async move {
            let _fuse = fuse.lock().await;
            let _manager = manager.lock().await;
            sent.lock().unwrap().push((id, Instant::now()));
            sleep(after).await;
            let data = VehicleData::for_test(id, fields);
            (TickKey::Read(core_id(id)), Ok(TickPayload::Data(data)))
        })
    }

    /// Run `requests` as the Owner loop's tick does.
    async fn tick(&mut self, requests: Vec<TickFuture<'_>>, streams: &mut Vec<VehicleStreamRuntime>) -> ReadFlow {
        let store = self.pump.store.clone();
        let mut projection = HashMap::new();
        let mut pending = StreamDrainResult::default();
        let mut budget = DrainBudget::new(Instant::now());
        let mut run = self.pump.run();
        let work = drive_requests_with_streams(
            &mut run,
            requests,
            Some(StreamPump {
                store: &store,
                streams,
                projection_car_ids: &mut projection,
                pending: &mut pending,
                budget: &mut budget,
            }),
            Some(StreamStarter {
                auth: &self.auth,
                client: &self.client,
                health_timeout: Duration::from_secs(10),
                stream_endpoint: "ws://127.0.0.1:9/streaming/",
            }),
            |run: &mut TickRun<'_>, key, result, now| {
                let (TickKey::Read(id), Ok(TickPayload::Data(snapshot))) = (key, result) else {
                    panic!("a read result");
                };
                let vehicle = run.scheduler.vehicles[&id].vehicle.clone();
                let phase = poll_phase(&snapshot);
                run.scheduler.vehicle_succeeded(id, phase, phase == PollPhase::Online, now);
                let received_at_ms = CORE_W0 + now.elapsed().as_millis() as i64;
                run.batch.admit_snapshot(SnapshotItem { vehicle, snapshot, received_at_ms }, now);
                Ok(ReadFlow::Continue)
            },
        );
        SUPERVISED_COLLECTOR_TEST_SEAM.scope(Arc::clone(&self.seam), work).await.expect("tick")
    }

    fn stored_reads(&self) -> i64 {
        self.pump
            .store
            .open()
            .unwrap()
            .query_row(
                "SELECT COUNT(*) FROM current_observations WHERE record_type = 'owner_api_vehicle_data_v1'",
                [],
                |row| row.get(0),
            )
            .unwrap()
    }
}

const REPLY: Duration = Duration::from_secs(5);

#[tokio::test(start_paused = true)]
async fn first_stream_starts_after_its_wake_commits_and_before_the_next_read() {
    let mut bed = WakeBed::new(true);
    let sent = Arc::default();
    let requests = vec![
        bed.read(1, driving_fields(), REPLY, &sent),
        bed.read(2, driving_fields(), REPLY, &sent),
    ];
    let mut streams = Vec::new();
    let t0 = Instant::now();
    assert_eq!(bed.tick(requests, &mut streams).await, ReadFlow::Continue);
    assert_eq!(*bed.commits_at_start.lock().unwrap(), vec![1], "started once, after its commit");
    assert_eq!(bed.seam.tick_commits(), 2, "the wake, then the rest of the tick");
    assert_eq!(bed.stored_reads(), 2);
    let sent = sent.lock().unwrap();
    assert_eq!(sent[0], (1, t0));
    let delay = sent[1].1 - (t0 + REPLY);
    assert!(
        (Duration::from_millis(300)..=Duration::from_millis(400)).contains(&delay),
        "the second car waited only for the subscription: {delay:?}"
    );
    // The second read went out, and its reply stored it.
    let rows = bed.pump.store.load_collector_state_rows().expect("rows");
    assert!(rows.vehicles.iter().all(|row| row.phase == "driving"));
    // The second car also woke driving. Its stream starts at the tick's end, without a
    // second short delay.
    let scheduler = &mut bed.pump.scheduler;
    assert_eq!(streams.len(), 1);
    assert!(scheduler.first_driving_stream_due(core_id(2), &streams));
    assert!(scheduler.take_short_start_in_tick());
    // A reason that ends before the reconciliation still stops the first stream.
    scheduler.vehicles.get_mut(&core_id(1)).unwrap().settings.use_streaming_api = false;
    assert_eq!(scheduler.streams_to_stop(), vec![core_id(1)]);
}

#[tokio::test(start_paused = true)]
async fn first_stream_that_stays_silent_holds_the_next_read_for_two_seconds() {
    let mut bed = WakeBed::new(false);
    let sent = Arc::default();
    let requests = vec![
        bed.read(1, driving_fields(), REPLY, &sent),
        bed.read(2, parked_fields(), REPLY, &sent),
    ];
    let t0 = Instant::now();
    bed.tick(requests, &mut Vec::new()).await;
    assert_eq!(sent.lock().unwrap()[1], (2, t0 + REPLY + K_FIRST_STREAM_WAIT));
}

#[tokio::test(start_paused = true)]
async fn two_silent_first_streams_share_the_two_seconds() {
    let mut bed = WakeBed::with_cars(false, 3);
    let sent = Arc::default();
    let requests = (1..=3).map(|id| bed.read(id, driving_fields(), REPLY, &sent)).collect();
    let t0 = Instant::now();
    bed.tick(requests, &mut Vec::new()).await;
    assert_eq!(bed.seam.stream_admissions(), 2, "the third starts at the tick's end");
    assert_eq!(sent.lock().unwrap()[2], (3, t0 + REPLY * 2 + K_FIRST_STREAM_WAIT));
}

#[tokio::test(start_paused = true)]
async fn a_stop_during_the_second_read_leaves_its_wake_read_for_the_restart() {
    let mut bed = WakeBed::new(true);
    let sent = Arc::default();
    let requests = vec![
        bed.read(1, driving_fields(), REPLY, &sent),
        bed.read(2, driving_fields(), REPLY, &sent),
    ];
    let mut streams = Vec::new();
    let hubs = [1, 2].map(|id| bed.pump.scheduler.vehicles[&core_id(id)].hub_id.unwrap());
    // The supervisor drops the loop while the second reply is pending.
    tokio::select! {
        _ = bed.tick(requests, &mut streams) => panic!("the second reply is pending"),
        () = sleep(REPLY + Duration::from_secs(1)) => {}
    }
    assert_eq!(sent.lock().unwrap().len(), 2);
    let rows = bed.pump.store.load_collector_state_rows().expect("rows");
    let row = |hub: Uuid| rows.vehicles.iter().find(|row| row.vehicle_id == hub);
    assert_eq!(row(hubs[0]).unwrap().phase, "driving", "the first wake is stored");
    assert_eq!(row(hubs[1]).and_then(|row| row.last_wake_read_at_ms), None);

    // Restarted well inside the idle limit, the Hub still asks for the second car's read.
    let now = Instant::now();
    let mut scheduler = VehicleScheduler::new_with(
        core_cadence(),
        crate::config::CollectorMode::Legacy,
        core_cadence().fleet_policy(),
        now,
        Arc::new(SystemCollectorClock),
        FixedJitter::constant(0.0),
    );
    scheduler.continuous_recording = true;
    let settings = crate::hub_pack::ProjectionCarSettings::default;
    let configured = [(hubs[0], 1, settings()), (hubs[1], 2, settings())];
    let snapshot = CollectorStateSnapshot::from_rows(rows, String::new(), &configured);
    scheduler.load(&snapshot, now);
    scheduler.accept_discovery([1, 2].map(|id| core_vehicle(id, "online")).to_vec(), now);
    assert!(scheduler.due_vehicles(now).contains(&core_id(2)));
    assert_ne!(scheduler.vehicles[&core_id(2)].reason, "wake_read_limited");
}

#[tokio::test(start_paused = true)]
async fn a_tick_with_no_first_stream_to_start_keeps_one_commit_and_no_delay() {
    // Case 1: the woken car is parked. Case 2: it drives, but its stream already runs.
    // Case 3: it drives, but an earlier run failed and its restart is spaced.
    for case in ["parked", "running", "spaced"] {
        let mut bed = WakeBed::new(true);
        let sent = Arc::default();
        let fields = if case == "parked" { parked_fields() } else { driving_fields() };
        let requests = vec![
            bed.read(1, fields, REPLY, &sent),
            bed.read(2, parked_fields(), REPLY, &sent),
        ];
        let mut streams = Vec::new();
        if case == "running" {
            streams = stream_with_producer(0).0;
        }
        if case == "spaced" {
            bed.pump.scheduler.vehicles.get_mut(&core_id(1)).unwrap().stream.task_failures = 1;
        }
        let t0 = Instant::now();
        bed.tick(requests, &mut streams).await;
        assert_eq!(bed.seam.stream_admissions(), 0, "{case}");
        assert_eq!(bed.seam.tick_commits(), 1, "{case}");
        assert_eq!(sent.lock().unwrap()[1], (2, t0 + REPLY), "{case}");
    }
}

#[tokio::test(start_paused = true)]
async fn a_failed_wake_commit_starts_no_stream_and_sends_no_further_read() {
    let mut bed = WakeBed::new(true);
    bed.seam.tick_volume_full.store(true, Ordering::SeqCst);
    let sent = Arc::default();
    let requests = vec![
        bed.read(1, driving_fields(), REPLY, &sent),
        bed.read(2, driving_fields(), REPLY, &sent),
    ];
    let mut streams = Vec::new();
    bed.tick(requests, &mut streams).await;
    assert_eq!((bed.seam.stream_admissions(), streams.len()), (0, 0));
    assert_eq!(sent.lock().unwrap().len(), 1, "the store's wait comes before another request");
    assert_eq!(bed.stored_reads(), 0);
    let scheduler = &mut bed.pump.scheduler;
    assert_eq!(scheduler.vehicles[&core_id(1)].phase, PollPhase::Asleep, "rolled back");
    assert!(scheduler.vehicles.values().all(|vehicle| !vehicle.in_flight));
    assert!(scheduler.wait_running(WaitReason::Store, Instant::now()));
    assert_eq!(scheduler.held_polls.len(), 1, "the driving reply waits for the store");

    // The store recovers, and the retry finds the car parked: the held reply is stored
    // before it, and no stream starts inside the tick.
    bed.seam.tick_volume_full.store(false, Ordering::SeqCst);
    sleep(Duration::from_secs(60)).await;
    bed.pump.scheduler.begin_tick();
    let now = Instant::now();
    bed.pump
        .scheduler
        .accept_discovery([1, 2].map(|id| core_vehicle(id, "online")).to_vec(), now);
    assert_eq!(bed.pump.scheduler.due_vehicles(now), vec![core_id(1), core_id(2)]);
    let requests = vec![
        bed.read(1, parked_fields(), REPLY, &sent),
        bed.read(2, parked_fields(), REPLY, &sent),
    ];
    bed.tick(requests, &mut streams).await;
    assert_eq!(bed.seam.stream_admissions(), 0, "the car no longer drives");
    assert!(bed.pump.scheduler.held_polls.is_empty());
    assert_eq!(bed.stored_reads(), 2);
}

#[tokio::test(start_paused = true)]
async fn a_stop_during_the_wake_commit_starts_no_stream() {
    let mut bed = WakeBed::new(true);
    let gate = bed.seam.arm_gate("tick-write");
    let sent = Arc::default();
    let requests = vec![
        bed.read(1, driving_fields(), REPLY, &sent),
        bed.read(2, driving_fields(), REPLY, &sent),
    ];
    let mut streams = Vec::new();
    let seam = Arc::clone(&bed.seam);
    // The supervisor drops the loop when it stops.
    tokio::select! {
        _ = bed.tick(requests, &mut streams) => panic!("the commit is held"),
        () = gate.arrived("the wake's commit", 1) => {}
    }
    assert_eq!((seam.stream_admissions(), streams.len()), (0, 0));
    assert_eq!(sent.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn a_stream_may_start_while_the_next_request_only_waits_for_the_credential() {
    let auth = auth_for(&url::Url::parse("http://127.0.0.1:9/").unwrap(), false);
    let CollectionAuth::Legacy { manager, fuse, .. } = &auth;
    assert!(stream_start_allowed(&auth));
    // The next request holds the fuse and has not taken the manager.
    let held = fuse.lock().await;
    assert!(stream_start_allowed(&auth));
    // A request in flight holds both.
    let in_flight = manager.lock().await;
    assert!(!stream_start_allowed(&auth));
    drop((held, in_flight));
    fuse.lock().await.note_stop(true);
    assert!(!stream_start_allowed(&auth), "a blown fuse refuses");
}

// ---- The whole Owner loop, with the real stream supervisor ----------------------------

/// An Owner API double of two cars and a stream peer. Both obey the test.
#[derive(Clone, Default)]
struct FirstStreamWire {
    awake: Arc<AtomicBool>,
    hold_second: Arc<AtomicBool>,
    lists: Arc<AtomicUsize>,
    second_reads: Arc<AtomicUsize>,
    second_replies: Arc<AtomicUsize>,
    /// The vehicle time of every driving reply: the later stream frames stay newer.
    drive_time: Arc<std::sync::OnceLock<i64>>,
    /// Frame values for car 1, sent in order once it is subscribed.
    frames: Arc<Mutex<std::collections::VecDeque<String>>>,
    subscribed: Arc<AtomicUsize>,
}

async fn first_stream_products(State(wire): State<FirstStreamWire>) -> axum::response::Response {
    let state = if wire.awake.load(Ordering::SeqCst) { "online" } else { "asleep" };
    let cars: Vec<Value> = [1, 2]
        .map(|id| {
            json!({"id": id, "vehicle_id": id, "vin": drain_vin(id), "state": state,
                   "display_name": format!("Wake {id}"), "in_service": false})
        })
        .to_vec();
    wire.lists.fetch_add(1, Ordering::SeqCst);
    (StatusCode::OK, json!({"response": cars, "count": 2}).to_string()).into_response()
}

async fn first_stream_read(
    State(wire): State<FirstStreamWire>,
    axum::extract::Path(id): axum::extract::Path<u64>,
) -> axum::response::Response {
    let mut fields = parked_fields();
    let mut at = current_epoch_millis().expect("clock");
    if id == 1 {
        fields = driving_fields();
        at = *wire.drive_time.get_or_init(|| at);
    } else {
        wire.second_reads.fetch_add(1, Ordering::SeqCst);
        while wire.hold_second.load(Ordering::SeqCst) {
            sleep(Duration::from_millis(5)).await;
        }
        wire.second_replies.fetch_add(1, Ordering::SeqCst);
    }
    fields["drive_state"]["timestamp"] = json!(at);
    (StatusCode::OK, json!({"response": fields}).to_string()).into_response()
}

/// The stream peer: only car 1's subscription is answered with frames.
async fn first_stream_peer(listener: TcpListener, wire: FirstStreamWire) {
    while let Ok((tcp, _)) = listener.accept().await {
        let wire = wire.clone();
        tokio::spawn(async move {
            let Ok(mut socket) = accept_async(tcp).await else { return };
            let mut tag = None;
            loop {
                tokio::select! {
                    message = socket.next() => {
                        let Some(Ok(message)) = message else { return };
                        let Message::Text(text) = message else { continue };
                        let frame: Value = serde_json::from_str(&text).expect("a JSON frame");
                        if frame["msg_type"] == "data:subscribe_oauth" && frame["tag"] == "1" {
                            assert_eq!(frame["token"], "stored-access", "the one credential");
                            wire.subscribed.fetch_add(1, Ordering::SeqCst);
                            tag = Some("1");
                        }
                    }
                    () = sleep(Duration::from_millis(5)), if tag.is_some() => {
                        let next = wire.frames.lock().unwrap().pop_front();
                        if let Some(value) = next {
                            let frame = json!({"msg_type": "data:update", "tag": "1", "value": value});
                            if socket.send(Message::Text(frame.to_string().into())).await.is_err() {
                                return;
                            }
                        }
                    }
                }
            }
        });
    }
}

async fn first_stream_until(label: &str, mut condition: impl FnMut() -> bool) {
    timeout(Duration::from_secs(60), async {
        while !condition() {
            sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("{label}"));
}

/// The positions of car 1's open drive at or after `from_ms`, by time. Only its stream
/// has a place: the replies carry none.
fn first_stream_positions(store: &HubStore, from_ms: i64) -> Vec<i64> {
    let connection = store.open().expect("connection");
    let mut statement = connection
        .prepare(
            "SELECT CAST(json_extract(row_json, '$.date_ms') AS INTEGER) AS at_ms
               FROM lifecycle_open_rows
              WHERE source_table = 'positions' AND at_ms >= ?1 ORDER BY at_ms",
        )
        .expect("positions");
    statement
        .query_map([from_ms], |row| row.get(0))
        .expect("positions")
        .collect::<Result<_, _>>()
        .expect("positions")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_owner_loop_stores_a_driving_stream_while_another_cars_read_is_held() {
    crate::crypto::install_default_provider();
    let temporary = crate::private_tempdir().expect("temporary Hub");
    let store = HubStore::initialize(temporary.path()).expect("Hub store");
    let cursor_key = CursorKey::from_bytes([0x23; 32]);
    let vehicles = [1, 2].map(|id| Vehicle::for_test(id as u64, &drain_vin(id), "asleep"));
    let cars = ManualCollection { vehicles: vehicles.to_vec(), snapshots: vec![], failures: vec![] };
    finish_collection_for_provider(&store, &cursor_key, &cars, CollectorProvider::Legacy)
        .await
        .expect("configure the cars");
    let wire = FirstStreamWire::default();
    wire.hold_second.store(true, Ordering::SeqCst);
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("listener");
    let base = url::Url::parse(&format!("http://{}/", listener.local_addr().unwrap())).unwrap();
    let router = Router::new()
        .route("/api/1/products", get(first_stream_products))
        .route("/api/1/vehicles/{id}/vehicle_data", get(first_stream_read))
        .with_state(wire.clone());
    let server = tokio::spawn(async move { axum::serve(listener, router).await.expect("double") });
    let peer = TcpListener::bind("127.0.0.1:0").await.expect("stream listener");
    let endpoint = format!("ws://{}/streaming/", peer.local_addr().unwrap());
    let peer = tokio::spawn(first_stream_peer(peer, wire.clone()));

    let seam = Arc::new(SupervisedCollectorTestSeam::default());
    let (ready, started) = oneshot::channel();
    let (shutdown, stop) = oneshot::channel::<()>();
    let (task_store, config) = (store.clone(), supervised_restart_test_config(temporary.path()));
    let auth = auth_for(&base, false);
    let client = OwnerApi::for_fake_http(base, Duration::from_secs(120)).expect("client");
    let cadence = CollectorCadence {
        offline_drive_timeout: Duration::from_secs(600),
        ..supervised_restart_test_cadence()
    };
    let task = tokio::spawn(SUPERVISED_COLLECTOR_TEST_SEAM.scope(Arc::clone(&seam), async move {
        run_supervised_with_access(
            &task_store,
            &config,
            cadence,
            client,
            auth,
            endpoint,
            cursor_key,
            Some(ready),
            RunWriteGuard::for_run(None),
            async move {
                let _ = stop.await;
            },
        )
        .await
    }));
    started.await.expect("the loop is ready");
    first_stream_until("both cars are seen asleep", || seam.tick_checkpoints().len() >= 2).await;

    wire.awake.store(true, Ordering::SeqCst);
    first_stream_until("the driving reply", || wire.drive_time.get().is_some()).await;
    let from = current_epoch_millis().expect("clock") + 1;
    let send = |at_ms: i64| {
        let value = format!("{at_ms},30,12345.6,80,25,,51.5,-0.12,15,D,241.25,230.5,180");
        wire.frames.lock().unwrap().push_back(value);
    };
    let mut scheduled = Vec::new();
    // Each new value is at least 100 ms after the one before it.
    let mut next = async || {
        sleep(Duration::from_millis(110)).await;
        scheduled.push(current_epoch_millis().expect("clock"));
        *scheduled.last().unwrap()
    };
    // The first value ends the wait for the stream.
    send(next().await);
    first_stream_until("the second read is pending", || wire.second_reads.load(Ordering::SeqCst) == 1).await;
    // While the second car's reply is held on the credential: two values, one repeated.
    send(next().await);
    let repeated = next().await;
    send(repeated);
    send(repeated);
    first_stream_until("the values are stored behind the held read", || {
        first_stream_positions(&store, from).contains(&repeated)
    })
    .await;
    assert_eq!(first_stream_positions(&store, from).len(), 3);
    assert_eq!(wire.second_replies.load(Ordering::SeqCst), 0, "the second reply is still held");
    assert_eq!(wire.subscribed.load(Ordering::SeqCst), 1);

    wire.hold_second.store(false, Ordering::SeqCst);
    first_stream_until("the second reply", || wire.second_replies.load(Ordering::SeqCst) >= 1).await;
    let mut last = 0;
    for _ in 0..3 {
        last = next().await;
        send(last);
    }
    first_stream_until("the later values are stored", || {
        first_stream_positions(&store, from).contains(&last)
    })
    .await;
    shutdown.send(()).expect("stop");
    timeout(Duration::from_secs(60), task).await.expect("the loop ends").unwrap().expect("an orderly stop");
    server.abort();
    peer.abort();

    // Every scheduled value is there once after a restart, and none twice.
    drop(store);
    let reopened = HubStore::initialize(temporary.path()).expect("reopen");
    assert_eq!(scheduled.len(), 6);
    assert_eq!(first_stream_positions(&reopened, from), scheduled);
}
