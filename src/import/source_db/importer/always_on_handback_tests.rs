// SPDX-License-Identifier: AGPL-3.0-only

//! Always-on collection (`[collector] mode = "always_on"`, Linux): no window
//! hands coverage back, so the always-on controller seals what the collector
//! stored, and the handback publication brings it to 1.4 clients without an
//! import. Synthetic data only.

use super::*;

use crate::collection::window::{
    EgressGate, ManualClock, ManualProbe, MemoryAnchor, NoHighWater, Phase, WindowConfig,
    WindowController, WindowDeps,
};
use std::sync::Arc;

/// An always-on controller on the fixture's data directory, its clock at T.
fn always_on_hub(fixture: &Fixture, host: &str) -> (WindowController, Arc<ManualClock>) {
    always_on_hub_at(fixture, host, T)
}

/// [`always_on_hub`] with its clock at `at_ms`.
fn always_on_hub_at(fixture: &Fixture, host: &str, at_ms: i64) -> (WindowController, Arc<ManualClock>) {
    let clock = Arc::new(ManualClock::new(at_ms / 1000));
    let data = fixture._temporary.path().to_path_buf();
    let hub = WindowController::start_always_on(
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
    );
    (hub, clock)
}

/// Whether the store still holds Hub position `id`.
fn position_stored(fixture: &Fixture, id: i64) -> bool {
    fixture
        .store
        .open()
        .unwrap()
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM materialised_positions WHERE vehicle_id = ?1 AND position_id = ?2)",
            params![fixture.binding.vehicle_id.to_string(), id],
            |row| row.get(0),
        )
        .unwrap()
}

