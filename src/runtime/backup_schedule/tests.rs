// SPDX-License-Identifier: AGPL-3.0-only

// M06-T03: the schedule, the manual trigger, the overlap refusal, restart,
// configuration and the secret rules. Fake runners drive time and outcomes;
// one test runs the real encrypted backup through the service's runner.
// Synthetic data only, in temporary stores; no network.

use std::{
    collections::VecDeque,
    fs,
    os::unix::fs::PermissionsExt,
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
        mpsc,
    },
    time::Duration,
};

use serde_json::{Value, json};

use super::*;
use crate::{
    config::HubConfig,
    data_recovery::{self, DataRecoveryError, verify_encrypted_backup},
    db::{HubStore, StoreError},
    runtime::operator::{
        authority::ServiceBackend,
        channel::OperatorRequest,
    },
};

const PASSWORD: &str = "correct horse battery staple";
const HOUR: i64 = MS_PER_HOUR;

/// The source a configuration that names `path` and no `password_source`
/// means on this system: the Keychain item on the Mac, the file elsewhere.
fn configured(path: &Path) -> PasswordSource {
    if cfg!(target_os = "macos") {
        PasswordSource::Keychain { account: path.to_string_lossy().into_owned() }
    } else {
        PasswordSource::File(path.to_path_buf())
    }
}

fn settings(enabled: bool) -> BackupSettings {
    BackupSettings {
        enabled,
        destination: Some(PathBuf::from("/backup/destination")),
        password: Some(configured(Path::new("/backup/password"))),
        interval_ms: 6 * HOUR,
        keep: NonZeroUsize::new(3),
        retry_ms: 15 * 60 * 1000,
        startup_delay_ms: 2 * 60 * 1000,
        scratch: Default::default(),
    }
}

/// Records every job and answers from a script (success when it is empty).
#[derive(Default)]
struct Script {
    jobs: Mutex<Vec<BackupJob>>,
    outcomes: Mutex<VecDeque<Result<Value, OperatorRefusal>>>,
}

impl Script {
    fn next(&self, outcome: Result<Value, OperatorRefusal>) {
        self.outcomes.lock().unwrap().push_back(outcome);
    }
    fn count(&self) -> usize {
        self.jobs.lock().unwrap().len()
    }
}

impl BackupRunner for Script {
    fn run(&self, job: &BackupJob) -> Result<Value, OperatorRefusal> {
        let n = self.count();
        self.jobs.lock().unwrap().push(job.clone());
        self.outcomes
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or_else(|| Ok(json!({"status": "complete", "generation": format!("generation-{n}")})))
    }
}

fn scheduler(
    settings: BackupSettings,
    runner: Arc<dyn BackupRunner>,
    dir: &Path,
    started_ms: i64,
) -> BackupScheduler {
    BackupScheduler::start_at(
        settings,
        runner,
        dir.join(state::STATE_FILE),
        Box::new(|| false),
        started_ms,
        false,
    )
    .expect("scheduler")
}

#[test]
fn backup_schedule_runs_when_due_and_waits_the_interval_after_a_success() {
    let dir = tempfile::tempdir().unwrap();
    let script = Arc::new(Script::default());
    let schedule = scheduler(settings(true), script.clone(), dir.path(), 1_000);
    // Not before the start-up delay.
    match schedule.tick(1_000 + 60_000) {
        Tick::NotDue { wait_ms } => assert_eq!(wait_ms, 60_000),
        other => panic!("{other:?}"),
    }
    assert_eq!(script.count(), 0);
    let first = 1_000 + 2 * 60 * 1000;
    assert!(matches!(schedule.tick(first), Tick::Ran(Ok(()))));
    assert_eq!(script.count(), 1);
    let job = script.jobs.lock().unwrap()[0].clone();
    assert_eq!(job.destination, PathBuf::from("/backup/destination"));
    assert_eq!(job.password, configured(Path::new("/backup/password")));
    assert_eq!(job.keep, NonZeroUsize::new(3));
    // Nothing until a whole interval has passed.
    match schedule.tick(first + 6 * HOUR - 1) {
        Tick::NotDue { wait_ms } => assert_eq!(wait_ms, 1),
        other => panic!("{other:?}"),
    }
    assert!(matches!(schedule.tick(first + 6 * HOUR), Tick::Ran(Ok(()))));
    assert_eq!(script.count(), 2);
    assert_eq!(schedule.last().last_success_ms, Some(first + 6 * HOUR));
    assert_eq!(schedule.last().last_generation.as_deref(), Some("generation-1"));
}

#[test]
fn backup_schedule_a_disabled_schedule_never_runs_but_the_manual_trigger_works() {
    let dir = tempfile::tempdir().unwrap();
    let script = Arc::new(Script::default());
    let schedule = scheduler(settings(false), script.clone(), dir.path(), 0);
    assert!(matches!(schedule.tick(10 * HOUR), Tick::Disabled));
    assert_eq!(script.count(), 0);
    let report = schedule.run_now(None, None).expect("manual run");
    assert_eq!(report["trigger"], "manual");
    assert_eq!(script.count(), 1);
}

#[test]
fn backup_schedule_a_failed_run_retries_after_the_retry_wait_and_keeps_its_code() {
    let dir = tempfile::tempdir().unwrap();
    let script = Arc::new(Script::default());
    script.next(Err(OperatorRefusal::new(BACKUP_FAILED, "the destination is full")));
    let schedule = scheduler(settings(true), script.clone(), dir.path(), 0);
    let first = 2 * 60 * 1000;
    match schedule.tick(first) {
        Tick::Ran(Err(refusal)) => assert_eq!(refusal.code, BACKUP_FAILED),
        other => panic!("{other:?}"),
    }
    assert_eq!(schedule.last().last_failure_code.as_deref(), Some(BACKUP_FAILED));
    assert_eq!(schedule.last().last_success_ms, None);
    match schedule.tick(first + 14 * 60 * 1000) {
        Tick::NotDue { wait_ms } => assert_eq!(wait_ms, 60 * 1000),
        other => panic!("{other:?}"),
    }
    assert!(matches!(schedule.tick(first + 15 * 60 * 1000), Tick::Ran(Ok(()))));
    assert_eq!(schedule.last().last_failure_code, None);
}

/// Moves its clock on by `takes_ms` during each run, then fails.
struct SlowFailure {
    clock: Arc<std::sync::atomic::AtomicI64>,
    takes_ms: i64,
}

impl BackupRunner for SlowFailure {
    fn run(&self, _job: &BackupJob) -> Result<Value, OperatorRefusal> {
        self.clock.fetch_add(self.takes_ms, Ordering::SeqCst);
        Err(OperatorRefusal::new(BACKUP_FAILED, "the destination went away"))
    }
}

#[test]
fn backup_schedule_a_run_that_fails_after_the_retry_wait_is_still_followed_by_a_pause() {
    let dir = tempfile::tempdir().unwrap();
    let s = settings(true);
    let started = s.startup_delay_ms;
    let finished = started + s.retry_ms + HOUR;
    let clock = Arc::new(std::sync::atomic::AtomicI64::new(started));
    let runner = Arc::new(SlowFailure {
        clock: Arc::clone(&clock),
        takes_ms: finished - started,
    });
    let schedule = scheduler(s.clone(), runner, dir.path(), 0);
    let outcome = schedule.shared.tick(started, &|| clock.load(Ordering::SeqCst));
    assert!(matches!(outcome, Tick::Ran(Err(_))), "{outcome:?}");
    assert_eq!(schedule.last().last_attempt_ms, Some(started));
    let due = finished + s.retry_ms;
    assert!(matches!(schedule.tick(finished), Tick::NotDue { wait_ms } if wait_ms == s.retry_ms));
    drop(schedule);

    // A restart keeps the same wait.
    let script = Arc::new(Script::default());
    let restarted = scheduler(s, script.clone(), dir.path(), finished);
    assert!(matches!(restarted.tick(due - 1), Tick::NotDue { wait_ms: 1 }));
    assert_eq!(script.count(), 0);
    assert!(matches!(restarted.tick(due), Tick::Ran(Ok(()))));
    // An earlier build refuses a field it does not know, so a healthy
    // schedule writes none.
    let text = fs::read_to_string(dir.path().join(state::STATE_FILE)).unwrap();
    assert!(!text.contains("last_failure_finished_ms"), "{text}");
}

#[test]
fn backup_schedule_a_clock_set_back_during_a_failed_run_keeps_the_retry_wait() {
    let dir = tempfile::tempdir().unwrap();
    let s = settings(true);
    let (started, finished) = (27 * HOUR, 3 * HOUR);
    let recorded = ScheduleState {
        last_attempt_ms: Some(20 * HOUR),
        last_success_ms: Some(20 * HOUR),
        ..ScheduleState::default()
    };
    state::store(&dir.path().join(state::STATE_FILE), &recorded).unwrap();
    let clock = Arc::new(std::sync::atomic::AtomicI64::new(started));
    let runner = Arc::new(SlowFailure {
        clock: Arc::clone(&clock),
        takes_ms: finished - started,
    });
    let schedule = scheduler(s.clone(), runner, dir.path(), started);
    let outcome = schedule.shared.tick(started, &|| clock.load(Ordering::SeqCst));
    assert!(matches!(outcome, Tick::Ran(Err(_))), "{outcome:?}");
    let due = finished + s.retry_ms;
    assert_eq!(schedule.status_at(finished)["nextRunMs"], due);
    assert!(matches!(schedule.tick(due - 1), Tick::NotDue { wait_ms: 1 }));
    drop(schedule);

    // A restart keeps the same wait.
    let script = Arc::new(Script::default());
    let restarted = scheduler(s, script.clone(), dir.path(), finished);
    assert!(matches!(restarted.tick(due - 1), Tick::NotDue { wait_ms: 1 }));
    assert_eq!(script.count(), 0);
    assert!(matches!(restarted.tick(due), Tick::Ran(Ok(()))));
}

#[test]
fn backup_schedule_a_manual_run_to_another_folder_leaves_a_failing_schedule_as_it_is() {
    let dir = tempfile::tempdir().unwrap();
    let script = Arc::new(Script::default());
    let s = settings(true);
    let first = s.startup_delay_ms;
    let schedule = scheduler(s.clone(), script.clone(), dir.path(), 0);
    script.next(Err(OperatorRefusal::new(BACKUP_FAILED, "the destination is full")));
    assert!(matches!(schedule.tick(first), Tick::Ran(Err(_))));
    let failing = schedule.last();
    let status = schedule.status_at(first);

    let report = schedule
        .run_now(Some(Path::new("/elsewhere")), None)
        .expect("manual run to another folder");
    assert_eq!(report["generation"], "generation-1");
    assert_eq!(schedule.last(), failing);
    assert_eq!(schedule.status_at(first), status);
    script.next(Err(OperatorRefusal::new(BACKUP_CANCELLED, "cancelled")));
    assert!(schedule.run_now(Some(Path::new("/elsewhere")), None).is_err());
    assert_eq!(schedule.status_at(first), status);
    assert!(matches!(schedule.tick(first + s.retry_ms), Tick::Ran(Ok(()))));

    // The configured folder, when it is named, is still the schedule's own.
    script.next(Ok(json!({"generation": "named"})));
    schedule
        .run_now(Some(Path::new("/backup/destination")), None)
        .expect("manual run to the configured folder");
    assert_eq!(schedule.last().last_generation.as_deref(), Some("named"));
    let kept: Vec<_> = script.jobs.lock().unwrap().iter().map(|job| job.keep).collect();
    assert_eq!(kept, [s.keep, None, None, s.keep, s.keep]);
}

#[test]
fn backup_schedule_a_manual_run_that_names_the_configured_folder_in_another_way_counts() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("disk/backups")).unwrap();
    std::fs::create_dir(dir.path().join("disk/other")).unwrap();
    std::os::unix::fs::symlink(dir.path().join("disk"), dir.path().join("link")).unwrap();
    let script = Arc::new(Script::default());
    let mut s = settings(true);
    s.destination = Some(dir.path().join("disk/backups"));
    let schedule = scheduler(s.clone(), script.clone(), dir.path(), 0);
    schedule
        .run_now(Some(&dir.path().join("link/backups")), None)
        .expect("the configured folder under another name");
    assert_eq!(schedule.last().last_generation.as_deref(), Some("generation-0"));
    schedule
        .run_now(Some(&dir.path().join("link/other")), None)
        .expect("another folder");
    assert_eq!(schedule.last().last_generation.as_deref(), Some("generation-0"));
    let kept: Vec<_> = script.jobs.lock().unwrap().iter().map(|job| job.keep).collect();
    assert_eq!(kept, [s.keep, None]);
}

