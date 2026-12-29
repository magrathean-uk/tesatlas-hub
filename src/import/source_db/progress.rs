// SPDX-License-Identifier: AGPL-3.0-only

//! Machine-readable source database migration progress.

use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use serde::Serialize;

/// How often long finalising work says it is still running (G3: a large
/// history spent more than an hour in finalising without a log line).
pub(crate) const FINALISING_PROGRESS_INTERVAL: Duration = Duration::from_secs(60);
const HEARTBEAT_TICK: Duration = Duration::from_secs(5);

/// Rate-limited "done of total" log line for one long finalising loop.
pub(crate) struct ProgressTicker {
    phase: &'static str,
    total: u64,
    started: Instant,
    last_logged: Instant,
    interval: Duration,
}

impl ProgressTicker {
    pub(crate) fn new(phase: &'static str, total: u64) -> Self {
        Self::with_interval(phase, total, FINALISING_PROGRESS_INTERVAL)
    }

    fn with_interval(phase: &'static str, total: u64, interval: Duration) -> Self {
        let now = Instant::now();
        Self { phase, total, started: now, last_logged: now, interval }
    }

    /// Logs at most once per interval; true when this call logged.
    pub(crate) fn advance(&mut self, done: u64) -> bool {
        if self.last_logged.elapsed() < self.interval {
            return false;
        }
        self.last_logged = Instant::now();
        tracing::info!(
            phase = self.phase,
            done,
            total = self.total,
            elapsed_s = self.started.elapsed().as_secs(),
            "import finalising progress"
        );
        true
    }
}

struct ActivePhase {
    id: u64,
    phase: &'static str,
    started: Instant,
    last_logged: Instant,
}

struct Heartbeats {
    next_id: u64,
    watcher: bool,
    phases: Vec<ActivePhase>,
}

static HEARTBEATS: Mutex<Heartbeats> =
    Mutex::new(Heartbeats { next_id: 0, watcher: false, phases: Vec::new() });

/// The active phases due for a "still running" line at `now`.
fn due_heartbeats(
    phases: &mut [ActivePhase],
    now: Instant,
    interval: Duration,
) -> Vec<(&'static str, Duration)> {
    phases
        .iter_mut()
        .filter(|phase| now.saturating_duration_since(phase.last_logged) >= interval)
        .map(|phase| {
            phase.last_logged = now;
            (phase.phase, now.saturating_duration_since(phase.started))
        })
        .collect()
}

/// While it lives, one watcher thread logs that this finalising phase is
/// still running once per [`FINALISING_PROGRESS_INTERVAL`]. Short phases
/// log nothing. The watcher exits when no phase is active.
pub(crate) struct PhaseHeartbeat {
    id: u64,
}

impl PhaseHeartbeat {
    pub(crate) fn start(phase: &'static str) -> Self {
        let mut state = HEARTBEATS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let id = state.next_id;
        state.next_id = state.next_id.wrapping_add(1);
        let now = Instant::now();
        state.phases.push(ActivePhase { id, phase, started: now, last_logged: now });
        if !state.watcher {
            state.watcher = std::thread::Builder::new()
                .name("finalising-heartbeat".to_owned())
                .spawn(watch_heartbeats)
                .is_ok();
        }
        Self { id }
    }
}

impl Drop for PhaseHeartbeat {
    fn drop(&mut self) {
        let mut state = HEARTBEATS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        state.phases.retain(|phase| phase.id != self.id);
    }
}

fn watch_heartbeats() {
    loop {
        std::thread::sleep(HEARTBEAT_TICK);
        let due = {
            let mut state = HEARTBEATS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            if state.phases.is_empty() {
                state.watcher = false;
                return;
            }
            due_heartbeats(&mut state.phases, Instant::now(), FINALISING_PROGRESS_INTERVAL)
        };
        for (phase, elapsed) in due {
            log_heartbeat(phase, elapsed);
        }
    }
}

fn log_heartbeat(phase: &'static str, elapsed: Duration) {
    tracing::info!(phase, elapsed_s = elapsed.as_secs(), "import finalising phase still running");
}

