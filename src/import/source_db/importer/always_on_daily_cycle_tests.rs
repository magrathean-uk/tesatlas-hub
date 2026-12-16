// SPDX-License-Identifier: AGPL-3.0-only

//! The owner's daily cycle on one store (DEC-050 fix round of the hand-back):
//! always-on collection overnight, a history-only start by day that hands the
//! recording back and imports what the source recorded, then always-on again.
//! The hand-back closes the always-on era at its instant, so the next night's
//! seals never cover the day and no imported row is withdrawn from phones.
//! Synthetic data only.

use super::super::super::super::super::charges::{ChargeClient, charge_heads};
use super::super::super::super::PhysicalMirror;
use super::*;
use std::path::Path;

const DAY: i64 = 24 * HOUR;

/// A history-only configuration on the fixture's data directory, as the
/// owner's VPS runs by day.
fn history_only_config(fixture: &Fixture) -> crate::config::HubConfig {
    let text = format!(
        "data_dir = '{}'\nbind = '127.0.0.1:8080'\n[collector.legacy_auth]\nenabled = false\n\
         [import_source]\nmode = 'history-only'\n",
        fixture._temporary.path().display()
    );
    let (config, _) =
        crate::config::HubConfig::from_exact_bytes(text.as_bytes()).expect("history-only config");
    assert!(config.is_history_only());
    config
}

/// The history-only start as `serve` runs it, at `at_ms`: the start preflight
/// admits the store that holds the Hub's own login and its always-on state,
/// then the hand-back. Returns whether the store was the recorder.
fn history_only_start(config: &crate::config::HubConfig, at_ms: i64) -> bool {
    crate::platform::start_preflight::preflight_history_only(config)
        .expect("the history-only start admits the always-on store");
    crate::runtime::operator::authority::hand_back_always_on_at(config, at_ms)
}

/// An always-on service start with login claims, its clock at `at_ms`.
fn always_on_service(
    fixture: &Fixture,
    claims: &Path,
    host: &str,
    at_ms: i64,
) -> (WindowController, Arc<ManualClock>) {
    let clock = Arc::new(ManualClock::new(at_ms / 1000));
    let data = fixture._temporary.path().to_path_buf();
    let hub = WindowController::start_always_on_with_login_claims(
        WindowConfig {
            dir: data.join("window"),
            claim_path: data.join("claim/host-claim.lock"),
            host_id: host.to_owned(),
        },
        WindowDeps {
            clock: clock.clone(),
            anchor: Arc::new(MemoryAnchor::new()),
            probe: Arc::new(ManualProbe::new(0.0)),
            gate: EgressGate::new(clock.clone()),
            handback: Arc::new(NoHighWater),
        },
        Some(claims.join("home/.local/state/tesatlas-hub/logins")),
    );
    (hub, clock)
}

fn coverage(fixture: &Fixture) -> Vec<(i64, i64)> {
    crate::db::coverage_intervals_for_vehicle(
        &fixture.store.open().unwrap(),
        &fixture.binding.vehicle_id.to_string(),
    )
    .unwrap()
}

fn covered(fixture: &Fixture, at_ms: i64) -> bool {
    coverage(fixture)
        .iter()
        .any(|(start, end)| *start <= at_ms && at_ms < *end)
}

fn recorder(fixture: &Fixture) -> Option<i64> {
    crate::db::always_on_recorder_since(&fixture.store.open().unwrap()).unwrap()
}

