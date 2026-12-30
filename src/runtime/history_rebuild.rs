// SPDX-License-Identifier: AGPL-3.0-only

//! The fallback full rebuild of a history-only Hub's published view (H6, P4).
//!
//! The bounded refresh catches a small change up and recognises an unchanged
//! source from its checkpoint alone. When it refuses (history too large, too
//! many changes, no stored basis, its time limit), the owner's only recourse
//! used to be a manual history import. This module schedules that same full
//! pipeline in the background instead: at most once per configured interval,
//! at low CPU and I/O priority, the published view served throughout and
//! replaced atomically only when the rebuild succeeds. A failure keeps the
//! view, names its reason, and backs off until a rebuild succeeds.
//!
//! One rebuild runs at a time because it runs inside the refresh loop's own
//! turn: refusals that arrive while it runs, or inside the interval, coalesce
//! into the single scheduled attempt.

use std::{
    future::Future,
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;

use super::history_refresh::{ATTENTION_RETRY, HistoryRefreshOutcome, HistoryRefreshReason};
use crate::{db::HubStore, source_db_progress::SourceDbMigrationPhase};

pub const MINIMUM_REBUILD_INTERVAL_MINUTES: u64 = 30;
// A refusal should cost at most one normal attention interval by default.
// The quiet period starts at completion, even for a very long rebuild.
pub const DEFAULT_REBUILD_INTERVAL_MINUTES: u64 = MINIMUM_REBUILD_INTERVAL_MINUTES;
pub const MAXIMUM_REBUILD_INTERVAL_MINUTES: u64 = 7 * 24 * 60;
/// How often a running rebuild writes its progress where `status` reads it
/// and logs one line.
pub const PROGRESS_INTERVAL: Duration = Duration::from_secs(15);
/// Progress older than this is not shown as running: the Hub that wrote it
/// stopped without finishing.
const PROGRESS_STALE_MS: i64 = 5 * 60 * 1_000;

const FAILURE_BACKOFF_CAP: Duration = Duration::from_secs(6 * 60 * 60);

/// When and how hard a background rebuild may run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RebuildPolicy {
    pub enabled: bool,
    /// From the end of one rebuild to the start of the next.
    pub interval: Duration,
    /// COPY lanes the rebuild may use.
    pub parallel_copy_lanes: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RebuildResult {
    Succeeded,
    Failed,
    /// The service stopped mid-run, or a first unclean end was found at
    /// start; the next start runs it again at once. A second unclean end in a
    /// row is recorded as `Failed` with `rebuild_crashed` and waits.
    Interrupted,
}

/// Why no rebuild is scheduled although the published view is behind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RebuildWaiting {
    /// The JSON view is ahead of the App's packs, and no App device is paired
    /// to need them.
    NoPairedApp,
}

fn is_zero(count: &u32) -> bool {
    *count == 0
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RebuildProgress {
    pub started_ms: i64,
    pub updated_ms: i64,
    pub phase: Option<SourceDbMigrationPhase>,
    pub completed_rows: u64,
    pub total_rows: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RebuildFinished {
    pub finished_ms: i64,
    pub result: RebuildResult,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<HistoryRefreshReason>,
}

/// What the store keeps of the background rebuild. Progress and pacing only,
/// never history.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HistoryRebuildState {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub running: Option<RebuildProgress>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_attempt_ms: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last: Option<RebuildFinished>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waiting: Option<RebuildWaiting>,
    /// Consecutive starts that found a rebuild still `running` (the process
    /// ended without a stop); any recorded finish resets it.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub unclean_ends: u32,
    /// Failed rebuilds since the last success. A deferral or interruption
    /// does not spend an attempt.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub consecutive_failures: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum HistoryRebuildPhase {
    Rebuilding,
    Deferred,
}

/// `status` reports this inside `historyFreshness` while a rebuild runs or is
/// scheduled. Counts and names only.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryRebuildStatus {
    pub state: HistoryRebuildPhase,
    pub phase: Option<SourceDbMigrationPhase>,
    pub completed_rows: Option<u64>,
    pub total_rows: Option<u64>,
    pub started_ms: Option<i64>,
    pub updated_ms: Option<i64>,
    pub next_attempt_ms: Option<i64>,
    pub waiting_for: Option<RebuildWaiting>,
    pub last_result: Option<RebuildResult>,
    pub last_finished_ms: Option<i64>,
    pub last_reason: Option<HistoryRefreshReason>,
}

impl RebuildPolicy {
    fn retry_interval(self, failures: u32) -> Duration {
        // The first failure waits one interval. Never shorten a longer
        // configured interval, even when the back-off reaches its cap.
        let doublings = failures.saturating_sub(1).min(31);
        self.interval.saturating_mul(1 << doublings).min(FAILURE_BACKOFF_CAP).max(self.interval)
    }
}

impl HistoryRebuildState {
    pub fn status(&self, now_ms: i64) -> Option<HistoryRebuildStatus> {
        let last = |status: &mut HistoryRebuildStatus| {
            status.last_result = self.last.as_ref().map(|last| last.result);
            status.last_finished_ms = self.last.as_ref().map(|last| last.finished_ms);
            status.last_reason = self.last.as_ref().and_then(|last| last.reason);
        };
        let mut status = HistoryRebuildStatus {
            state: HistoryRebuildPhase::Deferred,
            phase: None,
            completed_rows: None,
            total_rows: None,
            started_ms: None,
            updated_ms: None,
            next_attempt_ms: self.next_attempt_ms,
            waiting_for: self.waiting,
            last_result: None,
            last_finished_ms: None,
            last_reason: None,
        };
        if let Some(running) = self
            .running
            .as_ref()
            .filter(|running| now_ms.saturating_sub(running.updated_ms) <= PROGRESS_STALE_MS)
        {
            status.state = HistoryRebuildPhase::Rebuilding;
            status.phase = running.phase;
            status.completed_rows = Some(running.completed_rows);
            status.total_rows = Some(running.total_rows);
            status.started_ms = Some(running.started_ms);
            status.updated_ms = Some(running.updated_ms);
            status.next_attempt_ms = None;
            status.waiting_for = None;
            last(&mut status);
            return Some(status);
        }
        if self.next_attempt_ms.is_none() && self.waiting.is_none() {
            return None;
        }
        last(&mut status);
        Some(status)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RebuildDecision {
    Run,
    Defer { next_attempt_ms: i64 },
}

/// Use the interval including any failure back-off since the last success. An
/// interrupted rebuild, or none yet, runs at once. A clock set back cannot
/// hold a rebuild off for longer than one interval. `no_comparable_basis`
/// (the refusal is that the stored basis cannot be compared with the source)
/// also runs at once after a rebuild that succeeded: that rebuild's basis is
/// the one that no longer matches. A failed rebuild, a crashed one included,
/// still holds it off for the interval.
pub fn decide(
    interval: Duration,
    now_ms: i64,
    last: Option<&RebuildFinished>,
    no_comparable_basis: bool,
) -> RebuildDecision {
    let Some(last) = last.filter(|last| last.result != RebuildResult::Interrupted) else {
        return RebuildDecision::Run;
    };
    // A rebuild that itself ran at once for a missing basis and still left
    // none must not chain into another at once: the interval holds then.
    if no_comparable_basis
        && last.result == RebuildResult::Succeeded
        && !last.reason.is_some_and(HistoryRefreshReason::rebuilds_at_once)
    {
        return RebuildDecision::Run;
    }
    let interval_ms = i64::try_from(interval.as_millis()).unwrap_or(i64::MAX);
    let due = last
        .finished_ms
        .saturating_add(interval_ms)
        .min(now_ms.saturating_add(interval_ms));
    if now_ms >= due {
        RebuildDecision::Run
    } else {
        RebuildDecision::Defer { next_attempt_ms: due }
    }
}

/// How a rebuild that ran ended.
#[derive(Debug)]
pub enum RebuildRun {
    Succeeded,
    Failed(RebuildFailure),
    Interrupted,
}

/// A named failure. `error` is for the log only.
#[derive(Debug)]
pub struct RebuildFailure {
    pub outcome: HistoryRefreshOutcome,
    pub reason: HistoryRefreshReason,
    pub error: String,
}

#[derive(Debug)]
pub enum RebuildOutcome {
    /// The refusal is not one the fallback handles.
    NotRouted,
    /// The owner turned the background rebuild off.
    Disabled,
    /// A rebuild is already running; this refusal coalesced into it.
    Busy,
    /// Not before `next_attempt_ms` (Unix milliseconds).
    Deferred { next_attempt_ms: i64 },
    Succeeded,
    Failed { failure: RebuildFailure, retry_after: Duration },
    Interrupted,
}

/// What the live overlay says about the gap between the JSON read model and
/// the App's sync packs (hub-sync-v1 1.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverlayState {
    /// No live head is bound for the vehicle (the overlay is off, or the
    /// head was never activated): the packs only move with a full rebuild.
    Unavailable,
    /// What is outstanding are appends the overlay publishes as small changed
    /// sets against the current head. No rebuild.
    Serving,
    /// As `Serving` for drives and charges, but rows the overlay does not
    /// carry (software updates, vehicle states, the car, settings) changed
    /// since the head: they reach the App only with a new head. Live steps go
    /// on meanwhile.
    ServingSessions,
    /// The overlay cannot carry what is outstanding: fold the live rows into
    /// a new head. The fold is the rebuild pipeline, rate-limited as ever.
    FoldRequired(FoldCause),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FoldCause {
    /// The journal of the head passed its bound (steps, bytes or live rows):
    /// a client at `live_sequence` 0 would replay too much.
    JournalBound,
    /// A change a live step cannot express: a deletion, an edit of a root
    /// that only the head holds, a root larger than one step.
    UnpublishableChange,
}

/// The least time between two heads that only rows outside the overlay ask for.
/// A car changes its state many times a day, while the head of a long history
/// takes hours to build, holds back the live steps meanwhile and leaves a whole
/// set of packs on disk until its retention ends.
pub const OVERLAY_GAP_INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);

/// How the packs catch up with the JSON read model.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PackCatchUp {
    /// The overlay serves the change; nothing is rebuilt.
    LiveOverlay,
    /// The overlay serves the change to the Apps that negotiate it, but a
    /// paired device reads only the physical head (a 1.3 or 1.4 request):
    /// publish a new head for it with the rate-limited rebuild, as before the
    /// overlay.
    PublishHead,
    /// Every paired App reads the overlay, and only rows it does not carry are
    /// outstanding: publish a new head, at most one per [`OVERLAY_GAP_INTERVAL`].
    PublishHeadDaily,
    /// Fold the live rows into a new head (the full pipeline, once per interval).
    FoldIntoNewHead(FoldCause),
    /// No overlay: the full rebuild brings the packs up, as before.
    FullRebuild,
}

/// `head_readers`: a paired device reads only the physical head.
pub fn pack_catch_up(state: OverlayState, head_readers: bool) -> PackCatchUp {
    match state {
        OverlayState::Serving if head_readers => PackCatchUp::PublishHead,
        OverlayState::Serving => PackCatchUp::LiveOverlay,
        OverlayState::ServingSessions if head_readers => PackCatchUp::PublishHead,
        OverlayState::ServingSessions => PackCatchUp::PublishHeadDaily,
        OverlayState::FoldRequired(cause) => PackCatchUp::FoldIntoNewHead(cause),
        OverlayState::Unavailable => PackCatchUp::FullRebuild,
    }
}

#[derive(Debug)]
pub enum PackCatchUpOutcome {
    /// The live overlay carries the appends: no rebuild was considered.
    Overlay,
    /// A fold or a full rebuild was considered; this is its outcome.
    Rebuild(RebuildOutcome),
}

#[derive(Clone)]
struct SinkState {
    started_ms: i64,
    phase: Option<SourceDbMigrationPhase>,
    completed_rows: u64,
    total_rows: u64,
}

/// What the pipeline reports while it runs. Cheap: a lock and a copy.
#[derive(Clone)]
pub struct RebuildProgressSink(Arc<Mutex<SinkState>>);

impl RebuildProgressSink {
    fn new(started_ms: i64) -> Self {
        Self(Arc::new(Mutex::new(SinkState {
            started_ms,
            phase: None,
            completed_rows: 0,
            total_rows: 0,
        })))
    }

    pub fn update(&self, phase: SourceDbMigrationPhase, completed_rows: u64, total_rows: u64) {
        let mut state = self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if state.phase != Some(phase) {
            tracing::info!(
                phase = phase_name(phase),
                completed_rows,
                total_rows,
                "history rebuild phase"
            );
        }
        state.phase = Some(phase);
        state.completed_rows = completed_rows;
        state.total_rows = total_rows;
    }

    fn snapshot(&self, now_ms: i64) -> RebuildProgress {
        let state = self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
        RebuildProgress {
            started_ms: state.started_ms,
            updated_ms: now_ms,
            phase: state.phase,
            completed_rows: state.completed_rows,
            total_rows: state.total_rows,
        }
    }
}

fn phase_name(phase: SourceDbMigrationPhase) -> &'static str {
    match phase {
        SourceDbMigrationPhase::Counting => "counting",
        SourceDbMigrationPhase::Metadata => "metadata",
        SourceDbMigrationPhase::RelatedPositions => "related_positions",
        SourceDbMigrationPhase::Positions => "positions",
        SourceDbMigrationPhase::Charges => "charges",
        SourceDbMigrationPhase::Finalizing => "finalising",
        SourceDbMigrationPhase::Complete => "complete",
    }
}

struct BusyGuard(Arc<AtomicBool>);

impl BusyGuard {
    fn take(flag: &Arc<AtomicBool>) -> Option<Self> {
        flag.compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .ok()
            .map(|_| Self(Arc::clone(flag)))
    }
}

impl Drop for BusyGuard {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

/// Schedules and records the background rebuilds of one Hub.
#[derive(Clone)]
pub struct HistoryRebuilder {
    store: HubStore,
    policy: RebuildPolicy,
    busy: Arc<AtomicBool>,
    clock: Arc<dyn Fn() -> i64 + Send + Sync>,
}

impl HistoryRebuilder {
    pub fn new(
        store: HubStore,
        policy: RebuildPolicy,
        clock: impl Fn() -> i64 + Send + Sync + 'static,
    ) -> Self {
        Self { store, policy, busy: Arc::default(), clock: Arc::new(clock) }
    }

    pub fn policy(&self) -> RebuildPolicy {
        self.policy
    }

    /// A rebuild this Hub left running when it stopped did not finish: record
    /// it so `status` stops showing it. A clean stop is recorded by the run
    /// itself, so a record still `running` here is an unclean end (a kill, an
    /// out-of-memory exit, a power loss). The first resumes at once; from the
    /// second in a row the failure back-off applies and the reason is
    /// `rebuild_crashed`, so a rebuild that kills its process cannot restart
    /// itself in a loop.
    pub fn recover_after_restart(&self) {
        let now = (self.clock)();
        let mut unclean = None;
        let result = self.store.update_history_rebuild_state(|state| {
            if state.running.take().is_none() {
                return;
            }
            state.unclean_ends = state.unclean_ends.saturating_add(1);
            unclean = Some(state.unclean_ends);
            state.last = Some(if state.unclean_ends >= 2 {
                state.consecutive_failures = state.consecutive_failures.saturating_add(1);
                let wait = self.policy.retry_interval(state.consecutive_failures);
                let wait_ms = i64::try_from(wait.as_millis()).unwrap_or(i64::MAX);
                state.next_attempt_ms = Some(now.saturating_add(wait_ms));
                RebuildFinished {
                    finished_ms: now,
                    result: RebuildResult::Failed,
                    reason: Some(HistoryRefreshReason::RebuildCrashed),
                }
            } else {
                RebuildFinished { finished_ms: now, result: RebuildResult::Interrupted, reason: None }
            });
        });
        match (result, unclean) {
            (Err(_), _) => tracing::warn!("could not read the history rebuild record"),
            (Ok(()), Some(count)) if count < 2 => {
                tracing::warn!(unclean_ends = count, "a history rebuild ended without a stop; it resumes at once");
            }
            (Ok(()), Some(count)) => tracing::warn!(
                unclean_ends = count,
                reason = HistoryRefreshReason::RebuildCrashed.as_str(),
                "history rebuilds ended without a stop in a row; the next waits for the interval"
            ),
            (Ok(()), None) => {}
        }
    }

