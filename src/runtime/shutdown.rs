// SPDX-License-Identifier: AGPL-3.0-only

//! One shutdown budget for a serving Hub (issue #38).
//!
//! A stopping service has one monotonic deadline. It starts on the first
//! accepted stop (a signal, an invalidated admission, or a worker that ended
//! on its own) and later stop requests share it. Every stage (listener and
//! collector workers, the backup schedule, the window supervisor and its
//! handback publications, background diagnostics, the final checkpoint and
//! the Tokio teardown) waits only for what is left of it, instead of each
//! stage having its own fixed wait.
//!
//! The work stages get the total less a teardown reserve; the reserve is kept
//! for the final runtime teardown. A stage that runs out keeps ownership of
//! what it waited for and reports a timeout; it never claims the work
//! finished. One thing may outlast the budget: a token exchange with Tesla that
//! was already sent ([`TokenExchanges`]), because its answer replaces the login's
//! refresh token and comes only once. A SQLite commit or a file sync cannot be interrupted from here:
//! what stays running when the process exits is left to SQLite's journal and
//! to the recovery that every such writer already has on the next start.

use std::{
    sync::{
        Arc, Condvar, Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};

/// The whole budget, from the first accepted stop to the end of the Tokio
/// teardown. Below the owner's 60-second limit.
pub const SHUTDOWN_TOTAL: Duration = Duration::from_secs(50);

/// The part of [`SHUTDOWN_TOTAL`] kept for the final process teardown.
pub const TEARDOWN_RESERVE: Duration = Duration::from_secs(10);

/// How long after the stop was accepted the process may still wait for a token
/// exchange ([`ShutdownBudget::wait_for_token_exchanges`]): the longest token
/// request, which can have been sent just before the stop, and the write of its
/// answer. Only a stop that meets a running exchange takes longer than
/// [`SHUTDOWN_TOTAL`].
pub const TOKEN_EXCHANGE_STOP_WAIT: Duration = Duration::from_secs(65);

/// The least time a service manager must leave between its stop signal and its
/// kill. `compose.yaml`, the systemd unit and the launchd job each set theirs to
/// at least this.
pub const SERVICE_STOP_ALLOWANCE: Duration = Duration::from_secs(90);

const _: () = assert!(
    crate::legacy_auth::AUTH_TOTAL_TIMEOUT.as_secs() < TOKEN_EXCHANGE_STOP_WAIT.as_secs()
        && crate::fleet_api::FLEET_TOKEN_REQUEST_MAX_TIMEOUT.as_secs()
            < TOKEN_EXCHANGE_STOP_WAIT.as_secs()
        && SHUTDOWN_TOTAL.as_secs() + TEARDOWN_RESERVE.as_secs() < SERVICE_STOP_ALLOWANCE.as_secs()
        && TOKEN_EXCHANGE_STOP_WAIT.as_secs() + TEARDOWN_RESERVE.as_secs()
            < SERVICE_STOP_ALLOWANCE.as_secs()
);

/// How often a bounded thread join looks again.
const JOIN_POLL: Duration = Duration::from_millis(10);

/// A monotonic clock: the time since an arbitrary fixed origin. Tests inject
/// a manual one.
pub trait MonotonicClock: Send + Sync {
    fn now(&self) -> Duration;
}

/// The system's monotonic clock.
#[derive(Debug)]
pub struct SystemMonotonic {
    origin: Instant,
}

impl Default for SystemMonotonic {
    fn default() -> Self {
        Self {
            origin: Instant::now(),
        }
    }
}

impl MonotonicClock for SystemMonotonic {
    fn now(&self) -> Duration {
        self.origin.elapsed()
    }
}

/// A stage that did not finish within the shutdown budget.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShutdownTimedOut {
    pub stage: &'static str,
    pub budget_ms: u128,
}

impl std::fmt::Display for ShutdownTimedOut {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "Hub {} did not stop within the {} millisecond shutdown budget",
            self.stage, self.budget_ms
        )
    }
}

impl std::error::Error for ShutdownTimedOut {}

impl From<ShutdownTimedOut> for std::io::Error {
    fn from(error: ShutdownTimedOut) -> Self {
        std::io::Error::new(std::io::ErrorKind::TimedOut, error)
    }
}

/// The deadline shared by every stage of one service stop.
pub struct ShutdownBudget {
    clock: Arc<dyn MonotonicClock>,
    total: Duration,
    reserve: Duration,
    started: OnceLock<Duration>,
    stopping: AtomicBool,
}

