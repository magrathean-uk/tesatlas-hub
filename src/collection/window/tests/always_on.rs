// SPDX-License-Identifier: AGPL-3.0-only

//! Always-on collection (`[collector] mode = "always_on"`, non-macOS builds):
//! the controller needs no trust, anchor, time probe or grant, the gate is
//! open from service start, the supervisor starts the collector at once and
//! restarts it with backoff, and the window verbs are refused. On macOS the
//! controller keeps the gate shut (H6 of the second always-on review): the
//! tests that need it open run on other systems only.
#![cfg_attr(target_os = "macos", allow(dead_code, unused_imports))]

use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

use super::support::{FakeSlot, HOST, Rig};
use crate::collection::window::{
    ALWAYS_ON_HORIZON_SECONDS, ALWAYS_ON_RENEW_SECONDS, AnchorStore, CredentialCustody, EgressGate,
    NoHighWater, OffsetProbe, PermitKind, Phase, Provider, Supervisor, WindowConfig,
    WindowController, WindowDeps, refusal::Refusal, state::CloseReason,
};

/// An anchor that fails the test if the controller ever asks it.
struct UnusedAnchor;

impl AnchorStore for UnusedAnchor {
    fn read(&self, _name: &str) -> Result<Option<String>, Refusal> {
        panic!("always-on collection read an anchor")
    }

    fn write(&self, _name: &str, _value: &str) -> Result<(), Refusal> {
        panic!("always-on collection wrote an anchor")
    }
}

/// A time probe that fails the test if the controller ever asks it.
struct UnusedProbe;

impl OffsetProbe for UnusedProbe {
    fn offset_seconds(&self) -> Result<f64, Refusal> {
        panic!("always-on collection probed the network time")
    }
}

pub(super) fn always_on(rig: &Rig) -> Arc<WindowController> {
    Arc::new(WindowController::start_always_on(
        WindowConfig {
            dir: rig.window_dir(),
            claim_path: rig.claim_path(),
            host_id: HOST.to_owned(),
        },
        WindowDeps {
            clock: rig.clock.clone(),
            anchor: Arc::new(UnusedAnchor),
            probe: Arc::new(UnusedProbe),
            gate: EgressGate::new(rig.clock.clone()),
            handback: Arc::new(NoHighWater),
        },
    ))
}

fn assert_sends(controller: &WindowController) {
    for provider in [Provider::Legacy, Provider::Fleet] {
        for kind in [
            PermitKind::Request,
            PermitKind::Stream,
            PermitKind::TokenExchange,
        ] {
            controller
                .gate()
                .permit(provider, kind)
                .unwrap_or_else(|refusal| panic!("{provider:?} {kind:?} refused: {refusal}"));
        }
    }
}

const DAY: u64 = 24 * 60 * 60;

#[cfg(not(target_os = "macos"))]
#[test]
fn always_on_start_needs_no_trust_anchor_probe_or_grant() {
    let rig = Rig::new();
    let controller = always_on(&rig);
    let status = controller.status();
    assert!(controller.is_always_on());
    assert!(status.always_on);
    assert_eq!(status.phase, Phase::Open);
    assert!(!status.trusted && !status.faulted);
    assert_eq!(
        (status.seq, status.deadline, status.grant_digest),
        (None, None, None)
    );
    assert_sends(&controller);
    assert_eq!(
        controller.gate().window_seq(),
        None,
        "no window's intake latencies"
    );
    // Ticks run no clock check and no time probe (the probe panics if asked),
    // and the gate stays open across days with no window.
    for _ in 0..10 {
        rig.clock.advance(DAY);
        assert_eq!(controller.tick(), Ok(Phase::Open));
        assert_sends(&controller);
    }
    assert_eq!(
        controller.next_wakeup_seconds(),
        crate::collection::window::SUPERVISOR_POLL_SECONDS
    );
    // Nothing of the window model was written.
    for name in ["state.json", "trust.json", "ledger.jsonl"] {
        assert!(rig.read(name).is_empty(), "{name} was written");
    }
}

