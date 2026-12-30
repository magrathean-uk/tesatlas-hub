// SPDX-License-Identifier: AGPL-3.0-only

// The whole live path against the disposable two-car PostgreSQL fixture
// with the sparse scale history: a drive appended in the recorder reaches a waiting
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
    let head = head_identity(&signing, &admission, &fixture.store).expect("head identity");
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
#[ignore = "needs the disposable two-car PostgreSQL fixture with the sparse scale history"]
async fn a_closed_drive_reaches_a_waiting_app_as_one_small_changed_set_with_a_15_second_probe() {
    let interval = std::time::Duration::from_secs(15);
    let mut times = live_wire_run("live-wire-15", interval, 5).await;
    report_wire("15 s", &mut times, interval);
}

#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture with the sparse scale history"]
async fn a_closed_drive_reaches_a_waiting_app_as_one_small_changed_set_with_a_2_second_probe() {
    let interval = std::time::Duration::from_secs(2);
    let mut times = live_wire_run("live-wire-2", interval, 8).await;
    report_wire("2 s", &mut times, interval);
}


// Review fix: a drive or charge already published live follows the
// recorder's later edits of its positions and samples (an elevation back-fill
// after the close), and a live session deleted in the recorder reaches the App
// as a fold into a head without it.

/// One refresh of `scope`, then one overlay catch-up, as a refresh turn runs them.
async fn live_turn(
    fixture: &ViewFixture,
    overlay: &crate::runtime::live_overlay::LiveOverlay,
    routes: &crate::runtime::live_overlay::RecorderRoutes,
    scope: HistoryRefreshScope,
) -> crate::runtime::live_overlay::CatchUp {
    Box::pin(fixture.scoped_first(scope)).await;
    let now_ms = i64::try_from(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis()).unwrap();
    overlay
        .catch_up(&fixture.store, &fixture.cursor_key, fixture.vehicle, routes, now_ms)
        .await
        .expect("catch-up")
}

/// The overlay's head and its identity, bound by a first catch-up.
async fn bind_live_head(
    fixture: &ViewFixture,
    overlay: &crate::runtime::live_overlay::LiveOverlay,
    routes: &crate::runtime::live_overlay::RecorderRoutes,
) -> crate::sync::physical_live::LiveHeadIdentity {
    use crate::{runtime::live_overlay::{CatchUp, head_identity}, sync::manifest_signing::ManifestSigning};
    let admission = fixture
        .store
        .pending_physical_v3_control_admission_for_vehicle(fixture.vehicle)
        .expect("admission")
        .expect("a published head");
    let head = head_identity(&ManifestSigning::from_cursor_key(&fixture.cursor_key), &admission, &fixture.store).expect("head identity");
    let first = Box::pin(live_turn(fixture, overlay, routes, HistoryRefreshScope::Tail)).await;
    assert!(matches!(first, CatchUp::Serving { steps: 0, .. }), "a fresh head has nothing above it: {first:?}");
    head
}

/// (id, row digest) of the rows of `table` whose `parent` column is `parent_id`.
fn live_children(
    rows: &[crate::sync::physical_live::LiveRow],
    table: &str,
    parent: &str,
    parent_id: i64,
) -> std::collections::BTreeMap<i64, [u8; 32]> {
    rows.iter()
        .filter(|row| row.table == table && row.int(parent) == Some(parent_id))
        .map(|row| (row.id, row.digest()))
        .collect()
}

/// The rows of `table` under `parent_id` in the head a fresh full import of
/// the recorder publishes.
async fn fresh_publication_children(fixture: &ViewFixture, table: &'static str, parent: &str, parent_id: i64) -> std::collections::BTreeMap<i64, [u8; 32]> {
    let (_root, fresh, fresh_vehicle) =
        Box::pin(import_view_store(&fixture.source, &fixture.password, &fixture.cursor_key, &fixture.request)).await;
    let admission = fresh
        .pending_physical_v3_control_admission_for_vehicle(fresh_vehicle)
        .expect("admission")
        .expect("the fresh import published a head");
    let binding = crate::hub_pack::ProjectionBinding {
        installation_id: admission.installation_id,
        account_id: admission.account_id,
        vehicle_id: admission.vehicle_id,
        generation: admission.manifest.generation,
        selected_car_id: admission.selected_car_id,
    };
    let rows = crate::sync::physical_live::head_table_rows(&admission.manifest, &binding, fresh.packs_dir(), table)
        .expect("fresh head rows");
    live_children(&rows, table, parent, parent_id)
}

/// A drive that starts and ends at an address first seen after the head,
/// and a charge at a position of its own (no drive), with microsecond
/// timestamps: the shapes a recorder writes that a conversion from the read
/// model cannot reproduce.
fn live_exact_trial_sql() -> String {
    let (drive, process, address, first) = (3_000_000, 3_100_000, 3_200_000, 300_000_000_i64);
    let parked = first + 5_000;
    format!(
        "INSERT INTO public.addresses (id, display_name, name, latitude, longitude, inserted_at, updated_at)
            VALUES ({address}, 'Live Street 1, Live Town, Live County', 'Live Street', -38.05, -15.0,
                    '2026-12-02 12:00:00.654321', '2026-12-02 12:00:00.654321');
         INSERT INTO public.drives (id, car_id, start_date, start_km, start_address_id)
            VALUES ({drive}, 101, '2026-12-02 10:00:00.250001', 200.0, {address});
         INSERT INTO public.positions (id, car_id, drive_id, date, latitude, longitude, odometer)
            SELECT {first} + g, 101, {drive}, timestamp '2026-12-02 10:00:00.123456' + g * interval '1 second',
                   -38.0 + g * 0.00001, -15.0, 200.0 + g * 0.001
              FROM generate_series(0, 499) AS g;
         UPDATE public.drives SET end_date = '2026-12-02 11:00:00.750001', start_position_id = {first},
                end_position_id = {first} + 499, end_address_id = {address}, end_km = 230.0, distance = 30.0,
                duration_min = 60
          WHERE id = {drive};
         INSERT INTO public.positions (id, car_id, drive_id, date, latitude, longitude, odometer, battery_level)
            VALUES ({parked}, 101, NULL, '2026-12-02 11:00:30.987654', -38.05, -15.0, 230.0, 40);
         INSERT INTO public.charging_processes (id, car_id, position_id, address_id, start_date, end_date,
                charge_energy_added, duration_min)
            VALUES ({process}, 101, {parked}, {address}, '2026-12-02 11:00:30.987654', '2026-12-02 12:00:30.500001',
                    9.0, 60);
         INSERT INTO public.charges (id, charging_process_id, date, battery_level, charge_energy_added, charger_power,
                ideal_battery_range_km)
            VALUES ({first}, {process}, '2026-12-02 11:00:30.987654', 40, 0.0, 11, 150.0),
                   ({first} + 1, {process}, '2026-12-02 12:00:30.500001', 60, 9.0, 0, 250.0)"
    )
}