impl std::fmt::Debug for ShutdownBudget {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ShutdownBudget")
            .field("total", &self.total)
            .field("reserve", &self.reserve)
            .field("started", &self.started.get())
            .finish()
    }
}

impl ShutdownBudget {
    /// A budget of `total`, of which `reserve` is kept for the teardown.
    pub fn new(clock: Arc<dyn MonotonicClock>, total: Duration, reserve: Duration) -> Self {
        Self {
            clock,
            total,
            reserve: reserve.min(total),
            started: OnceLock::new(),
            stopping: AtomicBool::new(false),
        }
    }

    /// The default budget on the system clock.
    pub fn system() -> Self {
        Self::new(
            Arc::new(SystemMonotonic::default()),
            SHUTDOWN_TOTAL,
            TEARDOWN_RESERVE,
        )
    }

    /// The process's budget: the one the service stop and the final Tokio
    /// teardown share.
    pub fn process() -> Arc<Self> {
        static PROCESS: OnceLock<Arc<ShutdownBudget>> = OnceLock::new();
        Arc::clone(PROCESS.get_or_init(|| Arc::new(Self::system())))
    }

    /// Accepts a stop. The first call starts the deadline; later calls share
    /// it. Returns the monotonic time the budget started.
    pub fn begin(&self) -> Duration {
        let started = *self.started.get_or_init(|| self.clock.now());
        self.stopping.store(true, Ordering::SeqCst);
        started
    }

    /// True once a stop was accepted: new work must not start.
    pub fn is_stopping(&self) -> bool {
        self.stopping.load(Ordering::SeqCst)
    }

    /// The time since the stop was accepted (zero before it).
    pub fn elapsed(&self) -> Duration {
        self.started
            .get()
            .map_or(Duration::ZERO, |started| self.clock.now().saturating_sub(*started))
    }

    /// The budget of the work stages (the total less the teardown reserve).
    pub fn work_budget(&self) -> Duration {
        self.total.saturating_sub(self.reserve)
    }

    /// What the work stages have left. Asking accepts the stop.
    pub fn remaining_for_work(&self) -> Duration {
        self.begin();
        self.work_budget().saturating_sub(self.elapsed())
    }

    /// What is left of the whole budget, the teardown reserve included.
    /// Asking accepts the stop.
    pub fn remaining_total(&self) -> Duration {
        self.begin();
        self.total.saturating_sub(self.elapsed())
    }

    /// Waits for the token exchanges still running, until
    /// [`TOKEN_EXCHANGE_STOP_WAIT`] after the stop was accepted, and says whether
    /// none is left. Blocks: the tasks that run them need the runtime, so the
    /// process calls this before it tears the runtime down.
    pub fn wait_for_token_exchanges(&self, exchanges: &TokenExchanges) -> bool {
        self.begin();
        exchanges.wait(TOKEN_EXCHANGE_STOP_WAIT.saturating_sub(self.elapsed()))
    }

    /// True when the work stages have no time left.
    pub fn work_exhausted(&self) -> bool {
        self.is_stopping() && self.remaining_for_work().is_zero()
    }

    /// The timeout error for `stage`.
    pub fn timed_out(&self, stage: &'static str) -> ShutdownTimedOut {
        ShutdownTimedOut {
            stage,
            budget_ms: self.work_budget().as_millis(),
        }
    }
}

/// The token exchanges with Tesla that are running, each from before its request
/// is sent until its answer is stored. Ending the process earlier loses a rotated
/// refresh token, and the owner has to sign in again.
#[derive(Debug, Default)]
pub struct TokenExchanges {
    running: Mutex<usize>,
    ended: Condvar,
}

impl TokenExchanges {
    /// The exchanges of this process.
    pub fn process() -> Arc<Self> {
        static PROCESS: OnceLock<Arc<TokenExchanges>> = OnceLock::new();
        Arc::clone(PROCESS.get_or_init(Arc::default))
    }

    /// Counts one exchange as running until the returned guard is dropped.
    pub fn enter(self: &Arc<Self>) -> TokenExchangeGuard {
        *self.lock() += 1;
        TokenExchangeGuard(Arc::clone(self))
    }