/// Always-on collection (High 1 of the always-on review): with no window, no
/// import and no rebase request, a drive the collector closes reaches an
/// existing and a newly paired 1.4 client once the always-on controller seals
/// it. Before the seal the publication answers `Current` and the client is
/// told `no_op`: the defect the seal removes.
#[test]
fn always_on_seal_brings_a_collected_drive_to_1_4_clients() {
    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    publish_kept(&fixture, root.path(), "base", &base_history(), None);
    let env = paired(&fixture);
    let mut existing = PhysicalClient::bootstrap(&env, &fixture).expect("served after the import");
    assert_eq!(existing.mirror.drives.keys().copied().collect::<Vec<_>>(), vec![10]);
    assert_eq!(existing.sync(&env, &fixture), "no_op");

    // The Hub runs always-on collection from T on: no trust, grant or window.
    let (hub, clock) = always_on_hub(&fixture, "always-on-seal");
    assert_eq!(hub.tick(), Ok(Phase::Open));
    assert!(!hub.take_coverage_sealed(), "nothing collected yet, nothing sealed");

    // The collector closes a drive; the next check seals it and the
    // publication plans a head with it.
    let h1 = HUB_ID_BASE + 50;
    hub_rows(
        &fixture,
        &[(h1, T + 10 * MINUTE, T + 40 * MINUTE)],
        &[(HUB_ID_BASE + 50, h1, T + 20 * MINUTE)],
    );
    clock.advance(45 * 60);
    assert_eq!(hub.tick(), Ok(Phase::Open));
    assert!(hub.take_coverage_sealed(), "the closed drive is sealed");
    let (opened, closed, digest): (i64, i64, String) = fixture
        .store
        .open()
        .unwrap()
        .query_row(
            "SELECT opened_at_ms, closed_at_ms, grant_digest FROM collection_coverage
              WHERE seq >= ?1 AND sealed = 'handback'",
            [crate::db::ALWAYS_ON_COVERAGE_SEQ_BASE],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .expect("one always-on coverage row");
    assert_eq!((opened, closed, digest.as_str()), (T, T + 40 * MINUTE + 1, "always-on"));
    assert_eq!(handback(&fixture), published(PhysicalV3PublicationKind::Rotation));
    assert_eq!(existing.sync(&env, &fixture), "physical_changed_set");
    assert_eq!(existing.mirror.drives.keys().copied().collect::<Vec<_>>(), vec![10, h1]);

    // A second drive, with the head now planned with the sealed coverage.
    // Unsealed, the publication answers Current and the phone is told
    // nothing changed: the defect of the review.
    let h2 = HUB_ID_BASE + 60;
    hub_rows(
        &fixture,
        &[(h2, T + HOUR, T + HOUR + 20 * MINUTE)],
        &[(HUB_ID_BASE + 60, h2, T + HOUR + 10 * MINUTE)],
    );
    assert_eq!(handback(&fixture), HandbackPhysicalOutcome::Current, "unsealed, the head stays current");
    assert_eq!(existing.sync(&env, &fixture), "no_op", "unsealed, the phone is told nothing changed");

    // The next check seals it; the next 1.4 request returns a changed set
    // with the drive and its position.
    clock.advance(45 * 60);
    assert_eq!(hub.tick(), Ok(Phase::Open));
    assert!(hub.take_coverage_sealed(), "the second drive is sealed");
    assert_eq!(handback(&fixture), published(PhysicalV3PublicationKind::Rotation));
    assert_eq!(existing.sync(&env, &fixture), "physical_changed_set");
    assert_eq!(existing.mirror.drives.keys().copied().collect::<Vec<_>>(), vec![10, h1, h2]);
    assert_eq!(
        existing.mirror.positions.get(&(HUB_ID_BASE + 60)),
        Some(&(Some(h2), T + HOUR + 10 * MINUTE))
    );
    // A phone paired after the seal gets the new head too.
    let newly = paired(&fixture);
    let fresh = PhysicalClient::bootstrap(&newly, &fixture).expect("new head served");
    assert_eq!(fresh.mirror, existing.mirror);

    // Nothing new: the next check seals nothing and the head stays current.
    clock.advance(10 * 60);
    assert_eq!(hub.tick(), Ok(Phase::Open));
    assert!(!hub.take_coverage_sealed());
    assert_eq!(handback(&fixture), HandbackPhysicalOutcome::Current);
    assert_eq!(existing.sync(&env, &fixture), "no_op");
}

/// H1 of the second always-on review, first recipe: a drive is sealed, then
/// the collector stores the next drive before the handback publication plans
/// the head. The publication must not remove the new drive's position (it is
/// outside coverage only because its seal is still to come); the next seal
/// brings it to the phone.
#[test]
fn always_on_handback_keeps_what_was_collected_after_the_seal() {
    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    publish_kept(&fixture, root.path(), "base", &base_history(), None);
    let env = paired(&fixture);
    let mut existing = PhysicalClient::bootstrap(&env, &fixture).expect("served after the import");
    let (hub, clock) = always_on_hub(&fixture, "always-on-late-drive");
    assert_eq!(hub.tick(), Ok(Phase::Open));

    let (h1, h2) = (HUB_ID_BASE + 50, HUB_ID_BASE + 60);
    hub_rows(&fixture, &[(h1, T + 10 * MINUTE, T + 40 * MINUTE)], &[(h1, h1, T + 20 * MINUTE)]);
    clock.advance(45 * 60);
    assert_eq!(hub.tick(), Ok(Phase::Open));
    assert!(hub.take_coverage_sealed(), "the first drive is sealed");
    // The next drive reaches the store before the publication runs.
    hub_rows(
        &fixture,
        &[(h2, T + 50 * MINUTE, T + 70 * MINUTE)],
        &[(h2, h2, T + 60 * MINUTE)],
    );
    assert!(position_stored(&fixture, h2));
    assert_eq!(handback(&fixture), published(PhysicalV3PublicationKind::Rotation));
    assert!(position_stored(&fixture, h2), "the handback removed a position the Hub collected");
    assert_eq!(existing.sync(&env, &fixture), "physical_changed_set");
    assert_eq!(existing.mirror.drives.keys().copied().collect::<Vec<_>>(), vec![10, h1]);

    clock.advance(45 * 60);
    assert_eq!(hub.tick(), Ok(Phase::Open));
    assert!(hub.take_coverage_sealed(), "the second drive is sealed");
    assert_eq!(handback(&fixture), published(PhysicalV3PublicationKind::Rotation));
    assert_eq!(existing.sync(&env, &fixture), "physical_changed_set");
    assert_eq!(existing.mirror.drives.keys().copied().collect::<Vec<_>>(), vec![10, h1, h2]);
    assert_eq!(existing.mirror.positions.get(&h2), Some(&(Some(h2), T + 60 * MINUTE)));
    let fresh = PhysicalClient::bootstrap(&paired(&fixture), &fixture).expect("new head served");
    assert_eq!(fresh.mirror, existing.mirror);
}

/// H1 of the second always-on review, second recipe: the controller reads
/// whole seconds, and a drive closed in that second has its last position a
/// moment past it. The seal must hold that position, or the handback removes
/// it as outside coverage.
#[test]
fn always_on_seal_holds_a_last_position_inside_the_sealing_second() {
    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    publish_kept(&fixture, root.path(), "base", &base_history(), None);
    let env = paired(&fixture);
    let mut existing = PhysicalClient::bootstrap(&env, &fixture).expect("served after the import");
    let (hub, clock) = always_on_hub(&fixture, "always-on-same-second");
    assert_eq!(hub.tick(), Ok(Phase::Open));

    let h1 = HUB_ID_BASE + 50;
    let last = T + 45 * MINUTE + 1;
    hub_rows(
        &fixture,
        &[(h1, T + 10 * MINUTE, last)],
        &[(h1, h1, T + 20 * MINUTE), (h1 + 1, h1, last)],
    );
    clock.advance(45 * 60);
    assert_eq!(hub.tick(), Ok(Phase::Open));
    assert!(hub.take_coverage_sealed());
    assert_eq!(handback(&fixture), published(PhysicalV3PublicationKind::Rotation));
    assert!(position_stored(&fixture, h1 + 1), "the handback removed the drive's last position");
    assert_eq!(existing.sync(&env, &fixture), "physical_changed_set");
    assert_eq!(existing.mirror.positions.get(&(h1 + 1)), Some(&(Some(h1), last)));
}

/// The source history of a car driving at the take-over: drive 10 long
/// before, and drive 70 still open at T with two positions.
fn history_open_at_takeover() -> SourceDbHistory {
    let mut open = source_drive(70, T - 10 * MINUTE, T);
    open.end_date_ms = None;
    let mut source = base_history();
    source.drives.push(open);
    source.positions.extend([
        source_position(701, Some(70), T - 10 * MINUTE),
        source_position(702, Some(70), T - 5 * MINUTE),
    ]);
    source
}

/// The collector closes the inherited drive 70 at `end_ms` (it keeps its
/// source id) with Hub positions of its own at `hub_positions`, as it stores
/// and journals them, then published as live sync.
fn close_inherited_drive(fixture: &Fixture, end_ms: i64, hub_positions: &[(i64, i64)]) {
    use crate::lifecycle::{OpenSessionState, force_close_open_sessions};
    let vehicle = fixture.binding.vehicle_id;
    let record = fixture.store.load_lifecycle_state(vehicle).unwrap().expect("lifecycle state");
    let state = OpenSessionState::decode(&record.open_session_json).unwrap();
    assert_eq!(state.open_drive.as_ref().map(|drive| drive.id), Some(70), "drive 70 was open at the take-over");
    let mut closed = force_close_open_sessions(state, CAR, end_ms).unwrap();
    assert_eq!(closed.delta.drives.len(), 1, "the lifecycle closes the inherited drive");
    closed.delta.drives[0].end_date_ms = end_ms;
    fixture
        .store
        .commit_lifecycle_delta(&crate::db::LifecycleCommit {
            vehicle_id: vehicle,
            car_id: CAR,
            open_session_json: &closed.state.encode().unwrap(),
            last_observation_id: closed.state.last_observation_id,
            quarantined: false,
            updated_at_ms: end_ms,
            delta: &closed.delta,
        })
        .unwrap();
    let positions: Vec<(i64, i64, i64)> = hub_positions.iter().map(|(id, at)| (*id, 70, *at)).collect();
    hub_rows(fixture, &[], &positions);
}

/// One Hub charge (id, start, end) and its samples (id, instant), as the
/// collector stores and journals them at the charge's close, then published
/// as live sync.
fn hub_charge(fixture: &Fixture, charge: (i64, i64, i64), samples: &[(i64, i64)]) {
    let mut row = project_vehicle(&charge_history(vec![source_process(1, T, T + MINUTE)], vec![]), CAR)
        .expect("projection")
        .snapshot
        .charges[0]
        .clone();
    let vehicle = fixture.binding.vehicle_id.to_string();
    let mut connection = fixture.store.open().expect("catalogue");
    let transaction = connection.transaction().expect("transaction");
    let journal = |entity: &str, id: i64, json: &str| {
        let revision: i64 = transaction
            .query_row(
                "INSERT INTO sync_mutation_sequences(vehicle_id, next_revision) VALUES (?1, 2)
                 ON CONFLICT(vehicle_id) DO UPDATE SET next_revision = next_revision + 1
                 RETURNING next_revision - 1",
                params![vehicle.as_str()],
                |row| row.get(0),
            )
            .expect("revision");
        transaction
            .execute(
                "INSERT INTO sync_mutations(vehicle_id, revision, entity, entity_id, car_id,
                    operation, payload_json, published, claimed_until_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, 'upsert', ?6, 0, 0)",
                params![vehicle.as_str(), revision, entity, id, CAR, json],
            )
            .expect("mutation");
    };
    row.id = charge.0;
    row.start_date_ms = charge.1;
    row.end_date_ms = Some(charge.2);
    let json = serde_json::to_string(&row).expect("charge json");
    transaction
        .execute(
            "INSERT INTO materialised_charges(vehicle_id, charge_id, car_id, charge_json) VALUES (?1, ?2, ?3, ?4)",
            params![vehicle.as_str(), charge.0, CAR, json],
        )
        .expect("Hub charge");
    journal("charge", charge.0, &json);
    for (id, at_ms) in samples {
        let mut sample =
            crate::source_db_projection::project_charge_sample(&source_sample(*id, charge.0, *at_ms));
        sample.charger_power_kw = Some(11.0);
        sample.charge_energy_added_kwh = Some(2.5);
        sample.ideal_range_km = Some(310.0);
        let json = serde_json::to_string(&sample).expect("sample json");
        transaction
            .execute(
                "INSERT INTO materialised_charge_samples(vehicle_id, sample_id, charge_id, sample_json)
                 VALUES (?1, ?2, ?3, ?4)",
                params![vehicle.as_str(), id, charge.0, json],
            )
            .expect("Hub sample");
        journal("charge_sample", *id, &json);
    }
    transaction.commit().expect("commit");
    publish_sync_mutations_ahead_of_packs(
        &fixture.store,
        &fixture.gate,
        &fixture.cursor_key,
        fixture.binding.vehicle_id,
    )
    .expect("live sync of the Hub's collection");
}

