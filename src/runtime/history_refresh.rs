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
/// A refresh that needs attention is tried again on the normal interval: a
/// transient cause clears by itself, a lasting one costs one short refusal
/// every 30 minutes, and a manual import or restart is still picked up.
pub const ATTENTION_RETRY: Duration = FRESHNESS_INTERVAL;

/// The owner-selected connection for a successfully imported source. The
/// password stays in the owner's separate protected file.
#[derive(Clone, Serialize, Deserialize)]
// Stored row: unknown fields are ignored so a rollback keeps reading it.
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
    /// A value a later build stored that this build does not know. Only ever
    /// read back (shown as `unknown` in status), never written by an attempt.
    #[serde(other)]
    Unknown,
}

/// Why the last refresh needs attention. Names only, never source values.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HistoryRefreshReason {
    /// The admitted user Hub refused access to its sensitive files.
    AccessRefused,
    /// The saved history source no longer parses or is not a reader role.
    SavedSourceInvalid,
    /// The saved source password file could not be read safely.
    PasswordUnreadable,
    /// The Hub's cursor key is missing or unreadable.
    CursorKeyUnavailable,
    /// The system clock is before the Unix epoch.
    ClockUnavailable,
    /// The source or car is not the saved history binding.
    DifferentHistory,
    /// The last import stored no usable position checkpoint.
    NoStoredCheckpoint,
    /// The source position checkpoint could not be read.
    CheckpointUnavailable,
    /// The history exceeds the automatic refresh row limit.
    HistoryTooLarge,
    /// The source changed beyond the bounded catch-up.
    TooManyChanges,
    /// The stored basis cannot be compared with the source: its basis or
    /// projector revision differs (every release upgrade changes it). The
    /// bounded refresh cannot work from it, so the full rebuild is the only
    /// way forward and it starts at once.
    BasisChanged,
    /// The refresh reached its time limit.
    RefreshTimedOut,
    /// The source answered with an SQL error (permissions, statement timeout).
    SourceRefused,
    /// The data volume lacks the room a background rebuild needs.
    InsufficientFreeSpace,
    /// The JSON read model is ahead of the App's sync packs (an incremental
    /// refresh); only a full rebuild brings the packs up to it. Never a
    /// refresh result: the history is current.
    SyncPacksBehind,
    /// Two background rebuilds in a row ended without a stop (the process was
    /// killed or ran out of memory): the next waits for the interval.
    RebuildCrashed,
    /// Any other import failure; the log line names the error.
    ImportFailed,
    /// A reason a later build stored that this build does not know. Only ever
    /// read back (shown as `unknown` in status), never written by an attempt.
    #[serde(other)]
    Unknown,
}

