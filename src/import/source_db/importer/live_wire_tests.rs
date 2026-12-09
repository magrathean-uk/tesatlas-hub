// SPDX-License-Identifier: AGPL-3.0-only

// H3b: the whole live path against the disposable two-car PostgreSQL fixture
// with the scale history: a drive appended in the recorder reaches a waiting
// App as one small signed changed set, with no rebuild and an unchanged head.
//
// Hops, in order: commit -> probe sees it -> read model refresh -> live
// overlay catch-up (positions read back, step built and signed) -> change
// feed -> wait route woken -> changes-since resolves the step -> the App's
// verifier accepts it. The HTTP layer in front of `resolve` is covered by the
// server tests.

/// `ViewFixture::trial_sql` with ids above everything the fixture holds, as a
/// recorder's ascending ids are (an id inside the head's range is an edit of a
/// head root, which the overlay folds instead of publishing).
fn live_trial_sql(trial: i64, positions: i64) -> String {
    let drive = 3_000_000 + trial;
    let process = 3_100_000 + trial;
    let first = 300_000_000 + trial * 10_000;
    let last = first + positions - 1;
    let minute = trial % 50;
    format!(
        "INSERT INTO public.drives (id, car_id, start_date, start_km) VALUES ({drive}, 101, '2026-12-02 10:{minute:02}:00', 200.0);
         INSERT INTO public.positions (id, car_id, drive_id, date, latitude, longitude, odometer)
            SELECT {first} + g, 101, {drive}, timestamp '2026-12-02 10:{minute:02}:00' + g * interval '1 second',
                   -38.0 + g * 0.00001, -15.0, 200.0 + g * 0.001
              FROM generate_series(0, {positions} - 1) AS g;
         UPDATE public.drives SET end_date = '2026-12-02 11:{minute:02}:00', start_position_id = {first},
                end_position_id = {last}, end_km = 230.0, distance = 30.0, duration_min = 60
          WHERE id = {drive};
         INSERT INTO public.charging_processes (id, car_id, position_id, start_date, end_date, charge_energy_added, duration_min)
            VALUES ({process}, 101, {last}, '2026-12-02 11:{minute:02}:30', '2026-12-02 12:{minute:02}:30', 9.0, 60);
         INSERT INTO public.charges (id, charging_process_id, date, battery_level, charge_energy_added, charger_power, ideal_battery_range_km)
            VALUES ({first}, {process}, '2026-12-02 11:{minute:02}:30', 40, 0.0, 11, 150.0),
                   ({first} + 1, {process}, '2026-12-02 12:{minute:02}:30', 60, 9.0, 0, 250.0)"
    )
}

struct WireTimes {
    probe: std::time::Duration,
    refresh: std::time::Duration,
    overlay: std::time::Duration,
    feed_to_waiter: std::time::Duration,
    resolve: std::time::Duration,
    verify: std::time::Duration,
    total: std::time::Duration,
    steps: u32,
    bytes: u64,
}

fn median_and_max(values: &mut [std::time::Duration]) -> (std::time::Duration, std::time::Duration) {
    values.sort();
    (values[values.len() / 2], values[values.len() - 1])
}