/// The reviewer's round trip (DEC-050 review, HIGH): night 1 always-on seals
/// drive d1; the history-only start hands back and the refresh imports source
/// drive 11 with position 1101; night 2 always-on records d3. Before the fix
/// night 2's first seal began at night 1's last seal and covered the day, so
/// position 1101 left 1.4 clients at night 2's publication and 2.1 clients at
/// the next refresh. The hand-back now ends the era, night 2 begins a new one.
#[test]
fn always_on_round_trip_never_covers_the_history_only_day() {
    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    publish_kept(&fixture, root.path(), "base", &base_history(), None);
    let claims = crate::private_tempdir().expect("claims");
    let config = history_only_config(&fixture);

    // Night 1: always-on records drive d1.
    take_over_login(&fixture);
    let (hub, clock) = always_on_service(&fixture, claims.path(), "rt-night-1", T);
    assert_eq!(hub.tick(), Ok(Phase::Open));
    assert!(recorder(&fixture).is_some());
    let (d1, p1) = (HUB_ID_BASE + 80, HUB_ID_BASE + 81);
    hub_rows(
        &fixture,
        &[(d1, T + 15 * MINUTE, T + 40 * MINUTE)],
        &[(p1, d1, T + 25 * MINUTE)],
    );
    clock.advance(45 * 60);
    assert_eq!(hub.tick(), Ok(Phase::Open));
    assert!(hub.take_coverage_sealed());
    assert_eq!(
        handback(&fixture),
        published(PhysicalV3PublicationKind::Rotation)
    );
    drop(hub);

    // Day 1: the history-only start hands back; the refresh imports source
    // drive 11 (position 1101) recorded while the Hub did not record.
    assert!(history_only_start(
        &config,
        T + HOUR
    ));
    assert_eq!(recorder(&fixture), None);
    let mut day = base_history();
    day.drives
        .push(source_drive(11, T + 3 * HOUR, T + 3 * HOUR + 10 * MINUTE));
    day.positions
        .push(source_position(1101, Some(11), T + 3 * HOUR + 5 * MINUTE));
    import_drives(&fixture, root.path(), "refresh-1", &day, T + 4 * HOUR);
    assert!(
        stored(&fixture, "materialised_drives", "drive_id", 11),
        "day-1 source drive imported"
    );
    let seen = || {
        let lineage = client(&fixture);
        let phone = PhysicalClient::bootstrap(&paired(&fixture), &fixture)
            .expect("1.4 head")
            .mirror;
        (
            lineage.positions.contains_key(&1101),
            phone.positions.contains_key(&1101),
        )
    };
    assert_eq!(seen(), (true, true), "day-1 source position on 2.1 and 1.4");

    // Night 2: always-on from a fresh start records d3.
    let (hub, clock) = always_on_service(&fixture, claims.path(), "rt-night-2", T + 8 * HOUR);
    assert_eq!(hub.tick(), Ok(Phase::Open));
    assert!(
        recorder(&fixture).is_some(),
        "the store is the recorder again"
    );
    let (d3, p3) = (HUB_ID_BASE + 100, HUB_ID_BASE + 101);
    hub_rows(
        &fixture,
        &[(d3, T + 8 * HOUR + 10 * MINUTE, T + 8 * HOUR + 30 * MINUTE)],
        &[(p3, d3, T + 8 * HOUR + 20 * MINUTE)],
    );
    clock.advance(45 * 60);
    assert_eq!(hub.tick(), Ok(Phase::Open));
    assert!(hub.take_coverage_sealed());
    let _ = handback(&fixture);
    drop(hub);
    assert!(
        !covered(&fixture, T + 3 * HOUR + 5 * MINUTE),
        "night 2 covers the day: {:?}",
        coverage(&fixture)
    );
    assert!(covered(&fixture, T + 25 * MINUTE) && covered(&fixture, T + 8 * HOUR + 20 * MINUTE));
    assert_eq!(
        seen(),
        (true, true),
        "night 2's publication keeps the day on 2.1 and 1.4"
    );

    // Day 2: hand back again; the refresh reads the same source.
    assert!(history_only_start(
        &config,
        T + 9 * HOUR
    ));
    import_drives(&fixture, root.path(), "refresh-2", &day, T + 12 * HOUR);
    let mut lost = Vec::new();
    for (drive, position) in [(d1, p1), (d3, p3)] {
        if !stored(&fixture, "materialised_drives", "drive_id", drive) {
            lost.push(format!("hub drive {drive}"));
        }
        if !position_stored(&fixture, position) {
            lost.push(format!("hub position {position}"));
        }
    }
    if !stored(&fixture, "materialised_drives", "drive_id", 11) {
        lost.push("source drive 11".to_owned());
    }
    let (on_2_1, on_1_4) = seen();
    if !on_2_1 {
        lost.push("source position 1101 (2.1)".to_owned());
    }
    if !on_1_4 {
        lost.push("source position 1101 (1.4)".to_owned());
    }
    assert!(lost.is_empty(), "rows lost after the round trip: {lost:?}");
}