impl HistoryRefreshReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AccessRefused => "access_refused",
            Self::SavedSourceInvalid => "saved_source_invalid",
            Self::PasswordUnreadable => "password_unreadable",
            Self::CursorKeyUnavailable => "cursor_key_unavailable",
            Self::ClockUnavailable => "clock_unavailable",
            Self::DifferentHistory => "different_history",
            Self::NoStoredCheckpoint => "no_stored_checkpoint",
            Self::CheckpointUnavailable => "checkpoint_unavailable",
            Self::HistoryTooLarge => "history_too_large",
            Self::TooManyChanges => "too_many_changes",
            Self::BasisChanged => "basis_changed",
            Self::RefreshTimedOut => "refresh_timed_out",
            Self::SourceRefused => "source_refused",
            Self::InsufficientFreeSpace => "insufficient_free_space",
            Self::SyncPacksBehind => "sync_packs_behind",
            Self::RebuildCrashed => "rebuild_crashed",
            Self::ImportFailed => "import_failed",
            Self::Unknown => "unknown",
        }
    }

    /// The refusals the design routes to the fallback full rebuild: the
    /// bounded refresh cannot catch the history up (or has no basis to
    /// compare), but the full pipeline can, at any size.
    pub fn routes_to_full_rebuild(self) -> bool {
        matches!(
            self,
            Self::HistoryTooLarge
                | Self::TooManyChanges
                | Self::NoStoredCheckpoint
                | Self::BasisChanged
                | Self::RefreshTimedOut
                | Self::SyncPacksBehind
        )
    }

    /// The refusals whose cause is that no comparable basis exists. The
    /// published history cannot be caught up any other way, so its rebuild is
    /// not held off by the interval that spaces out the other refusals (a
    /// failed or crashed rebuild still is).
    pub fn rebuilds_at_once(self) -> bool {
        matches!(self, Self::BasisChanged | Self::NoStoredCheckpoint)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
// No `deny_unknown_fields`: a later build may add a field to this stored row,
// and an earlier build that reads it back must still read the rest. An
// outcome or reason value it does not know reads back as `Unknown`.
#[serde(rename_all = "camelCase")]
pub struct HistoryRefreshState {
    pub outcome: HistoryRefreshOutcome,
    pub last_success_ms: Option<i64>,
    /// Absent unless the outcome needs attention, so a current state reads
    /// back unchanged in an earlier Hub.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<HistoryRefreshReason>,
}

/// Local status exposes times and availability for one selected history.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryFreshness {
    pub outcome: Option<HistoryRefreshOutcome>,
    pub reason: Option<HistoryRefreshReason>,
    pub stale: bool,
    pub importing: bool,
    pub last_source_observation_ms: Option<i64>,
    pub last_success_ms: Option<i64>,
    pub latest_drive_end_ms: Option<i64>,
    pub latest_charge_end_ms: Option<i64>,
    /// The background full rebuild: present while one runs or is scheduled.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rebuild: Option<super::history_rebuild::HistoryRebuildStatus>,
}

/// What one attempt ended with, and when it wants its next try if that is
/// sooner than the outcome's normal interval (a deferred rebuild falling due).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HistoryRefreshTurn {
    pub outcome: HistoryRefreshOutcome,
    pub retry_after: Option<Duration>,
}

impl From<HistoryRefreshOutcome> for HistoryRefreshTurn {
    fn from(outcome: HistoryRefreshOutcome) -> Self {
        Self { outcome, retry_after: None }
    }
}

/// The soonest a deferred rebuild brings an attempt forward: one cycle's cost
/// at most once a minute.
pub const EARLIEST_REBUILD_RETRY: Duration = Duration::from_secs(60);

pub struct HistoryRefresh {
    wake: mpsc::Sender<()>,
    stop: CancellationToken,
    task: JoinHandle<()>,
}

