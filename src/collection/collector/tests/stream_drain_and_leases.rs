// SPDX-License-Identifier: AGPL-3.0-only

// The C3 fix round for the Codex findings R04 (the stream queues are drained while
// Owner API or credential work is pending) and R05 (an account stop leaves no car
// marked in flight). Synthetic data only; paused time, no network.

/// A scheduler with three online cars, all due, and a store.
struct PumpBed {
    _directory: tempfile::TempDir,
    store: HubStore,
    scheduler: VehicleScheduler,
    identities: IdentityCache,
    cursor_key: CursorKey,
    terrain: mpsc::Sender<()>,
    _terrain_rx: mpsc::Receiver<()>,
    t0: Instant,
}

impl PumpBed {
    fn new() -> Self {
        let (directory, store) = migrated_store();
        let t0 = Instant::now();
        let mut scheduler = VehicleScheduler::new_with(
            core_cadence(),
            crate::config::CollectorMode::Legacy,
            core_cadence().fleet_policy(),
            t0,
            Arc::new(SystemCollectorClock),
            FixedJitter::constant(0.0),
        );
        let cars = [1, 2, 3].map(|id| core_vehicle(id, "online"));
        scheduler.accept_discovery(cars.to_vec(), t0);
        let (terrain, terrain_rx) = mpsc::channel(8);
        Self {
            _directory: directory,
            store,
            scheduler,
            identities: IdentityCache::default(),
            cursor_key: CursorKey::from_bytes([0x47; 32]),
            terrain,
            _terrain_rx: terrain_rx,
            t0,
        }
    }

    fn run(&mut self) -> TickRun<'_> {
        TickRun {
            scheduler: &mut self.scheduler,
            identities: &mut self.identities,
            commit: TickCommit {
                store: &self.store,
                cursor_key: &self.cursor_key,
                provider: CollectorProvider::Legacy,
                offline_drive_timeout: Duration::from_secs(600),
            },
            batch: TickBatch::default(),
            terrain_wake: &self.terrain,
            any_wrote: false,
        }
    }
}

/// A read of `id` that answers `after` later.
fn slow_read(id: u64, after: Duration) -> TickFuture<'static> {
    Box::pin(async move {
        tokio::time::sleep(after).await;
        (
            TickKey::Read(core_id(id)),
            Ok(TickPayload::Data(VehicleData::for_test(id, parked_fields()))),
        )
    })
}

/// A stream runtime for car 1 whose queue holds two events, and a producer that
/// sends `count` events with C4's 10 s wait for room (C4 R49). Returns the runtime,
/// the number of events the producer has put on the queue, and the producer.
fn stream_with_producer(
    count: usize,
) -> (
    Vec<VehicleStreamRuntime>,
    Arc<AtomicUsize>,
    tokio::task::JoinHandle<mpsc::Sender<StreamEvent>>,
) {
    let (sender, receiver) = mpsc::channel(2);
    let streams = vec![VehicleStreamRuntime {
        vehicle_id: core_id(1),
        power_gate: Arc::new(StreamPowerGate::default()),
        sensitive_access_failure: Arc::new(AtomicBool::new(false)),
        events: receiver,
        _shutdown: None,
        quiet: None,
        task: None,
        held_frame: None,
    }];
    let delivered = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&delivered);
    let producer = tokio::spawn(async move {
        for _ in 0..count {
            // The supervisor ends the run when this wait runs out (C4 R49).
            timeout(Duration::from_secs(10), sender.send(StreamEvent::Healthy))
                .await
                .expect("room in the queue within C4's 10 s wait")
                .expect("the receiver is alive");
            counter.fetch_add(1, Ordering::SeqCst);
        }
        sender
    });
    (streams, delivered, producer)
}

#[tokio::test(start_paused = true)]
async fn r56g_the_stream_queue_is_drained_while_the_ticks_requests_are_pending() {
    let mut bed = PumpBed::new();
    let due = bed.scheduler.due_vehicles(bed.t0);
    assert_eq!(due.len(), 3);
    let (mut streams, delivered, producer) = stream_with_producer(10);
    let mut projection = HashMap::new();
    let mut pending = StreamDrainResult::default();
    let mut budget = DrainBudget::new(Instant::now());
    let store = bed.store.clone();
    let started = Instant::now();
    let mut run = bed.run();
    // Every read answers after 5 s: far beyond the 100 ms drain bound, and half of
    // C4's wait for room in a queue of two.
    let requests = due
        .iter()
        .map(|id| slow_read(id.get(), Duration::from_secs(5)))
        .collect::<Vec<_>>();
    drive_requests(
        &mut run,
        requests,
        Some(StreamPump {
            store: &store,
            streams: &mut streams,
            projection_car_ids: &mut projection,
            pending: &mut pending,
            budget: &mut budget,
        }),
        |run: &mut TickRun<'_>, key, result, now| {
            let (TickKey::Read(id), Ok(TickPayload::Data(snapshot))) = (key, result) else {
                panic!("a read result");
            };
            run.scheduler
                .vehicle_succeeded(id, poll_phase(&snapshot), true, now);
            Ok(ReadFlow::Continue)
        },
    )
    .await
    .expect("tick");
    assert_eq!(
        Instant::now() - started,
        Duration::from_secs(5),
        "the drain does not delay the requests"
    );
    drop(run);
    // Every event reached the loop's side of the queue while the reads waited, so
    // the producer never waited long enough for the supervisor to end the run.
    tokio::task::yield_now().await;
    assert_eq!(delivered.load(Ordering::SeqCst), 10);
    assert!(streams[0].events.is_empty());
    assert_eq!(pending.transition, StreamAuthenticationTransition::Authenticated);
    drop(producer.await.expect("producer"));
}

#[tokio::test(start_paused = true)]
async fn r56g_the_stream_queue_is_drained_while_a_list_or_a_refresh_is_pending() {
    let mut bed = PumpBed::new();
    let (mut streams, delivered, producer) = stream_with_producer(10);
    let mut projection = HashMap::new();
    let mut pending = StreamDrainResult::default();
    let mut budget = DrainBudget::new(Instant::now());
    let store = bed.store.clone();
    let output = StreamPump {
        store: &store,
        streams: &mut streams,
        projection_car_ids: &mut projection,
        pending: &mut pending,
        budget: &mut budget,
    }
    .while_waiting(&mut bed.scheduler, async {
        // A list, or a token refresh the loop's maintenance starts, that takes
        // 30 s: three times C4's wait for room.
        tokio::time::sleep(Duration::from_secs(30)).await;
        "the answer"
    })
    .await
    .expect("no store fault");
    // The work's own output is returned untouched, and nothing was lost meanwhile.
    assert_eq!(output, "the answer");
    assert_eq!(delivered.load(Ordering::SeqCst), 10);
    assert!(streams[0].events.is_empty());
    assert_eq!(pending.transition, StreamAuthenticationTransition::Authenticated);
    drop(producer.await.expect("producer"));
}

#[tokio::test(start_paused = true)]
async fn r56g_without_a_stream_the_wait_is_the_work_alone() {
    let mut bed = PumpBed::new();
    let mut streams: Vec<VehicleStreamRuntime> = Vec::new();
    let mut projection = HashMap::new();
    let mut pending = StreamDrainResult::default();
    let mut budget = DrainBudget::new(Instant::now());
    let store = bed.store.clone();
    let started = Instant::now();
    let output = StreamPump {
        store: &store,
        streams: &mut streams,
        projection_car_ids: &mut projection,
        pending: &mut pending,
        budget: &mut budget,
    }
    .while_waiting(&mut bed.scheduler, async {
        tokio::time::sleep(Duration::from_millis(250)).await;
        7
    })
    .await
    .expect("no store fault");
    assert_eq!(output, 7);
    assert_eq!(Instant::now() - started, Duration::from_millis(250));
}

/// The loop's own list, through the real credential unit: the stored access token is
/// refused, the unit exchanges the refresh token at an issuer that takes 1.2 s, and
/// the list is resent. The stream queue (room for two) is drained all the while, so a
/// producer that C4 would end after 10 s without room delivers all ten events before
/// the list returns.
#[tokio::test]
async fn r56g_the_loops_list_drains_the_stream_queue_while_its_refresh_is_pending() {
    let (fake, base, client, server) = auth_fake().await;
    let auth = auth_for(&base, false);
    fake.token_delay.store(1_200, Ordering::SeqCst);
    fake.rejected
        .lock()
        .unwrap()
        .insert("stored-access".to_owned());
    let mut bed = PumpBed::new();
    let (mut streams, delivered, producer) = stream_with_producer(10);
    let mut projection = HashMap::new();
    let mut pending = StreamDrainResult::default();
    let mut budget = DrainBudget::new(Instant::now());
    let store = bed.store.clone();
    let ledger = bed.scheduler.request_ledger();
    let checked = list_with_stream_drain(
        StreamPump {
            store: &store,
            streams: &mut streams,
            projection_car_ids: &mut projection,
            pending: &mut pending,
            budget: &mut budget,
        },
        &mut bed.scheduler,
        &client,
        &auth,
        true,
        &ledger,
    )
    .await
    .expect("no store fault");
    assert!(checked.result.is_ok(), "the list succeeds after the refresh");
    assert_eq!(fake.token_requests(), 1, "the list waited for one token exchange");
    assert_eq!(delivered.load(Ordering::SeqCst), 10);
    assert!(streams[0].events.is_empty());
    assert_eq!(pending.transition, StreamAuthenticationTransition::Authenticated);
    drop(producer.await.expect("producer"));
    server.abort();
}

#[test]
fn r56g_drain_results_fold_in_the_order_the_loop_needs() {
    use StreamAuthenticationTransition::{Authenticated, NoChange, Rejected};
    let drained = |transition, ended: Vec<u64>, backlog| StreamDrainResult {
        transition,
        backlog,
        terminal_error: None,
        ended: ended.into_iter().map(core_id).collect(),
    };
    let mut folded = StreamDrainResult::default();
    assert_eq!(folded.transition, NoChange);
    folded.absorb(drained(Authenticated, vec![1], true));
    folded.absorb(drained(Rejected, vec![2], false));
    folded.absorb(drained(Authenticated, vec![], false));
    folded.absorb(drained(NoChange, vec![], false));
    // A rejection outranks an authentication, the ended runs add up, and the
    // backlog is the last drain's.
    assert_eq!(folded.transition, Rejected);
    assert_eq!(folded.ended, vec![core_id(1), core_id(2)]);
    assert!(!folded.backlog);
    // The first terminal error stays.
    folded.absorb(StreamDrainResult {
        terminal_error: Some(CollectorError::SensitiveAccessUnavailable),
        ..Default::default()
    });
    folded.absorb(StreamDrainResult {
        terminal_error: Some(CollectorError::SelectedVehicleMissing),
        ..Default::default()
    });
    assert!(matches!(
        folded.terminal_error,
        Some(CollectorError::SensitiveAccessUnavailable)
    ));
}

#[tokio::test(start_paused = true)]
async fn r56e_an_ended_run_met_during_a_wait_is_removed_after_the_tick_and_a_terminal_error_ends_the_collector() {
    let mut bed = PumpBed::new();
    let (mut streams, _delivered, producer) = stream_with_producer(0);
    drop(producer.await.expect("producer"));
    assert_eq!(streams.len(), 1);
    let mut projection = HashMap::new();
    let store = bed.store.clone();
    // Nothing pending: nothing changes.
    let mut pending = StreamDrainResult::default();
    settle_pending_stream_drain(&store, &mut bed.scheduler, &mut streams, &mut projection, &mut pending)
        .await
        .expect("nothing to settle");
    assert_eq!(streams.len(), 1);
    // A run that ended during a wait is removed, and a rejection is left for the
    // loop's next drain.
    pending.ended.push(core_id(1));
    pending.transition = StreamAuthenticationTransition::Rejected;
    settle_pending_stream_drain(&store, &mut bed.scheduler, &mut streams, &mut projection, &mut pending)
        .await
        .expect("settled");
    assert!(streams.is_empty());
    assert!(pending.ended.is_empty());
    assert_eq!(pending.transition, StreamAuthenticationTransition::Rejected);
    // A terminal error met during a wait ends the collector, once.
    pending.terminal_error = Some(CollectorError::SensitiveAccessUnavailable);
    let error = settle_pending_stream_drain(
        &store,
        &mut bed.scheduler,
        &mut streams,
        &mut projection,
        &mut pending,
    )
    .await
    .expect_err("terminal");
    assert!(matches!(error, CollectorError::SensitiveAccessUnavailable));
    assert!(pending.terminal_error.is_none());
}