#[test]
fn backup_schedule_failure_run_counts_retries_and_survives_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let script = Arc::new(Script::default());
    let settings = settings(true);
    let first = settings.startup_delay_ms;
    let retry = settings.retry_ms;
    let interval = settings.interval_ms;
    let path = dir.path().join(state::STATE_FILE);
    fs::write(&path, br#"{"version":1,"last_failure_code":"backup_failed"}"#).unwrap();
    let schedule = scheduler(settings.clone(), script.clone(), dir.path(), 0);
    assert_eq!(schedule.status_at(0)["consecutiveScheduledFailures"], 0);
    assert!(schedule.status_at(0)["scheduledFailureRunId"].is_null());
    assert_eq!(schedule.status_at(0)["lastFailureCode"], BACKUP_FAILED);

    script.next(Err(OperatorRefusal::new(BACKUP_FAILED, "destination is full")));
    assert!(matches!(schedule.tick(first), Tick::Ran(Err(_))));
    let status = schedule.status_at(first);
    let run_id = status["scheduledFailureRunId"].as_str().unwrap();
    assert_eq!(status["consecutiveScheduledFailures"], 1);
    let alerts = dir.path().join("backup-failure-alerts");
    let first_alert = alerts.join(format!("{run_id}.pending"));
    assert!(first_alert.is_file());
    drop(schedule);

    let schedule = scheduler(settings, script.clone(), dir.path(), first);
    assert_eq!(schedule.status_at(first)["scheduledFailureRunId"], run_id);
    assert_eq!(schedule.status_at(first)["consecutiveScheduledFailures"], 1);
    script.next(Err(OperatorRefusal::new(BACKUP_FAILED, "destination is full")));
    assert!(matches!(schedule.tick(first + retry), Tick::Ran(Err(_))));
    assert_eq!(schedule.status_at(first + retry)["scheduledFailureRunId"], run_id);
    assert_eq!(schedule.status_at(first + retry)["consecutiveScheduledFailures"], 2);

    let recovered = first + 2 * retry;
    assert!(matches!(schedule.tick(recovered), Tick::Ran(Ok(()))));
    assert_eq!(state::load(&path).consecutive_scheduled_failures, 0);
    assert!(state::load(&path).scheduled_failure_run_id.is_none());

    let next = recovered + interval;
    script.next(Err(OperatorRefusal::new(BACKUP_FAILED, "destination is full")));
    assert!(matches!(schedule.tick(next), Tick::Ran(Err(_))));
    let status = schedule.status_at(next);
    assert_eq!(status["consecutiveScheduledFailures"], 1);
    let next_id = status["scheduledFailureRunId"].as_str().unwrap();
    assert_ne!(next_id, run_id);
    let next_alert = alerts.join(format!("{next_id}.pending"));
    let receipt = alerts.join(format!("{next_id}.delivered"));
    assert!(first_alert.is_file(), "recovery must keep an undelivered run");
    assert!(next_alert.is_file(), "a second run has its own alert");
    fs::write(&receipt, []).unwrap();
    drop(schedule);

    let schedule = scheduler(self::settings(true), script, dir.path(), next);
    assert!(receipt.is_file(), "restart must keep a live run's receipt");
    assert!(matches!(schedule.tick(next + retry), Tick::Ran(Ok(()))));
    assert!(first_alert.is_file());
    assert!(!next_alert.exists(), "only a recovered and delivered run is retired");
    assert!(!receipt.exists());
}

#[test]
fn backup_schedule_keeps_recovered_alerts_until_the_outbox_is_writable() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(state::STATE_FILE);
    let alerts = dir.path().join("backup-failure-alerts");
    fs::write(&alerts, b"outbox unavailable").unwrap();
    let script = Arc::new(Script::default());
    let settings = settings(true);
    let schedule = scheduler(settings.clone(), script.clone(), dir.path(), 0);

    let mut runs = Vec::new();
    let mut due = settings.startup_delay_ms;
    for _ in 0..2 {
        script.next(Err(OperatorRefusal::new(BACKUP_FAILED, "destination is full")));
        assert!(matches!(schedule.tick(due), Tick::Ran(Err(_))));
        runs.push(schedule.last().scheduled_failure_run_id.unwrap());
        due += settings.retry_ms;
        assert!(matches!(schedule.tick(due), Tick::Ran(Ok(()))));
        assert!(schedule.last().scheduled_failure_run_id.is_none());
        assert_eq!(state::load(&path).pending_failure_alerts, runs);
        due += settings.interval_ms;
    }
    assert_ne!(runs[0], runs[1]);
    drop(schedule);

    let schedule = scheduler(settings.clone(), script.clone(), dir.path(), due);
    assert_eq!(schedule.last().pending_failure_alerts, runs);
    drop(schedule);

    fs::remove_file(&alerts).unwrap();
    let schedule = scheduler(settings, script, dir.path(), due);
    assert!(schedule.last().pending_failure_alerts.is_empty());
    assert!(state::load(&path).pending_failure_alerts.is_empty());
    for run in runs {
        assert!(alerts.join(format!("{run}.pending")).is_file());
    }
    assert_eq!(fs::read_dir(&alerts).unwrap().count(), 2);
}

#[test]
fn backup_schedule_upgrade_preserves_existing_alerts_for_an_active_run() {
    for (legacy, delivered) in [(false, false), (false, true), (true, false), (true, true)] {
        let dir = tempfile::tempdir().unwrap();
        let run = uuid::Uuid::new_v4();
        let settings = settings(true);
        let first = settings.startup_delay_ms;
        let upgraded = first + settings.retry_ms;
        fs::write(
            dir.path().join(state::STATE_FILE),
            json!({
                "version": 1,
                "last_attempt_ms": first,
                "last_failure_code": BACKUP_FAILED,
                "consecutive_scheduled_failures": 1,
                "scheduled_failure_run_id": run,
            })
            .to_string(),
        )
        .unwrap();

        let alerts = dir.path().join("backup-failure-alerts");
        fs::create_dir(&alerts).unwrap();
        let entry = if legacy {
            let entry = alerts.join(run.to_string());
            fs::create_dir(&entry).unwrap();
            if delivered {
                fs::write(entry.join("delivered"), []).unwrap();
            }
            entry
        } else {
            let suffix = if delivered { "delivered" } else { "pending" };
            let entry = alerts.join(format!("{run}.{suffix}"));
            fs::write(&entry, []).unwrap();
            entry
        };

        let script = Arc::new(Script::default());
        let schedule = scheduler(settings, script.clone(), dir.path(), first);
        assert_eq!(schedule.last().scheduled_failure_run_id, Some(run));
        assert_eq!(fs::read_dir(&alerts).unwrap().count(), 1, "upgrade duplicated {entry:?}");
        script.next(Err(OperatorRefusal::new(BACKUP_FAILED, "destination is still full")));
        assert!(matches!(schedule.tick(upgraded), Tick::Ran(Err(_))));
        assert_eq!(schedule.last().scheduled_failure_run_id, Some(run));
        assert_eq!(fs::read_dir(&alerts).unwrap().count(), 1, "retry duplicated {entry:?}");
        assert!(entry.exists());
    }
}

#[test]
fn backup_schedule_manual_failures_and_cancellations_do_not_count() {
    let dir = tempfile::tempdir().unwrap();
    let script = Arc::new(Script::default());
    let settings = settings(true);
    let first = settings.startup_delay_ms;
    let retry = settings.retry_ms;
    let schedule = scheduler(settings, script.clone(), dir.path(), 0);

    script.next(Err(OperatorRefusal::new(BACKUP_CANCELLED, "service is stopping")));
    assert!(matches!(schedule.tick(first), Tick::Ran(Err(_))));
    assert_eq!(schedule.last().consecutive_scheduled_failures, 0);

    script.next(Err(OperatorRefusal::new(BACKUP_FAILED, "destination is full")));
    assert!(matches!(schedule.tick(first + retry), Tick::Ran(Err(_))));
    let failed = schedule.last();
    script.next(Err(OperatorRefusal::new(BACKUP_FAILED, "destination is full")));
    assert!(schedule.run_now(None, None).is_err());
    assert_eq!(schedule.last().consecutive_scheduled_failures, 1);
    assert_eq!(schedule.last().scheduled_failure_run_id, failed.scheduled_failure_run_id);

    assert!(schedule.run_now(None, None).is_ok());
    assert_eq!(schedule.last().consecutive_scheduled_failures, 0);
    assert!(schedule.last().scheduled_failure_run_id.is_none());
}

#[test]
fn backup_schedule_refused_credentials_refuse_the_run_and_name_the_purge_command() {
    let refusal = refusal_from(
        &DataRecoveryError::Store(StoreError::BackupWaitsForCredentialCleanup),
        Some(data_recovery::BACKUP_BLOCKED_BY_REFUSED_CREDENTIALS),
    );
    assert_eq!(refusal.code, BACKUP_BLOCKED);
    assert!(refusal.message.contains("tesatlas-hub purge-refused-credentials --confirm"));
    let other = refusal_from(&DataRecoveryError::Cancelled, None);
    assert_eq!(other.code, BACKUP_CANCELLED);
    // The schedule records the refusal and retries; it never runs a backup around it.
    let dir = tempfile::tempdir().unwrap();
    let script = Arc::new(Script::default());
    script.next(Err(refusal));
    let schedule = scheduler(settings(true), script.clone(), dir.path(), 0);
    assert!(matches!(schedule.tick(2 * 60 * 1000), Tick::Ran(Err(_))));
    assert_eq!(schedule.last().last_failure_code.as_deref(), Some(BACKUP_BLOCKED));
    let manual = schedule.run_now(None, None);
    assert!(manual.is_ok(), "the next attempt runs the operation, which decides again");
}

/// Blocks inside `run` until released.
struct Blocking {
    entered: mpsc::SyncSender<()>,
    release: Mutex<mpsc::Receiver<()>>,
    runs: AtomicUsize,
}

impl BackupRunner for Blocking {
    fn run(&self, _job: &BackupJob) -> Result<Value, OperatorRefusal> {
        self.runs.fetch_add(1, Ordering::SeqCst);
        self.entered.send(()).unwrap();
        self.release.lock().unwrap().recv().unwrap();
        Ok(json!({"status": "complete", "generation": "g"}))
    }
}

#[test]
fn backup_schedule_a_second_run_is_refused_while_one_runs_and_the_timer_waits() {
    let dir = tempfile::tempdir().unwrap();
    let (entered_tx, entered_rx) = mpsc::sync_channel(1);
    let (release_tx, release_rx) = mpsc::channel();
    let runner = Arc::new(Blocking {
        entered: entered_tx,
        release: Mutex::new(release_rx),
        runs: AtomicUsize::new(0),
    });
    let schedule = Arc::new(scheduler(settings(true), runner.clone(), dir.path(), 0));
    let manual = {
        let schedule = Arc::clone(&schedule);
        std::thread::spawn(move || schedule.run_now(None, None))
    };
    entered_rx.recv_timeout(Duration::from_secs(10)).expect("the run started");
    // A manual request and a due scheduled run both meet the held slot.
    let refused = schedule.run_now(None, None).expect_err("overlap refused");
    assert_eq!(refused.code, BACKUP_RUNNING);
    assert!(matches!(schedule.tick(10 * HOUR), Tick::Busy));
    assert_eq!(runner.runs.load(Ordering::SeqCst), 1, "the refused requests ran nothing");
    release_tx.send(()).unwrap();
    manual.join().unwrap().expect("the first run finished");
    // The slot is free again, and the success moved the schedule on.
    assert!(matches!(schedule.tick(wall_ms() + HOUR), Tick::NotDue { .. }));
}

