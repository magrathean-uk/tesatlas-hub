// SPDX-License-Identifier: AGPL-3.0-only

//! Always-on collection (`[collector] mode = "always_on"`, non-macOS builds):
//! the controller needs no trust, anchor, time probe or grant, the gate is
//! open from service start, the supervisor starts the collector at once and
//! restarts it with backoff, and the window verbs are refused.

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
    fn read(&self, name: &str) -> Result<Option<String>, Refusal> {
        panic!("always-on collection read the anchor {name}")
    }

    fn write(&self, name: &str, _value: &str) -> Result<(), Refusal> {
        panic!("always-on collection wrote the anchor {name}")
    }
}

/// A time probe that fails the test if the controller ever asks it.
struct UnusedProbe;

impl OffsetProbe for UnusedProbe {
    fn offset_seconds(&self) -> Result<f64, Refusal> {
        panic!("always-on collection probed the network time")
    }
}

fn always_on(rig: &Rig) -> Arc<WindowController> {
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
        checked >= 3,
        "the scan found the test-only routes ({checked})"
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

/// High 1 of the always-on review: what the collector stores is sealed as
/// closed coverage once a drive or charge reaches the store, never inside a
/// session still open (the seal ends at its start), and the segment carries
/// over a restart.
#[test]
fn always_on_seals_closed_sessions_and_never_cuts_an_open_one() {
    use super::import_seam_coverage::{data_dir, raw, store_with_vehicles};
    use super::seam_repair_handback::collect_open_session;
    let rig = Rig::new();
    let (store, vehicle, _) = store_with_vehicles(&rig);
    let start_ms = super::support::T0 * 1000;
    let hub = always_on(&rig);
    assert_eq!(hub.tick(), Ok(Phase::Open));
    assert!(!hub.take_coverage_sealed());
    let always_on_rows = |connection: &rusqlite::Connection| -> Vec<(i64, i64)> {
        let mut statement = connection
            .prepare(
                "SELECT opened_at_ms, closed_at_ms FROM collection_coverage
                  WHERE seq >= ?1 ORDER BY seq",
            )
            .unwrap();
        statement
            .query_map([crate::db::ALWAYS_ON_COVERAGE_SEQ_BASE], |row| Ok((row.get(0)?, row.get(1)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
    };
    let journal_drive = |revision: i64| {
        raw(&data_dir(&rig))
            .execute(
                "INSERT INTO sync_mutations(vehicle_id, revision, entity, entity_id, car_id,
                    operation, payload_json, published, claimed_until_ms)
                 VALUES (?1, ?2, 'drive', ?2, 1, 'upsert', '{}', 0, 0)",
                rusqlite::params![vehicle, revision],
            )
            .unwrap();
    };

    // A drive closed, then a charge opened at +90 s: the seal stops there.
    journal_drive(1_000_001);
    let charge_from = start_ms + 90_000;
    collect_open_session(&store, &vehicle, false, charge_from);
    rig.clock.advance(120);
    assert_eq!(hub.tick(), Ok(Phase::Open));
    assert!(hub.take_coverage_sealed());
    assert_eq!(always_on_rows(&raw(&data_dir(&rig))), vec![(start_ms, charge_from)]);
    // While the charge stays open nothing more is sealed.
    rig.clock.advance(120);
    assert_eq!(hub.tick(), Ok(Phase::Open));
    assert!(!hub.take_coverage_sealed());
    assert_eq!(always_on_rows(&raw(&data_dir(&rig))).len(), 1);

    // The charge closes (nothing open), and the rest up to now is sealed.
    let encoded = crate::lifecycle::OpenSessionState::new().encode().unwrap();
    raw(&data_dir(&rig))
        .execute(
            "UPDATE vehicle_lifecycle_state SET open_session_json = ?1 WHERE vehicle_id = ?2",
            rusqlite::params![encoded, vehicle],
        )
        .unwrap();
    journal_drive(1_000_002);
    rig.clock.advance(60);
    assert_eq!(hub.tick(), Ok(Phase::Open));
    assert!(hub.take_coverage_sealed());
    let now_ms = start_ms + 300_000;
    assert_eq!(
        always_on_rows(&raw(&data_dir(&rig))),
        vec![(start_ms, charge_from), (charge_from, now_ms)]
    );
    // Sealed in full: the next check finds nothing new.
    rig.clock.advance(60);
    assert_eq!(hub.tick(), Ok(Phase::Open));
    assert!(!hub.take_coverage_sealed());

    // A restart carries the segment on from the last seal.
    drop(hub);
    journal_drive(1_000_003);
    rig.clock.advance(60);
    let restarted = always_on(&rig);
    assert_eq!(restarted.tick(), Ok(Phase::Open));
    assert!(restarted.take_coverage_sealed());
    assert_eq!(
        always_on_rows(&raw(&data_dir(&rig))).last(),
        Some(&(now_ms, now_ms + 120_000))
    );
    // Windows mode forgets the segment.
    drop(restarted);
    let path = rig.window_dir().join(crate::collection::window::ALWAYS_ON_COVERAGE_FILE);
    assert!(path.is_file());
    let _ = rig.start_hub();
    assert!(!path.exists());
}