/// Whether the store holds `id` in `table` (`column` its id column).
fn stored(fixture: &Fixture, table: &str, column: &str, id: i64) -> bool {
    fixture
        .store
        .open()
        .unwrap()
        .query_row(
            &format!("SELECT EXISTS(SELECT 1 FROM {table} WHERE vehicle_id = ?1 AND {column} = ?2)"),
            params![fixture.binding.vehicle_id.to_string(), id],
            |row| row.get(0),
        )
        .unwrap()
}

/// A of the third always-on review: a drive still open at the take-over
/// keeps its source id when the collector closes it, its new positions have
/// Hub ids. Its close is sealed and the positions the Hub collected reach an
/// existing and a new 1.4 client. Before the fix nothing was sealed while the
/// car stayed parked, so the phone never got them.
#[test]
fn always_on_inherited_drive_reaches_1_4_clients_once_the_hub_closes_it() {
    let source = history_open_at_takeover();
    let fixture = fixture_with_history(&source);
    let root = crate::private_tempdir().expect("stage root");
    publish_kept(&fixture, root.path(), "base", &source, None);
    let env = paired(&fixture);
    let mut existing = PhysicalClient::bootstrap(&env, &fixture).expect("served after the import");
    let (hub, clock) = always_on_hub(&fixture, "always-on-inherited");
    assert_eq!(hub.tick(), Ok(Phase::Open));

    let (p1, p2) = (HUB_ID_BASE + 40, HUB_ID_BASE + 41);
    close_inherited_drive(&fixture, T + 4 * MINUTE, &[(p1, T + 2 * MINUTE), (p2, T + 4 * MINUTE)]);
    clock.advance(10 * 60);
    assert_eq!(hub.tick(), Ok(Phase::Open));
    assert!(hub.take_coverage_sealed(), "the inherited drive's close is sealed");
    assert_eq!(handback(&fixture), published(PhysicalV3PublicationKind::Rotation));
    for id in [701, 702, p1, p2] {
        assert!(position_stored(&fixture, id), "position {id} was removed");
    }
    assert_eq!(existing.sync(&env, &fixture), "physical_changed_set");
    assert!(existing.mirror.drives.contains_key(&70));
    assert_eq!(existing.mirror.positions.get(&p1), Some(&(Some(70), T + 2 * MINUTE)));
    assert_eq!(existing.mirror.positions.get(&p2), Some(&(Some(70), T + 4 * MINUTE)));
    assert_eq!(existing.mirror.positions.get(&701).map(|position| position.0), Some(Some(70)));
    let fresh = PhysicalClient::bootstrap(&paired(&fixture), &fixture).expect("new head served");
    assert_eq!(fresh.mirror, existing.mirror);
}