#[cfg(not(target_os = "macos"))]
#[test]
fn always_on_refuses_window_verbs_and_import_admission() {
    let rig = Rig::new();
    let controller = always_on(&rig);
    assert_eq!(controller.trust(&rig.trust), Err(Refusal::AlwaysOn));
    let grant = rig.grant(0, 3_600);
    assert_eq!(controller.open(&grant).unwrap_err(), Refusal::AlwaysOn);
    assert_eq!(Refusal::AlwaysOn.code(), "always_on");
    // A close (an operator's, or a collector's relogin) closes nothing.
    controller.close(CloseReason::OperatorClose);
    assert_eq!(controller.status().phase, Phase::Open);
    assert_sends(&controller);
    // Collection never stops on its own, so the import lock is never free:
    // no import, repair pass or recovery runs beside it under that lock.
    assert_eq!(
        controller.import_guard().unwrap_err(),
        Refusal::WindowActive
    );
}

#[cfg(not(target_os = "macos"))]
#[test]
fn always_on_gate_renews_before_its_horizon_and_reopens_after_a_clock_jump() {
    let rig = Rig::new();
    let controller = always_on(&rig);
    let held = controller
        .gate()
        .permit(Provider::Legacy, PermitKind::Request)
        .expect("permit");
    let horizon = Duration::from_secs(ALWAYS_ON_HORIZON_SECONDS as u64);
    assert_eq!(held.time_left(), horizon);
    // Inside the renewal margin a tick opens the gate to a new horizon.
    let to_margin = (ALWAYS_ON_HORIZON_SECONDS - ALWAYS_ON_RENEW_SECONDS) as u64;
    rig.clock.advance(to_margin);
    assert_eq!(controller.tick(), Ok(Phase::Open));
    let renewed = controller
        .gate()
        .permit(Provider::Legacy, PermitKind::Request)
        .expect("permit after renewal");
    assert_eq!(renewed.time_left(), horizon);
    assert!(
        !held.is_cancelled(),
        "a renewal cuts no permit already held"
    );
    // A wall step past the horizon latches the gate as any deadline does;
    // the next tick opens it again.
    rig.clock.shift_wall(2 * ALWAYS_ON_HORIZON_SECONDS);
    assert!(
        controller
            .gate()
            .permit(Provider::Legacy, PermitKind::Request)
            .is_err()
    );
    assert!(renewed.is_cancelled(), "the latch cut the held permit");
    assert_eq!(controller.tick(), Ok(Phase::Open));
    assert_sends(&controller);
}

#[cfg(not(target_os = "macos"))]
#[test]
fn always_on_closure_hint_checks_the_store_once_before_the_minute() {
    use super::import_seam_coverage::{data_dir, raw, store_with_vehicles};
    use super::seam_repair_handback::collect_open_session;
    let rig = Rig::new();
    let (store, a, b) = store_with_vehicles(&rig);
    let db = || raw(&data_dir(&rig));
    let start = super::support::T0 * 1000;
    let controller = always_on(&rig);
    let slot = FakeSlot::default();
    let mut supervisor =
        Supervisor::new(controller.clone(), slot.clone()).with_custody(CredentialCustody::new());
    assert!(supervisor.step().collector_running);
    collect_open_session(&store, &a, false, start + 1000);
    hub_drive(&db(), &b, 1, start + 1500, start + 8000);
    rig.clock.advance(10);
    assert!(supervisor.step().collector_running);
    assert!(!controller.take_coverage_sealed());

    // The signal is a hint. A's open charge must stay open while B gets
    // a new head on the next supervisor pass.
    slot.log.lock().unwrap().session_closed = true;
    rig.clock.advance(5);
    assert!(supervisor.step().collector_running);
    assert!(controller.take_coverage_sealed());
    // The seal ends just after B's newest stored row, not at the clock.
    assert_eq!(seals(&db()), vec![(b.clone(), start, start + 8001)]);
    assert!(!slot.log.lock().unwrap().session_closed);

    // No signal for the next close. Idle ticks stay cheap, then the
    // ordinary periodic check picks it up even if the hint was lost.
    hub_drive(&db(), &b, 2, start + 16000, start + 27000);
    rig.clock.advance(15);
    supervisor.step();
    assert!(!controller.take_coverage_sealed());
    rig.clock.advance(60);
    supervisor.step();
    assert!(controller.take_coverage_sealed());
    assert_eq!(seals(&db()).len(), 2);
}

