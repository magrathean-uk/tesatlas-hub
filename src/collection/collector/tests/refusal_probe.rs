// SPDX-License-Identifier: AGPL-3.0-only

// A refusal of the Owner API that Tesla raised on the wire is asked about again,
// slowly: one vehicle list ten minutes after it, one an hour after that and then
// one every six hours. A stop
// that the credential unit raised itself is never asked about. Synthetic data only.

const RP_FIRST: u64 = 10 * 60;
const RP_HOUR: u64 = 3_600;
const RP_PERIOD: u64 = 6 * RP_HOUR;

fn rp_refused(core: &Core) -> bool {
    core.scheduler.account.state == AccountState::OwnerApiRefused
}

fn rp_due(core: &mut Core, seconds: u64) -> bool {
    let at = core.at(seconds);
    ep_sync_clock(core, at);
    core.scheduler.discovery_due(at)
}

fn rp_list_ok(core: &mut Core, seconds: u64, cars: u64) {
    let at = core.at(seconds);
    ep_sync_clock(core, at);
    core.scheduler.accept_discovery(
        (1..=cars).map(|id| core_vehicle(id, "online")).collect(),
        at,
    );
}

fn rp_list_failed(core: &mut Core, seconds: u64, error: &CollectorError) {
    let at = core.at(seconds);
    ep_sync_clock(core, at);
    core.scheduler.discovery_failed_for_error(error, at);
}

fn rp_retry(core: &mut Core, seconds: u64, id: ActionId) {
    let at = core.at(seconds);
    ep_sync_clock(core, at);
    core.scheduler.apply_owner_actions(
        &[OwnerActionRow {
            id,
            kind: OwnerActionKind::RetryCollection,
            vehicle: None,
        }],
        at,
    );
}

/// Two cars, refused at 100 s by a 410 to one car's scheduled read.
fn rp_gone() -> Core {
    let mut core = ep_online_core(2);
    let at = core.at(100);
    ep_sync_clock(&core, at);
    core.scheduler
        .vehicle_failed_for_error(core_id(1), &ep_owner(OwnerApiError::Gone), at);
    assert!(rp_refused(&core));
    core
}

/// Nothing is due before `probe`, then exactly the one list.
fn rp_silent_until(core: &mut Core, from: u64, probe: u64) {
    for seconds in [from, (from + probe) / 2, probe - 1] {
        assert!(!rp_due(core, seconds), "nothing is due at {seconds}");
        let now = core.at(seconds);
        assert!(!core.scheduler.requests_allowed(now), "{seconds}");
        assert!(core.scheduler.due_vehicles(now).is_empty(), "{seconds}");
    }
    assert!(rp_due(core, probe), "the list is due at {probe}");
}

/// Refused at 100 s and never answered well: the three questions, then the good one.
fn rp_lasting(core: &mut Core, error: &CollectorError) {
    let first = 100 + RP_FIRST;
    rp_silent_until(core, 101, first);
    rp_list_failed(core, first, error);
    assert!(rp_refused(core), "a failed list keeps the state");
    let second = first + RP_HOUR;
    rp_silent_until(core, first + 1, second);
    rp_list_failed(core, second, error);
    let third = second + RP_PERIOD;
    rp_silent_until(core, second + 1, third);
    rp_list_failed(core, third, error);
    let fourth = third + RP_PERIOD;
    rp_silent_until(core, third + 1, fourth);
    rp_list_ok(core, fourth, 2);
    assert_eq!(core.scheduler.account.state, AccountState::Collecting);
    assert_eq!(core.scheduler.account.state_reason, "owner_api_resumed");
    let now = core.at(fourth + 60);
    ep_sync_clock(core, now);
    assert!(core.scheduler.requests_allowed(now));
    assert_eq!(core.scheduler.due_vehicles(now).len(), 2, "both cars are read again");
}

#[test]
fn a_410_is_asked_about_after_ten_minutes_then_an_hour_then_every_six_hours() {
    rp_lasting(&mut rp_gone(), &ep_owner(OwnerApiError::Gone));
}

#[test]
fn a_403_that_refuses_the_account_is_asked_about_the_same_way() {
    let mut core = ep_online_core(2);
    let at = core.at(100);
    ep_sync_clock(&core, at);
    core.scheduler.list_refused_after_check(at);
    assert!(rp_refused(&core));
    rp_lasting(&mut core, &ep_forbidden(true));
}