impl HistoryRefresh {
    pub fn start<Run, Attempt, Ended>(maintenance: MaintenanceExclusion, run: Run) -> Self
    where
        Run: FnMut(CancellationToken) -> Attempt + Send + 'static,
        Attempt: Future<Output = Ended> + Send + 'static,
        Ended: Into<HistoryRefreshTurn> + 'static,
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

async fn refresh_loop<Run, Attempt, Ended>(
    maintenance: MaintenanceExclusion,
    mut wake: mpsc::Receiver<()>,
    stop: CancellationToken,
    mut run: Run,
) where
    Run: FnMut(CancellationToken) -> Attempt,
    Attempt: Future<Output = Ended>,
    Ended: Into<HistoryRefreshTurn>,
{
    let mut is_retry = false;
    let mut mac_wake = MacWake::new();
    loop {
        let turn = tokio::select! {
            biased;
            () = stop.cancelled() => return,
            turn = maintenance.take_async() => turn,
        };
        let report = super::telemetry::Job::start("history-refresh", FRESHNESS_INTERVAL.as_secs() / 60);
        let ended: HistoryRefreshTurn = run(stop.child_token()).await.into();
        let outcome = ended.outcome;
        report.finish(matches!(outcome, HistoryRefreshOutcome::Current));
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
            } else if outcome == HistoryRefreshOutcome::NeedsAttention {
                let wait = ended
                    .retry_after
                    .map_or(ATTENTION_RETRY, |sooner| sooner.clamp(EARLIEST_REBUILD_RETRY, ATTENTION_RETRY));
                tokio::time::sleep(wait).await;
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

    #[tokio::test(start_paused = true)]
    async fn needs_attention_retries_on_the_bounded_interval_never_sooner() {
        let (seen, mut attempts) = mpsc::unbounded_channel();
        let runner = HistoryRefresh::start(MaintenanceExclusion::default(), move |_| {
            seen.send(()).unwrap();
            std::future::ready(HistoryRefreshOutcome::NeedsAttention)
        });
        assert_eq!(attempts.recv().await, Some(()));
        for _ in 0..3 {
            tokio::task::yield_now().await;
            tokio::time::advance(ATTENTION_RETRY - Duration::from_secs(1)).await;
            tokio::task::yield_now().await;
            assert!(attempts.try_recv().is_err(), "no retry before the interval");
            tokio::time::advance(Duration::from_secs(1)).await;
            assert_eq!(attempts.recv().await, Some(()), "retried after the interval");
        }
        assert!(ATTENTION_RETRY >= Duration::from_secs(5 * 60));
        runner.request_stop();
    }

    #[tokio::test(start_paused = true)]
    async fn a_due_rebuild_brings_the_next_attempt_forward_within_bounds() {
        let (seen, mut attempts) = mpsc::unbounded_channel();
        let waits = std::sync::Arc::new(std::sync::Mutex::new(vec![
            Some(Duration::from_secs(5 * 60)),
            Some(Duration::from_secs(1)),
            Some(Duration::from_secs(3 * 3600)),
        ]));
        let runner = HistoryRefresh::start(MaintenanceExclusion::default(), move |_| {
            seen.send(()).unwrap();
            let retry_after = waits.lock().unwrap().pop().flatten();
            std::future::ready(HistoryRefreshTurn {
                outcome: HistoryRefreshOutcome::NeedsAttention,
                retry_after,
            })
        });
        // Waits are taken from the back: 3 h (capped at the normal 30 min),
        // 1 s (raised to the 1 minute floor), then 5 min.
        for expected in [ATTENTION_RETRY, EARLIEST_REBUILD_RETRY, Duration::from_secs(5 * 60)] {
            assert_eq!(attempts.recv().await, Some(()));
            tokio::task::yield_now().await;
            tokio::time::advance(expected - Duration::from_secs(1)).await;
            tokio::task::yield_now().await;
            assert!(attempts.try_recv().is_err(), "not before {expected:?}");
            tokio::time::advance(Duration::from_secs(1)).await;
        }
        assert_eq!(attempts.recv().await, Some(()));
        runner.request_stop();
    }

    #[cfg(unix)]
    #[test]
    fn status_names_why_the_last_refresh_needs_attention() {
        let data = crate::private_tempdir().expect("Hub data directory");
        let store = crate::db::HubStore::initialize(data.path()).expect("Hub store");
        store
            .record_history_refresh_result(HistoryRefreshOutcome::Current, None, 1_000)
            .expect("current refresh");
        store
            .record_history_refresh_result(
                HistoryRefreshOutcome::NeedsAttention,
                Some(HistoryRefreshReason::NoStoredCheckpoint),
                2_000,
            )
            .expect("refused refresh");
        let freshness = store.history_freshness(None, 2_000).expect("freshness");
        assert_eq!(freshness.outcome, Some(HistoryRefreshOutcome::NeedsAttention));
        assert_eq!(freshness.reason, Some(HistoryRefreshReason::NoStoredCheckpoint));
        assert_eq!(freshness.last_success_ms, Some(1_000));
        let status = serde_json::to_value(&freshness).expect("status JSON");
        assert_eq!(status["reason"], "no_stored_checkpoint");
        assert_eq!(status["outcome"], "needs_attention");

        // An unavailable source keeps no stale attention reason.
        store
            .record_history_refresh_result(
                HistoryRefreshOutcome::SourceUnavailable,
                Some(HistoryRefreshReason::ImportFailed),
                3_000,
            )
            .expect("offline refresh");
        assert_eq!(store.history_freshness(None, 3_000).unwrap().reason, None);
        store
            .record_history_refresh_result(HistoryRefreshOutcome::Current, None, 4_000)
            .expect("current refresh");
        let current = store.history_freshness(None, 4_000).unwrap();
        assert_eq!((current.outcome, current.reason), (Some(HistoryRefreshOutcome::Current), None));
    }

    #[test]
    fn a_current_state_without_reason_reads_back_in_the_earlier_shape() {
        let state = HistoryRefreshState {
            outcome: HistoryRefreshOutcome::Current,
            last_success_ms: Some(5),
            reason: None,
        };
        assert_eq!(
            serde_json::to_string(&state).unwrap(),
            r#"{"outcome":"current","lastSuccessMs":5}"#
        );
        let attention = HistoryRefreshState {
            outcome: HistoryRefreshOutcome::NeedsAttention,
            last_success_ms: Some(5),
            reason: Some(HistoryRefreshReason::NoStoredCheckpoint),
        };
        let stored = serde_json::to_string(&attention).unwrap();
        assert_eq!(
            stored,
            r#"{"outcome":"needs_attention","lastSuccessMs":5,"reason":"no_stored_checkpoint"}"#
        );
        assert_eq!(serde_json::from_str::<HistoryRefreshState>(&stored).unwrap(), attention);
        assert_eq!(
            serde_json::to_value(HistoryRefreshReason::HistoryTooLarge).unwrap(),
            HistoryRefreshReason::HistoryTooLarge.as_str()
        );
        assert_eq!(
            serde_json::to_value(HistoryRefreshReason::BasisChanged).unwrap(),
            HistoryRefreshReason::BasisChanged.as_str()
        );
        assert_eq!(HistoryRefreshReason::BasisChanged.as_str(), "basis_changed");
    }

    #[test]
    fn stored_rows_with_an_added_field_still_read_back() {
        let state = serde_json::from_str::<HistoryRefreshState>(
            r#"{"outcome":"needs_attention","lastSuccessMs":7,"reason":"history_too_large","nextField":{"a":1}}"#,
        )
        .expect("a later build's extra field is ignored");
        assert_eq!(state.outcome, HistoryRefreshOutcome::NeedsAttention);
        assert_eq!(state.last_success_ms, Some(7));
        assert_eq!(state.reason, Some(HistoryRefreshReason::HistoryTooLarge));
        let source = serde_json::from_str::<HistoryRefreshSource>(&format!(
            r#"{{"source_url":"postgres://u@h/d","source_key":"k","vehicle_id":"{id}","car_id":1,"password_file":"/p","nextField":true}}"#,
            id = Uuid::nil(),
        ))
        .expect("a later build's extra source field is ignored");
        assert_eq!(source.car_id, 1);
    }

    #[test]
    fn stored_rows_with_an_unknown_outcome_or_reason_read_back_as_unknown() {
        let state = serde_json::from_str::<HistoryRefreshState>(
            r#"{"outcome":"some_future_outcome","lastSuccessMs":7,"reason":"some_future_reason"}"#,
        )
        .expect("a later build's new values do not make the row unreadable");
        assert_eq!(state.outcome, HistoryRefreshOutcome::Unknown);
        assert_eq!(state.last_success_ms, Some(7));
        assert_eq!(state.reason, Some(HistoryRefreshReason::Unknown));
        assert_eq!(HistoryRefreshReason::Unknown.as_str(), "unknown");
        assert_eq!(
            serde_json::to_value(HistoryRefreshReason::Unknown).unwrap(),
            HistoryRefreshReason::Unknown.as_str()
        );
    }
}