/// Without a head-only reader, this result books at most one new head a day.
fn assert_books_a_daily_head(carried: crate::runtime::live_overlay::CatchUp) {
    use crate::runtime::history_rebuild::{PackCatchUp, pack_catch_up};
    assert_eq!(pack_catch_up(carried.overlay_state(), false), PackCatchUp::PublishHeadDaily, "{carried:?}");
}

/// (table, id) to row digest of the tables a live session touches, in the
/// head a fresh full import of the recorder publishes.
async fn fresh_publication_rows(fixture: &ViewFixture) -> std::collections::BTreeMap<(String, i64), [u8; 32]> {
    let (_root, fresh, fresh_vehicle) =
        Box::pin(import_view_store(&fixture.source, &fixture.password, &fixture.cursor_key, &fixture.request)).await;
    let admission = fresh
        .pending_physical_v3_control_admission_for_vehicle(fresh_vehicle)
        .expect("admission")
        .expect("the fresh import published a head");
    let binding = crate::hub_pack::ProjectionBinding {
        installation_id: admission.installation_id,
        account_id: admission.account_id,
        vehicle_id: admission.vehicle_id,
        generation: admission.manifest.generation,
        selected_car_id: admission.selected_car_id,
    };
    let mut rows = std::collections::BTreeMap::new();
    for table in ["drives", "positions", "charging_processes", "charges", "addresses", "geofences"] {
        for row in crate::sync::physical_live::head_table_rows(&admission.manifest, &binding, fresh.packs_dir(), table)
            .expect("fresh head rows")
        {
            rows.insert((table.to_owned(), row.id), row.digest());
        }
    }
    rows
}

/// Every live row of the overlay is, byte for byte, the row with the same
/// table and id that a full publication of the same recorder carries.
fn assert_live_rows_equal_a_full_publication(
    live: &[crate::sync::physical_live::LiveRow],
    fresh: &std::collections::BTreeMap<(String, i64), [u8; 32]>,
    stage: &str,
) {
    for row in live {
        let full = fresh.get(&(row.table.to_owned(), row.id));
        assert!(full.is_some(), "{stage}: live {} {} is not in a full publication", row.table, row.id);
        assert_eq!(full, Some(&row.digest()), "{stage}: live {} {} differs from a full publication", row.table, row.id);
    }
}

/// Review H-3: a live charge at a position of its own, a drive and charge at
/// an address first seen after the head, and microsecond timestamps reach the
/// App as the very rows a full publication carries (real position and address
/// ids, every column, no synthetic row); an edit of the charge's position is
/// published as that position.
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture with the sparse scale history"]
async fn live_rows_equal_a_full_publication_for_a_parked_charge_a_new_address_and_microseconds() {
    use crate::runtime::live_overlay::{CatchUp, LiveOverlay, RecorderRoutes};
    let fixture = Box::pin(view_fixture("live-exact")).await;
    let overlay_dir = tempfile::tempdir().expect("overlay dir");
    let overlay = LiveOverlay::open(overlay_dir.path()).expect("overlay");
    let routes = RecorderRoutes::new(fixture.source.clone(), fixture.password.clone(), 101, view_refresh_limits());
    let head = Box::pin(bind_live_head(&fixture, &overlay, &routes)).await;
    let (process, address, parked) = (3_100_000_i64, 3_200_000_i64, 300_005_000_i64);

    fixture.change("append", &live_exact_trial_sql()).await;
    let carried = Box::pin(live_turn(&fixture, &overlay, &routes, HistoryRefreshScope::Tail)).await;
    assert!(matches!(carried, CatchUp::Serving { steps, .. } if steps >= 1), "{carried:?}");
    let (app_live, steps, ..) = app_follows_steps(&overlay, &head, fixture.vehicle, &fixture.cursor_key, 0);
    assert!(steps >= 1);
    let live = overlay.live_rows(fixture.vehicle);
    let find = |rows: &[crate::sync::physical_live::LiveRow], table: &str, id: i64| {
        rows.iter().find(|row| row.table == table && row.id == id).cloned()
    };
    let charge = find(&live, "charging_processes", process).expect("the live charge");
    assert_eq!(charge.int("position_id"), Some(parked), "the charge names the recorder's position");
    assert_eq!(charge.int("address_id"), Some(address), "the charge names the recorder's address");
    assert!(find(&live, "positions", parked).is_some(), "the charge's own position is published");
    assert!(find(&live, "addresses", address).is_some(), "the new address is published under its recorder id");
    assert!(
        !live.iter().any(|row| row.table == "positions" && row.id >= crate::sync::physical_live::SYNTH_POSITION_ID_BASE),
        "no synthetic position"
    );
    assert_live_rows_equal_a_full_publication(&live, &Box::pin(fresh_publication_rows(&fixture)).await, "after the append");

    // The charge's position is edited in the recorder.
    fixture
        .change("parked position edit", &format!("UPDATE public.positions SET latitude = -38.06, longitude = -15.01 WHERE id = {parked}"))
        .await;
    let carried = Box::pin(live_turn(&fixture, &overlay, &routes, HistoryRefreshScope::Full)).await;
    assert!(matches!(carried, CatchUp::ServingSessions { steps, .. } if steps >= 1), "the edited position is published: {carried:?}");
    assert_books_a_daily_head(carried);
    let (app_live, steps, ..) = app_follows_steps(&overlay, &head, fixture.vehicle, &fixture.cursor_key, app_live);
    assert!(steps >= 1);
    let live = overlay.live_rows(fixture.vehicle);
    assert_eq!(find(&live, "positions", parked).and_then(|row| row.int("latitude_e6")), Some(-38_060_000));
    assert_live_rows_equal_a_full_publication(&live, &Box::pin(fresh_publication_rows(&fixture)).await, "after the edit");
    let carried = Box::pin(live_turn(&fixture, &overlay, &routes, HistoryRefreshScope::Tail)).await;
    assert!(matches!(carried, CatchUp::ServingSessions { steps: 0, live_sequence } if live_sequence == app_live), "{carried:?}");
    assert_books_a_daily_head(carried);
}