/// H1 of the third always-on review, first path: an always-on build that
/// recorded no era start collected a drive and stopped before sealing it, a
/// collection window ran later, then always-on started again. The drive's
/// position is outside coverage and older than the era mark; the handback
/// publication must not remove it (provenance, not time, decides).
#[test]
fn always_on_handback_keeps_a_row_collected_before_the_era_mark() {
    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    publish_kept(&fixture, root.path(), "base", &base_history(), None);
    let env = paired(&fixture);
    let mut existing = PhysicalClient::bootstrap(&env, &fixture).expect("served after the import");
    let (d0, p0) = (HUB_ID_BASE + 5, HUB_ID_BASE + 6);
    hub_rows(&fixture, &[(d0, T + 2 * MINUTE, T + 8 * MINUTE)], &[(p0, d0, T + 5 * MINUTE)]);
    window(&fixture, 1, T + 10 * MINUTE, T + 20 * MINUTE);
    let (hub, clock) = always_on_hub_at(&fixture, "always-on-pre-era", T + 30 * MINUTE);
    assert_eq!(hub.tick(), Ok(Phase::Open));

    let (d1, p1) = (HUB_ID_BASE + 50, HUB_ID_BASE + 51);
    hub_rows(&fixture, &[(d1, T + 35 * MINUTE, T + 40 * MINUTE)], &[(p1, d1, T + 37 * MINUTE)]);
    clock.advance(15 * 60);
    assert_eq!(hub.tick(), Ok(Phase::Open));
    assert!(hub.take_coverage_sealed());
    assert_eq!(handback(&fixture), published(PhysicalV3PublicationKind::Rotation));
    assert!(position_stored(&fixture, p0), "the handback removed a row collected before the era mark");
    assert!(stored(&fixture, "materialised_drives", "drive_id", d0));
    assert_eq!(existing.sync(&env, &fixture), "physical_changed_set");
    assert_eq!(existing.mirror.positions.get(&p1), Some(&(Some(d1), T + 37 * MINUTE)));
}