// ---- R05 -------------------------------------------------------------------------

#[tokio::test(start_paused = true)]
async fn r47_a_terminal_read_leaves_no_car_marked_in_flight_and_every_car_due_after_the_stop() {
    let mut bed = PumpBed::new();
    let due = bed.scheduler.due_vehicles(bed.t0);
    assert_eq!(due, vec![core_id(1), core_id(2), core_id(3)]);
    let started = Instant::now();
    let mut run = bed.run();
    // Car 1's read comes back at once with an answer that stops the account; the
    // other two are still waiting for their answers.
    let requests: Vec<TickFuture<'_>> = vec![
        Box::pin(async {
            (
                TickKey::Read(core_id(1)),
                Err(CollectorError::OwnerApiAuth(OwnerApiAuthError::NotSignedIn)),
            )
        }),
        slow_read(2, Duration::from_secs(300)),
        slow_read(3, Duration::from_secs(300)),
    ];
    let flow = drive_requests(
        &mut run,
        requests,
        None,
        |run: &mut TickRun<'_>, key, result, now| {
            assert!(matches!(key, TickKey::Read(id) if id == core_id(1)));
            assert!(result.is_err());
            run.scheduler.enter_credential_stop(now);
            Ok(ReadFlow::SignedOut)
        },
    )
    .await
    .expect("tick");
    assert_eq!(flow, ReadFlow::SignedOut);
    assert!(
        Instant::now() - started < Duration::from_secs(1),
        "the stop does not wait for the other reads"
    );
    drop(run);
    for id in [1, 2, 3] {
        assert!(
            !bed.scheduler.vehicles[&core_id(id)].in_flight,
            "car {id} is not in flight any more"
        );
    }
    // Once the stop is lifted every car is due again: nothing hides it from the
    // next tick.
    let later = bed.t0 + Duration::from_secs(10);
    bed.scheduler.clear_credential_stop(later);
    assert_eq!(
        bed.scheduler.due_vehicles(later),
        vec![core_id(1), core_id(2), core_id(3)]
    );
}

// ---- R06 -------------------------------------------------------------------------

/// A graceful shutdown drops the collection future, and with it the caller of a
/// Fleet token refresh that Tesla has not yet answered. The shutdown waits for the
/// exchange to store its successor before the clients are dropped, so an ordinary
/// stop does not cost the refresh chain (C3 R8, Codex R06).
#[tokio::test]
async fn r06_shutdown_waits_for_a_started_fleet_exchange_to_store_its_successor() {
    let temporary = crate::private_tempdir().expect("temporary Hub");
    let store = HubStore::initialize(temporary.path()).expect("Hub store");
    crate::legacy_owner_credentials::load_or_create_cursor_key(temporary.path())
        .expect("cursor key");
    let credentials = FleetSetupCredentials::new(
        "fleet-old-access".to_owned(),
        "fleet-old-refresh".to_owned(),
        "fleet-client".to_owned(),
        crate::fleet_api::FleetRegion::EuropeMiddleEastAndAfrica,
        60,
    )
    .expect("setup credentials");
    crate::auth::credential_vault::fixtures::seed_fleet_setup_credentials(
        &store,
        temporary.path(),
        &credentials,
        UNIX_EPOCH + Duration::from_secs(1_000),
    )
    .expect("persist due credentials");
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("fake auth listener");
    let address = listener.local_addr().expect("fake auth address");
    let router = Router::new().route(
        "/oauth2/v3/token",
        post(|| async {
            tokio::time::sleep(Duration::from_millis(400)).await;
            (
                StatusCode::OK,
                [("content-type", "application/json")],
                r#"{"access_token":"e30.eyJzY3AiOlsidmVoaWNsZV9kZXZpY2VfZGF0YSIsInZlaGljbGVfbG9jYXRpb24iXX0.fleet-next-access","refresh_token":"fleet-next-refresh","expires_in":28800,"token_type":"Bearer"}"#,
            )
        }),
    );
    let server = tokio::spawn(async move {
        axum::serve(listener, router).await.expect("fake auth server");
    });
    let auth_api = FleetAuthApi::for_fake_http(
        url::Url::parse(&format!("http://{address}/oauth2/v3/token")).expect("fake auth URL"),
        Duration::from_secs(5),
    )
    .expect("fake Fleet auth client");
    let manager = Arc::new(tokio::sync::Mutex::new(
        FleetAuthManager::from_store(store.clone(), temporary.path()).expect("Fleet manager"),
    ));
    // The collection future is dropped 50 ms into the exchange.
    {
        let mut guard = manager.lock().await;
        assert!(
            timeout(
                Duration::from_millis(50),
                guard.refresh_now(&auth_api, SystemTime::now())
            )
            .await
            .is_err()
        );
    }
    assert!(collector_unresolved(&store,true).expect("open attempt"));

    let settlement = settle_fleet_exchange(&manager, None).await;
    assert!(
        matches!(settlement, FleetSettlement::Settled),
        "the exchange completed: {settlement:?}"
    );
    settlement.into_result().expect("settled");

    assert!(
        !collector_unresolved(&store,true).expect("closed attempt"),
        "the successor is stored before the clients are dropped"
    );
    let stored = collector_pair_snapshot(&store,true).expect("Fleet credentials");
    assert_eq!(
        stored.2,
        Some(manager.lock().await.credential_generation())
    );
    server.abort();
    let _ = server.await;
}

// ---- P3b (B2 fix round): the Fleet settlement's typed outcome ---------------------------------------

/// Fleet credentials that are due, and a manager over them whose detached exchange
/// a test scripts: it takes a rotated answer after a hold, and runs the real
/// validation, admission check, encryption and guarded write (P3b.3).
struct SettlementBed {
    temporary: tempfile::TempDir,
    store: HubStore,
    manager: Arc<tokio::sync::Mutex<FleetAuthManager>>,
    auth_api: FleetAuthApi,
    admission: Option<Arc<crate::hub_user_process::AdmittedUserHub>>,
    encryption: Arc<AtomicUsize>,
}

impl SettlementBed {
    async fn new(admitted: bool) -> Self {
        let temporary = crate::private_tempdir().expect("temporary Hub");
        let store = HubStore::initialize(temporary.path()).expect("Hub store");
        crate::legacy_owner_credentials::load_or_create_cursor_key(temporary.path())
            .expect("cursor key");
        let credentials = FleetSetupCredentials::new(
            "fleet-old-access".to_owned(),
            "fleet-old-refresh".to_owned(),
            "fleet-client".to_owned(),
            crate::fleet_api::FleetRegion::EuropeMiddleEastAndAfrica,
            60,
        )
        .expect("setup credentials");
        crate::auth::credential_vault::fixtures::seed_fleet_setup_credentials(
            &store,
            temporary.path(),
            &credentials,
            UNIX_EPOCH + Duration::from_secs(1_000),
        )
        .expect("persist due credentials");
        let admission = admitted.then(|| {
            crate::auth::credential_vault::fixtures::fixture_admission(&store, temporary.path())
        });
        let mut manager = match &admission {
            Some(admission) => {
    let runtime_store = store.clone();
    let runtime_path = temporary.path();
    let runtime_admission = Arc::clone(admission);
    let runtime_loss = None;
    crate::auth::credential_vault::CredentialVault::open_for_runtime(
        runtime_store.clone(), std::sync::Arc::clone(&runtime_admission), runtime_path, runtime_loss.as_ref(),
    )
    .map_err(crate::fleet_credentials::FleetCredentialError::from)
    .and_then(|vault| FleetAuthManager::from_store_for_admitted_user(vault, runtime_path, runtime_admission, runtime_loss))
},
            None => FleetAuthManager::from_store(store.clone(), temporary.path()),
        }
        .expect("Fleet manager");
        let encryption = manager.observe_exchange_encryption();
        let auth_api = FleetAuthApi::for_fake_http(
            url::Url::parse("http://127.0.0.1:9/oauth2/v3/token").expect("unused auth URL"),
            Duration::from_secs(1),
        )
        .expect("Fleet auth client");
        Self {
            temporary,
            store,
            manager: Arc::new(tokio::sync::Mutex::new(manager)),
            auth_api,
            admission,
            encryption,
        }
    }

    /// Start a detached exchange that takes a rotated answer once `hold` ends.
    async fn start_exchange(&self, hold: impl Future<Output = ()> + Send + 'static) {
        let scripted = crate::fleet_credentials::ScriptedExchange {
            refreshed: crate::fleet_api::FleetRefreshedTokens {
                access_token: crate::fleet_api::FleetAccessToken::new("e30.eyJzY3AiOlsidmVoaWNsZV9kZXZpY2VfZGF0YSIsInZlaGljbGVfbG9jYXRpb24iXX0.fleet-next-access")
                    .expect("access token"),
                refresh_token: crate::fleet_api::FleetRefreshToken::new("fleet-next-refresh")
                    .expect("refresh token"),
                expires_in_seconds: 28_800,
            },
            hold: Box::pin(hold),
        };
        self.manager
            .lock()
            .await
            .start_scripted_exchange(&self.auth_api, SystemTime::now(), scripted)
            .expect("the exchange starts");
    }

    fn encryption_entries(&self) -> usize {
        self.encryption.load(Ordering::SeqCst)
    }

    /// Deny the retained admission by replacing its lock file.
    fn deny_admission(&self) {
        let lock_path = self
            .temporary
            .path()
            .join(crate::user_lifetime_lock::LOCK_FILE_NAME);
        fs::remove_file(&lock_path).expect("remove the admitted lock path");
        fs::write(&lock_path, b"").expect("replace the admitted lock path");
        fs::set_permissions(&lock_path, fs::Permissions::from_mode(0o600))
            .expect("replacement lock mode");
    }

    /// The stored pair's generation and the state of the refresh attempts.
    fn stored(&self) -> (Option<Uuid>, Vec<String>) {
        let generation = collector_pair_snapshot(&self.store,true).and_then(|row|row.2);
        let outcomes = self
            .store
            .open()
            .expect("catalogue")
            .prepare(
                "SELECT outcome FROM outbound_request_receipts
                  WHERE transport = 'fleet_api' AND operation = 'token_refresh' ORDER BY id",
            )
            .expect("receipts query")
            .query_map([], |row| row.get::<_, String>(0))
            .expect("receipts")
            .collect::<Result<Vec<_>, _>>()
            .expect("receipts read");
        (generation, outcomes)
    }
}

#[tokio::test(start_paused = true)]
async fn r06_settlement_covers_completion_before_65_seconds() {
    // An exchange whose answer is due at 64 seconds, through the real receipt,
    // validation, encryption and guarded write, with no socket: the settlement's
    // allowance covers it, and the successor is stored and adopted at 64 seconds.
    let bed = SettlementBed::new(false).await;
    let input = bed.stored().0;
    let began = Instant::now();
    bed.start_exchange(tokio::time::sleep(Duration::from_secs(64))).await;

    let settlement = settle_fleet_exchange(&bed.manager, None).await;

    assert!(matches!(settlement, FleetSettlement::Settled), "{settlement:?}");
    assert_instant_near(Instant::now(), began + Duration::from_secs(64), "the completion");
    let (generation, outcomes) = bed.stored();
    assert_ne!(generation, input, "the successor is stored");
    assert_eq!(outcomes, ["success"]);
    assert_eq!(
        generation,
        Some(bed.manager.lock().await.credential_generation()),
        "and adopted"
    );
    assert_eq!(bed.encryption_entries(), 1);
}

#[tokio::test(start_paused = true)]
async fn r06_settlement_expires_at_65_seconds() {
    // The same exchange due at 66 seconds: the settlement gives up at 65 with its
    // typed timeout, the attempt unresolved and the original pair stored. The job is
    // aborted and joined before time moves on.
    let bed = SettlementBed::new(false).await;
    let input = bed.stored().0;
    let began = Instant::now();
    bed.start_exchange(tokio::time::sleep(Duration::from_secs(66))).await;

    let settlement = settle_fleet_exchange(&bed.manager, None).await;

    assert!(matches!(settlement, FleetSettlement::TimedOut), "{settlement:?}");
    assert_instant_near(Instant::now(), began + Duration::from_secs(65), "the timeout");
    bed.manager.lock().await.abort_exchange_for_test().await;
    let (generation, outcomes) = bed.stored();
    assert_eq!(generation, input, "the original pair stands");
    assert_eq!(outcomes, ["started"], "the attempt stays unresolved");
    assert!(collector_unresolved(&bed.store,true).expect("receipts"));
    assert_eq!(bed.encryption_entries(), 0);
    assert!(settlement.into_result().is_ok(), "a timeout is no error of the run");
}