/// Exact rows read after `sql` runs in the recorder: a change that lands
/// between the view's commit and the overlay's exact snapshot.
struct ChangedBeforeExactRead<'a> {
    fixture: &'a ViewFixture,
    routes: &'a crate::runtime::live_overlay::RecorderRoutes,
    sql: String,
}

impl crate::runtime::live_overlay::RouteSource for ChangedBeforeExactRead<'_> {
    async fn sessions(&self, drive_ids: Vec<i64>, charge_ids: Vec<i64>) -> Result<crate::source_db_reader::LiveSessionRows, String> {
        self.fixture.change("between the view and the exact read", &self.sql).await;
        self.routes.sessions(drive_ids, charge_ids).await
    }
}

/// Review H-3, second round. (1) A standalone position the head holds is
/// edited and a new charge names it; a new charge names a standalone position
/// whose ID is below the head's highest but which the head never held (an
/// out-of-order commit). Both positions reach the App with their charges, as
/// a full publication carries them. (2) A sample is deleted after the view
/// commits and before the overlay's exact read: it is not signed.
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture with the sparse scale history"]
async fn charges_at_head_range_positions_and_a_sample_deleted_before_the_exact_read_equal_a_full_publication() {
    use crate::runtime::live_overlay::{CatchUp, LiveOverlay, RecorderRoutes};
    let fixture = Box::pin(view_fixture("live-head-position")).await;
    let (edited, unheld) = (100_000_i64, 100_001_i64);
    fixture
        .change(
            "a standalone position before the head",
            &format!(
                "INSERT INTO public.positions (id, car_id, drive_id, date, latitude, longitude, odometer, battery_level)
                    VALUES ({edited}, 101, NULL, '2026-12-01 13:00:30.987654', -38.03, -15.0, 130.0, 50)"
            ),
        )
        .await;
    Box::pin(import_selected_history_snapshot_from_postgres_with_schema_22_and_progress(
        &fixture.store, &fixture.source, &fixture.password, &fixture.cursor_key, &fixture.request, view_import_limits(),
        Default::default(),
    ))
    .await
    .expect("a head with the standalone position");
    let overlay_dir = tempfile::tempdir().expect("overlay dir");
    let overlay = LiveOverlay::open(overlay_dir.path()).expect("overlay");
    let routes = RecorderRoutes::new(fixture.source.clone(), fixture.password.clone(), 101, view_refresh_limits());
    let head = Box::pin(bind_live_head(&fixture, &overlay, &routes)).await;
    {
        let admission = fixture
            .store
            .pending_physical_v3_control_admission_for_vehicle(fixture.vehicle)
            .expect("admission")
            .expect("head");
        let binding = crate::hub_pack::ProjectionBinding {
            installation_id: admission.installation_id,
            account_id: admission.account_id,
            vehicle_id: admission.vehicle_id,
            generation: admission.manifest.generation,
            selected_car_id: admission.selected_car_id,
        };
        let positions: std::collections::BTreeSet<i64> =
            crate::sync::physical_live::head_table_rows(&admission.manifest, &binding, fixture.store.packs_dir(), "positions")
                .expect("head rows")
                .into_iter()
                .map(|row| row.id)
                .collect();
        assert!(positions.contains(&edited), "the head holds the standalone position");
        assert!(!positions.contains(&unheld), "the head does not hold the later one");
        assert!(positions.last().is_some_and(|top| *top > unheld), "both IDs are below the head's highest");
    }

    // (1) The head's position is edited and a new charge names it; another
    // new charge names a position below the head's highest ID.
    let (first_process, second_process) = (3_100_000_i64, 3_100_001_i64);
    fixture
        .change(
            "charges at head-range positions",
            &format!(
                "UPDATE public.positions SET latitude = -38.07, longitude = -15.02 WHERE id = {edited};
                 INSERT INTO public.positions (id, car_id, drive_id, date, latitude, longitude, odometer, battery_level)
                    VALUES ({unheld}, 101, NULL, '2026-12-02 14:00:30.123456', -38.08, -15.03, 131.0, 45);
                 INSERT INTO public.charging_processes (id, car_id, position_id, start_date, end_date,
                        charge_energy_added, duration_min)
                    VALUES ({first_process}, 101, {edited}, '2026-12-02 13:00:30.987654', '2026-12-02 13:30:30.500001', 5.0, 30),
                           ({second_process}, 101, {unheld}, '2026-12-02 14:00:30.123456', '2026-12-02 14:30:30.250001', 6.0, 30);
                 INSERT INTO public.charges (id, charging_process_id, date, battery_level, charge_energy_added, charger_power,
                        ideal_battery_range_km)
                    VALUES (300100000, {first_process}, '2026-12-02 13:00:30.987654', 50, 0.0, 11, 150.0),
                           (300100001, {first_process}, '2026-12-02 13:30:30.500001', 60, 5.0, 0, 200.0),
                           (300100002, {second_process}, '2026-12-02 14:00:30.123456', 45, 0.0, 11, 140.0),
                           (300100003, {second_process}, '2026-12-02 14:30:30.250001', 58, 6.0, 0, 210.0)"
            ),
        )
        .await;
    let carried = Box::pin(live_turn(&fixture, &overlay, &routes, HistoryRefreshScope::Tail)).await;
    assert!(matches!(carried, CatchUp::Serving { steps, .. } if steps >= 1), "{carried:?}");
    let (app_live, steps, ..) = app_follows_steps(&overlay, &head, fixture.vehicle, &fixture.cursor_key, 0);
    assert!(steps >= 1);
    let live = overlay.live_rows(fixture.vehicle);
    let find = |rows: &[crate::sync::physical_live::LiveRow], table: &str, id: i64| {
        rows.iter().find(|row| row.table == table && row.id == id).cloned()
    };
    assert_eq!(find(&live, "charging_processes", first_process).and_then(|row| row.int("position_id")), Some(edited));
    assert_eq!(
        find(&live, "positions", edited).and_then(|row| row.int("latitude_e6")),
        Some(-38_070_000),
        "the edited head position is sent with the charge that names it"
    );
    assert!(find(&live, "positions", unheld).is_some(), "the position the head never held is sent with its charge");
    assert_live_rows_equal_a_full_publication(&live, &Box::pin(fresh_publication_rows(&fixture)).await, "head-range positions");

    // (2) A new charge whose middle sample goes between the view's commit and
    // the exact read.
    let (third_process, parked, gone) = (3_100_002_i64, 300_200_000_i64, 300_100_005_i64);
    fixture
        .change(
            "a charge with three samples",
            &format!(
                "INSERT INTO public.positions (id, car_id, drive_id, date, latitude, longitude, odometer, battery_level)
                    VALUES ({parked}, 101, NULL, '2026-12-02 16:00:30.111111', -38.09, -15.04, 132.0, 40);
                 INSERT INTO public.charging_processes (id, car_id, position_id, start_date, end_date,
                        charge_energy_added, duration_min)
                    VALUES ({third_process}, 101, {parked}, '2026-12-02 16:00:30.111111', '2026-12-02 17:00:30.999999', 9.0, 60);
                 INSERT INTO public.charges (id, charging_process_id, date, battery_level, charge_energy_added, charger_power,
                        ideal_battery_range_km)
                    VALUES (300100004, {third_process}, '2026-12-02 16:00:30.111111', 40, 0.0, 11, 140.0),
                           ({gone}, {third_process}, '2026-12-02 16:30:30.333333', 50, 4.5, 11, 180.0),
                           (300100006, {third_process}, '2026-12-02 17:00:30.999999', 60, 9.0, 0, 220.0)"
            ),
        )
        .await;
    Box::pin(fixture.scoped_first(HistoryRefreshScope::Tail)).await;
    let deleting = ChangedBeforeExactRead { fixture: &fixture, routes: &routes, sql: format!("DELETE FROM public.charges WHERE id = {gone}") };
    let now_ms = i64::try_from(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis()).unwrap();
    let carried = overlay
        .catch_up(&fixture.store, &fixture.cursor_key, fixture.vehicle, &deleting, now_ms)
        .await
        .expect("catch-up");
    assert!(matches!(carried, CatchUp::Serving { steps, .. } if steps >= 1), "{carried:?}");
    let (_, steps, ..) = app_follows_steps(&overlay, &head, fixture.vehicle, &fixture.cursor_key, app_live);
    assert!(steps >= 1);
    let live = overlay.live_rows(fixture.vehicle);
    assert!(find(&live, "charging_processes", third_process).is_some(), "the charge is published");
    assert!(find(&live, "charges", gone).is_none(), "the sample deleted before the exact read is not signed");
    assert_live_rows_equal_a_full_publication(&live, &Box::pin(fresh_publication_rows(&fixture)).await, "a sample deleted before the exact read");

    // (3) Review round 3: the sample returns, byte for byte, before the next
    // refresh. The recorder agrees with the view's checkpoint again, so the
    // view does not change; what was sent for the charge lacks the sample, so
    // the charge is sent again and the App gets it.
    let app_live = overlay.live_position(fixture.vehicle).expect("live position").expect("bound").1;
    fixture
        .change(
            "the deleted sample returns",
            &format!(
                "INSERT INTO public.charges (id, charging_process_id, date, battery_level, charge_energy_added, charger_power,
                        ideal_battery_range_km)
                    VALUES ({gone}, {third_process}, '2026-12-02 16:30:30.333333', 50, 4.5, 11, 180.0)"
            ),
        )
        .await;
    let carried = Box::pin(live_turn(&fixture, &overlay, &routes, HistoryRefreshScope::Tail)).await;
    assert!(matches!(carried, CatchUp::Serving { steps, .. } if steps >= 1), "the returned sample is published: {carried:?}");
    let (_, steps, ..) = app_follows_steps(&overlay, &head, fixture.vehicle, &fixture.cursor_key, app_live);
    assert!(steps >= 1, "the App gets a step with the returned sample");
    let live = overlay.live_rows(fixture.vehicle);
    assert!(find(&live, "charges", gone).is_some(), "the returned sample is signed");
    assert_live_rows_equal_a_full_publication(&live, &Box::pin(fresh_publication_rows(&fixture)).await, "a deleted sample that returned");
    let carried = Box::pin(live_turn(&fixture, &overlay, &routes, HistoryRefreshScope::Tail)).await;
    assert!(matches!(carried, CatchUp::Serving { steps: 0, .. }), "what was sent now matches the view: {carried:?}");
}