#[cfg(not(target_os = "macos"))]
#[test]
fn always_on_supervisor_starts_the_collector_at_once_and_restarts_it_with_backoff() {
    let rig = Rig::new();
    let controller = always_on(&rig);
    let slot = FakeSlot::default();
    let mut supervisor =
        Supervisor::new(controller.clone(), slot.clone()).with_custody(CredentialCustody::new());
    // Service start: the first step starts the collector, no window needed.
    let report = supervisor.step();
    assert_eq!(report.phase, Phase::Open);
    assert!(report.collector_running);
    assert_eq!(slot.log.lock().unwrap().starts, 1);
    // The collector fails: the next step notes it and waits out the backoff.
    slot.log.lock().unwrap().running = false;
    assert!(!supervisor.step().collector_running);
    assert_eq!(
        slot.log.lock().unwrap().starts,
        1,
        "no restart inside the backoff"
    );
    rig.clock.advance(5);
    assert!(
        supervisor.step().collector_running,
        "restarted after the backoff"
    );
    assert_eq!(slot.log.lock().unwrap().starts, 2);
    // A start that fails backs off too, then succeeds.
    {
        let mut log = slot.log.lock().unwrap();
        log.running = false;
        log.fail_starts = 1;
    }
    // The exit is noted (second failure: 8 s), then the start fails (third
    // failure: 16 s), then the next start after that backoff succeeds.
    assert!(!supervisor.step().collector_running);
    rig.clock.advance(10);
    assert!(!supervisor.step().collector_running);
    assert_eq!(
        slot.log.lock().unwrap().starts,
        2,
        "the failed start counted no run"
    );
    rig.clock.advance(10);
    assert!(
        !supervisor.step().collector_running,
        "still inside the 16 s backoff"
    );
    rig.clock.advance(10);
    assert!(supervisor.step().collector_running);
    assert_eq!(slot.log.lock().unwrap().starts, 3);
    // A run that lasts past the backoff cap clears the failure count, and a
    // later day still keeps the collector running with no window.
    rig.clock.advance(DAY);
    assert!(supervisor.step().collector_running);
    assert_eq!(
        slot.log.lock().unwrap().stops,
        0,
        "nothing stopped the collector"
    );
}

#[cfg(not(target_os = "macos"))]
#[test]
fn always_on_custody_stops_the_collector_until_it_is_released() {
    let rig = Rig::new();
    let controller = always_on(&rig);
    let slot = FakeSlot::default();
    let custody = CredentialCustody::new();
    let supervisor = Arc::new(Mutex::new(
        Supervisor::new(controller, slot.clone()).with_custody(custody.clone()),
    ));
    assert!(supervisor.lock().unwrap().step().collector_running);
    // A credential operation (sign-in, recovery, purge) asks for custody;
    // each wake steps the supervisor, which stops the collector and grants it.
    let stepper = Arc::clone(&supervisor);
    let kick = move || {
        stepper.lock().unwrap().step();
    };
    let guard = custody
        .acquire(Duration::from_secs(5), &kick)
        .expect("custody granted");
    assert!(!slot.log.lock().unwrap().running, "the collector stopped");
    rig.clock.advance(120);
    supervisor.lock().unwrap().step();
    assert_eq!(
        slot.log.lock().unwrap().starts,
        1,
        "no start while custody is held"
    );
    drop(guard);
    assert!(
        supervisor.lock().unwrap().step().collector_running,
        "started again"
    );
    assert_eq!(slot.log.lock().unwrap().starts, 2);
}