#[test]
fn backup_schedule_the_service_refuses_an_overlap_over_the_control_channel() {
    // The same one-run slot answers the forwarded command.
    struct Backend(Arc<BackupScheduler>);
    impl ServiceBackend for Backend {
        fn setup(&self, _: crate::runtime::operator::channel::SetupMaterial, _: Option<i64>, _: bool) -> Result<Value, OperatorRefusal> { unreachable!() }
        fn recovery_export(&self, _: &Path, _: &Path) -> Result<Value, OperatorRefusal> { unreachable!() }
        fn recovery_restore(&self, _: &Path, _: &Path) -> Result<Value, OperatorRefusal> { unreachable!() }
        fn refused_credentials(&self) -> Result<Value, OperatorRefusal> { unreachable!() }
        fn purge_refused_credentials(&self) -> Result<Value, OperatorRefusal> { unreachable!() }
        fn backup_now(&self, destination: Option<&Path>, password_file: Option<&Path>) -> Result<Value, OperatorRefusal> {
            self.0.run_now(destination, password_file)
        }
    }
    let dir = tempfile::tempdir().unwrap();
    let (entered_tx, entered_rx) = mpsc::sync_channel(1);
    let (release_tx, release_rx) = mpsc::channel();
    let runner = Arc::new(Blocking { entered: entered_tx, release: Mutex::new(release_rx), runs: AtomicUsize::new(0) });
    let schedule = Arc::new(scheduler(settings(false), runner, dir.path(), 0));
    let backend = Backend(Arc::clone(&schedule));
    let first = std::thread::spawn({
        let schedule = Arc::clone(&schedule);
        move || schedule.run_now(None, None)
    });
    entered_rx.recv_timeout(Duration::from_secs(10)).unwrap();
    let refused = backend.backup_now(None, None).expect_err("refused");
    assert_eq!(refused.code, BACKUP_RUNNING);
    release_tx.send(()).unwrap();
    first.join().unwrap().unwrap();
    // The request type carries paths only; the default backend refuses without a schedule.
    let request = OperatorRequest::BackupNow { destination: None, password_file: Some(PathBuf::from("/p")) };
    let text = serde_json::to_string(&request).unwrap();
    assert_eq!(text, r#"{"op":"backup_now","destination":null,"password_file":"/p"}"#);
}

#[test]
fn backup_schedule_manual_trigger_uses_its_paths_refuses_relative_ones_and_needs_a_destination() {
    let dir = tempfile::tempdir().unwrap();
    let script = Arc::new(Script::default());
    let schedule = scheduler(settings(false), script.clone(), dir.path(), 0);
    schedule
        .run_now(Some(Path::new("/elsewhere")), Some(Path::new("/pw")))
        .expect("overrides");
    let job = script.jobs.lock().unwrap()[0].clone();
    assert_eq!(job.destination, PathBuf::from("/elsewhere"));
    assert_eq!(job.password, PasswordSource::File(PathBuf::from("/pw")), "a given file is read as a file");
    let relative = schedule.run_now(Some(Path::new("relative")), None).expect_err("relative");
    assert_eq!(relative.code, BACKUP_PATH_INVALID);
    let mut bare = settings(false);
    bare.destination = None;
    bare.password = None;
    let schedule = scheduler(bare, script.clone(), dir.path(), 0);
    assert_eq!(schedule.run_now(None, None).expect_err("unconfigured").code, BACKUP_NOT_CONFIGURED);
    assert_eq!(
        schedule.run_now(Some(Path::new("/d")), None).expect_err("no password file").code,
        BACKUP_NOT_CONFIGURED
    );
    assert_eq!(script.count(), 1, "refused requests ran nothing");
}

#[test]
fn backup_schedule_restart_repeats_nothing_that_is_not_due_and_skips_nothing_overdue() {
    let dir = tempfile::tempdir().unwrap();
    let script = Arc::new(Script::default());
    let ran_at = 5 * HOUR;
    {
        let schedule = scheduler(settings(true), script.clone(), dir.path(), 0);
        assert!(matches!(schedule.tick(ran_at), Tick::Ran(Ok(()))));
    }
    assert_eq!(script.count(), 1);
    // A restart soon after: the remembered success holds the next run back.
    let restarted = scheduler(settings(true), script.clone(), dir.path(), ran_at + 1_000);
    assert_eq!(restarted.last().last_success_ms, Some(ran_at));
    match restarted.tick(ran_at + 60 * 1000) {
        Tick::NotDue { wait_ms } => assert_eq!(wait_ms, 6 * HOUR - 60 * 1000),
        other => panic!("{other:?}"),
    }
    assert_eq!(script.count(), 1);
    drop(restarted);
    // A restart after the interval: the overdue run is due at once, not
    // after another whole interval.
    let late = ran_at + 20 * HOUR;
    let overdue = scheduler(settings(true), script.clone(), dir.path(), late);
    assert!(matches!(overdue.tick(late), Tick::Ran(Ok(()))));
    assert_eq!(script.count(), 2);
    drop(overdue);
    // A damaged state file is no state: the run waits only the start-up delay.
    fs::write(dir.path().join(state::STATE_FILE), b"{not json").unwrap();
    let damaged = scheduler(settings(true), script.clone(), dir.path(), 100 * HOUR);
    let blank = ScheduleState { waiting_since_ms: Some(100 * HOUR), ..ScheduleState::default() };
    assert_eq!(damaged.last(), blank);
    assert!(matches!(damaged.tick(100 * HOUR + 2 * 60 * 1000), Tick::Ran(Ok(()))));
    // The state file is private and holds times, a code and a generation only.
    let path = dir.path().join(state::STATE_FILE);
    assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
    let text = fs::read_to_string(&path).unwrap();
    assert!(!text.contains("/backup/"), "{text}");
}

#[test]
fn backup_schedule_the_timer_thread_runs_on_its_own_and_stops_promptly() {
    let dir = tempfile::tempdir().unwrap();
    let script = Arc::new(Script::default());
    let mut quick = settings(true);
    quick.interval_ms = 120;
    quick.retry_ms = 120;
    quick.startup_delay_ms = 0;
    let schedule = BackupScheduler::start(
        quick,
        script.clone(),
        dir.path().join(state::STATE_FILE),
        Box::new(|| false),
    )
    .expect("start");
    let deadline = std::time::Instant::now() + Duration::from_secs(20);
    while script.count() < 3 {
        assert!(std::time::Instant::now() < deadline, "the timer ran {} times", script.count());
        std::thread::sleep(Duration::from_millis(20));
    }
    let stopped = std::time::Instant::now();
    drop(schedule);
    assert!(stopped.elapsed() < Duration::from_secs(5), "stop is prompt");
    let after = script.count();
    std::thread::sleep(Duration::from_millis(400));
    assert_eq!(script.count(), after, "no run after the stop");
}

#[test]
fn backup_schedule_a_paused_service_runs_no_scheduled_backup() {
    let dir = tempfile::tempdir().unwrap();
    let script = Arc::new(Script::default());
    let paused = Arc::new(AtomicBool::new(true));
    let flag = Arc::clone(&paused);
    let schedule = BackupScheduler::start_at(
        settings(true),
        script.clone(),
        dir.path().join(state::STATE_FILE),
        Box::new(move || flag.load(Ordering::SeqCst)),
        0,
        false,
    )
    .unwrap();
    assert!(matches!(schedule.tick(10 * HOUR), Tick::Busy));
    assert_eq!(script.count(), 0);
    paused.store(false, Ordering::SeqCst);
    assert!(matches!(schedule.tick(10 * HOUR), Tick::Ran(Ok(()))));
}

#[test]
fn backup_schedule_due_time_is_pure_and_tolerates_a_clock_set_back() {
    let s = settings(true);
    let mut state = ScheduleState::default();
    assert_eq!(next_due_ms(&s, &state, 1_000, 5_000), 1_000 + s.startup_delay_ms);
    state.last_success_ms = Some(10 * HOUR);
    state.last_attempt_ms = Some(10 * HOUR);
    assert_eq!(next_due_ms(&s, &state, 0, 11 * HOUR), 16 * HOUR);
    // The clock went back before the last success: counted from now.
    assert_eq!(next_due_ms(&s, &state, 0, 2 * HOUR), 2 * HOUR + s.interval_ms);
    // A failure after the success never brings the run forward.
    state.last_attempt_ms = Some(11 * HOUR);
    state.last_failure_code = Some(BACKUP_FAILED.to_owned());
    assert_eq!(next_due_ms(&s, &state, 0, 12 * HOUR), 16 * HOUR);
    // An overdue run that failed waits the retry from that attempt.
    assert_eq!(next_due_ms(&s, &state, 0, 40 * HOUR), (16 * HOUR).max(11 * HOUR + s.retry_ms));
    state.last_attempt_ms = Some(39 * HOUR);
    assert_eq!(next_due_ms(&s, &state, 0, 40 * HOUR), 39 * HOUR + s.retry_ms);
}

fn parse(extra: &str) -> Result<HubConfig, crate::config::ConfigError> {
    let source = format!("data_dir = \"/data/hub\"\nbind = \"127.0.0.1:8443\"\n{extra}");
    HubConfig::from_exact_bytes(source.as_bytes()).map(|(config, _)| config)
}

#[test]
fn backup_schedule_configuration_defaults_off_and_validates() {
    let off = parse("").expect("default");
    assert!(!off.backup.enabled);
    assert_eq!((off.backup.interval_hours, off.backup.keep), (24, 7));
    let settings = BackupSettings::from_config(&off.backup);
    assert!(!settings.enabled);
    let on = parse(
        "[backup]\nenabled = true\ndestination = \"/Volumes/Backups/hub\"\npassword_file = \"/Users/me/backup-password\"\ninterval_hours = 12\nkeep = 5\n",
    )
    .expect("enabled");
    let settings = BackupSettings::from_config(&on.backup);
    assert_eq!(settings.interval_ms, 12 * HOUR);
    assert_eq!(settings.keep, NonZeroUsize::new(5));
    assert_eq!(settings.destination.as_deref(), Some(Path::new("/Volumes/Backups/hub")));
    for bad in [
        "[backup]\nenabled = true\n",
        "[backup]\nenabled = true\ndestination = \"/b\"\n",
        "[backup]\ninterval_hours = 0\n",
        "[backup]\ninterval_hours = 9000\n",
        "[backup]\nkeep = 0\n",
        "[backup]\nkeep = 1001\n",
        "[backup]\ndestination = \"relative\"\n",
        "[backup]\npassword_file = \"relative\"\n",
        "[backup]\ndestination = \"/data/hub/backups\"\n",
        "[backup]\npassword = \"correct horse battery staple\"\n",
    ] {
        assert!(parse(bad).is_err(), "{bad}");
    }
}

fn password_file(dir: &Path, name: &str, body: &[u8], mode: u32) -> PathBuf {
    let path = dir.join(name);
    fs::write(&path, body).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(mode)).unwrap();
    path
}

#[test]
fn backup_schedule_password_file_rules_and_nothing_prints_the_password() {
    let dir = crate::private_tempdir().unwrap();
    let ok = password_file(dir.path(), "ok", format!("{PASSWORD}\n").as_bytes(), 0o600);
    assert_eq!(password::read_password_file(&ok).unwrap().as_str(), PASSWORD);
    let crlf = password_file(dir.path(), "crlf", format!("{PASSWORD}\r\n").as_bytes(), 0o600);
    assert_eq!(password::read_password_file(&crlf).unwrap().as_str(), PASSWORD);
    let open = password_file(dir.path(), "open", PASSWORD.as_bytes(), 0o644);
    let big = password_file(dir.path(), "big", &vec![b'a'; 2000], 0o600);
    let binary = password_file(dir.path(), "binary", &[0xff, 0xfe, 0xfd], 0o600);
    let link = dir.path().join("link");
    std::os::unix::fs::symlink(&ok, &link).unwrap();
    for bad in [&open, &big, &binary, &link, &dir.path().join("missing"), Path::new("relative")] {
        let refusal = password::read_password_file(bad).expect_err("refused");
        assert_eq!(refusal.code, password::PASSWORD_FILE_INVALID, "{bad:?}");
        assert!(!refusal.message.contains(PASSWORD), "{refusal}");
    }
    let debug = format!("{:?}", settings(true));
    assert!(!debug.contains(PASSWORD));
}

/// REV-M06-T06 finding 6: a mode-0600 file whose ACL lets another account
/// read it was accepted, because only the mode bits were checked.
#[test]
fn backup_schedule_password_file_with_a_foreign_acl_is_refused() {
    let dir = crate::private_tempdir().unwrap();
    let shared = password_file(dir.path(), "shared", PASSWORD.as_bytes(), 0o600);
    #[cfg(target_os = "macos")]
    let granted = std::process::Command::new("/bin/chmod")
        .arg("+a")
        .arg("group:everyone allow read")
        .arg(&shared)
        .status()
        .unwrap()
        .success();
    #[cfg(not(target_os = "macos"))]
    let granted = std::process::Command::new("setfacl")
        .arg("--modify")
        .arg("user:nobody:r")
        .arg(&shared)
        .status()
        .is_ok_and(|status| status.success());
    if granted {
        // macOS keeps the mode bits; Linux shows the recalculated ACL mask in
        // the group bits (REV-CX-M06-T12 finding 10). Either way the owner
        // alone holds rw and the grant itself is what is refused.
        let expected = if cfg!(target_os = "macos") { 0o600 } else { 0o640 };
        assert_eq!(fs::metadata(&shared).unwrap().permissions().mode() & 0o777, expected);
        let refusal = password::read_password_file(&shared).expect_err("an ACL grant is refused");
        assert_eq!(refusal.code, password::PASSWORD_FILE_INVALID);
        // On Linux the recalculated mask makes the group bits r, so the mode
        // rule refuses first (REV-CX-M06-T17 CR-5); the ACL rule itself is
        // exercised with a zero mask in the next test.
        let refused_by = if cfg!(target_os = "macos") { "access control list" } else { "mode 0600" };
        assert!(refusal.message.contains(refused_by), "{refusal}");
        assert!(!refusal.message.contains(PASSWORD), "{refusal}");
    } else {
        #[cfg(target_os = "macos")]
        panic!("chmod +a must work on macOS");
    }
    // A deny-only list grants nothing and is accepted.
    #[cfg(target_os = "macos")]
    {
        let denied = password_file(dir.path(), "denied", PASSWORD.as_bytes(), 0o600);
        assert!(
            std::process::Command::new("/bin/chmod")
                .arg("+a")
                .arg("group:everyone deny write")
                .arg(&denied)
                .status()
                .unwrap()
                .success()
        );
        assert_eq!(password::read_password_file(&denied).unwrap().as_str(), PASSWORD);
    }
}