/// Seen in the laboratory: the Owner API answered 410 for 400 seconds.
#[test]
fn a_410_that_lasts_400_seconds_costs_ten_minutes() {
    let mut core = rp_gone();
    let mut lists = 0;
    let mut seconds = 101;
    while rp_refused(&core) {
        if rp_due(&mut core, seconds) {
            lists += 1;
            if seconds < 500 {
                rp_list_failed(&mut core, seconds, &ep_owner(OwnerApiError::Gone));
            } else {
                rp_list_ok(&mut core, seconds, 2);
            }
        }
        seconds += 1;
        assert!(seconds < 2 * RP_HOUR, "never resumed");
    }
    assert_eq!((lists, seconds - 1), (1, 100 + RP_FIRST));
}

#[test]
fn any_failed_answer_to_the_list_keeps_the_state_and_the_slow_rhythm() {
    for error in [
        ep_forbidden(true),
        ep_forbidden(false),
        ep_status(503),
        ep_status(410),
        ep_transport(),
        ep_rate_limited(30),
    ] {
        let mut core = rp_gone();
        let first = 100 + RP_FIRST;
        assert!(rp_due(&mut core, first));
        rp_list_failed(&mut core, first, &error);
        assert!(rp_refused(&core), "{error:?}");
        rp_silent_until(&mut core, first + 1, first + RP_HOUR);
    }
}

#[test]
fn a_list_that_the_credential_unit_could_not_send_is_still_owed() {
    let mut core = rp_gone();
    let first = 100 + RP_FIRST;
    assert!(rp_due(&mut core, first));
    let unsent = CollectorError::LegacyAuth(LegacyAuthError::AuthUnavailable { retry_at: None });
    rp_list_failed(&mut core, first, &unsent);
    assert!(!rp_due(&mut core, first + 1), "not at once");
    let owed = first + 5 * 60;
    assert!(rp_due(&mut core, owed), "and soon");
    // It was not sent, so the hour that follows the first list is still to come.
    rp_list_failed(&mut core, owed, &ep_owner(OwnerApiError::Gone));
    rp_silent_until(&mut core, owed + 1, owed + RP_HOUR);
}

#[test]
fn a_stop_the_credential_unit_raised_is_never_asked_about() {
    let later = 100 + 3 * RP_PERIOD;
    for kind in [CredentialRefusal::OwnerApi, CredentialRefusal::Client] {
        let mut core = ep_online_core(2);
        let at = core.at(100);
        core.scheduler
            .credential_state_seen(CredentialStateSeen::ApiRefused(kind), at);
        assert!(rp_refused(&core));
        assert!(!rp_due(&mut core, later), "{kind:?}");
        rp_retry(&mut core, later, 1);
        assert!(!rp_due(&mut core, later), "{kind:?}: a retry sends nothing");
        // A list that was not asked for does not lift it either.
        rp_list_ok(&mut core, later, 2);
        assert!(rp_refused(&core), "{kind:?}");
    }
    // A stop that the unit raises on top of Tesla's refusal ends the asking.
    for seen in [
        CredentialStateSeen::TerminalStop,
        CredentialStateSeen::ApiRefused(CredentialRefusal::OwnerApi),
    ] {
        let mut core = rp_gone();
        core.scheduler.credential_state_seen(seen, core.at(200));
        core.scheduler
            .credential_state_seen(CredentialStateSeen::Ready, core.at(201));
        assert!(rp_refused(&core));
        assert!(!rp_due(&mut core, later), "{seen:?}");
        rp_retry(&mut core, later, 1);
        assert!(!rp_due(&mut core, later), "{seen:?}: a retry sends nothing");
    }
    // The same stop met by the list itself.
    let mut core = rp_gone();
    assert!(rp_due(&mut core, 100 + RP_FIRST));
    rp_list_failed(
        &mut core,
        100 + RP_FIRST,
        &CollectorError::LegacyAuth(LegacyAuthError::OwnerApiRefused {
            reason: RefusalReason::OwnerApi,
        }),
    );
    assert!(!rp_due(&mut core, later));
}

