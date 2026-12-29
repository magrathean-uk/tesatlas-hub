// SPDX-License-Identifier: AGPL-3.0-only

//! One start, wake and periodic timer for the read-only history service.

use std::{
    collections::HashMap,
    future::Future,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Duration,
};

use serde::{Deserialize, Serialize};
use tokio::{
    sync::{mpsc, watch},
    task::JoinHandle,
};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use super::{
    broken_drive_repair::MaintenanceExclusion,
    shutdown::{ShutdownBudget, ShutdownTimedOut},
};
use crate::{
    credentials::SourceDbPassword,
    source_db_connection::ReadOnlySource,
    source_db_reader::{SourceDbReadLimits, TailProbe, TailSnapshot, TailVerdict},
};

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
    /// The source declined TLS although it must use it; it is not read in clear.
    SourceTlsDeclined,
    /// The data volume lacks the room a background rebuild needs.
    InsufficientFreeSpace,
    /// The changes since the last import did not fit the import's working
    /// file. Its limits follow `maximum_stage_bytes` and the free space when
    /// the import started; the volume was not full.
    WorkingFileLimit,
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
            Self::SourceTlsDeclined => "source_tls_declined",
            Self::InsufficientFreeSpace => "insufficient_free_space",
            Self::WorkingFileLimit => "working_file_limit",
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

/// Rows the last whole read of the source left out of the history because a
/// figure it needs is missing. Counts only, for the log and `status`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryRowsLeftOut {
    /// Positions without a usable coordinate.
    pub positions: u64,
    /// Software updates without an end or a version.
    pub updates: u64,
    /// Charge samples the Hub collected without charger power, energy added
    /// or ideal range. The Hub shows them, but the App's packs cannot hold them.
    pub charge_samples: u64,
}

/// Says in the log how many rows a refresh or rebuild left out, and records
/// the counts for `status`. An unchanged source and a refresh of a few changed
/// sessions, which reports no positions, keep those of the last whole read.
pub fn record_rows_left_out(store: &crate::db::HubStore, report: &crate::source_db_import::SourceDbImportReport) {
    if report.skipped || report.projection.projected_positions == 0 {
        return;
    }
    let recorded = store
        .history_samples_without_figures(report.vehicle_id)
        .and_then(|charge_samples| {
            let left_out = HistoryRowsLeftOut {
                positions: report.projection.skipped_unlocated_positions,
                updates: report.projection.skipped_incomplete_updates,
                charge_samples,
            };
            store.record_history_rows_left_out(report.vehicle_id, left_out).map(|()| left_out)
        });
    match recorded {
        Ok(left_out) if left_out != HistoryRowsLeftOut::default() => tracing::info!(
            positions = left_out.positions,
            updates = left_out.updates,
            charge_samples = left_out.charge_samples,
            "history refresh left out rows that lack a required figure"
        ),
        Ok(_) => {}
        Err(_) => tracing::warn!("could not record how many history rows were left out"),
    }
}

/// What one attempt ended with, and when it wants its next try if that is
/// sooner than the outcome's normal interval (a deferred rebuild falling due).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HistoryRefreshTurn {
    pub outcome: HistoryRefreshOutcome,
    pub retry_after: Option<Duration>,
    /// The attempt changed what the read model shows (it applied a change or
    /// published a rebuild): the per-vehicle change feed is bumped.
    pub changed: bool,
    /// A `Recent` attempt found no recent position or charge change behind
    /// the recorder's edit counters (see [`HistoryRefreshNotes`]).
    pub unexplained_edit: bool,
}

impl From<HistoryRefreshOutcome> for HistoryRefreshTurn {
    fn from(outcome: HistoryRefreshOutcome) -> Self {
        Self { outcome, retry_after: None, changed: false, unexplained_edit: false }
    }
}

/// What an attempt reads from the recorder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RefreshMode {
    /// The full checkpoint comparison: the integrity sweep, the first
    /// attempt, every retry and the answer to an edit or a counter reset.
    Sweep,
    /// The tail probe saw an append or a small-table change: only the tail of
    /// the position and charge digests is read again.
    Tail,
    /// The probe saw an edit or deletion of a position or charge sample: the
    /// last few ranges are read again, and an edit nothing there explains is
    /// answered by the full comparison.
    Recent,
}

/// Counters trail the data they count by up to ten seconds, so a `Recent`
/// attempt that finds nothing right after one that found something is the
/// lag, not an old edit: this long (at least three probe intervals) it is
/// not escalated.
const RECENT_GRACE_FLOOR: Duration = Duration::from_secs(45);

/// One change feed per vehicle: a sequence that is bumped after every applied
/// change, so a waiter (the Hub's wait route) wakes at once instead of
/// polling. The value is a process-local counter that starts at 0 when the
/// Hub starts; a consumer compares it with the last value it saw and treats
/// any difference as "changed" (a restart restarts the count).
#[derive(Clone, Default)]
pub struct HistoryChangeFeed {
    senders: Arc<Mutex<HashMap<Uuid, watch::Sender<u64>>>>,
}

impl HistoryChangeFeed {
    fn sender(&self, vehicle_id: Uuid) -> watch::Sender<u64> {
        let mut senders = self.senders.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        senders.entry(vehicle_id).or_insert_with(|| watch::channel(0).0).clone()
    }

    /// A receiver for the vehicle; its current value counts as seen.
    pub fn subscribe(&self, vehicle_id: Uuid) -> watch::Receiver<u64> {
        self.sender(vehicle_id).subscribe()
    }

    /// The vehicle's current sequence.
    pub fn sequence(&self, vehicle_id: Uuid) -> u64 {
        *self.sender(vehicle_id).borrow()
    }

    /// Records one applied change and wakes every waiter; returns the new sequence.
    pub fn publish(&self, vehicle_id: Uuid) -> u64 {
        let sender = self.sender(vehicle_id);
        sender.send_modify(|sequence| *sequence = sequence.wrapping_add(1));
        *sender.borrow()
    }
}

/// What a probe step saw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProbeStep {
    /// The recorder answered; this is what changed since the previous probe.
    Verdict(TailVerdict),
    /// The recorder did not answer (down, refusing, timed out).
    Unavailable,
}