#[test]
fn backup_schedule_acl_parsers_refuse_any_grant_and_anything_malformed() {
    let entry = |tag: u16, permissions: u16, id: u32| {
        let mut bytes = tag.to_le_bytes().to_vec();
        bytes.extend_from_slice(&permissions.to_le_bytes());
        bytes.extend_from_slice(&id.to_le_bytes());
        bytes
    };
    let header = 2_u32.to_le_bytes().to_vec();
    let base = [header.clone(), entry(0x01, 6, u32::MAX), entry(0x04, 0, u32::MAX), entry(0x20, 0, u32::MAX)].concat();
    assert!(!password::posix_acl_grants_access(&base));
    let masked = [base.clone(), entry(0x10, 0, u32::MAX)].concat();
    assert!(!password::posix_acl_grants_access(&masked));
    assert!(password::posix_acl_grants_access(&[base.clone(), entry(0x02, 4, 65534)].concat()));
    assert!(password::posix_acl_grants_access(&[base.clone(), entry(0x08, 2, 20)].concat()));
    assert!(!password::posix_acl_grants_access(&[base.clone(), entry(0x08, 0, 20)].concat()));
    assert!(password::posix_acl_grants_access(&[base.clone(), entry(0x40, 0, 0)].concat()));
    assert!(password::posix_acl_grants_access(&base[..base.len() - 1]));
    assert!(password::posix_acl_grants_access(&[1_u32.to_le_bytes().to_vec(), base[4..].to_vec()].concat()));
    assert!(password::posix_acl_grants_access(&[]));

    let plain = "-rw-------  1 owner  staff  12 Nov 12 13:00 /p\n";
    assert!(!password::macos_acl_listing_grants_access(plain));
    assert!(password::macos_acl_listing_grants_access(&format!("{plain} 0: group:everyone allow read\n")));
    assert!(password::macos_acl_listing_grants_access(&format!(
        "{plain} 0: user:other deny write\n 1: user:other inherited allow write,append\n"
    )));
    assert!(!password::macos_acl_listing_grants_access(&format!("{plain} 0: group:everyone deny read\n")));
    // A file name holding "allow" on the first line is not an entry.
    assert!(!password::macos_acl_listing_grants_access("-rw-------  1 o  s  1 Nov 12 13:00 /a 0: allow\n"));
}

#[test]
fn backup_schedule_real_runner_writes_a_verifiable_generation_and_leaks_no_password() {
    let root = crate::private_tempdir().unwrap();
    let store = HubStore::initialize(root.path().join("data")).expect("store");
    store.create_pairing("Schedule fixture", 1_000, 10_000).expect("pairing");
    let destination = root.path().join("destination");
    fs::create_dir(&destination).unwrap();
    fs::set_permissions(&destination, fs::Permissions::from_mode(0o700)).unwrap();
    let password = password_file(root.path(), "password", format!("{PASSWORD}\n").as_bytes(), 0o600);
    let state_dir = root.path().join("state");
    fs::create_dir(&state_dir).unwrap();
    let mut live = settings(false);
    live.destination = Some(destination.clone());
    live.password = Some(configured(&password));
    live.keep = NonZeroUsize::new(2);
    // On the Mac the configured path names the Keychain item (an injected
    // store here); elsewhere the file itself is read.
    let keychain = Arc::new(FakeKeychain::holding(&password.to_string_lossy(), PASSWORD.as_bytes()));
    let runner = StoreBackupRunner::with_keychain(store, keychain);
    let schedule = scheduler(live, Arc::new(runner), &state_dir, 0);
    let mut paths = Vec::new();
    for _ in 0..3 {
        let report = schedule.run_now(None, None).expect("backup");
        assert_eq!(report["status"], "encrypted_backup_created");
        assert_eq!(report["trigger"], "manual");
        assert!(!report.to_string().contains(PASSWORD));
        paths.push(PathBuf::from(report["path"].as_str().expect("path")));
    }
    let last = paths.last().unwrap();
    verify_encrypted_backup(last, PASSWORD).expect("the newest generation verifies");
    // Keep count 2: rotation removed the oldest where the volume enforces
    // ownership, and kept every generation where it does not (never fewer
    // than the keep count either way).
    let kept = paths.iter().filter(|path| path.exists()).count();
    assert!((2..=3).contains(&kept), "kept {kept}");
    assert!(last.exists());
    let state_text = fs::read_to_string(state_dir.join(state::STATE_FILE)).unwrap();
    assert!(!state_text.contains(PASSWORD));
}

// M06-T04: the read-only status.
#[test]
fn backup_schedule_status_reports_the_last_generation_next_run_and_a_block() {
    let dir = tempfile::tempdir().unwrap();
    let script = Arc::new(Script::default());
    let schedule = scheduler(settings(true), script.clone(), dir.path(), 0);
    let before = schedule.status_at(0);
    assert_eq!(before["enabled"], json!(true));
    assert_eq!(before["configured"], json!(true));
    assert_eq!(before["running"], json!(false));
    assert_eq!(before["lastGeneration"], Value::Null);
    assert_eq!(before["nextRunMs"], json!(2 * 60 * 1000));
    assert_eq!(before["intervalHours"], json!(6));
    assert_eq!(before["keep"], json!(3));
    assert!(matches!(schedule.tick(2 * 60 * 1000), Tick::Ran(Ok(()))));
    let after = schedule.status_at(2 * 60 * 1000 + 1);
    assert_eq!(after["lastGeneration"], json!("generation-0"));
    assert_eq!(after["lastSuccessMs"], json!(2 * 60 * 1000));
    assert_eq!(after["nextRunMs"], json!(2 * 60 * 1000 + 6 * HOUR));
    assert_eq!(after["blocked"], json!(false));
    // A refused-credentials block carries the service's message, which names the purge.
    script.next(Err(refusal_from(
        &DataRecoveryError::Store(StoreError::BackupWaitsForCredentialCleanup),
        Some(data_recovery::BACKUP_BLOCKED_BY_REFUSED_CREDENTIALS),
    )));
    assert!(schedule.run_now(None, None).is_err());
    let blocked = schedule.status();
    assert_eq!(blocked["blocked"], json!(true));
    assert_eq!(blocked["lastFailureCode"], json!(BACKUP_BLOCKED));
    assert!(blocked["lastFailureMessage"].as_str().unwrap().contains("purge-refused-credentials"));
    assert_eq!(blocked["lastGeneration"], json!("generation-0"), "the last good generation stays");
    // No path or password in the status.
    let text = blocked.to_string();
    assert!(!text.contains("/backup/") && !text.contains(PASSWORD));
    // Off: no next run.
    let off = scheduler(settings(false), Arc::new(Script::default()), dir.path(), 0);
    assert_eq!(off.status_at(0)["nextRunMs"], Value::Null);
}

// M06-T12: the unattended password comes from the Mac Keychain.

/// An injected Keychain: one item, or one failure for every read.
struct FakeKeychain {
    account: String,
    answer: Result<Vec<u8>, keychain::KeychainFailure>,
    reads: AtomicUsize,
}

impl FakeKeychain {
    fn holding(account: &str, password: &[u8]) -> Self {
        Self { account: account.to_owned(), answer: Ok(password.to_vec()), reads: AtomicUsize::new(0) }
    }

    fn failing(failure: keychain::KeychainFailure) -> Self {
        Self { account: String::new(), answer: Err(failure), reads: AtomicUsize::new(0) }
    }
}

impl keychain::PasswordKeychain for FakeKeychain {
    fn read(&self, account: &str) -> Result<zeroize::Zeroizing<Vec<u8>>, keychain::KeychainFailure> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        match &self.answer {
            Ok(bytes) if account == self.account => Ok(zeroize::Zeroizing::new(bytes.clone())),
            Ok(_) => Err(keychain::KeychainFailure::Missing),
            Err(failure) => Err(*failure),
        }
    }
}

#[test]
fn backup_schedule_keychain_source_on_the_mac_and_a_file_elsewhere_or_when_given() {
    let config = parse("[backup]\npassword_file = \"/Users/me/Hub/backup-password\"\n").expect("config");
    let source = BackupSettings::from_config(&config.backup).password.expect("a source");
    if cfg!(target_os = "macos") {
        assert_eq!(source, PasswordSource::Keychain { account: "/Users/me/Hub/backup-password".to_owned() });
    } else {
        assert_eq!(source, PasswordSource::File(PathBuf::from("/Users/me/Hub/backup-password")));
    }
    // A scheduled run and a manual run without a file use the configured source.
    let dir = tempfile::tempdir().unwrap();
    let script = Arc::new(Script::default());
    let schedule = scheduler(settings(true), script.clone(), dir.path(), 0);
    assert!(matches!(schedule.tick(10 * 60 * 1000), Tick::Ran(Ok(()))));
    schedule.run_now(None, None).expect("manual");
    schedule.run_now(None, Some(Path::new("/given"))).expect("manual with a file");
    let jobs = script.jobs.lock().unwrap().clone();
    let configured = configured(Path::new("/backup/password"));
    assert_eq!(jobs[0].password, configured);
    assert_eq!(jobs[1].password, configured);
    assert_eq!(jobs[2].password, PasswordSource::File(PathBuf::from("/given")));
}

#[test]
fn backup_schedule_the_keychain_password_runs_the_backup_and_an_unreadable_item_is_unavailable() {
    use keychain::{BACKUP_PASSWORD_UNAVAILABLE, KeychainFailure, read_keychain_password};
    let held = FakeKeychain::holding("/Hub/backup-password", PASSWORD.as_bytes());
    assert_eq!(read_keychain_password(&held, "/Hub/backup-password").unwrap().as_str(), PASSWORD);
    let dir = tempfile::tempdir().unwrap();
    let waiting = password_file(dir.path(), "backup-password", PASSWORD.as_bytes(), 0o600);
    let cases: Vec<(FakeKeychain, &str, &str)> = vec![
        (FakeKeychain::failing(KeychainFailure::Missing), "/Hub/backup-password", "is not in the Keychain"),
        (FakeKeychain::failing(KeychainFailure::Missing), waiting.to_str().unwrap(), "does not read the file"),
        (FakeKeychain::failing(KeychainFailure::Refused), "/Hub/backup-password", "may not read"),
        (FakeKeychain::failing(KeychainFailure::Unreadable), "/Hub/backup-password", "cannot be read"),
        (FakeKeychain::holding("/Hub/backup-password", &[0xff, 0xfe]), "/Hub/backup-password", "cannot be read"),
        (FakeKeychain::holding("/Hub/backup-password", &[b'a'; 2000]), "/Hub/backup-password", "cannot be read"),
        (FakeKeychain::holding("/Hub/backup-password", b""), "/Hub/backup-password", "cannot be read"),
    ];
    for (keychain, account, words) in &cases {
        let refusal = read_keychain_password(keychain, account).expect_err("refused");
        assert_eq!(refusal.code, BACKUP_PASSWORD_UNAVAILABLE);
        assert!(refusal.message.contains(words), "{}", refusal.message);
        assert!(refusal.message.contains("save the recovery password again"), "{}", refusal.message);
        assert!(!refusal.message.contains(PASSWORD));
    }
    // The waiting file is never read as a fallback.
    assert!(waiting.exists());

    // Through the service's runner: the run is refused, recorded with its
    // code and message, and retried at the retry wait.
    let root = crate::private_tempdir().unwrap();
    let store = HubStore::initialize(root.path().join("data")).expect("store");
    let destination = root.path().join("destination");
    fs::create_dir(&destination).unwrap();
    fs::set_permissions(&destination, fs::Permissions::from_mode(0o700)).unwrap();
    let state_dir = root.path().join("state");
    fs::create_dir(&state_dir).unwrap();
    let mut live = settings(true);
    live.destination = Some(destination.clone());
    let refused = Arc::new(FakeKeychain::failing(KeychainFailure::Refused));
    let runner = StoreBackupRunner::with_keychain(store, refused.clone());
    let schedule = scheduler(live.clone(), Arc::new(runner), &state_dir, 0);
    if cfg!(target_os = "macos") {
        let first = 10 * 60 * 1000;
        match schedule.tick(first) {
            Tick::Ran(Err(refusal)) => assert_eq!(refusal.code, BACKUP_PASSWORD_UNAVAILABLE),
            other => panic!("{other:?}"),
        }
        assert_eq!(refused.reads.load(Ordering::SeqCst), 1);
        let status = schedule.status_at(first);
        assert_eq!(status["lastFailureCode"], BACKUP_PASSWORD_UNAVAILABLE);
        assert!(status["lastFailureMessage"].as_str().unwrap().contains("save the recovery password again"));
        assert_eq!(status["nextRunMs"], first + live.retry_ms);
        assert_eq!(fs::read_dir(&destination).unwrap().count(), 0, "nothing was written");
    } else {
        // Elsewhere the configured file is read and the Keychain is never asked.
        let refusal = schedule.run_now(None, None).expect_err("no such file");
        assert_eq!(refusal.code, password::PASSWORD_FILE_INVALID);
        assert_eq!(refused.reads.load(Ordering::SeqCst), 0);
    }
}