/// The third always-on review's acceptance: a full day of always-on
/// collection after a take-over with a drive still open (inherited), with
/// new drives every three hours, two charges, and a drive that lands between
/// a seal and its publication. Every row the Hub collected stays in the
/// store and reaches an existing 1.4 client (and a new one, identically) and
/// the live-sync lineage; the source is never imported again.
#[test]
fn always_on_a_day_of_collection_reaches_clients_without_losing_a_row() {
    let source = history_open_at_takeover();
    let fixture = fixture_with_history(&source);
    let root = crate::private_tempdir().expect("stage root");
    publish_kept(&fixture, root.path(), "base", &source, None);
    let env = paired(&fixture);
    let mut phone = PhysicalClient::bootstrap(&env, &fixture).expect("served after the import");
    let (hub, clock) = always_on_hub(&fixture, "always-on-day");
    assert_eq!(hub.tick(), Ok(Phase::Open));

    let mut next_id = HUB_ID_BASE + 100;
    let mut take = || {
        next_id += 1;
        next_id
    };
    let mut drives = vec![10, 70];
    let mut positions = vec![701, 702];
    let mut charges = Vec::new();
    let mut samples = Vec::new();
    let mut publications = 0;
    let mut elapsed = 0;
    // A tick every ten minutes, and one at minute 4 for the inherited drive's
    // close: every session, charge and phone request falls on one of them.
    for minute in std::iter::once(4).chain((10..=24 * 60_i64).step_by(10)) {
        clock.advance(u64::try_from((minute - elapsed) * 60).expect("forward"));
        elapsed = minute;
        let now = T + minute * MINUTE;
        if minute == 4 {
            let (a, b) = (take(), take());
            close_inherited_drive(&fixture, now, &[(a, now - 2 * MINUTE), (b, now)]);
            positions.extend([a, b]);
        }
        if minute % 180 == 60 {
            let drive = take();
            let rows: Vec<(i64, i64, i64)> =
                (0..5).map(|step| (take(), drive, now - (20 - 5 * step) * MINUTE)).collect();
            hub_rows(&fixture, &[(drive, now - 25 * MINUTE, now)], &rows);
            drives.push(drive);
            positions.extend(rows.iter().map(|row| row.0));
        }
        if minute == 650 || minute == 1300 {
            let charge = take();
            let rows: Vec<(i64, i64)> = (0..4).map(|step| (take(), now - (45 - 15 * step) * MINUTE)).collect();
            hub_charge(&fixture, (charge, now - 60 * MINUTE, now), &rows);
            charges.push(charge);
            samples.extend(rows.iter().map(|row| row.0));
        }
        assert_eq!(hub.tick(), Ok(Phase::Open), "minute {minute}");
        if hub.take_coverage_sealed() {
            if minute == 420 {
                // The next drive lands after the seal, before its publication.
                let (drive, position) = (take(), take());
                hub_rows(&fixture, &[(drive, now + 10_000, now + 40_000)], &[(position, drive, now + 20_000)]);
                drives.push(drive);
                positions.push(position);
            }
            let outcome = handback(&fixture);
            assert!(
                matches!(outcome, HandbackPhysicalOutcome::Published(_)),
                "minute {minute}: {outcome:?}"
            );
            publications += 1;
        }
        if minute % 120 == 0 {
            phone.sync(&env, &fixture);
        }
        if minute == 10 {
            // The car is parked after the inherited drive: its Hub positions
            // reach the phone with no later session to carry them (A).
            assert_eq!(phone.sync(&env, &fixture), "physical_changed_set");
            for id in &positions {
                assert!(phone.mirror.positions.contains_key(id), "position {id} not served after the close");
            }
        }
    }
    assert!(publications >= 11, "every session was sealed and published: {publications}");
    phone.sync(&env, &fixture);

    for id in &drives {
        assert!(stored(&fixture, "materialised_drives", "drive_id", *id), "drive {id} lost");
        assert!(phone.mirror.drives.contains_key(id), "drive {id} never reached the 1.4 client");
    }
    for id in &positions {
        assert!(position_stored(&fixture, *id), "position {id} lost");
        assert!(phone.mirror.positions.contains_key(id), "position {id} never reached the 1.4 client");
    }
    for id in &charges {
        assert!(stored(&fixture, "materialised_charges", "charge_id", *id), "charge {id} lost");
        assert!(phone.mirror.charges.contains_key(id), "charge {id} never reached the 1.4 client");
    }
    for id in &samples {
        assert!(stored(&fixture, "materialised_charge_samples", "sample_id", *id), "sample {id} lost");
        assert!(phone.mirror.samples.contains_key(id), "sample {id} never reached the 1.4 client");
    }
    assert_eq!(phone.mirror.drives.get(&70).map(|drive| drive.1), Some(T + 4 * MINUTE), "the Hub's close");
    let fresh = PhysicalClient::bootstrap(&paired(&fixture), &fixture).expect("new head served");
    assert_eq!(fresh.mirror, phone.mirror, "a new phone gets the same day");
    let live = client(&fixture);
    for id in &drives[1..] {
        assert!(live.drives.contains_key(id), "drive {id} missing from the live-sync lineage");
    }
    for id in &positions {
        assert!(live.positions.contains_key(id), "position {id} missing from the live-sync lineage");
    }
    assert_eq!(handback(&fixture), HandbackPhysicalOutcome::Current, "nothing left to publish");
    // The source is history up to the take-over: no import starts.
    assert!(matches!(
        fixture.store.begin_import_generation(fixture.binding.account_id, fixture.binding.vehicle_id, CAR, T + 24 * HOUR),
        Err(crate::db::StoreError::AlwaysOnRecorder { .. })
    ));
}