/// One history refresh of `history` as the importer runs it: the planned
/// lineage with every drive, position, charge and charge sample captured and
/// the samples materialised from the physical source stage, then the
/// physical publication keeping the source sessions.
fn refresh(fixture: &Fixture, root: &Path, name: &str, history: &SourceDbHistory, at_ms: i64) {
    let projected = project_vehicle(history, CAR).expect("projection");
    let mut planned = plan(fixture, &projected);
    let run_id = begin_run(fixture, at_ms);
    let capture = capture_everything(fixture, run_id, &projected);
    let samples = history_stage(root, &format!("{name}-samples"), history);
    let base_snapshot_id = fixture
        .store
        .v2_head(fixture.binding.vehicle_id)
        .expect("head")
        .expect("base")
        .0;
    publish_planned_direct_successor(
        &fixture.store,
        &fixture.gate,
        &fixture.cursor_key,
        PlannedSuccessorRun {
            run_id,
            source_id: fixture.binding.account_id,
            imported_at_ms: at_ms,
            base_snapshot_id,
            minimum_free_bytes: 0,
            fingerprint: Sha256Digest::of_bytes(format!("refresh-{run_id}").as_bytes()),
            geofences: &[],
            materialised_car: &fixture.car,
            materialised_drives: &projected.snapshot.drives,
            materialised_charges: &projected.snapshot.charges,
            standalone_history: None,
            charge_sample_stage: Some(samples.stage()),
        },
        &fixture.binding,
        &fixture.car,
        capture,
        &mut planned,
    )
    .expect("planned lineage");
    publish_kept(fixture, root, name, history, Some(&planned.seam.packs));
}

/// The rows one phase added, by kind.
#[derive(Debug, Default)]
struct Rows {
    drives: Vec<i64>,
    positions: Vec<i64>,
    charges: Vec<i64>,
    samples: Vec<i64>,
}

impl Rows {
    fn extend(&mut self, other: Rows) {
        self.drives.extend(other.drives);
        self.positions.extend(other.positions);
        self.charges.extend(other.charges);
        self.samples.extend(other.samples);
    }
}

/// Every row of `expected` is in the store, on the 2.1 live-sync lineage, on
/// the existing 1.4 phone after its next request and on a newly paired one.
fn assert_everywhere(
    fixture: &Fixture,
    env: &Paired,
    phone: &mut PhysicalClient,
    expected: &Rows,
    at: &str,
) {
    let answer = phone.sync(env, fixture);
    assert!(
        ["no_op", "physical_changed_set", "rebase_required"].contains(&answer.as_str()),
        "{at}: the 1.4 phone's request: {answer}"
    );
    let fresh = PhysicalClient::bootstrap(&paired(fixture), fixture)
        .unwrap_or_else(|status| panic!("{at}: the 1.4 head is refused: {status}"));
    let lineage = client(fixture);
    let mut charges = ChargeClient::default();
    for rows in charge_heads(&fixture.store, fixture.binding.vehicle_id) {
        charges.apply(&rows);
    }
    let mut lost = Vec::new();
    let mut check = |kind: &str, id: i64, places: [(&str, bool); 4]| {
        for (place, present) in places {
            if !present {
                lost.push(format!("{kind} {id} ({place})"));
            }
        }
    };
    for id in &expected.drives {
        check(
            "drive",
            *id,
            [
                (
                    "store",
                    stored(fixture, "materialised_drives", "drive_id", *id),
                ),
                ("2.1", lineage.drives.contains_key(id)),
                ("1.4 phone", phone.mirror.drives.contains_key(id)),
                ("new 1.4 phone", fresh.mirror.drives.contains_key(id)),
            ],
        );
    }
    for id in &expected.positions {
        check(
            "position",
            *id,
            [
                // Imported source positions reach clients from the packs; this
                // harness does not materialise them, so the store is checked for
                // the Hub's own.
                (
                    "store",
                    !crate::db::hub_ids::is_hub_id(*id) || position_stored(fixture, *id),
                ),
                ("2.1", lineage.positions.contains_key(id)),
                ("1.4 phone", phone.mirror.positions.contains_key(id)),
                ("new 1.4 phone", fresh.mirror.positions.contains_key(id)),
            ],
        );
    }
    for id in &expected.charges {
        check(
            "charge",
            *id,
            [
                (
                    "store",
                    stored(fixture, "materialised_charges", "charge_id", *id),
                ),
                ("2.1", charges.charges.contains_key(id)),
                ("1.4 phone", phone.mirror.charges.contains_key(id)),
                ("new 1.4 phone", fresh.mirror.charges.contains_key(id)),
            ],
        );
    }
    for id in &expected.samples {
        check(
            "charge sample",
            *id,
            [
                (
                    "store",
                    stored(fixture, "materialised_charge_samples", "sample_id", *id),
                ),
                ("2.1", charges.samples.contains_key(id)),
                ("1.4 phone", phone.mirror.samples.contains_key(id)),
                ("new 1.4 phone", fresh.mirror.samples.contains_key(id)),
            ],
        );
    }
    assert!(
        lost.is_empty(),
        "{at}: rows lost: {lost:?}; coverage {:?}",
        coverage(fixture)
    );
    assert_eq!(
        fresh.mirror, phone.mirror,
        "{at}: the existing phone ends where a new one does"
    );
}