/// The source of probe steps; `TailWatcher` is the production one.
pub trait RecorderProbe: Send + 'static {
    fn probe(&mut self) -> impl Future<Output = ProbeStep> + Send;
}

/// The loop's settings for the tail probe.
pub struct Probing<P> {
    pub probe: P,
    /// Seconds between probes (the configured interval).
    pub interval: Duration,
    /// How long after the last full checkpoint the next one runs.
    pub sweep_interval: Duration,
    pub vehicle_id: Uuid,
    /// Called at most every [`VERIFIED_RECORD_INTERVAL`] while probes find the
    /// recorder current: the status reads "current" from the last success.
    pub verified: Box<dyn FnMut() + Send>,
}

/// A probe that found nothing to do records that the history is current at
/// most this often (the freshness window is 30 minutes).
pub const VERIFIED_RECORD_INTERVAL: Duration = Duration::from_secs(5 * 60);

/// A source that stays unreadable is named in the log again this often.
const UNREADABLE_REPEAT: Duration = Duration::from_secs(60 * 60);

/// When the log last said that the source cannot be read. A probe runs every
/// few seconds, so one line for each would hide the events that explain the
/// outage.
#[derive(Default)]
struct UnreadableLog {
    said_at: Option<std::time::Instant>,
}

impl UnreadableLog {
    /// Whether this failed probe is said: the first, then one an hour.
    fn failed(&mut self, now: std::time::Instant) -> bool {
        let due = self
            .said_at
            .is_none_or(|said| now.saturating_duration_since(said) >= UNREADABLE_REPEAT);
        if due {
            self.said_at = Some(now);
        }
        due
    }

    /// Whether this answered probe ends an outage.
    fn answered(&mut self) -> bool {
        self.said_at.take().is_some()
    }
}

/// The Hub's wall clock in Unix milliseconds.
fn wall_clock_ms() -> Option<i64> {
    let elapsed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?;
    i64::try_from(elapsed.as_millis()).ok()
}

/// Production probe: one long-lived reader session, reopened after a failure,
/// and the snapshot of the previous step to compare against. The first step
/// after a (re)connection reads a baseline.
pub struct TailWatcher {
    source: ReadOnlySource,
    password: SourceDbPassword,
    car_id: i64,
    limits: SourceDbReadLimits,
    probe: Option<TailProbe>,
    previous: Option<TailSnapshot>,
    recorder_status: Option<(crate::db::HubStore, Uuid, String)>,
    recorded_observation_ms: Option<i64>,
    unreadable: UnreadableLog,
    /// Judges whether an observation can be true; the wall clock.
    pub(crate) clock: fn() -> Option<i64>,
}

impl TailWatcher {
    pub fn new(
        source: ReadOnlySource,
        password: SourceDbPassword,
        car_id: i64,
        mut limits: SourceDbReadLimits,
    ) -> Self {
        limits.connect_timeout = limits.connect_timeout.min(Duration::from_secs(8));
        Self {
            source, password, car_id, limits, probe: None, previous: None,
            recorder_status: None, recorded_observation_ms: None,
            unreadable: UnreadableLog::default(), clock: wall_clock_ms,
        }
    }

    /// Make the probe's observation available even when the tail does not
    /// need to publish history (for example, while a charge is still open).
    pub fn with_recorder_status(mut self, store: crate::db::HubStore, saved: &HistoryRefreshSource) -> Self {
        self.recorder_status = Some((store, saved.vehicle_id, saved.source_key.clone()));
        self
    }

    async fn step(&mut self) -> Result<TailVerdict, crate::source_db_reader::SourceDbReaderError> {
        if self.probe.as_ref().is_some_and(TailProbe::is_closed) {
            self.probe = None;
        }
        if self.probe.is_none() {
            self.probe = Some(TailProbe::connect(&self.source, &self.password, self.car_id, self.limits).await?);
        }
        let read = self.probe.as_ref().expect("probe session opened").read().await;
        let snapshot = match read {
            Ok(snapshot) => snapshot,
            Err(error) => {
                if let Some(probe) = self.probe.take() {
                    probe.finish().await;
                }
                return Err(error);
            }
        };
        let verdict = self.previous.as_ref().map_or(TailVerdict::Unchanged, |previous| snapshot.verdict_since(previous));
        if let Some((store, vehicle, source_key)) = &self.recorder_status
            && let Some(at) = self.probe.as_ref().expect("probe session opened")
                .recorder_observation(&snapshot).await
            && Some(at) > self.recorded_observation_ms
            && let Some(latest) = (self.clock)()
                .map(|now| now.saturating_add(super::recorder_freshness::RECORDER_CLOCK_SKEW_MS))
            && at <= latest
        {
            let (store, vehicle, source_key) = (store.clone(), *vehicle, source_key.clone());
            if let Ok(Ok(())) = tokio::task::spawn_blocking(move || {
                store.record_source_recorder_observation_until(vehicle, &source_key, at, latest)
            }).await {
                self.recorded_observation_ms = Some(at);
            }
        }
        self.previous = Some(snapshot);
        Ok(verdict)
    }
}

impl RecorderProbe for TailWatcher {
    async fn probe(&mut self) -> ProbeStep {
        match self.step().await {
            Ok(verdict) => {
                if self.unreadable.answered() {
                    tracing::info!("history tail probe reads the source again");
                }
                ProbeStep::Verdict(verdict)
            }
            Err(_) => {
                if self.unreadable.failed(std::time::Instant::now()) {
                    tracing::info!("history tail probe could not read the source");
                } else {
                    tracing::debug!("history tail probe could not read the source");
                }
                // The next step starts from a fresh baseline: nothing can be
                // said about the time in between.
                self.previous = None;
                ProbeStep::Unavailable
            }
        }
    }
}

/// The type of an absent probe.
pub struct NoProbe;

impl RecorderProbe for NoProbe {
    async fn probe(&mut self) -> ProbeStep {
        ProbeStep::Unavailable
    }
}

/// The soonest a deferred rebuild brings an attempt forward: one cycle's cost
/// at most once a minute.
pub const EARLIEST_REBUILD_RETRY: Duration = Duration::from_secs(60);

pub struct HistoryRefresh {
    wake: mpsc::Sender<()>,
    catch_up: mpsc::Sender<()>,
    stop: CancellationToken,
    task: JoinHandle<()>,
    changes: HistoryChangeFeed,
}