#[tokio::test(start_paused = true)]
async fn fleet_settlement_returns_late_sensitive_failure() {
    // A held real job whose admission was intact when it started and is denied
    // before the encryption: the settlement returns the sensitive failure typed, and
    // the run's result carries it. The settlement's own boundary check is off in the
    // first case (no admission is passed), so the failure is the job's.
    let bed = SettlementBed::new(true).await;
    let input = bed.stored().0;
    let (release, held) = oneshot::channel::<()>();
    bed.start_exchange(async move {
        let _ = held.await;
    })
    .await;
    bed.deny_admission();
    release.send(()).expect("the job is held");
    let settlement = settle_fleet_exchange(&bed.manager, None).await;
    assert!(
        matches!(
            &settlement,
            FleetSettlement::Failed(FleetCredentialError::SensitiveAccessUnavailable)
        ),
        "{settlement:?}"
    );
    assert_eq!(bed.encryption_entries(), 0, "a denied job does not encrypt");
    assert_eq!(bed.stored(), (input, vec!["started".to_owned()]), "the attempt stays fenced");
    let result = settlement.into_result();
    assert!(
        matches!(&result, Err(error) if loses_sensitive_access(error)),
        "{result:?}"
    );

    // Positive control: the same job with the admission intact is settled.
    let control = SettlementBed::new(true).await;
    let (release, held) = oneshot::channel::<()>();
    control
        .start_exchange(async move {
            let _ = held.await;
        })
        .await;
    release.send(()).expect("the job is held");
    let settlement = settle_fleet_exchange(&control.manager, control.admission.as_deref()).await;
    assert!(matches!(settlement, FleetSettlement::Settled), "{settlement:?}");
    assert_eq!(control.encryption_entries(), 1);

    // The denial at the settlement's own boundary stays sensitive when the wait ends
    // by the allowance: the timeout does not hide it.
    let late = SettlementBed::new(true).await;
    late.start_exchange(tokio::time::sleep(Duration::from_secs(66))).await;
    late.deny_admission();
    let settlement = settle_fleet_exchange(&late.manager, late.admission.as_deref()).await;
    assert!(
        matches!(
            &settlement,
            FleetSettlement::Failed(FleetCredentialError::SensitiveAccessUnavailable)
        ),
        "{settlement:?}"
    );
    late.manager.lock().await.abort_exchange_for_test().await;
}

// ---- P2 (B2 fix round): one drain deadline for every wait --------------------------------------------

/// A stream runtime for car 1 with an empty queue, and the sender that keeps it open.
fn idle_stream() -> (Vec<VehicleStreamRuntime>, mpsc::Sender<StreamEvent>) {
    let (events, receiver) = mpsc::channel(8);
    let streams = vec![VehicleStreamRuntime {
        vehicle_id: core_id(1),
        power_gate: Arc::new(StreamPowerGate::default()),
        sensitive_access_failure: Arc::new(AtomicBool::new(false)),
        events: receiver,
        _shutdown: None,
        quiet: None,
        task: None,
        held_frame: None,
    }];
    (streams, events)
}

/// Paused time rounds a timer up to its millisecond tick, so an instant is the
/// expected one or at most two milliseconds after it.
fn assert_instant_near(actual: Instant, expected: Instant, label: &str) {
    assert!(
        actual >= expected && actual - expected <= Duration::from_millis(2),
        "{label}: {:?} after the expected instant",
        actual.checked_duration_since(expected)
    );
}

fn assert_marks(budget: &DrainBudget, t0: Instant, offsets_ms: &[u64]) {
    assert_eq!(budget.marks.len(), offsets_ms.len(), "{:?}", budget.marks);
    for (mark, offset) in budget.marks.iter().zip(offsets_ms) {
        assert_instant_near(*mark, t0 + Duration::from_millis(*offset), &format!("drain at +{offset}"));
    }
}

#[tokio::test(start_paused = true)]
async fn r56g_a_wait_uses_the_previous_drain_deadline() {
    let mut bed = PumpBed::new();
    // The scheduler's clock is frozen: the drain deadline reads the runtime's timer,
    // never the scheduler's clock.
    let manual = ManualClock::new(Instant::now(), CORE_W0);
    bed.scheduler.clock = manual.clone();
    let frozen = manual.mono_now();
    let (mut streams, _events) = idle_stream();
    let mut projection = HashMap::new();
    let mut pending = StreamDrainResult::default();
    let store = bed.store.clone();
    let t0 = Instant::now();
    let mut budget = DrainBudget::new(t0);
    budget.mark();
    tokio::time::advance(Duration::from_millis(60)).await;
    // The wait begins 60 ms into the interval and lasts 300 ms: the drains are due
    // 100 ms after the previous one, not 100 ms after the wait began.
    StreamPump {
        store: &store,
        streams: &mut streams,
        projection_car_ids: &mut projection,
        pending: &mut pending,
        budget: &mut budget,
    }
    .while_waiting(&mut bed.scheduler, async {
        tokio::time::sleep(Duration::from_millis(300)).await;
    })
    .await
    .expect("no store fault");
    assert_marks(&budget, t0, &[0, 100, 200, 300]);
    // Another wait, which begins at +360 with the deadline at +400, and ends before
    // it, drains nothing.
    StreamPump {
        store: &store,
        streams: &mut streams,
        projection_car_ids: &mut projection,
        pending: &mut pending,
        budget: &mut budget,
    }
    .while_waiting(&mut bed.scheduler, async {
        tokio::time::sleep(Duration::from_millis(20)).await;
    })
    .await
    .expect("no store fault");
    assert_marks(&budget, t0, &[0, 100, 200, 300]);
    // An expired deadline is serviced even when the work is ready at once: the time is
    // +500 ms now, and the last drain (+300 ms) made the deadline +400 ms.
    tokio::time::advance(Duration::from_millis(120)).await;
    let output = StreamPump {
        store: &store,
        streams: &mut streams,
        projection_car_ids: &mut projection,
        pending: &mut pending,
        budget: &mut budget,
    }
    .while_waiting(&mut bed.scheduler, async { 5 })
    .await
    .expect("no store fault");
    assert_eq!(output, 5);
    assert_eq!(budget.marks.len(), 5, "the expired deadline was serviced first");
    assert_instant_near(
        *budget.marks.last().expect("a drain"),
        t0 + Duration::from_millis(500),
        "the drain of the ready wait",
    );
    // Repeated: the same wait again, with the interval just restarted, is not
    // drained, and one that begins late is drained at once and then every 100 ms.
    let output = StreamPump {
        store: &store,
        streams: &mut streams,
        projection_car_ids: &mut projection,
        pending: &mut pending,
        budget: &mut budget,
    }
    .while_waiting(&mut bed.scheduler, async { 6 })
    .await
    .expect("no store fault");
    assert_eq!(output, 6);
    assert_eq!(budget.marks.len(), 5, "no drain is due again yet");
    assert_eq!(manual.mono_now(), frozen, "the scheduler's clock never moved");
}

#[tokio::test(start_paused = true)]
async fn r56g_drive_requests_uses_the_previous_drain_deadline() {
    let mut bed = PumpBed::new();
    let due = bed.scheduler.due_vehicles(bed.t0);
    assert_eq!(due.len(), 3);
    let (mut streams, events) = idle_stream();
    let mut projection = HashMap::new();
    let mut pending = StreamDrainResult::default();
    let store = bed.store.clone();
    let t0 = Instant::now();
    let mut budget = DrainBudget::new(t0);
    budget.mark();
    tokio::time::advance(Duration::from_millis(60)).await;
    {
        let mut run = bed.run();
        // One read is held 350 ms, beginning 60 ms into the interval.
        drive_requests(
            &mut run,
            vec![slow_read(1, Duration::from_millis(350))],
            Some(StreamPump {
                store: &store,
                streams: &mut streams,
                projection_car_ids: &mut projection,
                pending: &mut pending,
                budget: &mut budget,
            }),
            |run: &mut TickRun<'_>, key, result, now| {
                let (TickKey::Read(id), Ok(TickPayload::Data(snapshot))) = (key, result) else {
                    panic!("a read result");
                };
                run.scheduler
                    .vehicle_succeeded(id, poll_phase(&snapshot), true, now);
                Ok(ReadFlow::Continue)
            },
        )
        .await
        .expect("tick");
    }
    // 100 ms after each previous drain, not after the tick began.
    assert_marks(&budget, t0, &[0, 100, 200, 300, 400]);
    // The deadline has expired and a request is ready at once: the drain is serviced
    // first, so the handler already sees what the drain applied.
    events.send(StreamEvent::Healthy).await.expect("queued");
    tokio::time::advance(Duration::from_millis(250)).await;
    let marks_before = budget.marks.len();
    let seen_connected = Arc::new(AtomicBool::new(false));
    {
        let observer = Arc::clone(&seen_connected);
        let mut run = bed.run();
        let ready: TickFuture<'_> = Box::pin(async {
            (
                TickKey::Read(core_id(2)),
                Ok(TickPayload::Data(VehicleData::for_test(2, parked_fields()))),
            )
        });
        drive_requests(
            &mut run,
            vec![ready],
            Some(StreamPump {
                store: &store,
                streams: &mut streams,
                projection_car_ids: &mut projection,
                pending: &mut pending,
                budget: &mut budget,
            }),
            move |run: &mut TickRun<'_>, key, result, now| {
                let (TickKey::Read(id), Ok(TickPayload::Data(snapshot))) = (key, result) else {
                    panic!("a read result");
                };
                observer.store(
                    run.scheduler.vehicles[&core_id(1)].stream.connected,
                    Ordering::SeqCst,
                );
                run.scheduler
                    .vehicle_succeeded(id, poll_phase(&snapshot), true, now);
                Ok(ReadFlow::Continue)
            },
        )
        .await
        .expect("tick");
    }
    assert!(budget.marks.len() > marks_before, "the expired deadline was drained");
    assert!(
        seen_connected.load(Ordering::SeqCst),
        "the drain came before the ready request's result"
    );
}

#[tokio::test(start_paused = true)]
async fn r11_sleep_ends_by_the_remaining_drain_budget() {
    let t0 = Instant::now();
    let mut budget = DrainBudget::new(t0);
    budget.mark();
    tokio::time::advance(Duration::from_millis(60)).await;
    let remaining = budget.remaining(Instant::now());
    assert_eq!(remaining, Duration::from_millis(40));
    let hundred = Duration::from_millis(100);
    // Requested 100 ms with 60 ms elapsed: 40 ms.
    assert_eq!(drain_bounded_sleep(hundred, remaining, true), Duration::from_millis(40));
    // An expired deadline: nothing is slept.
    tokio::time::advance(Duration::from_millis(50)).await;
    let expired = budget.remaining(Instant::now());
    assert_eq!(expired, Duration::ZERO);
    assert_eq!(drain_bounded_sleep(hundred, expired, true), Duration::ZERO);
    // No stream: the planned wait is unchanged, whatever the budget says.
    assert_eq!(drain_bounded_sleep(hundred, expired, false), hundred);
    // A wait shorter than the budget is retained.
    assert_eq!(
        drain_bounded_sleep(Duration::from_millis(30), Duration::from_millis(40), true),
        Duration::from_millis(30)
    );
    // A backlog makes the next drain due at once.
    budget.mark();
    budget.note_backlog(true);
    assert_eq!(budget.remaining(Instant::now()), Duration::ZERO);
}