/// Every row of `tail` is in the store and on the 2.1 live-sync lineage
/// (collected after the night's last seal: on 1.4 once the hand-back seals it).
fn assert_stored_and_live(fixture: &Fixture, tail: &Rows, at: &str) {
    let lineage = client(fixture);
    let mut charges = ChargeClient::default();
    for rows in charge_heads(&fixture.store, fixture.binding.vehicle_id) {
        charges.apply(&rows);
    }
    for id in &tail.drives {
        assert!(
            stored(fixture, "materialised_drives", "drive_id", *id)
                && lineage.drives.contains_key(id),
            "{at}: drive {id}"
        );
    }
    for id in &tail.positions {
        assert!(
            position_stored(fixture, *id) && lineage.positions.contains_key(id),
            "{at}: position {id}"
        );
    }
    for id in &tail.charges {
        assert!(
            stored(fixture, "materialised_charges", "charge_id", *id)
                && charges.charges.contains_key(id),
            "{at}: charge {id}"
        );
    }
    for id in &tail.samples {
        assert!(
            stored(fixture, "materialised_charge_samples", "sample_id", *id)
                && charges.samples.contains_key(id),
            "{at}: charge sample {id}"
        );
    }
}

/// One night of always-on from `base`: a drive and a charge sealed while the
/// Hub runs (returned first), then a drive and a charge it closes after its
/// last seal and has not sealed when the owner stops it at 15:00 (second).
fn night(fixture: &Fixture, claims: &Path, night: i64, base: i64) -> (Rows, Rows) {
    let (hub, clock) = always_on_service(fixture, claims, &format!("cycle-night-{night}"), base);
    assert_eq!(hub.tick(), Ok(Phase::Open));
    assert!(
        recorder(fixture).is_some(),
        "night {night}: the store is the recorder"
    );
    let id = |n: i64| HUB_ID_BASE + 1000 * (night + 1) + n;
    let mut rows = Rows::default();
    hub_rows(
        fixture,
        &[(id(1), base + 15 * MINUTE, base + 40 * MINUTE)],
        &[
            (id(2), id(1), base + 20 * MINUTE),
            (id(3), id(1), base + 35 * MINUTE),
        ],
    );
    hub_charge(
        fixture,
        (id(10), base + HOUR, base + 2 * HOUR),
        &[
            (id(11), base + HOUR + 10 * MINUTE),
            (id(12), base + HOUR + 50 * MINUTE),
        ],
    );
    rows.drives.push(id(1));
    rows.positions.extend([id(2), id(3)]);
    rows.charges.push(id(10));
    rows.samples.extend([id(11), id(12)]);
    clock.advance(3 * 3600);
    assert_eq!(hub.tick(), Ok(Phase::Open));
    assert!(
        hub.take_coverage_sealed(),
        "night {night}: the first drive and charge are sealed"
    );
    assert!(
        matches!(handback(fixture), HandbackPhysicalOutcome::Published(_)),
        "night {night}"
    );
    // Collected after the last seal; the service stops before the next one.
    let mut tail = Rows::default();
    hub_rows(
        fixture,
        &[(id(20), base + 5 * HOUR, base + 5 * HOUR + 30 * MINUTE)],
        &[(id(21), id(20), base + 5 * HOUR + 10 * MINUTE)],
    );
    hub_charge(
        fixture,
        (id(30), base + 14 * HOUR, base + 15 * HOUR - 5 * MINUTE),
        &[(id(31), base + 14 * HOUR + 20 * MINUTE)],
    );
    tail.drives.push(id(20));
    tail.positions.push(id(21));
    tail.charges.push(id(30));
    tail.samples.push(id(31));
    drop(hub);
    (rows, tail)
}

