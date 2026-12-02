// SPDX-License-Identifier: AGPL-3.0-only

//! One start, wake and periodic timer for the read-only history service.

use std::{future::Future, path::PathBuf, time::Duration};

use serde::{Deserialize, Serialize};
use tokio::{sync::mpsc, task::JoinHandle};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use super::{
    broken_drive_repair::MaintenanceExclusion,
    shutdown::{ShutdownBudget, ShutdownTimedOut},
};
use crate::source_db_connection::ReadOnlySource;

pub const FRESHNESS_INTERVAL: Duration = Duration::from_secs(30 * 60);
const OFFLINE_RETRY: Duration = Duration::from_secs(60);

/// The owner-selected connection for a successfully imported source. The
/// password stays in the owner's separate protected file.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HistoryRefreshSource {
    pub source_url: String,
    pub source_key: String,
    pub vehicle_id: Uuid,
    pub car_id: i64,
    pub password_file: PathBuf,
}

impl HistoryRefreshSource {
    pub fn source(&self) -> Result<ReadOnlySource, &'static str> {
        let invalid = "the saved history source is invalid";
        super::config::validate_import_source_key(&self.source_key).map_err(|_| invalid)?;
        let source = ReadOnlySource::parse(&self.source_url).map_err(|_| invalid)?;
        if self.vehicle_id.is_nil()
            || !(1..=i64::from(i16::MAX)).contains(&self.car_id)
            || !self.password_file.is_absolute()
            || source.user().is_none()
        {
            return Err(invalid);
        }
        Ok(source.require_history_role())
    }
}

#[cfg(all(test, unix))]
mod persisted_source_tests {
    use super::HistoryRefreshSource;
    use std::path::PathBuf;
    use uuid::Uuid;

    #[test]
    fn persisted_refresh_source_keeps_explicit_verified_tls() {
        let saved = HistoryRefreshSource {
            source_url: "postgresql://reader@192.168.1.20:5432/sourcedb?sslmode=verify-full"
                .to_owned(),
            source_key: "home-recorder".to_owned(),
            vehicle_id: Uuid::from_u128(1),
            car_id: 101,
            password_file: PathBuf::from("/tmp/source-password"),
        };
        let stored = serde_json::to_string(&saved).expect("persisted refresh source");
        let restored: HistoryRefreshSource =
            serde_json::from_str(&stored).expect("restored refresh source");
        let source = restored.source().expect("valid refresh source");

        assert!(source.requires_verified_tls());
        assert_eq!(
            source.to_string(),
            "postgresql://[redacted]@192.168.1.20:5432/sourcedb?sslmode=verify-full"
        );
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HistoryRefreshOutcome {
    Current,
    SourceUnavailable,
    NeedsAttention,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HistoryRefreshState {
    pub outcome: HistoryRefreshOutcome,
    pub last_success_ms: Option<i64>,
}

/// Local status exposes times and availability for one selected history.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryFreshness {
    pub outcome: Option<HistoryRefreshOutcome>,
    pub stale: bool,
    pub importing: bool,
    pub last_source_observation_ms: Option<i64>,
    pub last_success_ms: Option<i64>,
    pub latest_drive_end_ms: Option<i64>,
    pub latest_charge_end_ms: Option<i64>,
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

    pub fn stop_handle(&self) -> CancellationToken {
        self.stop.clone()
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
        let timer = async {
            if is_retry {
                tokio::time::sleep(OFFLINE_RETRY).await;
            } else if outcome == HistoryRefreshOutcome::Current {
                tokio::time::sleep(FRESHNESS_INTERVAL).await;
            } else {
                std::future::pending::<()>().await;
            }
        };
        tokio::pin!(timer);
        loop {
            tokio::select! {
                biased;
                () = stop.cancelled() => return,
                () = &mut timer => break,
                () = mac_wake.wait() => {
                    if !is_retry {
                        break;
                    }
                }
                signal = wake.recv() => match signal {
                    None => return,
                    Some(()) if !is_retry => break,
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
    asleep: (i128, i128),
    #[cfg(target_os = "macos")]
    awake_origin: std::time::Instant,
}

impl MacWake {
    fn new() -> Self {
        let mut wake = Self {
            #[cfg(target_os = "macos")]
            asleep: (0, 0),
            #[cfg(target_os = "macos")]
            awake_origin: std::time::Instant::now(),
        };
        wake.mark();
        wake
    }

    fn mark(&mut self) {
        #[cfg(target_os = "macos")]
        {
            self.asleep = self.sample();
        }
    }

    async fn wait(&mut self) {
        #[cfg(target_os = "macos")]
        loop {
            tokio::time::sleep(Duration::from_secs(15)).await;
            let sample = self.sample();
            let resumed = sample.0 - self.asleep.1 >= 500_000_000;
            if sample.1 - sample.0 < 25_000_000 {
                self.asleep = sample;
            }
            if resumed {
                return;
            }
        }
        #[cfg(not(target_os = "macos"))]
        std::future::pending::<()>().await;
    }

    #[cfg(target_os = "macos")]
    fn sample(&self) -> (i128, i128) {
        use rustix::time::{ClockId, clock_gettime};

        // Rust's Darwin Instant uses CLOCK_UPTIME_RAW. CLOCK_MONOTONIC
        // includes sleep. Their difference grows while the Mac is asleep.
        let awake_before = self.awake_origin.elapsed().as_nanos() as i128;
        let continuous = clock_gettime(ClockId::Monotonic);
        let continuous =
            i128::from(continuous.tv_sec) * 1_000_000_000 + i128::from(continuous.tv_nsec);
        let awake_after = self.awake_origin.elapsed().as_nanos() as i128;
        (continuous - awake_after, continuous - awake_before)
    }
}

#[cfg(test)]
mod refusal_tests {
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
        tokio::time::advance(FRESHNESS_INTERVAL * 2).await;
        assert!(attempts.try_recv().is_err());
        wake.try_send(()).unwrap();
        assert_eq!(attempts.recv().await, Some(()));
        runner.request_stop();
    }
}
