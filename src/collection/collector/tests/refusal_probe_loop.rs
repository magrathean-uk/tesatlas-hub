// SPDX-License-Identifier: AGPL-3.0-only

// The probe of a refused Owner API, run through the whole Owner loop over a fake
// wire: how often the list really leaves the machine. Synthetic data only.

#[derive(Clone)]
struct RlWire {
    /// What the list answers.
    list_status: Arc<std::sync::atomic::AtomicU16>,
    lists: Arc<AtomicUsize>,
    /// What the token endpoint answers: it never succeeds here.
    token_status: u16,
    token_body: &'static str,
    token_calls: Arc<AtomicUsize>,
}

async fn rl_products(State(wire): State<RlWire>) -> axum::response::Response {
    wire.lists.fetch_add(1, Ordering::SeqCst);
    let status =
        StatusCode::from_u16(wire.list_status.load(Ordering::SeqCst)).expect("a status");
    (status, r#"{"response":[],"count":0}"#).into_response()
}

async fn rl_token(State(wire): State<RlWire>) -> axum::response::Response {
    wire.token_calls.fetch_add(1, Ordering::SeqCst);
    let status = StatusCode::from_u16(wire.token_status).expect("a status");
    (status, wire.token_body).into_response()
}

/// An Owner loop whose account a 410 has just refused, with its clock in hand.
struct RlBed {
    _temporary: tempfile::TempDir,
    store: HubStore,
    wire: RlWire,
    seam: Arc<SupervisedCollectorTestSeam>,
    control: Arc<CadenceControl>,
    clock: Arc<ManualClock>,
    /// The scheduler's time at the refusal, to within one settings refresh.
    origin: Instant,
    task: JoinHandle<Result<(), CollectorError>>,
    shutdown: oneshot::Sender<()>,
    server: JoinHandle<()>,
}

impl RlBed {
    async fn refused(token_status: u16, token_body: &'static str) -> Self {
        crate::crypto::install_default_provider();
        let temporary = crate::private_tempdir().expect("temporary Hub");
        let store = HubStore::initialize(temporary.path()).expect("Hub store");
        seed_supervised_restart_import(&store);
        let initial =
            OwnerTokens::from_secret_parts("rl-access".to_owned(), "rl-refresh".to_owned())
                .expect("initial pair");
        // A supplied pair owes a refresh at start, which this token endpoint fails.
        let _generation = crate::auth::credential_vault::fixtures::replace_legacy_supplied_pair(
            &store,
            temporary.path(),
            initial.access_token(),
            initial.refresh_token(),
            None,
        )
        .expect("supplied pair");
        let wire = RlWire {
            list_status: Arc::new(std::sync::atomic::AtomicU16::new(410)),
            lists: Arc::new(AtomicUsize::new(0)),
            token_status,
            token_body,
            token_calls: Arc::new(AtomicUsize::new(0)),
        };
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("fake listener");
        let address = listener.local_addr().expect("fake address");
        let router = Router::new()
            .route("/api/1/products", get(rl_products))
            .route("/oauth2/v3/token", post(rl_token))
            .with_state(wire.clone());
        let server = tokio::spawn(async move {
            axum::serve(listener, router).await.expect("fake Owner");
        });
        let base = url::Url::parse(&format!("http://{address}/")).expect("fake URL");
        let manager = LegacyAuthManager::from_hub_source_db_store_for_test(
            store.clone(),
            temporary.path(),
            &crate::legacy_auth::AuthEndpointConfig {
                mode: crate::legacy_auth::AuthMode::Tesla,
                region: Some(StreamRegion::Global),
                token_url: None,
                allow_loopback_http: true,
            },
            Some(base.join("oauth2/v3/token").expect("token endpoint")),
            false,
            Arc::new(SkippingEnv::default()),
        )
        .expect("load pair");
        let region = manager.region();
        let auth = CollectionAuth::Legacy {
            manager: Arc::new(tokio::sync::Mutex::new(manager)),
            fuse: Arc::new(tokio::sync::Mutex::new(LegacyAuthFuse::default())),
            refresh: Arc::new(LegacyRefreshCoordinator::default()),
            allow_refresh: true,
            region,
        };
        let client = OwnerApi::for_fake_http(base, Duration::from_secs(2)).expect("client");
        let config = supervised_restart_test_config(temporary.path());
        let clock = controlled_cadence_clock();
        let seam = Arc::new(SupervisedCollectorTestSeam::default());
        let control = seam.control_cadence(&clock);
        {
            let lists = Arc::clone(&wire.lists);
            seam.set_requests_probe(Arc::new(move || lists.load(Ordering::SeqCst)));
        }
        let (ready_tx, ready_rx) = oneshot::channel();
        let (shutdown, shutdown_rx) = oneshot::channel::<()>();
        let task_store = store.clone();
        let mut task = tokio::spawn(SUPERVISED_COLLECTOR_TEST_SEAM.scope(
            Arc::clone(&seam),
            async move {
                run_supervised_with_access(
                    &task_store,
                    &config,
                    supervised_restart_test_cadence(),
                    client,
                    auth,
                    "ws://127.0.0.1:9/streaming/".to_owned(),
                    CursorKey::from_bytes([0xE3; 32]),
                    Some(ready_tx),
                    RunWriteGuard::for_run(None),
                    async move {
                        let _ = shutdown_rx.await;
                    },
                )
                .await
            },
        ));
        let _cursor = wait_for_supervised_signal_or_abort("readiness", &mut task, ready_rx).await;
        let origin = clock.mono_now();
        warm_up_the_controlled_loop_within(&control, origin, 4 * CONTROL_SETTINGS_REFRESH, |tick| {
            tick.account == "owner_api_refused"
        })
        .await;
        assert_eq!(wire.lists.load(Ordering::SeqCst), 1, "the refused list");
        assert!(wire.token_calls.load(Ordering::SeqCst) > 0, "the refresh was tried");
        Self {
            _temporary: temporary,
            store,
            wire,
            seam,
            control,
            clock,
            origin,
            task,
            shutdown,
            server,
        }
    }

    fn lists(&self) -> usize {
        self.wire.lists.load(Ordering::SeqCst)
    }

    fn answer_lists_with(&self, status: u16) {
        self.wire.list_status.store(status, Ordering::SeqCst);
    }

    /// Run the loop until `minutes` after the refusal and return that tick. The
    /// held clock first jumps to a minute before that, past ticks that have nothing
    /// to do: a list wrongly due in the skipped stretch is still overdue at the
    /// next tick, so it is sent and counted.
    async fn run_until(&mut self, minutes: u64) -> TickCheckpoint {
        let until = self.origin + Duration::from_secs(minutes * 60);
        let near = until - Duration::from_secs(60);
        let now = self.clock.mono_now();
        if near > now {
            self.clock.advance(near - now);
        }
        let clock = Arc::clone(&self.clock);
        step_the_controlled_loop_to_a_tick_within(
            &self.control,
            self.origin,
            until - self.origin + 4 * CONTROL_SETTINGS_REFRESH,
            |_| clock.mono_now() >= until,
        )
        .await
    }

    async fn stop(mut self) {
        self.shutdown.send(()).expect("shutdown");
        self.control.resume();
        join_supervised_restart_task("join", &mut self.task)
            .await
            .expect("run result");
        self.server.abort();
    }
}

/// The refresh is still owed after a failure that may pass, so a 401 to the list is
/// not counted and reaches the scheduler as "authentication unavailable". The list
/// did leave the machine: the next one is a whole period away, also for a retry.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_probe_that_was_sent_and_answered_401_waits_the_whole_period() {
    let mut bed = RlBed::refused(503, "").await;
    bed.answer_lists_with(401);
    bed.run_until(8).await;
    assert_eq!(bed.lists(), 1, "nothing before ten minutes");
    bed.run_until(11).await;
    bed.run_until(15).await;
    assert_eq!(bed.lists(), 2, "the first probe");
    bed.run_until(30).await;
    assert_eq!(bed.lists(), 2, "not asked again after five minutes");
    bed.store
        .insert_collector_owner_action(
            "retry_collection",
            None,
            bed.clock.wall_now_ms().expect("clock"),
        )
        .expect("owner retry");
    // The loop reads the retry now, well within the hour of the list.
    bed.run_until(31).await;
    bed.run_until(65).await;
    assert_eq!(bed.lists(), 2, "no retry within the hour of a list");
    bed.run_until(71).await;
    bed.run_until(80).await;
    assert_eq!(bed.lists(), 3, "the second probe, an hour after the first");
    let tick = bed.run_until(7 * 60).await;
    assert_eq!(bed.lists(), 3, "none in six hours");
    assert_eq!(tick.account, "owner_api_refused");
    bed.run_until(7 * 60 + 25).await;
    assert_eq!(bed.lists(), 4, "the next period's list");
    bed.stop().await;
}