/// What the source application records from 15:00 to 23:00 of `day` while
/// it holds the login again, added to `history`: a drive with its route and
/// a charge with its curve.
fn source_day(history: &mut SourceDbHistory, day: i64, base: i64) -> Rows {
    let drive = 100 + day;
    let charge = 200 + day;
    let position = |n: i64| 10_000 + 10 * day + n;
    let sample = |n: i64| 20_000 + 10 * day + n;
    history.drives.push(source_drive(
        drive,
        base + 16 * HOUR,
        base + 16 * HOUR + 30 * MINUTE,
    ));
    history.positions.extend([
        source_position(position(1), Some(drive), base + 16 * HOUR + 10 * MINUTE),
        source_position(position(2), Some(drive), base + 16 * HOUR + 20 * MINUTE),
    ]);
    history
        .charging_processes
        .push(source_process(charge, base + 19 * HOUR, base + 20 * HOUR));
    history.charges.extend([
        source_sample(sample(1), charge, base + 19 * HOUR + 15 * MINUTE),
        source_sample(sample(2), charge, base + 19 * HOUR + 45 * MINUTE),
    ]);
    Rows {
        drives: vec![drive],
        positions: vec![position(1), position(2)],
        charges: vec![charge],
        samples: vec![sample(1), sample(2)],
    }
}

/// The collector stops with two children still in the lifecycle's open rows.
fn collect_open_tail(fixture: &Fixture, drive: bool, id: i64, start: i64, last: i64) {
    use crate::lifecycle::{LifecycleDelta, OpenSessionState, VehiclePhase};

    let mut state = OpenSessionState::new();
    let mut delta = LifecycleDelta::default();
    if drive {
        state.phase = VehiclePhase::Driving;
        state.open_drive = Some(
            serde_json::from_value(serde_json::json!({
                "id": id, "car_id": CAR, "start_date_ms": start, "position_count": 2,
                "outside_temp_sum": 0.0, "outside_temp_count": 0,
                "first_odometer": 1000.0, "last_odometer": 1004.0,
                "last_position_date_ms": last, "last_folded_at_ms": last, "last_motion_at_ms": last,
            }))
            .unwrap(),
        );
        delta.open_drive_positions = vec![
            crate::lifecycle::imported_position(&source_position(id + 1, Some(id), start)),
            crate::lifecycle::imported_position(&source_position(id + 2, Some(id), last)),
        ];
    } else {
        state.phase = VehiclePhase::Charging;
        state.open_charge = Some(
            serde_json::from_value(serde_json::json!({
                "id": id, "car_id": CAR, "start_date_ms": start, "sample_count": 2,
                "outside_temp_sum": 0.0, "outside_temp_count": 0,
                "start_battery_level": 40, "last_sample_timestamp_ms": last,
            }))
            .unwrap(),
        );
        delta.open_charge_samples = [start, last]
            .into_iter()
            .enumerate()
            .map(|(index, at)| {
                crate::source_db_projection::project_charge_sample(&source_sample(
                    id + 1 + index as i64,
                    id,
                    at,
                ))
            })
            .collect();
    }
    fixture
        .store
        .commit_lifecycle_delta(&crate::db::LifecycleCommit {
            vehicle_id: fixture.binding.vehicle_id,
            car_id: CAR,
            open_session_json: &state.encode().unwrap(),
            last_observation_id: 0,
            quarantined: false,
            updated_at_ms: last,
            delta: &delta,
        })
        .unwrap();
}