/// Integration of always-on with the live batch: an always-on Hub that took
/// over the login is the recorder, so no source import, history refresh or
/// live overlay catch-up runs; a drive the Hub collects and closes still
/// reaches phones from the Hub's own rows. A hub-sync-v1@1.7.0 phone holding
/// the wait route is woken by the sealed head and its next `changes-since`
/// carries the drive; a 1.4 phone gets it as a changed set. Synthetic data.
#[test]
fn always_on_recorder_wakes_a_waiting_1_7_phone_and_sends_a_1_4_phone_the_collected_drive() {
    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    publish_kept(&fixture, root.path(), "base", &base_history(), None);
    let older = paired(&fixture);
    let mut phone_1_4 = PhysicalClient::bootstrap(&older, &fixture).expect("served after the import");
    let newer = paired(&fixture);
    let mut phone_1_7 = PhysicalClient::bootstrap(&newer, &fixture).expect("served after the import");

    // Always-on with the service's login claims: no login, not the recorder.
    let claims = crate::private_tempdir().expect("claims");
    let clock = Arc::new(ManualClock::new(T / 1000));
    let data = fixture._temporary.path().to_path_buf();
    let hub = WindowController::start_always_on_with_login_claims(
        WindowConfig {
            dir: data.join("window"),
            claim_path: data.join("claim/host-claim.lock"),
            host_id: "always-on-live-wait".to_owned(),
        },
        WindowDeps {
            clock: clock.clone(),
            anchor: Arc::new(MemoryAnchor::new()),
            probe: Arc::new(ManualProbe::new(0.0)),
            gate: EgressGate::new(clock.clone()),
            handback: Arc::new(NoHighWater),
        },
        Some(claims.path().join("home/.local/state/tesatlas-hub/logins")),
    );
    let recorder = || crate::db::always_on_recorder_since(&fixture.store.open().unwrap()).unwrap();
    assert_eq!(hub.tick(), Ok(Phase::Open));
    assert_eq!(recorder(), None, "no login yet");

    // The take-over stores the source's login (a synthetic owner pair).
    take_over_login(&fixture);
    clock.advance(10 * 60);
    assert_eq!(hub.tick(), Ok(Phase::Open));
    assert!(recorder().is_some(), "with the login the Hub is the recorder");
    assert!(matches!(
        fixture.store.begin_import_generation(fixture.binding.account_id, fixture.binding.vehicle_id, CAR, T + HOUR),
        Err(crate::db::StoreError::AlwaysOnRecorder { .. })
    ));

    // The 1.7 phone holds the wait route at the state it was told.
    let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
    let wait = |query: String| {
        let (app, bearer) = (newer.app.clone(), newer.bearer.clone());
        let uri = format!("/v1/vehicles/{}/sync/wait?{query}", fixture.binding.vehicle_id);
        runtime.spawn(async move {
            use http_body_util::BodyExt;
            use tower::ServiceExt;
            let request = axum::http::Request::builder()
                .uri(uri)
                .header(axum::http::header::AUTHORIZATION, format!("Bearer {bearer}"))
                .header(crate::server::SYNC_PROFILE_HEADER, "hub-sync-v1@1.7.0")
                .body(axum::body::Body::empty())
                .unwrap();
            let response = app.oneshot(request).await.unwrap();
            let status = response.status();
            let body = response.into_body().collect().await.unwrap().to_bytes();
            (status, serde_json::from_slice::<serde_json::Value>(&body).unwrap_or_default())
        })
    };
    let (status, told) = runtime.block_on(wait("after_live_sequence=0&timeout_s=5".to_owned())).unwrap();
    assert_eq!(status, axum::http::StatusCode::OK);
    let (live, head) = (told["live_sequence"].as_u64().unwrap(), told["head_sequence"].as_u64().unwrap());
    let held = wait(format!("after_live_sequence={live}&after_head_sequence={head}&timeout_s=25"));
    std::thread::sleep(std::time::Duration::from_millis(600));
    assert!(!held.is_finished(), "nothing new: the wait is held");

    // The collector closes a drive; the next check seals it and the head
    // is published from the Hub's own rows.
    let (drive, position) = (HUB_ID_BASE + 70, HUB_ID_BASE + 71);
    hub_rows(&fixture, &[(drive, T + 15 * MINUTE, T + 40 * MINUTE)], &[(position, drive, T + 25 * MINUTE)]);
    clock.advance(45 * 60);
    assert_eq!(hub.tick(), Ok(Phase::Open));
    assert!(hub.take_coverage_sealed(), "the closed drive is sealed");
    assert_eq!(handback(&fixture), published(PhysicalV3PublicationKind::Rotation));

    let (status, woke) = runtime
        .block_on(async { tokio::time::timeout(std::time::Duration::from_secs(10), held).await })
        .expect("the held wait woke within 10 s")
        .unwrap();
    assert_eq!(status, axum::http::StatusCode::OK, "{woke}");
    assert!(woke["head_sequence"].as_u64().unwrap() > head, "a new head: {woke}");
    assert_ne!(woke["live_sequence"].as_u64().unwrap(), live);
    assert_eq!(phone_1_7.sync(&newer, &fixture), "physical_changed_set");
    assert_eq!(phone_1_7.mirror.positions.get(&position), Some(&(Some(drive), T + 25 * MINUTE)));
    assert_eq!(phone_1_4.sync(&older, &fixture), "physical_changed_set");
    assert!(phone_1_4.mirror.drives.contains_key(&drive));
    assert_eq!(phone_1_4.mirror, phone_1_7.mirror);
    assert!(position_stored(&fixture, position), "the Hub's row is kept");
}