    /// The history is current again: no rebuild is waiting.
    pub fn note_current(&self) {
        // Nothing needs the interrupted rebuild any more: a later crash is a
        // first one, not the second in a row.
        self.clear_schedule(true);
    }

    fn clear_schedule(&self, forget_unclean_ends: bool) {
        if self
            .store
            .history_rebuild_state()
            .is_ok_and(|state| {
                state.next_attempt_ms.is_some()
                    || state.waiting.is_some()
                    || (forget_unclean_ends && state.unclean_ends != 0)
            })
            && self
                .store
                .update_history_rebuild_state(|state| {
                    state.next_attempt_ms = None;
                    state.waiting = None;
                    if forget_unclean_ends {
                        state.unclean_ends = 0;
                    }
                })
                .is_err()
        {
            tracing::warn!("could not clear the history rebuild schedule");
        }
    }

    /// The JSON read model is ahead of the App's packs. With the live overlay
    /// serving, appends reach the App as changed sets and no rebuild starts;
    /// only a fold (the journal past its bound, a change a step cannot
    /// carry), a paired device that reads only the physical head
    /// (`head_readers`) or a Hub without the overlay goes through `consider`,
    /// so the rate limit, the crash back-off and the stop token apply to it as
    /// ever. Changed rows the overlay does not carry
    /// ([`OverlayState::ServingSessions`]) do too, once per
    /// [`OVERLAY_GAP_INTERVAL`].
    pub async fn catch_up_sync_packs<Rebuild, Work>(
        &self,
        overlay: OverlayState,
        head_readers: bool,
        stop: &CancellationToken,
        rebuild: Rebuild,
    ) -> PackCatchUpOutcome
    where
        Rebuild: FnOnce(RebuildProgressSink, CancellationToken) -> Work,
        Work: Future<Output = RebuildRun> + Send,
    {
        match pack_catch_up(overlay, head_readers) {
            PackCatchUp::LiveOverlay => {
                // The packs are still behind: a device that reads only the
                // head may ask for the rebuild again, and it is known only
                // from its first request after a restart. Keep the crash
                // count until a rebuild ends by its own account.
                self.clear_schedule(false);
                PackCatchUpOutcome::Overlay
            }
            PackCatchUp::PublishHeadDaily => PackCatchUpOutcome::Rebuild(
                self.consider_after(HistoryRefreshReason::SyncPacksBehind, OVERLAY_GAP_INTERVAL, stop, rebuild).await,
            ),
            PackCatchUp::PublishHead | PackCatchUp::FoldIntoNewHead(_) | PackCatchUp::FullRebuild => PackCatchUpOutcome::Rebuild(
                self.consider(HistoryRefreshReason::SyncPacksBehind, stop, rebuild).await,
            ),
        }
    }

    /// The published view is behind but no rebuild is wanted yet: `status`
    /// says why.
    pub fn note_waiting(&self, waiting: RebuildWaiting) {
        if self.store.history_rebuild_state().is_ok_and(|state| state.waiting == Some(waiting)) {
            return;
        }
        if self
            .store
            .update_history_rebuild_state(|state| {
                state.waiting = Some(waiting);
                state.next_attempt_ms = None;
            })
            .is_err()
        {
            tracing::warn!("could not record why the history rebuild waits");
        }
    }

    /// A refresh ended with `refusal`. Rebuild now, or say when. `rebuild` gets
    /// the progress sink and a token that stops it; it must keep the published
    /// view untouched until it succeeds.
    pub async fn consider<Rebuild, Work>(
        &self,
        refusal: HistoryRefreshReason,
        stop: &CancellationToken,
        rebuild: Rebuild,
    ) -> RebuildOutcome
    where
        Rebuild: FnOnce(RebuildProgressSink, CancellationToken) -> Work,
        Work: Future<Output = RebuildRun> + Send,
    {
        self.consider_after(refusal, Duration::ZERO, stop, rebuild).await
    }

    /// [`Self::consider`], with at least `since_success` between the last
    /// rebuild that succeeded and this one. A failed one keeps its back-off.
    async fn consider_after<Rebuild, Work>(
        &self,
        refusal: HistoryRefreshReason,
        since_success: Duration,
        stop: &CancellationToken,
        rebuild: Rebuild,
    ) -> RebuildOutcome
    where
        Rebuild: FnOnce(RebuildProgressSink, CancellationToken) -> Work,
        Work: Future<Output = RebuildRun> + Send,
    {
        if !refusal.routes_to_full_rebuild() {
            return RebuildOutcome::NotRouted;
        }
        if !self.policy.enabled {
            return RebuildOutcome::Disabled;
        }
        let now = (self.clock)();
        let interval_ms = i64::try_from(self.policy.interval.as_millis()).unwrap_or(i64::MAX);
        let state = match self.store.history_rebuild_state() {
            Ok(state) => state,
            Err(error) => {
                // A record this version cannot parse (a newer Hub wrote it) is
                // "ran now", not "never ran": defer by one interval. The
                // replacement keeps only that fact. Any other read error (a
                // busy or failing store) says nothing about the record: write
                // nothing and try again at the normal attention retry.
                let unparseable = matches!(error, crate::db::StoreError::ImportGenerationConflict);
                let wait_ms = if unparseable {
                    interval_ms
                } else {
                    i64::try_from(ATTENTION_RETRY.as_millis()).unwrap_or(i64::MAX)
                };
                let next_attempt_ms = now.saturating_add(wait_ms);
                tracing::warn!(
                    next_attempt_ms,
                    unparseable,
                    "could not read the history rebuild record; deferring"
                );
                if unparseable
                    && self
                        .store
                        .update_history_rebuild_state(|state| {
                            *state = HistoryRebuildState {
                                next_attempt_ms: Some(next_attempt_ms),
                                last: Some(RebuildFinished {
                                    finished_ms: now,
                                    result: RebuildResult::Failed,
                                    reason: None,
                                }),
                                ..HistoryRebuildState::default()
                            };
                        })
                        .is_err()
                {
                    tracing::warn!("could not replace the unreadable history rebuild record");
                }
                return RebuildOutcome::Deferred { next_attempt_ms };
            }
        };
        let mut interval = self.policy.retry_interval(state.consecutive_failures);
        if state.last.as_ref().is_some_and(|last| last.result == RebuildResult::Succeeded) {
            interval = interval.max(since_success);
        }
        if let RebuildDecision::Defer { next_attempt_ms } =
            decide(interval, now, state.last.as_ref(), refusal.rebuilds_at_once())
        {
            if (state.next_attempt_ms != Some(next_attempt_ms) || state.waiting.is_some())
                && self
                    .store
                    .update_history_rebuild_state(|state| {
                        state.next_attempt_ms = Some(next_attempt_ms);
                        state.waiting = None;
                    })
                    .is_err()
            {
                tracing::warn!("could not record the next history rebuild time");
            }
            return RebuildOutcome::Deferred { next_attempt_ms };
        }
        let Some(_busy) = BusyGuard::take(&self.busy) else {
            return RebuildOutcome::Busy;
        };
        let sink = RebuildProgressSink::new(now);
        if self
            .store
            .update_history_rebuild_state(|state| {
                state.running = Some(sink.snapshot(now));
                state.next_attempt_ms = None;
                state.waiting = None;
            })
            .is_err()
        {
            tracing::warn!("could not record the history rebuild start");
        }
        tracing::info!(
            refusal = refusal.as_str(),
            at_once = refusal.rebuilds_at_once(),
            interval_minutes = self.policy.interval.as_secs() / 60,
            "history rebuild started; the published history stays served until it succeeds"
        );
        let started = std::time::Instant::now();
        let run = {
            let work = rebuild(sink.clone(), stop.child_token());
            tokio::pin!(work);
            let mut ticker = tokio::time::interval_at(
                tokio::time::Instant::now() + PROGRESS_INTERVAL,
                PROGRESS_INTERVAL,
            );
            loop {
                tokio::select! {
                    run = &mut work => break run,
                    _ = ticker.tick() => self.persist_progress(&sink, started),
                }
            }
        };
        // A run that ends without a result after it was told to stop was
        // stopped: the import names that as an error of its own.
        let run = match run {
            RebuildRun::Failed(_) if stop.is_cancelled() => {
                tracing::info!("the stopped history rebuild ended");
                RebuildRun::Interrupted
            }
            run => run,
        };
        let finished_ms = (self.clock)();
        let failures = match &run {
            RebuildRun::Succeeded => 0,
            RebuildRun::Failed(_) => state.consecutive_failures.saturating_add(1),
            RebuildRun::Interrupted => state.consecutive_failures,
        };
        let retry_after = self.policy.retry_interval(failures);
        let (result, reason, next) = match &run {
            // A success keeps the at-once cause it ran for, so `decide` can
            // tell a chain of at-once rebuilds from a first one.
            RebuildRun::Succeeded => {
                (RebuildResult::Succeeded, refusal.rebuilds_at_once().then_some(refusal), None)
            }
            RebuildRun::Failed(failure) => (
                RebuildResult::Failed,
                Some(failure.reason),
                Some(finished_ms.saturating_add(i64::try_from(retry_after.as_millis()).unwrap_or(i64::MAX))),
            ),
            RebuildRun::Interrupted => (RebuildResult::Interrupted, None, None),
        };
        if self
            .store
            .update_history_rebuild_state(|state| {
                state.running = None;
                state.last = Some(RebuildFinished { finished_ms, result, reason });
                state.next_attempt_ms = next;
                state.consecutive_failures = failures;
                // It ended by its own account (success, failure or a stop):
                // not an unclean end.
                state.unclean_ends = 0;
            })
            .is_err()
        {
            tracing::warn!("could not record the history rebuild result");
        }
        let elapsed_s = started.elapsed().as_secs();
        match run {
            RebuildRun::Succeeded => {
                tracing::info!(elapsed_s, "history rebuild finished; the new history is published");
                RebuildOutcome::Succeeded
            }
            RebuildRun::Failed(failure) => {
                tracing::warn!(
                    reason = failure.reason.as_str(),
                    elapsed_s,
                    next_attempt_ms = next,
                    "history rebuild failed; the previous history stays published"
                );
                RebuildOutcome::Failed { failure, retry_after }
            }
            RebuildRun::Interrupted => {
                tracing::info!(elapsed_s, "history rebuild interrupted; the previous history stays published and it resumes at the next start");
                RebuildOutcome::Interrupted
            }
        }
    }

    fn persist_progress(&self, sink: &RebuildProgressSink, started: std::time::Instant) {
        let now = (self.clock)();
        let progress = sink.snapshot(now);
        tracing::info!(
            phase = progress.phase.map_or("starting", phase_name),
            completed_rows = progress.completed_rows,
            total_rows = progress.total_rows,
            elapsed_s = started.elapsed().as_secs(),
            "history rebuild progress"
        );
        // Best effort: a busy catalogue must not slow the rebuild.
        let _ = self.store.update_history_rebuild_state(|state| {
            if state.running.is_some() {
                state.running = Some(progress);
            }
        });
    }
}

/// What the free-space preflight sizes a rebuild from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RebuildSizing {
    /// Source rows (the car's positions and charge samples): the larger of
    /// the live source's count and the stored checkpoint's.
    SourceRows(u64),
    /// The data directory's current bytes, when neither counts rows.
    Footprint(u64),
}

impl RebuildSizing {
    /// The larger of the live source's rows, read at the start, and the
    /// stored checkpoint's: a checkpoint lags the source it was taken from,
    /// so on its own it under-sizes a source that has grown since. The data
    /// directory's footprint only when neither is known.
    pub fn from_counts(
        live_rows: Option<u64>,
        checkpoint_rows: Option<u64>,
        footprint: impl FnOnce() -> u64,
    ) -> Self {
        match live_rows.max(checkpoint_rows) {
            Some(rows) => Self::SourceRows(rows),
            None => Self::Footprint(footprint()),
        }
    }

    fn pipeline_bytes(self) -> u64 {
        match self {
            Self::SourceRows(rows) => rows.saturating_mul(REBUILD_BYTES_PER_SOURCE_ROW),
            Self::Footprint(bytes) => bytes.saturating_mul(REBUILD_FOOTPRINT_MULTIPLE),
        }
    }

    /// What the run still holds when the snapshot is admitted. From a
    /// footprint, the whole pipeline estimate.
    fn held_at_snapshot_bytes(self) -> u64 {
        match self {
            Self::SourceRows(rows) => rows.saturating_mul(HELD_AT_SNAPSHOT_BYTES_PER_SOURCE_ROW),
            Self::Footprint(_) => self.pipeline_bytes(),
        }
    }

    /// The staged physical source the snapshot is built from. From a
    /// footprint, the whole pipeline estimate, of which the stage is a part.
    fn stage_bytes(self) -> u64 {
        match self {
            Self::SourceRows(rows) => rows.saturating_mul(PHYSICAL_STAGE_BYTES_PER_SOURCE_ROW),
            Self::Footprint(_) => self.pipeline_bytes(),
        }
    }
}

/// Bytes the rebuild pipeline itself writes to the data volume per source
/// row at its peak: the staged source, the projection state, the new packs
/// and the catalogue rows beside the published history. Measured 9.36 GB at
/// its peak for 3,913,566 rows (2,392 bytes a row, 8 and 9 December 2026,
/// scenario B); this is 7% over that.
pub const REBUILD_BYTES_PER_SOURCE_ROW: u64 = 2_560;

/// The same peak as a multiple of the published data directory, measured on
/// the same run (0.45 GB published, 9.36 GB peak), rounded up.
pub const REBUILD_FOOTPRINT_MULTIPLE: u64 = 24;

/// Bytes the run still holds on the data volume per source row when the
/// projection full snapshot is admitted. A rebuild of 12,639,700 source rows
/// (December 2026) found 42,492,440,576 bytes free at its start and
/// 30,484,037,632 at the admission: 12.0 GB held, 950 bytes a row. This is
/// 11% over that.
pub const HELD_AT_SNAPSHOT_BYTES_PER_SOURCE_ROW: u64 = 1_056;

/// Bytes the staged physical source takes per source row, the measure the
/// projection full snapshot's admission follows. The staging directory held
/// 9.7 GB at the finalising start of the same 12,639,700 row rebuild (767
/// bytes a row); this is 10.5% over that.
pub const PHYSICAL_STAGE_BYTES_PER_SOURCE_ROW: u64 = 848;

/// What a rebuild must find free on the data volume before it starts, in
/// its parts. The pipeline peaks while it stages; by the projection full
/// snapshot it holds less, but the snapshot's admission then reserves its
/// own room on top of what is held. The run needs the larger of the two,
/// with the floor once, or a run that passes the start fails hours later.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RebuildSpaceNeed {
    /// The pipeline's own peak writes (staging, projection state, packs).
    pub pipeline_bytes: u64,
    /// What the run still holds when the snapshot is admitted.
    pub held_at_snapshot_bytes: u64,
    /// What the projection full snapshot's admission reserves, without the
    /// floor.
    pub snapshot_bytes: u64,
    /// The import's free-space floor, counted once.
    pub minimum_free_bytes: u64,
}

impl RebuildSpaceNeed {
    /// What the run needs at the snapshot: what it holds plus the admission.
    pub fn at_snapshot_bytes(self) -> u64 {
        self.held_at_snapshot_bytes.saturating_add(self.snapshot_bytes)
    }