fn daily_cycle_with_open_tail(drive: bool) {
    let mut source = base_history();
    // The physical charge needs a position to reference, even when the
    // collector has only recorded charge samples during this era.
    source
        .positions
        .push(source_position(101, Some(10), T - 5 * HOUR));
    let fixture = fixture_with_history(&source);
    let root = crate::private_tempdir().expect("stage root");
    let claims = crate::private_tempdir().expect("claims");
    let config = history_only_config(&fixture);
    publish_kept(&fixture, root.path(), "base", &source, None);
    let env = paired(&fixture);
    let mut phone = PhysicalClient::bootstrap(&env, &fixture).expect("1.4 base");
    let mut expected = phone.mirror.clone();

    take_over_login(&fixture);
    let (hub, _) = always_on_service(&fixture, claims.path(), "open-tail", T - HOUR);
    assert_eq!(hub.tick(), Ok(Phase::Open));
    assert!(recorder(&fixture).is_some());
    let cutover = T + 15 * HOUR;
    let start = cutover - 10 * MINUTE;
    let last = cutover - 500;
    let hub_id = HUB_ID_BASE + 400;
    collect_open_tail(&fixture, drive, hub_id, start, last);
    assert!(!covered(&fixture, last));
    drop(hub);

    assert!(history_only_start(&config, cutover));
    assert_eq!(recorder(&fixture), None);
    assert!(covered(&fixture, last), "the last Hub row is covered");
    assert!(
        !covered(&fixture, cutover),
        "the history-only day begins here"
    );
    let open_rows: i64 = fixture
        .store
        .open()
        .unwrap()
        .query_row(
            "SELECT COUNT(*) FROM lifecycle_open_rows WHERE vehicle_id = ?1",
            [fixture.binding.vehicle_id.to_string()],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(open_rows, 0, "the Hub children are materialised");
    let publication = handback(&fixture);
    assert!(
        matches!(publication, HandbackPhysicalOutcome::Published(_)),
        "{publication:?}"
    );
    assert!(
        !history_only_start(&config, cutover + 1),
        "the hand-back is idempotent"
    );

    let check_physical = |phone: &mut PhysicalClient, expected: &PhysicalMirror| {
        phone.sync(&env, &fixture);
        assert_eq!(&phone.mirror, expected, "existing 1.4 phone");
        let fresh = PhysicalClient::bootstrap(&paired(&fixture), &fixture).expect("new 1.4 phone");
        assert_eq!(&fresh.mirror, expected, "new 1.4 phone");
    };
    let check_refreshed = |phone: &mut PhysicalClient, expected: &PhysicalMirror| {
        check_physical(phone, expected);
        let lineage = client(&fixture);
        assert_eq!(lineage.drives, expected.drives, "2.1 drives");
        assert_eq!(lineage.positions, expected.positions, "2.1 positions");
        let mut charges = ChargeClient::default();
        for rows in charge_heads(&fixture.store, fixture.binding.vehicle_id) {
            charges.apply(&rows);
        }
        assert_eq!(charges.charges, expected.charges, "2.1 charges");
        assert_eq!(charges.samples, expected.samples, "2.1 samples");
    };
    if drive {
        expected.drives.insert(hub_id, (start, last));
        expected.positions.insert(hub_id + 1, (Some(hub_id), start));
        expected.positions.insert(hub_id + 2, (Some(hub_id), last));
    } else {
        expected.charges.insert(hub_id, (start, Some(last)));
        expected.samples.insert(hub_id + 1, (hub_id, start));
        expected.samples.insert(hub_id + 2, (hub_id, last));
    }
    check_physical(&mut phone, &expected);

    // The source takes up the same trip or plug-in. Its first reading
    // repeats the Hub's last instant; its second is exactly at the cutover.
    let source_id = 20;
    let end = cutover + 10 * MINUTE;
    if drive {
        source.drives.push(source_drive(source_id, last, end));
        source.positions.extend([
            source_position(201, Some(source_id), last),
            source_position(202, Some(source_id), cutover),
            source_position(203, Some(source_id), end),
        ]);
        expected.drives.insert(source_id, (last, end));
        expected.positions.insert(202, (Some(source_id), cutover));
        expected.positions.insert(203, (Some(source_id), end));
    } else {
        source
            .charging_processes
            .push(source_process(source_id, last, end));
        source.charges.extend([
            source_sample(201, source_id, last),
            source_sample(202, source_id, cutover),
            source_sample(203, source_id, end),
        ]);
        expected.charges.insert(source_id, (last, Some(end)));
        expected.samples.insert(202, (source_id, cutover));
        expected.samples.insert(203, (source_id, end));
    }
    refresh(
        &fixture,
        root.path(),
        "day",
        &source,
        T + 23 * HOUR - MINUTE,
    );
    check_refreshed(&mut phone, &expected);

    // The next always-on era and an unchanged source refresh must keep
    // both portions on the phones.
    let (hub, _) = always_on_service(&fixture, claims.path(), "next-night", T + DAY - HOUR);
    assert_eq!(hub.tick(), Ok(Phase::Open));
    drop(hub);
    assert!(history_only_start(&config, cutover + DAY));
    refresh(
        &fixture,
        root.path(),
        "next-day",
        &source,
        T + DAY + 23 * HOUR - MINUTE,
    );
    check_refreshed(&mut phone, &expected);
}

#[test]
fn always_on_daily_cycle_hands_back_an_open_drive() {
    daily_cycle_with_open_tail(true);
}

#[test]
fn always_on_daily_cycle_hands_back_an_open_charge() {
    daily_cycle_with_open_tail(false);
}

/// The owner's pattern for two full days (DEC-050 fix round acceptance):
/// always-on 23:00-15:00, then a history-only Hub 15:00-23:00 whose refresh
/// imports what the source application recorded, then always-on again, on
/// one store. After every night's seal and publication and every day's
/// refresh, every row the Hub collected (sealed by the Hub, or sealed by the
/// hand-back) and every row imported is in the store and on the 2.1 lineage,
/// an existing 1.4 phone and a new one; no night's coverage reaches a day.
#[test]
fn always_on_two_daily_cycles_keep_every_collected_and_imported_row_on_every_phone() {
    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    let mut source = base_history();
    publish_kept(&fixture, root.path(), "base", &source, None);
    let env = paired(&fixture);
    let mut phone = PhysicalClient::bootstrap(&env, &fixture).expect("served after the import");
    let claims = crate::private_tempdir().expect("claims");
    let config = history_only_config(&fixture);
    take_over_login(&fixture);

    let mut expected = Rows::default();
    for day in 0..3_i64 {
        let base = T + day * DAY;
        let (sealed, tail) = night(&fixture, claims.path(), day, base);
        expected.extend(sealed);
        assert_everywhere(
            &fixture,
            &env,
            &mut phone,
            &expected,
            &format!("night {day} sealed"),
        );
        assert_stored_and_live(&fixture, &tail, &format!("night {day} stopped"));
        expected.extend(tail);
        if day == 2 {
            break;
        }
        // 15:00: the owner starts the history-only Hub; the hand-back seals
        // the night's tail and ends the era there.
        assert!(
            history_only_start(&config, base + 15 * HOUR),
            "day {day}: the history-only start hands back"
        );
        assert_eq!(recorder(&fixture), None, "day {day}: handed back");
        assert!(
            covered(&fixture, base + 5 * HOUR + 10 * MINUTE)
                && covered(&fixture, base + 14 * HOUR + 20 * MINUTE),
            "day {day}: the night's tail is sealed: {:?}",
            coverage(&fixture)
        );
        assert!(
            !covered(&fixture, base + 15 * HOUR),
            "day {day}: the seal stops at the Hub's last row"
        );
        // The start's publication of that seal (the fixture holds the
        // publication gate, so it runs here with the fixture's gate).
        assert!(
            matches!(handback(&fixture), HandbackPhysicalOutcome::Published(_)),
            "day {day}"
        );
        assert_everywhere(
            &fixture,
            &env,
            &mut phone,
            &expected,
            &format!("day {day} handed back"),
        );
        // 23:00: the refresh imports what the source recorded since 15:00.
        expected.extend(source_day(&mut source, day, base));
        refresh(
            &fixture,
            root.path(),
            &format!("refresh-{day}"),
            &source,
            base + 23 * HOUR - MINUTE,
        );
        assert_everywhere(
            &fixture,
            &env,
            &mut phone,
            &expected,
            &format!("day {day} refreshed"),
        );
    }
    // The third night ended the second cycle; its day's refresh reads the
    // same source and still withdraws nothing.
    assert!(history_only_start(
        &config,
        T + 2 * DAY + 15 * HOUR
    ));
    assert!(matches!(
        handback(&fixture),
        HandbackPhysicalOutcome::Published(_)
    ));
    assert_everywhere(&fixture, &env, &mut phone, &expected, "day 2 handed back");
    for day in 0..2_i64 {
        for at in [16 * HOUR + 10 * MINUTE, 19 * HOUR + 15 * MINUTE] {
            assert!(
                !covered(&fixture, T + day * DAY + at),
                "day {day} covered: {:?}",
                coverage(&fixture)
            );
        }
    }
    refresh(
        &fixture,
        root.path(),
        "refresh-2",
        &source,
        T + 2 * DAY + 23 * HOUR - MINUTE,
    );
    assert_everywhere(&fixture, &env, &mut phone, &expected, "day 2 refreshed");
}