/// The reviewer's check: after the first step, the recorder back-fills the
/// elevation of the drive's positions and a `Recent` refresh runs. The App
/// gets the edited positions as a step (it used to get a no-op), then an
/// edited sample of the live charge, and its rows equal what a full rebuild
/// publishes, row for row.
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture with the sparse scale history"]
async fn a_live_drive_and_charge_follow_later_recorder_edits_and_equal_a_full_publication() {
    use crate::runtime::live_overlay::{CatchUp, LiveOverlay, RecorderRoutes};
    let fixture = Box::pin(view_fixture("live-edits")).await;
    let overlay_dir = tempfile::tempdir().expect("overlay dir");
    let overlay = LiveOverlay::open(overlay_dir.path()).expect("overlay");
    let routes = RecorderRoutes::new(fixture.source.clone(), fixture.password.clone(), 101, view_refresh_limits());
    let head = Box::pin(bind_live_head(&fixture, &overlay, &routes)).await;
    let (drive, process, first) = (3_000_000_i64, 3_100_000_i64, 300_000_000_i64);

    // The drive closes and is published live.
    fixture.change("append", &live_trial_sql(0, 3_000)).await;
    let carried = Box::pin(live_turn(&fixture, &overlay, &routes, HistoryRefreshScope::Tail)).await;
    assert!(matches!(carried, CatchUp::Serving { steps, .. } if steps >= 1), "{carried:?}");
    let (app_live, steps, ..) = app_follows_steps(&overlay, &head, fixture.vehicle, &fixture.cursor_key, 0);
    assert!(steps >= 1);
    // The next turn compares the drive's stored route with what was sent:
    // equal content, nothing to publish.
    let carried = Box::pin(live_turn(&fixture, &overlay, &routes, HistoryRefreshScope::Tail)).await;
    assert!(matches!(carried, CatchUp::Serving { steps: 0, .. }), "the stored route equals the recorder's: {carried:?}");
    let before = live_children(&overlay.live_rows(fixture.vehicle), "positions", "drive_id", drive);
    assert_eq!(before.len(), 3_000);

    eprintln!("stage: appended and published, live {app_live}");
    // The recorder back-fills the elevation of the closed drive's positions.
    fixture
        .change("elevation", &format!("UPDATE public.positions SET elevation = 120 WHERE drive_id = {drive} AND id % 2 = 0"))
        .await;
    let carried = Box::pin(live_turn(&fixture, &overlay, &routes, HistoryRefreshScope::Recent)).await;
    assert!(matches!(carried, CatchUp::ServingSessions { steps, .. } if steps >= 1), "the back-fill is published: {carried:?}");
    assert_books_a_daily_head(carried);
    let (app_live, steps, ..) = app_follows_steps(&overlay, &head, fixture.vehicle, &fixture.cursor_key, app_live);
    assert!(steps >= 1, "the waiting App gets the back-filled positions as a step, not a no-op");
    let after = live_children(&overlay.live_rows(fixture.vehicle), "positions", "drive_id", drive);
    let changed = after.iter().filter(|(id, digest)| before.get(id) != Some(digest)).count();
    assert_eq!((after.len(), changed), (3_000, 1_500), "every back-filled position and no other changed");

    eprintln!("stage: back-fill published, live {app_live}");
    // A sample of the live charge is edited; the charge's own row is not.
    fixture
        .change("sample edit", &format!("UPDATE public.charges SET battery_level = 41, ideal_battery_range_km = 151.0 WHERE id = {first}"))
        .await;
    let carried = Box::pin(live_turn(&fixture, &overlay, &routes, HistoryRefreshScope::Full)).await;
    assert!(matches!(carried, CatchUp::ServingSessions { steps, .. } if steps >= 1), "the edited sample is published: {carried:?}");
    assert_books_a_daily_head(carried);
    let (app_live, steps, ..) = app_follows_steps(&overlay, &head, fixture.vehicle, &fixture.cursor_key, app_live);
    assert!(steps >= 1);
    Box::pin(fixture.assert_equals_fresh_import("after the live edits")).await;

    eprintln!("stage: sample edit published, live {app_live}");
    // Row for row, the overlay's rows of the drive and charge are what a full
    // rebuild of the same recorder publishes.
    let rows = overlay.live_rows(fixture.vehicle);
    assert_eq!(
        live_children(&rows, "positions", "drive_id", drive),
        Box::pin(fresh_publication_children(&fixture, "positions", "drive_id", drive)).await,
        "positions of the live drive equal a full publication"
    );
    assert_eq!(
        live_children(&rows, "charges", "charging_process_id", process),
        Box::pin(fresh_publication_children(&fixture, "charges", "charging_process_id", process)).await,
        "samples of the live charge equal a full publication"
    );
    // And every other live row: the drive, the charge and what they name.
    assert_live_rows_equal_a_full_publication(&rows, &Box::pin(fresh_publication_rows(&fixture)).await, "after the live edits");
    // Nothing is left to publish, and the head did not move.
    let carried = Box::pin(live_turn(&fixture, &overlay, &routes, HistoryRefreshScope::Tail)).await;
    assert!(matches!(carried, CatchUp::ServingSessions { steps: 0, live_sequence } if live_sequence == app_live), "{carried:?}");
    assert_books_a_daily_head(carried);
}