#[cfg(target_os = "macos")]
#[test]
#[ignore = "real Keychain calls; run with --ignored and TESATLAS_HUB_KEYCHAIN_GUEST=1 in a disposable-keychain environment"]
fn backup_schedule_the_service_reads_a_disposable_keychain_without_a_prompt() {
    use keychain::{KEYCHAIN_SERVICE, KeychainFailure, PasswordKeychain, SystemKeychain, classify};
    use security_framework::os::macos::keychain::CreateOptions;
    // DEC-156: this test makes real Keychain calls, so it is ignored and also
    // refuses to run unless `TESATLAS_HUB_KEYCHAIN_GUEST=1` marks a
    // disposable-keychain environment; elsewhere the injected stores above
    // cover the same rules.
    assert!(
        std::env::var_os("TESATLAS_HUB_KEYCHAIN_GUEST").is_some(),
        "needs TESATLAS_HUB_KEYCHAIN_GUEST=1 (a disposable-keychain environment)"
    );
    // A disposable keychain in a private folder under the temp folder; the
    // login keychain is never touched. Its own (random, unprinted) password
    // unlocks it.
    let root = crate::private_tempdir().unwrap();
    assert!(root.path().starts_with(std::env::temp_dir()), "the disposable keychain stays in the temp folder");
    let unlock = uuid::Uuid::new_v4().to_string();
    let disposable = CreateOptions::new()
        .password(&unlock)
        .prompt_user(false)
        .create(root.path().join("backup-test.keychain"))
        .expect("disposable keychain");
    let account = "/Users/fixture/Library/Application Support/Tesatlas Hub/backup-password";
    disposable
        .add_generic_password(KEYCHAIN_SERVICE, account, PASSWORD.as_bytes())
        .expect("item");
    let reader = SystemKeychain::only(disposable);
    assert_eq!(keychain::read_keychain_password(&reader, account).unwrap().as_str(), PASSWORD);
    assert_eq!(reader.read("/another/hub/backup-password").err(), Some(KeychainFailure::Missing));
    // M06-T17: the service replaces its own item in place and reads it back.
    keychain::store_password(&reader, account, b"another long recovery password").expect("replaced");
    assert_eq!(reader.read(account).unwrap().as_slice(), b"another long recovery password");
    keychain::store_password(&reader, "/new/hub/backup-password", PASSWORD.as_bytes()).expect("added");
    assert_eq!(
        keychain::compare_password(&reader, "/new/hub/backup-password", PASSWORD.as_bytes()).unwrap(),
        keychain::Comparison::Equal
    );
    assert!(
        security_framework::os::macos::keychain::SecKeychain::user_interaction_allowed().unwrap(),
        "the read gives the user interface back to the process"
    );
    assert_eq!(classify(-25300), KeychainFailure::Missing);
    assert_eq!(classify(-25308), KeychainFailure::Refused);
    assert_eq!(classify(-25293), KeychainFailure::Refused);
    assert_eq!(classify(-50), KeychainFailure::Unreadable);
}

// M06-T13: `backup.password_source` names where the password comes from.

/// The `[backup]` table alone, validated as on the Mac (`macos`) or elsewhere.
fn backup_table(table: &str, macos: bool) -> Result<BackupConfig, crate::config::ConfigError> {
    let config: BackupConfig = toml::from_str(table).expect("a [backup] table");
    config.validate_on(Path::new("/data/hub"), macos).map(|()| config)
}

fn invalid_message(result: Result<BackupConfig, crate::config::ConfigError>) -> &'static str {
    match result {
        Err(crate::config::ConfigError::Invalid(message)) => message,
        other => panic!("{other:?}"),
    }
}

#[test]
fn backup_password_source_each_value_is_accepted_where_valid() {
    use crate::config::BackupPasswordSource;
    // The Keychain on the Mac, with no password_file: the default account.
    let keychain = backup_table(
        "enabled = true\ndestination = \"/Volumes/Backups/hub\"\npassword_source = \"keychain\"\n",
        true,
    )
    .expect("keychain without a path on the Mac");
    assert_eq!(keychain.password_source, Some(BackupPasswordSource::Keychain));
    assert_eq!(
        BackupSettings::from_config_on(&keychain, true).password,
        Some(PasswordSource::Keychain { account: keychain::DEFAULT_ACCOUNT.to_owned() })
    );
    // With a configured path: that path is the item's account.
    let named = backup_table(
        "enabled = true\ndestination = \"/b\"\npassword_source = \"keychain\"\npassword_file = \"/Users/me/Hub/backup-password\"\n",
        true,
    )
    .expect("keychain with a configured path");
    assert_eq!(
        BackupSettings::from_config_on(&named, true).password,
        Some(PasswordSource::Keychain { account: "/Users/me/Hub/backup-password".to_owned() })
    );
    // A file, on the Mac and elsewhere.
    for macos in [true, false] {
        let file = backup_table(
            "enabled = true\ndestination = \"/b\"\npassword_source = \"file\"\npassword_file = \"/run/credentials/hub/backup-password\"\n",
            macos,
        )
        .expect("file with a path");
        assert_eq!(file.password_source_on(macos), BackupPasswordSource::File);
        assert_eq!(
            BackupSettings::from_config_on(&file, macos).password,
            Some(PasswordSource::File(PathBuf::from("/run/credentials/hub/backup-password")))
        );
    }
    // Through the service's own loader on this system.
    let native = if cfg!(target_os = "macos") { "keychain" } else { "file" };
    let loaded = parse(&format!(
        "[backup]\nenabled = true\ndestination = \"/b\"\npassword_source = \"{native}\"\npassword_file = \"/p\"\n"
    ))
    .expect("the native source loads");
    assert_eq!(loaded.backup.effective_password_source(), loaded.backup.password_source.unwrap());
    // Any other value is refused by name.
    assert!(parse("[backup]\npassword_source = \"environment\"\n").is_err());
    assert!(parse("[backup]\npassword_source = \"Keychain\"\n").is_err());
}

#[test]
fn backup_password_source_keychain_is_refused_off_the_mac() {
    for table in [
        "password_source = \"keychain\"\n",
        "enabled = true\ndestination = \"/b\"\npassword_source = \"keychain\"\npassword_file = \"/p\"\n",
    ] {
        let message = invalid_message(backup_table(table, false));
        assert!(message.contains("only on macOS") && message.contains("\"file\""), "{message}");
    }
    let loaded = parse("[backup]\npassword_source = \"keychain\"\n");
    if cfg!(target_os = "macos") {
        loaded.expect("the Mac accepts the Keychain");
    } else {
        assert!(loaded.is_err(), "the service refuses the Keychain off the Mac");
    }
}

#[test]
fn backup_password_source_file_without_a_path_is_refused() {
    for macos in [true, false] {
        for table in [
            "password_source = \"file\"\n",
            "enabled = true\ndestination = \"/b\"\npassword_source = \"file\"\n",
        ] {
            let message = invalid_message(backup_table(table, macos));
            assert!(message.contains("backup.password_file is required"), "{message}");
        }
        // The path rules stay: an absolute path only.
        let relative = backup_table("password_source = \"file\"\npassword_file = \"relative\"\n", macos);
        assert_eq!(invalid_message(relative), "backup.password_file must be absolute");
    }
    assert!(parse("[backup]\npassword_source = \"file\"\n").is_err());
}

#[test]
fn backup_password_source_an_old_configuration_loads_with_the_same_behaviour() {
    use crate::config::BackupPasswordSource;
    let old = "enabled = true\ndestination = \"/Volumes/Backups/hub\"\npassword_file = \"/Users/me/Hub/backup-password\"\n";
    // The Mac: the Keychain item named by the path (M06-T12); elsewhere: the file.
    let mac = backup_table(old, true).expect("loads on the Mac");
    assert_eq!(mac.password_source, None);
    assert_eq!(mac.password_source_on(true), BackupPasswordSource::Keychain);
    assert_eq!(
        BackupSettings::from_config_on(&mac, true).password,
        Some(PasswordSource::Keychain { account: "/Users/me/Hub/backup-password".to_owned() })
    );
    let elsewhere = backup_table(old, false).expect("loads elsewhere");
    assert_eq!(elsewhere.password_source_on(false), BackupPasswordSource::File);
    assert_eq!(
        BackupSettings::from_config_on(&elsewhere, false).password,
        Some(PasswordSource::File(PathBuf::from("/Users/me/Hub/backup-password")))
    );
    // Still required while enabled, with the earlier message, on both.
    for macos in [true, false] {
        let message = invalid_message(backup_table("enabled = true\ndestination = \"/b\"\n", macos));
        assert_eq!(
            message,
            "backup.destination and backup.password_file are required while backup.enabled is true"
        );
        // Not enabled and no path: no source, so a manual run without a file is refused.
        let bare = backup_table("destination = \"/b\"\n", macos).expect("loads");
        assert_eq!(BackupSettings::from_config_on(&bare, macos).password, None);
    }
    let dir = tempfile::tempdir().unwrap();
    let script = Arc::new(Script::default());
    let bare = parse("[backup]\ndestination = \"/b\"\n").expect("loads");
    let schedule = scheduler(BackupSettings::from_config(&bare.backup), script.clone(), dir.path(), 0);
    assert_eq!(schedule.run_now(None, None).expect_err("no source").code, BACKUP_NOT_CONFIGURED);
    assert_eq!(schedule.status_at(0)["configured"], json!(false));
    assert_eq!(script.count(), 0);
    // The service's own loader on this system gives the platform's meaning.
    let native = parse(&format!("[backup]\n{old}")).expect("an old configuration loads");
    assert_eq!(
        BackupSettings::from_config(&native.backup).password,
        Some(configured(Path::new("/Users/me/Hub/backup-password")))
    );
}

#[test]
fn backup_password_source_the_schedule_reads_the_named_source_only() {
    use keychain::{BACKUP_PASSWORD_UNAVAILABLE, KeychainFailure};
    let root = crate::private_tempdir().unwrap();
    let store = HubStore::initialize(root.path().join("data")).expect("store");
    let destination = root.path().join("destination");
    fs::create_dir(&destination).unwrap();
    fs::set_permissions(&destination, fs::Permissions::from_mode(0o700)).unwrap();
    // A valid password file at the configured path in every case.
    let file = password_file(root.path(), "backup-password", format!("{PASSWORD}\n").as_bytes(), 0o600);
    let account = file.to_string_lossy().into_owned();
    let mut index = 0;
    let mut run = |source: PasswordSource, keychain: Arc<FakeKeychain>| {
        index += 1;
        let state_dir = root.path().join(format!("state-{index}"));
        fs::create_dir(&state_dir).unwrap();
        let mut live = settings(true);
        live.destination = Some(destination.clone());
        live.password = Some(source);
        let runner = StoreBackupRunner::with_keychain(store.clone(), keychain);
        let schedule = scheduler(live, Arc::new(runner), &state_dir, 0);
        match schedule.tick(10 * 60 * 1000) {
            Tick::Ran(result) => result.map(|()| schedule.last().last_generation),
            other => panic!("{other:?}"),
        }
    };

    // Keychain: the file beside it is never read, even when the item is missing.
    let missing = Arc::new(FakeKeychain::failing(KeychainFailure::Missing));
    let refusal = run(PasswordSource::Keychain { account: account.clone() }, missing.clone())
        .expect_err("no fallback to the file");
    assert_eq!(refusal.code, BACKUP_PASSWORD_UNAVAILABLE);
    assert_eq!(missing.reads.load(Ordering::SeqCst), 1);
    assert_eq!(fs::read_dir(&destination).unwrap().count(), 0, "nothing was written");
    let held = Arc::new(FakeKeychain::holding(keychain::DEFAULT_ACCOUNT, PASSWORD.as_bytes()));
    run(PasswordSource::Keychain { account: keychain::DEFAULT_ACCOUNT.to_owned() }, held.clone())
        .expect("the Keychain item runs the backup");
    assert_eq!(held.reads.load(Ordering::SeqCst), 1);

    // File: the Keychain is never asked, even when it holds the password.
    let unused = Arc::new(FakeKeychain::holding(&account, PASSWORD.as_bytes()));
    run(PasswordSource::File(file.clone()), unused.clone()).expect("the file runs the backup");
    let absent = root.path().join("absent-password");
    let refusal = run(PasswordSource::File(absent), unused.clone()).expect_err("no fallback to the Keychain");
    assert_eq!(refusal.code, password::PASSWORD_FILE_INVALID);
    assert_eq!(unused.reads.load(Ordering::SeqCst), 0);
    assert!(file.exists(), "the file is left as it was");
}