fn rp_restarted(row: crate::db::CollectorAccountRow, after: u64) -> Core {
    let mut core = Core::owner();
    core.clock.advance(Duration::from_secs(after));
    let now = core.clock.mono_now();
    let snapshot = CollectorStateSnapshot {
        config_fingerprint: row.config_fingerprint.clone(),
        account: Some(row),
        ..CollectorStateSnapshot::default()
    };
    core.scheduler.load(&snapshot, now);
    core
}

fn rp_row(core: &mut Core) -> crate::db::CollectorAccountRow {
    core.scheduler.take_tick().account.expect("account row").row
}

/// A restart between two questions, at each step: nothing early, and the step
/// goes on where it was.
#[test]
fn a_restart_during_the_refusal_neither_asks_early_nor_starts_the_steps_again() {
    let first = 100 + RP_FIRST;
    let second = first + RP_HOUR;
    let third = second + RP_PERIOD;
    // (questions asked before the restart, restart at, next question, the wait
    // after that one)
    for (asked, restart, due, wait) in [
        (0, 130, first, RP_HOUR),
        (1, first + 30, second, RP_PERIOD),
        (2, second + 30, third, RP_PERIOD),
    ] {
        let mut core = rp_gone();
        let mut row = rp_row(&mut core);
        for at in [first, second].into_iter().take(asked) {
            assert!(rp_due(&mut core, at));
            rp_list_failed(&mut core, at, &ep_owner(OwnerApiError::Gone));
            row = rp_row(&mut core);
        }
        let mut again = rp_restarted(row, restart);
        assert!(rp_refused(&again));
        rp_silent_until(&mut again, restart, due);
        rp_list_failed(&mut again, due, &ep_owner(OwnerApiError::Gone));
        rp_silent_until(&mut again, due + 1, due + wait);
    }
}

/// The sign-in service is down too, so the first list cannot be sent. The stored
/// time stays where it was, however often that happens: after a restart the list
/// is still the first one, and the owner may ask for it.
#[test]
fn lists_that_could_not_be_sent_do_not_move_the_step_across_a_restart() {
    let mut core = rp_gone();
    let first = 100 + RP_FIRST;
    let unsent = CollectorError::LegacyAuth(LegacyAuthError::AuthUnavailable { retry_at: None });
    let mut row = rp_row(&mut core);
    for attempt in 0..7 {
        let at = first + attempt * 5 * 60;
        if attempt > 0 {
            assert!(!rp_due(&mut core, at - 1), "{attempt}: five minutes apart");
        }
        assert!(rp_due(&mut core, at), "{attempt}");
        rp_list_failed(&mut core, at, &unsent);
        row = core.scheduler.take_tick().account.map_or(row, |account| account.row);
    }
    let restart = first + 6 * 5 * 60 + 60;
    let mut again = rp_restarted(row, restart);
    let at = again.at(restart);
    assert!(again.scheduler.ask_refusal_probe(at), "no list has gone out yet");
    assert!(rp_due(&mut again, restart));
    rp_list_failed(&mut again, restart, &ep_owner(OwnerApiError::Gone));
    rp_silent_until(&mut again, restart + 1, restart + RP_HOUR);
}

/// A host clock that was fast at the refusal and is then corrected: the first
/// list goes out before the stored refusal time. The six hours follow, and a
/// restart reads them as such.
#[test]
fn a_clock_set_back_after_the_refusal_does_not_bring_the_first_step_back() {
    for fast in [50 * 60, 5 * RP_HOUR + 30 * 60] {
        let fast_ms = i64::try_from(fast * 1_000).expect("milliseconds");
        let mut core = ep_online_core(2);
        let at = core.at(100);
        ep_sync_clock(&core, at);
        core.clock.step_wall_ms(fast_ms);
        core.scheduler
            .vehicle_failed_for_error(core_id(1), &ep_owner(OwnerApiError::Gone), at);
        assert!(rp_refused(&core));
        core.clock.step_wall_ms(-fast_ms);
        let first = 100 + RP_FIRST;
        assert!(rp_due(&mut core, first));
        rp_list_failed(&mut core, first, &ep_owner(OwnerApiError::Gone));
        let mut again = rp_restarted(rp_row(&mut core), first + 60);
        rp_retry(&mut again, first + RP_HOUR - 1, 1);
        assert!(!rp_due(&mut again, first + RP_HOUR - 1), "{fast}: a list within the hour");
        rp_silent_until(&mut again, first + RP_HOUR - 1, first + RP_PERIOD);
    }
}