/// A live drive and charge deleted in the recorder: the overlay asks for a
/// fold and keeps serving the head until it is published; the fold publishes a head without them, which
/// the App rebases to (a delete of rows it holds), and the other live drive is
/// in it.
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture with the sparse scale history"]
async fn a_live_drive_deleted_in_the_recorder_reaches_the_app_as_a_fold_without_it() {
    use crate::{
        runtime::live_overlay::{BaseQuery, CatchUp, LiveAnswer, LiveOverlay, RecorderRoutes, head_identity},
        runtime::history_rebuild::FoldCause,
        sync::manifest_signing::ManifestSigning,
    };
    let fixture = Box::pin(view_fixture("live-delete")).await;
    let overlay_dir = tempfile::tempdir().expect("overlay dir");
    let overlay = LiveOverlay::open(overlay_dir.path()).expect("overlay");
    let routes = RecorderRoutes::new(fixture.source.clone(), fixture.password.clone(), 101, view_refresh_limits());
    let head = Box::pin(bind_live_head(&fixture, &overlay, &routes)).await;
    let mut app_live = 0;
    for trial in 0..2 {
        fixture.change("append", &live_trial_sql(trial, 500)).await;
        let carried = Box::pin(live_turn(&fixture, &overlay, &routes, HistoryRefreshScope::Tail)).await;
        assert!(matches!(carried, CatchUp::Serving { steps, .. } if steps >= 1), "{carried:?}");
        app_live = app_follows_steps(&overlay, &head, fixture.vehicle, &fixture.cursor_key, app_live).0;
    }
    let (deleted, kept, deleted_process, kept_process) = (3_000_000_i64, 3_000_001_i64, 3_100_000_i64, 3_100_001_i64);

    fixture
        .change(
            "delete a live drive and charge",
            &format!(
                "DELETE FROM public.charges WHERE charging_process_id = {deleted_process};
                 DELETE FROM public.charging_processes WHERE id = {deleted_process};
                 UPDATE public.drives SET start_position_id = NULL, end_position_id = NULL WHERE id = {deleted};
                 DELETE FROM public.positions WHERE drive_id = {deleted};
                 DELETE FROM public.drives WHERE id = {deleted}"
            ),
        )
        .await;
    let carried = Box::pin(live_turn(&fixture, &overlay, &routes, HistoryRefreshScope::Full)).await;
    let model = Box::pin(fixture.assert_equals_fresh_import("after the delete")).await;
    assert!(!view_ids(&model, "drives").contains(&deleted) && view_ids(&model, "drives").contains(&kept));
    assert_eq!(carried, CatchUp::Fold(FoldCause::UnpublishableChange), "a deleted live session folds");
    let query = |current: &crate::sync::physical_live::LiveHeadIdentity, base_live_sequence| {
        overlay
            .resolve(&BaseQuery {
                vehicle_id: fixture.vehicle,
                base_receipt_id: &head.receipt_id,
                base_manifest_id: &head.manifest_id,
                base_manifest_sha256: &head.manifest_sha256,
                base_sequence: head.sequence,
                base_live_sequence,
                current,
            })
            .expect("resolve")
    };
    // The fold waits for the rebuild; the published head stays served.
    assert_eq!(query(&head, app_live), LiveAnswer::NoOp { live_sequence: app_live }, "the head stays served until the fold");

    // The fold: a full import publishes a new head; the overlay binds to it.
    Box::pin(import_selected_history_snapshot_from_postgres_with_schema_22_and_progress(
        &fixture.store, &fixture.source, &fixture.password, &fixture.cursor_key, &fixture.request, view_import_limits(),
        Default::default(),
    ))
    .await
    .expect("fold import");
    let admission = fixture
        .store
        .pending_physical_v3_control_admission_for_vehicle(fixture.vehicle)
        .expect("admission")
        .expect("the folded head");
    let folded = head_identity(&ManifestSigning::from_cursor_key(&fixture.cursor_key), &admission, &fixture.store).expect("identity");
    assert_ne!(folded.receipt_id, head.receipt_id, "the fold published a new head");
    let carried = Box::pin(live_turn(&fixture, &overlay, &routes, HistoryRefreshScope::Tail)).await;
    assert!(matches!(carried, CatchUp::Serving { steps: 0, live_sequence: 0 }), "the overlay binds the folded head: {carried:?}");
    // The App, still on the old head, is sent to the new one.
    assert_eq!(query(&folded, app_live), LiveAnswer::RebaseHeadChanged);
    // The new head holds the kept drive and charge and not the deleted ones.
    let binding = crate::hub_pack::ProjectionBinding {
        installation_id: admission.installation_id,
        account_id: admission.account_id,
        vehicle_id: admission.vehicle_id,
        generation: admission.manifest.generation,
        selected_car_id: admission.selected_car_id,
    };
    let ids = |table: &'static str| -> std::collections::BTreeSet<i64> {
        crate::sync::physical_live::head_table_rows(&admission.manifest, &binding, fixture.store.packs_dir(), table)
            .expect("head rows")
            .into_iter()
            .map(|row| row.id)
            .collect()
    };
    let (drives, processes) = (ids("drives"), ids("charging_processes"));
    assert!(drives.contains(&kept) && !drives.contains(&deleted), "drives of the folded head");
    assert!(processes.contains(&kept_process) && !processes.contains(&deleted_process), "charges of the folded head");
}

