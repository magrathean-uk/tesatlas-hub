// SPDX-License-Identifier: AGPL-3.0-only

//! Supervisor logic: it owns the collector slot, keeps the API serving from
//! Closed, Pending and after a collector failure, starts the collector inside
//! an Open window, restarts it with backoff, and stops it at the deadline with
//! no operator (design 2.7 and 2.8).
//!
//! The logic is synchronous and driven by `step`; the service wiring (T10)
//! calls it about every `next_wakeup_seconds`. The collector itself and its
//! lease are behind `CollectorSlot`, which T10 implements over the real
//! collector and `maintenance.rs` lease functions.

use std::sync::Arc;

use super::{
    EXCHANGE_GRACE_SECONDS, EXCHANGE_WRITE_MARGIN_SECONDS, SUPERVISOR_POLL_SECONDS,
    gate::writes_in_progress,
    controller::WindowController,
    custody::CredentialCustody,
    refusal::Refusal,
    state::{CloseReason, Gap, Phase},
};

/// A snapshot of the current collector run's stall candidates, in epoch seconds.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct StallReport {
    pub finished: Vec<Gap>,
    pub current: Option<i64>,
}

pub trait CollectorSlot {
    /// Starts the collector (taking the lease). It must stop sending when the
    /// egress gate stops issuing permits.
    fn start(&mut self, deadline_wall: i64) -> Result<(), String>;
    /// False once the collector has exited or failed.
    fn is_running(&mut self) -> bool;
    /// Reports stalls from the last run until the next successful start.
    /// A slot without progress reporting returns an empty snapshot.
    fn stalls(&self) -> StallReport {
        StallReport::default()
    }
    /// Take a hint that the last run committed a closed drive or charge.
    /// Only the store determines whether coverage can actually advance.
    fn take_session_closed(&self) -> bool {
        false
    }
    /// Signals the collector to stop; idempotent.
    fn stop(&mut self);
    /// Signals the collector to stop by `deadline`, the end of the time the
    /// caller waits for it (STREAM-STOP-ALLOWANCE): the collector's stop sizes
    /// its writes to it. A slot without a use for it stops as [`Self::stop`].
    fn stop_within(&mut self, deadline: std::time::Instant) {
        let _ = deadline;
        self.stop();
    }
    /// Releases the collector lease; idempotent.
    fn release_lease(&mut self) -> Result<(), String>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepReport {
    pub phase: Phase,
    pub collector_running: bool,
    /// Set when this step completed a close.
    pub closed: Option<CloseReason>,
    pub fault: Option<Refusal>,
}

const BACKOFF_BASE_SECONDS: u64 = 2;
const BACKOFF_CAP_SECONDS: u64 = 60;

pub struct Supervisor<S: CollectorSlot> {
    controller: Arc<WindowController>,
    slot: S,
    failures: u32,
    retry_at_mono: u64,
    started_at_mono: Option<u64>,
    slot_grant_digest: Option<String>,
    gap_start: Option<i64>,
    /// Whether this window's drive grace has had its one run: started at
    /// once, with no backoff, in place of the run that held its permits to
    /// the signed end.
    grace_run: bool,
    /// An owner sign-in's claim on the credential vault (M02-T12): while it
    /// is requested the collector is stopped and not started.
    custody: CredentialCustody,
}

impl<S: CollectorSlot> Supervisor<S> {
    pub fn new(controller: Arc<WindowController>, slot: S) -> Self {
        Self {
            controller,
            slot,
            failures: 0,
            retry_at_mono: 0,
            started_at_mono: None,
            slot_grant_digest: None,
            gap_start: None,
            grace_run: false,
            custody: CredentialCustody::process_wide().clone(),
        }
    }

    /// The supervisor with a custody record of its own (tests).
    pub fn with_custody(mut self, custody: CredentialCustody) -> Self {
        self.custody = custody;
        self
    }

    pub fn slot(&self) -> &S {
        &self.slot
    }

    pub fn controller(&self) -> &Arc<WindowController> {
        &self.controller
    }

    /// Clears the start backoff (failure count and retry deadline) so the next
    /// step may start the collector at once. The pending gap and the custody
    /// record are kept: time without a collector stays recorded (M02-T24).
    pub fn reset_start_backoff(&mut self) {
        self.failures = 0;
        self.retry_at_mono = 0;
        self.started_at_mono = None;
    }

    fn note_failure(&mut self, wall: i64, mono: u64) {
        self.failures = self.failures.saturating_add(1);
        let delay = (BACKOFF_BASE_SECONDS << self.failures.min(5)).min(BACKOFF_CAP_SECONDS);
        self.retry_at_mono = mono + delay;
        self.gap_start.get_or_insert(wall);
    }

    fn end_gap(&mut self, end: i64) {
        if let Some(start) = self.gap_start.take() {
            let _ = self.controller.record_gap(start, end);
        }
    }

    fn record_slot_stalls(&self, grant_digest: Option<&str>, report: &mut StepReport) {
        if let Some(digest) =
            grant_digest.filter(|digest| Some(*digest) == self.slot_grant_digest.as_deref())
            && let Err(refusal) = self.controller.record_stalls(digest, self.slot.stalls())
        {
            report.fault = Some(refusal);
        }
    }