    /// Waits until no exchange runs, at most `limit`; false when one still does.
    fn wait(&self, limit: Duration) -> bool {
        let (running, _) = self
            .ended
            .wait_timeout_while(self.lock(), limit, |running| *running > 0)
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *running == 0
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, usize> {
        self.running
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

/// One running token exchange; see [`TokenExchanges::enter`].
#[derive(Debug)]
#[must_use = "the exchange counts as running only while this is held"]
pub struct TokenExchangeGuard(Arc<TokenExchanges>);

impl Drop for TokenExchangeGuard {
    fn drop(&mut self) {
        let mut running = self.0.lock();
        *running = running.saturating_sub(1);
        drop(running);
        self.0.ended.notify_all();
    }
}

/// Joins `handle` within what is left of the budget's work stages. A thread
/// that is still running when the budget runs out is handed back, still
/// owned, with the timeout.
pub fn join_within<T>(
    handle: JoinHandle<T>,
    budget: &ShutdownBudget,
    stage: &'static str,
) -> Result<std::thread::Result<T>, (JoinHandle<T>, ShutdownTimedOut)> {
    // Even an already finished stage accepts the same stop as a slow one.
    budget.begin();
    loop {
        if handle.is_finished() {
            return Ok(handle.join());
        }
        let left = budget.remaining_for_work();
        if left.is_zero() {
            return Err((handle, budget.timed_out(stage)));
        }
        std::thread::sleep(left.min(JOIN_POLL));
    }
}

/// A background worker the service owns for its whole run (issue #51): it
/// starts after the listener is bound, is asked to stop when the service
/// stops and is joined within the shutdown budget, never left detached.
/// Once a stop was accepted it starts no new work.
pub struct TrackedWorker {
    name: &'static str,
    cancel: Arc<AtomicBool>,
    thread: std::sync::Mutex<Option<JoinHandle<()>>>,
}

impl TrackedWorker {
    pub fn new(name: &'static str) -> Self {
        Self {
            name,
            cancel: Arc::new(AtomicBool::new(false)),
            thread: std::sync::Mutex::new(None),
        }
    }

    /// Starts `job` on its own thread and returns at once. The job receives
    /// its cancellation check and must ask it between bounded steps. A
    /// worker that was asked to stop, or already runs, starts nothing.
    pub fn start<F>(&self, job: F) -> std::io::Result<bool>
    where
        F: FnOnce(&dyn Fn() -> bool) + Send + 'static,
    {
        let mut thread = self.lock();
        if self.cancel.load(Ordering::SeqCst) || thread.is_some() {
            return Ok(false);
        }
        let cancel = Arc::clone(&self.cancel);
        *thread = Some(
            std::thread::Builder::new()
                .name(format!("hub-{}", self.name))
                .spawn(move || job(&|| cancel.load(Ordering::SeqCst)))?,
        );
        Ok(true)
    }

    /// Asks the job to stop at its next check; does not wait.
    pub fn request_stop(&self) {
        self.cancel.store(true, Ordering::SeqCst);
    }

    /// Asks the job to stop and joins it within what is left of the budget.
    /// A job still running when the budget ends stays owned here.
    pub fn stop_within(&self, budget: &ShutdownBudget) -> Result<(), ShutdownTimedOut> {
        self.request_stop();
        let Some(handle) = self.lock().take() else {
            return Ok(());
        };
        match join_within(handle, budget, self.name) {
            Ok(_) => Ok(()),
            Err((handle, timeout)) => {
                *self.lock() = Some(handle);
                Err(timeout)
            }
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Option<JoinHandle<()>>> {
        self.thread
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

impl Drop for TrackedWorker {
    fn drop(&mut self) {
        self.request_stop();
        if let Some(handle) = self.lock().take() {
            let budget = ShutdownBudget::process();
            if budget.is_stopping() {
                let _ = join_within(handle, &budget, self.name);
            } else {
                let _ = handle.join();
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod test_support {
    use std::{
        sync::atomic::{AtomicU64, Ordering},
        time::Duration,
    };

    use super::MonotonicClock;

    /// A clock that moves only when a test advances it.
    #[derive(Debug, Default)]
    pub struct ManualClock {
        nanos: AtomicU64,
    }

    impl ManualClock {
        pub fn advance(&self, by: Duration) {
            self.nanos.fetch_add(
                u64::try_from(by.as_nanos()).unwrap_or(u64::MAX),
                Ordering::SeqCst,
            );
        }
    }

    impl MonotonicClock for ManualClock {
        fn now(&self) -> Duration {
            Duration::from_nanos(self.nanos.load(Ordering::SeqCst))
        }
    }

    /// A stop that is past every wait: it sees what is still running at once.
    pub fn stop_past_every_wait() -> super::ShutdownBudget {
        let clock = std::sync::Arc::new(ManualClock::default());
        let budget = super::ShutdownBudget::new(
            std::sync::Arc::clone(&clock) as std::sync::Arc<dyn MonotonicClock>,
            super::SHUTDOWN_TOTAL,
            super::TEARDOWN_RESERVE,
        );
        budget.begin();
        clock.advance(super::TOKEN_EXCHANGE_STOP_WAIT);
        budget
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::{test_support::ManualClock, *};

    fn budget(clock: &Arc<ManualClock>) -> ShutdownBudget {
        ShutdownBudget::new(
            Arc::clone(clock) as Arc<dyn MonotonicClock>,
            SHUTDOWN_TOTAL,
            TEARDOWN_RESERVE,
        )
    }

    #[test]
    fn design_later_38_one_budget_runs_across_every_stage() {
        let clock = Arc::new(ManualClock::default());
        let budget = budget(&clock);
        // Nothing is spent before the stop is accepted.
        clock.advance(Duration::from_secs(600));
        assert!(!budget.is_stopping());
        assert_eq!(budget.elapsed(), Duration::ZERO);
        budget.begin();
        assert!(budget.is_stopping());
        assert_eq!(budget.remaining_for_work(), Duration::from_secs(40));
        assert_eq!(budget.remaining_total(), Duration::from_secs(50));
        // Each stage takes from the same deadline, not from a fresh one.
        for (stage_cost, work_left) in [(12, 28), (20, 8), (8, 0), (5, 0)] {
            clock.advance(Duration::from_secs(stage_cost));
            assert_eq!(budget.remaining_for_work(), Duration::from_secs(work_left));
        }
        assert!(budget.work_exhausted());
        // The teardown keeps its reserve until the whole budget is spent.
        assert_eq!(budget.remaining_total(), Duration::from_secs(5));
        clock.advance(Duration::from_secs(30));
        assert_eq!(budget.remaining_total(), Duration::ZERO);
        assert_eq!(
            budget.timed_out("collector").to_string(),
            "Hub collector did not stop within the 40000 millisecond shutdown budget"
        );
    }

    #[test]
    fn design_later_38_a_stop_during_startup_and_later_stops_share_the_first_deadline() {
        let clock = Arc::new(ManualClock::default());
        let budget = Arc::new(budget(&clock));
        // A stop accepted while the service still starts (its recovery wait).
        let first = budget.begin();
        clock.advance(Duration::from_secs(15));
        let others: Vec<_> = (0..4)
            .map(|_| {
                let budget = Arc::clone(&budget);
                std::thread::spawn(move || budget.begin())
            })
            .collect();
        for other in others {
            assert_eq!(other.join().unwrap(), first, "a later stop shares the deadline");
        }
        assert_eq!(budget.remaining_for_work(), Duration::from_secs(25));
    }

    #[test]
    fn a_stop_waits_for_a_token_exchange_past_the_budget_but_not_for_ever() {
        let clock = Arc::new(ManualClock::default());
        let budget = budget(&clock);
        let exchanges = Arc::new(TokenExchanges::default());
        assert!(budget.wait_for_token_exchanges(&exchanges), "nothing runs");
        // The whole budget is spent and the answer is still on its way.
        clock.advance(SHUTDOWN_TOTAL + Duration::from_secs(5));
        assert_eq!(budget.remaining_total(), Duration::ZERO);
        let exchange = exchanges.enter();
        let answered = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(50));
            drop(exchange);
        });
        assert!(budget.wait_for_token_exchanges(&exchanges), "the answer was stored");
        answered.join().unwrap();
        // Past the last moment an exchange can take, the process stops waiting.
        let _stuck = exchanges.enter();
        clock.advance(TOKEN_EXCHANGE_STOP_WAIT);
        assert!(!budget.wait_for_token_exchanges(&exchanges));
    }

    /// A service manager that kills the Hub sooner loses the refresh token the
    /// wait above is for.
    #[test]
    fn every_service_definition_leaves_the_stop_its_allowance() {
        let seconds = |text: &str| -> u64 { text.trim().trim_end_matches('s').parse().expect("seconds") };
        let compose = include_str!("../../compose.yaml");
        let periods: Vec<u64> = compose
            .lines()
            .filter_map(|line| line.trim().strip_prefix("stop_grace_period:"))
            .map(seconds)
            .collect();
        assert_eq!(periods.len(), 2, "both Hub roles set one");
        let unit = include_str!("../../packaging/linux/tesatlas-hub.service");
        let unit = unit
            .lines()
            .find_map(|line| line.strip_prefix("TimeoutStopSec="))
            .map(seconds)
            .expect("the unit sets its own limit");
        for allowed in periods.into_iter().chain([unit]) {
            assert!(allowed >= SERVICE_STOP_ALLOWANCE.as_secs(), "{allowed}");
        }
    }

    #[test]
    fn design_later_38_a_slow_thread_is_handed_back_still_owned_when_the_budget_ends() {
        let clock = Arc::new(ManualClock::default());
        let budget = budget(&clock);
        budget.begin();
        let (release, released) = mpsc::channel::<()>();
        let worker = std::thread::spawn(move || {
            released.recv().unwrap();
            7
        });
        clock.advance(Duration::from_secs(41));
        let (worker, timeout) =
            join_within(worker, &budget, "backup schedule").expect_err("budget spent");
        assert_eq!(timeout.stage, "backup schedule");
        let error = std::io::Error::from(timeout);
        assert_eq!(error.kind(), std::io::ErrorKind::TimedOut);
        // The caller still owns the thread and its outcome.
        assert!(!worker.is_finished());
        release.send(()).unwrap();
        assert_eq!(worker.join().unwrap(), 7);
    }

    #[test]
    fn design_later_38_a_thread_that_ends_within_the_budget_is_joined() {
        let clock = Arc::new(ManualClock::default());
        let budget = budget(&clock);
        let worker = std::thread::spawn(|| "done");
        // Exercise the fast path even when the test thread wins the race.
        let deadline = Instant::now() + Duration::from_secs(10);
        while !worker.is_finished() {
            assert!(Instant::now() < deadline, "test worker did not finish");
            std::thread::yield_now();
        }
        let joined = join_within(worker, &budget, "supervisor").expect("joined");
        assert_eq!(joined.unwrap(), "done");
        assert!(budget.is_stopping(), "waiting for a stage accepts the stop");
        clock.advance(Duration::from_secs(1));
        assert_eq!(
            budget.remaining_total(),
            SHUTDOWN_TOTAL - Duration::from_secs(1)
        );
    }

    #[test]
    fn design_later_51_starting_the_background_scan_never_waits_for_it() {
        let worker = TrackedWorker::new("pack reconciliation");
        let (entered, entered_rx) = mpsc::channel();
        let (release, released) = mpsc::channel::<()>();
        let began = Instant::now();
        assert!(worker
            .start(move |cancelled| {
                entered.send(()).unwrap();
                // A long scan: one bounded step at a time until released or
                // cancelled.
                while !cancelled() && released.recv_timeout(Duration::from_millis(5)).is_err() {}
            })
            .expect("started"));
        // `start` returned while the job still runs: the listener hook that
        // calls it never awaits the scan.
        entered_rx.recv_timeout(Duration::from_secs(5)).expect("the job runs");
        assert!(began.elapsed() < Duration::from_secs(5));
        assert!(worker.lock().as_ref().is_some_and(|handle| !handle.is_finished()));
        assert!(!worker.start(|_| {}).expect("second start"), "one scan per run");
        // The service stop cancels it between steps and joins it in budget.
        let clock = Arc::new(ManualClock::default());
        worker.stop_within(&budget(&clock)).expect("joined within the budget");
        assert!(worker.lock().is_none());
        assert!(!worker.start(|_| {}).expect("start after stop"), "no new work once stopping");
        drop(release);
    }

    #[test]
    fn design_later_51_a_scan_that_ignores_cancellation_stays_owned_past_the_budget() {
        let worker = TrackedWorker::new("pack reconciliation");
        let (release, released) = mpsc::channel::<()>();
        worker
            .start(move |_| {
                let _ = released.recv();
            })
            .expect("started");
        let clock = Arc::new(ManualClock::default());
        let budget = budget(&clock);
        budget.begin();
        clock.advance(Duration::from_secs(40));
        let timeout = worker.stop_within(&budget).expect_err("budget spent");
        assert_eq!(timeout.stage, "pack reconciliation");
        assert!(worker.lock().is_some(), "still owned");
        release.send(()).unwrap();
        drop(worker);
    }
}