/// The unlinked, first driven and charged positions of [`mixed_positions`].
const MIXED_POSITIONS: (i64, i64, i64) = (100_000, 100_001, 100_004);

/// A head with an old parked position, then a live drive and charge in the
/// same source range, published and followed by the App.
struct MixedPositions {
    fixture: ViewFixture,
    _overlay_dir: tempfile::TempDir,
    overlay: crate::runtime::live_overlay::LiveOverlay,
    routes: crate::runtime::live_overlay::RecorderRoutes,
    head: crate::sync::physical_live::LiveHeadIdentity,
    app_live: u64,
}

impl MixedPositions {
    /// The digest of a position as the overlay last sent it.
    fn sent(&self, id: i64) -> Option<[u8; 32]> {
        self.overlay.live_rows(self.fixture.vehicle).iter().find(|row| row.table == "positions" && row.id == id).map(|row| row.digest())
    }
}

async fn mixed_positions(name: &str) -> MixedPositions {
    use crate::runtime::live_overlay::{CatchUp, LiveOverlay, RecorderRoutes};
    let fixture = Box::pin(view_fixture(name)).await;
    // All in the source range of IDs 99,840 to 100,095.
    let (unlinked, driven, charged) = MIXED_POSITIONS;
    let (drive, process) = (3_000_000_i64, 3_100_000_i64);
    fixture
        .change(
            "an old parked position",
            &format!(
                "INSERT INTO public.positions (id, car_id, drive_id, date, latitude, longitude, odometer, battery_level)
                    VALUES ({unlinked}, 101, NULL, '2026-12-01 13:00:30', -38.03, -15.0, 130.0, 50)"
            ),
        )
        .await;
    Box::pin(import_selected_history_snapshot_from_postgres_with_schema_22_and_progress(
        &fixture.store, &fixture.source, &fixture.password, &fixture.cursor_key, &fixture.request, view_import_limits(),
        Default::default(),
    ))
    .await
    .expect("a head with the parked position");
    let overlay_dir = tempfile::tempdir().expect("overlay dir");
    let overlay = LiveOverlay::open(overlay_dir.path()).expect("overlay");
    let routes = RecorderRoutes::new(fixture.source.clone(), fixture.password.clone(), 101, view_refresh_limits());
    let head = Box::pin(bind_live_head(&fixture, &overlay, &routes)).await;

    fixture
        .change(
            "a drive and a charge in the same range",
            &format!(
                "INSERT INTO public.drives (id, car_id, start_date, start_km)
                    VALUES ({drive}, 101, '2026-12-02 10:00:00', 200.0);
                 INSERT INTO public.positions (id, car_id, drive_id, date, latitude, longitude, odometer)
                    SELECT {driven} + g, 101, {drive}, timestamp '2026-12-02 10:00:00' + g * interval '1 minute',
                           -38.0 + g * 0.001, -15.0, 200.0 + g
                      FROM generate_series(0, 2) AS g;
                 UPDATE public.drives SET end_date = '2026-12-02 10:02:00', start_position_id = {driven},
                        end_position_id = {driven} + 2, end_km = 202.0, distance = 2.0, duration_min = 2
                  WHERE id = {drive};
                 INSERT INTO public.positions (id, car_id, drive_id, date, latitude, longitude, odometer, battery_level)
                    VALUES ({charged}, 101, NULL, '2026-12-02 11:00:00', -38.05, -15.0, 202.0, 40);
                 INSERT INTO public.charging_processes (id, car_id, position_id, start_date, end_date,
                        charge_energy_added, duration_min)
                    VALUES ({process}, 101, {charged}, '2026-12-02 11:00:00', '2026-12-02 12:00:00', 9.0, 60);
                 INSERT INTO public.charges (id, charging_process_id, date, battery_level, charge_energy_added,
                        charger_power, ideal_battery_range_km)
                    VALUES (300000000, {process}, '2026-12-02 11:00:00', 40, 0.0, 11, 150.0),
                           (300000001, {process}, '2026-12-02 12:00:00', 60, 9.0, 0, 250.0)"
            ),
        )
        .await;
    let carried = Box::pin(live_turn(&fixture, &overlay, &routes, HistoryRefreshScope::Full)).await;
    assert!(matches!(carried, CatchUp::Serving { steps, .. } if steps >= 1), "the sessions are published: {carried:?}");
    let (app_live, steps, ..) = app_follows_steps(&overlay, &head, fixture.vehicle, &fixture.cursor_key, 0);
    assert!(steps >= 1);
    MixedPositions { fixture, _overlay_dir: overlay_dir, overlay, routes, head, app_live }
}

