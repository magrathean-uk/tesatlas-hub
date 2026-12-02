// SPDX-License-Identifier: AGPL-3.0-only

//! One start, wake and periodic timer for the read-only history service.

use std::{future::Future, time::Duration};

use tokio::{sync::mpsc, task::JoinHandle};
use tokio_util::sync::CancellationToken;

use super::{
    broken_drive_repair::MaintenanceExclusion,
    shutdown::{ShutdownBudget, ShutdownTimedOut},
};

pub const FRESHNESS_INTERVAL: Duration = Duration::from_secs(30 * 60);
const OFFLINE_RETRY: Duration = Duration::from_secs(60);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HistoryRefreshOutcome {
    Current,
    SourceUnavailable,
    NeedsAttention,
}

pub struct HistoryRefresh {
    wake: mpsc::Sender<()>,
    stop: CancellationToken,
    task: JoinHandle<()>,
}

impl HistoryRefresh {
    pub fn start<Run, Attempt>(maintenance: MaintenanceExclusion, run: Run) -> Self
    where
        Run: FnMut(CancellationToken) -> Attempt + Send + 'static,
        Attempt: Future<Output = HistoryRefreshOutcome> + Send + 'static,
    {
        let (wake, requests) = mpsc::channel(1);
        let stop = CancellationToken::new();
        let task = tokio::spawn(refresh_loop(maintenance, requests, stop.clone(), run));
        Self { wake, stop, task }
    }

    /// A wake signal can be duplicated by the OS while the Mac resumes.
    pub fn wake_handle(&self) -> mpsc::Sender<()> {
        self.wake.clone()
    }

    pub fn request_stop(&self) {
        self.stop.cancel();
    }

    pub async fn stop_within(&mut self, budget: &ShutdownBudget) -> Result<(), ShutdownTimedOut> {
        self.request_stop();
        match tokio::time::timeout(budget.remaining_for_work(), &mut self.task).await {
            Ok(Ok(())) => Ok(()),
            Ok(Err(error)) if error.is_cancelled() => Ok(()),
            Ok(Err(error)) => {
                tracing::error!(%error, "history refresh task stopped unexpectedly");
                Ok(())
            }
            Err(_) => Err(budget.timed_out("history refresh")),
        }
    }
}

impl Drop for HistoryRefresh {
    fn drop(&mut self) {
        self.request_stop();
        self.task.abort();
    }
}

async fn refresh_loop<Run, Attempt>(
    maintenance: MaintenanceExclusion,
    mut wake: mpsc::Receiver<()>,
    stop: CancellationToken,
    mut run: Run,
) where
    Run: FnMut(CancellationToken) -> Attempt,
    Attempt: Future<Output = HistoryRefreshOutcome>,
{
    let mut is_retry = false;
    let mut mac_wake = MacWake::new();
    loop {
        let turn = tokio::select! {
            biased;
            () = stop.cancelled() => return,
            turn = maintenance.take_async() => turn,
        };
        let outcome = run(stop.child_token()).await;
        drop(turn);
        // The attempt just ran on the available source and accounts for any
        // wake events received while waiting for maintenance or while busy.
        let _ = wake.try_recv();
        mac_wake.mark();
        is_retry = outcome == HistoryRefreshOutcome::SourceUnavailable && !is_retry;
        let delay = if is_retry { OFFLINE_RETRY } else { FRESHNESS_INTERVAL };
        let timer = tokio::time::sleep(delay);
        tokio::pin!(timer);
        loop {
            tokio::select! {
                biased;
                () = stop.cancelled() => return,
                () = &mut timer => break,
                () = mac_wake.wait() => {
                    if outcome == HistoryRefreshOutcome::Current {
                        break;
                    }
                }
                signal = wake.recv() => match signal {
                    None => return,
                    Some(()) if outcome == HistoryRefreshOutcome::Current => break,
                    Some(()) => {}
                },
            }
        }
    }
}

/// A low-frequency local clock sample detects sleep even when the GUI is
/// closed. Both clocks ignore wall-clock adjustments, and only one includes
/// sleep. The sample makes no network request and never holds off sleep.
struct MacWake {
    #[cfg(target_os = "macos")]
    asleep_ns: u64,
}

impl MacWake {
    fn new() -> Self {
        Self {
            #[cfg(target_os = "macos")]
            asleep_ns: Self::sample(),
        }
    }

    fn mark(&mut self) {
        #[cfg(target_os = "macos")]
        {
            self.asleep_ns = Self::sample();
        }
    }

    async fn wait(&mut self) {
        #[cfg(target_os = "macos")]
        loop {
            tokio::time::sleep(Duration::from_secs(15)).await;
            let before = self.asleep_ns;
            self.mark();
            if self.asleep_ns.saturating_sub(before) >= 500_000_000 {
                return;
            }
        }
        #[cfg(not(target_os = "macos"))]
        std::future::pending::<()>().await;
    }

    #[cfg(target_os = "macos")]
    fn sample() -> u64 {
        unsafe extern "C" {
            fn clock_gettime_nsec_np(clock: std::ffi::c_int) -> u64;
        }
        // IDs from Darwin's _time.h. The call receives no pointers.
        const CLOCK_MONOTONIC_RAW: std::ffi::c_int = 4;
        const CLOCK_UPTIME_RAW: std::ffi::c_int = 8;
        unsafe {
            let awake = clock_gettime_nsec_np(CLOCK_UPTIME_RAW);
            let continuous = clock_gettime_nsec_np(CLOCK_MONOTONIC_RAW);
            continuous.saturating_sub(awake)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn start_and_wakes_share_one_maintenance_turn_and_retry_once() {
        let lane = MaintenanceExclusion::default();
        let backup = lane.take();
        let (seen, mut attempts) = mpsc::unbounded_channel();
        let runner = HistoryRefresh::start(lane, move |_| {
            seen.send(()).unwrap();
            std::future::ready(HistoryRefreshOutcome::SourceUnavailable)
        });
        let wake = runner.wake_handle();
        wake.try_send(()).unwrap();
        assert!(wake.try_send(()).is_err());
        tokio::task::yield_now().await;
        assert!(attempts.try_recv().is_err());
        drop(backup);
        assert_eq!(attempts.recv().await, Some(()));
        tokio::task::yield_now().await;
        tokio::time::advance(OFFLINE_RETRY).await;
        assert_eq!(attempts.recv().await, Some(()));
        tokio::task::yield_now().await;
        wake.try_send(()).unwrap();
        tokio::time::advance(OFFLINE_RETRY).await;
        assert!(attempts.try_recv().is_err());
        runner.request_stop();
    }
}