/// The steps the App takes from `app_live` until the Hub says no-op: each is
/// verified like the App does. Returns the new live sequence, the number of
/// steps and the compressed bytes served.
fn app_follows_steps(
    overlay: &crate::runtime::live_overlay::LiveOverlay,
    head: &crate::sync::physical_live::LiveHeadIdentity,
    vehicle: Uuid,
    key: &CursorKey,
    mut app_live: u64,
) -> (u64, u32, u64, std::time::Duration, std::time::Duration) {
    use crate::{
        runtime::live_overlay::{BaseQuery, LiveAnswer},
        sync::physical_live::tests::{AppExpectation, PackFile, verify_receipt_like_app},
    };
    let (mut steps, mut bytes) = (0_u32, 0_u64);
    let (mut resolving, mut verifying) = (std::time::Duration::ZERO, std::time::Duration::ZERO);
    loop {
        let started = std::time::Instant::now();
        let answer = overlay
            .resolve(&BaseQuery {
                vehicle_id: vehicle,
                base_receipt_id: &head.receipt_id,
                base_manifest_id: &head.manifest_id,
                base_manifest_sha256: &head.manifest_sha256,
                base_sequence: head.sequence,
                base_live_sequence: app_live,
                current: head,
            })
            .expect("resolve");
        resolving += started.elapsed();
        match answer {
            LiveAnswer::NoOp { live_sequence } => {
                assert_eq!(live_sequence, app_live, "a no-op reports the App's own position");
                return (app_live, steps, bytes, resolving, verifying);
            }
            LiveAnswer::Step(entry) => {
                assert_eq!(entry.live_sequence, app_live + 1, "steps advance by one");
                let started = std::time::Instant::now();
                let packs: Vec<PackFile> = entry
                    .packs
                    .iter()
                    .map(|pack| {
                        let digest = pack.sha256.parse().expect("pack digest");
                        let (_, stored) = overlay.pack(digest).expect("pack lookup").expect("a journal pack is served");
                        bytes += stored.compressed_bytes;
                        PackFile {
                            path: stored.path,
                            sha256: pack.sha256.clone(),
                            uncompressed_bytes: pack.uncompressed_bytes,
                            ordinal: pack.ordinal,
                        }
                    })
                    .collect();
                let expect = AppExpectation { key, target_raw_sha256: &head.target_raw_sha256, selected_car_id: 101 };
                verify_receipt_like_app(&entry.receipt_json, &packs, &expect)
                    .unwrap_or_else(|error| panic!("the App's verifier refused live step {}: {error}", entry.live_sequence));
                verifying += started.elapsed();
                steps += 1;
                app_live = entry.live_sequence;
            }
            other => panic!("unexpected answer while following the journal: {other:?}"),
        }
    }
}