/// Non-secret phase label attached to machine-readable migration progress.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceDbMigrationPhase {
    Counting,
    Metadata,
    RelatedPositions,
    Positions,
    Charges,
    Finalizing,
    Complete,
}

/// One line-safe migration progress record. The migration CLI serializes this
/// as NDJSON while retaining its existing final result object unchanged.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceDbMigrationProgressEvent {
    event: &'static str,
    pub completed_rows: u64,
    pub total_rows: u64,
    pub phase: SourceDbMigrationPhase,
}

impl SourceDbMigrationProgressEvent {
    pub fn new(phase: SourceDbMigrationPhase, completed_rows: u64, total_rows: u64) -> Self {
        Self {
            event: "migration_progress",
            completed_rows,
            total_rows,
            phase,
        }
    }
}

#[derive(Debug, Default)]
struct SourceDbMigrationProgressState {
    completed_rows: u64,
    source_total_rows: Option<u64>,
    progress_total_rows: Option<u64>,
    pending: std::collections::VecDeque<SourceDbMigrationProgressEvent>,
    delivering: bool,
}

const FINALIZATION_PROGRESS_DIVISOR: u64 = 4;

fn progress_total_rows(source_total_rows: u64) -> u64 {
    let finalization_rows = (source_total_rows / FINALIZATION_PROGRESS_DIVISOR).max(1);
    source_total_rows.saturating_add(finalization_rows)
}

struct SourceDbMigrationProgressReporterInner {
    state: Mutex<SourceDbMigrationProgressState>,
    callback: Box<dyn Fn(SourceDbMigrationProgressEvent) + Send + Sync>,
}

impl SourceDbMigrationProgressReporterInner {
    /// Enqueue under the same lock that orders row counts. One caller
    /// drains the queue without holding the lock across user code. A
    /// concurrent or reentrant report joins the queue in that order.
    fn update(
        &self,
        apply: impl FnOnce(
            &mut SourceDbMigrationProgressState,
        ) -> Option<SourceDbMigrationProgressEvent>,
    ) {
        let lock = || {
            self.state
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
        };
        let mut state = lock();
        let Some(event) = apply(&mut state) else {
            return;
        };
        state.pending.push_back(event);
        if state.delivering {
            return;
        }
        state.delivering = true;
        while let Some(next) = state.pending.pop_front() {
            drop(state);
            let result =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| (self.callback)(next)));
            state = lock();
            if let Err(payload) = result {
                // Preserve queued reports for the next caller and propagate
                // the observer's failure without poisoning the state lock.
                state.delivering = false;
                drop(state);
                std::panic::resume_unwind(payload);
            }
        }
        state.delivering = false;
    }
}

/// Cloneable optional progress sink shared by the capture and finalization
/// layers. It clamps retry regressions so every emitted row count is monotonic.
#[derive(Clone, Default)]
pub struct SourceDbMigrationProgressReporter {
    inner: Option<Arc<SourceDbMigrationProgressReporterInner>>,
}

impl SourceDbMigrationProgressReporter {
    pub fn new<F>(callback: F) -> Self
    where
        F: Fn(SourceDbMigrationProgressEvent) + Send + Sync + 'static,
    {
        Self {
            inner: Some(Arc::new(SourceDbMigrationProgressReporterInner {
                state: Mutex::new(SourceDbMigrationProgressState::default()),
                callback: Box::new(callback),
            })),
        }
    }

    pub fn report(&self, phase: SourceDbMigrationPhase, completed_rows: u64, total_rows: u64) {
        if total_rows == 0 {
            return;
        }
        let Some(inner) = &self.inner else {
            return;
        };
        inner.update(|state| {
            if state
                .source_total_rows
                .is_some_and(|established| established != total_rows)
            {
                tracing::warn!(
                    established_total_rows = state.source_total_rows,
                    rejected_total_rows = total_rows,
                    "ignored inconsistent source database migration progress total"
                );
                return None;
            }
            state.source_total_rows = Some(total_rows);
            let progress_total_rows = progress_total_rows(total_rows);
            state.progress_total_rows = Some(progress_total_rows);
            let maximum_incomplete_rows = progress_total_rows.saturating_sub(1);
            state.completed_rows = state
                .completed_rows
                .max(completed_rows.min(maximum_incomplete_rows));
            Some(SourceDbMigrationProgressEvent::new(
                phase,
                state.completed_rows,
                progress_total_rows,
            ))
        });
    }