    pub fn required_bytes(self) -> u64 {
        self.pipeline_bytes
            .max(self.at_snapshot_bytes())
            .saturating_add(self.minimum_free_bytes)
    }
}

/// The schema-2.2 projection full snapshot's admission without the floor,
/// as the pack writer computes it (`ensure_full_snapshot_capacity_for_capture`)
/// for a capture bound of `capture_bytes`: twice the capture, capped at the
/// protocol's pack ceiling, plus one SQLite and one compressed pack in
/// flight. The publication passes the bytes its sealed stage really holds
/// (`SourceDbStage::snapshot_capture_bytes`); the start passes its estimate
/// of that stage.
pub fn projection_snapshot_admission_bytes(capture_bytes: u64) -> u64 {
    let limits = crate::protocol::ProtocolLimits::hub_sync_v1_1_3_schema_2_2();
    let ceiling = u64::try_from(limits.max_chunks)
        .unwrap_or(u64::MAX)
        .saturating_mul(limits.max_compressed_pack_bytes);
    ceiling
        .min(capture_bytes.saturating_mul(2))
        .saturating_add(limits.max_uncompressed_pack_bytes.saturating_mul(2))
}

/// The peak a rebuild needs free at its start: the larger of the pipeline's
/// own peak and what it holds at the projection full snapshot plus that
/// snapshot's admission for the stage it will hold, all sized from the
/// source, with the import's floor once. Staging cannot be released before
/// the snapshot: the snapshot is built from the staged physical source.
///
/// The stage estimate is not bounded by today's stage cap: a run that
/// resumes builds its snapshot from a stage saved under its own run's cap,
/// and the writer bounds the stage by that cap. The protocol ceiling bounds
/// the admission either way.
pub fn rebuild_space_need(sizing: RebuildSizing, minimum_free_bytes: u64) -> RebuildSpaceNeed {
    RebuildSpaceNeed {
        pipeline_bytes: sizing.pipeline_bytes(),
        held_at_snapshot_bytes: sizing.held_at_snapshot_bytes(),
        snapshot_bytes: projection_snapshot_admission_bytes(sizing.stage_bytes()),
        minimum_free_bytes,
    }
}

/// The start check of a rebuild and of an import: the volume holding
/// `data_dir` has `required_bytes` free. Returns the free bytes found
/// (`u64::MAX` when they cannot be read, which refuses nothing), or as the
/// error the free bytes that are too few.
pub fn check_start_room(
    probe: impl FnOnce(&Path) -> Option<u64>,
    data_dir: &Path,
    required_bytes: u64,
) -> Result<u64, u64> {
    match probe(data_dir) {
        Some(available) if available < required_bytes => Err(available),
        available => Ok(available.unwrap_or(u64::MAX)),
    }
}

/// A rebuild refused at its start for want of room. Kept for the log and
/// the failure text only: the stored rebuild record stays in the shape an
/// earlier Hub reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RebuildSpaceRefusal {
    pub sizing: RebuildSizing,
    pub need: RebuildSpaceNeed,
    pub available_bytes: u64,
}

impl RebuildSpaceRefusal {
    /// The log and failure text, naming every figure.
    pub fn message(&self) -> String {
        format!(
            "the rebuild needs {} bytes free on the data volume (the larger of {} for its staging peak and {} held at the projection full snapshot plus {} for its admission, with the free-space floor) and {} are available",
            self.need.required_bytes(),
            self.need.pipeline_bytes,
            self.need.held_at_snapshot_bytes,
            self.need.snapshot_bytes,
            self.available_bytes
        )
    }
}

/// The room a rebuild found at its start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RebuildStartRoom {
    pub sizing: RebuildSizing,
    pub need: RebuildSpaceNeed,
    /// `u64::MAX` when the volume's free space could not be read.
    pub available_bytes: u64,
}

/// The rebuild's start check, then `run` only if it passes, as the service
/// runs a rebuild. The check is sized from the larger of `live_rows` (the
/// source's rows read just before) and the published history's stored
/// checkpoint, else the data directory's footprint. It refuses, naming every
/// figure in the log and the failure text, unless the volume holding
/// `data_dir` has the whole peak free; a volume whose free space cannot be
/// read is not refused. A rebuild stopped while its rows were read is
/// interrupted, not checked.
pub async fn run_after_start_preflight<Run, Fut>(
    store: HubStore,
    vehicle_id: uuid::Uuid,
    data_dir: std::path::PathBuf,
    live_rows: LiveSourceRows,
    minimum_free_bytes: u64,
    run: Run,
) -> RebuildRun
where
    Run: FnOnce() -> Fut,
    Fut: Future<Output = RebuildRun>,
{
    run_after_start_preflight_with(available_bytes, store, vehicle_id, data_dir, live_rows, minimum_free_bytes, run)
        .await
}

async fn run_after_start_preflight_with<Probe, Run, Fut>(
    probe: Probe,
    store: HubStore,
    vehicle_id: uuid::Uuid,
    data_dir: std::path::PathBuf,
    live_rows: LiveSourceRows,
    minimum_free_bytes: u64,
    run: Run,
) -> RebuildRun
where
    Probe: FnOnce(&Path) -> Option<u64> + Send + 'static,
    Run: FnOnce() -> Fut,
    Fut: Future<Output = RebuildRun>,
{
    let attention = |reason, error: String| {
        RebuildRun::Failed(RebuildFailure { outcome: HistoryRefreshOutcome::NeedsAttention, reason, error })
    };
    let live_rows = match live_rows {
        LiveSourceRows::Stopped => return RebuildRun::Interrupted,
        rows => rows.rows(),
    };
    let checked = tokio::task::spawn_blocking(move || {
        rebuild_start_preflight(probe, &store, vehicle_id, &data_dir, live_rows, minimum_free_bytes)
    })
    .await;
    match checked {
        Ok(Ok(room)) => tracing::info!(
            sizing = ?room.sizing,
            required_free_bytes = room.need.required_bytes(),
            pipeline_bytes = room.need.pipeline_bytes,
            held_at_snapshot_bytes = room.need.held_at_snapshot_bytes,
            snapshot_bytes = room.need.snapshot_bytes,
            available_free_bytes = room.available_bytes,
            "history rebuild free-space preflight passed"
        ),
        Ok(Err(refusal)) => {
            tracing::warn!(
                sizing = ?refusal.sizing,
                required_free_bytes = refusal.need.required_bytes(),
                pipeline_bytes = refusal.need.pipeline_bytes,
                held_at_snapshot_bytes = refusal.need.held_at_snapshot_bytes,
                snapshot_bytes = refusal.need.snapshot_bytes,
                available_free_bytes = refusal.available_bytes,
                "history rebuild refused at start: not enough free space for its peak"
            );
            return attention(HistoryRefreshReason::InsufficientFreeSpace, refusal.message());
        }
        Err(_) => return attention(HistoryRefreshReason::ImportFailed, "free-space preflight stopped".to_owned()),
    }
    run().await
}

fn rebuild_start_preflight(
    probe: impl FnOnce(&Path) -> Option<u64>,
    store: &HubStore,
    vehicle_id: uuid::Uuid,
    data_dir: &Path,
    live_rows: Option<u64>,
    minimum_free_bytes: u64,
) -> Result<RebuildStartRoom, RebuildSpaceRefusal> {
    let checkpoint_rows = store.history_rebuild_source_rows(vehicle_id).ok().flatten();
    let sizing = RebuildSizing::from_counts(live_rows, checkpoint_rows, || footprint_bytes(data_dir));
    let need = rebuild_space_need(sizing, minimum_free_bytes);
    match check_start_room(probe, data_dir, need.required_bytes()) {
        Ok(available_bytes) => Ok(RebuildStartRoom { sizing, need, available_bytes }),
        Err(available_bytes) => Err(RebuildSpaceRefusal { sizing, need, available_bytes }),
    }
}

/// The selected car's source rows as the start check read them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LiveSourceRows {
    /// Counted exactly (positions and charge samples, the checkpoint's
    /// measure).
    Counted(u64),
    /// The count did not finish in time; PostgreSQL's catalogue estimate of
    /// the same two tables (every car's rows, so never under the car's).
    Estimated(u64),
    /// The source answered neither; the start falls back to the checkpoint.
    Unknown,
    /// The rebuild was stopped while the rows were read.
    Stopped,
}

impl LiveSourceRows {
    pub fn rows(self) -> Option<u64> {
        match self {
            Self::Counted(rows) | Self::Estimated(rows) => Some(rows),
            Self::Unknown | Self::Stopped => None,
        }
    }
}

/// Server-side limit of the exact count. A count that takes longer leaves
/// the catalogue estimate read just before it.
pub const LIVE_COUNT_STATEMENT_TIMEOUT: Duration = Duration::from_secs(20);
/// The whole read, connection included, ends within this.
pub const LIVE_COUNT_BUDGET: Duration = Duration::from_secs(60);
const LIVE_COUNT_REPLY_GRACE: Duration = Duration::from_secs(2);

/// PostgreSQL's own estimate of the two counted tables, from the catalogue:
/// no table scan. `reltuples` is negative before a table's first analyse.
const LIVE_SOURCE_ROWS_ESTIMATE_SQL: &str = "SELECT \
     (SELECT reltuples::bigint FROM pg_catalog.pg_class WHERE oid = pg_catalog.to_regclass('public.positions')) AS positions, \
     (SELECT reltuples::bigint FROM pg_catalog.pg_class WHERE oid = pg_catalog.to_regclass('public.charges')) AS charges";

/// The car's source rows as the stored checkpoint counts them (positions
/// and charge samples). `car_id` is a validated `i16`, so it is written in.
fn live_source_rows_sql(car_id: i16) -> String {
    format!(
        "SELECT \
         (SELECT COUNT(*) FROM \"public\".\"positions\" WHERE \"car_id\" = {car_id}) \
         + (SELECT COUNT(*) FROM \"public\".\"charges\" AS \"charge\" \
            JOIN \"public\".\"charging_processes\" AS \"process\" \
              ON \"process\".\"id\" = \"charge\".\"charging_process_id\" \
            WHERE \"process\".\"car_id\" = {car_id}) AS \"rows\""
    )
}

/// Read the selected car's source rows for the start check, in one
/// read-only transaction: the catalogue estimate, then the exact count under
/// a short statement timeout. The read stops at once when `stop` is
/// cancelled (a backup or shutdown waiting on the rebuild), ends within
/// [`LIVE_COUNT_BUDGET`], and returns the estimate when the count does not
/// finish.
pub async fn read_live_source_rows(
    source: &crate::source_db_connection::ReadOnlySource,
    password: &crate::credentials::SourceDbPassword,
    selected_car_id: i64,
    limits: crate::source_db_reader::SourceDbReadLimits,
    stop: &CancellationToken,
) -> LiveSourceRows {
    read_live_source_rows_within(
        source,
        password,
        selected_car_id,
        limits,
        stop,
        LIVE_COUNT_STATEMENT_TIMEOUT,
        LIVE_COUNT_BUDGET,
    )
    .await
}

/// [`read_live_source_rows`] for an import run by hand. Nothing waits on it,
/// so the exact count has the import's own statement limit instead of the
/// service's short one.
pub async fn read_import_source_rows(
    source: &crate::source_db_connection::ReadOnlySource,
    password: &crate::credentials::SourceDbPassword,
    selected_car_id: i64,
    limits: crate::source_db_reader::SourceDbReadLimits,
) -> LiveSourceRows {
    read_live_source_rows_within(
        source,
        password,
        selected_car_id,
        limits,
        &CancellationToken::new(),
        limits.copy_statement_timeout,
        limits.copy_statement_timeout.saturating_add(LIVE_COUNT_BUDGET),
    )
    .await
}

async fn read_live_source_rows_within(
    source: &crate::source_db_connection::ReadOnlySource,
    password: &crate::credentials::SourceDbPassword,
    selected_car_id: i64,
    limits: crate::source_db_reader::SourceDbReadLimits,
    stop: &CancellationToken,
    statement_timeout: Duration,
    budget: Duration,
) -> LiveSourceRows {
    use crate::source_db_reader::{
        SourceConnectionKind, SourceDbReaderError, SourceDbSnapshotSession, connect_source_for,
        within_source_reply_deadline,
    };
    let Some(car_id) = i16::try_from(selected_car_id).ok().filter(|id| *id > 0) else {
        return LiveSourceRows::Unknown;
    };
    let mut estimate = None;
    let mut session = None;
    let read = async {
        let mut connect_limits = limits;
        connect_limits.connect_timeout = limits.connect_timeout.min(budget);
        let (client, task) = connect_source_for(source, password, connect_limits, SourceConnectionKind::Reader).await?;
        let client = &session.insert(SourceDbSnapshotSession::new(client, task)).client();
        let reply = statement_timeout.saturating_add(LIVE_COUNT_REPLY_GRACE);
        for sql in source.session_sql() {
            within_source_reply_deadline(reply, client.batch_execute(sql)).await?;
        }
        let limit = format!("SET LOCAL statement_timeout = '{}ms'", statement_timeout.as_millis().max(1));
        within_source_reply_deadline(reply, client.batch_execute(&limit)).await?;
        let estimated = within_source_reply_deadline(reply, client.simple_query(LIVE_SOURCE_ROWS_ESTIMATE_SQL)).await?;
        estimate = simple_row(&estimated).and_then(|row| {
            let table = |name| row.get(name).and_then(|value| value.parse::<i64>().ok()).filter(|rows| *rows >= 0);
            Some(u64::try_from(table("positions")?.saturating_add(table("charges")?)).unwrap_or(0))
        });
        let counted = within_source_reply_deadline(reply, client.simple_query(&live_source_rows_sql(car_id))).await?;
        simple_row(&counted)
            .and_then(|row| row.get("rows")?.parse::<u64>().ok())
            .ok_or(SourceDbReaderError::InvalidSourceCount { column: "rows", count: -1 })
    };
    let counted = tokio::select! {
        biased;
        () = stop.cancelled() => return LiveSourceRows::Stopped,
        read = tokio::time::timeout(budget, read) => read,
    };
    // A read that failed may have left the source mid-statement: its session
    // is dropped (the connection closes and the server ends the statement),
    // not rolled back over a peer that may not answer.
    if let Some(session) = session.filter(|_| matches!(counted, Ok(Ok(_)))) {
        tokio::select! {
            biased;
            () = stop.cancelled() => return LiveSourceRows::Stopped,
            _ = session.finish() => {}
        }
    }
    let reason = match counted {
        Ok(Ok(rows)) => return LiveSourceRows::Counted(rows),
        Ok(Err(_)) => "source_read_failed",
        Err(_) => "timeout",
    };
    match estimate {
        Some(rows) => {
            tracing::warn!(reason, rows, "source rows taken from the catalogue estimate: the exact count did not finish");
            LiveSourceRows::Estimated(rows)
        }
        None => {
            tracing::warn!(reason, "could not read the source's rows for the free-space check");
            LiveSourceRows::Unknown
        }
    }
}

fn simple_row(messages: &[tokio_postgres::SimpleQueryMessage]) -> Option<&tokio_postgres::SimpleQueryRow> {
    messages.iter().find_map(|message| match message {
        tokio_postgres::SimpleQueryMessage::Row(row) => Some(row),
        _ => None,
    })
}

/// Bytes of the regular files under `directory`; unreadable entries count as
/// nothing. Symbolic links are not followed.
pub fn footprint_bytes(directory: &Path) -> u64 {
    let mut total = 0_u64;
    let mut pending = vec![directory.to_path_buf()];
    while let Some(next) = pending.pop() {
        let Ok(entries) = std::fs::read_dir(&next) else { continue };
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else { continue };
            if kind.is_dir() {
                pending.push(entry.path());
            } else if kind.is_file() {
                total = total.saturating_add(entry.metadata().map_or(0, |meta| meta.len()));
            }
        }
    }
    total
}