// M06-T17: the service binary owns the Keychain item (DEC-123 option A).

/// An injected Keychain that writes in place, or fails or alters a write when
/// told to. Never a real keychain.
#[derive(Default)]
struct MemoryKeychain {
    items: std::sync::Mutex<std::collections::HashMap<String, Vec<u8>>>,
    write_failure: Option<keychain::KeychainFailure>,
    alter_writes: bool,
}

impl MemoryKeychain {
    fn holding(account: &str, password: &[u8]) -> Self {
        let keychain = Self::default();
        keychain.items.lock().unwrap().insert(account.to_owned(), password.to_vec());
        keychain
    }
}

impl keychain::PasswordKeychain for MemoryKeychain {
    fn read(&self, account: &str) -> Result<zeroize::Zeroizing<Vec<u8>>, keychain::KeychainFailure> {
        self.items.lock().unwrap().get(account).cloned().map(zeroize::Zeroizing::new).ok_or(keychain::KeychainFailure::Missing)
    }

    fn write(&self, account: &str, password: &[u8]) -> Result<(), keychain::KeychainFailure> {
        if let Some(failure) = self.write_failure {
            return Err(failure);
        }
        let mut value = password.to_vec();
        if self.alter_writes {
            value.push(b'x');
        }
        self.items.lock().unwrap().insert(account.to_owned(), value);
        Ok(())
    }

    fn create_if_missing(&self, account: &str, password: &[u8]) -> Result<bool, keychain::KeychainFailure> {
        if let Some(failure) = self.write_failure {
            return Err(failure);
        }
        let mut items = self.items.lock().unwrap();
        let std::collections::hash_map::Entry::Vacant(item) = items.entry(account.to_owned()) else {
            return Ok(false);
        };
        item.insert(password.to_vec());
        Ok(true)
    }
}

#[test]
fn backup_issue_186_a_new_account_leaves_the_previous_archive_recoverable() {
    use keychain::{create_password, read_keychain_password};

    let previous = "/Hub/backup-password";
    let pending = "/Hub/backup-password-next";
    let next_password = "synthetic replacement password";
    let memory = Arc::new(MemoryKeychain::holding(previous, PASSWORD.as_bytes()));
    let root = crate::private_tempdir().unwrap();
    let store = HubStore::initialize(root.path().join("hub")).expect("store");
    let destination = root.path().join("backups");
    fs::create_dir(&destination).unwrap();
    fs::set_permissions(&destination, fs::Permissions::from_mode(0o700)).unwrap();
    let mut running = settings(false);
    running.destination = Some(destination);
    running.password = Some(PasswordSource::Keychain { account: previous.to_owned() });
    let runner = Arc::new(StoreBackupRunner::with_keychain(store.clone(), memory.clone()));
    let report = scheduler(running, runner, root.path(), 0).run_now(None, None).expect("backup");
    let bundle = PathBuf::from(report["path"].as_str().expect("archive path"));

    assert!(create_password(memory.as_ref(), previous, next_password.as_bytes()).is_err());
    create_password(memory.as_ref(), pending, next_password.as_bytes()).expect("stage next account");
    assert_eq!(read_keychain_password(memory.as_ref(), pending).unwrap().as_str(), next_password);
    let old_password = read_keychain_password(memory.as_ref(), previous).expect("previous account still works");
    verify_encrypted_backup(&bundle, &old_password).expect("verify the older archive");
    let restored = root.path().join("restored");
    data_recovery::restore_encrypted_backup(&bundle, &old_password, &restored).expect("restore the older archive");
    assert_eq!(HubStore::initialize(&restored).unwrap().installation_id().unwrap(),
               store.installation_id().unwrap());
}

/// REV-CX-M06-T12 findings 2 and 3, REV-CX-M06-T08 finding 1 (producer).
#[test]
fn backup_password_source_store_replaces_in_place_reads_back_and_keeps_the_old_password() {
    use keychain::{BACKUP_PASSWORD_INVALID, BACKUP_PASSWORD_UNAVAILABLE, KeychainFailure, read_keychain_password, store_password};
    let account = "/Hub/backup-password";
    let memory = MemoryKeychain::default();
    store_password(&memory, account, PASSWORD.as_bytes()).expect("added");
    assert_eq!(read_keychain_password(&memory, account).unwrap().as_str(), PASSWORD);
    store_password(&memory, account, b"another long recovery password").expect("replaced");
    assert_eq!(read_keychain_password(&memory, account).unwrap().as_str(), "another long recovery password");
    // A write that fails leaves the stored password as it was.
    let failing = MemoryKeychain { write_failure: Some(KeychainFailure::Refused), ..MemoryKeychain::holding(account, PASSWORD.as_bytes()) };
    let refusal = store_password(&failing, account, b"a third long recovery password").expect_err("refused");
    assert_eq!(refusal.code, BACKUP_PASSWORD_UNAVAILABLE);
    assert_eq!(read_keychain_password(&failing, account).unwrap().as_str(), PASSWORD);
    // A read-back that differs is reported, never taken as saved.
    let altering = MemoryKeychain { alter_writes: true, ..MemoryKeychain::default() };
    let refusal = store_password(&altering, account, PASSWORD.as_bytes()).expect_err("read-back differs");
    assert_eq!(refusal.code, BACKUP_PASSWORD_UNAVAILABLE);
    assert!(refusal.message.contains("different"), "{refusal}");
    // Only passwords the recovery commands can be given back are stored.
    let long = vec![b'a'; 1025];
    for bad in [&b"short"[..], b"short\nline", &[0xff; 20], &long] {
        let refusal = store_password(&memory, account, bad).expect_err("refused");
        assert_eq!(refusal.code, BACKUP_PASSWORD_INVALID);
        assert!(!refusal.message.contains(PASSWORD), "{refusal}");
    }
    assert_eq!(read_keychain_password(&memory, account).unwrap().as_str(), "another long recovery password");
    assert_eq!(store_password(&memory, "", PASSWORD.as_bytes()).unwrap_err().code, BACKUP_PASSWORD_INVALID);
}

/// REV-CX-M06-T12 finding 5 and REV-CX-M06-T13 finding 4: a caller asks the
/// service whether an item exists and what it holds.
#[test]
fn backup_password_source_compare_and_status_answer_through_the_service_access() {
    use keychain::{BACKUP_PASSWORD_UNAVAILABLE, Comparison, KeychainFailure, compare_password, password_from_input, password_status};
    let account = "/Hub/backup-password";
    let memory = MemoryKeychain::holding(account, PASSWORD.as_bytes());
    assert_eq!(compare_password(&memory, account, PASSWORD.as_bytes()).unwrap(), Comparison::Equal);
    assert_eq!(compare_password(&memory, account, b"another long recovery password").unwrap(), Comparison::Different);
    assert_eq!(compare_password(&memory, "/other/backup-password", PASSWORD.as_bytes()).unwrap(), Comparison::Missing);
    assert!(password_status(&memory, account).unwrap());
    assert!(!password_status(&memory, "unattended-backup").unwrap());
    let refused = FakeKeychain::failing(KeychainFailure::Refused);
    assert_eq!(compare_password(&refused, account, PASSWORD.as_bytes()).unwrap_err().code, BACKUP_PASSWORD_UNAVAILABLE);
    assert_eq!(password_status(&refused, account).unwrap_err().code, BACKUP_PASSWORD_UNAVAILABLE);
    let short = MemoryKeychain::holding(account, b"short");
    assert_eq!(password_status(&short, account).unwrap_err().code, BACKUP_PASSWORD_UNAVAILABLE);
    // Standard input: one line end dropped, at most 1 KiB, never empty.
    assert_eq!(password_from_input(&b"recovery-value\n"[..]).unwrap().as_slice(), b"recovery-value");
    assert_eq!(password_from_input(&b"recovery-value\r\n"[..]).unwrap().as_slice(), b"recovery-value");
    assert!(password_from_input(&b""[..]).is_err());
    assert!(password_from_input(&b"\n"[..]).is_err());
    assert!(password_from_input(&vec![b'a'; 1030][..]).is_err());
}

/// REV-CX-M06-T12 finding 9 and REV-CX-M06-T08 finding 1: a short or altered
/// item is `backup_password_unavailable`, also through the service's runner.
#[test]
fn backup_schedule_a_short_or_altered_keychain_item_is_unavailable_through_the_runner() {
    use keychain::{BACKUP_PASSWORD_UNAVAILABLE, read_keychain_password};
    let account = "/Hub/backup-password";
    // A short item is unavailable. Legacy items with CR, LF or NUL stay readable
    // unchanged (REV-CX-M06-T17 CR-7), so they are not part of this refusal.
    let held = FakeKeychain::holding(account, b"elevenchars");
    assert_eq!(read_keychain_password(&held, account).unwrap_err().code, BACKUP_PASSWORD_UNAVAILABLE);
    for value in [&b"correct horse\nbattery staple"[..], b"correct horse\0battery staple"] {
        let held = FakeKeychain::holding(account, value);
        assert_eq!(read_keychain_password(&held, account).expect("legacy item readable").as_bytes(), value);
    }
    let root = crate::private_tempdir().unwrap();
    let store = HubStore::initialize(root.path().join("data")).expect("store");
    let destination = root.path().join("destination");
    fs::create_dir(&destination).unwrap();
    fs::set_permissions(&destination, fs::Permissions::from_mode(0o700)).unwrap();
    let state_dir = root.path().join("state");
    fs::create_dir(&state_dir).unwrap();
    let mut live = settings(true);
    live.destination = Some(destination.clone());
    live.password = Some(PasswordSource::Keychain { account: account.to_owned() });
    let runner = StoreBackupRunner::with_keychain(store, Arc::new(FakeKeychain::holding(account, b"elevenchars")));
    let schedule = scheduler(live, Arc::new(runner), &state_dir, 0);
    let refusal = schedule.run_now(None, None).expect_err("a short item is refused");
    assert_eq!(refusal.code, BACKUP_PASSWORD_UNAVAILABLE);
    assert_eq!(fs::read_dir(&destination).unwrap().count(), 0, "nothing was written");
}

/// REV-CX-M06-T12 finding 8: the ACL listing names the held file, so a clean
/// file swapped in at the pathname while it runs does not hide the grant.
#[cfg(target_os = "macos")]
#[test]
fn backup_schedule_the_acl_check_inspects_the_opened_file_not_the_pathname() {
    use password::acl_listing_seam::{self, Stage};
    let dir = crate::private_tempdir().unwrap();
    let shared = password_file(dir.path(), "shared", PASSWORD.as_bytes(), 0o600);
    assert!(
        std::process::Command::new("/bin/chmod").arg("+a").arg("group:everyone allow read").arg(&shared).status().unwrap().success()
    );
    let clean = password_file(dir.path(), "clean", PASSWORD.as_bytes(), 0o600);
    let aside = dir.path().join("aside");
    let (named, spare, moved) = (shared.clone(), clean.clone(), aside.clone());
    acl_listing_seam::set(Some(Box::new(move |stage, _| match stage {
        Stage::Before => {
            fs::rename(&named, &moved).unwrap();
            fs::rename(&spare, &named).unwrap();
        }
        Stage::After => {
            fs::rename(&named, &spare).unwrap();
            fs::rename(&moved, &named).unwrap();
        }
    })));
    let result = password::read_password_file(&shared);
    acl_listing_seam::set(None);
    let refusal = result.expect_err("the held file's grant is seen");
    assert_eq!(refusal.code, password::PASSWORD_FILE_INVALID);
    assert!(refusal.message.contains("access control list"), "{refusal}");
    assert!(shared.exists() && clean.exists() && !aside.exists(), "the seam put both files back");
}

/// REV-CX-M06-T17 CR-5: on Linux a named grant under an explicit zero mask
/// leaves mode 0600, so only the descriptor's ACL check can refuse the file.
#[cfg(target_os = "linux")]
#[test]
fn backup_schedule_linux_a_zero_mask_acl_grant_is_refused_by_the_acl_check() {
    let dir = crate::private_tempdir().unwrap();
    let shared = password_file(dir.path(), "masked", PASSWORD.as_bytes(), 0o600);
    let granted = std::process::Command::new("setfacl")
        .arg("--no-mask")
        .arg("--modify")
        .arg("user:nobody:r,mask::---")
        .arg(&shared)
        .status()
        .is_ok_and(|status| status.success());
    if !granted {
        assert!(
            std::env::var_os("TESATLAS_HUB_ALLOW_SKIPPED_TESTS").is_some(),
            "setfacl could not set the grant; install the acl tools, or set TESATLAS_HUB_ALLOW_SKIPPED_TESTS to go without this check"
        );
        return;
    }
    assert_eq!(fs::metadata(&shared).unwrap().permissions().mode() & 0o777, 0o600);
    let refusal = password::read_password_file(&shared).expect_err("the grant is refused");
    assert_eq!(refusal.code, password::PASSWORD_FILE_INVALID);
    assert!(refusal.message.contains("access control list"), "{refusal}");
}