    pub fn transition(&self, phase: SourceDbMigrationPhase) {
        let Some(inner) = &self.inner else {
            return;
        };
        inner.update(|state| {
            let total_rows = state.progress_total_rows?;
            Some(SourceDbMigrationProgressEvent::new(
                phase,
                state.completed_rows,
                total_rows,
            ))
        });
    }

    pub fn advance_finalizing(&self, numerator: u64, denominator: u64) {
        if denominator == 0 {
            return;
        }
        let Some(inner) = &self.inner else {
            return;
        };
        inner.update(|state| {
            let source_total_rows = state.source_total_rows?;
            let progress_total_rows = state.progress_total_rows?;
            let finalization_rows = progress_total_rows.saturating_sub(source_total_rows);
            let bounded_numerator = numerator.min(denominator);
            let advanced = ((u128::from(finalization_rows) * u128::from(bounded_numerator))
                / u128::from(denominator)) as u64;
            let target = source_total_rows
                .saturating_add(advanced)
                .min(progress_total_rows.saturating_sub(1));
            state.completed_rows = state.completed_rows.max(target);
            Some(SourceDbMigrationProgressEvent::new(
                SourceDbMigrationPhase::Finalizing,
                state.completed_rows,
                progress_total_rows,
            ))
        });
    }