/// Free bytes on the volume holding `path`.
pub fn available_bytes(path: &Path) -> Option<u64> {
    let stats = rustix::fs::statvfs(path).ok()?;
    stats.f_bavail.checked_mul(stats.f_frsize)
}

/// What lowering the rebuild's priority managed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PriorityReport {
    /// Nice value 19 on the thread (Linux).
    pub cpu_lowered: bool,
    /// I/O class best-effort, lowest level, on the thread (Linux `ionice`).
    pub io_lowered: bool,
}

/// Lower the calling thread's CPU and I/O priority. On Linux, nice and I/O
/// priority belong to the thread and a new thread starts with its creator's,
/// so everything the rebuild then runs on its own runtime inherits both.
/// Other platforms have no per-thread equivalent and are left alone.
#[cfg(target_os = "linux")]
pub fn lower_current_thread_priority() -> PriorityReport {
    let cpu_lowered = rustix::process::setpriority_process(None, 19).is_ok();
    let io_lowered = std::fs::read_link("/proc/thread-self")
        .ok()
        .and_then(|link| link.file_name().map(|name| name.to_string_lossy().into_owned()))
        .is_some_and(|thread| {
            std::process::Command::new("ionice")
                .args(["-c", "2", "-n", "7", "-p", &thread])
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()
                .is_ok_and(|status| status.success())
        });
    PriorityReport { cpu_lowered, io_lowered }
}

#[cfg(not(target_os = "linux"))]
pub fn lower_current_thread_priority() -> PriorityReport {
    PriorityReport::default()
}

#[derive(Debug, PartialEq, Eq)]
pub enum LowPriorityRun<T> {
    Done(T),
    /// The stop token ended it before it finished.
    Stopped,
    /// The thread or its runtime could not run the work.
    Lost,
}

/// How long a stopping process waits for work that computes on, and for
/// blocking work that is left when a run ends.
const STOP_GRACE: Duration = Duration::from_secs(5);

/// Run `work` on its own thread and small runtime, at low priority, and wait
/// for it. The serving runtime keeps its threads; the work cannot take more
/// than two workers. `stop` aborts the work at its next await, and the result
/// comes back once the work has really ended: whoever asked it to give way
/// needs what it holds, the publication gate above all. Only a stopping
/// process waits no longer than the 5 s grace. Work that has its result when
/// the stop reaches it is `Done`, stopped or not: work past its commit returns
/// on the token it was given, and is asked before it is dropped.
pub async fn run_at_low_priority<T, Work, Fut>(
    stop: CancellationToken,
    work: Work,
) -> LowPriorityRun<T>
where
    T: Send + 'static,
    Work: FnOnce(CancellationToken, PriorityReport) -> Fut + Send + 'static,
    Fut: Future<Output = T> + Send + 'static,
{
    run_at_low_priority_within(super::shutdown::ShutdownBudget::process(), STOP_GRACE, stop, work).await
}