/// Item 3 of always-on collection: the production build has no route that
/// wakes a car or sends it a command. Every request line naming a wake or a
/// command endpoint in the crate's non-test sources sits in a function
/// compiled only for tests (`#[cfg(test)]`); a detection that only reads a
/// path (`.contains(`) is not a route. The legacy actions are also refused at
/// compile time (`LegacyVehicleAction::is_permitted`), and the Fleet client's
/// `wake` and `execute` refuse before any request is prepared.
#[test]
fn production_sources_build_no_vehicle_command_or_wake_route() {
    fn walk(dir: &std::path::Path, files: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(dir).expect("read src") {
            let path = entry.expect("entry").path();
            if path.is_dir() {
                if path.file_name().is_some_and(|name| name != "tests") {
                    walk(&path, files);
                }
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                files.push(path);
            }
        }
    }
    fn test_only_file(path: &std::path::Path) -> bool {
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("");
        name.ends_with("tests.rs")
            || name.ends_with("_test.rs")
            || name.contains("test_support")
            || name.contains("test_peer")
    }
    fn is_fn_line(line: &str) -> bool {
        let words: Vec<&str> = line.split_whitespace().collect();
        let position = words.iter().position(|word| *word == "fn");
        position.is_some_and(|at| {
            words[..at].iter().all(|word| {
                matches!(*word, "pub" | "async" | "const" | "unsafe") || word.starts_with("pub(")
            })
        })
    }
    fn indent(line: &str) -> usize {
        line.len() - line.trim_start().len()
    }
    let route = |line: &str| {
        let quoted = line.split('"').skip(1).step_by(2);
        quoted.into_iter().any(|text| {
            text.contains("wake_up") || text.contains("command/") || text.contains("signed_command")
        }) && !line.contains(".contains(")
    };
    let mut files = Vec::new();
    walk(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut files,
    );
    let mut checked = 0;
    let mut offending = Vec::new();
    for path in files.iter().filter(|path| !test_only_file(path)) {
        let text = std::fs::read_to_string(path).expect("source");
        let lines: Vec<&str> = text.lines().collect();
        for (number, line) in lines.iter().enumerate().filter(|(_, line)| route(line)) {
            checked += 1;
            let Some(fn_at) = (0..number)
                .rev()
                .find(|at| is_fn_line(lines[*at]) && indent(lines[*at]) < indent(line))
            else {
                offending.push(format!("{}:{}", path.display(), number + 1));
                continue;
            };
            let test_only = (0..fn_at)
                .rev()
                .map(|at| lines[at].trim())
                .take_while(|above| above.starts_with("#[") || above.starts_with("///"))
                .any(|above| above == "#[cfg(test)]");
            if !test_only {
                offending.push(format!("{}:{}", path.display(), number + 1));
            }
        }
    }
    assert!(
        checked >= 1,
        "the scan finds the one test-only route, the Fleet wake ({checked})"
    );
    assert!(
        offending.is_empty(),
        "wake or command routes outside test code: {offending:?}"
    );
}

/// The window model is unchanged: a controller started the usual way is
/// Closed, untrusted and sends nothing.
#[test]
fn windows_mode_stays_closed_without_a_window() {
    let rig = Rig::new();
    let (controller, _) = rig.start_hub();
    assert!(!controller.is_always_on());
    let status = controller.status();
    assert!(!status.always_on);
    assert_eq!(status.phase, Phase::Closed);
    assert!(
        controller
            .gate()
            .permit(Provider::Legacy, PermitKind::Request)
            .is_err()
    );
}


/// An always-on controller on `window_dir`, claiming at the rig's per-user
/// claim path: two of them are two Hubs of one user in two data directories.
fn always_on_at(rig: &Rig, window_dir: std::path::PathBuf) -> WindowController {
    WindowController::start_always_on(
        WindowConfig {
            dir: window_dir,
            claim_path: rig.claim_path(),
            host_id: HOST.to_owned(),
        },
        WindowDeps {
            clock: rig.clock.clone(),
            anchor: Arc::new(UnusedAnchor),
            probe: Arc::new(UnusedProbe),
            gate: EgressGate::new(rig.clock.clone()),
            handback: Arc::new(NoHighWater),
        },
    )
}