#[tokio::test(start_paused = true)]
async fn r11_the_iteration_sleep_ends_at_the_drain_deadline_and_the_next_drain_takes_the_event() {
    // The production sleep of an iteration, on a store-backed bed: the last drain was
    // at t0, a `Healthy` event is queued after it, the tail of the iteration takes 60
    // ms and the nominal sleep is the 100 ms drain cap. The sleep is incomplete at
    // +99 ms and complete at +100 ms (a timer is rounded up to its millisecond), the
    // event is untouched until then, and the drain that follows takes it. The sleep that
    // ignored the deadline would end at +160 ms.
    let seam = Arc::new(SupervisedCollectorTestSeam::default());
    SUPERVISED_COLLECTOR_TEST_SEAM
        .scope(Arc::clone(&seam), async {
            let mut bed = PumpBed::new();
            let (mut streams, events) = idle_stream();
            let mut projection = HashMap::new();
            let mut pending = StreamDrainResult::default();
            let store = bed.store.clone();
            let t0 = Instant::now();
            let mut budget = DrainBudget::new(t0);
            budget.mark();
            events.send(StreamEvent::Healthy).await.expect("a queued event");
            tokio::time::advance(Duration::from_millis(60)).await;
            let healthy_taken = |seam: &SupervisedCollectorTestSeam| {
                seam.loop_log()
                    .iter()
                    .filter(|event| matches!(event, LoopEvent::HealthyProcessed(_)))
                    .count()
            };
            let mut sleeping = Box::pin(end_iteration_sleep(
                StreamPump {
                    store: &store,
                    streams: &mut streams,
                    projection_car_ids: &mut projection,
                    pending: &mut pending,
                    budget: &mut budget,
                },
                &mut bed.scheduler,
                K_STREAM_DRAIN_CAP,
                t0,
                false,
            ));
            assert!(poll_once(&mut sleeping).await.is_none(), "the sleep has begun");
            tokio::time::advance(Duration::from_millis(39)).await;
            assert!(poll_once(&mut sleeping).await.is_none(), "+99 ms: not complete");
            assert_eq!(healthy_taken(&seam), 0, "+99 ms: the event is not taken");
            tokio::time::advance(Duration::from_millis(2)).await;
            poll_once(&mut sleeping)
                .await
                .expect("+101 ms: the sleep is complete")
                .expect("no store fault");
            drop(sleeping);
            assert_eq!(healthy_taken(&seam), 0, "the sleep itself takes nothing");
            // The loop's next iteration drains first.
            drain_streams_now(
                &mut budget,
                &mut pending,
                &store,
                &mut bed.scheduler,
                &mut streams,
                &mut projection,
            )
            .await
            .expect("the drain");
            assert_eq!(healthy_taken(&seam), 1, "the next drain takes the queued event");
            assert_instant_near(
                *budget.marks.last().expect("a drain"),
                t0 + Duration::from_millis(100),
                "the drain after the sleep",
            );

            // The same production sleep in the other cases of the helper: an expired
            // deadline with an event queued sleeps nothing, a shorter planned wait is
            // kept, and with no stream the planned wait is unchanged.
            let began = Instant::now();
            budget.mark();
            tokio::time::advance(Duration::from_millis(150)).await;
            events.send(StreamEvent::Healthy).await.expect("another queued event");
            let mut expired = Box::pin(end_iteration_sleep(
                StreamPump {
                    store: &store,
                    streams: &mut streams,
                    projection_car_ids: &mut projection,
                    pending: &mut pending,
                    budget: &mut budget,
                },
                &mut bed.scheduler,
                K_STREAM_DRAIN_CAP,
                began,
                false,
            ));
            assert!(poll_once(&mut expired).await.expect("no sleep is owed").is_ok());
            drop(expired);
            budget.mark();
            let mut shorter = Box::pin(end_iteration_sleep(
                StreamPump {
                    store: &store,
                    streams: &mut streams,
                    projection_car_ids: &mut projection,
                    pending: &mut pending,
                    budget: &mut budget,
                },
                &mut bed.scheduler,
                Duration::from_millis(30),
                Instant::now(),
                false,
            ));
            assert!(poll_once(&mut shorter).await.is_none());
            tokio::time::advance(Duration::from_millis(29)).await;
            assert!(poll_once(&mut shorter).await.is_none(), "30 ms is kept, not 100");
            tokio::time::advance(Duration::from_millis(2)).await;
            assert!(poll_once(&mut shorter).await.expect("done").is_ok());
            drop(shorter);
            let mut no_streams: Vec<VehicleStreamRuntime> = Vec::new();
            let mut unarmed = Box::pin(end_iteration_sleep(
                StreamPump {
                    store: &store,
                    streams: &mut no_streams,
                    projection_car_ids: &mut projection,
                    pending: &mut pending,
                    budget: &mut budget,
                },
                &mut bed.scheduler,
                K_STREAM_DRAIN_CAP,
                Instant::now(),
                false,
            ));
            assert!(poll_once(&mut unarmed).await.is_none());
            tokio::time::advance(Duration::from_millis(99)).await;
            assert!(
                poll_once(&mut unarmed).await.is_none(),
                "without a stream the planned wait is the whole 100 ms"
            );
            tokio::time::advance(Duration::from_millis(2)).await;
            assert!(poll_once(&mut unarmed).await.expect("done").is_ok());
        })
        .await;
}

#[tokio::test(start_paused = true)]
async fn r11_the_shared_drain_deadline_preserves_the_empty_iteration_floor() {
    let mut bed = PumpBed::new();
    let (mut streams, events) = idle_stream();
    // An event waits for the loop, so the drain deadline ends the sleep.
    events.send(StreamEvent::Healthy).await.expect("a queued event");
    let mut projection = HashMap::new();
    let mut pending = StreamDrainResult::default();
    let store = bed.store.clone();
    // An empty iteration: it began at `t0`, drained at once, and its tail took 30 ms.
    // The sleep ends by the drain deadline, which is also the floor: 100 ms in all.
    let t0 = Instant::now();
    let mut budget = DrainBudget::new(t0);
    budget.mark();
    tokio::time::advance(Duration::from_millis(30)).await;
    end_iteration_sleep(
        StreamPump {
            store: &store,
            streams: &mut streams,
            projection_car_ids: &mut projection,
            pending: &mut pending,
            budget: &mut budget,
        },
        &mut bed.scheduler,
        K_LOOP_FLOOR,
        t0,
        true,
    )
    .await
    .expect("sleep");
    assert_instant_near(Instant::now(), t0 + K_LOOP_FLOOR, "the first empty iteration");
    // The next empty iteration begins here, but a drain happened 50 ms before it began
    // (the previous iteration's tail): the drain deadline is 50 ms away, earlier than
    // the floor. The iteration still lasts the floor, drained at its deadline.
    let started = Instant::now();
    let mut earlier = DrainBudget::new(started - Duration::from_millis(50));
    earlier.mark_at_for_test(started - Duration::from_millis(50));
    end_iteration_sleep(
        StreamPump {
            store: &store,
            streams: &mut streams,
            projection_car_ids: &mut projection,
            pending: &mut pending,
            budget: &mut earlier,
        },
        &mut bed.scheduler,
        K_LOOP_FLOOR,
        started,
        true,
    )
    .await
    .expect("sleep");
    assert_instant_near(
        Instant::now(),
        started + K_LOOP_FLOOR,
        "the next empty iteration is a floor after the previous start",
    );
    assert_eq!(earlier.marks.len(), 2, "drained at its deadline on the way: {:?}", earlier.marks);
    // An iteration that did work has no floor: only the drain deadline ends its sleep.
    let started = Instant::now();
    let mut worked = DrainBudget::new(started);
    worked.mark();
    end_iteration_sleep(
        StreamPump {
            store: &store,
            streams: &mut streams,
            projection_car_ids: &mut projection,
            pending: &mut pending,
            budget: &mut worked,
        },
        &mut bed.scheduler,
        Duration::from_millis(40),
        started,
        false,
    )
    .await
    .expect("sleep");
    assert_instant_near(Instant::now(), started + Duration::from_millis(40), "a worked iteration");
}

// ---- P2 (B2 fix round): what a run's last records do to its lease ------------------------------------

/// After a run that did not record its stop: the lease is retained with the heartbeat
/// `H` of its last renewal and an expiry that follows from it, and a later start that
/// is past the expiry and the minimum records exactly one downtime gap `[H, S]`.
fn assert_an_unrecorded_stop_recovers_with_one_downtime_gap(store: &HubStore, mode: &str) {
    let lease = store
        .supervised_collector_lease_status()
        .expect("lease")
        .expect("the lease is retained to expire");
    let (heartbeat, expiry) = (lease.heartbeat_at_ms, lease.lease_until_ms);
    let hub_down = |store: &HubStore| -> Vec<(i64, Option<i64>)> {
        store
            .collection_gaps(50)
            .expect("gaps")
            .into_iter()
            .filter(|gap| gap.kind == "hub_down")
            .map(|gap| (gap.started_at_ms, gap.ended_at_ms))
            .collect()
    };
    assert!(hub_down(store).is_empty(), "the invalidated run wrote no replacement gap");
    // Until the expiry the singleton is still held: a second collector is refused.
    assert!(matches!(
        store.acquire_supervised_collector_lease(expiry - 1),
        Err(StoreError::SupervisedCollectorLeaseHeld)
    ));
    // A start past the expiry and the minimum takes the lease and reads the retained
    // heartbeat before it replaces it (R8).
    let start_ms = expiry + K_GAP_MIN_MS + 1_000;
    store
        .acquire_supervised_collector_lease(start_ms)
        .expect("the expired lease is replaced");
    let started = store
        .begin_collector_run(&crate::db::CollectorRunStartRequest {
            mode,
            config_fingerprint: &"0".repeat(64),
            start_ms,
            previous_heartbeat_ms: Some(heartbeat),
            gap_min_ms: K_GAP_MIN_MS,
            gap_alert_ms: 600_000,
        })
        .expect("start");
    assert!(started.hub_down_inserted && !started.stopped_gap_closed);
    assert_eq!(hub_down(store), vec![(heartbeat, Some(start_ms))], "one [H, S] gap");
}