impl HistoryRefresh {
    /// The earlier shape: one attempt, then the fixed 30-minute cycle, no probe.
    pub fn start<Run, Attempt, Ended>(maintenance: MaintenanceExclusion, mut run: Run) -> Self
    where
        Run: FnMut(CancellationToken) -> Attempt + Send + 'static,
        Attempt: Future<Output = Ended> + Send + 'static,
        Ended: Into<HistoryRefreshTurn> + 'static,
    {
        Self::spawn::<NoProbe, _, _, _>(maintenance, None, move |stop, _mode| run(stop))
    }

    /// The tail-probe shape: a full checkpoint attempt first and then every
    /// `sweep_interval`, a probe every `interval` in between that sends an
    /// append to a tail attempt and anything else to a full one at once.
    pub fn start_probing<P, Run, Attempt, Ended>(maintenance: MaintenanceExclusion, probing: Probing<P>, run: Run) -> Self
    where
        P: RecorderProbe,
        Run: FnMut(CancellationToken, RefreshMode) -> Attempt + Send + 'static,
        Attempt: Future<Output = Ended> + Send + 'static,
        Ended: Into<HistoryRefreshTurn> + 'static,
    {
        Self::spawn(maintenance, Some(probing), run)
    }

    fn spawn<P, Run, Attempt, Ended>(maintenance: MaintenanceExclusion, probing: Option<Probing<P>>, run: Run) -> Self
    where
        P: RecorderProbe,
        Run: FnMut(CancellationToken, RefreshMode) -> Attempt + Send + 'static,
        Attempt: Future<Output = Ended> + Send + 'static,
        Ended: Into<HistoryRefreshTurn> + 'static,
    {
        let (wake, requests) = mpsc::channel(1);
        let (catch_up, catch_ups) = mpsc::channel(1);
        let stop = CancellationToken::new();
        let changes = HistoryChangeFeed::default();
        let task = tokio::spawn(refresh_loop(
            maintenance,
            Signals { wake: requests, catch_up: catch_ups, mac_wake: MacWake::new() },
            stop.clone(),
            run,
            probing,
            changes.clone(),
        ));
        Self { wake, catch_up, stop, task, changes }
    }

    /// The per-vehicle change feed (see [`HistoryChangeFeed`]): bumped after
    /// every applied change, for the wait route to subscribe to.
    pub fn change_feed(&self) -> HistoryChangeFeed {
        self.changes.clone()
    }

    /// A wake signal can be duplicated by the OS while the Mac resumes.
    pub fn wake_handle(&self) -> mpsc::Sender<()> {
        self.wake.clone()
    }