/// An old parked position in no session shares one source range with the
/// positions of a live drive and charge. A correction to the sent positions is
/// delivered in a live step, and as a rewrite of stored positions it also books
/// a daily head. The head stays booked through a later edit that includes the
/// old position, while the sent positions are still delivered.
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture with the sparse scale history"]
async fn position_edits_are_delivered_in_live_steps_and_still_book_a_daily_head() {
    use crate::runtime::live_overlay::CatchUp;
    let mixed = Box::pin(mixed_positions("live-mixed-positions")).await;
    let (unlinked, driven, charged) = MIXED_POSITIONS;
    let before = (mixed.sent(driven), mixed.sent(charged));
    let MixedPositions { fixture, overlay, routes, head, app_live, .. } = &mixed;
    let app_live = *app_live;
    assert!(before.0.is_some() && before.1.is_some(), "both linked positions were sent");

    fixture
        .change(
            "linked positions only",
            &format!("UPDATE public.positions SET latitude = latitude - 0.01 WHERE id IN ({driven}, {charged})"),
        )
        .await;
    let carried = Box::pin(live_turn(fixture, overlay, routes, HistoryRefreshScope::Full)).await;
    assert!(matches!(carried, CatchUp::ServingSessions { steps, .. } if steps >= 1), "delivered, and a head booked: {carried:?}");
    let (app_live, steps, ..) = app_follows_steps(overlay, head, fixture.vehicle, &fixture.cursor_key, app_live);
    assert!(steps >= 1);
    assert_ne!(mixed.sent(driven), before.0, "the drive's corrected position was sent");
    assert_ne!(mixed.sent(charged), before.1, "the charge's corrected position was sent");
    assert_live_rows_equal_a_full_publication(
        &overlay.live_rows(fixture.vehicle),
        &Box::pin(fresh_publication_rows(fixture)).await,
        "after the linked edit",
    );
    let carried = Box::pin(live_turn(fixture, overlay, routes, HistoryRefreshScope::Tail)).await;
    assert!(matches!(carried, CatchUp::ServingSessions { steps: 0, live_sequence } if live_sequence == app_live), "{carried:?}");

    // One statement, one transaction: the old position changes too.
    let before = (mixed.sent(driven), mixed.sent(charged));
    fixture
        .change(
            "linked and unlinked position edit",
            &format!("UPDATE public.positions SET latitude = latitude - 0.01 WHERE id IN ({unlinked}, {driven}, {charged})"),
        )
        .await;
    let carried = Box::pin(live_turn(fixture, overlay, routes, HistoryRefreshScope::Full)).await;
    assert!(matches!(carried, CatchUp::ServingSessions { steps, .. } if steps >= 1), "delivered, head still booked: {carried:?}");
    let (app_live, steps, ..) = app_follows_steps(overlay, head, fixture.vehicle, &fixture.cursor_key, app_live);
    assert!(steps >= 1);
    assert_ne!(mixed.sent(driven), before.0, "the drive's corrected position was sent");
    assert_ne!(mixed.sent(charged), before.1, "the charge's corrected position was sent");
    assert_live_rows_equal_a_full_publication(
        &overlay.live_rows(fixture.vehicle),
        &Box::pin(fresh_publication_rows(fixture)).await,
        "after the mixed edit",
    );
    // The booking outlasts the turn that made it.
    let carried = Box::pin(live_turn(fixture, overlay, routes, HistoryRefreshScope::Tail)).await;
    assert!(
        matches!(carried, CatchUp::ServingSessions { steps: 0, live_sequence } if live_sequence == app_live),
        "still booked: {carried:?}"
    );
}