/// High 2 of the always-on review: a second always-on Hub of the same user
/// (another data directory) does not hold the per-user collection claim, so
/// its gate stays shut, its phase reads Closed (no collector starts) and it
/// sends nothing; it takes the claim once the first Hub lets it go.
#[cfg(not(target_os = "macos"))]
#[test]
fn always_on_second_hub_of_the_user_neither_collects_nor_refreshes() {
    let rig = Rig::new();
    let first = always_on_at(&rig, rig.tmp.path().join("first/window"));
    let second = always_on_at(&rig, rig.tmp.path().join("second/window"));
    assert_eq!(first.status().phase, Phase::Open);
    assert_sends(&first);
    assert_eq!(second.status().phase, Phase::Closed);
    for _ in 0..3 {
        rig.clock.advance(60);
        assert_eq!(second.tick(), Ok(Phase::Closed));
        for kind in [PermitKind::Request, PermitKind::Stream, PermitKind::TokenExchange] {
            assert!(
                second.gate().permit(Provider::Legacy, kind).is_err(),
                "{kind:?} passed the second Hub's gate"
            );
        }
    }
    // A window-mode Hub of the user would be refused the same claim.
    assert!(matches!(
        crate::collection::window::HostClaim::acquire(&rig.claim_path()),
        Err(Refusal::CollectorBusy)
    ));
    // The supervisor of the second Hub starts no collector.
    let slot = FakeSlot::default();
    let mut supervisor =
        Supervisor::new(Arc::new(second), slot.clone()).with_custody(CredentialCustody::new());
    let report = supervisor.step();
    assert_eq!(report.phase, Phase::Closed);
    assert_eq!(slot.log.lock().unwrap().starts, 0, "no collector on the second Hub");
    drop(first);
    let report = supervisor.step();
    assert_eq!(report.phase, Phase::Open, "the claim passed to the second Hub");
    assert_eq!(slot.log.lock().unwrap().starts, 1);
}

/// H6 of the second always-on review: on macOS the controller itself keeps
/// the always-on gate shut, whatever a library caller builds.
#[cfg(target_os = "macos")]
#[test]
fn always_on_gate_stays_shut_on_macos() {
    let rig = Rig::new();
    let controller = always_on(&rig);
    assert_eq!(controller.status().phase, Phase::Closed);
    rig.clock.advance(60);
    assert_eq!(controller.tick(), Ok(Phase::Closed));
    for kind in [PermitKind::Request, PermitKind::Stream, PermitKind::TokenExchange] {
        assert!(controller.gate().permit(Provider::Legacy, kind).is_err(), "{kind:?} passed");
    }
}

pub(super) fn hub_drive(connection: &rusqlite::Connection, vehicle: &str, offset: i64, start_ms: i64, end_ms: i64) {
    connection
        .execute(
            "INSERT INTO materialised_drives(vehicle_id, drive_id, car_id, drive_json) VALUES (?1, ?2, 1, ?3)",
            rusqlite::params![
                vehicle,
                crate::db::hub_ids::HUB_ID_BASE + offset,
                format!("{{\"start_date_ms\": {start_ms}, \"end_date_ms\": {end_ms}}}")
            ],
        )
        .unwrap();
}

fn hub_charge(connection: &rusqlite::Connection, vehicle: &str, offset: i64, start_ms: i64, end_ms: i64) {
    connection
        .execute(
            "INSERT INTO materialised_charges(vehicle_id, charge_id, car_id, charge_json) VALUES (?1, ?2, 1, ?3)",
            rusqlite::params![
                vehicle,
                crate::db::hub_ids::HUB_ID_BASE + offset,
                format!("{{\"start_date_ms\": {start_ms}, \"end_date_ms\": {end_ms}}}")
            ],
        )
        .unwrap();
}