/// A Fleet loop over an asleep car whose lease is renewed every [`SHORT_HEARTBEAT`].
async fn start_short_heartbeat_fleet_bed() -> FleetLoopBed {
    FleetLoopBed::start_with_seam("asleep", false, false, Duration::from_secs(2), |seam| {
        seam.select_short_heartbeat();
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn b2_an_unrecorded_stop_preserves_the_actual_lease_heartbeat() {
    // A failed stop: the transaction that records it is made to abort, as a store
    // fault would. The run still ends and joins its renewal, and the lease is kept.
    let mut bed = start_short_heartbeat_fleet_bed().await;
    let lists_seen = Arc::clone(&bed.fake.lists);
    bed.wait_for("the first lists", || lists_seen.load(Ordering::SeqCst) >= 2).await;
    bed.store
        .open()
        .expect("catalogue")
        .execute_batch(
            "CREATE TRIGGER refuse_the_stop BEFORE INSERT ON collection_gaps
               WHEN NEW.kind = 'hub_stopped'
             BEGIN SELECT RAISE(ABORT, 'the stop is refused'); END;",
        )
        .expect("trigger");
    let account = |store: &HubStore| -> Option<(String, i64)> {
        store
            .open()
            .expect("catalogue")
            .query_row(
                "SELECT state, updated_at_ms FROM collector_account_state",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .ok()
    };
    let instance = bed
        .store
        .supervised_collector_lease_status()
        .expect("lease")
        .expect("active lease")
        .instance_id;
    let account_before = account(&bed.store);
    bed.shutdown.take().expect("shutdown").send(()).expect("shutdown");
    let mut task = bed.task.take().expect("task");
    join_supervised_restart_task("the run with a refused stop", &mut task)
        .await
        .expect("the run ends in order though its stop was refused");
    let retained = bed
        .store
        .supervised_collector_lease_status()
        .expect("lease")
        .expect("the lease is retained");
    assert_eq!(retained.instance_id, instance);
    // The renewal was joined: a whole heartbeat period later nothing has renewed it.
    sleep(SHORT_HEARTBEAT + Duration::from_millis(500)).await;
    let later = bed.store.supervised_collector_lease_status().expect("lease").expect("lease");
    assert_eq!(later.heartbeat_at_ms, retained.heartbeat_at_ms, "joined heartbeat");
    // Rolled back: no stop gap and no row of the stop transaction.
    assert!(
        bed.store
            .collection_gaps(50)
            .expect("gaps")
            .iter()
            .all(|gap| gap.kind != "hub_stopped"),
        "no stop was recorded"
    );
    assert_eq!(account(&bed.store), account_before, "the stop's rows rolled back");
    // Recovery: with the fault gone, a later start beyond the expiry records one gap.
    bed.store
        .open()
        .expect("catalogue")
        .execute_batch("DROP TRIGGER refuse_the_stop;")
        .expect("drop trigger");
    assert_an_unrecorded_stop_recovers_with_one_downtime_gap(&bed.store, "fleet_polling");
    bed.server.abort();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn b2_a_skipped_stop_preserves_the_actual_lease_heartbeat() {
    // A skipped stop: the retained admission is invalidated, so the run records
    // nothing at all. The same retention and recovery follow.
    let mut bed = start_short_heartbeat_fleet_bed().await;
    let lists_seen = Arc::clone(&bed.fake.lists);
    bed.wait_for("the first lists", || lists_seen.load(Ordering::SeqCst) >= 2).await;
    // The renewal is held before its next write, so the supervisor's one-second
    // admission watch is the first to meet the denial, whatever the interval.
    let renewal = bed.seam.arm_gate("renewal-candidate");
    renewal.arrived("the next renewal candidate", 1).await;
    invalidate_the_retained_admission(bed.temporary.path());
    let mut task = bed.task.take().expect("task");
    let result = timeout(Duration::from_secs(10), &mut task)
        .await
        .expect("the run ends on the loss")
        .expect("join");
    assert!(matches!(result, Err(CollectorError::SensitiveAccessUnavailable)), "{result:?}");
    let retained = bed
        .store
        .supervised_collector_lease_status()
        .expect("lease")
        .expect("the lease is retained");
    renewal.open();
    sleep(SHORT_HEARTBEAT + Duration::from_millis(500)).await;
    let later = bed.store.collection_gaps(50).expect("gaps");
    assert!(later.iter().all(|gap| gap.kind != "hub_stopped"), "{later:?}");
    assert_eq!(
        bed.store
            .supervised_collector_lease_status()
            .expect("lease")
            .expect("lease")
            .heartbeat_at_ms,
        retained.heartbeat_at_ms,
        "no renewal after the denial"
    );
    assert_an_unrecorded_stop_recovers_with_one_downtime_gap(&bed.store, "fleet_polling");
    bed.server.abort();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn b2_a_recorded_ordinary_stop_releases_its_lease() {
    let mut bed = FleetLoopBed::start("asleep", false, false).await;
    let lists_seen = Arc::clone(&bed.fake.lists);
    bed.wait_for("the first lists", || lists_seen.load(Ordering::SeqCst) >= 2).await;
    bed.shutdown.take().expect("shutdown").send(()).expect("shutdown");
    let mut task = bed.task.take().expect("task");
    join_supervised_restart_task("the ordinary stop", &mut task)
        .await
        .expect("an ordinary result");
    assert!(
        bed.store
            .supervised_collector_lease_status()
            .expect("lease")
            .is_none(),
        "a recorded stop releases the lease"
    );
    let stops: Vec<_> = bed
        .store
        .collection_gaps(50)
        .expect("gaps")
        .into_iter()
        .filter(|gap| gap.kind == "hub_stopped")
        .collect();
    assert_eq!(stops.len(), 1, "one stop: {stops:?}");
    assert!(stops[0].ended_at_ms.is_none(), "it stays open until the next start");
    // The next start closes it and records no downtime besides: the released lease
    // leaves no heartbeat to measure a silence from.
    let started = bed
        .store
        .begin_collector_run(&crate::db::CollectorRunStartRequest {
            mode: "fleet_polling",
            config_fingerprint: &"0".repeat(64),
            start_ms: current_epoch_millis().expect("clock") + 1_000,
            previous_heartbeat_ms: None,
            gap_min_ms: K_GAP_MIN_MS,
            gap_alert_ms: 600_000,
        })
        .expect("start");
    assert!(started.stopped_gap_closed && !started.hub_down_inserted);
    let gaps = bed.store.collection_gaps(50).expect("gaps");
    assert!(gaps.iter().all(|gap| gap.kind != "hub_down"), "{gaps:?}");
    assert!(
        gaps.iter()
            .filter(|gap| gap.kind == "hub_stopped")
            .all(|gap| gap.ended_at_ms.is_some()),
        "{gaps:?}"
    );
    bed.server.abort();
}

// ---- P2 (B2 fix round): a returned publication-gate error (C3-S9) ------------------------------------

#[tokio::test]
async fn c3_s9_publication_gate_error_rolls_back_tick_and_backs_off() {
    // The tick's publication gate fails to open (`.publication.lock` is a directory, so
    // the acquisition returns an error at once): the tick is `Failed` through
    // `commit_failed`, nothing durable is written, the pending transitions are dropped
    // so the work stays due, and the account waits for the store. This proves the
    // returned-error branch only; it sets no deadline for ordinary gate contention.
    let seam = Arc::new(SupervisedCollectorTestSeam::default());
    SUPERVISED_COLLECTOR_TEST_SEAM
        .scope(seam.clone(), async {
            let mut bed = TickBed::owner();
            bed.list(vec![core_vehicle(1, "online")]).await;
            let id = core_id(1);
            let now = bed.now();
            bed.scheduler.begin_tick();
            let baseline_phase = bed.scheduler.vehicles[&id].phase;
            let baseline_due = bed.scheduler.vehicles[&id].next_read_due;
            assert_eq!(bed.scheduler.due_vehicles(now), vec![id]);
            // The read and a discovery arrive: transitions pending in memory.
            let pending_batch = |bed: &TickBed| {
                let mut vehicle = bed.scheduler.vehicles[&id].vehicle.clone();
                vehicle.state = "waking".to_owned();
                TickBatch {
                    discoveries: vec![DiscoveryItem {
                        vehicle,
                        received_at_ms: bed.wall(),
                    }],
                    snapshots: vec![bed.fresh_read_item(bed.wall())],
                    first_result_at: Some(bed.now()),
                    ..TickBatch::default()
                }
            };
            bed.scheduler
                .vehicle_succeeded(id, PollPhase::Driving, false, now);
            assert_ne!(bed.scheduler.vehicles[&id].phase, baseline_phase, "a pending transition");
            let batch = pending_batch(&bed);
            let gate = bed._dir.path().join(".publication.lock");
            let _ = std::fs::remove_file(&gate);
            std::fs::create_dir(&gate).expect("a directory where the gate file belongs");
            let attempts = seam.tick_commit_attempts.load(Ordering::SeqCst);
            let commits = seam.tick_commits();
            let rows_before = collector_rows_stamp(&bed.store);
            let outcome = bed.commit(batch).await;
            assert!(matches!(outcome, TickOutcome::Failed), "{outcome:?}");
            assert_eq!(
                seam.tick_commit_attempts.load(Ordering::SeqCst),
                attempts,
                "the failure was the gate's returned error: no transaction started"
            );
            assert_eq!(seam.tick_commits(), commits);
            assert_eq!(
                collector_rows_stamp(&bed.store),
                rows_before,
                "no durable tick write"
            );
            // The pending transitions are dropped, so the work stays due.
            assert_eq!(bed.scheduler.vehicles[&id].phase, baseline_phase);
            assert_eq!(bed.scheduler.vehicles[&id].next_read_due, baseline_due);
            // The account backs off for the store: nothing is sent until then.
            assert_eq!(bed.scheduler.account.store_failures, 1);
            let (until, reason) = bed.scheduler.account.wait.expect("a store wait");
            assert_eq!(reason, WaitReason::Store);
            assert!(bed.scheduler.due_vehicles(bed.now()).is_empty(), "held by the wait");
            // After the backoff the same read is due again.
            bed.advance(until.saturating_duration_since(bed.now()) + Duration::from_millis(1));
            let due_again = bed.scheduler.due_vehicles(bed.now());
            assert_eq!(due_again, vec![id], "the work stayed due");
            bed.scheduler.release_in_flight();
            // The gate is repaired: one bounded retry commits once.
            std::fs::remove_dir(&gate).expect("repair the gate");
            bed.scheduler.begin_tick();
            let _ = bed.scheduler.due_vehicles(bed.now());
            bed.scheduler
                .vehicle_succeeded(id, PollPhase::Driving, false, bed.now());
            let retry = pending_batch(&bed);
            let outcome = bed.commit(retry).await;
            assert!(
                matches!(outcome, TickOutcome::Committed { wrote: true, .. }),
                "{outcome:?}"
            );
            assert_eq!(seam.tick_commits(), commits + 1, "committed once");
            assert_eq!(bed.scheduler.account.store_failures, 0, "the store recovered");
        })
        .await;
}

// ---- COLLECT-GATE: a tick's durable commit never waits for the publication gate ----------------------
//
// INTAKE-LAG F1. Another holder (a hand-back publication) keeps the publication gate for
// a long time; the tick commits what it read without the gate, and only the
// compatibility publication that follows needs it: with the gate busy that publication
// is queued and runs once on a later tick that finds the gate free.

/// The longest a tick of these tests may take: the commit itself, never a gate wait.
const COLLECT_GATE_TICK_BOUND: Duration = Duration::from_secs(10);

impl TickBed {
    /// The batch of one tick's successful parked read of car 1, which is scheduled and
    /// registered.
    fn collect_gate_snapshot_batch(&mut self) -> TickBatch {
        self.advance(Duration::from_secs(30));
        let vehicle = core_vehicle(1, "online");
        let now = self.now();
        self.scheduler.begin_tick();
        self.scheduler.accept_discovery(vec![vehicle.clone()], now);
        self.register(&vehicle);
        let item = self.read_item(1, parked_fields());
        let mut batch = TickBatch::default();
        batch.snapshots.push(item);
        batch.note_result(now);
        batch
    }

    /// One tick of a successful parked read of car 1.
    async fn collect_gate_snapshot_tick(&mut self) -> TickOutcome {
        let batch = self.collect_gate_snapshot_batch();
        timeout(COLLECT_GATE_TICK_BOUND, self.commit(batch))
            .await
            .expect("the tick commits without waiting for the publication gate")
    }

    /// Car 1 listed, read once with the gate free, and so published with its v2 base:
    /// only its first publication waits for the gate (round 2). Returns its Hub id.
    async fn collect_gate_published_car(&mut self) -> Uuid {
        self.list(vec![core_vehicle(1, "online")]).await;
        let outcome = self.collect_gate_snapshot_tick().await;
        assert_eq!(Self::collect_gate_snapshots_published(&outcome), 1);
        let vehicle_id = self.register(&core_vehicle(1, "online"));
        assert!(self.store.vehicle_has_v2_base(vehicle_id).expect("v2 base"));
        vehicle_id
    }

    /// A stored change of car 1 that its next v2 publication carries.
    fn collect_gate_pending_change(&self, vehicle_id: Uuid, enabled: bool) {
        let binding = self.store.v2_projection_binding(vehicle_id).expect("binding");
        self.store
            .upsert_car_settings(
                vehicle_id,
                binding.selected_car_id,
                &crate::hub_pack::ProjectionCarSettings {
                    enabled,
                    ..crate::hub_pack::ProjectionCarSettings::default()
                },
            )
            .expect("a pending mutation");
    }

    /// One tick that read nothing: the loop's next iteration.
    async fn collect_gate_empty_tick(&mut self) -> TickOutcome {
        self.advance(Duration::from_secs(30));
        self.scheduler.begin_tick();
        timeout(COLLECT_GATE_TICK_BOUND, self.commit(TickBatch::default()))
            .await
            .expect("the next tick runs while the gate is held")
    }

    /// A restart of the process: the scheduler and the identity cache start empty over
    /// the same store.
    fn collect_gate_restart(&mut self) {
        let t0 = self.now();
        let mut scheduler = VehicleScheduler::new_with(
            core_cadence(),
            crate::config::CollectorMode::Legacy,
            core_cadence().fleet_policy(),
            t0,
            self.clock.clone(),
            FixedJitter::constant(0.0),
        );
        scheduler.config_fingerprint = DS_FP_A.to_owned();
        self.scheduler = scheduler;
        self.identities = IdentityCache::default();
    }

    fn collect_gate_packs(&self) -> i64 {
        self.query("SELECT COUNT(*) FROM sync_packs")
    }

    fn collect_gate_snapshots_published(outcome: &TickOutcome) -> usize {
        match outcome {
            TickOutcome::Committed {
                report: Some(report),
                ..
            } => report.snapshots_published,
            other => panic!("a committed snapshot tick: {other:?}"),
        }
    }
}

#[tokio::test]
async fn collect_gate_a_held_gate_does_not_hold_the_tick_commit() {
    let mut bed = TickBed::owner();
    bed.collect_gate_published_car().await;
    let packs = bed.collect_gate_packs();
    let holder = bed.store.try_acquire_publication_gate().expect("another holder");
    let observations_before: i64 = bed.query("SELECT COALESCE(MAX(last_observation_id), 0) FROM vehicle_lifecycle_state");
    let outcome = bed.collect_gate_snapshot_tick().await;
    assert!(matches!(outcome, TickOutcome::Committed { wrote: true, .. }), "{outcome:?}");
    assert_eq!(TickBed::collect_gate_snapshots_published(&outcome), 0, "the publication waits");
    let observations_after: i64 =
        bed.query("SELECT COALESCE(MAX(last_observation_id), 0) FROM vehicle_lifecycle_state");
    assert!(observations_after > observations_before, "the snapshot is durable");
    assert_eq!(bed.collect_gate_packs(), packs, "nothing was published under another holder");
    assert_eq!(bed.identities.deferred_publication.len(), 1, "the publication is queued");
    // The loop reaches its next tick, and the one after, with the gate still held.
    bed.collect_gate_empty_tick().await;
    let outcome = bed.collect_gate_snapshot_tick().await;
    assert!(matches!(outcome, TickOutcome::Committed { wrote: true, .. }), "{outcome:?}");
    assert_eq!(bed.collect_gate_packs(), packs);
    assert_eq!(bed.identities.deferred_publication.len(), 1, "one entry per car");
    drop(holder);
}

#[tokio::test]
async fn collect_gate_the_deferred_publication_runs_once_after_the_gate_is_released() {
    let mut bed = TickBed::owner();
    let vehicle_id = bed.collect_gate_published_car().await;
    let packs = bed.collect_gate_packs();
    let holder = bed.store.try_acquire_publication_gate().expect("another holder");
    bed.collect_gate_pending_change(vehicle_id, false);
    bed.collect_gate_snapshot_tick().await;
    bed.collect_gate_pending_change(vehicle_id, true);
    bed.collect_gate_snapshot_tick().await;
    assert_eq!(bed.collect_gate_packs(), packs);
    assert!(bed.store.has_unpublished_sync_mutations(vehicle_id).expect("pending"));
    drop(holder);
    // The next tick, which read nothing, finds the gate free and publishes the queue.
    bed.collect_gate_empty_tick().await;
    let published = bed.collect_gate_packs();
    assert!(published > packs, "published");
    assert!(bed.identities.deferred_publication.is_empty(), "the queue is empty");
    assert!(
        !bed.store.has_unpublished_sync_mutations(vehicle_id).expect("pending"),
        "the car's changes are published"
    );
    // Nothing runs twice.
    bed.collect_gate_empty_tick().await;
    assert_eq!(bed.collect_gate_packs(), published, "the publication did not run again");
}

#[tokio::test]
async fn collect_gate_a_tick_with_the_gate_free_publishes_at_once() {
    let mut bed = TickBed::owner();
    bed.list(vec![core_vehicle(1, "online")]).await;
    let outcome = bed.collect_gate_snapshot_tick().await;
    assert!(matches!(outcome, TickOutcome::Committed { wrote: true, .. }), "{outcome:?}");
    assert_eq!(TickBed::collect_gate_snapshots_published(&outcome), 1);
    assert_eq!(bed.collect_gate_packs(), 1);
    assert!(bed.identities.deferred_publication.is_empty());
    // The gate is released when the tick returns.
    drop(bed.store.try_acquire_publication_gate().expect("the tick released the gate"));
}

#[tokio::test]
async fn collect_gate_a_queued_publication_survives_a_restart() {
    let mut bed = TickBed::owner();
    // The base is published while the gate is free.
    let vehicle_id = bed.collect_gate_published_car().await;
    let holder = bed.store.try_acquire_publication_gate().expect("another holder");
    bed.collect_gate_pending_change(vehicle_id, false);
    bed.collect_gate_snapshot_tick().await;
    assert!(bed.store.has_unpublished_sync_mutations(vehicle_id).expect("pending"));
    let packs = bed.collect_gate_packs();
    // The process restarts between the commit and the publication.
    bed.collect_gate_restart();
    drop(holder);
    // The restarted run's first tick lists the car and publishes what was queued.
    bed.list(vec![core_vehicle(1, "online")]).await;
    assert!(
        !bed.store.has_unpublished_sync_mutations(vehicle_id).expect("pending"),
        "the queued publication ran after the restart"
    );
    let published = bed.collect_gate_packs();
    assert!(published > packs, "the queued delta was published");
    bed.collect_gate_empty_tick().await;
    assert_eq!(bed.collect_gate_packs(), published, "it did not run twice");
}

// ---- COLLECT-GATE round 2 ----------------------------------------------------------------------------

#[tokio::test]
async fn collect_gate_a_first_snapshot_without_a_v2_base_waits_for_the_gate() {
    // A car with no v2 base has its first publication held only by the tick's
    // in-memory queue if it is put off, and a restart while the car is no longer
    // listed would strand it. That one publication waits for the gate, as before.
    let mut bed = TickBed::owner();
    bed.list(vec![core_vehicle(1, "online")]).await;
    let vehicle_id = bed.register(&core_vehicle(1, "online"));
    assert!(!bed.store.vehicle_has_v2_base(vehicle_id).expect("v2 base"));
    let store = bed.store.clone();
    let observed = |store: &HubStore| -> i64 {
        store
            .open()
            .expect("connection")
            .query_row(
                "SELECT COALESCE(MAX(last_observation_id), 0) FROM vehicle_lifecycle_state",
                [],
                |row| row.get(0),
            )
            .expect("query")
    };
    let observations_before = observed(&store);
    let holder = store.try_acquire_publication_gate().expect("another holder");
    let batch = bed.collect_gate_snapshot_batch();
    // Boxed, so the tick's borrow of the bed ends when it is awaited below.
    let mut tick = Box::pin(bed.commit(batch));
    assert!(
        timeout(Duration::from_millis(500), tick.as_mut()).await.is_err(),
        "the first snapshot of a car with no v2 base waits for the gate"
    );
    assert_eq!(observed(&store), observations_before, "nothing committed while it waits");
    let packs: i64 = store
        .open()
        .expect("connection")
        .query_row("SELECT COUNT(*) FROM sync_packs", [], |row| row.get(0))
        .expect("packs");
    assert_eq!(packs, 0, "nothing was published");
    drop(holder);
    let outcome = timeout(COLLECT_GATE_TICK_BOUND, tick)
        .await
        .expect("the tick commits once the gate is free");
    assert!(matches!(outcome, TickOutcome::Committed { wrote: true, .. }), "{outcome:?}");
    assert_eq!(TickBed::collect_gate_snapshots_published(&outcome), 1, "published at once");
    assert!(bed.identities.deferred_publication.is_empty(), "nothing was queued");
    assert!(observed(&store) > observations_before, "the snapshot is durable");
    assert!(store.vehicle_has_v2_base(vehicle_id).expect("v2 base"), "the first publication ran");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn collect_gate_a_held_gate_puts_off_the_export_replay_and_the_owner_loop_polls_on() {
    // The real Owner loop with an asleep car and no stream: export replay is due every
    // iteration. A hand-back takes the gate and keeps it while the outbox has work; the
    // replay used to wait for the gate at the tail of the iteration, so the car was
    // not polled again until the hand-back ended. It is now put off, the loop keeps
    // polling, and the work is replayed once the gate is free.
    let mut bed = LoopBed::start(LoopListMode::AsleepCar, |_| {}).await;
    let lists = Arc::clone(&bed.wire.calls);
    let store = bed.store.clone();
    bed.wait_for("the first poll", || lists.load(Ordering::SeqCst) >= 1)
        .await;
    // The fake counts the request when it receives it, before the loop necessarily
    // commits the imported car's settings. Wait for that durable row before the
    // hand-back changes settings below.
    let (fixture_vehicle, _, _) = store
        .configured_tesla_vehicles()
        .expect("configured fixture vehicle")
        .into_iter()
        .next()
        .expect("one imported fixture vehicle");
    let fixture_vehicle = fixture_vehicle.to_string();
    bed.wait_for("the fixture car settings were committed", || {
        store
            .open()
            .expect("fixture settings connection")
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM car_settings WHERE vehicle_id = ?1)",
                [fixture_vehicle.as_str()],
                |row| row.get::<_, bool>(0),
            )
            .expect("fixture settings")
    })
    .await;
    let holder = store
        .acquire_publication_gate()
        .await
        .expect("the hand-back's gate");
    commit_a_newer_export_revision(&store, true);
    let (revision, _) = export_outbox_row(&store).expect("the outbox has work");
    let polled = lists.load(Ordering::SeqCst);
    // A loop that waited for the gate would send one more poll at most: the one its
    // present iteration has still to make.
    bed.wait_for("two more polls while the gate is held", || {
        lists.load(Ordering::SeqCst) >= polled + 2
    })
    .await;
    let (waiting, claimed_until) = export_outbox_row(&store).expect("the work waits");
    assert_eq!(waiting, revision, "the work is the same");
    assert_eq!(claimed_until, 0, "nothing claimed it under another holder");
    drop(holder);
    bed.wait_for("the put-off replay ran once the gate was free", || {
        export_outbox_row(&store).is_none()
    })
    .await;
    bed.stop().await;
}

// A large SQLite statement can need scratch space even when the catalogue
// itself is healthy. Refuse just the publication claim after intake, in both
// paths used by the recorder. Every committed row must remain retriable.
fn refuse_publication_claim(store: &HubStore, id: Uuid) {
    store
        .open()
        .unwrap()
        .execute_batch(&format!(
            "CREATE TRIGGER deny_claim BEFORE UPDATE OF claimed_until_ms ON sync_mutations
         WHEN NEW.vehicle_id = '{id}' AND NEW.claimed_until_ms > 0
         BEGIN SELECT RAISE(ABORT, 'publication storage unavailable'); END;"
        ))
        .unwrap();
}

#[tokio::test]
async fn collect_gate_failed_publication_keeps_recording_and_retries() {
    let mut bed = TickBed::owner();
    let car = bed.collect_gate_published_car().await;
    let packs = bed.collect_gate_packs();
    bed.collect_gate_pending_change(car, false);
    refuse_publication_claim(&bed.store, car);
    let latest = |bed: &TickBed| -> i64 {
        bed.query("SELECT MAX(last_observation_id) FROM vehicle_lifecycle_state")
    };
    for _ in 0..2 {
        let before = latest(&bed);
        let outcome = bed.collect_gate_snapshot_tick().await;
        assert_eq!(TickBed::collect_gate_snapshots_published(&outcome), 0);
        assert!(latest(&bed) > before, "intake continued");
        assert!(bed.store.has_unpublished_sync_mutations(car).unwrap());
        assert_eq!(bed.identities.deferred_publication.len(), 1);
        assert_eq!(bed.collect_gate_packs(), packs);
        assert_eq!(bed.scheduler.account.store_failures, 0);
    }
    bed.store
        .open()
        .unwrap()
        .execute_batch("DROP TRIGGER deny_claim")
        .unwrap();
    bed.collect_gate_empty_tick().await;
    assert!(!bed.store.has_unpublished_sync_mutations(car).unwrap());
    assert!(bed.identities.deferred_publication.is_empty());
    assert_eq!(bed.collect_gate_packs(), packs + 1);
}

#[tokio::test]
async fn collect_gate_failed_outbox_claim_defers_without_stopping_intake() {
    let mut bed = TickBed::owner();
    let car = bed.collect_gate_published_car().await;
    bed.collect_gate_pending_change(car, false);
    drain_mark_outbox(&bed.store, car);
    refuse_publication_claim(&bed.store, car);
    let now = bed.wall();
    let result = replay_export_outbox_guarded(&bed.store, &bed.cursor_key, &[], now, false, None)
        .await
        .expect("publication failure left the run alive");
    assert_eq!(result, Some(0));
    assert!(bed.store.has_unpublished_sync_mutations(car).unwrap());
    let rows = drain_outbox(&bed.store);
    assert_eq!(rows.len(), 1);
    assert!(rows[0].3 > now, "retry is backed off");
    assert_eq!(rows[0].4, 0, "lease released");
    assert_eq!(rows[0].5.as_deref(), Some("publication_failed"));
    bed.store
        .open()
        .unwrap()
        .execute_batch("DROP TRIGGER deny_claim")
        .unwrap();
    let retried =
        replay_export_outbox_guarded(&bed.store, &bed.cursor_key, &[], rows[0].3, false, None)
            .await
            .unwrap();
    assert_eq!(retried, Some(1));
    assert!(!bed.store.has_unpublished_sync_mutations(car).unwrap());
    assert!(drain_outbox(&bed.store).is_empty());
}

#[tokio::test]
async fn collect_gate_failed_vehicle_leaves_the_other_vehicle_publishable() {
    let mut bed = TickBed::owner();
    let cars = [core_vehicle(1, "online"), core_vehicle(2, "online")];
    bed.list(cars.to_vec()).await;
    let (count, _) = bed.read_due().await;
    assert_eq!(count, 2);
    let [first, second] = cars.each_ref().map(|car| bed.register(car));
    for id in [first, second] {
        bed.collect_gate_pending_change(id, false);
    }
    refuse_publication_claim(&bed.store, first);
    bed.advance(Duration::from_secs(30));
    bed.scheduler.begin_tick();
    let mut batch = TickBatch::default();
    for id in 1..=2 {
        batch.snapshots.push(bed.read_item(id, parked_fields()));
    }
    batch.note_result(bed.now());
    bed.commit(batch).await;
    assert!(bed.store.has_unpublished_sync_mutations(first).unwrap());
    assert!(!bed.store.has_unpublished_sync_mutations(second).unwrap());
    assert_eq!(bed.identities.deferred_publication.len(), 1);
    assert_eq!(bed.identities.deferred_publication[0].hub_id, first);
    bed.store
        .open()
        .unwrap()
        .execute_batch("DROP TRIGGER deny_claim")
        .unwrap();
    // Recovery has no dependency on the old process's in-memory queue.
    bed.collect_gate_restart();
    bed.list(cars.to_vec()).await;
    bed.collect_gate_empty_tick().await;
    assert!(!bed.store.has_unpublished_sync_mutations(first).unwrap());
}

#[tokio::test]
async fn collect_gate_failed_pack_commit_keeps_the_supervised_outbox_retriable() {
    let mut bed = TickBed::owner();
    let car = bed.collect_gate_published_car().await;
    bed.collect_gate_pending_change(car, false);
    drain_mark_outbox(&bed.store, car);
    bed.store
        .open()
        .unwrap()
        .execute_batch(
            "CREATE TRIGGER deny_delta BEFORE INSERT ON sync_deltas
         BEGIN SELECT RAISE(ABORT, 'publication storage unavailable'); END;",
        )
        .unwrap();
    let guard = RunWriteGuard::new(AdmissionFence::default(), None);
    let result = replay_export_outbox_guarded(
        &bed.store,
        &bed.cursor_key,
        &[],
        bed.wall(),
        false,
        Some(&guard),
    )
    .await
    .expect("a pack failure must not restart the supervised recorder");
    assert_eq!(result, Some(0));
    assert!(bed.store.has_unpublished_sync_mutations(car).unwrap());
    let rows = drain_outbox(&bed.store);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].5.as_deref(), Some("publication_failed"));
}

#[tokio::test(start_paused = true)]
async fn queued_motion_is_durable_before_the_next_timer_while_waiting_or_asleep() {
    for sleeping in [true, false] {
        let mut bed = PumpBed::new();
        let (mut streams, events) = idle_stream();
        let mut cache = HashMap::new();
        let mut pending = StreamDrainResult::default();
        let t0 = Instant::now();
        let mut budget = DrainBudget::new(t0);
        let signal = Arc::clone(&budget.telemetry_queued);
        let mut pump = StreamPump {
            store: &bed.store,
            streams: &mut streams,
            projection_car_ids: &mut cache,
            pending: &mut pending,
            budget: &mut budget,
        };
        let seam = Arc::new(SupervisedCollectorTestSeam::default());
        let stamp = current_epoch_millis().unwrap() - 1_000;
        let observer = async {
            tokio::time::sleep(Duration::from_millis(10)).await;
            for offset in [0, 1] {
                events
                    .try_send(StreamEvent::Telemetry {
                        update: Box::new(frame(stamp + offset, Some("D"), Some(30), Some(10))),
                        queued_at: Instant::now(),
                    })
                    .expect("frame queued");
                signal.notify_one();
            }
            tokio::time::sleep(Duration::from_millis(30)).await;
            for offset in [0, 1] {
                assert_eq!(
                    commits_of_the_frame(&seam, stamp + offset),
                    1,
                    "both frames committed before the 100 ms drain deadline, sleeping={sleeping}"
                );
            }
        };
        let wait = async {
            if sleeping {
                end_iteration_sleep(pump, &mut bed.scheduler, K_STREAM_DRAIN_CAP, t0, true)
                    .await
                    .unwrap();
            } else {
                pump.while_waiting(&mut bed.scheduler, tokio::time::sleep(K_STREAM_DRAIN_CAP))
                    .await
                    .unwrap();
            }
        };
        SUPERVISED_COLLECTOR_TEST_SEAM
            .scope(Arc::clone(&seam), async {
                tokio::join!(wait, observer);
            })
            .await;
        assert_instant_near(
            Instant::now(),
            t0 + K_STREAM_DRAIN_CAP,
            "the schedule is unchanged",
        );
        assert!(streams[0].events.is_empty());
        for offset in [0, 1] {
            assert_eq!(commits_of_the_frame(&seam, stamp + offset), 1);
        }
    }
}

// ---- A stored motion frame overtakes an undated Park ------------------------------

/// When the car's motion or stationary frame reaches the Hub, relative to the read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ParkCase {
    NoFrame,
    Overtaken,
    FreshSibling,
    NullGear,
    Held,
    FrameBeforeRead,
    StationaryFrame,
    OtherCar,
    DatedPark,
    UndatedCharging,
    UndatedComplete,
    OlderComplete,
    NewerCharging,
    LaterParkFrame,
    LateMotionAfterPark,
}

fn park_frame(car: u64, timestamp_ms: i64, gear: Option<&str>) -> StreamEvent {
    StreamEvent::Telemetry {
        update: Box::new(crate::tesla_stream::StreamUpdate {
            tag: car.to_string(),
            timestamp_ms,
            speed: Some(if gear == Some("D") { 30.0 } else { 0.0 }),
            odometer: Some(1_000.5),
            soc: Some(80.0),
            elevation: None,
            est_heading: None,
            est_lat: Some(51.001),
            est_lng: Some(-0.1),
            power: None,
            shift_state: gear.map(str::to_owned),
            range: None,
            est_range: None,
            heading: None,
        }),
        queued_at: Instant::now(),
    }
}

/// One tick with a stream pump. Its read of car 1, if any, is sent at once and
/// answered after ten seconds, and `frames` are queued one second into that time.
/// The reply is handled as the Owner loop handles it.
async fn park_tick(
    bed: &mut PumpBed,
    streams: &mut Vec<VehicleStreamRuntime>,
    sender: &mpsc::Sender<StreamEvent>,
    frames: Vec<(u64, i64, Option<&'static str>)>,
    reply: Option<Value>,
) {
    let store = bed.store.clone();
    let mut projection = HashMap::new();
    let mut pending = StreamDrainResult::default();
    let mut budget = DrainBudget::new(Instant::now());
    let sender = sender.clone();
    let request: TickFuture<'static> = Box::pin(async move {
        let sent_at = Instant::now();
        tokio::time::sleep(Duration::from_secs(1)).await;
        for (car, timestamp_ms, gear) in frames {
            sender
                .send(park_frame(car, timestamp_ms, gear))
                .await
                .expect("queue");
        }
        tokio::time::sleep(Duration::from_secs(9)).await;
        let result = match reply {
            Some(fields) => {
                let mut data = VehicleData::for_test(1, fields);
                data.sent_at = Some(sent_at);
                TickPayload::Data(data)
            }
            None => TickPayload::State("online".to_owned()),
        };
        (TickKey::Read(core_id(1)), Ok(result))
    });
    let mut run = bed.run();
    drive_requests(
        &mut run,
        vec![request],
        Some(StreamPump {
            store: &store,
            streams,
            projection_car_ids: &mut projection,
            pending: &mut pending,
            budget: &mut budget,
        }),
        |run: &mut TickRun<'_>, _key, result, now| {
            let vehicle = core_vehicle(1, "online");
            let received_at_ms = current_epoch_millis()?;
            match result? {
                TickPayload::Data(snapshot) => {
                    let reply = read_reply_phase(
                        run.commit.store,
                        run.scheduler,
                        run.commit.provider,
                        core_id(1),
                        &snapshot,
                        received_at_ms,
                        false,
                    );
                    run.scheduler.vehicle_read_succeeded(core_id(1), reply, now);
                    run.batch.admit_snapshot(
                        SnapshotItem { vehicle, snapshot, received_at_ms },
                        now,
                    );
                }
                // Only a car with a fresh answer has its held reply stored.
                _ => run
                    .batch
                    .admit_discoveries([vehicle], received_at_ms, now),
            }
            Ok(ReadFlow::Continue)
        },
    )
    .await
    .expect("tick");
}