/// The take-over: the store holds the source's login (a synthetic owner pair).
fn take_over_login(fixture: &Fixture) {
    fixture
        .store
        .open()
        .unwrap()
        .execute(
            "INSERT INTO credential_pairs(account_id, slot, origin, refresh_owner, generation, access_envelope,
                 refresh_envelope, refresh_present, refresh_fingerprint, expires_at, next_refresh_at, client_id,
                 region, migrated, written_at_ms)
             VALUES (1, 'owner_api', 'source_token', 'hub', ?1, zeroblob(68), zeroblob(68), 1, zeroblob(32),
                 ?2, ?3, NULL, NULL, 0, ?3)",
            params![Uuid::from_u128(0x7a).to_string(), T / 1000 + 8 * 3600, T / 1000],
        )
        .expect("taken-over login");
}

/// The owner's daily hand-back (record overnight, history-only by day): the
/// recorder's Hub is started again on a history-only configuration, with no
/// `[collector]` and so no window controller. Its start hands the recording
/// back, so the next history refresh imports the source again; the drives the
/// Hub collected in the era, sealed and not yet sealed, stay in the store.
#[test]
fn always_on_a_history_only_start_hands_back_and_the_refresh_keeps_the_era() {
    let fixture = fixture();
    let root = crate::private_tempdir().expect("stage root");
    publish_kept(&fixture, root.path(), "base", &base_history(), None);
    let claims = crate::private_tempdir().expect("claims");
    let clock = Arc::new(ManualClock::new(T / 1000));
    let data = fixture._temporary.path().to_path_buf();
    let hub = WindowController::start_always_on_with_login_claims(
        WindowConfig {
            dir: data.join("window"),
            claim_path: data.join("claim/host-claim.lock"),
            host_id: "synthetic-private-handback-marker".to_owned(),
        },
        WindowDeps {
            clock: clock.clone(),
            anchor: Arc::new(MemoryAnchor::new()),
            probe: Arc::new(ManualProbe::new(0.0)),
            gate: EgressGate::new(clock.clone()),
            handback: Arc::new(NoHighWater),
        },
        Some(claims.path().join("home/.local/state/tesatlas-hub/logins")),
    );
    let recorder = || crate::db::always_on_recorder_since(&fixture.store.open().unwrap()).unwrap();
    let refused = || {
        matches!(
            fixture.store.begin_import_generation(
                fixture.binding.account_id,
                fixture.binding.vehicle_id,
                CAR,
                T + 4 * HOUR
            ),
            Err(crate::db::StoreError::AlwaysOnRecorder { .. })
        )
    };
    take_over_login(&fixture);
    assert_eq!(hub.tick(), Ok(Phase::Open));
    assert!(recorder().is_some(), "with the login the Hub is the recorder");

    // The Hub collects a drive and seals it, then a second drive it has not
    // sealed when the owner stops it.
    let (d1, p1) = (HUB_ID_BASE + 80, HUB_ID_BASE + 81);
    hub_rows(&fixture, &[(d1, T + 15 * MINUTE, T + 40 * MINUTE)], &[(p1, d1, T + 25 * MINUTE)]);
    clock.advance(45 * 60);
    assert_eq!(hub.tick(), Ok(Phase::Open));
    assert!(hub.take_coverage_sealed(), "the first drive is sealed");
    assert_eq!(handback(&fixture), published(PhysicalV3PublicationKind::Rotation));
    let (d2, p2) = (HUB_ID_BASE + 90, HUB_ID_BASE + 91);
    hub_rows(&fixture, &[(d2, T + 50 * MINUTE, T + 70 * MINUTE)], &[(p2, d2, T + 60 * MINUTE)]);
    drop(hub);
    assert!(refused(), "stopped, the store is still the recorder");

    // The hand-back: a history-only configuration, as the owner's VPS uses.
    let text = format!(
        "data_dir = '{}'\nbind = '127.0.0.1:8080'\n[collector.legacy_auth]\nenabled = false\n\
         [import_source]\nmode = 'history-only'\n",
        data.display()
    );
    let (config, _) = crate::config::HubConfig::from_exact_bytes(text.as_bytes()).expect("history-only config");
    assert!(config.is_history_only());
    // The start preflight admits the store with the Hub's login and its
    // always-on state, as `serve` runs it before the hand-back.
    crate::platform::start_preflight::preflight_history_only(&config)
        .expect("the history-only start admits the always-on store");
    crate::test_log_capture::arm();
    let handed_back = crate::runtime::operator::authority::hand_back_always_on_at_start(&config);
    let journal = crate::test_log_capture::disarm();
    assert!(handed_back, "the history-only start hands the recording back");
    assert!(journal.contains("always-on recording handed back"), "{journal}");
    assert!(journal.contains("physical 1.4 head refused: it was planned with other coverage"), "{journal}");
    assert!(!journal.contains("synthetic-private-handback-marker"), "{journal}");
    assert!(!journal.contains(&fixture.binding.vehicle_id.to_string()), "{journal}");
    assert!(!journal.contains("vehicle_id="), "{journal}");
    assert!(!journal.contains("snapshot_id="), "{journal}");
    assert_eq!(recorder(), None, "handed back");
    assert!(
        crate::db::always_on_era_start(&fixture.store.open().unwrap()).unwrap().is_some(),
        "the era mark stays"
    );

    // The next history refresh imports the source again, with a drive the
    // source recorded after the hand-back, and keeps every row of the era.
    let mut refreshed = base_history();
    let mut later = refreshed.drives[0].clone();
    later.id = 11;
    later.start_date_ms = T + 3 * HOUR;
    later.end_date_ms = Some(T + 3 * HOUR + 10 * MINUTE);
    refreshed.drives.push(later);
    import_drives(&fixture, root.path(), "refresh", &refreshed, T + 4 * HOUR);
    assert!(stored(&fixture, "materialised_drives", "drive_id", 11), "the source is imported again");
    for (drive, position) in [(d1, p1), (d2, p2)] {
        assert!(stored(&fixture, "materialised_drives", "drive_id", drive), "Hub drive {drive} lost");
        assert!(position_stored(&fixture, position), "Hub position {position} lost");
    }
    assert!(
        !crate::runtime::operator::authority::hand_back_always_on_at_start(&config),
        "nothing left to hand back"
    );
}