async fn live_wire_run(name: &str, interval: std::time::Duration, trials: i64) -> Vec<WireTimes> {
    use crate::{
        api::server::live_wait,
        runtime::{
            broken_drive_repair::MaintenanceExclusion,
            history_refresh::{HistoryRefresh, HistoryRefreshOutcome, HistoryRefreshTurn, Probing, RefreshMode, TailWatcher},
            live_overlay::{CatchUp, LiveOverlay, RecorderRoutes, head_identity},
        },
        sync::manifest_signing::ManifestSigning,
    };
    let fixture = std::sync::Arc::new(view_fixture(name).await);
    let overlay_dir = tempfile::tempdir().expect("overlay dir");
    let overlay = LiveOverlay::open(overlay_dir.path()).expect("overlay");
    let routes = std::sync::Arc::new(RecorderRoutes::new(
        fixture.source.clone(),
        fixture.password.clone(),
        101,
        view_refresh_limits(),
    ));
    let now_ms = || i64::try_from(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis()).unwrap();

    // The App holds the served head at live sequence 0.
    let admission = fixture
        .store
        .pending_physical_v3_control_admission_for_vehicle(fixture.vehicle)
        .expect("admission")
        .expect("a published head");
    let signing = ManifestSigning::from_cursor_key(&fixture.cursor_key);
    let head = head_identity(&signing, &admission).expect("head identity");
    let first = overlay
        .catch_up(&fixture.store, &fixture.cursor_key, fixture.vehicle, routes.as_ref(), now_ms())
        .await
        .expect("the first catch-up binds the head");
    assert!(matches!(first, CatchUp::Serving { steps: 0, .. }), "a fresh head has nothing above it: {first:?}");
    let mut app_live = 0_u64;

    let probing = Probing {
        probe: TailWatcher::new(fixture.source.clone(), fixture.password.clone(), 101, view_refresh_limits()),
        interval,
        sweep_interval: std::time::Duration::from_secs(6 * 3_600),
        vehicle_id: fixture.vehicle,
        verified: Box::new(|| {}),
    };
    type Stamp = (std::time::Instant, std::time::Duration, std::time::Duration, std::time::Instant);
    let stamps = std::sync::Arc::new(std::sync::Mutex::new(Vec::<Stamp>::new()));
    let (attempt_fixture, attempt_overlay, attempt_routes, attempt_stamps) = (
        std::sync::Arc::clone(&fixture),
        overlay.clone(),
        std::sync::Arc::clone(&routes),
        std::sync::Arc::clone(&stamps),
    );
    let runner = HistoryRefresh::start_probing(MaintenanceExclusion::default(), probing, move |_, mode| {
        let (fixture, overlay, routes, stamps) = (
            std::sync::Arc::clone(&attempt_fixture),
            attempt_overlay.clone(),
            std::sync::Arc::clone(&attempt_routes),
            std::sync::Arc::clone(&attempt_stamps),
        );
        async move {
            let scope = match mode {
                RefreshMode::Sweep => HistoryRefreshScope::Full,
                RefreshMode::Tail => HistoryRefreshScope::Tail,
                RefreshMode::Recent => HistoryRefreshScope::Recent,
            };
            let started = std::time::Instant::now();
            let result = fixture.scoped_first(scope).await;
            let refreshed = started.elapsed();
            let changed = matches!(&result, Some((report, _)) if !report.skipped);
            let before_overlay = std::time::Instant::now();
            let carried = overlay
                .catch_up(&fixture.store, &fixture.cursor_key, fixture.vehicle, routes.as_ref(), now_ms())
                .await
                .expect("catch-up");
            if changed && !matches!(carried, CatchUp::Serving { .. }) {
                eprintln!("the overlay does not carry the append: {carried:?}");
            }
            stamps.lock().unwrap().push((started, refreshed, before_overlay.elapsed(), std::time::Instant::now()));
            HistoryRefreshTurn {
                outcome: if result.is_some() { HistoryRefreshOutcome::Current } else { HistoryRefreshOutcome::NeedsAttention },
                retry_after: None,
                changed,
                unexplained_edit: false,
            }
        }
    });
    live_wait::forward_change_feed(runner.change_feed(), fixture.vehicle);
    let mut waiter = live_wait::process().subscribe(fixture.vehicle);
    tokio::time::sleep(std::time::Duration::from_secs(3)).await;

    let mut times = Vec::new();
    for trial in 0..trials {
        tokio::time::sleep(std::time::Duration::from_millis(437 * (trial as u64 % 11))).await;
        waiter.borrow_and_update();
        let seen = stamps.lock().unwrap().len();
        fixture.change("trial", &live_trial_sql(trial, 3_000)).await;
        let committed = std::time::Instant::now();
        tokio::time::timeout(interval * 3 + std::time::Duration::from_secs(30), waiter.changed())
            .await
            .expect("the wait route is woken")
            .expect("wait channel open");
        let woken = std::time::Instant::now();
        let (started, refreshed, overlay_time, ended) = stamps.lock().unwrap()[seen..]
            .iter()
            .copied()
            .find(|(_, _, overlay_time, _)| *overlay_time > std::time::Duration::ZERO)
            .expect("an attempt ran");
        let (live, steps, bytes, resolving, verifying) =
            app_follows_steps(&overlay, &head, fixture.vehicle, &fixture.cursor_key, app_live);
        assert!(steps >= 1, "trial {trial}: the waiting App gets a changed set");
        assert!(bytes < 300 * 1024, "trial {trial}: {bytes} bytes served for one drive of 3,000 positions");
        app_live = live;
        let total = committed.elapsed();
        let time = WireTimes {
            probe: started.saturating_duration_since(committed),
            refresh: refreshed,
            overlay: overlay_time,
            feed_to_waiter: woken.saturating_duration_since(ended),
            resolve: resolving,
            verify: verifying,
            total,
            steps,
            bytes,
        };
        eprintln!(
            "trial {trial}: total {:.2} s (probe {:.2}, refresh {:.2}, overlay {:.2}, feed->waiter {:.3}, resolve {:.3}, verify {:.2}) steps {} bytes {}",
            time.total.as_secs_f64(), time.probe.as_secs_f64(), time.refresh.as_secs_f64(), time.overlay.as_secs_f64(),
            time.feed_to_waiter.as_secs_f64(), time.resolve.as_secs_f64(), time.verify.as_secs_f64(), time.steps, time.bytes
        );
        times.push(time);
    }
    runner.request_stop();

    // The head did not move and nothing was rebuilt.
    let after = fixture
        .store
        .pending_physical_v3_control_admission_for_vehicle(fixture.vehicle)
        .expect("admission")
        .expect("head");
    assert_eq!((after.receipt_id.as_str(), after.head_sequence), (head.receipt_id.as_str(), head.sequence), "the head is unchanged");
    assert!(app_live >= trials as u64, "every trial advanced the live sequence: {app_live}");

    // Restart mid-journal: the sequence is monotonic and the journal is served.
    tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    let reopened = LiveOverlay::open(overlay_dir.path()).expect("reopen");
    let carried = reopened
        .catch_up(&fixture.store, &fixture.cursor_key, fixture.vehicle, routes.as_ref(), now_ms())
        .await
        .expect("catch-up after the restart");
    assert!(matches!(carried, CatchUp::Serving { steps: 0, live_sequence } if live_sequence == app_live), "{carried:?}");
    let (replayed, steps, _, _, _) = app_follows_steps(&reopened, &head, fixture.vehicle, &fixture.cursor_key, app_live - 1);
    assert_eq!((replayed, steps), (app_live, 1), "the last journal step survives the restart");
    fixture.change("after restart", &live_trial_sql(trials, 3_000)).await;
    fixture.scoped_first(HistoryRefreshScope::Tail).await.expect("refresh after the restart");
    let carried = reopened
        .catch_up(&fixture.store, &fixture.cursor_key, fixture.vehicle, routes.as_ref(), now_ms())
        .await
        .expect("catch-up after the restart");
    let CatchUp::Serving { live_sequence, steps, .. } = carried else { panic!("{carried:?}") };
    assert!(steps >= 1 && live_sequence > app_live, "the sequence stays monotonic: {live_sequence} after {app_live}");
    let (followed, ..) = app_follows_steps(&reopened, &head, fixture.vehicle, &fixture.cursor_key, app_live);
    assert_eq!(followed, live_sequence);
    times
}