/// A Hub that was down when the first question fell due asks it at the start, and
/// the hour still follows. After hours of downtime the slow rhythm follows.
#[test]
fn a_question_that_fell_due_while_the_hub_was_down_is_asked_at_the_start() {
    for (restart, wait) in [(3 * RP_HOUR, RP_HOUR), (8 * RP_HOUR, RP_PERIOD)] {
        let mut core = rp_gone();
        let row = rp_row(&mut core);
        let mut again = rp_restarted(row, restart);
        assert!(rp_due(&mut again, restart));
        rp_list_failed(&mut again, restart, &ep_owner(OwnerApiError::Gone));
        rp_silent_until(&mut again, restart + 1, restart + wait);
    }
}

/// The hour after the first question holds for the owner too, also after a
/// restart: that question was the last list.
#[test]
fn a_retry_within_the_hour_after_the_first_question_asks_nothing() {
    let mut core = rp_gone();
    let first = 100 + RP_FIRST;
    assert!(rp_due(&mut core, first));
    rp_list_failed(&mut core, first, &ep_owner(OwnerApiError::Gone));
    let row = rp_row(&mut core);
    rp_retry(&mut core, first + 1, 1);
    assert!(!rp_due(&mut core, first + 1));
    let mut again = rp_restarted(row, first + 60);
    rp_retry(&mut again, first + 61, 2);
    assert!(!rp_due(&mut again, first + 61), "nor after a restart");
    assert!(rp_due(&mut again, first + RP_HOUR));
}

#[test]
fn a_retry_asks_at_once_and_at_most_once_an_hour() {
    let mut core = rp_gone();
    rp_retry(&mut core, 200, 1);
    assert!(rp_due(&mut core, 200), "the owner's retry asks at once");
    assert!(rp_refused(&core), "asking lifts nothing");
    rp_list_failed(&mut core, 200, &ep_owner(OwnerApiError::Gone));
    rp_retry(&mut core, 200 + RP_HOUR - 1, 2);
    assert!(!rp_due(&mut core, 200 + RP_HOUR - 1), "not again within the hour");
    rp_retry(&mut core, 200 + RP_HOUR, 3);
    assert!(rp_due(&mut core, 200 + RP_HOUR));
    rp_list_ok(&mut core, 200 + RP_HOUR, 2);
    assert_eq!(core.scheduler.account.state, AccountState::Collecting);
}

#[test]
fn a_refusal_that_returns_soon_after_a_resume_waits_six_hours() {
    let mut core = rp_gone();
    let first = 100 + RP_FIRST;
    assert!(rp_due(&mut core, first));
    rp_list_ok(&mut core, first, 2);
    let again = first + 120;
    let at = core.at(again);
    ep_sync_clock(&core, at);
    core.scheduler.list_refused_after_check(at);
    assert!(rp_refused(&core));
    rp_retry(&mut core, again + 1, 1);
    assert!(!rp_due(&mut core, again + 1), "the accepted list was within the hour");
    rp_silent_until(&mut core, again + 1, again + RP_PERIOD);
}

/// The six hours after a resume are read back from the stored row: a restart does
/// not bring the faster first wait back.
#[test]
fn a_refusal_that_returns_after_a_resume_and_a_restart_still_waits_six_hours() {
    let mut core = rp_gone();
    let resumed = 100 + RP_FIRST;
    assert!(rp_due(&mut core, resumed));
    rp_list_ok(&mut core, resumed, 2);
    let row = core.scheduler.take_tick().account.expect("account row").row;
    for (restart, wait) in [
        (resumed + 60, RP_PERIOD),
        (resumed + RP_PERIOD - 1, RP_PERIOD),
        (resumed + RP_PERIOD, RP_FIRST),
    ] {
        let mut again = rp_restarted(row.clone(), restart);
        assert_eq!(again.scheduler.account.state, AccountState::Collecting);
        let at = again.at(restart);
        ep_sync_clock(&again, at);
        again.scheduler.list_refused_after_check(at);
        rp_silent_until(&mut again, restart + 1, restart + wait);
    }
}