/// REV-CX-M06-T12 finding 10: the Linux parser on an explicit zero mask. A
/// named entry with permissions counts as a grant even when the mask would
/// cut it to nothing: the reader fails closed.
#[test]
fn backup_schedule_linux_acl_parser_with_an_explicit_zero_mask() {
    fn entry(tag: u16, permissions: u16, id: u32) -> Vec<u8> {
        [tag.to_le_bytes().to_vec(), permissions.to_le_bytes().to_vec(), id.to_le_bytes().to_vec()].concat()
    }
    let header = 2_u32.to_le_bytes().to_vec();
    let base = [entry(0x01, 6, u32::MAX), entry(0x04, 0, u32::MAX), entry(0x20, 0, u32::MAX)].concat();
    let masked = [header.clone(), entry(0x01, 6, u32::MAX), entry(0x02, 4, 65534), entry(0x04, 0, u32::MAX), entry(0x10, 0, u32::MAX), entry(0x20, 0, u32::MAX)].concat();
    let empty_named = [header.clone(), entry(0x01, 6, u32::MAX), entry(0x02, 0, 65534), entry(0x04, 0, u32::MAX), entry(0x10, 0, u32::MAX), entry(0x20, 0, u32::MAX)].concat();
    assert!(!password::posix_acl_grants_access(&[header.clone(), base].concat()));
    assert!(password::posix_acl_grants_access(&masked), "a named grant under a zero mask is still refused");
    assert!(!password::posix_acl_grants_access(&empty_named));
}

/// REV-CX-M06-T08 finding 1: an empty password file could never be given back
/// to the recovery commands; a password already in use keeps working.
#[test]
fn backup_schedule_an_empty_password_file_is_refused_and_a_used_one_keeps_working() {
    let dir = crate::private_tempdir().unwrap();
    for (name, bytes) in [("empty-line", &b"\n"[..]), ("crlf-only", b"\r\n")] {
        let file = password_file(dir.path(), name, bytes, 0o600);
        assert_eq!(password::read_password_file(&file).unwrap_err().code, password::PASSWORD_FILE_INVALID);
    }
    let used = password_file(dir.path(), "used", b"short pw\twith tab\n", 0o600);
    assert_eq!(password::read_password_file(&used).unwrap().as_str(), "short pw\twith tab");
}

/// REV-CX-M06-T13 finding 5: the missing-source refusal names every source.
#[test]
fn backup_schedule_the_missing_password_source_refusal_names_the_keychain_and_the_file() {
    let dir = crate::private_tempdir().unwrap();
    let mut unset = settings(true);
    unset.password = None;
    unset.destination = Some(dir.path().to_path_buf());
    let schedule = scheduler(unset, Arc::new(Script::default()), dir.path(), 0);
    let refusal = schedule.run_now(None, None).expect_err("no source");
    assert!(refusal.message.contains("password_source"), "{refusal}");
    assert!(refusal.message.contains("--password-file"), "{refusal}");
}

/// REV-CX-M06-T17 CR-7: a scheduled password file in use with a CR, LF or NUL
/// inside moves into the Keychain with its exact bytes (as a caller frames it
/// on standard input), the service's runner backs up with it, and the
/// recovery commands open that backup from the original file's bytes after a
/// `#pw-file` line. One that ends in CR or LF is refused on store
/// (REV2-CX-M06-T17 CR-8), but an item already holding it still works.
#[test]
fn backup_password_source_a_legacy_password_with_line_ends_or_nul_migrates_and_recovers() {
    use keychain::{Comparison, compare_password, password_from_input, read_keychain_password, store_password};
    let root = crate::private_tempdir().unwrap();
    let store = HubStore::initialize(root.path().join("data")).expect("store");
    store.create_pairing("Schedule fixture", 1_000, 10_000).expect("pairing");
    let account = "/Hub/backup-password";
    let cases: [&[u8]; 5] = [
        b"correct horse\nbattery staple",
        b"correct horse\rbattery staple",
        b"correct horse\0battery staple",
        b"correct horse battery staple\r",
        b"correct horse battery staple\n",
    ];
    for (index, original) in cases.into_iter().enumerate() {
        // The file as the scheduled reader took it: one final LF dropped (a
        // password that ends in CR was written without one).
        let mut body = original.to_vec();
        if original.last() != Some(&b'\r') {
            body.push(b'\n');
        }
        let file = password_file(root.path(), &format!("legacy-{index}"), &body, 0o600);
        let in_use = password::read_password_file(&file).expect("the file was a usable password");
        assert_eq!(in_use.as_bytes(), original);
        // The framing: one more LF unless the password ends in CR.
        let mut framed = original.to_vec();
        if original.last() != Some(&b'\r') {
            framed.push(b'\n');
        }
        let sent = password_from_input(&framed[..]).unwrap();
        assert_eq!(sent.as_slice(), original, "case {index}");
        let memory = if matches!(original.last(), Some(b'\r' | b'\n')) {
            let empty = MemoryKeychain::default();
            store_password(&empty, account, &sent).expect_err("a final line end is not newly stored");
            Arc::new(MemoryKeychain::holding(account, original))
        } else {
            let memory = Arc::new(MemoryKeychain::default());
            store_password(memory.as_ref(), account, &sent).expect("the password in use moves");
            memory
        };
        assert_eq!(compare_password(memory.as_ref(), account, original).unwrap(), Comparison::Equal);
        assert_eq!(read_keychain_password(memory.as_ref(), account).unwrap().as_bytes(), original);
        let destination = root.path().join(format!("destination-{index}"));
        fs::create_dir(&destination).unwrap();
        fs::set_permissions(&destination, fs::Permissions::from_mode(0o700)).unwrap();
        let state_dir = root.path().join(format!("state-{index}"));
        fs::create_dir(&state_dir).unwrap();
        let mut live = settings(false);
        live.destination = Some(destination);
        live.password = Some(PasswordSource::Keychain { account: account.to_owned() });
        let runner = StoreBackupRunner::with_keychain(store.clone(), memory);
        let report = scheduler(live, Arc::new(runner), &state_dir, 0).run_now(None, None).expect("backup");
        let bundle = PathBuf::from(report["path"].as_str().unwrap());
        let mut recovery_input = b"#pw-file\n".to_vec();
        recovery_input.extend_from_slice(&body);
        let recovered = data_recovery::recovery_password_from(&recovery_input[..]).expect("recovery input");
        assert_eq!(recovered.as_bytes(), original, "case {index}");
        verify_encrypted_backup(&bundle, &recovered).expect("the backup opens with the original bytes");
    }
}

/// REV2-CX-M06-T17 CR-8: a password whose last byte is CR or LF is refused on
/// store with a clear message, including the 1,023 x `a` + LF counterexample
/// that no recovery password file of at most 1 KiB can give back; a legacy
/// item with a final LF still reads and compares unchanged.
#[test]
fn backup_password_source_store_refuses_a_final_line_end_and_a_legacy_item_still_reads() {
    use keychain::{BACKUP_PASSWORD_INVALID, Comparison, compare_password, password_from_input, read_keychain_password, store_password};
    let account = "/Hub/backup-password";
    let mut counterexample = vec![b'a'; 1023];
    counterexample.push(b'\n');
    let mut framed = counterexample.clone();
    framed.push(b'\n');
    let sent = password_from_input(&framed[..]).expect("the framing is read");
    assert_eq!(sent.as_slice(), counterexample.as_slice());
    let memory = MemoryKeychain::default();
    let refusal = store_password(&memory, account, &sent).expect_err("refused");
    assert_eq!(refusal.code, BACKUP_PASSWORD_INVALID);
    assert!(refusal.message.contains("line break"), "{refusal}");
    assert!(memory.items.lock().unwrap().is_empty(), "nothing is written");
    for ending in [&b"\n"[..], b"\r", b"\r\n"] {
        let mut password = b"correct horse battery staple".to_vec();
        password.extend_from_slice(ending);
        let refusal = store_password(&memory, account, &password).expect_err("refused");
        assert_eq!(refusal.code, BACKUP_PASSWORD_INVALID);
        assert!(refusal.message.contains("line break"), "{refusal}");
    }
    assert!(memory.items.lock().unwrap().is_empty(), "nothing is written");
    // A line end inside, or a password of exactly 1 KiB without one, is still stored.
    store_password(&memory, account, b"correct horse\nbattery staple").expect("stored");
    store_password(&memory, account, &vec![b'a'; 1024]).expect("stored");
    // An item already holding a final LF (stored before this rule) reads unchanged.
    let legacy = MemoryKeychain::holding(account, &counterexample);
    assert_eq!(read_keychain_password(&legacy, account).unwrap().as_bytes(), counterexample.as_slice());
    assert_eq!(compare_password(&legacy, account, &counterexample).unwrap(), Comparison::Equal);
}

/// REV-CX-M06-T17 CR-6: an item holding the same bytes as an old file but not
/// a password the service can use is a refusal, never `equal`, so a caller
/// keeps the file.
#[test]
fn backup_password_source_an_equal_but_unusable_item_is_not_equal() {
    use keychain::{BACKUP_PASSWORD_UNAVAILABLE, compare_password};
    let account = "/Hub/backup-password";
    for unusable in [&b"short"[..], &[0xff; 20]] {
        let memory = MemoryKeychain::holding(account, unusable);
        let refusal = compare_password(&memory, account, unusable).expect_err("not a usable password");
        assert_eq!(refusal.code, BACKUP_PASSWORD_UNAVAILABLE);
    }
}

/// Issue #38: a stopping service quiesces its schedule at once, waits for a
/// scheduled run only within the shared budget, keeps owning the run that
/// outlives it, and starts no new manual backup.
#[test]
fn design_later_38_backup_stop_is_bounded_by_the_budget_and_starts_no_new_run() {
    use crate::runtime::shutdown::{ShutdownBudget, SystemMonotonic};
    let dir = tempfile::tempdir().unwrap();
    let (entered_tx, entered_rx) = mpsc::sync_channel(1);
    let (release_tx, release_rx) = mpsc::channel();
    let runner = Arc::new(Blocking {
        entered: entered_tx,
        release: Mutex::new(release_rx),
        runs: AtomicUsize::new(0),
    });
    let mut due = settings(true);
    due.startup_delay_ms = 0;
    let schedule = BackupScheduler::start(
        due,
        runner.clone(),
        dir.path().join(state::STATE_FILE),
        Box::new(|| false),
    )
    .expect("start");
    entered_rx.recv_timeout(Duration::from_secs(10)).expect("the scheduled run started");
    let budget = ShutdownBudget::new(
        Arc::new(SystemMonotonic::default()),
        Duration::from_millis(300),
        Duration::from_millis(100),
    );
    let began = std::time::Instant::now();
    let timeout = schedule.stop_within(&budget).expect_err("the run outlives the budget");
    assert_eq!(timeout.stage, "backup schedule");
    assert!(began.elapsed() < Duration::from_secs(2), "the stop is bounded: {:?}", began.elapsed());
    assert!(schedule.thread.lock().unwrap().is_some(), "the run is still owned");
    // No new backup starts once the stop was accepted.
    let refused = schedule.run_now(None, None).expect_err("stopping");
    assert_eq!(refused.code, BACKUP_CANCELLED);
    assert_eq!(runner.runs.load(Ordering::SeqCst), 1);
    // The owned run finishes and is joined.
    release_tx.send(()).unwrap();
    schedule.stop();
    assert!(schedule.thread.lock().unwrap().is_none());
    assert_eq!(runner.runs.load(Ordering::SeqCst), 1, "no run after the stop");
}