fn report_wire(label: &str, times: &mut [WireTimes], interval: std::time::Duration) {
    let (total_median, total_max) = median_and_max(&mut times.iter().map(|time| time.total).collect::<Vec<_>>());
    let (overlay_median, overlay_max) = median_and_max(&mut times.iter().map(|time| time.overlay).collect::<Vec<_>>());
    let (refresh_median, _) = median_and_max(&mut times.iter().map(|time| time.refresh).collect::<Vec<_>>());
    eprintln!(
        "LIVE WIRE {label}: probe interval {interval:?}, {} trials: total median {total_median:?} max {total_max:?}; overlay median {overlay_median:?} max {overlay_max:?}; refresh median {refresh_median:?}",
        times.len()
    );
    // Every hop after the probe is bounded; the probe adds at most its interval.
    assert!(times.iter().all(|time| time.total <= interval + std::time::Duration::from_secs(5)), "{label}: total latency above the interval plus 5 s");
}

#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture with the scale history"]
async fn a_closed_drive_reaches_a_waiting_app_as_one_small_changed_set_with_a_15_second_probe() {
    let interval = std::time::Duration::from_secs(15);
    let mut times = live_wire_run("live-wire-15", interval, 5).await;
    report_wire("15 s", &mut times, interval);
}

#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture with the scale history"]
async fn a_closed_drive_reaches_a_waiting_app_as_one_small_changed_set_with_a_2_second_probe() {
    let interval = std::time::Duration::from_secs(2);
    let mut times = live_wire_run("live-wire-2", interval, 8).await;
    report_wire("2 s", &mut times, interval);
}