/// Ends `grace` after `process` has begun to stop.
async fn process_stop_grace(process: Arc<super::shutdown::ShutdownBudget>, grace: Duration) {
    while !process.is_stopping() {
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    tokio::time::sleep(grace).await;
}

async fn run_at_low_priority_within<T, Work, Fut>(
    process: Arc<super::shutdown::ShutdownBudget>,
    grace: Duration,
    stop: CancellationToken,
    work: Work,
) -> LowPriorityRun<T>
where
    T: Send + 'static,
    Work: FnOnce(CancellationToken, PriorityReport) -> Fut + Send + 'static,
    Fut: Future<Output = T> + Send + 'static,
{
    let (done, finished) = tokio::sync::oneshot::channel();
    let spawned = std::thread::Builder::new().name("history-rebuild".to_owned()).spawn(move || {
        let priority = lower_current_thread_priority();
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("history-rebuild-worker")
            .enable_all()
            .build();
        let Ok(runtime) = runtime else {
            let _ = done.send(LowPriorityRun::Lost);
            return;
        };
        // The work runs on a worker, not on this thread: it may compute for
        // a long time without an await, and this thread must still see the
        // stop at once. A stop drops the work at its next await, unless the
        // work, polled first, ends with its result on the same stop.
        let work = work(stop.clone(), priority);
        let stopped = stop.clone();
        let mut task = runtime.spawn(async move {
            tokio::select! {
                biased;
                value = work => LowPriorityRun::Done(value),
                () = stopped.cancelled() => LowPriorityRun::Stopped,
            }
        });
        let (run, left) = runtime.block_on(async {
            let process_ends = async {
                stop.cancelled().await;
                process_stop_grace(process, grace).await;
            };
            tokio::select! {
                biased;
                joined = &mut task => (joined.unwrap_or(LowPriorityRun::Lost), grace),
                () = process_ends => (LowPriorityRun::Stopped, Duration::ZERO),
            }
        });
        // The result goes out only after the runtime has shut down: blocking
        // work (SQLite finalisation in `spawn_blocking`) may still complete
        // inside the grace, and a publication that finished must not be
        // recorded as interrupted while that work still writes.
        runtime.shutdown_timeout(left);
        let _ = done.send(run);
    });
    if spawned.is_err() {
        return LowPriorityRun::Lost;
    }
    finished.await.unwrap_or(LowPriorityRun::Lost)
}

#[cfg(all(test, unix))]
mod tests {
    use std::sync::atomic::{AtomicI64, AtomicUsize};

    use super::*;

    const START: i64 = 1_000_000;
    const INTERVAL_MS: i64 = 30 * 60 * 1_000;

    fn rebuilder(
        enabled: bool,
    ) -> (HistoryRebuilder, Arc<AtomicI64>, HubStore, tempfile::TempDir) {
        let data = crate::private_tempdir().expect("Hub data directory");
        let store = HubStore::initialize(data.path()).expect("Hub store");
        let clock = Arc::new(AtomicI64::new(START));
        let policy = RebuildPolicy {
            enabled,
            interval: Duration::from_secs(30 * 60),
            parallel_copy_lanes: 2,
        };
        let read = Arc::clone(&clock);
        let rebuilder = HistoryRebuilder::new(store.clone(), policy, move || read.load(Ordering::SeqCst));
        (rebuilder, clock, store, data)
    }

    fn counted(
        runs: &Arc<AtomicUsize>,
        run: fn() -> RebuildRun,
    ) -> impl FnOnce(RebuildProgressSink, CancellationToken) -> std::future::Ready<RebuildRun> {
        let runs = Arc::clone(runs);
        move |_, _| {
            runs.fetch_add(1, Ordering::SeqCst);
            std::future::ready(run())
        }
    }

    fn failed(reason: HistoryRefreshReason) -> RebuildRun {
        RebuildRun::Failed(RebuildFailure {
            outcome: HistoryRefreshOutcome::NeedsAttention,
            reason,
            error: "fixture".to_owned(),
        })
    }

    #[tokio::test(start_paused = true)]
    async fn appends_served_by_the_overlay_start_no_rebuild_and_a_fold_bound_starts_one() {
        let (rebuilder, clock, store, _data) = rebuilder(true);
        let (runs, stop) = (Arc::new(AtomicUsize::new(0)), CancellationToken::new());
        // Even a stale "waiting" note is cleared: nothing waits for packs.
        rebuilder.note_waiting(RebuildWaiting::NoPairedApp);
        for _ in 0..5 {
            let outcome = rebuilder
                .catch_up_sync_packs(OverlayState::Serving, false, &stop, counted(&runs, || RebuildRun::Succeeded))
                .await;
            assert!(matches!(outcome, PackCatchUpOutcome::Overlay), "{outcome:?}");
        }
        assert_eq!(runs.load(Ordering::SeqCst), 0, "appends never start a rebuild");
        assert!(store.history_rebuild_state().unwrap().waiting.is_none());
        assert_eq!(pack_catch_up(OverlayState::Serving, false), PackCatchUp::LiveOverlay);

        // The journal passed its bound: the fold runs the rebuild pipeline once...
        let bound = OverlayState::FoldRequired(FoldCause::JournalBound);
        assert_eq!(pack_catch_up(bound, false), PackCatchUp::FoldIntoNewHead(FoldCause::JournalBound));
        let outcome = rebuilder.catch_up_sync_packs(bound, false, &stop, counted(&runs, || RebuildRun::Succeeded)).await;
        assert!(matches!(outcome, PackCatchUpOutcome::Rebuild(RebuildOutcome::Succeeded)), "{outcome:?}");
        assert_eq!(runs.load(Ordering::SeqCst), 1);
        // ...and is held to the interval like any other rebuild.
        let again = rebuilder
            .catch_up_sync_packs(
                OverlayState::FoldRequired(FoldCause::UnpublishableChange),
                false,
                &stop,
                counted(&runs, || RebuildRun::Succeeded),
            )
            .await;
        assert!(
            matches!(again, PackCatchUpOutcome::Rebuild(RebuildOutcome::Deferred { .. })),
            "{again:?}"
        );
        assert_eq!(runs.load(Ordering::SeqCst), 1);
        // Without the overlay the packs move only with a full rebuild, as before.
        clock.store(START + INTERVAL_MS, Ordering::SeqCst);
        assert_eq!(pack_catch_up(OverlayState::Unavailable, false), PackCatchUp::FullRebuild);
        let outcome = rebuilder
            .catch_up_sync_packs(OverlayState::Unavailable, false, &stop, counted(&runs, || RebuildRun::Succeeded))
            .await;
        assert!(matches!(outcome, PackCatchUpOutcome::Rebuild(RebuildOutcome::Succeeded)), "{outcome:?}");
        assert_eq!(runs.load(Ordering::SeqCst), 2);
    }

    /// Review H-1: a 1.4 or 1.6 App reads only the physical head. With the
    /// overlay serving an append, a paired device of that kind still gets
    /// the rate-limited head publication the Hub ran before the overlay.
    #[tokio::test(start_paused = true)]
    async fn appends_the_overlay_serves_still_publish_a_head_for_a_head_only_reader() {
        let (rebuilder, clock, _store, _data) = rebuilder(true);
        let (runs, stop) = (Arc::new(AtomicUsize::new(0)), CancellationToken::new());
        assert_eq!(pack_catch_up(OverlayState::Serving, true), PackCatchUp::PublishHead);
        let outcome = rebuilder
            .catch_up_sync_packs(OverlayState::Serving, true, &stop, counted(&runs, || RebuildRun::Succeeded))
            .await;
        assert!(matches!(outcome, PackCatchUpOutcome::Rebuild(RebuildOutcome::Succeeded)), "{outcome:?}");
        assert_eq!(runs.load(Ordering::SeqCst), 1, "the head reader gets a new head");
        // Held to the interval like any other rebuild...
        let again = rebuilder
            .catch_up_sync_packs(OverlayState::Serving, true, &stop, counted(&runs, || RebuildRun::Succeeded))
            .await;
        assert!(matches!(again, PackCatchUpOutcome::Rebuild(RebuildOutcome::Deferred { .. })), "{again:?}");
        assert_eq!(runs.load(Ordering::SeqCst), 1);
        // ...and runs again once it has passed.
        clock.store(START + INTERVAL_MS, Ordering::SeqCst);
        let later = rebuilder
            .catch_up_sync_packs(OverlayState::Serving, true, &stop, counted(&runs, || RebuildRun::Succeeded))
            .await;
        assert!(matches!(later, PackCatchUpOutcome::Rebuild(RebuildOutcome::Succeeded)), "{later:?}");
        assert_eq!(runs.load(Ordering::SeqCst), 2);
        // Without such a reader the overlay alone carries appends.
        let overlay = rebuilder
            .catch_up_sync_packs(OverlayState::Serving, false, &stop, counted(&runs, || RebuildRun::Succeeded))
            .await;
        assert!(matches!(overlay, PackCatchUpOutcome::Overlay), "{overlay:?}");
        assert_eq!(runs.load(Ordering::SeqCst), 2);
    }

    /// A changed update, state, car or setting is in no live step: with every
    /// paired App on live sync it still publishes a head, but one a day at most,
    /// however often the car changes its state. A fold keeps its own interval,
    /// and so does a device that reads only the head.
    #[tokio::test(start_paused = true)]
    async fn rows_the_overlay_does_not_carry_publish_one_head_a_day_without_a_head_only_reader() {
        const DAY_MS: i64 = 24 * 60 * 60 * 1_000;
        let (rebuilder, clock, store, _data) = rebuilder(true);
        let (runs, stop) = (Arc::new(AtomicUsize::new(0)), CancellationToken::new());
        let behind = OverlayState::ServingSessions;
        assert_eq!(pack_catch_up(behind, false), PackCatchUp::PublishHeadDaily);
        assert_eq!(pack_catch_up(behind, true), PackCatchUp::PublishHead);
        let first = rebuilder.catch_up_sync_packs(behind, false, &stop, counted(&runs, || RebuildRun::Succeeded)).await;
        assert!(matches!(first, PackCatchUpOutcome::Rebuild(RebuildOutcome::Succeeded)), "{first:?}");
        assert_eq!(runs.load(Ordering::SeqCst), 1);
        // The next changes wait for the rest of the day, and the wait is recorded.
        for now in [START, START + INTERVAL_MS, START + DAY_MS - 1] {
            clock.store(now, Ordering::SeqCst);
            let again = rebuilder.catch_up_sync_packs(behind, false, &stop, counted(&runs, || RebuildRun::Succeeded)).await;
            assert!(matches!(again, PackCatchUpOutcome::Rebuild(RebuildOutcome::Deferred { .. })), "{again:?}");
            assert_eq!(store.history_rebuild_state().unwrap().next_attempt_ms, Some(START + DAY_MS));
        }
        assert_eq!(runs.load(Ordering::SeqCst), 1);
        clock.store(START + DAY_MS, Ordering::SeqCst);
        let later = rebuilder.catch_up_sync_packs(behind, false, &stop, counted(&runs, || RebuildRun::Succeeded)).await;
        assert!(matches!(later, PackCatchUpOutcome::Rebuild(RebuildOutcome::Succeeded)), "{later:?}");
        assert_eq!(runs.load(Ordering::SeqCst), 2);
        // What the App cannot do without does not wait for the day to end.
        for (now, state, head_readers) in [
            (START + DAY_MS + INTERVAL_MS, OverlayState::FoldRequired(FoldCause::JournalBound), false),
            (START + DAY_MS + 2 * INTERVAL_MS, behind, true),
        ] {
            clock.store(now, Ordering::SeqCst);
            let run = rebuilder.catch_up_sync_packs(state, head_readers, &stop, counted(&runs, || RebuildRun::Succeeded)).await;
            assert!(matches!(run, PackCatchUpOutcome::Rebuild(RebuildOutcome::Succeeded)), "{run:?}");
        }
        assert_eq!(runs.load(Ordering::SeqCst), 4);
    }

    /// A failed attempt is repeated after the ordinary back-off, not a day later.
    #[tokio::test(start_paused = true)]
    async fn a_failed_head_for_rows_outside_the_overlay_keeps_the_ordinary_back_off() {
        let (rebuilder, clock, _store, _data) = rebuilder(true);
        let (runs, stop) = (Arc::new(AtomicUsize::new(0)), CancellationToken::new());
        let behind = OverlayState::ServingSessions;
        let first = rebuilder
            .catch_up_sync_packs(behind, false, &stop, counted(&runs, || failed(HistoryRefreshReason::RefreshTimedOut)))
            .await;
        assert!(matches!(first, PackCatchUpOutcome::Rebuild(RebuildOutcome::Failed { .. })), "{first:?}");
        clock.store(START + INTERVAL_MS, Ordering::SeqCst);
        let again = rebuilder.catch_up_sync_packs(behind, false, &stop, counted(&runs, || RebuildRun::Succeeded)).await;
        assert!(matches!(again, PackCatchUpOutcome::Rebuild(RebuildOutcome::Succeeded)), "{again:?}");
    }

    #[test]
    fn the_schedule_runs_unless_the_last_rebuild_ended_inside_the_interval() {
        let interval = Duration::from_secs(30 * 60);
        let done = |finished_ms, result| RebuildFinished { finished_ms, result, reason: None };
        assert_eq!(decide(interval, START, None, false), RebuildDecision::Run);
        let last = done(START, RebuildResult::Succeeded);
        assert_eq!(
            decide(interval, START + INTERVAL_MS - 1, Some(&last), false),
            RebuildDecision::Defer { next_attempt_ms: START + INTERVAL_MS }
        );
        assert_eq!(decide(interval, START + INTERVAL_MS, Some(&last), false), RebuildDecision::Run);
        // A failure waits as long as a success.
        let failure = done(START, RebuildResult::Failed);
        assert!(matches!(decide(interval, START + 1, Some(&failure), false), RebuildDecision::Defer { .. }));
        // A refusal that is "no comparable basis" skips the wait after a success only.
        assert_eq!(decide(interval, START + 1, Some(&last), true), RebuildDecision::Run);
        assert!(matches!(decide(interval, START + 1, Some(&failure), true), RebuildDecision::Defer { .. }));
        let at_once = RebuildFinished {
            finished_ms: START,
            result: RebuildResult::Succeeded,
            reason: Some(HistoryRefreshReason::BasisChanged),
        };
        assert!(
            matches!(decide(interval, START + 1, Some(&at_once), true), RebuildDecision::Defer { .. }),
            "an at-once rebuild that left no basis does not chain into another"
        );
        assert_eq!(decide(interval, START + INTERVAL_MS, Some(&at_once), true), RebuildDecision::Run);
        // An interrupted rebuild resumes at once.
        let stopped = done(START, RebuildResult::Interrupted);
        assert_eq!(decide(interval, START, Some(&stopped), false), RebuildDecision::Run);
        // A clock set back cannot hold it off for more than one interval.
        let future = done(START + 10 * INTERVAL_MS, RebuildResult::Succeeded);
        assert_eq!(
            decide(interval, START, Some(&future), false),
            RebuildDecision::Defer { next_attempt_ms: START + INTERVAL_MS }
        );
    }

    #[tokio::test(start_paused = true)]
    async fn a_rebuild_runs_at_most_once_per_interval() {
        let (rebuilder, clock, store, _data) = rebuilder(true);
        let (runs, stop) = (Arc::new(AtomicUsize::new(0)), CancellationToken::new());
        let refusal = HistoryRefreshReason::HistoryTooLarge;

        let first = rebuilder
            .consider(refusal, &stop, counted(&runs, || RebuildRun::Succeeded))
            .await;
        assert!(matches!(first, RebuildOutcome::Succeeded), "{first:?}");
        for later in [0, 60_000, INTERVAL_MS - 1] {
            clock.store(START + later, Ordering::SeqCst);
            let outcome = rebuilder
                .consider(refusal, &stop, counted(&runs, || RebuildRun::Succeeded))
                .await;
            assert!(
                matches!(outcome, RebuildOutcome::Deferred { next_attempt_ms } if next_attempt_ms == START + INTERVAL_MS),
                "{outcome:?}"
            );
        }
        assert_eq!(runs.load(Ordering::SeqCst), 1, "deferred refusals ran nothing");
        let state = store.history_rebuild_state().unwrap();
        assert_eq!(state.next_attempt_ms, Some(START + INTERVAL_MS));
        let status = state.status(START + 60_000).expect("a scheduled rebuild shows");
        assert_eq!(status.state, HistoryRebuildPhase::Deferred);
        assert_eq!(status.next_attempt_ms, Some(START + INTERVAL_MS));
        assert_eq!(status.last_result, Some(RebuildResult::Succeeded));

        clock.store(START + INTERVAL_MS, Ordering::SeqCst);
        let second = rebuilder
            .consider(refusal, &stop, counted(&runs, || RebuildRun::Succeeded))
            .await;
        assert!(matches!(second, RebuildOutcome::Succeeded), "{second:?}");
        assert_eq!(runs.load(Ordering::SeqCst), 2);
        assert_eq!(store.history_rebuild_state().unwrap().next_attempt_ms, None);
    }

    #[tokio::test(start_paused = true)]
    async fn a_basis_changed_refusal_rebuilds_at_once_after_a_finished_rebuild() {
        let (rebuilder, clock, store, _data) = rebuilder(true);
        let (runs, stop) = (Arc::new(AtomicUsize::new(0)), CancellationToken::new());
        let first = rebuilder
            .consider(HistoryRefreshReason::SyncPacksBehind, &stop, counted(&runs, || RebuildRun::Succeeded))
            .await;
        assert!(matches!(first, RebuildOutcome::Succeeded), "{first:?}");

        // An ordinary refusal inside the interval waits for it.
        clock.store(START + 60_000, Ordering::SeqCst);
        let ordinary = rebuilder
            .consider(HistoryRefreshReason::HistoryTooLarge, &stop, counted(&runs, || RebuildRun::Succeeded))
            .await;
        assert!(matches!(ordinary, RebuildOutcome::Deferred { .. }), "{ordinary:?}");
        assert_eq!(runs.load(Ordering::SeqCst), 1);
        assert!(store.history_rebuild_state().unwrap().next_attempt_ms.is_some());

        // The same minute, with no comparable basis: it starts, and the wait is gone.
        let upgraded = rebuilder
            .consider(HistoryRefreshReason::BasisChanged, &stop, counted(&runs, || RebuildRun::Succeeded))
            .await;
        assert!(matches!(upgraded, RebuildOutcome::Succeeded), "{upgraded:?}");
        assert_eq!(runs.load(Ordering::SeqCst), 2);
        assert_eq!(store.history_rebuild_state().unwrap().next_attempt_ms, None);

        // That rebuild ran at once; if it still left no comparable basis,
        // another at-once cause does not chain into a second one: it waits.
        clock.store(START + 120_000, Ordering::SeqCst);
        let chained = rebuilder
            .consider(HistoryRefreshReason::NoStoredCheckpoint, &stop, counted(&runs, || RebuildRun::Succeeded))
            .await;
        assert!(matches!(chained, RebuildOutcome::Deferred { .. }), "{chained:?}");
        assert_eq!(runs.load(Ordering::SeqCst), 2);

        // No stored checkpoint after an ordinary rebuild is the same at-once cause.
        clock.store(START + 60_000 + INTERVAL_MS, Ordering::SeqCst);
        let ordinary_run = rebuilder
            .consider(HistoryRefreshReason::HistoryTooLarge, &stop, counted(&runs, || RebuildRun::Succeeded))
            .await;
        assert!(matches!(ordinary_run, RebuildOutcome::Succeeded), "{ordinary_run:?}");
        clock.store(START + 120_000 + INTERVAL_MS, Ordering::SeqCst);
        let none_stored = rebuilder
            .consider(HistoryRefreshReason::NoStoredCheckpoint, &stop, counted(&runs, || RebuildRun::Succeeded))
            .await;
        assert!(matches!(none_stored, RebuildOutcome::Succeeded), "{none_stored:?}");
        assert_eq!(runs.load(Ordering::SeqCst), 4);
    }

    #[tokio::test(start_paused = true)]
    async fn a_failed_rebuild_still_holds_a_basis_changed_refusal_off_for_the_interval() {
        let (rebuilder, clock, _store, _data) = rebuilder(true);
        let (runs, stop) = (Arc::new(AtomicUsize::new(0)), CancellationToken::new());
        let first = rebuilder
            .consider(
                HistoryRefreshReason::BasisChanged,
                &stop,
                counted(&runs, || failed(HistoryRefreshReason::InsufficientFreeSpace)),
            )
            .await;
        assert!(matches!(first, RebuildOutcome::Failed { .. }), "{first:?}");
        clock.store(START + 60_000, Ordering::SeqCst);
        let again = rebuilder
            .consider(HistoryRefreshReason::BasisChanged, &stop, counted(&runs, || RebuildRun::Succeeded))
            .await;
        assert!(
            matches!(again, RebuildOutcome::Deferred { next_attempt_ms } if next_attempt_ms == START + INTERVAL_MS),
            "{again:?}"
        );
        assert_eq!(runs.load(Ordering::SeqCst), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn the_crash_back_off_wins_over_a_basis_changed_refusal() {
        let (rebuilder, clock, store, _data) = rebuilder(true);
        let (runs, stop) = (Arc::new(AtomicUsize::new(0)), CancellationToken::new());
        // Two rebuilds in a row ended without a stop.
        mark_running(&store);
        rebuilder.recover_after_restart();
        mark_running(&store);
        clock.store(START + 5_000, Ordering::SeqCst);
        rebuilder.recover_after_restart();
        let state = store.history_rebuild_state().unwrap();
        assert_eq!(state.last.as_ref().and_then(|last| last.reason), Some(HistoryRefreshReason::RebuildCrashed));

        clock.store(START + 10_000, Ordering::SeqCst);
        let outcome = rebuilder
            .consider(HistoryRefreshReason::BasisChanged, &stop, counted(&runs, || RebuildRun::Succeeded))
            .await;
        assert!(
            matches!(outcome, RebuildOutcome::Deferred { next_attempt_ms } if next_attempt_ms == START + 5_000 + INTERVAL_MS),
            "{outcome:?}"
        );
        assert_eq!(runs.load(Ordering::SeqCst), 0);
    }

    #[tokio::test(start_paused = true)]
    async fn only_the_routed_refusals_rebuild_and_the_owner_can_turn_it_off() {
        let (rebuilder, _clock, _store, _data) = rebuilder(true);
        let (runs, stop) = (Arc::new(AtomicUsize::new(0)), CancellationToken::new());
        for reason in [
            HistoryRefreshReason::AccessRefused,
            HistoryRefreshReason::DifferentHistory,
            HistoryRefreshReason::SourceRefused,
            HistoryRefreshReason::ImportFailed,
            HistoryRefreshReason::CheckpointUnavailable,
        ] {
            let outcome = rebuilder.consider(reason, &stop, counted(&runs, || RebuildRun::Succeeded)).await;
            assert!(matches!(outcome, RebuildOutcome::NotRouted), "{reason:?}");
        }
        assert_eq!(runs.load(Ordering::SeqCst), 0);
        for reason in [
            HistoryRefreshReason::HistoryTooLarge,
            HistoryRefreshReason::TooManyChanges,
            HistoryRefreshReason::NoStoredCheckpoint,
            HistoryRefreshReason::BasisChanged,
            HistoryRefreshReason::RefreshTimedOut,
            HistoryRefreshReason::SyncPacksBehind,
        ] {
            assert!(reason.routes_to_full_rebuild(), "{reason:?}");
        }
        for (reason, at_once) in [
            (HistoryRefreshReason::BasisChanged, true),
            (HistoryRefreshReason::NoStoredCheckpoint, true),
            (HistoryRefreshReason::HistoryTooLarge, false),
            (HistoryRefreshReason::TooManyChanges, false),
            (HistoryRefreshReason::RefreshTimedOut, false),
            (HistoryRefreshReason::SyncPacksBehind, false),
        ] {
            assert_eq!(reason.rebuilds_at_once(), at_once, "{reason:?}");
        }
        let (off, _clock, store, _data) = self::rebuilder(false);
        let outcome = off
            .consider(
                HistoryRefreshReason::HistoryTooLarge,
                &stop,
                counted(&runs, || RebuildRun::Succeeded),
            )
            .await;
        assert!(matches!(outcome, RebuildOutcome::Disabled), "{outcome:?}");
        assert_eq!(runs.load(Ordering::SeqCst), 0);
        assert_eq!(store.history_rebuild_state().unwrap(), HistoryRebuildState::default());
    }

    #[tokio::test(start_paused = true)]
    async fn refusals_while_a_rebuild_runs_coalesce_into_it() {
        let (rebuilder, _clock, _store, _data) = rebuilder(true);
        let started = Arc::new(tokio::sync::Notify::new());
        let release = Arc::new(tokio::sync::Notify::new());
        let first = tokio::spawn({
            let (rebuilder, started, release) = (rebuilder.clone(), Arc::clone(&started), Arc::clone(&release));
            async move {
                rebuilder
                    .consider(
                        HistoryRefreshReason::HistoryTooLarge,
                        &CancellationToken::new(),
                        move |_, _| async move {
                            started.notify_one();
                            release.notified().await;
                            RebuildRun::Succeeded
                        },
                    )
                    .await
            }
        });
        started.notified().await;
        let extra = Arc::new(AtomicUsize::new(0));
        for reason in [
            HistoryRefreshReason::TooManyChanges,
            HistoryRefreshReason::HistoryTooLarge,
            HistoryRefreshReason::NoStoredCheckpoint,
        ] {
            let outcome = rebuilder
                .consider(reason, &CancellationToken::new(), counted(&extra, || RebuildRun::Succeeded))
                .await;
            assert!(matches!(outcome, RebuildOutcome::Busy), "{outcome:?}");
        }
        release.notify_one();
        assert!(matches!(first.await.unwrap(), RebuildOutcome::Succeeded));
        assert_eq!(extra.load(Ordering::SeqCst), 0, "no second rebuild started");
    }

    #[tokio::test(start_paused = true)]
    async fn a_stop_interrupts_the_rebuild_and_the_next_start_resumes_it_at_once() {
        let (rebuilder, _clock, store, _data) = rebuilder(true);
        let stop = CancellationToken::new();
        let running = tokio::spawn({
            let (rebuilder, stop) = (rebuilder.clone(), stop.clone());
            async move {
                rebuilder
                    .consider(HistoryRefreshReason::HistoryTooLarge, &stop, |_, token| async move {
                        token.cancelled().await;
                        RebuildRun::Interrupted
                    })
                    .await
            }
        });
        tokio::time::sleep(Duration::from_secs(1)).await;
        assert!(store.history_rebuild_state().unwrap().running.is_some());
        stop.cancel();
        assert!(matches!(running.await.unwrap(), RebuildOutcome::Interrupted));
        let state = store.history_rebuild_state().unwrap();
        assert_eq!(state.running, None);
        assert_eq!(state.next_attempt_ms, None);
        assert_eq!(state.last.as_ref().map(|last| last.result), Some(RebuildResult::Interrupted));

        // The same instant: an interrupted rebuild is not held off.
        let runs = Arc::new(AtomicUsize::new(0));
        let resumed = rebuilder
            .consider(
                HistoryRefreshReason::HistoryTooLarge,
                &CancellationToken::new(),
                counted(&runs, || RebuildRun::Succeeded),
            )
            .await;
        assert!(matches!(resumed, RebuildOutcome::Succeeded), "{resumed:?}");
        assert_eq!(runs.load(Ordering::SeqCst), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn a_failed_rebuild_keeps_the_view_names_its_reason_and_waits() {
        let (rebuilder, clock, store, _data) = rebuilder(true);
        store.record_history_refresh_result(HistoryRefreshOutcome::Current, None, 1_000).unwrap();
        store
            .record_history_refresh_result(
                HistoryRefreshOutcome::NeedsAttention,
                Some(HistoryRefreshReason::HistoryTooLarge),
                2_000,
            )
            .unwrap();
        let view_before = store.history_refresh_state().unwrap();
        let (runs, stop) = (Arc::new(AtomicUsize::new(0)), CancellationToken::new());

        let outcome = rebuilder
            .consider(
                HistoryRefreshReason::HistoryTooLarge,
                &stop,
                counted(&runs, || failed(HistoryRefreshReason::InsufficientFreeSpace)),
            )
            .await;
        assert!(
            matches!(&outcome, RebuildOutcome::Failed { failure, .. } if failure.reason == HistoryRefreshReason::InsufficientFreeSpace),
            "{outcome:?}"
        );
        assert_eq!(store.history_refresh_state().unwrap(), view_before, "the rebuild never touches the refresh record");
        let state = store.history_rebuild_state().unwrap();
        assert_eq!(state.running, None);
        assert_eq!(state.next_attempt_ms, Some(START + INTERVAL_MS));
        let last = state.last.as_ref().expect("a recorded result");
        assert_eq!(
            (last.result, last.reason),
            (RebuildResult::Failed, Some(HistoryRefreshReason::InsufficientFreeSpace))
        );
        assert_eq!(
            serde_json::to_value(state.status(START).unwrap()).unwrap()["lastReason"],
            "insufficient_free_space"
        );

        // It waits for the next interval, then tries again.
        clock.store(START + INTERVAL_MS - 1, Ordering::SeqCst);
        let waiting = rebuilder
            .consider(HistoryRefreshReason::HistoryTooLarge, &stop, counted(&runs, || RebuildRun::Succeeded))
            .await;
        assert!(matches!(waiting, RebuildOutcome::Deferred { .. }), "{waiting:?}");
        clock.store(START + INTERVAL_MS, Ordering::SeqCst);
        let again = rebuilder
            .consider(HistoryRefreshReason::HistoryTooLarge, &stop, counted(&runs, || RebuildRun::Succeeded))
            .await;
        assert!(matches!(again, RebuildOutcome::Succeeded), "{again:?}");
        assert_eq!(runs.load(Ordering::SeqCst), 2);
    }

    #[tokio::test(start_paused = true)]
    async fn failed_pack_rebuilds_back_off_across_restarts_until_success() {
        let (initial, clock, store, _data) = rebuilder(true);
        let policy = initial.policy();
        let (runs, stop) = (Arc::new(AtomicUsize::new(0)), CancellationToken::new());
        let mut now = START;
        for minutes in [30, 60, 120, 240, 360, 360] {
            let read = Arc::clone(&clock);
            let fresh = HistoryRebuilder::new(store.clone(), policy, move || read.load(Ordering::SeqCst));
            fresh.recover_after_restart();
            let outcome = fresh
                .catch_up_sync_packs(
                    OverlayState::Unavailable,
                    false,
                    &stop,
                    counted(&runs, || failed(HistoryRefreshReason::InsufficientFreeSpace)),
                )
                .await;
            let wait = Duration::from_secs(minutes * 60);
            assert!(matches!(outcome, PackCatchUpOutcome::Rebuild(RebuildOutcome::Failed { retry_after, .. })
                if retry_after == wait), "{outcome:?}");
            now += i64::try_from(wait.as_millis()).unwrap();
            assert_eq!(store.history_rebuild_state().unwrap().next_attempt_ms, Some(now));
            clock.store(now - 1, Ordering::SeqCst);
            let early = fresh
                .consider(HistoryRefreshReason::BasisChanged, &stop, counted(&runs, || RebuildRun::Succeeded))
                .await;
            assert!(matches!(early, RebuildOutcome::Deferred { next_attempt_ms } if next_attempt_ms == now));
            clock.store(now, Ordering::SeqCst);
        }
        assert_eq!(runs.load(Ordering::SeqCst), 6);
        let success = initial
            .consider(HistoryRefreshReason::HistoryTooLarge, &stop, counted(&runs, || RebuildRun::Succeeded))
            .await;
        assert!(matches!(success, RebuildOutcome::Succeeded));
        assert_eq!(store.history_rebuild_state().unwrap().consecutive_failures, 0);
        clock.store(now + INTERVAL_MS, Ordering::SeqCst);
        let next = initial
            .consider(
                HistoryRefreshReason::HistoryTooLarge,
                &stop,
                counted(&runs, || failed(HistoryRefreshReason::InsufficientFreeSpace)),
            )
            .await;
        assert!(matches!(next, RebuildOutcome::Failed { retry_after, .. } if retry_after == policy.interval));
        let longer = RebuildPolicy { interval: Duration::from_secs(8 * 3600), ..policy };
        assert_eq!(longer.retry_interval(u32::MAX), longer.interval);
    }

    #[tokio::test(start_paused = true)]
    async fn progress_is_written_while_it_runs_and_status_reports_rebuilding() {
        let (rebuilder, clock, store, _data) = rebuilder(true);
        let running = tokio::spawn({
            let rebuilder = rebuilder.clone();
            async move {
                rebuilder
                    .consider(
                        HistoryRefreshReason::HistoryTooLarge,
                        &CancellationToken::new(),
                        |progress, _| async move {
                            progress.update(SourceDbMigrationPhase::Positions, 40, 100);
                            tokio::time::sleep(Duration::from_secs(40)).await;
                            RebuildRun::Succeeded
                        },
                    )
                    .await
            }
        });
        clock.store(START + 16_000, Ordering::SeqCst);
        tokio::time::sleep(PROGRESS_INTERVAL + Duration::from_secs(1)).await;
        let state = store.history_rebuild_state().unwrap();
        let progress = state.running.as_ref().expect("running");
        assert_eq!(
            (progress.phase, progress.completed_rows, progress.total_rows, progress.updated_ms),
            (Some(SourceDbMigrationPhase::Positions), 40, 100, START + 16_000)
        );
        let status = serde_json::to_value(state.status(START + 16_000).unwrap()).unwrap();
        assert_eq!(status["state"], "rebuilding");
        assert_eq!(status["phase"], "positions");
        assert_eq!((status["completedRows"].as_u64(), status["totalRows"].as_u64()), (Some(40), Some(100)));
        assert!(matches!(running.await.unwrap(), RebuildOutcome::Succeeded));
        assert_eq!(store.history_rebuild_state().unwrap().running, None);
    }

    #[test]
    fn stale_progress_is_not_shown_as_running_and_a_restart_records_the_interruption() {
        let (rebuilder, clock, store, _data) = rebuilder(true);
        store
            .update_history_rebuild_state(|state| {
                state.running = Some(RebuildProgress {
                    started_ms: START,
                    updated_ms: START,
                    phase: Some(SourceDbMigrationPhase::Finalizing),
                    completed_rows: 5,
                    total_rows: 9,
                });
            })
            .unwrap();
        let state = store.history_rebuild_state().unwrap();
        assert_eq!(state.status(START + 1_000).unwrap().state, HistoryRebuildPhase::Rebuilding);
        assert_eq!(state.status(START + PROGRESS_STALE_MS + 1), None, "a stopped Hub's progress goes quiet");
        clock.store(START + 5_000, Ordering::SeqCst);
        rebuilder.recover_after_restart();
        let state = store.history_rebuild_state().unwrap();
        assert_eq!(state.running, None);
        assert_eq!(
            state.last,
            Some(RebuildFinished {
                finished_ms: START + 5_000,
                result: RebuildResult::Interrupted,
                reason: None,
            })
        );
        assert_eq!(state.status(START + 6_000), None, "nothing is scheduled and nothing runs");
    }

    fn mark_running(store: &HubStore) {
        store
            .update_history_rebuild_state(|state| {
                state.running = Some(RebuildProgress {
                    started_ms: START,
                    updated_ms: START,
                    phase: Some(SourceDbMigrationPhase::Positions),
                    completed_rows: 1,
                    total_rows: 9,
                });
            })
            .unwrap();
    }

    #[tokio::test(start_paused = true)]
    async fn rebuilds_that_end_without_a_stop_in_a_row_wait_for_the_interval() {
        let (rebuilder, clock, store, _data) = rebuilder(true);
        let (runs, stop) = (Arc::new(AtomicUsize::new(0)), CancellationToken::new());
        let interval = Duration::from_secs(30 * 60);

        // The first unclean end (a record found running) resumes at once.
        mark_running(&store);
        rebuilder.recover_after_restart();
        let state = store.history_rebuild_state().unwrap();
        assert_eq!(state.unclean_ends, 1);
        assert_eq!(state.last.as_ref().map(|last| last.result), Some(RebuildResult::Interrupted));
        assert_eq!(decide(interval, START, state.last.as_ref(), false), RebuildDecision::Run);

        // The second in a row is a crash: the interval applies and the reason is named.
        clock.store(START + 60_000, Ordering::SeqCst);
        mark_running(&store);
        rebuilder.recover_after_restart();
        let state = store.history_rebuild_state().unwrap();
        assert_eq!((state.running.as_ref(), state.unclean_ends), (None, 2));
        let last = state.last.as_ref().expect("a recorded result");
        assert_eq!(
            (last.result, last.reason),
            (RebuildResult::Failed, Some(HistoryRefreshReason::RebuildCrashed))
        );
        assert_eq!(state.next_attempt_ms, Some(START + 60_000 + INTERVAL_MS));
        let status = serde_json::to_value(state.status(START + 61_000).unwrap()).unwrap();
        assert_eq!((status["state"].as_str(), status["lastReason"].as_str()), (Some("deferred"), Some("rebuild_crashed")));
        let held = rebuilder
            .consider(HistoryRefreshReason::HistoryTooLarge, &stop, counted(&runs, || RebuildRun::Succeeded))
            .await;
        assert!(
            matches!(held, RebuildOutcome::Deferred { next_attempt_ms } if next_attempt_ms == START + 60_000 + INTERVAL_MS),
            "{held:?}"
        );
        assert_eq!(runs.load(Ordering::SeqCst), 0, "a crash loop does not restart the job at once");

        // After the interval it runs, and a run that ends by its own account resets the count.
        clock.store(START + 60_000 + INTERVAL_MS, Ordering::SeqCst);
        let again = rebuilder
            .consider(HistoryRefreshReason::HistoryTooLarge, &stop, counted(&runs, || RebuildRun::Succeeded))
            .await;
        assert!(matches!(again, RebuildOutcome::Succeeded), "{again:?}");
        assert_eq!(store.history_rebuild_state().unwrap().unclean_ends, 0);
        mark_running(&store);
        rebuilder.recover_after_restart();
        let state = store.history_rebuild_state().unwrap();
        assert_eq!(state.unclean_ends, 1);
        assert_eq!(state.last.as_ref().map(|last| last.result), Some(RebuildResult::Interrupted), "a first end again");
    }

    /// After a restart the overlay serves before a device that reads only the
    /// head has asked again. That turn must not make the next crash of the
    /// rebuild a first one.
    #[tokio::test(start_paused = true)]
    async fn an_overlay_turn_between_two_crashes_keeps_the_crash_count() {
        let (rebuilder, clock, store, _data) = rebuilder(true);
        let (runs, stop) = (Arc::new(AtomicUsize::new(0)), CancellationToken::new());
        mark_running(&store);
        rebuilder.recover_after_restart();
        let overlay = rebuilder
            .catch_up_sync_packs(OverlayState::Serving, false, &stop, counted(&runs, || RebuildRun::Succeeded))
            .await;
        assert!(matches!(overlay, PackCatchUpOutcome::Overlay), "{overlay:?}");

        // The device asks, the rebuild resumes and ends its process again.
        clock.store(START + 60_000, Ordering::SeqCst);
        mark_running(&store);
        rebuilder.recover_after_restart();
        let last = store.history_rebuild_state().unwrap().last.expect("a recorded result");
        assert_eq!(
            (last.result, last.reason),
            (RebuildResult::Failed, Some(HistoryRefreshReason::RebuildCrashed))
        );
        // The overlay serves once more, then the device asks: the rebuild waits.
        let overlay = rebuilder
            .catch_up_sync_packs(OverlayState::Serving, false, &stop, counted(&runs, || RebuildRun::Succeeded))
            .await;
        assert!(matches!(overlay, PackCatchUpOutcome::Overlay), "{overlay:?}");
        let held = rebuilder
            .catch_up_sync_packs(OverlayState::Serving, true, &stop, counted(&runs, || RebuildRun::Succeeded))
            .await;
        assert!(
            matches!(
                held,
                PackCatchUpOutcome::Rebuild(RebuildOutcome::Deferred { next_attempt_ms })
                    if next_attempt_ms == START + 60_000 + INTERVAL_MS
            ),
            "{held:?}"
        );
        assert_eq!(runs.load(Ordering::SeqCst), 0, "a crash loop does not restart the job at once");
    }

    #[tokio::test(start_paused = true)]
    async fn a_clean_stop_does_not_count_as_an_unclean_end() {
        let (rebuilder, _clock, store, _data) = rebuilder(true);
        mark_running(&store);
        rebuilder.recover_after_restart();
        let stop = CancellationToken::new();
        stop.cancel();
        for _ in 0..3 {
            let outcome = rebuilder
                .consider(HistoryRefreshReason::HistoryTooLarge, &stop, |_, _| std::future::ready(RebuildRun::Interrupted))
                .await;
            assert!(matches!(outcome, RebuildOutcome::Interrupted), "{outcome:?}");
            rebuilder.recover_after_restart();
        }
        let state = store.history_rebuild_state().unwrap();
        assert_eq!(state.unclean_ends, 0, "clean stops reset the count and never reach the crash path");
        assert_eq!(state.last.as_ref().map(|last| last.result), Some(RebuildResult::Interrupted));
    }

    #[tokio::test(start_paused = true)]
    async fn an_unreadable_rebuild_record_defers_by_one_interval_instead_of_running() {
        let (rebuilder, clock, store, _data) = rebuilder(true);
        store
            .open()
            .unwrap()
            .execute(
                "INSERT INTO hub_metadata(key, value) VALUES('history_rebuild_state', '{\"from\":\"a newer hub\"}')",
                [],
            )
            .unwrap();
        assert!(store.history_rebuild_state().is_err(), "this version cannot read it");
        let (runs, stop) = (Arc::new(AtomicUsize::new(0)), CancellationToken::new());
        let held = rebuilder
            .consider(HistoryRefreshReason::HistoryTooLarge, &stop, counted(&runs, || RebuildRun::Succeeded))
            .await;
        assert!(
            matches!(held, RebuildOutcome::Deferred { next_attempt_ms } if next_attempt_ms == START + INTERVAL_MS),
            "{held:?}"
        );
        assert_eq!(runs.load(Ordering::SeqCst), 0);
        // The record reads again, as "ran now", and the schedule is the normal one.
        let state = store.history_rebuild_state().expect("replaced");
        assert_eq!(state.next_attempt_ms, Some(START + INTERVAL_MS));
        clock.store(START + INTERVAL_MS, Ordering::SeqCst);
        let later = rebuilder
            .consider(HistoryRefreshReason::HistoryTooLarge, &stop, counted(&runs, || RebuildRun::Succeeded))
            .await;
        assert!(matches!(later, RebuildOutcome::Succeeded), "{later:?}");
    }

    #[test]
    fn a_current_history_ends_the_crash_count() {
        let (rebuilder, clock, store, _data) = rebuilder(true);
        mark_running(&store);
        rebuilder.recover_after_restart();
        assert_eq!(store.history_rebuild_state().unwrap().unclean_ends, 1);
        // The resumed rebuild is never needed: the history is current.
        rebuilder.note_current();
        assert_eq!(store.history_rebuild_state().unwrap().unclean_ends, 0);
        // A single crash weeks later is a first one, not the second in a row.
        clock.store(START + 21 * 24 * 60 * 60 * 1_000, Ordering::SeqCst);
        mark_running(&store);
        rebuilder.recover_after_restart();
        let state = store.history_rebuild_state().unwrap();
        assert_eq!(state.unclean_ends, 1);
        assert_eq!(state.last.as_ref().map(|last| last.result), Some(RebuildResult::Interrupted));
        assert_eq!(state.last.and_then(|last| last.reason), None);
    }

    #[tokio::test(start_paused = true)]
    async fn a_failed_read_of_the_record_retries_at_the_attention_retry_not_a_whole_interval() {
        let data = crate::private_tempdir().expect("Hub data directory");
        let store = HubStore::initialize(data.path()).expect("Hub store");
        let policy = RebuildPolicy {
            enabled: true,
            interval: Duration::from_secs(6 * 60 * 60),
            parallel_copy_lanes: 2,
        };
        let rebuilder = HistoryRebuilder::new(store.clone(), policy, || START);
        store.open().unwrap().execute("ALTER TABLE hub_metadata RENAME TO hub_metadata_away", []).unwrap();
        let error = store.history_rebuild_state().expect_err("the store cannot read the record");
        assert!(!matches!(error, crate::db::StoreError::ImportGenerationConflict), "{error:?}");
        let (runs, stop) = (Arc::new(AtomicUsize::new(0)), CancellationToken::new());
        let held = rebuilder
            .consider(HistoryRefreshReason::HistoryTooLarge, &stop, counted(&runs, || RebuildRun::Succeeded))
            .await;
        let retry_ms = i64::try_from(ATTENTION_RETRY.as_millis()).unwrap();
        assert!(
            matches!(held, RebuildOutcome::Deferred { next_attempt_ms } if next_attempt_ms == START + retry_ms),
            "{held:?}"
        );
        assert_eq!(runs.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn status_says_why_a_rebuild_is_waiting_and_a_current_history_clears_it() {
        let (rebuilder, _clock, store, _data) = rebuilder(true);
        assert_eq!(store.history_rebuild_state().unwrap().status(START), None);
        rebuilder.note_waiting(RebuildWaiting::NoPairedApp);
        let status = serde_json::to_value(store.history_rebuild_state().unwrap().status(START).unwrap()).unwrap();
        assert_eq!(status["state"], "deferred");
        assert_eq!(status["waitingFor"], "no_paired_app");
        assert_eq!(status["nextAttemptMs"], serde_json::Value::Null);
        rebuilder.note_current();
        assert_eq!(store.history_rebuild_state().unwrap().status(START), None);
    }

    #[tokio::test(start_paused = true)]
    async fn a_rebuild_that_starts_ends_the_wait() {
        let (rebuilder, _clock, store, _data) = rebuilder(true);
        rebuilder.note_waiting(RebuildWaiting::NoPairedApp);
        let runs = Arc::new(AtomicUsize::new(0));
        let outcome = rebuilder
            .consider(
                HistoryRefreshReason::SyncPacksBehind,
                &CancellationToken::new(),
                counted(&runs, || RebuildRun::Succeeded),
            )
            .await;
        assert!(matches!(outcome, RebuildOutcome::Succeeded), "{outcome:?}");
        assert_eq!(store.history_rebuild_state().unwrap().waiting, None);
    }

    #[test]
    fn the_free_space_need_follows_the_source() {
        let need = |sizing| rebuild_space_need(sizing, 0);
        assert_eq!(need(RebuildSizing::Footprint(0)).pipeline_bytes, 0);
        assert_eq!(need(RebuildSizing::Footprint(10)).pipeline_bytes, 10 * REBUILD_FOOTPRINT_MULTIPLE);
        // 3,913,566 rows measured 9.36 GB at the peak; the estimate covers it.
        let estimate = need(RebuildSizing::SourceRows(3_913_566)).pipeline_bytes;
        assert!((9_360_000_000..11_000_000_000).contains(&estimate), "{estimate}");
        // 12.6 million rows held 12.0 GB at the snapshot live; the estimate
        // covers it.
        assert!(need(RebuildSizing::SourceRows(12_639_700)).held_at_snapshot_bytes > 12_008_402_944);
        // The snapshot term follows the estimated stage, not a cap: small for a
        // small source, the protocol ceiling for a huge one.
        let small = need(RebuildSizing::SourceRows(100_000));
        assert_eq!(
            small.snapshot_bytes,
            projection_snapshot_admission_bytes(100_000 * PHYSICAL_STAGE_BYTES_PER_SOURCE_ROW)
        );
        assert!(small.snapshot_bytes < 1 << 30, "{}", small.snapshot_bytes);
        assert_eq!(
            need(RebuildSizing::SourceRows(1 << 40)).snapshot_bytes,
            projection_snapshot_admission_bytes(u64::MAX)
        );
        assert_eq!(rebuild_space_need(RebuildSizing::SourceRows(u64::MAX), 5).required_bytes(), u64::MAX);
        let directory = crate::private_tempdir().unwrap();
        std::fs::create_dir(directory.path().join("packs")).unwrap();
        std::fs::write(directory.path().join("hub.sqlite"), [0_u8; 1_000]).unwrap();
        std::fs::write(directory.path().join("packs/one"), [0_u8; 234]).unwrap();
        assert_eq!(footprint_bytes(directory.path()), 1_234);
        assert!(available_bytes(directory.path()).is_some());
    }

    /// What the schema-2.2 projection full snapshot's own admission requires
    /// free for a capture bound, read from the writer itself: a floor no
    /// volume holds makes it refuse and name its figure, and the floor is
    /// taken off again.
    fn snapshot_admission_from_the_writer(capture_bytes: u64, minimum_free_bytes: u64) -> u64 {
        const UNREACHABLE_FLOOR: u64 = 1 << 50;
        let packs = crate::private_tempdir().expect("packs directory");
        let writer = crate::hub_pack::ProjectionPackWriter::with_limits(
            packs.path(),
            crate::protocol::ProtocolLimits::hub_sync_v1_1_3_schema_2_2(),
        );
        match writer.ensure_full_snapshot_capacity_for_capture(capture_bytes, minimum_free_bytes + UNREACHABLE_FLOOR) {
            Err(crate::hub_pack::ProjectionPackError::InsufficientFreeSpace { required, .. }) => {
                required - UNREACHABLE_FLOOR - minimum_free_bytes
            }
            other => panic!("the admission did not refuse: {other:?}"),
        }
    }

    /// The preflight's snapshot term is the pack writer's own admission for
    /// every capture bound, below and above the protocol ceiling, so the two
    /// cannot drift apart unnoticed.
    #[test]
    fn the_snapshot_term_matches_the_writer_admission() {
        for capture in [0, 1 << 20, 384 << 20, 4 << 30, 9_700_000_000, 14 << 30, 16 << 30, 64 << 30] {
            assert_eq!(
                projection_snapshot_admission_bytes(capture),
                snapshot_admission_from_the_writer(capture, 512 << 20),
                "{capture}"
            );
        }
    }

    const FLOOR: u64 = 512 << 20;
    const LIVE_AVAILABLE: u64 = 42_492_440_576;

    /// The service's start check and run, with only the volume's free bytes
    /// given; `runs` counts the runs it let start.
    async fn start(
        store: &HubStore,
        data_dir: &Path,
        live_rows: LiveSourceRows,
        available: u64,
        runs: &Arc<AtomicUsize>,
    ) -> RebuildRun {
        let counter = Arc::clone(runs);
        run_after_start_preflight_with(
            move |_| Some(available),
            store.clone(),
            uuid::Uuid::new_v4(),
            data_dir.to_path_buf(),
            live_rows,
            FLOOR,
            move || {
                counter.fetch_add(1, Ordering::SeqCst);
                std::future::ready(RebuildRun::Succeeded)
            },
        )
        .await
    }

    /// What the measured 12,639,700 row rebuild needed at its snapshot: the
    /// 12.0 GB it held (free fell from 42,492,440,576 to 30,484,037,632) plus
    /// the writer's admission for its real 9.7 GB stage, with the floor.
    fn measured_need_at_the_snapshot() -> u64 {
        (LIVE_AVAILABLE - 30_484_037_632) + snapshot_admission_from_the_writer(9_700_000_000, FLOOR) + FLOOR
    }

    /// Finding: a stale checkpoint under-sized the start. The live failure
    /// staged 12.6 million source rows from a source that had grown past its
    /// checkpoint; a 1 million row checkpoint must not admit it on a volume
    /// short of what the run needs. The start sizes from the larger of the
    /// live source and the checkpoint.
    #[tokio::test]
    async fn a_source_grown_past_its_checkpoint_is_refused_at_start() {
        assert_eq!(
            RebuildSizing::from_counts(Some(12_639_700), Some(1_000_000), || unreachable!()),
            RebuildSizing::SourceRows(12_639_700)
        );
        assert_eq!(
            RebuildSizing::from_counts(Some(1_000), Some(12_639_700), || unreachable!()),
            RebuildSizing::SourceRows(12_639_700)
        );
        assert_eq!(RebuildSizing::from_counts(None, Some(7), || unreachable!()), RebuildSizing::SourceRows(7));
        assert_eq!(RebuildSizing::from_counts(None, None, || 5), RebuildSizing::Footprint(5));

        let (_rebuilder, _clock, store, data) = rebuilder(true);
        let runs = Arc::new(AtomicUsize::new(0));
        let short = 30_000_000_000;
        assert!(rebuild_space_need(RebuildSizing::SourceRows(1_000_000), FLOOR).required_bytes() < short);
        let run = start(&store, data.path(), LiveSourceRows::Counted(12_639_700), short, &runs).await;
        let RebuildRun::Failed(failure) = run else { panic!("the start was not refused: {run:?}") };
        assert_eq!(failure.reason, HistoryRefreshReason::InsufficientFreeSpace);
        assert_eq!(runs.load(Ordering::SeqCst), 0, "the run must not start");
        let need = rebuild_space_need(RebuildSizing::SourceRows(12_639_700), FLOOR);
        for figure in [
            need.required_bytes(),
            short,
            need.pipeline_bytes,
            need.held_at_snapshot_bytes,
            need.snapshot_bytes,
        ] {
            assert!(failure.error.contains(&figure.to_string()), "{}", failure.error);
        }
    }

    /// Finding: the start added the pipeline's whole staging peak to the
    /// snapshot admission and asked about 59 GB while the measured run needed
    /// about 32.5 GB through its snapshot. The start now asks for the larger
    /// of the staging peak and what is held at the snapshot plus its
    /// admission: at least the measured need, at most 15% over it, so the
    /// live Hub (42.49 GB free) starts. A 1 million row source asks under
    /// 4 GB. 15.84 million rows (the source's every table) would ask 44.7 GB:
    /// at the measured rates alone that run needs 40.4 GB, inside 5% of the
    /// volume, so the margin refuses it.
    #[tokio::test]
    async fn the_start_asks_for_what_the_measured_run_needed() {
        let need = rebuild_space_need(RebuildSizing::SourceRows(12_639_700), FLOOR);
        let measured = measured_need_at_the_snapshot();
        assert!(need.required_bytes() >= measured, "{} < {measured}", need.required_bytes());
        assert!(need.required_bytes() <= measured + measured * 15 / 100, "{need:?} against {measured}");
        assert!(need.at_snapshot_bytes() > need.pipeline_bytes, "the snapshot sets this run's peak");

        let (_rebuilder, _clock, store, data) = rebuilder(true);
        let runs = Arc::new(AtomicUsize::new(0));
        let run = start(&store, data.path(), LiveSourceRows::Counted(12_639_700), LIVE_AVAILABLE, &runs).await;
        assert!(matches!(run, RebuildRun::Succeeded), "{run:?}");
        assert_eq!(runs.load(Ordering::SeqCst), 1);

        let small = rebuild_space_need(RebuildSizing::SourceRows(1_000_000), FLOOR).required_bytes();
        assert!(small < 4_000_000_000, "{small}");
        let every_table = rebuild_space_need(RebuildSizing::SourceRows(15_840_000), FLOOR);
        assert!(every_table.required_bytes() > LIVE_AVAILABLE, "{every_table:?}");
        let run = start(&store, data.path(), LiveSourceRows::Estimated(15_840_000), LIVE_AVAILABLE, &runs).await;
        assert!(matches!(run, RebuildRun::Failed(_)), "{run:?}");
        assert_eq!(runs.load(Ordering::SeqCst), 1, "the refused run does not start");
    }

    /// A rebuild stopped while its rows were read neither checks nor runs.
    #[tokio::test]
    async fn a_rebuild_stopped_while_counting_does_not_start() {
        let (_rebuilder, _clock, store, data) = rebuilder(true);
        let runs = Arc::new(AtomicUsize::new(0));
        let run = start(&store, data.path(), LiveSourceRows::Stopped, LIVE_AVAILABLE, &runs).await;
        assert!(matches!(run, RebuildRun::Interrupted), "{run:?}");
        assert_eq!(runs.load(Ordering::SeqCst), 0);
    }

    /// Finding: with no checkpoint, 24 times a 1 GiB data directory plus the
    /// protocol ceiling asked 52.67 GiB, so a small rebuild that fits was
    /// refused on every retry of a volume with 40 GiB free. Sized from the
    /// live source, it starts.
    #[tokio::test]
    async fn a_small_rebuild_without_a_checkpoint_starts_beside_a_large_data_directory() {
        let (_rebuilder, _clock, store, data) = rebuilder(true);
        let large = std::fs::File::create(data.path().join("large.bin")).unwrap();
        large.set_len(1 << 30).unwrap();
        assert!(footprint_bytes(data.path()) >= 1 << 30);
        let runs = Arc::new(AtomicUsize::new(0));
        let run = start(&store, data.path(), LiveSourceRows::Counted(1_000_000), 40 << 30, &runs).await;
        assert!(matches!(run, RebuildRun::Succeeded), "{run:?}");
        assert_eq!(runs.load(Ordering::SeqCst), 1);
        let need = rebuild_space_need(RebuildSizing::SourceRows(1_000_000), FLOOR);
        assert!(need.required_bytes() < 6 << 30, "{}", need.required_bytes());
    }

    /// Finding: the start used today's stage cap while a resumed run builds
    /// its snapshot from a stage saved under its own run's cap. The start's
    /// snapshot term now follows the stage estimate whatever either cap is,
    /// and covers the writer's admission for any stage within the estimate.
    #[test]
    fn the_start_covers_a_stage_saved_under_another_cap() {
        let rows = 2_000_000;
        let need = rebuild_space_need(RebuildSizing::SourceRows(rows), FLOOR);
        let stage = rows * PHYSICAL_STAGE_BYTES_PER_SOURCE_ROW;
        let limits = |cap| crate::source_db_stage::SourceDbStageLimits {
            max_rows: u64::MAX,
            max_stage_bytes: cap,
            minimum_free_bytes: FLOOR,
        };
        for saved_cap in [1 << 30, 16 << 30, 64 << 30] {
            for real in [stage / 4, stage] {
                let capture = crate::source_db_stage::full_snapshot_capture_bytes(real, limits(saved_cap));
                assert!(need.snapshot_bytes >= snapshot_admission_from_the_writer(capture, FLOOR), "{saved_cap} {real}");
            }
        }
        assert!(need.snapshot_bytes < 5 << 30, "a small stage is not sized to the protocol ceiling");
    }

    /// Finding: the refusal's figures were stored inside the rebuild record,
    /// which an earlier Hub reads with unknown fields denied, so a downgrade
    /// lost the rebuild status and its retry pacing. Run through the service
    /// start check, a refused start stores the record in the earlier shape,
    /// names the reason in `status`, and never starts the run.
    #[tokio::test(start_paused = true)]
    async fn a_refused_start_is_stored_in_the_shape_an_earlier_hub_reads() {
        #[derive(Debug, Deserialize)]
        #[serde(rename_all = "camelCase", deny_unknown_fields)]
        #[allow(dead_code)]
        struct EarlierFinished {
            finished_ms: i64,
            result: String,
            #[serde(default)]
            reason: Option<String>,
        }
        #[derive(Debug, Deserialize)]
        #[serde(rename_all = "camelCase", deny_unknown_fields)]
        #[allow(dead_code)]
        struct EarlierState {
            #[serde(default)]
            running: Option<serde_json::Value>,
            #[serde(default)]
            next_attempt_ms: Option<i64>,
            #[serde(default)]
            last: Option<EarlierFinished>,
            #[serde(default)]
            waiting: Option<String>,
            #[serde(default)]
            unclean_ends: u32,
            #[serde(default)]
            consecutive_failures: u32,
        }
        let (rebuilder, _clock, store, data) = rebuilder(true);
        let runs = Arc::new(AtomicUsize::new(0));
        let (inner_store, inner_runs, dir) = (store.clone(), Arc::clone(&runs), data.path().to_path_buf());
        let outcome = rebuilder
            .consider(HistoryRefreshReason::HistoryTooLarge, &CancellationToken::new(), move |_, _| async move {
                start(&inner_store, &dir, LiveSourceRows::Counted(4_000_000), 8 << 30, &inner_runs).await
            })
            .await;
        assert!(matches!(outcome, RebuildOutcome::Failed { .. }), "{outcome:?}");
        assert_eq!(runs.load(Ordering::SeqCst), 0, "the run must not start");
        let state = store.history_rebuild_state().unwrap();
        let status = state.status(START).expect("a failed rebuild is scheduled again");
        assert_eq!(status.last_reason, Some(HistoryRefreshReason::InsufficientFreeSpace));
        let stored = serde_json::to_string(&state).unwrap();
        let earlier: EarlierState = serde_json::from_str(&stored).expect("an earlier Hub reads the record");
        let last = earlier.last.expect("the earlier Hub sees the last result");
        assert_eq!(last.result, "failed");
        assert_eq!(last.reason.as_deref(), Some("insufficient_free_space"));
        assert_eq!(earlier.consecutive_failures, 1, "retry pacing survives a downgrade");
        assert_eq!(earlier.next_attempt_ms, state.next_attempt_ms);
    }

    #[test]
    fn the_rebuild_settings_are_validated() {
        let mut config = crate::config::ImportSourceConfig::default();
        let policy = config.full_rebuild_policy().expect("defaults");
        assert_eq!(
            (policy.enabled, policy.interval, policy.parallel_copy_lanes),
            (true, ATTENTION_RETRY, 2)
        );
        for (minutes, valid) in [(29, false), (30, true), (10_080, true), (10_081, false), (0, false)] {
            config.full_rebuild_interval_minutes = minutes;
            assert_eq!(config.full_rebuild_policy().is_ok(), valid, "{minutes} minutes");
        }
        config.full_rebuild_interval_minutes = 30;
        for (lanes, valid) in [(0, false), (1, true), (8, true), (9, false)] {
            config.full_rebuild_parallel_copy_lanes = lanes;
            assert_eq!(config.full_rebuild_policy().is_ok(), valid, "{lanes} lanes");
        }
        let parsed: crate::config::ImportSourceConfig = toml::from_str(
            "full_rebuild = false\nfull_rebuild_interval_minutes = 45\nfull_rebuild_parallel_copy_lanes = 1\n",
        )
        .expect("keys parse");
        let policy = parsed.full_rebuild_policy().unwrap();
        assert_eq!((policy.enabled, policy.interval.as_secs() / 60, policy.parallel_copy_lanes), (false, 45, 1));
    }

    #[cfg(target_os = "linux")]
    fn thread_nice() -> i32 {
        let stat = std::fs::read_to_string("/proc/thread-self/stat").expect("thread stat");
        // Fields after the command name: state is field 3, nice field 19.
        let after = stat.rsplit_once(')').expect("command name").1;
        after.split_whitespace().nth(16).expect("nice field").parse().expect("nice number")
    }

    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn rebuild_work_runs_at_low_priority_and_a_stop_ends_it() {
        // A build worker or operator may already run at a lower priority.
        let serving_nice = thread_nice();
        let run = run_at_low_priority(CancellationToken::new(), |_, report| async move {
            let worker = tokio::spawn(async { thread_nice() }).await.expect("worker");
            (report, thread_nice(), worker)
        })
        .await;
        let LowPriorityRun::Done((report, own, worker)) = run else { panic!("it ran") };
        assert!(report.cpu_lowered);
        assert_eq!((own, worker), (19, 19), "its workers inherit the lowered priority");
        // The serving thread is untouched.
        assert_eq!(thread_nice(), serving_nice);

        let stop = CancellationToken::new();
        let waiting = tokio::spawn(run_at_low_priority(stop.clone(), |_, _| std::future::pending::<()>()));
        tokio::time::sleep(Duration::from_millis(100)).await;
        stop.cancel();
        assert_eq!(waiting.await.unwrap(), LowPriorityRun::Stopped);
    }

    #[tokio::test]
    async fn a_stop_reports_only_after_blocking_work_has_finished_inside_the_grace() {
        let finished = Arc::new(AtomicBool::new(false));
        let stop = CancellationToken::new();
        let flag = Arc::clone(&finished);
        let waiting = tokio::spawn(run_at_low_priority(stop.clone(), move |_, _| async move {
            // SQLite finalisation, as it runs in `spawn_blocking`.
            tokio::task::spawn_blocking(move || {
                std::thread::sleep(Duration::from_millis(400));
                flag.store(true, Ordering::SeqCst);
            });
            std::future::pending::<()>().await;
        }));
        tokio::time::sleep(Duration::from_millis(100)).await;
        stop.cancel();
        assert_eq!(waiting.await.unwrap(), LowPriorityRun::Stopped);
        assert!(
            finished.load(Ordering::SeqCst),
            "the result came back while blocking work was still writing"
        );
    }

    /// Stands in for [`STOP_GRACE`], so that a test need not sit through it.
    const SHORT_GRACE: Duration = Duration::from_millis(200);

    /// A rebuild that gives way to a backup still holds the publication gate
    /// while it computes: the turn is free only when it has ended.
    #[tokio::test]
    async fn a_yield_waits_for_work_that_computes_past_the_grace() {
        let stop = CancellationToken::new();
        let ended = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&ended);
        let process = Arc::new(crate::runtime::shutdown::ShutdownBudget::system());
        let waiting = tokio::spawn(run_at_low_priority_within(process, SHORT_GRACE, stop.clone(), move |_, _| async move {
            std::thread::sleep(SHORT_GRACE + Duration::from_secs(1));
            flag.store(true, Ordering::SeqCst);
            std::future::pending::<()>().await;
        }));
        tokio::time::sleep(Duration::from_millis(200)).await;
        stop.cancel();
        assert_eq!(waiting.await.unwrap(), LowPriorityRun::Stopped);
        assert!(ended.load(Ordering::SeqCst), "the work was still running");
    }

    /// Work that reaches its result without another await has done it: a
    /// publication that committed is not run again.
    #[tokio::test]
    async fn work_that_finishes_after_the_stop_is_done() {
        let stop = CancellationToken::new();
        let waiting = tokio::spawn(run_at_low_priority(stop.clone(), |_, _| async {
            std::thread::sleep(Duration::from_millis(600));
            7
        }));
        tokio::time::sleep(Duration::from_millis(200)).await;
        stop.cancel();
        assert_eq!(waiting.await.unwrap(), LowPriorityRun::Done(7));
    }

    /// The route backfill waits on the source after the commit. A stop there
    /// ends the backfill, not the result of the import it follows.
    #[tokio::test]
    async fn a_stop_after_the_commit_keeps_the_result() {
        let stop = CancellationToken::new();
        let waiting = tokio::spawn(run_at_low_priority(stop.clone(), |stop, _| async move {
            let committed = 7;
            tokio::select! {
                biased;
                () = stop.cancelled() => {}
                () = std::future::pending::<()>() => {}
            }
            committed
        }));
        tokio::time::sleep(Duration::from_millis(200)).await;
        stop.cancel();
        assert_eq!(waiting.await.unwrap(), LowPriorityRun::Done(7));
    }

    #[tokio::test]
    async fn a_failure_after_a_stop_is_an_interruption_without_back_off() {
        let (rebuilder, _clock, store, _data) = rebuilder(true);
        let stop = CancellationToken::new();
        let outcome = rebuilder
            .consider(HistoryRefreshReason::TooManyChanges, &stop, |_, token| {
                stop.cancel();
                assert!(token.is_cancelled());
                std::future::ready(failed(HistoryRefreshReason::ImportFailed))
            })
            .await;
        assert!(matches!(outcome, RebuildOutcome::Interrupted), "{outcome:?}");
        let state = store.history_rebuild_state().unwrap();
        assert_eq!(state.last.map(|last| last.result), Some(RebuildResult::Interrupted));
        assert_eq!((state.next_attempt_ms, state.consecutive_failures), (None, 0));
    }

    #[tokio::test]
    async fn a_stopping_process_returns_while_the_work_computes_without_awaiting() {
        let stop = CancellationToken::new();
        let process = Arc::new(crate::runtime::shutdown::ShutdownBudget::system());
        process.begin();
        let started = std::time::Instant::now();
        assert_eq!(STOP_GRACE, Duration::from_secs(5));
        let waiting = tokio::spawn(run_at_low_priority_within(process, SHORT_GRACE, stop.clone(), |_, _| async {
            // A long synchronous stretch, as a page of projection is.
            std::thread::sleep(Duration::from_secs(20));
        }));
        tokio::time::sleep(Duration::from_millis(200)).await;
        stop.cancel();
        assert_eq!(waiting.await.unwrap(), LowPriorityRun::Stopped);
        assert!(
            started.elapsed() < Duration::from_secs(4),
            "the stop waited for the computation: {:?}",
            started.elapsed()
        );
    }

    /// How the fake source answers the count.
    #[derive(Clone, Copy)]
    enum FakeCount {
        /// Answers nothing after the connection is accepted.
        Silent,
        /// Answers the session, the limit and the estimate, never the count.
        Stalls,
        /// Answers everything; the count is this.
        Answers(i64),
    }

    /// A loopback PostgreSQL stand-in speaking just enough of the simple
    /// query protocol for the live count; it records every query it reads.
    async fn fake_source(mode: FakeCount) -> (crate::source_db_connection::ReadOnlySource, Arc<Mutex<Vec<String>>>) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        fn message(tag: u8, body: &[u8]) -> Vec<u8> {
            let mut out = vec![tag];
            out.extend_from_slice(&i32::try_from(body.len() + 4).unwrap().to_be_bytes());
            out.extend_from_slice(body);
            out
        }
        fn rows(columns: &[(&str, &str)]) -> Vec<u8> {
            let mut description = i16::try_from(columns.len()).unwrap().to_be_bytes().to_vec();
            let mut data = description.clone();
            for (name, value) in columns {
                description.extend_from_slice(name.as_bytes());
                description.push(0);
                description.extend_from_slice(&0_i32.to_be_bytes());
                description.extend_from_slice(&0_i16.to_be_bytes());
                description.extend_from_slice(&20_i32.to_be_bytes());
                description.extend_from_slice(&8_i16.to_be_bytes());
                description.extend_from_slice(&(-1_i32).to_be_bytes());
                description.extend_from_slice(&0_i16.to_be_bytes());
                data.extend_from_slice(&i32::try_from(value.len()).unwrap().to_be_bytes());
                data.extend_from_slice(value.as_bytes());
            }
            [message(b'T', &description), message(b'D', &data), message(b'C', b"SELECT 1\0"), message(b'Z', b"T")]
                .concat()
        }
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let queries = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&queries);
        tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let length = socket.read_i32().await.unwrap();
            let mut startup = vec![0; usize::try_from(length - 4).unwrap()];
            socket.read_exact(&mut startup).await.unwrap();
            socket.write_all(&[message(b'R', &0_i32.to_be_bytes()), message(b'Z', b"I")].concat()).await.unwrap();
            loop {
                let Ok(tag) = socket.read_u8().await else { return };
                let length = socket.read_i32().await.unwrap();
                let mut body = vec![0; usize::try_from(length - 4).unwrap()];
                socket.read_exact(&mut body).await.unwrap();
                if tag != b'Q' {
                    return;
                }
                let query = String::from_utf8_lossy(&body).trim_end_matches('\0').to_owned();
                seen.lock().unwrap().push(query.clone());
                let reply = match mode {
                    FakeCount::Silent => None,
                    _ if query.contains("reltuples") => Some(rows(&[("positions", "15600000"), ("charges", "240000")])),
                    FakeCount::Stalls if query.contains("COUNT(") => None,
                    FakeCount::Answers(count) if query.contains("COUNT(") => {
                        Some(rows(&[("rows", count.to_string().as_str())]))
                    }
                    _ => Some([message(b'C', b"SET\0"), message(b'Z', b"T")].concat()),
                };
                match reply {
                    Some(reply) => socket.write_all(&reply).await.unwrap(),
                    None => std::future::pending::<()>().await,
                }
            }
        });
        let source = crate::source_db_connection::ReadOnlySource::parse(&format!(
            "postgresql://reader@127.0.0.1:{port}/sourcedb"
        ))
        .unwrap();
        (source, queries)
    }

    async fn count_live(
        source: &crate::source_db_connection::ReadOnlySource,
        stop: &CancellationToken,
        statement_timeout: Duration,
    ) -> LiveSourceRows {
        let password = crate::credentials::SourceDbPassword::from_bytes(b"fixture-password").unwrap();
        let limits = crate::source_db_reader::SourceDbReadLimits {
            connect_timeout: Duration::from_secs(2),
            ..Default::default()
        };
        read_live_source_rows_within(source, &password, 1, limits, stop, statement_timeout, Duration::from_secs(10))
            .await
    }

    /// Finding: the start's live count ignored the rebuild's cancellation and
    /// ran under the two-hour COPY timeout, so a backup waiting for the
    /// rebuild to stop could wait that long. Stopped while the source says
    /// nothing, the count returns at once.
    #[tokio::test]
    async fn the_live_count_stops_with_the_rebuild() {
        let (source, _) = fake_source(FakeCount::Silent).await;
        let stop = CancellationToken::new();
        let cancel = stop.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(200)).await;
            cancel.cancel();
        });
        let started = std::time::Instant::now();
        let counted =
            tokio::time::timeout(Duration::from_secs(5), count_live(&source, &stop, LIVE_COUNT_STATEMENT_TIMEOUT))
                .await
                .expect("the count held up the stop");
        assert_eq!(counted, LiveSourceRows::Stopped);
        assert!(started.elapsed() < Duration::from_secs(2), "{:?}", started.elapsed());
    }

    /// Finding: a count that does not finish fell back to the stale
    /// checkpoint. The count runs under a short server-side statement
    /// timeout and its own reply deadline, and a count that does not finish
    /// leaves PostgreSQL's catalogue estimate (every car's positions and
    /// charge samples, never under the car's own).
    #[tokio::test]
    async fn a_count_that_does_not_finish_sizes_from_the_catalogue_estimate() {
        assert!(LIVE_COUNT_STATEMENT_TIMEOUT <= Duration::from_secs(30));
        assert!(LIVE_COUNT_BUDGET <= Duration::from_secs(60));
        let (source, queries) = fake_source(FakeCount::Stalls).await;
        let stop = CancellationToken::new();
        let started = std::time::Instant::now();
        let counted = tokio::time::timeout(Duration::from_secs(8), count_live(&source, &stop, Duration::from_millis(300)))
            .await
            .expect("the count ended within its own deadline");
        assert_eq!(counted, LiveSourceRows::Estimated(15_840_000));
        assert!(started.elapsed() < Duration::from_secs(5), "{:?}", started.elapsed());
        let queries = queries.lock().unwrap().clone();
        assert!(
            queries.iter().any(|query| query == "SET LOCAL statement_timeout = '300ms'"),
            "the server bounds the count too: {queries:?}"
        );

        let (source, _) = fake_source(FakeCount::Answers(12_639_700)).await;
        assert_eq!(
            count_live(&source, &stop, LIVE_COUNT_STATEMENT_TIMEOUT).await,
            LiveSourceRows::Counted(12_639_700)
        );
    }
}