#[test]
fn backup_schedule_warns_when_rotation_fails_without_leaking_the_report_or_retrying() {
    let dir = tempfile::tempdir().unwrap();
    let script = Arc::new(Script::default());
    let schedule = scheduler(settings(true), script.clone(), dir.path(), 0);
    let trace = dir.path().join("scheduler.log");
    let sink = Arc::new(fs::File::create(&trace).unwrap());
    let subscriber = tracing_subscriber::fmt()
        .without_time()
        .with_ansi(false)
        .with_max_level(tracing::Level::WARN)
        .with_writer(sink)
        .finish();
    // Keep callsite interest per-dispatcher while other tests install subscribers.
    let _anchor = tracing::Dispatch::new(tracing::subscriber::NoSubscriber::default());
    let _capture = tracing::subscriber::set_default(subscriber);
    let first = 2 * 60 * 1000;
    for (index, rotation_error) in [
        Some("permission denied at /private/generations"),
        Some("skipped at /private/volume"),
        None,
    ]
    .into_iter()
    .enumerate()
    {
        let generation = format!("saved-{index}");
        let retention_code = rotation_error.map(|_| "backup_retention_incomplete");
        script.next(Ok(json!({"generation": generation, "path": "/private/backup", "rotationError": rotation_error, "retentionCode": retention_code})));
        let due = first + i64::try_from(index).unwrap() * 6 * HOUR;
        assert!(matches!(schedule.tick(due), Tick::Ran(Ok(()))));
        assert!(matches!(
            schedule.tick(due + 15 * 60 * 1000),
            Tick::NotDue { .. }
        ));
        assert_eq!(schedule.last().last_success_ms, Some(due));
        assert_eq!(
            schedule.last().last_generation.as_deref(),
            Some(generation.as_str())
        );
        let log = fs::read_to_string(&trace).unwrap();
        assert!(
            !log.contains("/private")
                && !log.contains("permission denied")
                && !log.contains("skipped at")
        );
        assert_eq!(
            log.matches("backup_retention_incomplete").count(),
            (index + 1).min(2)
        );
    }
}

/// A keep count that cannot be met stays visible beside the last good backup,
/// across a failed attempt and a restart, until a backup meets it.
#[test]
fn backup_schedule_status_names_the_retention_of_the_last_good_backup() {
    let dir = tempfile::tempdir().unwrap();
    let script = Arc::new(Script::default());
    let schedule = scheduler(settings(true), script.clone(), dir.path(), 0);
    assert_eq!(schedule.status()["retentionCode"], Value::Null);
    script.next(Ok(json!({
        "generation": "saved-0",
        "rotationError": "kept at /private/generations",
        "retentionCode": "backup_retention_unprotected",
    })));
    assert!(matches!(schedule.tick(HOUR), Tick::Ran(Ok(()))));
    assert_eq!(schedule.status()["retentionCode"], json!("backup_retention_unprotected"));
    script.next(Err(OperatorRefusal::new("fixture_refused", "synthetic refusal")));
    assert!(matches!(schedule.tick(8 * HOUR), Tick::Ran(Err(_))));
    drop(schedule);
    let state = fs::read_to_string(dir.path().join(state::STATE_FILE)).unwrap();
    assert!(!state.contains("/private"), "the state holds a code only");

    let restarted = scheduler(settings(true), script.clone(), dir.path(), 9 * HOUR);
    assert_eq!(restarted.status()["retentionCode"], json!("backup_retention_unprotected"));
    // Text that is no code of the operation is never passed on.
    script.next(Ok(json!({"generation": "saved-1", "retentionCode": "/private/generations"})));
    assert!(matches!(restarted.tick(10 * HOUR), Tick::Ran(Ok(()))));
    assert_eq!(restarted.status()["retentionCode"], Value::Null);
    // An earlier build refuses a field it does not know, so none is left.
    let state = fs::read_to_string(dir.path().join(state::STATE_FILE)).unwrap();
    assert!(!state.contains("last_retention_code"), "{state}");
}

#[test]
fn backup_schedule_clock_correction_does_not_slide_success_or_retry() {
    for first_fails in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let script = Arc::new(Script::default());
        let s = settings(true);
        let interval = if first_fails {
            s.retry_ms
        } else {
            s.interval_ms
        };
        let schedule = scheduler(s, script.clone(), dir.path(), 0);
        if first_fails {
            script.next(Err(OperatorRefusal::new(
                "fixture_refused",
                "synthetic refusal",
            )));
        }
        let old = 24 * HOUR;
        assert!(matches!(schedule.tick(old),Tick::Ran(outcome) if outcome.is_err()==first_fails));
        let corrected = 2 * HOUR;
        let deadline = corrected + interval;
        for now in [corrected, corrected + 1_000, deadline - 1] {
            assert!(
                matches!(schedule.tick(now),Tick::NotDue{wait_ms} if wait_ms==deadline-now),
                "anchored deadline after failure={first_fails} at {now}"
            );
            assert_eq!(schedule.status_at(now)["nextRunMs"], deadline);
            assert_eq!(schedule.last().last_attempt_ms, Some(old));
        }
        assert!(matches!(schedule.tick(deadline), Tick::Ran(Ok(()))));
        assert_eq!(script.count(), 2);
        assert_eq!(schedule.last().last_success_ms, Some(deadline));
    }
}

#[test]
fn backup_schedule_clock_correction_on_restart_anchors_at_startup() {
    let dir = tempfile::tempdir().unwrap();
    let script = Arc::new(Script::default());
    let previous = scheduler(settings(true), script.clone(), dir.path(), 0);
    assert!(matches!(previous.tick(30 * HOUR), Tick::Ran(Ok(()))));
    drop(previous);
    let restarted = scheduler(settings(true), script.clone(), dir.path(), HOUR);
    assert_eq!(restarted.status_at(2 * HOUR)["nextRunMs"], 7 * HOUR);
    assert_eq!(restarted.last().last_success_ms, Some(30 * HOUR));
    assert!(matches!(restarted.tick(7 * HOUR), Tick::Ran(Ok(()))));
    assert_eq!(script.count(), 2);
}

#[test]
fn backup_schedule_rechecks_due_time_after_a_manual_run_wins_the_slot() {
    let dir = tempfile::tempdir().unwrap();
    let script = Arc::new(Script::default());
    let owner = Arc::new(std::sync::OnceLock::<std::sync::Weak<BackupScheduler>>::new());
    let reference = Arc::clone(&owner);
    let fire = AtomicBool::new(true);
    let due = HOUR;
    let schedule = Arc::new(
        BackupScheduler::start_at(
            settings(true),
            script.clone(),
            dir.path().join(state::STATE_FILE),
            Box::new(move || {
                if fire.swap(false, Ordering::SeqCst) {
                    let manual = reference.get().unwrap().upgrade().unwrap();
                    let job = manual.shared.scheduled_job().unwrap();
                    manual
                        .shared
                        .execute_manual(&job, due)
                        .expect("manual backup");
                }
                false
            }),
            0,
            false,
        )
        .unwrap(),
    );
    assert!(owner.set(Arc::downgrade(&schedule)).is_ok());
    let outcome = schedule.tick(due);
    assert_eq!(script.count(), 1, "manual and scheduled backup overlapped");
    assert!(
        matches!(outcome,Tick::NotDue{wait_ms} if wait_ms==6*HOUR),
        "{outcome:?}"
    );
    assert!(matches!(schedule.tick(due + 6 * HOUR), Tick::Ran(Ok(()))));
    assert_eq!(script.count(), 2);
}

#[test]
fn backup_schedule_clock_correction_keeps_the_retry_after_an_overdue_failure() {
    let dir = tempfile::tempdir().unwrap();
    let runner = Arc::new(Script::default());
    let settings = settings(true);
    let retry = settings.retry_ms;
    let schedule = scheduler(settings, runner.clone(), dir.path(), 0);
    assert!(matches!(schedule.tick(20 * HOUR), Tick::Ran(Ok(()))));
    runner.next(Err(OperatorRefusal::new(
        "fixture_refused",
        "synthetic refusal",
    )));
    assert!(matches!(schedule.tick(27 * HOUR), Tick::Ran(Err(_))));
    let reset = 3 * HOUR;
    assert!(matches!(schedule.tick(reset),Tick::NotDue{wait_ms} if wait_ms==retry));
    assert!(matches!(
        schedule.tick(reset + retry - 1),
        Tick::NotDue { wait_ms: 1 }
    ));
    assert!(matches!(schedule.tick(reset + retry), Tick::Ran(Ok(()))));
    assert_eq!(runner.count(), 3);
}

#[test]
fn backup_schedule_health_changes_just_past_the_limit() {
    use check::{BackupHealth, judge};
    // A quarter of the interval on top of it, but 1 hour at least and 6 at most.
    // The first backup is due at once.
    for (interval, allowance) in [(HOUR, HOUR), (8 * HOUR, 2 * HOUR), (48 * HOUR, 6 * HOUR)] {
        let since = 1_000 * HOUR;
        for (success, limit, in_time) in [
            (Some(since), interval + allowance, BackupHealth::Ok),
            (None, allowance, BackupHealth::Waiting),
        ] {
            let state = ScheduleState {
                last_success_ms: success,
                waiting_since_ms: success.is_none().then_some(since),
                ..ScheduleState::default()
            };
            assert_eq!(judge(Some(&state), interval, since + limit), in_time);
            assert_eq!(judge(Some(&state), interval, since + limit + 1), BackupHealth::Overdue);
            assert_eq!(judge(Some(&state), interval, since - 60_000), in_time);
            assert_eq!(judge(Some(&state), interval, since - 60_001), BackupHealth::Unknown);
        }
    }
    assert_eq!(judge(Some(&ScheduleState::default()), HOUR, 0), BackupHealth::Unknown);
}

#[test]
fn backup_schedule_health_fails_on_a_failed_scheduled_run_only() {
    use check::{BackupHealth, judge};
    let dir = tempfile::tempdir().unwrap();
    let script = Arc::new(Script::default());
    let s = settings(true);
    let first = s.startup_delay_ms;
    let schedule = scheduler(s.clone(), script.clone(), dir.path(), 0);
    let health = |now| judge(Some(&schedule.last()), s.interval_ms, now);
    script.next(Err(OperatorRefusal::new(BACKUP_CANCELLED, "service is stopping")));
    assert!(matches!(schedule.tick(first), Tick::Ran(Err(_))));
    assert_eq!(health(first), BackupHealth::Waiting);
    script.next(Err(OperatorRefusal::new(BACKUP_FAILED, "destination is full")));
    assert!(schedule.run_now(None, None).is_err());
    assert_eq!(health(first), BackupHealth::Waiting);
    // The manual run ended by the real clock; one step brings the deadline back.
    assert!(matches!(schedule.tick(10 * HOUR), Tick::NotDue { .. }));
    script.next(Err(OperatorRefusal::new(BACKUP_FAILED, "destination is full")));
    let later = 10 * HOUR + s.retry_ms;
    assert!(matches!(schedule.tick(later), Tick::Ran(Err(_))));
    assert_eq!(health(later), BackupHealth::Failed);
}

#[test]
fn backup_schedule_waiting_time_survives_a_restart_and_ends_with_the_first_success() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(state::STATE_FILE);
    let script = Arc::new(Script::default());
    drop(scheduler(settings(true), script.clone(), dir.path(), 1_000));
    assert_eq!(state::read(&path).unwrap().waiting_since_ms, Some(1_000));
    let restarted = scheduler(settings(true), script.clone(), dir.path(), 5 * HOUR);
    assert_eq!(state::read(&path).unwrap().waiting_since_ms, Some(1_000));
    assert!(matches!(restarted.tick(6 * HOUR), Tick::Ran(Ok(()))));
    assert_eq!(state::read(&path).unwrap().waiting_since_ms, None);
    drop(restarted);
    drop(scheduler(settings(true), script.clone(), dir.path(), 7 * HOUR));
    assert_eq!(state::read(&path).unwrap().waiting_since_ms, None);

    // A schedule that is turned off waits for nothing.
    fs::remove_file(&path).unwrap();
    drop(scheduler(settings(true), script.clone(), dir.path(), 8 * HOUR));
    drop(scheduler(settings(false), script, dir.path(), 9 * HOUR));
    assert_eq!(state::read(&path).unwrap().waiting_since_ms, None);
}

#[test]
fn backup_schedule_health_is_unknown_until_a_restart_takes_the_schedule_up_again() {
    use check::{BackupHealth, judge};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(state::STATE_FILE);
    let script = Arc::new(Script::default());
    // A Hub that never had a schedule gets no record.
    drop(scheduler(settings(false), script.clone(), dir.path(), 0));
    assert!(!path.exists());

    let first = scheduler(settings(true), script.clone(), dir.path(), 0);
    assert!(matches!(first.tick(HOUR), Tick::Ran(Ok(()))));
    drop(first);
    let health = || judge(state::read(&path).ok().as_ref(), settings(true).interval_ms, 2 * HOUR);
    assert_eq!(health(), BackupHealth::Ok);
    // The service runs without a schedule. Turning it on in the file alone does
    // not make the good backup from before count, and neither does a manual run.
    let off = scheduler(settings(false), script.clone(), dir.path(), 2 * HOUR);
    assert_eq!(health(), BackupHealth::Unknown);
    assert!(off.run_now(None, None).is_ok());
    assert_eq!(health(), BackupHealth::Unknown);
    drop(off);
    drop(scheduler(settings(true), script, dir.path(), 2 * HOUR));
    assert!(!state::read(&path).unwrap().schedule_off);
}