    /// Asks for a turn that only has to bring what the read model already
    /// holds to the App (a first pairing, a device that reads only the
    /// physical head): with a probe it reads the recorder's tail, not the
    /// whole history, unless the last attempt failed: then it is the retry, a
    /// full one. A turn already running or queued covers it.
    pub fn catch_up_handle(&self) -> mpsc::Sender<()> {
        self.catch_up.clone()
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
            Ok(Err(_)) => {
                tracing::error!("history refresh task stopped unexpectedly");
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

/// The worst of two verdicts: a sweep covers a recent edit covers a tail covers nothing.
fn worse(a: TailVerdict, b: TailVerdict) -> TailVerdict {
    match (a, b) {
        (TailVerdict::Sweep, _) | (_, TailVerdict::Sweep) => TailVerdict::Sweep,
        (TailVerdict::Recent, _) | (_, TailVerdict::Recent) => TailVerdict::Recent,
        (TailVerdict::Tail, _) | (_, TailVerdict::Tail) => TailVerdict::Tail,
        _ => TailVerdict::Unchanged,
    }
}

/// What wakes the refresh loop besides its timers and probes.
struct Signals {
    wake: mpsc::Receiver<()>,
    catch_up: mpsc::Receiver<()>,
    mac_wake: MacWake,
}

async fn refresh_loop<P, Run, Attempt, Ended>(
    maintenance: MaintenanceExclusion,
    signals: Signals,
    stop: CancellationToken,
    mut run: Run,
    mut probing: Option<Probing<P>>,
    changes: HistoryChangeFeed,
) where
    P: RecorderProbe,
    Run: FnMut(CancellationToken, RefreshMode) -> Attempt,
    Attempt: Future<Output = Ended>,
    Ended: Into<HistoryRefreshTurn>,
{
    let Signals { mut wake, mut catch_up, mut mac_wake } = signals;
    let mut is_retry = false;
    let mut mode = RefreshMode::Sweep;
    let mut last_sweep = tokio::time::Instant::now();
    let mut last_verified = tokio::time::Instant::now();
    let mut last_explained: Option<tokio::time::Instant> = None;
    let sweep_interval = probing.as_ref().map_or(FRESHNESS_INTERVAL, |probing| probing.sweep_interval);
    loop {
        let turn = tokio::select! {
            biased;
            () = stop.cancelled() => return,
            turn = maintenance.take_async() => turn,
        };
        // The baseline is read before a full checkpoint: whatever the
        // recorder does while it runs shows up in the next probe. Without a
        // baseline that probe has nothing to compare with.
        let mut baseline_missed = false;
        if mode == RefreshMode::Sweep
            && let Some(probing) = probing.as_mut()
        {
            baseline_missed = matches!(probing.probe.probe().await, ProbeStep::Unavailable);
        }
        let report = (mode == RefreshMode::Sweep)
            .then(|| super::telemetry::Job::start("history-refresh", sweep_interval.as_secs() / 60));
        let ended: HistoryRefreshTurn = run(stop.child_token(), mode).await.into();
        let outcome = ended.outcome;
        if let Some(report) = report {
            report.finish(matches!(outcome, HistoryRefreshOutcome::Current));
        }
        if mode == RefreshMode::Sweep {
            last_sweep = tokio::time::Instant::now();
        }
        if ended.changed
            && let Some(probing) = &probing
        {
            let sequence = changes.publish(probing.vehicle_id);
            tracing::debug!(sequence, "history change feed advanced");
        }
        drop(turn);
        // The attempt just ran on the available source and accounts for any
        // wake events received while waiting for maintenance or while busy.
        let _ = wake.try_recv();
        mac_wake.mark();
        is_retry = outcome == HistoryRefreshOutcome::SourceUnavailable && !is_retry;
        let attempted = mode;
        // Whatever the next attempt is, it is a full one unless a probe says
        // the change is an append.
        mode = RefreshMode::Sweep;
        if attempted != RefreshMode::Sweep && ended.changed {
            last_explained = Some(tokio::time::Instant::now());
        }
        if attempted == RefreshMode::Recent && ended.unexplained_edit && outcome == HistoryRefreshOutcome::Current {
            let grace = probing
                .as_ref()
                .map_or(RECENT_GRACE_FLOOR, |probing| (probing.interval * 3).max(RECENT_GRACE_FLOOR));
            if last_explained.is_none_or(|at| at.elapsed() > grace) {
                // An edit of an older row: only the full comparison finds it.
                tracing::info!("history edit counters moved with nothing recent behind them; running the full comparison");
                continue;
            }
        }
        let probing_phase = probing.is_some()
            && matches!(outcome, HistoryRefreshOutcome::Current | HistoryRefreshOutcome::SourceUnavailable);
        let timer = async {
            if is_retry {
                tokio::time::sleep(OFFLINE_RETRY).await;
            } else if outcome == HistoryRefreshOutcome::Current {
                // The view can be current while a paired reader still needs
                // a new physical head. Wake for it even on a quiet recorder.
                let sweep = last_sweep + sweep_interval;
                let due = ended.retry_after.map_or(sweep, |wait| {
                    sweep.min(tokio::time::Instant::now() + wait.max(EARLIEST_REBUILD_RETRY).min(sweep_interval))
                });
                tokio::time::sleep_until(due).await;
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
        let probe_every = probing.as_ref().map_or(FRESHNESS_INTERVAL, |probing| probing.interval);
        let mut ticks = tokio::time::interval_at(tokio::time::Instant::now() + probe_every, probe_every);
        ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        // What the probes have seen since the last attempt; a probe that
        // could not read the recorder, the baseline included, makes it a full
        // checkpoint. So does an attempt that did not succeed: a tail turn in
        // its place would call the history current with that change unread.
        let mut pending = if baseline_missed || outcome != HistoryRefreshOutcome::Current {
            TailVerdict::Sweep
        } else {
            TailVerdict::Unchanged
        };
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
                Some(()) = catch_up.recv(), if !is_retry => {
                    // What a probe left pending still decides the turn.
                    if probing.is_some() {
                        mode = match pending {
                            TailVerdict::Sweep => RefreshMode::Sweep,
                            TailVerdict::Recent => RefreshMode::Recent,
                            TailVerdict::Tail | TailVerdict::Unchanged => RefreshMode::Tail,
                        };
                    }
                    break;
                }
                _ = ticks.tick(), if probing_phase => {
                    let Some(probing) = probing.as_mut() else { continue };
                    let step = probing.probe.probe().await;
                    let answered = matches!(step, ProbeStep::Verdict(_));
                    match step {
                        ProbeStep::Unavailable => pending = worse(pending, TailVerdict::Sweep),
                        // The recorder is back after a failed attempt: nothing
                        // is known about the time it was away.
                        ProbeStep::Verdict(_) if outcome == HistoryRefreshOutcome::SourceUnavailable => {
                            pending = TailVerdict::Sweep;
                        }
                        ProbeStep::Verdict(verdict) => pending = worse(pending, verdict),
                    }
                    // A probe that could not read the recorder decides nothing;
                    // the next one does (a pending sweep stays pending).
                    if !answered {
                        continue;
                    }
                    match pending {
                        TailVerdict::Unchanged => {
                            if outcome == HistoryRefreshOutcome::Current
                                && last_verified.elapsed() >= VERIFIED_RECORD_INTERVAL
                            {
                                (probing.verified)();
                                last_verified = tokio::time::Instant::now();
                            }
                        }
                        TailVerdict::Tail => {
                            mode = RefreshMode::Tail;
                            break;
                        }
                        TailVerdict::Recent => {
                            mode = RefreshMode::Recent;
                            break;
                        }
                        TailVerdict::Sweep => break,
                    }
                }
            }
        }
    }
}

/// A low-frequency local clock sample detects sleep even when the GUI is
/// closed. Both clocks ignore wall-clock adjustments, and only one includes
/// sleep. The sample makes no network request and never holds off sleep.
struct MacWake {
    asleep: (i128, i128),
    next_sample: tokio::time::Instant,
    /// The least and the most time spent asleep so far, in nanoseconds; none
    /// on a platform whose sleep is not watched.
    sample: Option<SleepSample>,
}

type SleepSample = Box<dyn Fn() -> (i128, i128) + Send + Sync>;

const MAC_WAKE_SAMPLE: Duration = Duration::from_secs(15);

impl MacWake {
    fn new() -> Self {
        Self::with_sample(sleep_sample())
    }

    fn with_sample(sample: Option<SleepSample>) -> Self {
        let mut wake = Self { asleep: (0, 0), next_sample: tokio::time::Instant::now(), sample };
        wake.mark();
        wake
    }

    fn mark(&mut self) {
        if let Some(sample) = &self.sample {
            self.asleep = sample();
        }
        self.next_sample = tokio::time::Instant::now() + MAC_WAKE_SAMPLE;
    }

    /// Cancel safe: every probe drops this future, so the time of the next
    /// sample must outlive it.
    async fn wait(&mut self) {
        loop {
            let Some(sample) = &self.sample else {
                return std::future::pending().await;
            };
            tokio::time::sleep_until(self.next_sample).await;
            let sample = sample();
            self.next_sample = tokio::time::Instant::now() + MAC_WAKE_SAMPLE;
            let resumed = sample.0 - self.asleep.1 >= 500_000_000;
            if sample.1 - sample.0 < 25_000_000 {
                self.asleep = sample;
            }
            if resumed {
                return;
            }
        }
    }
}

#[cfg(target_os = "macos")]
fn sleep_sample() -> Option<SleepSample> {
    use rustix::time::{ClockId, clock_gettime};

    let awake_origin = std::time::Instant::now();
    Some(Box::new(move || {
        // Rust's Darwin Instant uses CLOCK_UPTIME_RAW. CLOCK_MONOTONIC
        // includes sleep. Their difference grows while the Mac is asleep.
        let awake_before = awake_origin.elapsed().as_nanos() as i128;
        let continuous = clock_gettime(ClockId::Monotonic);
        let continuous =
            i128::from(continuous.tv_sec) * 1_000_000_000 + i128::from(continuous.tv_nsec);
        let awake_after = awake_origin.elapsed().as_nanos() as i128;
        (continuous - awake_after, continuous - awake_before)
    }))
}

#[cfg(not(target_os = "macos"))]
fn sleep_sample() -> Option<SleepSample> {
    None
}

#[cfg(test)]
mod refusal_tests {
    use super::*;

    #[test]
    fn an_unreadable_source_is_said_at_the_change_and_then_hourly() {
        let start = std::time::Instant::now();
        let mut log = UnreadableLog::default();
        assert!(!log.answered(), "nothing to end");
        // Four hours of probes, one every 15 seconds.
        let said = (0..960_u64)
            .filter(|probe| log.failed(start + Duration::from_secs(probe * 15)))
            .count();
        assert_eq!(said, 4);
        assert!(log.answered());
        assert!(!log.answered(), "the recovery is said once");
        assert!(log.failed(start + Duration::from_secs(5 * 3_600)), "a new outage is said at once");
    }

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
                changed: false,
                unexplained_edit: false,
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

    #[cfg(unix)]
    #[test]
    fn rows_left_out_keep_the_counts_of_the_last_whole_read() {
        use crate::{source_db_import::SourceDbImportReport, source_db_projection::ProjectionReport};
        let data = crate::private_tempdir().expect("Hub data directory");
        let store = crate::db::HubStore::initialize(data.path()).expect("Hub store");
        let vehicle_id = Uuid::from_u128(1);
        let report = |projection, skipped| SourceDbImportReport {
            source_id: Uuid::from_u128(2),
            vehicle_id,
            snapshot_id: Uuid::from_u128(3),
            sequence: 1,
            projection,
            projected_rows: 1,
            skipped,
            cutover_unsettled: false,
            seam_skipped: Default::default(),
        };
        assert_eq!(store.history_rows_left_out(vehicle_id).unwrap(), None);
        let whole = ProjectionReport {
            projected_positions: 10,
            skipped_unlocated_positions: 3,
            skipped_incomplete_updates: 1,
            ..Default::default()
        };
        record_rows_left_out(&store, &report(whole, false));
        let counted = Some(HistoryRowsLeftOut { positions: 3, updates: 1, charge_samples: 0 });
        assert_eq!(store.history_rows_left_out(vehicle_id).unwrap(), counted);
        // Neither an unchanged source nor a few changed sessions say anything
        // about the rest of the history.
        record_rows_left_out(&store, &report(ProjectionReport::default(), true));
        record_rows_left_out(&store, &report(ProjectionReport { projected_charges: 1, ..Default::default() }, false));
        assert_eq!(store.history_rows_left_out(vehicle_id).unwrap(), counted);
        record_rows_left_out(&store, &report(ProjectionReport { projected_positions: 13, ..Default::default() }, false));
        assert_eq!(store.history_rows_left_out(vehicle_id).unwrap(), Some(HistoryRowsLeftOut::default()));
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

#[cfg(test)]
mod probe_tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    const PROBE: Duration = Duration::from_secs(15);
    const SWEEP: Duration = Duration::from_secs(6 * 3600);

    /// Scripted probe: pops steps; when the script is empty it keeps saying nothing changed.
    #[derive(Clone, Default)]
    struct Script {
        steps: Arc<Mutex<std::collections::VecDeque<ProbeStep>>>,
        probes: Arc<AtomicUsize>,
    }

    impl Script {
        fn push(&self, step: ProbeStep) {
            self.steps.lock().unwrap().push_back(step);
        }

        fn probes(&self) -> usize {
            self.probes.load(Ordering::SeqCst)
        }
    }

    impl RecorderProbe for Script {
        async fn probe(&mut self) -> ProbeStep {
            self.probes.fetch_add(1, Ordering::SeqCst);
            self.steps.lock().unwrap().pop_front().unwrap_or(ProbeStep::Verdict(TailVerdict::Unchanged))
        }
    }

    struct Harness {
        runner: HistoryRefresh,
        script: Script,
        attempts: mpsc::UnboundedReceiver<RefreshMode>,
        verified: Arc<AtomicUsize>,
        vehicle: Uuid,
    }

    /// `outcomes`: what each attempt returns, in order (the last repeats).
    fn harness(outcomes: Vec<(HistoryRefreshOutcome, bool, bool)>) -> Harness {
        let script = Script::default();
        let (seen, attempts) = mpsc::unbounded_channel();
        let outcomes = Arc::new(Mutex::new(outcomes.into_iter().collect::<std::collections::VecDeque<_>>()));
        let verified = Arc::new(AtomicUsize::new(0));
        let vehicle = Uuid::from_u128(7);
        let probing = Probing {
            probe: script.clone(),
            interval: PROBE,
            sweep_interval: SWEEP,
            vehicle_id: vehicle,
            verified: {
                let verified = Arc::clone(&verified);
                Box::new(move || {
                    verified.fetch_add(1, Ordering::SeqCst);
                })
            },
        };
        let runner = HistoryRefresh::start_probing(MaintenanceExclusion::default(), probing, move |_, mode| {
            seen.send(mode).unwrap();
            let mut outcomes = outcomes.lock().unwrap();
            let (outcome, changed, unexplained_edit) =
                if outcomes.len() > 1 { outcomes.pop_front().unwrap() } else { outcomes[0] };
            std::future::ready(HistoryRefreshTurn { outcome, retry_after: None, changed, unexplained_edit })
        });
        Harness { runner, script, attempts, verified, vehicle }
    }

    async fn settle() {
        for _ in 0..8 {
            tokio::task::yield_now().await;
        }
    }

    /// Advance in probe-sized steps so each tick is observed.
    async fn advance(total: Duration) {
        let mut left = total;
        while !left.is_zero() {
            let step = left.min(Duration::from_secs(1));
            tokio::time::advance(step).await;
            settle().await;
            left -= step;
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_quiet_recorder_wakes_for_deferred_packs_before_the_next_sweep() {
        let (seen, mut attempts) = mpsc::unbounded_channel();
        let probing = Probing {
            probe: Script::default(),
            interval: PROBE,
            sweep_interval: SWEEP,
            vehicle_id: Uuid::from_u128(7),
            verified: Box::new(|| {}),
        };
        let runner = HistoryRefresh::start_probing(MaintenanceExclusion::default(), probing, move |_, mode| {
            seen.send(mode).unwrap();
            std::future::ready(HistoryRefreshTurn {
                outcome: HistoryRefreshOutcome::Current,
                retry_after: Some(Duration::from_secs(120)),
                changed: false,
                unexplained_edit: false,
            })
        });
        assert_eq!(attempts.recv().await, Some(RefreshMode::Sweep));
        settle().await;
        advance(Duration::from_secs(119)).await;
        assert!(attempts.try_recv().is_err());
        advance(Duration::from_secs(1)).await;
        assert_eq!(attempts.try_recv().unwrap(), RefreshMode::Sweep);
        runner.request_stop();
    }

    #[tokio::test(start_paused = true)]
    async fn no_change_costs_one_probe_per_interval_and_nothing_else_until_the_sweep() {
        let mut h = harness(vec![(HistoryRefreshOutcome::Current, false, false)]);
        assert_eq!(h.attempts.recv().await, Some(RefreshMode::Sweep), "the first attempt is a full checkpoint");
        settle().await;
        let after_start = h.script.probes();
        advance(Duration::from_secs(3600)).await;
        let probes = h.script.probes() - after_start;
        assert_eq!(probes, 3600 / 15, "one probe per interval");
        assert!(h.attempts.try_recv().is_err(), "an hour without change runs nothing else");
        assert!(h.verified.load(Ordering::SeqCst) >= 11, "the status is kept current every few minutes");
        assert!(h.verified.load(Ordering::SeqCst) <= 13);
        advance(SWEEP - Duration::from_secs(3600) - Duration::from_secs(2)).await;
        assert!(h.attempts.try_recv().is_err(), "not before the sweep interval");
        advance(Duration::from_secs(4)).await;
        assert_eq!(h.attempts.try_recv(), Ok(RefreshMode::Sweep), "the integrity sweep");
        h.runner.request_stop();
    }

    /// Review H-9: a catch-up request (the first App pairing) runs a turn at
    /// once, a tail one: the overlay then publishes what the read model holds
    /// without waiting for the next recorder change or the sweep.
    #[tokio::test(start_paused = true)]
    async fn a_catch_up_request_runs_one_tail_turn_at_once() {
        let mut h = harness(vec![(HistoryRefreshOutcome::Current, false, false)]);
        assert_eq!(h.attempts.recv().await, Some(RefreshMode::Sweep));
        settle().await;
        advance(PROBE * 3).await;
        assert!(h.attempts.try_recv().is_err(), "a quiet recorder runs nothing");
        let catch_up = h.runner.catch_up_handle();
        catch_up.try_send(()).unwrap();
        settle().await;
        assert_eq!(h.attempts.try_recv(), Ok(RefreshMode::Tail), "the request runs a tail turn at once");
        advance(PROBE * 3).await;
        assert!(h.attempts.try_recv().is_err(), "and nothing after it");
        // A probe that could not answer left a sweep pending: the request runs that.
        h.script.push(ProbeStep::Unavailable);
        advance(PROBE).await;
        catch_up.try_send(()).unwrap();
        settle().await;
        assert_eq!(h.attempts.try_recv(), Ok(RefreshMode::Sweep));
        h.runner.request_stop();
    }

    /// A full comparison that failed is still owed. A request that comes next
    /// must not replace it with a tail turn, whose success would hide what the
    /// comparison never read until the next integrity sweep.
    #[tokio::test(start_paused = true)]
    async fn a_catch_up_request_after_a_failed_comparison_runs_the_full_one() {
        // The comparison was refused.
        let mut h = harness(vec![
            (HistoryRefreshOutcome::NeedsAttention, false, false),
            (HistoryRefreshOutcome::Current, false, false),
        ]);
        let catch_up = h.runner.catch_up_handle();
        assert_eq!(h.attempts.recv().await, Some(RefreshMode::Sweep));
        settle().await;
        catch_up.try_send(()).unwrap();
        settle().await;
        assert_eq!(h.attempts.try_recv(), Ok(RefreshMode::Sweep), "the refused comparison is retried in full");
        settle().await;
        catch_up.try_send(()).unwrap();
        settle().await;
        assert_eq!(h.attempts.try_recv(), Ok(RefreshMode::Tail), "once it succeeded a request reads the tail again");
        h.runner.request_stop();

        // The source failed twice; the request waited out the first retry.
        let mut h = harness(vec![
            (HistoryRefreshOutcome::SourceUnavailable, false, false),
            (HistoryRefreshOutcome::SourceUnavailable, false, false),
            (HistoryRefreshOutcome::Current, false, false),
        ]);
        let catch_up = h.runner.catch_up_handle();
        assert_eq!(h.attempts.recv().await, Some(RefreshMode::Sweep));
        settle().await;
        catch_up.try_send(()).unwrap();
        settle().await;
        assert!(h.attempts.try_recv().is_err(), "a request does not cut the retry wait short");
        advance(PROBE).await;
        assert_eq!(h.attempts.try_recv(), Ok(RefreshMode::Sweep), "the probe saw the recorder answer");
        settle().await;
        assert_eq!(h.attempts.try_recv(), Ok(RefreshMode::Sweep), "the waiting request runs the comparison still owed");
        settle().await;
        assert!(h.attempts.try_recv().is_err());
        h.runner.request_stop();
    }

    #[tokio::test(start_paused = true)]
    async fn an_append_runs_one_tail_attempt_bumps_the_feed_and_leaves_the_sweep_time_alone() {
        let mut h = harness(vec![(HistoryRefreshOutcome::Current, false, false), (HistoryRefreshOutcome::Current, true, false)]);
        let feed = h.runner.change_feed();
        let mut waiter = feed.subscribe(h.vehicle);
        assert_eq!(h.attempts.recv().await, Some(RefreshMode::Sweep));
        settle().await;
        assert_eq!(feed.sequence(h.vehicle), 0, "an attempt that changed nothing publishes nothing");
        advance(Duration::from_secs(100)).await;
        h.script.push(ProbeStep::Verdict(TailVerdict::Tail));
        advance(PROBE).await;
        assert_eq!(h.attempts.try_recv(), Ok(RefreshMode::Tail), "an append reads only the tail");
        assert!(waiter.has_changed().unwrap(), "a waiter wakes");
        assert_eq!(*waiter.borrow_and_update(), 1);
        assert_eq!(feed.sequence(h.vehicle), 1);
        assert!(h.attempts.try_recv().is_err(), "one tail attempt for one change");
        // The sweep is still due 6 h after the first one, not after the tail attempt.
        advance(SWEEP - Duration::from_secs(100) - PROBE - Duration::from_secs(5)).await;
        assert!(h.attempts.try_recv().is_err());
        advance(Duration::from_secs(10)).await;
        assert_eq!(h.attempts.try_recv(), Ok(RefreshMode::Sweep));
        h.runner.request_stop();
    }

    #[tokio::test(start_paused = true)]
    async fn an_edit_or_a_counter_reset_runs_the_full_comparison_at_once() {
        let mut h = harness(vec![(HistoryRefreshOutcome::Current, false, false)]);
        assert_eq!(h.attempts.recv().await, Some(RefreshMode::Sweep));
        settle().await;
        h.script.push(ProbeStep::Verdict(TailVerdict::Sweep));
        advance(PROBE).await;
        assert_eq!(h.attempts.try_recv(), Ok(RefreshMode::Sweep));
        h.runner.request_stop();
    }

    #[tokio::test(start_paused = true)]
    async fn an_edit_nothing_recent_explains_runs_the_full_comparison_at_once() {
        let mut h = harness(vec![
            (HistoryRefreshOutcome::Current, false, false),
            (HistoryRefreshOutcome::Current, false, true),
            (HistoryRefreshOutcome::Current, false, false),
        ]);
        assert_eq!(h.attempts.recv().await, Some(RefreshMode::Sweep));
        settle().await;
        h.script.push(ProbeStep::Verdict(TailVerdict::Recent));
        advance(PROBE).await;
        assert_eq!(h.attempts.try_recv(), Ok(RefreshMode::Recent), "the recent ranges first");
        settle().await;
        assert_eq!(h.attempts.try_recv(), Ok(RefreshMode::Sweep), "then the full comparison, without waiting for a probe");
        assert!(h.attempts.try_recv().is_err());
        h.runner.request_stop();
    }

    #[tokio::test(start_paused = true)]
    async fn counters_that_lag_a_change_just_applied_are_not_an_old_edit() {
        let mut h = harness(vec![
            (HistoryRefreshOutcome::Current, false, false),
            (HistoryRefreshOutcome::Current, true, false),
            (HistoryRefreshOutcome::Current, false, true),
            (HistoryRefreshOutcome::Current, false, true),
        ]);
        assert_eq!(h.attempts.recv().await, Some(RefreshMode::Sweep));
        settle().await;
        // A drive closes; its elevation back-fill follows, and the counters trail it.
        h.script.push(ProbeStep::Verdict(TailVerdict::Tail));
        advance(PROBE).await;
        assert_eq!(h.attempts.try_recv(), Ok(RefreshMode::Tail));
        h.script.push(ProbeStep::Verdict(TailVerdict::Recent));
        advance(PROBE).await;
        assert_eq!(h.attempts.try_recv(), Ok(RefreshMode::Recent));
        settle().await;
        assert!(h.attempts.try_recv().is_err(), "within the grace the unexplained edit is the counters' lag");
        // Long after, the same finding is an older row.
        advance(Duration::from_secs(120)).await;
        h.script.push(ProbeStep::Verdict(TailVerdict::Recent));
        advance(PROBE).await;
        assert_eq!(h.attempts.try_recv(), Ok(RefreshMode::Recent));
        settle().await;
        assert_eq!(h.attempts.try_recv(), Ok(RefreshMode::Sweep));
        h.runner.request_stop();
    }

    #[tokio::test(start_paused = true)]
    async fn a_tail_and_a_sweep_seen_together_run_the_sweep_once() {
        let mut h = harness(vec![(HistoryRefreshOutcome::Current, false, false)]);
        assert_eq!(h.attempts.recv().await, Some(RefreshMode::Sweep));
        settle().await;
        h.script.push(ProbeStep::Verdict(TailVerdict::Tail));
        advance(PROBE).await;
        assert_eq!(h.attempts.try_recv(), Ok(RefreshMode::Tail));
        settle().await;
        h.script.push(ProbeStep::Verdict(TailVerdict::Sweep));
        advance(PROBE).await;
        assert_eq!(h.attempts.try_recv(), Ok(RefreshMode::Sweep));
        assert!(h.attempts.try_recv().is_err());
        h.runner.request_stop();
    }

    #[tokio::test(start_paused = true)]
    async fn a_recorder_that_goes_away_and_comes_back_gets_a_full_comparison_not_a_guess() {
        let mut h = harness(vec![(HistoryRefreshOutcome::Current, false, false)]);
        assert_eq!(h.attempts.recv().await, Some(RefreshMode::Sweep));
        settle().await;
        for _ in 0..4 {
            h.script.push(ProbeStep::Unavailable);
        }
        advance(PROBE * 4).await;
        assert!(h.attempts.try_recv().is_err(), "an unreachable recorder runs nothing");
        // Back, and the first answer carries no verdict (a fresh baseline).
        h.script.push(ProbeStep::Verdict(TailVerdict::Unchanged));
        advance(PROBE).await;
        assert_eq!(h.attempts.try_recv(), Ok(RefreshMode::Sweep), "nothing is known about the gap");
        h.runner.request_stop();
    }

    #[tokio::test(start_paused = true)]
    async fn a_full_comparison_without_a_baseline_is_repeated_once_the_probe_answers() {
        let mut h = harness(vec![(HistoryRefreshOutcome::Current, false, false)]);
        // The probe before the first comparison fails; the comparison, on a
        // connection of its own, succeeds.
        h.script.push(ProbeStep::Unavailable);
        assert_eq!(h.attempts.recv().await, Some(RefreshMode::Sweep));
        settle().await;
        assert!(h.attempts.try_recv().is_err());
        advance(PROBE).await;
        assert_eq!(
            h.attempts.try_recv(),
            Ok(RefreshMode::Sweep),
            "nothing covers the time between the comparison and the first answer"
        );
        // This time the baseline was read: a quiet recorder runs nothing more.
        advance(PROBE * 4).await;
        assert!(h.attempts.try_recv().is_err());
        h.runner.request_stop();
    }

    /// A probe every few seconds restarts the wait for a wake each time. The
    /// Mac's sleep must still be noticed.
    #[tokio::test(start_paused = true)]
    async fn a_mac_that_slept_is_noticed_between_frequent_probes() {
        use std::sync::atomic::AtomicI64;

        let slept_ns = Arc::new(AtomicI64::new(0));
        let sample: SleepSample = {
            let slept_ns = Arc::clone(&slept_ns);
            Box::new(move || {
                let slept = i128::from(slept_ns.load(Ordering::SeqCst));
                (slept, slept)
            })
        };
        let (_wake, wake) = mpsc::channel(1);
        let (_catch_up, catch_up) = mpsc::channel(1);
        let (seen, mut attempts) = mpsc::unbounded_channel();
        let stop = CancellationToken::new();
        let probing = Probing {
            probe: Script::default(),
            interval: Duration::from_secs(5),
            sweep_interval: SWEEP,
            vehicle_id: Uuid::from_u128(7),
            verified: Box::new(|| {}),
        };
        let runner = tokio::spawn(refresh_loop(
            MaintenanceExclusion::default(),
            Signals { wake, catch_up, mac_wake: MacWake::with_sample(Some(sample)) },
            stop.clone(),
            move |_, mode| {
                seen.send(mode).unwrap();
                std::future::ready(HistoryRefreshOutcome::Current)
            },
            Some(probing),
            HistoryChangeFeed::default(),
        ));
        assert_eq!(attempts.recv().await, Some(RefreshMode::Sweep));
        settle().await;
        advance(Duration::from_secs(60)).await;
        assert!(attempts.try_recv().is_err(), "a Mac that stayed awake runs nothing");
        slept_ns.store(3_600_000_000_000, Ordering::SeqCst);
        advance(MAC_WAKE_SAMPLE).await;
        assert_eq!(attempts.try_recv(), Ok(RefreshMode::Sweep), "the wake runs the full comparison");
        stop.cancel();
        runner.await.unwrap();
    }

    #[tokio::test(start_paused = true)]
    async fn a_recorder_back_after_two_failed_attempts_is_picked_up_without_a_wake() {
        let outcomes = vec![
            (HistoryRefreshOutcome::SourceUnavailable, false, false),
            (HistoryRefreshOutcome::SourceUnavailable, false, false),
            (HistoryRefreshOutcome::Current, true, false),
        ];
        let mut h = harness(outcomes);
        for _ in 0..1_000 {
            h.script.push(ProbeStep::Unavailable);
        }
        assert_eq!(h.attempts.recv().await, Some(RefreshMode::Sweep));
        advance(OFFLINE_RETRY).await;
        assert_eq!(h.attempts.try_recv(), Ok(RefreshMode::Sweep));
        // Two failures in a row: without a probe the loop now waits for a wake.
        advance(Duration::from_secs(3600)).await;
        assert!(h.attempts.try_recv().is_err());
        h.script.steps.lock().unwrap().clear();
        advance(PROBE).await;
        assert_eq!(h.attempts.try_recv(), Ok(RefreshMode::Sweep), "the probe saw the recorder answer");
        h.runner.request_stop();
    }

    #[tokio::test(start_paused = true)]
    async fn a_rebuild_that_needs_attention_is_never_probed_around() {
        let mut h = harness(vec![(HistoryRefreshOutcome::NeedsAttention, false, false)]);
        assert_eq!(h.attempts.recv().await, Some(RefreshMode::Sweep));
        settle().await;
        let before = h.script.probes();
        h.script.push(ProbeStep::Verdict(TailVerdict::Tail));
        advance(ATTENTION_RETRY - Duration::from_secs(2)).await;
        assert_eq!(h.script.probes(), before, "no probes while the refresh needs attention");
        assert!(h.attempts.try_recv().is_err());
        advance(Duration::from_secs(4)).await;
        assert_eq!(h.attempts.try_recv(), Ok(RefreshMode::Sweep));
        h.runner.request_stop();
    }

    #[test]
    fn the_change_feed_is_per_vehicle_and_wakes_waiters() {
        let feed = HistoryChangeFeed::default();
        let (a, b) = (Uuid::from_u128(1), Uuid::from_u128(2));
        let mut waiter = feed.subscribe(a);
        assert!(!waiter.has_changed().unwrap());
        assert_eq!(feed.publish(a), 1);
        assert_eq!(feed.publish(a), 2);
        assert_eq!(feed.sequence(b), 0, "another vehicle is untouched");
        assert!(waiter.has_changed().unwrap());
        assert_eq!(*waiter.borrow_and_update(), 2);
        let late = feed.subscribe(a);
        assert_eq!(*late.borrow(), 2, "a late subscriber starts at the current value");
        assert!(!late.has_changed().unwrap());
    }

    #[test]
    fn history_settings_default_to_a_15_second_probe_and_a_six_hour_sweep() {
        let config = crate::config::HistoryConfig::default();
        assert_eq!((config.probe_interval_seconds, config.integrity_sweep_minutes), (15, 360));
        assert!(config.validate().is_ok());
        for (probe, sweep) in [(4, 360), (61, 360), (15, 4), (15, 10_081)] {
            let bad = crate::config::HistoryConfig { probe_interval_seconds: probe, integrity_sweep_minutes: sweep };
            assert!(bad.validate().is_err(), "{probe} {sweep}");
        }
        let parsed: crate::config::HubConfig = toml::from_str(
            "data_dir = \"/tmp/x\"\nbind = \"127.0.0.1:1\"\n[history]\nprobe_interval_seconds = 5\nintegrity_sweep_minutes = 30\n",
        )
        .expect("history section");
        assert_eq!(parsed.history.probe_interval(), Duration::from_secs(5));
        assert_eq!(parsed.history.integrity_sweep_interval(), Duration::from_secs(1800));
    }
}