/// The most lists in a day that refusal and acceptance in turns can draw: each
/// refusal comes as soon as the period after the last resume is over, and Tesla
/// refuses the first question and accepts the second. A refusal that comes sooner
/// waits six hours, which is four a day.
#[test]
fn refusal_and_acceptance_in_turns_draw_at_most_eight_lists_in_a_day() {
    // How long it collects before the next refusal, and the most lists in any day.
    for (collecting, most) in [(RP_PERIOD, 8), (60, 5)] {
        let mut core = rp_gone();
        let mut asked: Vec<u64> = Vec::new();
        let mut refuse_at = None;
        for seconds in (160..4 * 24 * RP_HOUR).step_by(60) {
            if refuse_at == Some(seconds) {
                let at = core.at(seconds);
                ep_sync_clock(&core, at);
                core.scheduler.list_refused_after_check(at);
                assert!(rp_refused(&core));
                refuse_at = None;
            }
            if !rp_refused(&core) || !rp_due(&mut core, seconds) {
                continue;
            }
            asked.push(seconds);
            // A relapse is asked once, and that list is accepted.
            let accepted = if collecting < RP_PERIOD {
                asked.len() > 1
            } else {
                asked.len().is_multiple_of(2)
            };
            if accepted {
                rp_list_ok(&mut core, seconds, 2);
                refuse_at = Some(seconds + collecting);
            } else {
                rp_list_failed(&mut core, seconds, &ep_owner(OwnerApiError::Gone));
            }
        }
        let day = |from: u64| {
            asked
                .iter()
                .filter(|at| (from..from + 24 * RP_HOUR).contains(*at))
                .count()
        };
        assert_eq!(asked.iter().map(|&from| day(from)).max(), Some(most), "{collecting}");
    }
}

#[test]
fn when_every_car_was_refused_the_good_list_lets_the_cars_be_read_again() {
    let mut core = ep_online_core(2);
    let at = core.at(100);
    ep_sync_clock(&core, at);
    for id in 1..=2 {
        core.scheduler.pause_vehicle(
            core_id(id),
            PauseReason::AccessRefused,
            ErrorClass::AccessRefused,
            Some(403),
            at,
        );
    }
    assert!(rp_refused(&core));
    assert!(rp_due(&mut core, 100 + RP_FIRST));
    rp_list_ok(&mut core, 100 + RP_FIRST, 2);
    assert_eq!(core.scheduler.account.state, AccountState::Collecting);
    for id in 1..=2 {
        assert_eq!(ep_record(&core, id).hold, VehicleHold::None);
    }
    // The next list gives the first-contact reads.
    rp_list_ok(&mut core, 130 + RP_FIRST, 2);
    let now = core.at(130 + RP_FIRST);
    assert_eq!(core.scheduler.due_vehicles(now).len(), 2);
}

#[derive(Clone)]
struct RpWire {
    status: Arc<std::sync::atomic::AtomicU16>,
    calls: Arc<AtomicUsize>,
}