fn hub_position(connection: &rusqlite::Connection, vehicle: &str, offset: i64, drive: Option<i64>, date_ms: i64) {
    let base = crate::db::hub_ids::HUB_ID_BASE;
    connection
        .execute(
            "INSERT INTO materialised_positions(vehicle_id, position_id, drive_id, car_id, position_json)
             VALUES (?1, ?2, ?3, 1, ?4)",
            rusqlite::params![
                vehicle,
                base + offset,
                drive.map(|drive| base + drive),
                format!("{{\"date_ms\": {date_ms}}}")
            ],
        )
        .unwrap();
}

/// The always-on seals in the store, oldest first: (vehicle, since, until).
pub(super) fn seals(connection: &rusqlite::Connection) -> Vec<(String, i64, i64)> {
    let mut statement = connection
        .prepare(
            "SELECT vehicle_ends_json, opened_at_ms, closed_at_ms FROM collection_coverage
              WHERE grant_digest = 'always-on' AND sealed = 'handback' ORDER BY seq",
        )
        .unwrap();
    statement
        .query_map([], |row| {
            let ends: String = row.get(0)?;
            Ok((ends, row.get(1)?, row.get(2)?))
        })
        .unwrap()
        .map(|row| {
            let (ends, since, until) = row.unwrap();
            let ends: serde_json::Map<String, serde_json::Value> = serde_json::from_str(&ends).unwrap();
            assert_eq!(ends.len(), 1, "one vehicle per seal");
            let (vehicle, end) = ends.into_iter().next().unwrap();
            assert_eq!(end.as_i64(), Some(until));
            (vehicle, since, until)
        })
        .collect()
}

/// H3 and H1 of the second always-on review: each vehicle is sealed on its
/// own, so one vehicle's open charge never holds back another vehicle's
/// drives (H3); a seal reaches past a closed drive's last child even when it
/// is dated inside the whole second the controller reads (H1); a seal never
/// enters a session still open; a restart neither moves the era start nor
/// seals again.
#[cfg(not(target_os = "macos"))]
#[test]
fn always_on_seals_each_vehicle_at_clean_instants() {
    use super::import_seam_coverage::{data_dir, raw, store_with_vehicles};
    use super::seam_repair_handback::collect_open_session;
    let rig = Rig::new();
    let (store, a, b) = store_with_vehicles(&rig);
    let db = || raw(&data_dir(&rig));
    let start_ms = super::support::T0 * 1000;
    let hub = always_on(&rig);
    assert_eq!(hub.tick(), Ok(Phase::Open));
    assert!(!hub.take_coverage_sealed());
    assert_eq!(crate::db::always_on_era_start(&db()).unwrap(), Some(start_ms));

    // A starts charging at +30 s and stays on charge; B closes a drive.
    let charge_from = start_ms + 30_000;
    collect_open_session(&store, &a, false, charge_from);
    hub_drive(&db(), &b, 1, start_ms + 60_000, start_ms + 100_000);
    rig.clock.advance(120);
    assert_eq!(hub.tick(), Ok(Phase::Open));
    assert!(hub.take_coverage_sealed());
    assert_eq!(seals(&db()), vec![(b.clone(), start_ms, start_ms + 100_001)]);
    // B's next drive is sealed too while A still charges.
    hub_drive(&db(), &b, 2, start_ms + 150_000, start_ms + 200_000);
    rig.clock.advance(120);
    assert_eq!(hub.tick(), Ok(Phase::Open));
    assert!(hub.take_coverage_sealed(), "A's open charge held back B's drive");
    assert_eq!(seals(&db()).last(), Some(&(b.clone(), start_ms + 100_001, start_ms + 200_001)));
    rig.clock.advance(60);
    assert_eq!(hub.tick(), Ok(Phase::Open));
    assert!(!hub.take_coverage_sealed(), "nothing new, nothing sealed");

    // A drive closed with its last position half a second past the second
    // the controller reads: the seal holds it.
    rig.clock.advance(60);
    let now_ms = start_ms + 360_000;
    hub_drive(&db(), &b, 3, now_ms - 20_000, now_ms + 500);
    hub_position(&db(), &b, 30, Some(3), now_ms - 10_000);
    hub_position(&db(), &b, 31, Some(3), now_ms + 500);
    assert_eq!(hub.tick(), Ok(Phase::Open));
    assert!(hub.take_coverage_sealed());
    assert_eq!(seals(&db()).last(), Some(&(b.clone(), start_ms + 200_001, now_ms + 501)));
    let coverage = crate::import::source_db::seam::HubCoverage::for_store(&db(), &b).unwrap();
    assert!(coverage.contains(now_ms + 500), "the drive's last position is sealed");

    // A's charge closes: sealed from A's own frontier (the era start), which
    // B's seals never moved, past the charge's end.
    let encoded = crate::lifecycle::OpenSessionState::new().encode().unwrap();
    db().execute(
        "UPDATE vehicle_lifecycle_state SET open_session_json = ?1 WHERE vehicle_id = ?2",
        rusqlite::params![encoded, a],
    )
    .unwrap();
    hub_charge(&db(), &a, 1, charge_from, now_ms + 30_000);
    rig.clock.advance(60);
    assert_eq!(hub.tick(), Ok(Phase::Open));
    assert!(hub.take_coverage_sealed());
    assert_eq!(seals(&db()).last(), Some(&(a.clone(), start_ms, now_ms + 30_001)));

    // A restart keeps the era start and seals nothing again.
    let count = seals(&db()).len();
    drop(hub);
    rig.clock.advance(60);
    let restarted = always_on(&rig);
    assert_eq!(restarted.tick(), Ok(Phase::Open));
    assert!(!restarted.take_coverage_sealed());
    assert_eq!(seals(&db()).len(), count);
    assert_eq!(crate::db::always_on_era_start(&db()).unwrap(), Some(start_ms));
}