#[tokio::test(start_paused = true)]
async fn a_stored_motion_frame_overtakes_an_undated_park_read() {
    use ParkCase::*;
    assert_stored_motion_against_a_park_read(&[NoFrame, Overtaken, FreshSibling, NullGear, Held])
        .await;
}

#[tokio::test(start_paused = true)]
async fn a_stored_motion_frame_overtakes_an_undated_park_read_by_frame_time() {
    use ParkCase::*;
    assert_stored_motion_against_a_park_read(&[
        FrameBeforeRead,
        StationaryFrame,
        OtherCar,
        DatedPark,
        LaterParkFrame,
    ])
    .await;
}

#[tokio::test(start_paused = true)]
async fn a_stored_motion_frame_overtakes_an_undated_park_read_by_charge_time() {
    use ParkCase::*;
    assert_stored_motion_against_a_park_read(&[
        UndatedCharging,
        UndatedComplete,
        OlderComplete,
        NewerCharging,
        LateMotionAfterPark,
    ])
    .await;
}

async fn assert_stored_motion_against_a_park_read(cases: &[ParkCase]) {
    use ParkCase::*;
    for &case in cases {
        let mut bed = PumpBed::new();
        let (sender, receiver) = mpsc::channel(8);
        let car = if case == OtherCar { 2 } else { 1 };
        let mut streams = vec![VehicleStreamRuntime {
            vehicle_id: core_id(car),
            power_gate: Arc::new(StreamPowerGate::default()),
            sensitive_access_failure: Arc::new(AtomicBool::new(false)),
            events: receiver,
            _shutdown: None,
            quiet: None,
            task: None,
            held_frame: None,
        }];
        let t0 = current_epoch_millis().expect("clock") - 60_000;
        let driving = json!({"drive_state": {
            "timestamp": t0, "shift_state": "D", "speed": 30,
            "latitude": 51.0, "longitude": -0.1
        }});
        park_tick(&mut bed, &mut streams, &sender, Vec::new(), Some(driving)).await;

        let gear = if case == NullGear { Value::Null } else { json!("P") };
        let mut park = json!({
            "drive_state": {
                "shift_state": gear, "speed": null, "latitude": 51.0, "longitude": -0.1
            },
            "charge_state": {
                "battery_level": 55, "usable_battery_level": 54,
                "battery_range": 200.0, "charging_state": "Disconnected"
            }
        });
        let now_ms = current_epoch_millis().expect("clock");
        if case == FreshSibling {
            park["charge_state"]["timestamp"] = json!(now_ms);
        }
        if case == DatedPark {
            park["drive_state"]["timestamp"] = json!(now_ms);
        }
        let charging = match case {
            UndatedCharging => Some(("Charging", None)),
            UndatedComplete => Some(("Complete", None)),
            OlderComplete => Some(("Complete", Some(t0 + 5_000))),
            NewerCharging => Some(("Charging", Some(now_ms))),
            _ => None,
        };
        if let Some((state, at)) = charging {
            park["charge_state"]["charging_state"] = json!(state);
            park["charge_state"]["conn_charge_cable"] = json!("IEC");
            park["charge_state"]["charger_power"] = json!(11);
            park["charge_state"]["time_to_full_charge"] = json!(1.5);
            if let Some(at) = at {
                park["charge_state"]["timestamp"] = json!(at);
            }
        }
        let motion = (car, t0 + 10_000, Some("D"));
        let parked = (car, t0 + 20_000, Some("P"));
        let frames = match case {
            NoFrame => Vec::new(),
            StationaryFrame => vec![(car, t0 + 10_000, None)],
            LaterParkFrame => vec![motion, parked],
            LateMotionAfterPark => vec![parked, motion],
            _ => vec![motion],
        };
        match case {
            Held => {
                // The reply was read, its transaction was refused, and the frame
                // was stored before the retry.
                let mut data = VehicleData::for_test(1, park);
                data.sent_at = Some(Instant::now());
                let mut batch = TickBatch::default();
                batch.admit_snapshot(
                    SnapshotItem {
                        vehicle: core_vehicle(1, "online"),
                        snapshot: data,
                        received_at_ms: now_ms,
                    },
                    Instant::now(),
                );
                bed.scheduler.hold_failed_polls(batch, PollCapacity::BUSY);
                park_tick(&mut bed, &mut streams, &sender, frames, None).await;
            }
            FrameBeforeRead => {
                // Queued before the read is sent, stored while it is in flight.
                let (car, timestamp_ms, gear) = motion;
                sender
                    .send(park_frame(car, timestamp_ms, gear))
                    .await
                    .expect("queue");
                tokio::time::advance(Duration::from_millis(1)).await;
                park_tick(&mut bed, &mut streams, &sender, Vec::new(), Some(park)).await;
            }
            _ => park_tick(&mut bed, &mut streams, &sender, frames, Some(park)).await,
        }

        let hub = bed.identities.entries[&core_id(1)].registered.hub_id;
        let record = bed
            .store
            .load_lifecycle_state(hub)
            .expect("lifecycle query")
            .expect("lifecycle state");
        let mut state = OpenSessionState::decode(&record.open_session_json).expect("session");
        let overtaken = matches!(
            case,
            Overtaken
                | FreshSibling
                | NullGear
                | Held
                | UndatedCharging
                | UndatedComplete
                | OlderComplete
                | NewerCharging
        );
        // Charging dated after the motion is newer evidence and ends the drive.
        let kept = overtaken && case != NewerCharging;
        assert_eq!(state.open_drive.is_some(), kept, "{case:?}");
        assert_eq!(state.open_charge.is_some(), case == NewerCharging, "{case:?}");
        if matches!(case, UndatedCharging | UndatedComplete) {
            assert_eq!(state.last_charge_timestamp_ms, None, "{case:?}");
        }
        // A charge group dated before the motion is older than the frame's
        // battery reading, so that reading and its time stand.
        let older_battery = case == OlderComplete;
        if older_battery {
            assert_eq!(state.last_battery_fact_ms, Some(t0 + 10_000), "{case:?}");
        } else {
            assert!(
                state.last_battery_fact_ms > Some(t0 + 10_000),
                "{case:?}: the sibling is kept"
            );
        }
        let observations = bed
            .store
            .current_observations_for_vehicle(hub)
            .expect("current rows");
        let stored = observations
            .iter()
            .find(|row| row.payload["record_type"] == "owner_api_vehicle_data_v1")
            .expect("stored reply");
        assert_eq!(
            crate::lifecycle::drive_group_overtaken(&stored.payload),
            overtaken,
            "{case:?}"
        );
        assert_eq!(
            stored.payload["provider_raw_json"]["response"]["charge_state"]["battery_level"],
            55,
            "{case:?}"
        );
        let summary = crate::current_state::build_current_vehicle_summary(
            hub,
            &observations,
            None,
            Some(&record),
            None,
            current_epoch_millis().expect("clock"),
            600_000,
        );
        // A plug as old as the Park is not shown; newer charging is.
        let (shown, cable) = match case {
            UndatedCharging | UndatedComplete | OlderComplete => (None, None),
            NewerCharging => (Some("Charging"), Some(true)),
            _ => (Some("Disconnected"), Some(false)),
        };
        assert_eq!(summary.charging_state.as_deref(), shown, "{case:?}");
        assert_eq!(summary.charge_cable_connected, cable, "{case:?}");
        assert_eq!(summary.charger_power.is_some(), case == NewerCharging, "{case:?}");
        assert_eq!(summary.time_to_full_charge.is_some(), case == NewerCharging, "{case:?}");
        let level = if older_battery { 80 } else { 55 };
        assert_eq!(summary.battery_level, Some(level), "{case:?}");
        assert_eq!(summary.usable_battery_level, Some(54), "{case:?}");
        assert!(summary.battery_range_km.is_some(), "{case:?}");
        if !kept {
            continue;
        }
        assert_eq!(
            stored.payload["provider_raw_json"]["response"]["drive_state"]["shift_state"],
            gear,
            "the provider's answer is unchanged"
        );
        assert_eq!(summary.shift_state.as_deref(), Some("D"), "{case:?}");
        if case != Held {
            assert_eq!(bed.scheduler.vehicles[&core_id(1)].phase, PollPhase::Driving);
        }
        // The decision is in the row, so folding it again reaches the same result.
        state.last_observation_id = stored.observation_id - 1;
        let replayed = crate::lifecycle::apply_sample(
            state,
            record.car_id,
            &crate::lifecycle::LifecycleSample {
                observation_id: stored.observation_id,
                observed_at_ms: stored.observed_at_ms,
                vehicle_state: "online".to_owned(),
                payload: stored.payload.clone(),
            },
        )
        .expect("replay");
        assert!(replayed.state.open_drive.is_some(), "{case:?}");
        assert!(replayed.state.open_charge.is_none(), "{case:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn an_overtaken_park_read_keeps_the_right_poll_phase() {
    let mut bed = PumpBed::new();
    let (mut streams, sender) = idle_stream();
    let t0 = current_epoch_millis().expect("clock") - 60_000;
    let driving = json!({"drive_state": {"timestamp": t0, "shift_state": "D", "speed": 30}});
    park_tick(&mut bed, &mut streams, &sender, Vec::new(), Some(driving)).await;
    let hub = bed.identities.entries[&core_id(1)].registered.hub_id;
    let car = bed.scheduler.vehicles.get_mut(&core_id(1)).expect("car");
    // The loop names the car from its settings; the stored read is found by that name.
    car.hub_id = Some(hub);
    car.phase = PollPhase::Online;

    let sent_at = Instant::now();
    let note = |scheduler: &mut VehicleScheduler, timestamp_ms, gear| {
        let StreamEvent::Telemetry { update, .. } = park_frame(1, timestamp_ms, Some(gear)) else {
            unreachable!("a telemetry frame");
        };
        scheduler.note_stored_motion(core_id(1), &update, sent_at + Duration::from_secs(1));
    };
    note(&mut bed.scheduler, t0 + 10_000, "D");
    let now_ms = current_epoch_millis().expect("clock");
    let phase = |bed: &PumpBed, group: &str, value: Value, received_at_ms: i64| {
        let mut fields = json!({"drive_state": {"shift_state": "P"}});
        fields[group] = value;
        let mut data = VehicleData::for_test(1, fields);
        data.sent_at = Some(sent_at);
        let reply = read_reply_phase(
            &bed.store,
            &bed.scheduler,
            CollectorProvider::Legacy,
            core_id(1),
            &data,
            received_at_ms,
            false,
        );
        (reply.phase, reply.sleep_eligible)
    };
    let driving = (PollPhase::Driving, false);

    let idle = json!({"charging_state": "Disconnected"});
    assert_eq!(phase(&bed, "charge_state", idle.clone(), now_ms), driving);
    // Storage discards an older reply, so it moves nothing and shows no use.
    assert_eq!(
        phase(&bed, "charge_state", idle, t0 - 1),
        (PollPhase::Online, true)
    );
    let service = json!({"service_mode": true});
    assert_eq!(
        phase(&bed, "vehicle_state", service, now_ms).0,
        PollPhase::Online
    );
    for (state, at, expected) in [
        ("Charging", None, PollPhase::Driving),
        ("Charging", Some(t0 + 5_000), PollPhase::Driving),
        ("Charging", Some(now_ms), PollPhase::Charging),
        ("Complete", Some(now_ms), PollPhase::Online),
    ] {
        let charge = json!({"charging_state": state, "timestamp": at});
        assert_eq!(
            phase(&bed, "charge_state", charge, now_ms).0,
            expected,
            "{state} {at:?}"
        );
    }
    let installing = json!({"software_update": {"status": "installing"}});
    assert_eq!(
        phase(&bed, "vehicle_state", installing.clone(), now_ms),
        driving,
        "the drive is still open"
    );
    note(&mut bed.scheduler, t0 + 20_000, "P");
    // A late frame that fills the gap before the P does not bring the note back.
    note(&mut bed.scheduler, t0 + 15_000, "D");
    assert_eq!(
        phase(&bed, "vehicle_state", installing, now_ms).0,
        PollPhase::Updating
    );
}

// ---- A reply keeps its arrival time across the drain ------------------------------

/// Car 1's undated Park arrives at `t0`. The drain before it waits on car 2's write
/// for 20 s of the scheduler's clock, and car 1's motion is queued 5 s into that wait.
#[tokio::test(start_paused = true)]
async fn an_undated_park_is_dated_before_the_drain_waits_on_another_car() {
    for key in [
        TickKey::Read(core_id(1)),
        TickKey::Probe(core_id(1), ProbeKind::Read),
    ] {
        let seam = Arc::new(SupervisedCollectorTestSeam::default());
        SUPERVISED_COLLECTOR_TEST_SEAM
            .scope(seam.clone(), async {
                let mut bed = PumpBed::new();
                let t0 = current_epoch_millis().expect("clock");
                let clock = ManualClock::new(Instant::now(), t0);
                bed.scheduler.clock = clock.clone();
                let (mut streams, first) = idle_stream();
                let (mut other, second) = idle_stream();
                other[0].vehicle_id = core_id(2);
                streams.append(&mut other);

                // Store both cars, and open a drive for car 1.
                let mut run = bed.run();
                run.batch.admit_discoveries(
                    [core_vehicle(2, "online")],
                    t0 - 60_000,
                    Instant::now(),
                );
                run.batch.admit_snapshot(
                    SnapshotItem {
                        vehicle: core_vehicle(1, "online"),
                        snapshot: VehicleData::for_test(
                            1,
                            json!({"drive_state": {
                                "timestamp": t0 - 60_000, "shift_state": "D", "speed": 30,
                                "latitude": 51.0, "longitude": -0.1
                            }}),
                        ),
                        received_at_ms: t0 - 60_000,
                    },
                    Instant::now(),
                );
                run.commit_now(clock.mono_now()).await.expect("setup");

                let waited = Arc::new(AtomicBool::new(false));
                let (hook_waited, hook_clock, motion) =
                    (Arc::clone(&waited), clock.clone(), first.clone());
                seam.set_stream_commit_hook(Arc::new(move || {
                    if !hook_waited.swap(true, Ordering::SeqCst) {
                        hook_clock.advance(Duration::from_secs(5));
                        motion
                            .try_send(park_frame(1, t0 + 5_000, Some("D")))
                            .expect("queue");
                        hook_clock.advance(Duration::from_secs(15));
                    }
                }));
                // Clones go to the request: the queues must stay open after it.
                let (car_one, car_two) = (first.clone(), second.clone());
                let request: TickFuture<'static> = Box::pin(async move {
                    let sent_at = Instant::now();
                    // Between two drain deadlines, so no earlier drain takes these.
                    tokio::time::sleep(Duration::from_millis(1_050)).await;
                    car_one.try_send(StreamEvent::Healthy).expect("queue");
                    car_two
                        .try_send(park_frame(2, t0 - 1_000, Some("D")))
                        .expect("queue");
                    let mut data = VehicleData::for_test(
                        1,
                        json!({"drive_state": {
                            "shift_state": "P", "speed": null,
                            "latitude": 51.0, "longitude": -0.1
                        }}),
                    );
                    data.sent_at = Some(sent_at);
                    (key, Ok(TickPayload::Data(data)))
                });
                let store = bed.store.clone();
                let mut projection = HashMap::new();
                let mut pending = StreamDrainResult::default();
                let mut budget = DrainBudget::new(Instant::now());
                let mut run = bed.run();
                drive_requests(
                    &mut run,
                    vec![request],
                    Some(StreamPump {
                        store: &store,
                        streams: &mut streams,
                        projection_car_ids: &mut projection,
                        pending: &mut pending,
                        budget: &mut budget,
                    }),
                    |run: &mut TickRun<'_>, _key, result, now| {
                        let TickPayload::Data(snapshot) = result? else {
                            panic!("a read result");
                        };
                        let received_at_ms = run.reply_received_at_ms()?;
                        let vehicle = core_vehicle(1, "online");
                        run.batch.admit_snapshot(
                            SnapshotItem { vehicle, snapshot, received_at_ms },
                            now,
                        );
                        Ok(ReadFlow::Continue)
                    },
                )
                .await
                .expect("tick");
                assert!(waited.load(Ordering::SeqCst), "{key:?}: drained before the reply");
                drain_stream_events(&bed.store, &mut bed.scheduler, &mut streams)
                    .await
                    .expect("drain");

                let hub = bed.identities.entries[&core_id(1)].registered.hub_id;
                let observations = bed
                    .store
                    .current_observations_for_vehicle(hub)
                    .expect("current rows");
                let reply = observations
                    .iter()
                    .find(|row| row.payload["record_type"] == "owner_api_vehicle_data_v1")
                    .expect("stored reply");
                assert_eq!(reply.observed_at_ms, t0, "{key:?}");
                assert!(
                    observations.iter().any(|row| row.observed_at_ms == t0 + 5_000),
                    "{key:?}: the motion is kept"
                );
                let record = bed
                    .store
                    .load_lifecycle_state(hub)
                    .expect("lifecycle query")
                    .expect("lifecycle state");
                let state =
                    OpenSessionState::decode(&record.open_session_json).expect("session");
                assert!(state.open_drive.is_some(), "{key:?}");
            })
            .await;
    }
}