/// The turn that reads an edit books a daily head, and so does the next, quiet
/// turn. This says nothing of what a live step delivers.
async fn assert_daily_head_booked(mixed: &MixedPositions) {
    use crate::runtime::live_overlay::CatchUp;
    let MixedPositions { fixture, overlay, routes, .. } = mixed;
    let carried = Box::pin(live_turn(fixture, overlay, routes, HistoryRefreshScope::Full)).await;
    let CatchUp::ServingSessions { live_sequence: published, .. } = carried else {
        panic!("the edit books a head: {carried:?}");
    };
    let carried = Box::pin(live_turn(fixture, overlay, routes, HistoryRefreshScope::Tail)).await;
    assert!(
        matches!(carried, CatchUp::ServingSessions { steps: 0, live_sequence } if live_sequence == published),
        "still booked: {carried:?}"
    );
}

/// Only the elevation of a live charge's position is corrected: its
/// coordinates, the charge and the charge's samples stay as they were.
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture with the sparse scale history"]
async fn an_elevation_edit_of_a_charge_position_books_a_daily_head() {
    let mixed = Box::pin(mixed_positions("live-charge-elevation")).await;
    let (_, _, charged) = MIXED_POSITIONS;
    mixed
        .fixture
        .change("charge position elevation", &format!("UPDATE public.positions SET elevation = 120 WHERE id = {charged}"))
        .await;
    Box::pin(assert_daily_head_booked(&mixed)).await;
}

/// A charge moves to another position and the one it named is corrected in
/// the same transaction: the edit of the former position, now in no session,
/// books a daily head.
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture with the sparse scale history"]
async fn an_edit_of_the_position_a_charge_moved_away_from_books_a_daily_head() {
    let mixed = Box::pin(mixed_positions("live-charge-moved")).await;
    let (_, _, former) = MIXED_POSITIONS;
    let (process, next) = (3_100_000_i64, 100_005_i64);
    mixed
        .fixture
        .change(
            "move the charge and edit its former position",
            &format!(
                "INSERT INTO public.positions (id, car_id, drive_id, date, latitude, longitude, odometer, battery_level)
                    VALUES ({next}, 101, NULL, '2026-12-02 11:00:01', -38.06, -15.0, 202.0, 40);
                 UPDATE public.charging_processes SET position_id = {next} WHERE id = {process};
                 UPDATE public.positions SET latitude = latitude - 0.01 WHERE id = {former}"
            ),
        )
        .await;
    Box::pin(assert_daily_head_booked(&mixed)).await;
}

/// Takes the process-wide overlay slot back when the test ends.
struct UninstallOverlay;

impl Drop for UninstallOverlay {
    fn drop(&mut self) {
        crate::runtime::live_overlay::uninstall();
    }
}

/// Review H-9, the delayed publication: the read model reaches a new drive
/// while its live step is not yet published (the first pairing's catch-up has
/// not run). The wait route's sampler sees the view move, the 1.7 App asks,
/// gets the signed no-op and waits at the sequence it was given. The catch-up
/// then commits the step with nothing in the catalogue moving (the turn found
/// the source unchanged). The sampler must see the step, so the App wakes and
/// replays it; it used to wait until unrelated activity.
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture with the sparse scale history"]
async fn a_live_step_published_after_its_view_refresh_wakes_a_waiting_app() {
    use crate::{
        api::server::live_wait::LiveWait,
        runtime::live_overlay::{CatchUp, LiveOverlay, RecorderRoutes},
    };
    let fixture = Box::pin(view_fixture("live-h9-wait")).await;
    let overlay_dir = tempfile::tempdir().expect("overlay dir");
    let overlay = LiveOverlay::open(overlay_dir.path()).expect("overlay");
    let _slot = UninstallOverlay;
    crate::runtime::live_overlay::install(overlay.clone());
    let routes = RecorderRoutes::new(fixture.source.clone(), fixture.password.clone(), 101, view_refresh_limits());
    let head = Box::pin(bind_live_head(&fixture, &overlay, &routes)).await;
    let store = std::sync::Arc::new(fixture.store.clone());
    let live = std::sync::Arc::new(LiveWait::new());
    live.sample_now(&store, fixture.vehicle).await;
    let mut waiter = live.subscribe(fixture.vehicle);
    let (app_live, steps, ..) = app_follows_steps(&overlay, &head, fixture.vehicle, &fixture.cursor_key, 0);
    assert_eq!((app_live, steps), (0, 0), "the App starts at the head");

    // The read model takes the drive; its publication is still to come.
    fixture.change("append", &live_trial_sql(1, 500)).await;
    let Some((report, Some(_))) = Box::pin(fixture.scoped_first(HistoryRefreshScope::Tail)).await else {
        panic!("the tail path takes the append");
    };
    assert!(!report.skipped);
    live.sample_now(&store, fixture.vehicle).await;
    assert!(waiter.has_changed().unwrap(), "the view refresh wakes the App");
    let told = waiter.borrow_and_update().live_sequence;
    let (app_live, steps, ..) = app_follows_steps(&overlay, &head, fixture.vehicle, &fixture.cursor_key, 0);
    assert_eq!((app_live, steps), (0, 0), "nothing is published yet: a signed no-op, and the App waits at {told}");
    live.sample_now(&store, fixture.vehicle).await;
    assert!(!waiter.has_changed().unwrap(), "nothing new while the publication is delayed");

    // The delayed catch-up publishes the step.
    let carried = overlay
        .catch_up(&fixture.store, &fixture.cursor_key, fixture.vehicle, &routes, epoch_ms_now())
        .await
        .expect("catch-up");
    assert!(matches!(carried, CatchUp::Serving { steps, .. } if steps >= 1), "{carried:?}");
    assert!(carried.published_steps());
    live.sample_now(&store, fixture.vehicle).await;
    assert!(waiter.has_changed().unwrap(), "the published step wakes the waiting App");
    assert_ne!(waiter.borrow_and_update().live_sequence, told);
    let (app_live, steps, ..) = app_follows_steps(&overlay, &head, fixture.vehicle, &fixture.cursor_key, 0);
    assert!(steps >= 1 && app_live >= 1, "the woken App replays the drive");
}