    /// One pass: tick the controller, then act on the phase.
    pub fn step(&mut self) -> StepReport {
        let clock = self.controller.clock().clone();
        let wall = clock.wall();
        let mono = clock.mono();
        let session_closed = self.controller.is_always_on() && self.slot.take_session_closed();
        let tick = self.controller.tick_after_collection(session_closed);
        let after = clock.wall();
        let status = self.controller.status();
        // In a window armed with a drive grace a gap ends, and a closing
        // window's exchange grace is timed, at the reading taken after the
        // tick: a slow tick (a time probe, a drive reading) is time without a
        // collector, and the step's own reading may predate a clock
        // correction the tick's close already took. A normal window uses the
        // step's reading.
        let now = if status.drive_grace_seconds.is_some_and(|grace| grace > 0) {
            after
        } else {
            wall
        };
        let mut report = StepReport {
            phase: status.phase,
            collector_running: false,
            closed: None,
            fault: tick.err(),
        };
        let grant_digest = status.grant_digest.as_deref();
        if matches!(status.phase, Phase::Open | Phase::Closing) {
            self.record_slot_stalls(grant_digest, &mut report);
        }
        match status.phase {
            Phase::Closed | Phase::Pending => {
                if self.slot.is_running() {
                    self.slot.stop();
                }
                self.reset_start_backoff();
                self.gap_start = None;
                self.grace_run = false;
            }
            Phase::Open if self.custody.requested() => {
                // An owner sign-in needs the vault: the collector stops and
                // stays stopped until the sign-in lets custody go.
                if self.slot.is_running() {
                    self.slot.stop();
                }
                self.started_at_mono = None;
                self.gap_start.get_or_insert(wall);
            }
            Phase::Open => {
                // The window entered its drive grace: the run that held its
                // permits to the signed end is stopped, and one new run
                // starts at once under permits that end at the grace end.
                // The run's permits ended at the signed end, so the pause
                // from there to the grace run's start is a gap, not coverage.
                let grace_start = status.in_drive_grace && !self.grace_run;
                if grace_start && (self.slot.is_running() || self.started_at_mono.is_some()) {
                    let signed_end = status.deadline.map_or(wall, |end| end.min(wall));
                    self.gap_start.get_or_insert(signed_end);
                }
                let stopping = grace_start && self.slot.is_running() && {
                    self.slot.stop();
                    self.started_at_mono = None;
                    self.slot.is_running()
                };
                if stopping {
                    // The next step starts the grace run once this one exited.
                } else if self.slot.is_running() {
                    self.end_gap(now);
                    // The slot reports running as soon as it spawns the task. Only
                    // a sustained run clears the backoff from previous failures.
                    if self.started_at_mono.is_some_and(|started| {
                        mono.saturating_sub(started) >= BACKOFF_CAP_SECONDS
                    }) {
                        self.failures = 0;
                    }
                } else {
                    if self.started_at_mono.take().is_some() {
                        self.note_failure(wall, mono);
                    }
                    if mono >= self.retry_at_mono || grace_start {
                        // The run can finish after the first snapshot above.
                        // Save its final report before start replaces it.
                        self.record_slot_stalls(grant_digest, &mut report);
                        let deadline = status.drive_grace_until.or(status.deadline).unwrap_or(wall);
                        if self.controller.prepare_collector_start()
                            && self.slot.start(deadline).is_ok()
                        {
                            self.slot_grant_digest = grant_digest.map(str::to_owned);
                            self.end_gap(now);
                            self.started_at_mono = Some(mono);
                            self.grace_run |= status.in_drive_grace;
                        } else {
                            report.phase = self.controller.status().phase;
                            self.note_failure(wall, mono);
                        }
                    } else {
                        self.gap_start.get_or_insert(wall);
                    }
                }
                report.collector_running = self.slot.is_running();
            }
            Phase::Closing => {
                self.started_at_mono = None;
                self.slot.stop();
                let closing_at = status.closing_at.unwrap_or(now);
                let gate = self.controller.gate();
                // M02-T13 round 2: the window is handed back within the
                // grace, whatever a sign-in is doing. At the lapse every
                // exchange permit is cancelled, so no further write begins
                // under it (each write checks its permit through the write
                // fence); a write already past its check may finish until
                // the handback deadline, and no later.
                let lapse_at = closing_at + EXCHANGE_GRACE_SECONDS - EXCHANGE_WRITE_MARGIN_SECONDS;
                let handback_by = closing_at + EXCHANGE_GRACE_SECONDS - SUPERVISOR_POLL_SECONDS;
                if now >= lapse_at {
                    gate.lapse_exchanges();
                }
                // Read after the permits are cancelled: a write counted here
                // passed its check before, and none can begin after.
                let writing = gate.permits_held() && writes_in_progress() > 0;
                let exchanging = now < lapse_at && gate.exchange_in_flight();
                if (!exchanging && !writing) || now >= handback_by {
                    if let Some(start) = self.gap_start.take() {
                        let _ = self.controller.record_closing_gap(start);
                    }
                    // The lease is released before the handback is written
                    // and the host claim let go; only then is the window Closed.
                    if self.slot.release_lease().is_ok() {
                        self.record_slot_stalls(grant_digest, &mut report);
                        match self.controller.finish_close() {
                            Ok(Some(handback)) => {
                                report.closed = Some(handback.reason);
                                report.phase = Phase::Closed;
                            }
                            Ok(None) => report.phase = Phase::Closed,
                            Err(refusal) => report.fault = Some(refusal),
                        }
                    }
                }
            }
        }
        // Custody is handed over only once the collector has exited, and
        // with it released the vault.
        if self.custody.requested() && !self.slot.is_running() {
            self.custody.grant_if_requested();
        }
        report
    }
}