/// The VPS ran an always-on build that recorded no era start: its first start
/// on this build dates the era at the first Hub row newer than every closed
/// coverage, so the seam treats what it already collected as always-on's.
#[cfg(not(target_os = "macos"))]
#[test]
fn always_on_era_starts_at_the_rows_an_earlier_build_collected() {
    use super::import_seam_coverage::{data_dir, raw, store_with_vehicles};
    let rig = Rig::new();
    let (_store, a, _b) = store_with_vehicles(&rig);
    let start_ms = super::support::T0 * 1000;
    hub_position(&raw(&data_dir(&rig)), &a, 7, None, start_ms - 3_600_000);
    let hub = always_on(&rig);
    assert_eq!(hub.tick(), Ok(Phase::Open));
    assert_eq!(
        crate::db::always_on_era_start(&raw(&data_dir(&rig))).unwrap(),
        Some(start_ms - 3_600_000)
    );
}

/// One journal entry of `entity` `id`, as the collector writes beside a
/// materialised session.
fn journal(connection: &rusqlite::Connection, vehicle: &str, entity: &str, id: i64) {
    let revision: i64 = connection
        .query_row(
            "INSERT INTO sync_mutation_sequences(vehicle_id, next_revision) VALUES (?1, 2)
             ON CONFLICT(vehicle_id) DO UPDATE SET next_revision = next_revision + 1
             RETURNING next_revision - 1",
            [vehicle],
            |row| row.get(0),
        )
        .unwrap();
    connection
        .execute(
            "INSERT INTO sync_mutations(vehicle_id, revision, entity, entity_id, car_id, operation, payload_json)
             VALUES (?1, ?2, ?3, ?4, 1, 'upsert', '{}')",
            rusqlite::params![vehicle, revision, entity, id],
        )
        .unwrap();
}