    pub fn complete(&self, phase: SourceDbMigrationPhase) {
        let Some(inner) = &self.inner else {
            return;
        };
        inner.update(|state| {
            let total_rows = state.progress_total_rows?;
            state.completed_rows = total_rows;
            Some(SourceDbMigrationProgressEvent::new(
                phase, total_rows, total_rows,
            ))
        });
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;

    #[test]
    fn long_finalising_phases_log_once_per_interval_with_progress() {
        let started = Instant::now();
        let interval = Duration::from_secs(60);
        let mut phases = vec![ActivePhase {
            id: 1,
            phase: "digest",
            started,
            last_logged: started,
        }];
        assert!(due_heartbeats(&mut phases, started + Duration::from_secs(59), interval).is_empty());
        let due = due_heartbeats(&mut phases, started + interval, interval);
        assert_eq!(due, [("digest", interval)]);
        assert!(due_heartbeats(&mut phases, started + Duration::from_secs(119), interval).is_empty());
        assert_eq!(due_heartbeats(&mut phases, started + 2 * interval, interval).len(), 1);

        let mut ticker = ProgressTicker::with_interval("digest", 10, Duration::ZERO);
        assert!(ticker.advance(3));
        let mut quiet = ProgressTicker::new("digest", 10);
        assert!(!quiet.advance(3), "a short loop logs nothing");

        let heartbeat = PhaseHeartbeat::start("fixture");
        let id = heartbeat.id;
        assert!(HEARTBEATS.lock().unwrap().phases.iter().any(|phase| phase.id == id));
        drop(heartbeat);
        assert!(!HEARTBEATS.lock().unwrap().phases.iter().any(|phase| phase.id == id));
    }

    #[test]
    fn heartbeat_log_contains_only_phase_and_elapsed_time() {
        let log = crate::test_log_capture::during(|| {
            let heartbeat = PhaseHeartbeat::start("fixture");
            log_heartbeat("fixture", Duration::from_secs(60));
            drop(heartbeat);
        });
        assert!(log.contains("fixture") && log.contains("elapsed_s=60"), "{log}");
        assert!(!log.contains("vehicle_id") && !log.contains("00000000-0000-0000-0000-000123456789"), "{log}");
    }

    #[test]
    fn event_has_stable_ndjson_shape() {
        let event =
            SourceDbMigrationProgressEvent::new(SourceDbMigrationPhase::Positions, 123, 456);

        assert_eq!(
            serde_json::to_string(&event).expect("progress JSON"),
            r#"{"event":"migration_progress","completedRows":123,"totalRows":456,"phase":"positions"}"#
        );
    }

    #[test]
    fn overlapping_reports_deliver_every_phase_in_order() {
        use SourceDbMigrationPhase::{Complete, Finalizing, Positions};
        use std::sync::mpsc::channel;

        let (entered, first) = channel();
        let (resume, blocked) = channel();
        let blocked = Mutex::new(blocked);
        let observed = Arc::new(Mutex::new(Vec::new()));
        let captured = Arc::clone(&observed);
        let reporter = SourceDbMigrationProgressReporter::new(move |event| {
            if event.completed_rows == 1 {
                entered.send(()).unwrap();
                blocked
                    .lock()
                    .unwrap()
                    .recv_timeout(Duration::from_secs(5))
                    .unwrap();
            }
            captured
                .lock()
                .unwrap()
                .push((event.phase, event.completed_rows));
        });
        std::thread::scope(|scope| {
            scope.spawn(|| reporter.report(Positions, 1, 80));
            first.recv_timeout(Duration::from_secs(5)).unwrap();
            reporter.report(Positions, 70, 80);
            reporter.transition(Finalizing);
            reporter.advance_finalizing(1, 2);
            reporter.complete(Complete);
            resume.send(()).unwrap();
        });
        assert_eq!(
            *observed.lock().unwrap(),
            [
                (Positions, 1),
                (Positions, 70),
                (Finalizing, 70),
                (Finalizing, 90),
                (Complete, 100)
            ],
        );
    }

    #[test]
    fn progress_callback_can_report_again_and_recover_from_a_panic() {
        use SourceDbMigrationPhase::Charges;
        use std::panic::{AssertUnwindSafe, catch_unwind};
        use std::sync::OnceLock;

        let handle = Arc::new(OnceLock::<SourceDbMigrationProgressReporter>::new());
        let weak = Arc::downgrade(&handle);
        let observed = Arc::new(Mutex::new(Vec::new()));
        let captured = Arc::clone(&observed);
        let reporter = handle.get_or_init(|| {
            SourceDbMigrationProgressReporter::new(move |event| {
                if event.completed_rows == 1 {
                    weak.upgrade()
                        .unwrap()
                        .get()
                        .unwrap()
                        .report(Charges, 2, 80);
                }
                if event.completed_rows == 3 {
                    panic!("synthetic observer failure");
                }
                captured.lock().unwrap().push(event.completed_rows);
            })
        });
        reporter.report(Charges, 1, 80);
        assert!(catch_unwind(AssertUnwindSafe(|| reporter.report(Charges, 3, 80))).is_err());
        reporter.report(Charges, 4, 80);
        assert_eq!(*observed.lock().unwrap(), [1, 2, 4]);
    }

    #[test]
    fn reporter_keeps_completed_rows_monotonic_and_finishes_at_total() {
        let observed = Arc::new(Mutex::new(Vec::new()));
        let captured = Arc::clone(&observed);
        let reporter = SourceDbMigrationProgressReporter::new(move |event| {
            captured.lock().expect("progress capture").push(event);
        });

        reporter.report(SourceDbMigrationPhase::Positions, 456, 456);
        reporter.report(SourceDbMigrationPhase::RelatedPositions, 10, 456);
        reporter.transition(SourceDbMigrationPhase::Finalizing);
        reporter.advance_finalizing(1, 2);
        reporter.complete(SourceDbMigrationPhase::Complete);

        let observed = observed.lock().expect("progress capture");
        assert_eq!(observed.len(), 5);
        assert_eq!(observed[0].completed_rows, 456);
        assert_eq!(observed[1].completed_rows, 456);
        assert_eq!(observed[2].phase, SourceDbMigrationPhase::Finalizing);
        assert_eq!(observed[2].completed_rows * 5, observed[2].total_rows * 4);
        assert_eq!(observed[3].phase, SourceDbMigrationPhase::Finalizing);
        assert!(observed[3].completed_rows > observed[2].completed_rows);
        assert!(observed[3].completed_rows < observed[3].total_rows);
        assert_eq!(observed[4].phase, SourceDbMigrationPhase::Complete);
        assert_eq!(observed[4].completed_rows, observed[4].total_rows);
        assert!(
            observed
                .iter()
                .all(|event| event.total_rows == observed[0].total_rows)
        );
    }
}