#[test]
fn handback_withheld_log_omits_reason_and_vehicle_id() {
    let (fixture, _root, _env) = planned_then_refused(true);
    let vehicle = fixture.binding.vehicle_id;
    let kept = fixture.store.physical_v3_kept(vehicle).unwrap().unwrap();
    let archive = kept.archive.as_ref().expect("kept archive");
    let path = physical_kept_dir(&fixture.store).join(kept_archive_name(vehicle, archive.generation));
    std::fs::remove_file(path).expect("remove synthetic archive");

    crate::test_log_capture::arm();
    let outcome = handback(&fixture);
    let journal = crate::test_log_capture::disarm();
    let HandbackPhysicalOutcome::Withheld(reason) = outcome else {
        panic!("missing archive must withhold the head");
    };
    assert!(reason.contains("kept archive"), "{reason}");
    assert!(journal.contains("the 1.4 head was not planned after the handback"), "{journal}");
    assert!(journal.contains("physical 1.4 head refused: it was planned with other coverage"), "{journal}");
    assert!(!journal.contains(&reason), "{journal}");
    assert!(!journal.contains(&vehicle.to_string()), "{journal}");
    assert!(!journal.contains("vehicle_id="), "{journal}");
    assert!(!journal.contains("snapshot_id="), "{journal}");
}

#[test]
fn import_publication_log_category_omits_refusal_text() {
    let outcome = ImportPublicationOutcome::Refused("synthetic-private-handback-marker".into());
    assert_eq!(import_publication_category(&outcome), "refused");
}

// The owner's daily cycle (DEC-050 fix round of the hand-back).
#[path = "always_on_daily_cycle_tests.rs"]
mod daily_cycle;