async fn rp_products(State(wire): State<RpWire>) -> axum::response::Response {
    wire.calls.fetch_add(1, Ordering::SeqCst);
    let status = StatusCode::from_u16(wire.status.load(Ordering::SeqCst)).expect("a status");
    (status, r#"{"response":[],"count":0}"#).into_response()
}

/// The whole Owner loop over a wire: a 410, a restart, nothing for ten minutes, then
/// one list that Tesla answers, after which the account collects again. The restart
/// is the point: the stored refusal must not become a stop of the credential unit.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_owner_loop_comes_back_from_a_410_across_a_restart() {
    crate::crypto::install_default_provider();
    let temporary = crate::private_tempdir().expect("temporary Hub");
    let store = HubStore::initialize(temporary.path()).expect("Hub store");
    seed_supervised_restart_import(&store);
    let initial = OwnerTokens::from_secret_parts("rp-access".to_owned(), "rp-refresh".to_owned())
        .expect("initial pair");
    let _generation = crate::auth::credential_vault::fixtures::replace_legacy_supplied_pair(
        &store,
        temporary.path(),
        initial.access_token(),
        initial.refresh_token(),
        None,
    )
    .expect("supplied pair");
    let wire = RpWire {
        status: Arc::new(std::sync::atomic::AtomicU16::new(410)),
        calls: Arc::new(AtomicUsize::new(0)),
    };
    let token_calls = Arc::new(AtomicUsize::new(0));
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("fake listener");
    let address = listener.local_addr().expect("fake address");
    let router = Router::new()
        .route("/api/1/products", get(rp_products))
        .with_state(wire.clone())
        .route(
            "/oauth2/v3/token",
            post(k6_token).with_state(K6ListWire {
                status: 200,
                body: "",
                calls: Arc::new(AtomicUsize::new(0)),
                token_calls: Arc::clone(&token_calls),
            }),
        );
    let server = tokio::spawn(async move {
        axum::serve(listener, router).await.expect("fake Owner");
    });
    let base = url::Url::parse(&format!("http://{address}/")).expect("fake URL");

    let run = |seed: u8| {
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
        let client = OwnerApi::for_fake_http(base.clone(), Duration::from_secs(2)).expect("client");
        let config = supervised_restart_test_config(temporary.path());
        let clock = controlled_cadence_clock();
        let seam = Arc::new(SupervisedCollectorTestSeam::default());
        let control = seam.control_cadence(&clock);
        {
            let calls = Arc::clone(&wire.calls);
            seam.set_requests_probe(Arc::new(move || calls.load(Ordering::SeqCst)));
        }
        let (ready_tx, ready_rx) = oneshot::channel();
        let (shutdown_tx, shutdown_rx) = oneshot::channel::<()>();
        let task_store = store.clone();
        let task = tokio::spawn(SUPERVISED_COLLECTOR_TEST_SEAM.scope(seam, async move {
            run_supervised_with_access(
                &task_store,
                &config,
                supervised_restart_test_cadence(),
                client,
                auth,
                "ws://127.0.0.1:9/streaming/".to_owned(),
                CursorKey::from_bytes([seed; 32]),
                Some(ready_tx),
                RunWriteGuard::for_run(None),
                async move {
                    let _ = shutdown_rx.await;
                },
            )
            .await
        }));
        (task, control, clock, ready_rx, shutdown_tx)
    };
    let step_bound = 4 * CONTROL_SETTINGS_REFRESH;

    let (mut task, control, clock, ready_rx, shutdown_tx) = run(0xE1);
    let _cursor = wait_for_supervised_signal_or_abort("first readiness", &mut task, ready_rx).await;
    warm_up_the_controlled_loop_within(&control, clock.mono_now(), step_bound, |tick| {
        tick.account == "owner_api_refused"
    })
    .await;
    assert_eq!(wire.calls.load(Ordering::SeqCst), 1, "one list");
    shutdown_tx.send(()).expect("first shutdown");
    join_supervised_restart_task("first join", &mut task)
        .await
        .expect("first result");

    wire.status.store(200, Ordering::SeqCst);
    let tokens = token_calls.load(Ordering::SeqCst);
    let (mut task, control, clock, ready_rx, shutdown_tx) = run(0xE2);
    let _cursor = wait_for_supervised_signal_or_abort("restart readiness", &mut task, ready_rx).await;
    let started = clock.mono_now();
    let first = warm_up_the_controlled_loop_within(&control, started, step_bound, |_| true).await;
    assert_eq!(first.account, "owner_api_refused", "restored at once");
    // The ten minutes count from the refusal, moments before this run.
    let early = Duration::from_secs(8 * 60);
    step_the_controlled_loop_to_a_tick_within(&control, started, early + step_bound, |_| {
        clock.mono_now() >= started + early
    })
    .await;
    assert_eq!(wire.calls.load(Ordering::SeqCst), 1, "nothing before ten minutes");
    let resumed = step_the_controlled_loop_to_a_tick_within(
        &control,
        started,
        Duration::from_secs(15 * 60) + step_bound,
        |tick| tick.account == "collecting",
    )
    .await;
    assert_eq!(resumed.account, "collecting");
    assert_eq!(wire.calls.load(Ordering::SeqCst), 2, "one list, which resumed");
    assert_eq!(token_calls.load(Ordering::SeqCst), tokens, "no token request");
    shutdown_tx.send(()).expect("second shutdown");
    join_supervised_restart_task("second join", &mut task)
        .await
        .expect("second result");
    server.abort();
}