/// The probe's list went out; the tick's commit then failed, which returns the
/// account to its baseline. The next list is still one period away.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_failed_tick_commit_after_a_refusal_probe_keeps_the_probe_period() {
    let mut bed = RlBed::refused(503, "").await;
    bed.answer_lists_with(503);
    // Both short steps, each with a failed commit: (before, due, after, lists then).
    for (before, due, after, lists) in [(8, 11, 15, 2), (65, 71, 80, 3)] {
        bed.run_until(before).await;
        assert_eq!(bed.lists(), lists - 1, "no probe at the end of the store's wait");
        bed.seam.set_tick_commit_fault(true);
        let attempts = bed.seam.tick_commit_attempts.load(Ordering::SeqCst);
        bed.run_until(due).await;
        bed.run_until(after).await;
        assert_eq!(bed.lists(), lists, "one probe");
        assert!(
            bed.seam.tick_commit_attempts.load(Ordering::SeqCst) > attempts,
            "a commit was attempted and failed"
        );
        bed.seam.set_tick_commit_fault(false);
    }
    bed.run_until(7 * 60).await;
    assert_eq!(bed.lists(), 3, "no probe at the end of the store's wait");
    bed.run_until(7 * 60 + 25).await;
    assert_eq!(bed.lists(), 4, "the next period's list");
    bed.stop().await;
}

/// The refresh was refused for good, but the access token still works. The account
/// is asked about with that token, and collects again on the first answer; no
/// further token request is made.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_refused_account_that_must_sign_in_again_is_asked_with_its_working_token() {
    let mut bed = RlBed::refused(401, r#"{"error":"login_required"}"#).await;
    let tokens = bed.wire.token_calls.load(Ordering::SeqCst);
    let state = bed
        .store
        .load_collector_auth_row()
        .expect("auth status")
        .expect("a stored state");
    assert_eq!(state.state, "sign_in_required");
    bed.answer_lists_with(200);
    bed.run_until(8).await;
    assert_eq!(bed.lists(), 1, "nothing before ten minutes");
    // Stop at the first collecting tick: from there the lists follow the cadence.
    step_the_controlled_loop_to_a_tick_within(
        &bed.control,
        bed.origin,
        Duration::from_secs(15 * 60),
        |tick| tick.account == "collecting",
    )
    .await;
    assert_eq!(bed.lists(), 2, "one probe, which resumed");
    assert_eq!(bed.wire.token_calls.load(Ordering::SeqCst), tokens);
    bed.stop().await;
}