/// A of the third always-on review: a drive or charge open at the take-over
/// keeps its source id when the collector closes it, with the Hub's own
/// positions and samples under it. Its close moves the seal mark and the
/// seal reaches past its end, so its Hub rows reach the 1.4 heads. Before the
/// fix the mark counted Hub-range parents only and nothing was sealed.
#[cfg(not(target_os = "macos"))]
#[test]
fn always_on_seals_sessions_inherited_at_the_take_over() {
    use super::import_seam_coverage::{data_dir, raw, store_with_vehicles};
    let rig = Rig::new();
    let (_store, a, b) = store_with_vehicles(&rig);
    let db = || raw(&data_dir(&rig));
    let base = crate::db::hub_ids::HUB_ID_BASE;
    let start_ms = super::support::T0 * 1000;
    let hub = always_on(&rig);
    assert_eq!(hub.tick(), Ok(Phase::Open));
    assert_eq!(crate::db::always_on_era_start(&db()).unwrap(), Some(start_ms));

    // A: source drive 70, open at the take-over, closed by the collector.
    let (drive_from, drive_to) = (start_ms - 600_000, start_ms + 100_000);
    db().execute(
        "INSERT INTO materialised_drives(vehicle_id, drive_id, car_id, drive_json) VALUES (?1, 70, 1, ?2)",
        rusqlite::params![a, format!("{{\"start_date_ms\": {drive_from}, \"end_date_ms\": {drive_to}}}")],
    )
    .unwrap();
    for (id, date_ms) in [(701, start_ms - 300_000), (base + 40, start_ms + 50_000), (base + 41, drive_to)] {
        db().execute(
            "INSERT INTO materialised_positions(vehicle_id, position_id, drive_id, car_id, position_json)
             VALUES (?1, ?2, 70, 1, ?3)",
            rusqlite::params![a, id, format!("{{\"date_ms\": {date_ms}}}")],
        )
        .unwrap();
    }
    journal(&db(), &a, "drive", 70);
    rig.clock.advance(120);
    assert_eq!(hub.tick(), Ok(Phase::Open));
    assert!(hub.take_coverage_sealed(), "the inherited drive's close is sealed");
    assert_eq!(seals(&db()), vec![(a.clone(), start_ms, drive_to + 1)]);
    let coverage = crate::import::source_db::seam::HubCoverage::for_store(&db(), &a).unwrap();
    assert!(coverage.contains(start_ms + 50_000) && coverage.contains(drive_to));
    assert!(!coverage.contains(start_ms - 300_000), "the source's part stays the source's");

    // B: source charge 80, open at the take-over, closed by the collector.
    let (charge_from, charge_to) = (start_ms - 900_000, start_ms + 200_000);
    db().execute(
        "INSERT INTO materialised_charges(vehicle_id, charge_id, car_id, charge_json) VALUES (?1, 80, 1, ?2)",
        rusqlite::params![b, format!("{{\"start_date_ms\": {charge_from}, \"end_date_ms\": {charge_to}}}")],
    )
    .unwrap();
    db().execute(
        "INSERT INTO materialised_charge_samples(vehicle_id, sample_id, charge_id, sample_json)
         VALUES (?1, ?2, 80, ?3)",
        rusqlite::params![b, base + 50, format!("{{\"timestamp_ms\": {charge_to}}}")],
    )
    .unwrap();
    journal(&db(), &b, "charge", 80);
    rig.clock.advance(120);
    assert_eq!(hub.tick(), Ok(Phase::Open));
    assert!(hub.take_coverage_sealed(), "the inherited charge's close is sealed");
    assert_eq!(seals(&db()).last(), Some(&(b.clone(), start_ms, charge_to + 1)));
    let coverage = crate::import::source_db::seam::HubCoverage::for_store(&db(), &b).unwrap();
    assert!(coverage.contains(charge_to), "the Hub's last sample is sealed");

    // Nothing new: nothing sealed again.
    rig.clock.advance(120);
    assert_eq!(hub.tick(), Ok(Phase::Open));
    assert!(!hub.take_coverage_sealed());
}
