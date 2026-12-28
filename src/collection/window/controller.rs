// SPDX-License-Identifier: AGPL-3.0-only

//! The Hub-side window controller: trust, open, tick, close, resume, handback
//! and import admission (design 2.3 to 2.10, rulings R1 to R4).
//!
//! The controller is synchronous and clock-injected. A supervisor (see
//! `supervisor.rs`) calls `tick` and `finish_close`; the egress gate is opened
//! and closed only from here. There is no extend operation: a window ends at
//! its original hard expiry, restart never moves it, and a longer window needs
//! a new grant with a new sequence number.

use std::{
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicBool, Ordering},
    },
};

use crate::db::{
    CoverageError, WindowCoverage, coverage_gaps_from_seconds, coverage_unreconciled_in,
    coverage_unreconciled_pending, mark_coverage_unreconciled, open_coverage_store,
    record_coverage_handback, record_coverage_open, seal_restored_open_windows,
    seal_restored_windows_before_start,
    lineage_publication_probe, AlwaysOnSealReport, begin_always_on_era, end_always_on_recording,
    seal_always_on_coverage, store_holds_login,
};

use super::{
    ALWAYS_ON_HORIZON_SECONDS, ALWAYS_ON_RENEW_SECONDS,
    ALWAYS_ON_SEAL_CHECK_SECONDS, BOOT_TIME_TOLERANCE_SECONDS,
    CLOCK_FLOOR_EPOCH_SECONDS, DRIFT_TOLERANCE_SECONDS, NTP_MAX_OFFSET_SECONDS,
    NTP_RECHECK_SECONDS, SUPERVISOR_POLL_SECONDS,
    anchor::AnchorStore,
    claim::{FileLock, HostClaim, LockMode},
    clock::{
        ClockGuard, ClockVerdict, NTP_FAILURE_SPAN_SECONDS, NTP_MAX_FAILURES, NTP_RETRY_SECONDS,
        OffsetProbe, ProbeFailure, WindowClock, deadline_mono_for,
    },
    gate::{EgressGate, GraceArm},
    grant::{GrantBody, SignedGrant, TrustDocument},
    ledger::Line,
    refusal::Refusal,
    state::{
        CloseReason, Gap, GraceDrive, GraceJournal, Handback, HighWater, HubEntry, Loaded, Phase,
        TrustRecord, WindowState, WindowStore,
    },
};

/// How long a time probe in the drive grace may take to answer, the service
/// probe's receive timeout (`NTP_TIMEOUT`, private to the operator authority):
/// one slower (its name resolution included) counts as not driving.
const GRACE_PROBE_BOUND_SECONDS: u64 = 5;

/// Per-table Hub high-water marks for the handback record. The store-backed
/// implementation belongs to the service wiring (T10); a source that cannot
/// say returns `HighWater::default()`.
pub trait HandbackSource: Send + Sync {
    fn high_water(&self) -> HighWater;

    /// The newest row the Hub collected itself with an instant in
    /// `[from_ms, until_ms)`. A stall or restart gap starts after it, so the next
    /// import never tombstones a Hub row collected between the last persisted
    /// tick and the stop (review finding #39). A source that cannot read the
    /// store says `Unknown`.
    fn newest_row(&self, _from_ms: i64, _until_ms: i64) -> NewestHubRow {
        NewestHubRow::Unknown
    }

    /// Whether the collector's current state holds an open drive, and which:
    /// at the signed expiry the drive grace starts only on one. A source that
    /// cannot say returns `Unknown`, which the window treats as not driving.
    fn drive_activity(&self) -> DriveActivity {
        DriveActivity::Unknown
    }

    /// Whether `drive` is still open: the grace lasts only while the drive
    /// that qualified at expiry does. `None` when the store cannot say, which
    /// the window treats as closed.
    fn drive_open(&self, _drive: &GraceDrive) -> Option<bool> {
        None
    }
}

/// The car's drive state as the collector's current state records it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DriveActivity {
    /// The store cannot be read.
    Unknown,
    /// No drive is open.
    NotDriving,
    /// A drive is open: the first by vehicle when several are.
    Driving(GraceDrive),
}

/// What the store says about the Hub's own rows in an interval.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NewestHubRow {
    /// The store cannot be read; the interval's rows are not known.
    Unknown,
    /// The Hub holds no row of its own in the interval.
    Absent,
    /// The instant, in milliseconds, of the newest such row.
    At(i64),
}

#[derive(Debug, Default, Clone, Copy)]
pub struct NoHighWater;

impl HandbackSource for NoHighWater {
    fn high_water(&self) -> HighWater {
        HighWater::default()
    }

    /// No store, so no Hub row.
    fn newest_row(&self, _from_ms: i64, _until_ms: i64) -> NewestHubRow {
        NewestHubRow::Absent
    }
}

#[derive(Debug, Clone)]
pub struct WindowConfig {
    /// `<data dir>/window`.
    pub dir: PathBuf,
    /// The fixed per-user claim path outside the data directory.
    pub claim_path: PathBuf,
    /// This host's id (T02's host id function; tests inject it).
    pub host_id: String,
}

pub struct WindowDeps {
    pub clock: Arc<dyn WindowClock>,
    pub anchor: Arc<dyn AnchorStore>,
    pub probe: Arc<dyn OffsetProbe>,
    pub gate: EgressGate,
    pub handback: Arc<dyn HandbackSource>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResumeOutcome {
    /// No issuer is trusted yet.
    Fresh,
    Closed,
    /// The window carried on to its original deadline.
    Resumed(Phase),
    /// The window was closed at start; the handback is written.
    ClosedAtStart(CloseReason),
    /// Trust exists but state or ledger cannot be verified; opens are refused
    /// until `window trust` is rerun with a newer epoch.
    Faulted,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowStatus {
    pub trusted: bool,
    pub faulted: bool,
    pub phase: Phase,
    pub close_reason: Option<CloseReason>,
    pub seq: Option<u64>,
    pub grant_digest: Option<String>,
    pub starts_at: Option<i64>,
    pub deadline: Option<i64>,
    pub opened_at: Option<i64>,
    pub closing_at: Option<i64>,
    pub last_handback: Option<Handback>,
    /// Finished local stall candidates, in epoch seconds.
    pub stalls: Vec<Gap>,
    /// The start of an ongoing candidate, in epoch seconds.
    pub stall_from: Option<i64>,
    /// The grant's signed drive grace, when it carries one.
    pub drive_grace_seconds: Option<i64>,
    /// Whether the window is past its signed expiry in its drive grace.
    pub in_drive_grace: bool,
    /// The drive grace end while in grace.
    pub drive_grace_until: Option<i64>,
    /// Always-on collection (`[collector] mode = "always_on"`): no window,
    /// the phase reads Open for as long as the service runs.
    pub always_on: bool,
}

/// Held for the whole of an import; it blocks `window open` (`import_running`).
#[derive(Debug)]
pub struct ImportGuard {
    _lock: FileLock,
}

struct Inner {
    state: WindowState,
    trust: Option<TrustRecord>,
    guard: Option<ClockGuard>,
    claim: Option<HostClaim>,
    /// The last time probe attempt, measured or not.
    last_ntp_mono: Option<u64>,
    /// Missed time probes in a row since the last good measurement.
    ntp_failures: u32,
    /// When the current run of missed probes began.
    ntp_failing_since: Option<u64>,
    fault: bool,
    last_handback: Option<Handback>,
    /// When (monotonic) the last tick began: in a drive grace the next one
    /// is due a supervisor poll after it, not after the tick ended.
    tick_started_mono: Option<u64>,
    /// Always-on collection's own state; unused by the window model.
    always_on: AlwaysOnState,
}

#[path = "delivery_note.rs"]
mod delivery_note;

/// What always-on collection keeps between ticks.
#[derive(Debug, Default)]
struct AlwaysOnState {
    /// The wall deadline the gate was last opened to.
    until: Option<i64>,
    /// The store records where always-on collection began (checked once per
    /// process; tried again while the data directory holds no store).
    era_recorded: bool,
    /// Each vehicle's sessions mark whose drives and charges are all sealed:
    /// the store is read again for a vehicle only once its mark moves.
    settled: std::collections::BTreeMap<String, String>,
    /// When (monotonic) the store was last checked for a seal.
    checked_mono: Option<u64>,
    /// When (monotonic) the store was last looked over for cars that cannot
    /// be fetched; `None` asks for a look at once.
    delivery_noted_mono: Option<u64>,
    /// The busy claim was logged; cleared once the claim is taken.
    busy_logged: bool,
    /// The host-wide claim on the stored Tesla login (H4 and H5 of the second
    /// always-on review), when the controller checks logins.
    login: Option<super::LoginClaim>,
    /// Another Hub holds or owns the stored login: the gate stays shut.
    login_blocked: bool,
    /// The login and the reason that were last logged: each reason is logged
    /// once for a login, not every minute.
    login_refusal: Option<([u8; 32], super::LoginClaimRefusal)>,
    /// When (monotonic) the login claim was last checked.
    login_checked_mono: Option<u64>,
}

/// Always-on collection runs only where the configuration allows it: never on
/// macOS, whose Hub collects inside collection windows. The controller holds
/// this itself, so a library caller that builds an always-on controller on
/// macOS gets a gate that never opens.
fn always_on_permitted() -> bool {
    !cfg!(target_os = "macos")
}

pub struct WindowController {
    host_id: String,
    claim_path: PathBuf,
    store: WindowStore,
    clock: Arc<dyn WindowClock>,
    anchor: Arc<dyn AnchorStore>,
    probe: Arc<dyn OffsetProbe>,
    gate: EgressGate,
    handback: Arc<dyn HandbackSource>,
    inner: Mutex<Inner>,
    /// Always-on collection: no trust, anchor, time probe, grant or host
    /// claim; the gate is held open and the supervisor keeps the collector
    /// running (non-macOS builds only; the configuration refuses it on macOS).
    always_on: bool,
    /// Always-on collection sealed coverage since the supervisor last asked,
    /// or `window open` sealed a restore's without opening a window (#477):
    /// the handback publication plans the next 1.4 head.
    coverage_sealed: AtomicBool,
    /// The window model: a window a restored store left open may still wait
    /// for its seal, which this start has not written (#477). It is outside
    /// `inner`, which `window trust` replaces, and changes only under its lock.
    restore_unsealed: AtomicBool,
    /// That seal has failed since this start: its error is logged once, not
    /// per retry, and a window it holds back retries at the poll interval.
    restore_seal_failed: AtomicBool,
    /// Always-on collection: the host-wide directory of login claims; `None`
    /// checks no login (library and test controllers).
    login_claims: Option<PathBuf>,
}

/// One time probe, read against the offset limit.
#[derive(Debug, Clone, Copy)]
enum Reading {
    Good,
    /// A measured offset over the limit: refuses or closes at once.
    Bad(f64),
    /// No measurement: tolerated a few times in a row (DEC-131).
    Missed(ProbeFailure),
}

fn read_probe(result: Result<f64, ProbeFailure>) -> Reading {
    match result {
        Ok(offset) if !offset.is_finite() => Reading::Missed(ProbeFailure::BadReply),
        Ok(offset) if offset.abs() <= NTP_MAX_OFFSET_SECONDS => Reading::Good,
        Ok(offset) => Reading::Bad(offset),
        Err(failure) => Reading::Missed(failure),
    }
}

fn parse_anchor(value: &str) -> Option<(u64, u64)> {
    let value = value.strip_suffix(":open").or_else(|| value.strip_suffix(":closed")).unwrap_or(value);
    let (epoch, seq) = value.split_once(':')?;
    Some((epoch.parse().ok()?, seq.parse().ok()?))
}

fn ledger_synced(ledger: &[Line<HubEntry>]) -> bool {
    matches!(
        ledger.last().map(|line| &line.entry),
        None | Some(HubEntry::Trusted { .. } | HubEntry::Closed { .. })
    )
}

/// The store's record of a handback, in milliseconds. A window that never
/// opened (`opened_at` absent) covers nothing and has no record.
pub fn handback_coverage(handback: &Handback) -> Option<WindowCoverage> {
    let opened_at = handback.opened_at?;
    let milliseconds = |seconds: i64| seconds.checked_mul(1000);
    Some(WindowCoverage {
        seq: i64::try_from(handback.seq).ok()?,
        grant_digest: handback.grant_digest.clone(),
        opened_at_ms: milliseconds(opened_at)?,
        closed_at_ms: milliseconds(handback.closed_at)?,
        gaps: coverage_gaps_from_seconds(
            handback.gaps.iter().map(|gap| (gap.start, gap.end)),
        )
        .ok()?,
    })
}

#[cfg(test)]
thread_local! {
    /// Fails the next coverage handback write on this thread (tests).
    static FAIL_COVERAGE_HANDBACK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Fails the next coverage handback write on the calling thread (tests).
#[cfg(test)]
pub(crate) fn fail_next_coverage_handback() {
    FAIL_COVERAGE_HANDBACK.with(|fail| fail.set(true));
}

/// Writes a window's handback into the coverage of the store in `dir`. When
/// the write fails the window is recorded unreconciled for that store, which
/// refuses every planned physical head until a later write succeeds
/// (M03-T22): a head planned before the window is never served after its
/// handback. Returns whether the write succeeded.
pub(crate) fn write_coverage_handback(dir: &Path, window: &WindowCoverage) -> bool {
    let written = (|| -> Result<(), CoverageError> {
        #[cfg(test)]
        if FAIL_COVERAGE_HANDBACK.with(|fail| fail.replace(false)) {
            return Err(CoverageError::Malformed(
                "a forced coverage handback failure".to_owned(),
            ));
        }
        if let Some(connection) = open_coverage_store(dir)? {
            record_coverage_handback(&connection, window)?;
        }
        Ok(())
    })();
    if let Err(error) = &written {
        mark_coverage_unreconciled(dir, window.seq);
        tracing::warn!(
            seq = window.seq,
            %error,
            "the window's handback did not reach the store's coverage; the 1.4 heads are \
             refused until it does"
        );
    }
    written.is_ok()
}

/// Writes every handback `ledger` holds into the coverage of the store in
/// `dir`; each is idempotent. Returns whether all reached it.
fn write_ledger_handbacks(dir: &Path, ledger: &[Line<HubEntry>]) -> bool {
    let mut written = true;
    for line in ledger {
        if let HubEntry::Closed { handback } = &line.entry
            && let Some(window) = handback_coverage(handback)
        {
            written &= write_coverage_handback(dir, &window);
        }
    }
    written
}

/// The windows open in the store (grant sequence and digest), in sequence
/// order; none when the store has no coverage table yet.
fn open_coverage_windows(connection: &rusqlite::Connection) -> Result<Vec<(i64, String)>, CoverageError> {
    if !connection.table_exists(None, "collection_coverage")? {
        return Ok(Vec::new());
    }
    let mut statement = connection.prepare(
        "SELECT seq, grant_digest FROM collection_coverage WHERE closed_at_ms IS NULL ORDER BY seq",
    )?;
    let windows = statement
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<Result<_, _>>()?;
    Ok(windows)
}

/// The store's identity (sequence and grant digest) of the window `state`
/// holds Pending.
fn pending_window(state: &WindowState) -> Option<(i64, String)> {
    let grant = state.grant.as_ref().filter(|_| state.phase == Phase::Pending)?;
    Some((i64::try_from(grant.body.seq).ok()?, state.grant_digest.clone()?))
}

/// The sequences of the windows in `open` that only a restore's seal can
/// close: neither this host's `own` nor one whose handback `ledger` holds.
fn restored_windows(
    open: &[(i64, String)],
    own: Option<&(i64, String)>,
    ledger: &[Line<HubEntry>],
) -> Vec<i64> {
    let handed_back: Vec<(i64, String)> = ledger
        .iter()
        .filter_map(|line| match &line.entry {
            HubEntry::Closed { handback } => handback_coverage(handback),
            _ => None,
        })
        .map(|window| (window.seq, window.grant_digest))
        .collect();
    open.iter()
        .filter(|window| own != Some(*window) && !handed_back.contains(window))
        .map(|(seq, _)| *seq)
        .collect()
}

/// The owner's hand-back (third always-on review) at `now_ms`: a Hub started
/// on a configuration that does not collect always-on (collection windows, or
/// a history-only Hub with no collector at all) is no longer the recorder of
/// the store in `data_dir`, so imports from the source run again under the
/// window rules. The always-on era closes at that instant
/// ([`end_always_on_recording`]): open sessions close at their last recorded
/// evidence and the Hub seals the last of its rows. A later always-on start
/// begins a new era. A store that cannot be opened keeps its state and is
/// handed back at the next such start. `None` when the store was not the
/// recorder; else what the closing seal sealed (its 1.4 heads are planned
/// again when it sealed anything).
pub fn hand_back_always_on_recording(data_dir: &Path, now_ms: i64) -> Option<AlwaysOnSealReport> {
    try_hand_back_always_on_recording(data_dir, now_ms)
        .ok()
        .flatten()
}

/// The service must distinguish an idle store from a failed transaction
/// before it starts a history refresh or opens a listener.
pub(crate) fn try_hand_back_always_on_recording(
    data_dir: &Path,
    now_ms: i64,
) -> Result<Option<AlwaysOnSealReport>, CoverageError> {
    let ended = open_coverage_store(data_dir).and_then(|connection| match connection {
        Some(connection) => end_always_on_recording(&connection, now_ms),
        None => Ok(None),
    });
    match ended {
        Ok(Some(report)) => {
            tracing::info!(
                at_ms = now_ms,
                sealed = report.sealed.len(),
                "always-on recording handed back: this Hub collects in windows again and its source \
                 database may be imported again"
            );
            Ok(Some(report))
        }
        Ok(None) => Ok(None),
        Err(error) => {
            tracing::warn!(
                %error,
                "always-on recording could not be handed back; the next start that does not collect \
                 always-on retries"
            );
            Err(error)
        }
    }
}

fn last_handback(ledger: &[Line<HubEntry>]) -> Option<Handback> {
    ledger.iter().rev().find_map(|line| match &line.entry {
        HubEntry::Closed { handback } => Some(handback.clone()),
        _ => None,
    })
}

impl WindowController {
    /// Builds the controller and resumes whatever the data directory holds
    /// (design 2.9). It never fails: an unverifiable store is reported as
    /// `Faulted` and refuses every open.
    pub fn start(config: WindowConfig, deps: WindowDeps) -> (Self, ResumeOutcome) {
        let controller = Self::build(config, deps, false);
        let outcome = {
            let mut inner = controller.lock();
            controller.resume_locked(&mut inner)
        };
        // The ledger's handbacks reach the store before a window left open
        // in it is sealed as a restore's (M03-T22); one that cannot, and a
        // seal that fails (#477), keep the store's heads refused and are
        // retried by the supervisor. A window resumed Pending or Open defers
        // the handbacks until it closes (DEC-140).
        if outcome == ResumeOutcome::Faulted {
            controller.restore_unsealed.store(false, Ordering::SeqCst);
        } else if controller.window_active() {
            controller.defer_coverage_reconciliation();
        } else {
            controller.reconcile_coverage();
        }
        controller.hand_back_always_on_recording();
        (controller, outcome)
    }

    /// The owner's hand-back at a windows-mode start: see
    /// [`hand_back_always_on_recording`].
    fn hand_back_always_on_recording(&self) {
        if let (Some(dir), Some(now_ms)) = (self.data_dir(), self.clock.wall().checked_mul(1000)) {
            hand_back_always_on_recording(&dir, now_ms);
        }
    }

    /// Builds the controller for always-on collection. Nothing of the window
    /// model is read or needed: no trust document, consumption anchor, time
    /// probe or grant. The window directory's state is left as it is and no
    /// window is resumed; the handbacks its ledger already holds still reach
    /// the store, and a window a restored store left open is sealed, exactly
    /// as at a start with no window open here. The gate opens only while this
    /// controller holds the per-user host claim the window path takes, so a
    /// second Hub of the same user (another data directory) neither collects
    /// nor refreshes; it takes the claim when the first one lets it go. The
    /// process lifetime lock and the collector lease still apply. The anchor
    /// and probe in `deps` are never called.
    pub fn start_always_on(config: WindowConfig, deps: WindowDeps) -> Self {
        Self::start_always_on_with_login_claims(config, deps, None)
    }

    /// [`Self::start_always_on`] that also holds the host-wide claim on the
    /// stored Tesla login in `login_claims` (the service passes
    /// [`super::login_claim_dir`] of its per-user claim): while another Hub on this host
    /// holds that login, or it belongs to another data directory, the gate
    /// stays shut, whatever the per-user claim says (H4 and H5 of the second
    /// always-on review).
    pub fn start_always_on_with_login_claims(
        config: WindowConfig,
        deps: WindowDeps,
        login_claims: Option<PathBuf>,
    ) -> Self {
        let mut controller = Self::build(config, deps, true);
        controller.login_claims = login_claims;
        if controller.reconcile_coverage() {
            controller.seal_restored_coverage();
        }
        {
            let mut inner = controller.lock();
            if controller.claim_always_on(&mut inner, false) {
                controller.record_always_on_era(&mut inner);
            }
        }
        controller
    }

    /// Whether this controller runs always-on collection.
    pub fn is_always_on(&self) -> bool {
        self.always_on
    }

    /// Setup and recovery can replace the login just after a tick. Never
    /// launch a collector on a cached claim or before its import fence is
    /// durable. With no login the gate stays available for setup.
    pub(super) fn prepare_collector_start(&self) -> bool {
        if !self.always_on || self.login_claims.is_none() {
            return true;
        }
        let mut inner = self.lock();
        if !self.claim_always_on(&mut inner, true) {
            return false;
        }
        self.record_always_on_era(&mut inner);
        inner.always_on.era_recorded
    }

    /// Whether always-on collection, or a `window open` that opened no window
    /// (#477), sealed coverage since the last call: the supervisor then runs
    /// the handback publication.
    pub fn take_coverage_sealed(&self) -> bool {
        self.coverage_sealed.swap(false, Ordering::SeqCst)
    }

    /// Takes the per-user host claim (the one a window holds while it runs)
    /// when this controller does not hold it yet, and keeps the gate open
    /// while it does. Without it the gate is shut: another Hub of this user
    /// collects. Returns whether the claim is held.
    fn claim_always_on(&self, inner: &mut Inner, starting: bool) -> bool {
        if inner.claim.is_none() {
            let claimed = if always_on_permitted() {
                HostClaim::acquire(&self.claim_path)
            } else {
                Err(Refusal::AlwaysOn)
            };
            match claimed {
                Ok(claim) => {
                    inner.claim = Some(claim);
                    inner.always_on.busy_logged = false;
                    tracing::info!("always-on collection: this Hub holds the user's collection claim");
                }
                Err(refusal) => {
                    if !inner.always_on.busy_logged {
                        inner.always_on.busy_logged = true;
                        tracing::warn!(
                            code = refusal.code(),
                            "always-on collection: the collection claim is not held (another Hub of \
                             this user collects, or always-on is not available here); this Hub \
                             neither collects nor refreshes until it is"
                        );
                    }
                    self.gate.close();
                    inner.always_on.until = None;
                    return false;
                }
            }
        }
        if !self.claim_login(inner, starting) {
            self.gate.close();
            inner.always_on.until = None;
            return false;
        }
        self.keep_always_on_gate_open(inner);
        true
    }

    /// Holds the host-wide claim on the login the store holds (see
    /// [`super::login_claim`]), checked at start and then once per
    /// [`ALWAYS_ON_SEAL_CHECK_SECONDS`]. Returns whether this Hub may use it:
    /// no login stored, or the claim held and the login this data
    /// directory's. An unreadable store can keep an established run on its
    /// last answer. Starting a new run always needs a fresh check.
    fn claim_login(&self, inner: &mut Inner, starting: bool) -> bool {
        let Some(claims) = &self.login_claims else {
            return true;
        };
        let mono = self.clock.mono();
        if !starting
            && inner
                .always_on
                .login_checked_mono
                .is_some_and(|checked| mono.saturating_sub(checked) < ALWAYS_ON_SEAL_CHECK_SECONDS)
        {
            return !inner.always_on.login_blocked;
        }
        inner.always_on.login_checked_mono = Some(mono);
        let Some(data_dir) = self.data_dir() else {
            return true;
        };
        let login = open_coverage_store(&data_dir)
            .map_err(|error| error.to_string())
            .and_then(|connection| match connection {
                Some(connection) => super::owner_login_key(&connection).map_err(|error| error.to_string()),
                None => Ok(None),
            });
        let login = match login {
            Ok(login) => login,
            Err(error) => {
                tracing::warn!(%error, "always-on collection: the stored login could not be read");
                if starting || inner.always_on.login.is_none() {
                    inner.always_on.login_blocked = true;
                }
                return !inner.always_on.login_blocked;
            }
        };
        let Some(login) = login else {
            inner.always_on.login = None;
            inner.always_on.login_blocked = false;
            inner.always_on.login_refusal = None;
            return true;
        };
        let checked = match inner.always_on.login.take() {
            Some(held) if held.is_for(&login) => held.check_owner(claims, &data_dir).map(|()| held),
            _ => super::LoginClaim::acquire(claims, &login, &data_dir),
        };
        match checked {
            Ok(claim) => {
                if inner.always_on.login_blocked || inner.always_on.login.is_none() {
                    tracing::info!("always-on collection: this Hub holds the claim on its Tesla login");
                }
                inner.always_on.login = Some(claim);
                inner.always_on.login_blocked = false;
                inner.always_on.login_refusal = None;
                true
            }
            Err(refusal) => {
                let refused = Some((login, refusal.clone()));
                let said = inner.always_on.login_refusal == refused;
                if !said && refusal == super::LoginClaimRefusal::Unreadable {
                    tracing::warn!(
                        code = refusal.code(),
                        "always-on collection: this Tesla login belongs to a Hub whose data directory \
                         cannot be read; this Hub neither collects nor refreshes. If that Hub is gone \
                         for good, delete the login's .owner file in the logins folder"
                    );
                } else if !said {
                    tracing::warn!(
                        code = refusal.code(),
                        "always-on collection: another Hub on this host holds or owns this Tesla \
                         login; this Hub neither collects nor refreshes (one Hub per login per host)"
                    );
                }
                inner.always_on.login_blocked = true;
                inner.always_on.login_refusal = refused;
                false
            }
        }
    }

    /// Opens the gate again when it is shut (a deadline was seen) or its
    /// deadline is within the renewal margin.
    fn keep_always_on_gate_open(&self, inner: &mut Inner) {
        let wall = self.clock.wall();
        let mono = self.clock.mono();
        let due = !self.gate.is_open()
            || inner
                .always_on
                .until
                .is_none_or(|until| until.saturating_sub(wall) <= ALWAYS_ON_RENEW_SECONDS);
        if due {
            let until = wall.saturating_add(ALWAYS_ON_HORIZON_SECONDS);
            let horizon = ALWAYS_ON_HORIZON_SECONDS as u64;
            self.gate.open_always_on(until, mono.saturating_add(horizon));
            inner.always_on.until = Some(until);
            tracing::info!(until, "always-on collection: the egress gate is open");
        }
    }

    /// Records in the store where always-on collection began
    /// ([`begin_always_on_era`]), once per process; while the data directory
    /// holds no store it is tried again at the next seal check. From that
    /// instant the import seam never removes a Hub-range row outside closed
    /// coverage: it waits for its seal.
    fn record_always_on_era(&self, inner: &mut Inner) {
        if inner.always_on.era_recorded {
            return;
        }
        let (Some(dir), Some(now_ms)) = (self.data_dir(), self.clock.wall().checked_mul(1000)) else {
            return;
        };
        // With login claims (the service), the store becomes the recorder
        // only once it holds a login (taken over or the Hub's own): an
        // always-on Hub started before the import and the take-over leaves
        // the store importable. Tested again at every seal check.
        let checks_login = self.login_claims.is_some();
        let recorded = open_coverage_store(&dir).and_then(|connection| match connection {
            Some(connection) if checks_login && !store_holds_login(&connection)? => Ok(None),
            Some(connection) => begin_always_on_era(&connection, now_ms).map(Some),
            None => Ok(None),
        });
        match recorded {
            Ok(Some(started)) => {
                inner.always_on.era_recorded = true;
                if let Some(start_ms) = started {
                    tracing::info!(start_ms, "always-on collection: its start is recorded in the store");
                }
            }
            Ok(None) => {}
            Err(error) => tracing::warn!(
                %error,
                "always-on collection: its start was not recorded; the next check retries it"
            ),
        }
    }

    /// Seals, per vehicle, the coverage of the drives and charges the
    /// collector closed since that vehicle's coverage ends (H1 and H3).
    /// Check after a reported closure or on the periodic fallback. The
    /// signal carries no authority to advance the coverage frontier.
    fn seal_always_on(&self, inner: &mut Inner, session_closed: bool) {
        let mono = self.clock.mono();
        if !session_closed
            && inner
                .always_on
                .checked_mono
                .is_some_and(|checked| mono.saturating_sub(checked) < ALWAYS_ON_SEAL_CHECK_SECONDS)
        {
            return;
        }
        inner.always_on.checked_mono = Some(mono);
        self.record_always_on_era(inner);
        if !inner.always_on.era_recorded {
            return;
        }
        let (Some(dir), Some(now_ms)) = (self.data_dir(), self.clock.wall().checked_mul(1000)) else {
            return;
        };
        let settled = &inner.always_on.settled;
        let sealed = (|| -> Result<AlwaysOnSealReport, CoverageError> {
            let Some(connection) = open_coverage_store(&dir)? else {
                return Ok(AlwaysOnSealReport::default());
            };
            seal_always_on_coverage(&connection, now_ms, settled)
        })();
        match sealed {
            Ok(report) => {
                inner.always_on.settled = report.settled;
                for seal in &report.sealed {
                    tracing::info!(
                        vehicle_id = %seal.vehicle_id,
                        since_ms = seal.since_ms,
                        until_ms = seal.until_ms,
                        "always-on collection: the drives and charges collected are sealed for the \
                         1.4 heads"
                    );
                }
                if !report.sealed.is_empty() {
                    self.coverage_sealed.store(true, Ordering::SeqCst);
                    // A seal refuses the head until it is published again:
                    // note when that wait began.
                    inner.always_on.delivery_noted_mono = None;
                }
            }
            Err(error) => tracing::warn!(
                %error,
                "always-on collection: the coverage seal failed; the next check retries it"
            ),
        }
    }

    fn build(config: WindowConfig, deps: WindowDeps, always_on: bool) -> Self {
        Self {
            host_id: config.host_id,
            claim_path: config.claim_path,
            store: WindowStore::new(&config.dir),
            clock: deps.clock,
            anchor: deps.anchor,
            probe: deps.probe,
            gate: deps.gate,
            handback: deps.handback,
            inner: Mutex::new(Inner {
                state: WindowState::closed(),
                trust: None,
                guard: None,
                claim: None,
                last_ntp_mono: None,
                ntp_failures: 0,
                ntp_failing_since: None,
                fault: false,
                last_handback: None,
                tick_started_mono: None,
                always_on: AlwaysOnState::default(),
            }),
            always_on,
            coverage_sealed: AtomicBool::new(false),
            restore_unsealed: AtomicBool::new(!always_on),
            restore_seal_failed: AtomicBool::new(false),
            login_claims: None,
        }
    }

    pub fn gate(&self) -> &EgressGate {
        &self.gate
    }

    pub fn clock(&self) -> &Arc<dyn WindowClock> {
        &self.clock
    }

    pub fn host_id(&self) -> &str {
        &self.host_id
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().expect("window controller lock")
    }

    fn anchor_name(&self) -> String {
        format!("window-consumption-{}", self.host_id)
    }

    // ---- status ----------------------------------------------------------

    pub fn status(&self) -> WindowStatus {
        if self.always_on {
            // Open while this Hub holds the collection claim; Closed while
            // another Hub of the user collects, so no collector starts here.
            let phase = {
                let inner = self.lock();
                if inner.claim.is_some() && !inner.always_on.login_blocked {
                    Phase::Open
                } else {
                    Phase::Closed
                }
            };
            return WindowStatus {
                trusted: false,
                faulted: false,
                phase,
                close_reason: None,
                seq: None,
                grant_digest: None,
                starts_at: None,
                deadline: None,
                opened_at: None,
                closing_at: None,
                last_handback: None,
                stalls: Vec::new(),
                stall_from: None,
                drive_grace_seconds: None,
                in_drive_grace: false,
                drive_grace_until: None,
                always_on: true,
            };
        }
        let inner = self.lock();
        let state = &inner.state;
        WindowStatus {
            trusted: inner.trust.is_some(),
            faulted: inner.fault,
            phase: state.phase,
            close_reason: state.close_reason,
            seq: state.grant.as_ref().map(|grant| grant.body.seq),
            grant_digest: state.grant_digest.clone(),
            starts_at: state.grant.as_ref().map(|grant| grant.body.starts_at),
            deadline: state.grant.as_ref().map(|grant| grant.body.expires_at),
            opened_at: state.opened_at,
            closing_at: state.closing_at,
            last_handback: inner.last_handback.clone(),
            stalls: state.stalls.clone(),
            stall_from: state.stall_from,
            drive_grace_seconds: state.grant.as_ref().and_then(|grant| grant.body.drive_grace_seconds),
            in_drive_grace: state.phase == Phase::Open && state.drive_grace_until.is_some(),
            drive_grace_until: state.drive_grace_until,
            always_on: false,
        }
    }

    /// Seconds the supervisor may sleep before it must look again.
    pub fn next_wakeup_seconds(&self) -> i64 {
        let status = self.status();
        let now = self.clock.wall();
        let mut wake = SUPERVISOR_POLL_SECONDS;
        // A due window that a failing restore seal holds back (#477) has no
        // start left to wake for: it retries at the poll.
        let held = self.restore_unsealed.load(Ordering::SeqCst)
            && self.restore_seal_failed.load(Ordering::SeqCst);
        // In the grace the next tick is due a poll after the last one began,
        // so a slow tick does not add its own length to the next drive read.
        if status.in_drive_grace
            && let Some(started) = self.lock().tick_started_mono
        {
            let elapsed = i64::try_from(self.clock.mono().saturating_sub(started)).unwrap_or(i64::MAX);
            wake = wake.saturating_sub(elapsed).max(1);
        }
        for target in [
            status.drive_grace_until.or(status.deadline),
            status
                .starts_at
                .filter(|starts_at| status.phase == Phase::Pending && !(held && *starts_at <= now)),
        ]
        .into_iter()
        .flatten()
        {
            wake = wake.min((target - now).max(1));
        }
        wake
    }

    // ---- trust -----------------------------------------------------------

    /// Stores the issuer's public key and trust epoch and starts a fresh Hub
    /// ledger. The epoch must be newer than the one recorded outside the data
    /// directory, so rerunning it kills every earlier grant and no restore
    /// can revive one. Refused unless Closed and no import is running.
    pub fn trust(&self, document: &TrustDocument) -> Result<(), Refusal> {
        if self.always_on {
            return Err(Refusal::AlwaysOn);
        }
        document.verifying_key()?;
        let mut inner = self.lock();
        if !inner.fault && inner.state.phase != Phase::Closed {
            return Err(Refusal::WindowActive);
        }
        self.store.ensure_dir()?;
        let _lock = FileLock::acquire(&self.store.lock_path(), LockMode::Exclusive, false)?
            .ok_or(Refusal::ImportRunning)?;
        let name = self.anchor_name();
        let previous = match self.anchor.read(&name)? {
            Some(value) => Some(parse_anchor(&value).ok_or(Refusal::AnchorMismatch)?),
            None => None,
        };
        if previous.is_some_and(|(epoch, _)| document.trust_epoch <= epoch) {
            return Err(Refusal::TrustEpochNotNewer);
        }
        let record = TrustRecord {
            document: document.clone(),
            trusted_at: self.clock.wall(),
        };
        self.store.reset(&record)?;
        let seq = previous.map_or(0, |(_, seq)| seq);
        self.anchor
            .write(&name, &format!("{}:{seq}:closed", document.trust_epoch))?;
        *inner = Inner {
            state: WindowState::closed(),
            trust: Some(record),
            guard: None,
            claim: None,
            last_ntp_mono: None,
            ntp_failures: 0,
            ntp_failing_since: None,
            fault: false,
            last_handback: None,
            tick_started_mono: None,
            always_on: AlwaysOnState::default(),
        };
        self.gate.close();
        Ok(())
    }

    // ---- open ------------------------------------------------------------

    /// The strict check at restart: nothing reopens without a good
    /// measurement (R4), so a missed probe closes there as a bad offset does.
    fn check_offset(&self) -> Result<(), Refusal> {
        match read_probe(self.probe.measure()) {
            Reading::Good => Ok(()),
            Reading::Bad(offset) => {
                tracing::warn!(
                    offset_s = offset,
                    "collection window closing clock_invalid at restart: time offset over the limit"
                );
                Err(Refusal::ClockOffset)
            }
            Reading::Missed(failure) => {
                tracing::warn!(
                    probe = %failure.code(),
                    "collection window closing clock_invalid at restart: time probe missed"
                );
                Err(Refusal::ClockOffset)
            }
        }
    }

    /// Runs a due time probe inside a window and applies the miss tolerance
    /// (DEC-131). Returns false when the window must close `clock_invalid`:
    /// a measured offset over the limit at once, or missed probes that reach
    /// `NTP_MAX_FAILURES` in a row or have lasted `NTP_FAILURE_SPAN_SECONDS`.
    /// A good measurement resets the run. The tolerance never extends a
    /// window: expiry is enforced by the clock guard and the gate.
    fn probe_offset(&self, inner: &mut Inner, mono: u64) -> bool {
        inner.last_ntp_mono = Some(mono);
        match read_probe(self.probe.measure()) {
            Reading::Good => {
                inner.ntp_failures = 0;
                inner.ntp_failing_since = None;
                true
            }
            Reading::Bad(offset) => {
                tracing::warn!(
                    offset_s = offset,
                    "collection window closing clock_invalid: time offset over the limit"
                );
                false
            }
            Reading::Missed(failure) => {
                inner.ntp_failures = inner.ntp_failures.saturating_add(1);
                let since = *inner.ntp_failing_since.get_or_insert(mono);
                let span_s = mono.saturating_sub(since);
                let failures = inner.ntp_failures;
                if failures >= NTP_MAX_FAILURES || span_s >= NTP_FAILURE_SPAN_SECONDS {
                    tracing::warn!(
                        probe = %failure.code(),
                        failures,
                        span_s,
                        "collection window closing clock_invalid: time probe kept missing"
                    );
                    false
                } else {
                    tracing::warn!(
                        probe = %failure.code(),
                        failures,
                        "collection window time probe missed; retrying"
                    );
                    true
                }
            }
        }
    }

    /// Opens a window from a signed grant file's bytes. Every refusal is a
    /// stable code with no state change and no network access beyond the
    /// time probe.
    pub fn open(&self, grant_bytes: &[u8]) -> Result<WindowStatus, Refusal> {
        if self.always_on {
            return Err(Refusal::AlwaysOn);
        }
        let mut inner = self.lock();
        if inner.fault {
            return Err(Refusal::StateUnverifiable);
        }
        let trust = inner.trust.clone().ok_or(Refusal::TrustMissing)?;
        let grant = SignedGrant::parse(grant_bytes)?;
        let body = &grant.body;
        if body.issuer_key_id != trust.document.issuer_key_id {
            return Err(Refusal::KeyIdMismatch);
        }
        grant.verify(&trust.document.verifying_key()?)?;
        body.check_shape()?;
        if body.host_id != self.host_id {
            return Err(Refusal::HostMismatch);
        }
        let wall = self.clock.wall();
        let mono = self.clock.mono();
        if wall < CLOCK_FLOOR_EPOCH_SECONDS {
            return Err(Refusal::ClockInvalid);
        }
        if body.expires_at <= wall {
            return Err(Refusal::GrantExpired);
        }
        if body.trust_epoch != trust.document.trust_epoch {
            return Err(Refusal::TrustEpochMismatch);
        }
        let anchor_value = self
            .anchor
            .read(&self.anchor_name())?
            .ok_or(Refusal::AnchorMissing)?;
        let (anchor_epoch, anchor_seq) =
            parse_anchor(&anchor_value).ok_or(Refusal::AnchorMismatch)?;
        if anchor_epoch != trust.document.trust_epoch {
            return Err(Refusal::AnchorMismatch);
        }
        if body.seq <= anchor_seq {
            return Err(Refusal::GrantConsumed);
        }
        let loaded: Loaded = self.store.load()?;
        let ledger_max = loaded
            .ledger
            .iter()
            .filter_map(|line| match &line.entry {
                HubEntry::Consumed { seq, .. } => Some(*seq),
                _ => None,
            })
            .max()
            .unwrap_or(0);
        if body.seq <= ledger_max {
            return Err(Refusal::GrantConsumed);
        }
        if inner.state.phase != Phase::Closed {
            return Err(Refusal::WindowActive);
        }
        if !ledger_synced(&loaded.ledger) {
            return Err(Refusal::HandbackPending);
        }
        let _import_lock = FileLock::acquire(&self.store.lock_path(), LockMode::Exclusive, false)?
            .ok_or(Refusal::ImportRunning)?;
        let claim = HostClaim::acquire(&self.claim_path)?;
        // A restored drive or charge closes before a window that could carry
        // it on is granted; until then the grant stays unused (#477).
        if !self.settle_restored_windows(&inner, &loaded.ledger) {
            return Err(Refusal::HandbackPending);
        }
        let boot_time = self.clock.boot_time()?;
        // A measured offset over the limit refuses; a probe that fails to
        // measure does not, and is retried under the tick's tolerance.
        let missed = match read_probe(self.probe.measure()) {
            Reading::Good => None,
            Reading::Bad(_) => return Err(Refusal::ClockOffset),
            Reading::Missed(failure) => Some(failure),
        };

        // Commit. The consumed line is synced before any state change, and the
        // anchor outside the data directory follows it at once.
        let digest = body.digest()?;
        self.store.append(HubEntry::Consumed {
            seq: body.seq,
            grant_digest: digest.clone(),
            host_id: body.host_id.clone(),
            starts_at: body.starts_at,
            expires_at: body.expires_at,
            at: wall,
        })?;
        if let Err(refusal) = self.anchor.write(
            &self.anchor_name(),
            &format!("{}:{}:open", anchor_epoch, body.seq),
        ) {
            self.seal_orphan(body.seq, &digest, None, wall);
            return Err(refusal);
        }
        let guard = ClockGuard::anchored(wall, mono, body.expires_at, wall);
        inner.state = WindowState {
            phase: Phase::Pending,
            grant: Some(grant.clone()),
            grant_digest: Some(digest.clone()),
            boot_time,
            anchor_wall: wall,
            anchor_mono: mono,
            deadline_mono: guard.deadline_mono,
            watermark: wall,
            ..WindowState::closed()
        };
        inner.guard = Some(guard);
        inner.claim = Some(claim);
        inner.last_ntp_mono = Some(mono);
        inner.ntp_failures = u32::from(missed.is_some());
        inner.ntp_failing_since = missed.map(|_| mono);
        if let Some(failure) = missed {
            tracing::warn!(
                probe = %failure.code(),
                failures = 1,
                "collection window time probe missed at open; retrying"
            );
        }
        if let Err(refusal) = self.store.write_state(&inner.state) {
            self.abandon(&mut inner, body.seq, &digest, wall);
            return Err(refusal);
        }
        if wall >= body.starts_at
            && let Err(refusal) = self.enter_open(&mut inner, wall, mono)
        {
            self.abandon(&mut inner, body.seq, &digest, wall);
            return Err(refusal);
        }
        drop(inner);
        Ok(self.status())
    }

    /// Pending to Open: `opened` is appended and synced before state moves.
    fn enter_open(&self, inner: &mut Inner, wall: i64, mono: u64) -> Result<(), Refusal> {
        let grant = inner
            .state
            .grant
            .as_ref()
            .map(|grant| grant.body.clone())
            .ok_or(Refusal::StateUnverifiable)?;
        // The store records the window first: a window never runs without its
        // coverage row (a row left by a failed ledger line is sealed at start).
        self.coverage_open(
            grant.seq,
            inner.state.grant_digest.as_deref().unwrap_or_default(),
            wall,
        )?;
        self.store.append(HubEntry::Opened {
            seq: grant.seq,
            at: wall,
            mono,
        })?;
        let guard = ClockGuard::anchored(wall, mono, grant.expires_at, inner.state.watermark);
        Self::apply_opening(&mut inner.state, &guard);
        inner.guard = Some(guard);
        self.store.write_state(&inner.state)?;
        self.gate.open(grant.seq, grant.expires_at, guard.deadline_mono);
        // No publication runs inside a window: its close publishes what a
        // restore's seal closed before it (#477).
        self.coverage_sealed.store(false, Ordering::SeqCst);
        if let Some(arm) = self.grace_arm(&inner.state, &grant) {
            self.gate.arm_drive_grace(arm);
        }
        Ok(())
    }

    /// Reflect a durable Opened receipt in state. Gate admission is separate.
    fn apply_opening(state: &mut WindowState, guard: &ClockGuard) {
        state.phase = Phase::Open;
        state.opened_at = Some(guard.anchor_wall);
        state.watermark = guard.watermark;
        state.anchor_wall = guard.anchor_wall;
        state.anchor_mono = guard.anchor_mono;
        state.deadline_mono = guard.deadline_mono;
    }

    /// A failure after the grant was consumed: it stays dead, the window never
    /// ran, and a handback keeps the ledger consistent.
    fn abandon(&self, inner: &mut Inner, seq: u64, digest: &str, wall: i64) {
        self.gate.close();
        inner.claim = None;
        inner.guard = None;
        inner.state = WindowState::closed();
        self.seal_orphan(seq, digest, None, wall);
        let _ = self.store.write_state(&inner.state);
    }

    fn seal_orphan(&self, seq: u64, digest: &str, opened_at: Option<i64>, wall: i64) {
        let handback = Handback {
            seq,
            grant_digest: digest.to_owned(),
            opened_at,
            closed_at: wall,
            reason: CloseReason::StateUnverifiable,
            coverage_seconds: 0,
            gaps: Vec::new(),
            high_water: self.handback.high_water(),
        };
        let _ = self.store.append(HubEntry::Closed {
            handback: handback.clone(),
        });
        self.coverage_handback(&handback);
    }

    // ---- coverage in the store ---------------------------------------------

    /// The data directory the window directory sits in, which holds the store.
    pub fn data_dir(&self) -> Option<PathBuf> {
        self.store.dir().parent().map(PathBuf::from)
    }

    /// Writes the open row of a window that is starting. A data directory with
    /// no store has none to write; a store that cannot be written refuses the
    /// open.
    fn coverage_open(&self, seq: u64, digest: &str, opened_at: i64) -> Result<(), Refusal> {
        let Some(dir) = self.data_dir() else {
            return Ok(());
        };
        let write = || -> Result<(), CoverageError> {
            let Some(connection) = open_coverage_store(&dir)? else {
                return Ok(());
            };
            let opened_at_ms = opened_at.checked_mul(1000).ok_or_else(|| {
                CoverageError::Malformed("the open time is out of range".to_owned())
            })?;
            let seq = i64::try_from(seq)
                .map_err(|_| CoverageError::Malformed("the sequence is out of range".to_owned()))?;
            record_coverage_open(&connection, seq, digest, opened_at_ms)?;
            Ok(())
        };
        write().map_err(|_| Refusal::StateUnverifiable)
    }

    /// Writes the handback beside the ledger line, best effort. The same store
    /// write closes the drives and charges still open at their last evidence
    /// (M03-T20), so a window that expires or is closed mid-session leaves
    /// none open. When this write fails the store's planned physical heads
    /// are refused until [`Self::reconcile_coverage`] or import admission
    /// repeats it (M03-T22).
    fn coverage_handback(&self, handback: &Handback) {
        let (Some(dir), Some(window)) = (self.data_dir(), handback_coverage(handback)) else {
            return;
        };
        write_coverage_handback(&dir, &window);
    }

    /// Writes into the store's coverage every handback the ledger holds and
    /// the store lacks (M03-T22); each is idempotent. Returns whether all
    /// reached it; a failed one keeps the store's heads refused. While a
    /// window is Pending or Open nothing is written and `false` is returned:
    /// the write closes the drives and charges still open, which would be the
    /// running window's, so the retry waits for its close (DEC-140). With no
    /// window on this host it then seals what a restore left open (#477).
    pub fn reconcile_coverage(&self) -> bool {
        let Some(dir) = self.data_dir() else {
            return true;
        };
        let inner = self.lock();
        if matches!(inner.state.phase, Phase::Pending | Phase::Open) {
            return false;
        }
        let Ok(loaded) = self.store.load() else {
            return false;
        };
        let reconciled = write_ledger_handbacks(&dir, &loaded.ledger)
            && self.settle_restored_windows(&inner, &loaded.ledger);
        if reconciled && !self.always_on {
            // The caller publishes, as a service start does.
            self.coverage_sealed.store(false, Ordering::SeqCst);
        }
        reconciled
    }

    /// Seals the windows a restored store left open, with the drives and
    /// charges still open in them, unless this start already has (#477). The
    /// ledger's handbacks reach the store first, so a window of this host is
    /// never sealed as a restore's. Returns whether nothing is left to seal;
    /// a failure keeps the store's heads refused and is tried again by the
    /// supervisor and before any window opens. It acts only while no window
    /// here can own an open session: Closed, or Pending before its start.
    fn settle_restored_windows(&self, inner: &Inner, ledger: &[Line<HubEntry>]) -> bool {
        if !self.restore_unsealed.load(Ordering::SeqCst) {
            return true;
        }
        if !matches!(inner.state.phase, Phase::Closed | Phase::Pending) {
            return false;
        }
        let settled = (|| -> Result<bool, CoverageError> {
            let Some(dir) = self.data_dir() else {
                return Ok(true);
            };
            let Some(connection) = open_coverage_store(&dir)? else {
                return Ok(true);
            };
            let open = open_coverage_windows(&connection)?;
            // A stop between a Pending window's coverage row and its ledger
            // line leaves that row open: it is this host's own, and is kept.
            let own = pending_window(&inner.state).filter(|own| open.contains(own));
            let restored = restored_windows(&open, own.as_ref(), ledger);
            if restored.is_empty() {
                return Ok(true);
            }
            for seq in &restored {
                mark_coverage_unreconciled(&dir, *seq);
            }
            if !write_ledger_handbacks(&dir, ledger) {
                return Ok(false);
            }
            seal_restored_windows_before_start(
                &connection,
                own.as_ref().map(|(seq, digest)| (*seq, digest.as_str())),
            )?;
            tracing::info!(
                windows = restored.len(),
                "the windows a restored store left open are sealed"
            );
            self.coverage_sealed.store(true, Ordering::SeqCst);
            // Forgets the marks of the windows the store now holds closed.
            coverage_unreconciled_in(&connection, &dir.join("hub.sqlite"))?;
            Ok(true)
        })();
        match settled {
            Ok(true) => {
                self.restore_unsealed.store(false, Ordering::SeqCst);
                true
            }
            Ok(false) => {
                self.restore_seal_failed.store(true, Ordering::SeqCst);
                false
            }
            Err(error) => {
                if !self.restore_seal_failed.swap(true, Ordering::SeqCst) {
                    tracing::warn!(
                        %error,
                        "a window a restored store left open could not be sealed; no window opens \
                         and the seal is retried until it is"
                    );
                }
                false
            }
        }
    }

    /// Whether a window is Pending or Open on this host.
    fn window_active(&self) -> bool {
        matches!(self.lock().state.phase, Phase::Pending | Phase::Open)
    }

    /// A start inside a window writes no handback: each ledger handback the
    /// store's coverage does not hold closed is recorded unreconciled, so the
    /// heads stay refused and the supervisor retries after the close
    /// (DEC-140). A window a restored store left open is recorded the same
    /// way under a Pending window, which seals it before it opens (#477); an
    /// Open window may already have taken its sessions up, so there the seal
    /// is left to a later start or import admission.
    fn defer_coverage_reconciliation(&self) {
        let Some(dir) = self.data_dir() else {
            return;
        };
        let inner = self.lock();
        if inner.state.phase != Phase::Pending {
            self.restore_unsealed.store(false, Ordering::SeqCst);
        }
        let Ok(loaded) = self.store.load() else {
            return;
        };
        for line in &loaded.ledger {
            if let HubEntry::Closed { handback } = &line.entry
                && let Some(window) = handback_coverage(handback)
            {
                mark_coverage_unreconciled(&dir, window.seq);
            }
        }
        // Forgets the handbacks the store already holds closed.
        if let Ok(Some(connection)) = open_coverage_store(&dir) {
            if inner.state.phase == Phase::Pending
                && let Ok(open) = open_coverage_windows(&connection)
            {
                let own = pending_window(&inner.state);
                for seq in restored_windows(&open, own.as_ref(), &loaded.ledger) {
                    mark_coverage_unreconciled(&dir, seq);
                }
            }
            let _ = coverage_unreconciled_in(&connection, &dir.join("hub.sqlite"));
        }
    }

    /// Whether a handback of this host did not reach the store's coverage
    /// (M03-T22), or a window a restore left open there may wait for its seal
    /// (#477); the supervisor then calls [`Self::reconcile_coverage`].
    pub fn coverage_unreconciled(&self) -> bool {
        self.restore_unsealed.load(Ordering::SeqCst)
            || self
                .data_dir()
                .is_some_and(|dir| coverage_unreconciled_pending(&dir))
    }

    /// Whether a publication is due, and the imported heads that an always-on
    /// recorder's first parked position now refuses, by vehicle.
    pub(crate) fn publication_due(&self, bootstrap: bool) -> (bool, Vec<(uuid::Uuid, String)>) {
        let Some(dir) = self.data_dir() else {
            return (false, Vec::new());
        };
        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .ok()
            .and_then(|elapsed| i64::try_from(elapsed.as_millis()).ok())
            .unwrap_or(0);
        lineage_publication_probe(&dir, now_ms, bootstrap && self.is_always_on())
    }

    /// A window open in the store when always-on collection starts is the
    /// mark of a restore taken inside a window: it is sealed per vehicle at
    /// that vehicle's last Hub-range row, and the sessions still open close at
    /// their last evidence (M03-T20). Tried once, before collection begins: a
    /// later attempt would close the sessions always-on collection has open,
    /// so one that fails waits for the next start.
    fn seal_restored_coverage(&self) {
        let Some(dir) = self.data_dir() else {
            return;
        };
        let sealed = open_coverage_store(&dir).and_then(|connection| match connection {
            Some(connection) => seal_restored_open_windows(&connection, None),
            None => Ok(0),
        });
        if let Err(error) = sealed {
            tracing::warn!(
                %error,
                "always-on collection: a window a restored store left open could not be sealed; \
                 the next start retries it"
            );
        }
    }

    // ---- tick ------------------------------------------------------------

    /// Rechecks clock, time offset and deadline; moves Pending to Open at its
    /// start and Pending or Open to Closing at expiry or a bad clock. The
    /// gate checks the deadline itself, so a missed tick cannot extend a window.
    pub fn tick(&self) -> Result<Phase, Refusal> {
        self.tick_after_collection(false)
    }

    pub(super) fn tick_after_collection(&self, session_closed: bool) -> Result<Phase, Refusal> {
        let mut inner = self.lock();
        if self.always_on {
            // No clock guard, time probe or deadline: the gate is kept open
            // while the collection claim is held, and what the collector
            // stored is sealed for the 1.4 heads.
            if !self.claim_always_on(&mut inner, false) {
                return Ok(Phase::Closed);
            }
            self.seal_always_on(&mut inner, session_closed);
            let look = self.delivery_look_due(&mut inner);
            drop(inner);
            if look {
                self.note_delivery();
            }
            return Ok(Phase::Open);
        }
        if inner.fault {
            return Err(Refusal::StateUnverifiable);
        }
        let phase = inner.state.phase;
        let wall = self.clock.wall();
        let mono = self.clock.mono();
        inner.tick_started_mono = Some(mono);
        // The gate takes this tick's reading as it is: an end it shows is
        // latched or recorded there, never read again.
        self.gate.observe(wall, mono);
        if !matches!(phase, Phase::Pending | Phase::Open) {
            return Ok(phase);
        }
        // Expiry the gate has seen is final, whatever the clock reads now. In
        // a window armed with a drive grace its coverage ends at the last
        // reading the window observed: the latch's, or this tick's when a
        // clock correction has since taken the wall back before it. A normal
        // window closes at the latch's reading.
        if phase == Phase::Open
            && let Some(observed) = self.gate.expiry_observed()
        {
            let armed = inner
                .state
                .grant
                .as_ref()
                .is_some_and(|grant| grant.body.drive_grace() > 0);
            let closed_at = if armed { observed.min(wall) } else { observed };
            self.begin_close(&mut inner, CloseReason::Expired, closed_at);
            return Ok(inner.state.phase);
        }
        let Some(mut guard) = inner.guard else {
            self.begin_close(&mut inner, CloseReason::StateUnverifiable, wall);
            return Ok(inner.state.phase);
        };
        let in_grace = inner.state.drive_grace_until.is_some();
        // The gate saw the signed end of a window armed with a drive grace and
        // waits for this decision, whatever the clock reads now. A refusal
        // closes at the end the gate recorded.
        let signed_end = (phase == Phase::Open)
            .then(|| self.gate.signed_end_seen())
            .flatten();
        // A refusal's coverage ends at the last reading the window observed:
        // the end the gate recorded, or this tick's reading when a clock
        // correction has since taken the wall back before it.
        let refused_at = signed_end.map_or(wall, |seen| seen.min(wall));
        match guard.check(wall, mono) {
            ClockVerdict::Invalid => {
                self.begin_close(&mut inner, CloseReason::ClockInvalid, wall);
                return Ok(inner.state.phase);
            }
            // At the signed end one fresh reading decides: the window enters
            // its drive grace while the drive is open, else closes. In the
            // grace this is its end.
            ClockVerdict::Expired if phase == Phase::Open && !in_grace => {
                if let Err(reason) = self.enter_drive_grace(&mut inner, &mut guard, wall, mono) {
                    self.begin_close(&mut inner, reason, refused_at);
                    return Ok(inner.state.phase);
                }
            }
            ClockVerdict::Expired => {
                self.begin_close(&mut inner, CloseReason::Expired, wall);
                return Ok(inner.state.phase);
            }
            ClockVerdict::Ok if signed_end.is_some() && !in_grace => {
                if let Err(reason) = self.enter_drive_grace(&mut inner, &mut guard, wall, mono) {
                    self.begin_close(&mut inner, reason, refused_at);
                    return Ok(inner.state.phase);
                }
            }
            // In the grace every tick reads the recorded drive: closed, or a
            // failed reading, closes the window at once.
            ClockVerdict::Ok if in_grace => {
                if !self.drive_continues(&inner.state) {
                    self.begin_close(&mut inner, CloseReason::Expired, wall);
                    return Ok(inner.state.phase);
                }
            }
            ClockVerdict::Ok => {}
        }
        inner.guard = Some(guard);
        let interval = if inner.ntp_failures > 0 {
            NTP_RETRY_SECONDS
        } else {
            NTP_RECHECK_SECONDS
        };
        let due = inner
            .last_ntp_mono
            .is_none_or(|last| mono.saturating_sub(last) >= interval);
        // A time probe can block for seconds (name resolution runs before its
        // receive timeout starts). In the grace the gate pauses while it runs:
        // no fresh permit is granted until its answer is in, and held request
        // and stream permits keep running, so a stream rides through the
        // probe. One that does not answer within its bound counts as not
        // driving, and the recorded drive is read again before the grants
        // resume, so a drive that ended during the probe closes the window
        // now, not a tick later.
        let hold = due && inner.state.drive_grace_until.is_some();
        if hold {
            self.gate.pause_grants();
        }
        // Measured in milliseconds: whole seconds would let a probe of up to
        // a second past its bound pass. The start is read truncated and the
        // end rounded up, so a probe past its bound by a fraction of a
        // millisecond is never measured within it.
        let probe_started = self.clock.mono_millis();
        if due && !self.probe_offset(&mut inner, mono) {
            self.begin_close(&mut inner, CloseReason::ClockInvalid, wall);
            return Ok(inner.state.phase);
        }
        if hold {
            let answered = inner.ntp_failures == 0
                && self.clock.mono_millis_ceil().saturating_sub(probe_started)
                    <= GRACE_PROBE_BOUND_SECONDS * 1000;
            if !answered {
                tracing::info!(
                    "collection window drive grace ends: the time probe did not answer within its bound"
                );
            }
            if !answered
                || !self.drive_continues(&inner.state)
                || !self.gate.resume_grants(self.clock.wall(), self.clock.mono())
            {
                let wall = self.clock.wall();
                self.begin_close(&mut inner, CloseReason::Expired, wall);
                return Ok(inner.state.phase);
            }
        }
        inner.state.watermark = guard.watermark;
        let starts_at = inner
            .state
            .grant
            .as_ref()
            .map_or(i64::MAX, |grant| grant.body.starts_at);
        // A window due to open waits, Pending, while a restored drive or
        // charge cannot be closed: it could carry that session on (#477). A
        // ledger that cannot be read is no such wait: the window closes.
        let mut opens = phase == Phase::Pending && wall >= starts_at;
        if opens && self.restore_unsealed.load(Ordering::SeqCst) {
            let Ok(loaded) = self.store.load() else {
                self.begin_close(&mut inner, CloseReason::StateUnverifiable, wall);
                return Ok(inner.state.phase);
            };
            opens = self.settle_restored_windows(&inner, &loaded.ledger);
        }
        if opens {
            if self.enter_open(&mut inner, wall, mono).is_err() {
                self.begin_close(&mut inner, CloseReason::StateUnverifiable, wall);
            }
        } else if self.store.write_state(&inner.state).is_err() {
            self.begin_close(&mut inner, CloseReason::StateUnverifiable, wall);
        }
        Ok(inner.state.phase)
    }

    // ---- close -----------------------------------------------------------

    /// Pending or Open to Closing. The gate stops issuing permits and cancels
    /// requests and streams at once; a token exchange permitted earlier may
    /// finish within its grace.
    fn begin_close(&self, inner: &mut Inner, reason: CloseReason, wall: i64) {
        if !matches!(inner.state.phase, Phase::Pending | Phase::Open) {
            return;
        }
        inner.state.phase = Phase::Closing;
        inner.state.close_reason = Some(reason);
        inner.state.closing_at = Some(wall);
        self.gate.close();
        // Fail closed: the gate is shut even if the write fails; the restart
        // path completes the close.
        let _ = self.store.write_state(&inner.state);
    }

    /// The grace end's monotonic deadline: the persisted expiry deadline plus
    /// the signed grace, on the same anchor.
    fn grace_deadline_mono(state: &WindowState, grant: &GrantBody) -> u64 {
        state
            .deadline_mono
            .saturating_add(u64::try_from(grant.drive_grace()).unwrap_or(0))
    }

    /// The gate's arm for the grant's drive grace, when it carries one.
    fn grace_arm(&self, state: &WindowState, grant: &GrantBody) -> Option<GraceArm> {
        (grant.drive_grace() > 0).then(|| GraceArm {
            end_wall: grant.drive_grace_end(),
            end_mono: Self::grace_deadline_mono(state, grant),
            journal: self.store.grace_journal_path(),
        })
    }

    /// The decision at the signed end, on one fresh reading: when the grant
    /// carries a drive grace, both clocks are before its end and a drive is
    /// open, that drive is recorded and the window enters the grace. The
    /// journal, the `drive_grace` line and the state are written before the
    /// gate's deadline becomes the grace end, once. `Err` names the close.
    fn enter_drive_grace(
        &self,
        inner: &mut Inner,
        guard: &mut ClockGuard,
        wall: i64,
        mono: u64,
    ) -> Result<(), CloseReason> {
        let Some(grant) = inner.state.grant.as_ref().map(|grant| grant.body.clone()) else {
            return Err(CloseReason::StateUnverifiable);
        };
        let until = grant.drive_grace_end();
        let until_mono = Self::grace_deadline_mono(&inner.state, &grant);
        if grant.drive_grace() <= 0 || wall >= until || mono >= until_mono {
            return Err(CloseReason::Expired);
        }
        let DriveActivity::Driving(drive) = self.handback.drive_activity() else {
            return Err(CloseReason::Expired);
        };
        let journal = GraceJournal {
            grant_digest: inner.state.grant_digest.clone().unwrap_or_default(),
            entered_at: wall,
            drive: drive.clone(),
            until,
            ended_at: None,
        };
        let path = self.store.grace_journal_path();
        if journal.write(&path).is_err() {
            return Err(CloseReason::Expired);
        }
        inner.state.drive_grace_until = Some(until);
        inner.state.drive_grace_drive = Some(drive.clone());
        let recorded = self
            .store
            .append(HubEntry::DriveGrace {
                seq: grant.seq,
                at: wall,
                until,
                vehicle_id: drive.vehicle_id.clone(),
                drive_id: drive.drive_id,
            })
            .is_ok()
            && self.store.write_state(&inner.state).is_ok();
        // Not entered: the gate never moved, so nothing past the signed end
        // was authorised and the journal says so.
        let refuse = |inner: &mut Inner, reason: CloseReason| -> Result<(), CloseReason> {
            inner.state.drive_grace_until = None;
            inner.state.drive_grace_drive = None;
            let ended = GraceJournal {
                ended_at: Some(wall),
                ..journal.clone()
            };
            if ended.write(&path).is_err() {
                let _ = std::fs::remove_file(&path);
            }
            Err(reason)
        };
        if !recorded {
            return refuse(inner, CloseReason::StateUnverifiable);
        }
        if !self.gate.enter_drive_grace(journal.clone()) {
            return refuse(inner, CloseReason::Expired);
        }
        guard.deadline_wall = until;
        guard.deadline_mono = until_mono;
        tracing::info!(
            seq = grant.seq,
            until,
            drive = drive.drive_id,
            "collection window reached its signed expiry during a drive; it stays open while \
             that drive does, until its drive grace ends"
        );
        Ok(())
    }

    /// Whether the drive recorded at the grace's entry is still open, read
    /// afresh. A failed reading counts as closed.
    fn drive_continues(&self, state: &WindowState) -> bool {
        let open = state
            .drive_grace_drive
            .as_ref()
            .and_then(|drive| self.handback.drive_open(drive));
        if open != Some(true) {
            tracing::info!("collection window drive grace ends: its drive is not confirmed open");
        }
        open == Some(true)
    }

    /// Operator or service close: `operator_close` today. `relogin_needed` and
    /// `owner_api_refused` are reserved. A no-op unless Pending or Open.
    pub fn close(&self, reason: CloseReason) {
        if self.always_on {
            // No window to close: the collector's own stop and the
            // supervisor's restart rules decide what runs.
            tracing::info!(reason = reason.code(), "always-on collection: no window to close");
            return;
        }
        let mut inner = self.lock();
        let wall = self.clock.wall();
        self.begin_close(&mut inner, reason, wall);
    }

    /// Records an interval in which the collector was not running.
    pub fn record_gap(&self, start: i64, end: i64) -> Result<(), Refusal> {
        if self.always_on {
            // No window records it: the time without a collector is logged.
            if end > start {
                tracing::warn!(start, end, "always-on collection: the collector was not running");
            }
            return Ok(());
        }
        let mut inner = self.lock();
        if matches!(inner.state.phase, Phase::Open | Phase::Closing) {
            self.record_gap_locked(&mut inner, start, end)?;
        }
        Ok(())
    }

    pub(super) fn record_stalls(
        &self,
        grant_digest: &str,
        report: super::supervisor::StallReport,
    ) -> Result<(), Refusal> {
        let mut inner = self.lock();
        let state = &inner.state;
        if !matches!(state.phase, Phase::Open | Phase::Closing)
            || state.grant_digest.as_deref() != Some(grant_digest)
        {
            return Ok(());
        }
        // An empty report after restart cannot resolve a persisted ongoing stall.
        let stall_from = report.current.or_else(|| {
            state.stall_from.filter(|start| !report.finished.iter().any(|gap| gap.start == *start))
        });
        let mut added = Vec::new();
        for gap in report.finished {
            if !state.stalls.contains(&gap) && !added.contains(&gap) {
                added.push(gap);
            }
        }
        if added.is_empty() && stall_from == state.stall_from {
            return Ok(());
        }
        let ongoing_changed = stall_from != state.stall_from;
        let seq = state.grant.as_ref().map(|grant| grant.body.seq);
        let mut next = state.clone();
        next.stalls.extend_from_slice(&added);
        next.stall_from = stall_from;
        self.store.write_state(&next)?;
        inner.state = next;
        for gap in added {
            tracing::warn!(?seq, start = gap.start, end = gap.end, "collector local stall finished");
        }
        if ongoing_changed && let Some(start) = stall_from {
            tracing::warn!(?seq, start, "collector local stall ongoing");
        }
        Ok(())
    }

    /// Records a gap that was still in progress when the window closed.
    pub(super) fn record_closing_gap(&self, start: i64) -> Result<(), Refusal> {
        let mut inner = self.lock();
        if inner.state.phase == Phase::Closing {
            let end = self.handback_end(&inner.state)?;
            self.record_gap_locked(&mut inner, start, end)?;
        }
        Ok(())
    }

    fn record_gap_locked(&self, inner: &mut Inner, start: i64, end: i64) -> Result<(), Refusal> {
        if end > start {
            inner.state.gaps.push(Gap { start, end });
            self.store.write_state(&inner.state)?;
        }
        Ok(())
    }

    fn handback_end(&self, state: &WindowState) -> Result<i64, Refusal> {
        let grant = state.grant.as_ref().ok_or(Refusal::StateUnverifiable)?;
        let observed = state.closing_at.unwrap_or_else(|| self.clock.wall());
        let end = Self::authorised_end(state, &grant.body);
        // A rollback makes the observed close time unreliable for coverage.
        // Keep coverage through the last accepted reading, within the grant.
        // Exchange grace still uses the observed close time.
        if let Some(opened_at) = state.opened_at {
            let last_accepted = state.watermark.max(opened_at);
            if observed < last_accepted {
                return Ok(last_accepted.min(end));
            }
        }
        // A gate is never open past expiry (or its drive grace end, once in
        // it), so no handback claims coverage after it (an expiry close, and a
        // reboot or clock close observed after the deadline).
        Ok(observed.min(end))
    }

    /// The last instant the window was authorised: the signed expiry, or the
    /// signed grace end once the window entered its drive grace.
    fn authorised_end(state: &WindowState, grant: &GrantBody) -> i64 {
        match state.drive_grace_until {
            None => grant.expires_at,
            Some(until) => until.min(grant.drive_grace_end()),
        }
    }

    /// Completes a close: writes and syncs the handback, releases the host
    /// claim and returns to Closed. Idempotent. The caller (the supervisor)
    /// first waits for an in-flight exchange and releases the collector lease.
    pub fn finish_close(&self) -> Result<Option<Handback>, Refusal> {
        let mut inner = self.lock();
        if inner.fault {
            return Err(Refusal::StateUnverifiable);
        }
        self.finish_close_locked(&mut inner)
    }

    fn finish_close_locked(&self, inner: &mut Inner) -> Result<Option<Handback>, Refusal> {
        match inner.state.phase {
            Phase::Closed => return Ok(None),
            Phase::Pending | Phase::Open => return Err(Refusal::WindowActive),
            Phase::Closing => {}
        }
        let grant = inner
            .state
            .grant
            .as_ref()
            .map(|grant| grant.body.clone())
            .ok_or(Refusal::StateUnverifiable)?;
        self.pin_closed(&grant)?;
        let reason = inner
            .state
            .close_reason
            .unwrap_or(CloseReason::StateUnverifiable);
        let closed_at = self.handback_end(&inner.state)?;
        let (opened_at, gaps, coverage) = match inner.state.opened_at {
            Some(opened) => {
                let state = &inner.state;
                let mut gaps: Vec<Gap> = state
                    .gaps
                    .iter()
                    .filter_map(|gap| {
                        let (start, end) = (gap.start.max(opened), gap.end.min(closed_at));
                        (end > start).then_some(Gap { start, end })
                    })
                    .collect();
                let ongoing = state.stall_from.map(|start| Gap { start, end: closed_at });
                gaps.extend(
                    state.stalls.iter().copied().chain(ongoing).filter_map(|gap| {
                        self.trim_gap_to_newest_row(gap.start.max(opened), gap.end.min(closed_at))
                    }),
                );
                // Count and publish the union of supervisor and stall gaps.
                gaps.sort_unstable_by_key(|gap| gap.start);
                let mut merged: Vec<Gap> = Vec::with_capacity(gaps.len());
                for gap in gaps {
                    if let Some(last) = merged.last_mut()
                        && gap.start <= last.end
                    {
                        last.end = last.end.max(gap.end);
                    } else {
                        merged.push(gap);
                    }
                }
                let lost: i64 = merged.iter().map(|gap| gap.end - gap.start).sum();
                (Some(opened), merged, ((closed_at - opened) - lost).max(0))
            }
            None => (None, Vec::new(), 0),
        };
        let handback = Handback {
            seq: grant.seq,
            grant_digest: inner.state.grant_digest.clone().unwrap_or_default(),
            opened_at,
            closed_at,
            reason,
            coverage_seconds: coverage,
            gaps,
            high_water: self.handback.high_water(),
        };
        let loaded = self.store.load()?;
        let already = matches!(
            loaded.ledger.last().map(|line| &line.entry),
            Some(HubEntry::Closed { handback: last }) if last.seq == grant.seq
        );
        let handback = if already {
            last_handback(&loaded.ledger).unwrap_or(handback)
        } else {
            self.store.append(HubEntry::Closed {
                handback: handback.clone(),
            })?;
            handback
        };
        // Beside the ledger line. A failure here is not fatal: import
        // admission mirrors a ledger handback the store lacks.
        self.coverage_handback(&handback);
        let mut closed = WindowState::closed();
        closed.close_reason = Some(reason);
        inner.state = closed;
        inner.guard = None;
        inner.claim = None;
        inner.last_handback = Some(handback.clone());
        self.gate.close();
        self.store.write_state(&inner.state)?;
        Ok(Some(handback))
    }

    // ---- resume ----------------------------------------------------------

    /// Marks the store unverifiable: the gate stays shut, nothing is written,
    /// and every open is refused until `window trust` is rerun with a newer
    /// epoch. The in-memory phase reads Closed so no collector starts.
    fn fault_locked(&self, inner: &mut Inner) -> ResumeOutcome {
        self.gate.close();
        inner.fault = true;
        inner.guard = None;
        inner.claim = None;
        let mut state = WindowState::closed();
        state.close_reason = Some(CloseReason::StateUnverifiable);
        inner.state = state;
        ResumeOutcome::Faulted
    }

    fn resume_locked(&self, inner: &mut Inner) -> ResumeOutcome {
        let loaded = match self.store.load() {
            Ok(loaded) => loaded,
            Err(_) => return self.fault_locked(inner),
        };
        if loaded.trust.is_none() {
            return ResumeOutcome::Fresh;
        }
        inner.trust = loaded.trust.clone();
        inner.state = loaded.state.clone();
        inner.last_handback = last_handback(&loaded.ledger);
        let wall = self.clock.wall();
        let mono = self.clock.mono();
        self.gate.close();

        if inner.state.phase == Phase::Closed && !ledger_synced(&loaded.ledger) {
            // A crash between the ledger line and the state file: the grant is
            // consumed and no window ran (or the state write was lost). Seal it.
            self.seal_from_ledger(&loaded.ledger, wall);
            if let Ok(reloaded) = self.store.load() {
                inner.last_handback = last_handback(&reloaded.ledger);
            }
            return ResumeOutcome::Closed;
        }
        match inner.state.phase {
            Phase::Closed => ResumeOutcome::Closed,
            Phase::Closing => {
                if self.verify_persisted(inner, &loaded).is_err() {
                    return self.fault_locked(inner);
                }
                let reason = inner
                    .state
                    .close_reason
                    .unwrap_or(CloseReason::StateUnverifiable);
                match self.finish_close_locked(inner) {
                    Ok(_) => ResumeOutcome::ClosedAtStart(reason),
                    Err(_) => self.fault_locked(inner),
                }
            }
            Phase::Pending | Phase::Open => {
                let Ok(opening) = self.verify_persisted(inner, &loaded) else {
                    return self.fault_locked(inner);
                };
                if let Some(guard) = opening {
                    Self::apply_opening(&mut inner.state, &guard);
                }
                // The drive grace journal is adopted before the restart gap is
                // measured, so the gap runs to the grace's end, not the
                // signed one, and stops at any end the journal recorded.
                let journal = if inner.state.phase == Phase::Open {
                    self.adopt_journal(inner)
                } else {
                    Ok(None)
                };
                if inner.state.phase == Phase::Open {
                    let ended = journal.as_ref().ok().and_then(Option::as_ref).and_then(|journal| journal.ended_at);
                    self.record_restart_gap(inner, wall, ended);
                }
                let journal = match journal {
                    Ok(journal) => journal,
                    Err(reason) => return self.close_at_start(inner, reason, wall),
                };
                match self.verify_anchor(inner) {
                    Ok(()) => self.resume_active(inner, wall, mono, journal),
                    // The authority cannot be checked now: close, keep the
                    // store, and let a later open check the anchor again.
                    Err(Refusal::AnchorUnavailable) => {
                        self.close_at_start(inner, CloseReason::StateUnverifiable, wall)
                    }
                    // A restored or otherwise superseded window.
                    Err(_) => self.fault_locked(inner),
                }
            }
        }
    }

    /// Records the interval a stopped process did not observe as a gap, even
    /// when this start must close for expiry, reboot or a bad clock. It runs
    /// from the last tick or the start of a persisted ongoing stall, whichever
    /// is earlier, to this start, within the grant. The resume or close state
    /// write persists both the gap and the removal of the ongoing stall.
    fn record_restart_gap(&self, inner: &mut Inner, wall: i64, ended: Option<i64>) {
        let (Some(opened_at), Some(expires_at)) = (
            inner.state.opened_at,
            inner
                .state
                .grant
                .as_ref()
                .map(|grant| Self::authorised_end(&inner.state, &grant.body)),
        ) else {
            return;
        };
        let ticked = inner.state.watermark.max(opened_at);
        let start = ticked.min(inner.state.stall_from.take().unwrap_or(ticked)).max(opened_at);
        let end = wall.min(expires_at).min(ended.unwrap_or(i64::MAX));
        if let Some(gap) = self.trim_gap_to_newest_row(start, end) {
            inner.state.gaps.push(gap);
        }
    }

    /// Retains the Hub's own rows in a candidate gap (review finding #39).
    fn trim_gap_to_newest_row(&self, start: i64, end: i64) -> Option<Gap> {
        if end <= start {
            return None;
        }
        let from_ms = start.checked_mul(1000)?;
        let until_ms = end.checked_mul(1000)?;
        let start = match self.handback.newest_row(from_ms, until_ms) {
            NewestHubRow::Unknown => return None,
            NewestHubRow::Absent => start,
            // Coverage is half-open in milliseconds: the gap starts on the
            // first whole second after the row, so the row stays covered.
            NewestHubRow::At(at_ms) => start.max(at_ms.div_euclid(1000) + 1),
        };
        (end > start).then_some(Gap { start, end })
    }

    /// Checks a persisted Pending, Open or Closing state against the trust
    /// record and the Hub ledger. The signed grant must verify for this host
    /// and trust epoch and match the recorded digest; the ledger's last
    /// consumption must be this grant; Pending and Open must have no close
    /// after it, a monotonic deadline that follows from the anchor and the
    /// signed expiry, and, when Open, an `opened` line repeating the anchor.
    /// Returns the opening anchor if the state replacement was interrupted.
    /// A parseable but inconsistent state is refused.
    fn verify_persisted(
        &self,
        inner: &Inner,
        loaded: &Loaded,
    ) -> Result<Option<ClockGuard>, Refusal> {
        let bad = Refusal::StateUnverifiable;
        let trust = inner.trust.as_ref().ok_or(bad)?;
        let state = &inner.state;
        let grant = state.grant.as_ref().ok_or(bad)?;
        let body = &grant.body;
        if body.issuer_key_id != trust.document.issuer_key_id
            || body.host_id != self.host_id
            || body.trust_epoch != trust.document.trust_epoch
        {
            return Err(bad);
        }
        grant
            .verify(&trust.document.verifying_key().map_err(|_| bad)?)
            .map_err(|_| bad)?;
        body.check_shape().map_err(|_| bad)?;
        let digest = body.digest().map_err(|_| bad)?;
        if state.grant_digest.as_deref() != Some(digest.as_str()) {
            return Err(bad);
        }
        let index = loaded
            .ledger
            .iter()
            .rposition(|line| matches!(line.entry, HubEntry::Consumed { .. }))
            .ok_or(bad)?;
        let HubEntry::Consumed {
            seq,
            grant_digest,
            host_id,
            starts_at,
            expires_at,
            ..
        } = &loaded.ledger[index].entry
        else {
            return Err(bad);
        };
        if *seq != body.seq
            || *grant_digest != digest
            || *host_id != body.host_id
            || *starts_at != body.starts_at
            || *expires_at != body.expires_at
        {
            return Err(bad);
        }
        let after = &loaded.ledger[index + 1..];
        let closed = after.iter().any(
            |line| matches!(&line.entry, HubEntry::Closed { handback } if handback.seq == body.seq),
        );
        let opened = after.iter().rev().find_map(|line| match line.entry {
            HubEntry::Opened { seq, at, mono } if seq == body.seq => Some((at, mono)),
            _ => None,
        });
        let anchored = state.deadline_mono
            == deadline_mono_for(state.anchor_wall, state.anchor_mono, body.expires_at);
        // A drive grace in the state must be the grant's own, recorded by its
        // ledger line after the window opened.
        let grace_recorded = after.iter().any(|line| {
            matches!(&line.entry, HubEntry::DriveGrace { seq, until, vehicle_id, drive_id, .. }
                if *seq == body.seq
                    && Some(*until) == state.drive_grace_until
                    && state.drive_grace_drive.as_ref().is_some_and(|drive| {
                        drive.vehicle_id == *vehicle_id && drive.drive_id == *drive_id
                    }))
        });
        // An Open window in its grace also has its line; a Closing one may
        // hold a grace its record failed to sync.
        let grace_consistent = state.drive_grace_until.is_none_or(|until| {
            body.drive_grace() > 0
                && until == body.drive_grace_end()
                && (state.phase != Phase::Open || grace_recorded)
        });
        let consistent = grace_consistent
            && match state.phase {
                Phase::Closed | Phase::Closing => true,
                Phase::Pending => {
                    !closed
                        && anchored
                        && state.opened_at.is_none()
                        && state.close_reason.is_none()
                        && state.drive_grace_until.is_none()
                }
                Phase::Open => {
                    !closed
                        && anchored
                        && state.close_reason.is_none()
                        && state.opened_at == Some(state.anchor_wall)
                        && opened == Some((state.anchor_wall, state.anchor_mono))
                }
            };
        if !consistent {
            return Err(bad);
        }
        if state.phase != Phase::Pending || after.is_empty() {
            return Ok(None);
        }
        // Opened was synced before the Open state replacement. A second
        // crash can also leave Resumed lines before that replacement.
        // Recover the original anchor and use the ordinary Open restart
        // checks and gap accounting. Never issue a second opening.
        let HubEntry::Opened { seq, at, mono } = after[0].entry else {
            return Err(bad);
        };
        if seq != body.seq
            || !(body.starts_at..body.expires_at).contains(&at)
            || mono < state.anchor_mono
            || !after[1..]
                .iter()
                .all(|line| matches!(line.entry, HubEntry::Resumed { seq, .. } if seq == body.seq))
        {
            return Err(bad);
        }
        Ok(Some(ClockGuard::anchored(
            at,
            mono,
            body.expires_at,
            state.watermark,
        )))
    }

    /// The consumption anchor outside the data directory must name this
    /// trust epoch and this grant as the last one consumed. A newer epoch or
    /// a later grant means the state was restored from before them; a
    /// missing or unparseable anchor cannot vouch for it.
    fn verify_anchor(&self, inner: &Inner) -> Result<(), Refusal> {
        let trust = inner.trust.as_ref().ok_or(Refusal::StateUnverifiable)?;
        let seq = inner
            .state
            .grant
            .as_ref()
            .map(|grant| grant.body.seq)
            .ok_or(Refusal::StateUnverifiable)?;
        let value = self
            .anchor
            .read(&self.anchor_name())?
            .ok_or(Refusal::AnchorMissing)?;
        let (epoch, anchored_seq) = parse_anchor(&value).ok_or(Refusal::AnchorMismatch)?;
        if epoch != trust.document.trust_epoch {
            return Err(Refusal::AnchorMismatch);
        }
        match anchored_seq.cmp(&seq) {
            std::cmp::Ordering::Equal if value.ends_with(":open") => Ok(()),
            std::cmp::Ordering::Equal => Err(Refusal::GrantConsumed),
            std::cmp::Ordering::Greater => Err(Refusal::GrantConsumed),
            std::cmp::Ordering::Less => Err(Refusal::AnchorMismatch),
        }
    }

    /// Pin the close without ever lowering a newer epoch or consumption. A
    /// restored Closing snapshot can finish its handback but cannot revoke or
    /// revive a later grant. Legacy two-field anchors can be closed, but do
    /// not authorise an active-state resume.
    fn pin_closed(&self, grant: &super::grant::GrantBody) -> Result<(), Refusal> {
        let name = self.anchor_name();
        let value = self.anchor.read(&name)?.ok_or(Refusal::AnchorMissing)?;
        let pinned = parse_anchor(&value).ok_or(Refusal::AnchorMismatch)?;
        let expected = (grant.trust_epoch, grant.seq);
        if pinned > expected {
            return Ok(());
        }
        if pinned != expected {
            return Err(Refusal::AnchorMismatch);
        }
        if value.ends_with(":closed") {
            return Ok(());
        }
        self.anchor.write(&name, &format!("{}:{}:closed", grant.trust_epoch, grant.seq))
    }

    fn seal_from_ledger(&self, ledger: &[Line<HubEntry>], wall: i64) {
        let mut consumed = None;
        let mut opened_at = None;
        for line in ledger {
            match &line.entry {
                HubEntry::Consumed {
                    seq, grant_digest, ..
                } => {
                    consumed = Some((*seq, grant_digest.clone()));
                    opened_at = None;
                }
                HubEntry::Opened { at, .. } => opened_at = Some(*at),
                _ => {}
            }
        }
        if let Some((seq, digest)) = consumed {
            self.seal_orphan(seq, &digest, opened_at, wall);
        }
    }

    /// Resumes a verified Pending or Open window to its original deadlines.
    /// Clock, boot, expiry, monotonic deadline, offset and claim are all
    /// checked before the gate reopens; any failure closes the window.
    fn resume_active(
        &self,
        inner: &mut Inner,
        wall: i64,
        mono: u64,
        journal: Option<GraceJournal>,
    ) -> ResumeOutcome {
        let Some(grant) = inner.state.grant.as_ref().map(|grant| grant.body.clone()) else {
            return self.fault_locked(inner);
        };
        let phase = inner.state.phase;
        // A grace whose end the journal recorded closes at that end, or now
        // if the wall clock has since run back before it.
        if let Some(ended_at) = journal.as_ref().and_then(|journal| journal.ended_at) {
            return self.close_at_start(inner, CloseReason::Expired, ended_at.min(wall));
        }
        if wall < CLOCK_FLOOR_EPOCH_SECONDS
            || wall + DRIFT_TOLERANCE_SECONDS < inner.state.watermark
        {
            return self.close_at_start(inner, CloseReason::ClockInvalid, wall);
        }
        match self.clock.boot_time() {
            Ok(boot) if (boot - inner.state.boot_time).abs() <= BOOT_TIME_TOLERANCE_SECONDS => {}
            Ok(_) => return self.close_at_start(inner, CloseReason::Reboot, wall),
            Err(_) => return self.close_at_start(inner, CloseReason::ClockInvalid, wall),
        }
        // Past the signed expiry only a window in its drive grace resumes:
        // its journal shows the entry and no end, both clocks are before the
        // grace end, and the recorded drive reads open now.
        let in_grace = phase == Phase::Open && inner.state.drive_grace_until.is_some();
        let grace_end = (grant.drive_grace_end(), Self::grace_deadline_mono(&inner.state, &grant));
        let resumable = journal.is_some()
            && wall < grace_end.0
            && mono < grace_end.1
            && self.drive_continues(&inner.state);
        if (in_grace && !resumable) || (!in_grace && wall >= grant.expires_at) {
            return self.close_at_start(inner, CloseReason::Expired, wall);
        }
        let watermark = inner.state.watermark.max(wall);
        let guard = if phase == Phase::Open {
            // The original monotonic deadline holds only on a boot-scoped,
            // sleep-counting clock that has not run back; otherwise the
            // authorised remainder cannot be established and the window
            // fails closed.
            if !self.clock.mono_boot_scoped() || mono < inner.state.anchor_mono {
                return self.close_at_start(inner, CloseReason::ClockInvalid, wall);
            }
            let mut guard = ClockGuard {
                anchor_wall: inner.state.anchor_wall,
                anchor_mono: inner.state.anchor_mono,
                deadline_wall: if in_grace { grace_end.0 } else { grant.expires_at },
                deadline_mono: if in_grace { grace_end.1 } else { inner.state.deadline_mono },
                watermark,
            };
            match guard.check(wall, mono) {
                ClockVerdict::Ok => guard,
                ClockVerdict::Expired => {
                    return self.close_at_start(inner, CloseReason::Expired, wall);
                }
                ClockVerdict::Invalid => {
                    return self.close_at_start(inner, CloseReason::ClockInvalid, wall);
                }
            }
        } else {
            // Pending: nothing was authorised yet; the guard is anchored now
            // and again when the window opens.
            let guard = ClockGuard::anchored(wall, mono, grant.expires_at, watermark);
            inner.state.anchor_wall = wall;
            inner.state.anchor_mono = mono;
            inner.state.deadline_mono = guard.deadline_mono;
            guard
        };
        // The offset check completes before anything can reopen (R4).
        if self.check_offset().is_err() {
            return self.close_at_start(inner, CloseReason::ClockInvalid, wall);
        }
        match HostClaim::acquire(&self.claim_path) {
            Ok(claim) => inner.claim = Some(claim),
            Err(_) => return self.close_at_start(inner, CloseReason::ClaimLost, wall),
        }
        inner.guard = Some(guard);
        inner.last_ntp_mono = Some(mono);
        inner.ntp_failures = 0;
        inner.ntp_failing_since = None;
        inner.state.watermark = guard.watermark;
        if phase == Phase::Open {
            let resumed = self.store.append(HubEntry::Resumed {
                seq: grant.seq,
                at: wall,
            });
            if resumed.is_err() || self.store.write_state(&inner.state).is_err() {
                return self.close_at_start(inner, CloseReason::StateUnverifiable, wall);
            }
            match (self.grace_arm(&inner.state, &grant), journal) {
                (Some(arm), Some(journal)) if in_grace => {
                    self.gate.open_in_drive_grace(grant.seq, arm, journal);
                }
                (arm, _) => {
                    self.gate.open(grant.seq, guard.deadline_wall, guard.deadline_mono);
                    if let Some(arm) = arm {
                        self.gate.arm_drive_grace(arm);
                    }
                }
            }
        } else if self.store.write_state(&inner.state).is_err() {
            return self.close_at_start(inner, CloseReason::StateUnverifiable, wall);
        }
        ResumeOutcome::Resumed(phase)
    }

    /// Adopts the drive grace journal of an Open window at a restart, before
    /// anything else reads the state: an entry no state write recorded gets
    /// its `drive_grace` line and its state. `None` when there is no journal
    /// for this grant (no grace entered, or one whose end could not be
    /// recorded); `Err` when it contradicts the grant or the state.
    fn adopt_journal(&self, inner: &mut Inner) -> Result<Option<GraceJournal>, CloseReason> {
        let (Some(grant), Some(digest)) = (
            inner.state.grant.as_ref().map(|grant| grant.body.clone()),
            inner.state.grant_digest.clone(),
        ) else {
            return Ok(None);
        };
        let Some(journal) = GraceJournal::read(&self.store.grace_journal_path(), &digest) else {
            return Ok(None);
        };
        let until = grant.drive_grace_end();
        if grant.drive_grace() <= 0 || journal.until != until {
            return Err(CloseReason::StateUnverifiable);
        }
        match inner.state.drive_grace_until {
            Some(_) => {
                if inner.state.drive_grace_drive.as_ref() != Some(&journal.drive) {
                    return Err(CloseReason::StateUnverifiable);
                }
            }
            None => {
                self.store
                    .append(HubEntry::DriveGrace {
                        seq: grant.seq,
                        at: journal.entered_at,
                        until,
                        vehicle_id: journal.drive.vehicle_id.clone(),
                        drive_id: journal.drive.drive_id,
                    })
                    .map_err(|_| CloseReason::StateUnverifiable)?;
                inner.state.drive_grace_until = Some(until);
                inner.state.drive_grace_drive = Some(journal.drive.clone());
            }
        }
        Ok(Some(journal))
    }

    fn close_at_start(&self, inner: &mut Inner, reason: CloseReason, wall: i64) -> ResumeOutcome {
        // A start that does not resume a drive grace journals its end first,
        // durably, so a crash before the close is durable cannot let a later
        // start resume it. An end that cannot be written removes the journal.
        if let Some(digest) = inner.state.grant_digest.as_deref() {
            let path = self.store.grace_journal_path();
            if let Some(journal) = GraceJournal::read(&path, digest)
                && journal.ended_at.is_none()
            {
                let ended = GraceJournal {
                    ended_at: Some(wall),
                    ..journal
                };
                if ended.write(&path).is_err() {
                    let _ = std::fs::remove_file(&path);
                }
            }
        }
        self.begin_close(inner, reason, wall);
        match self.finish_close_locked(inner) {
            Ok(_) => ResumeOutcome::ClosedAtStart(reason),
            Err(_) => self.fault_locked(inner),
        }
    }

    // ---- import admission (design 2.10) -----------------------------------

    /// Admits a read-only import (or a data restore) only while Closed with
    /// the last handback synced. The shared window lock is held for the whole
    /// import, so `window open` is refused `import_running` meanwhile; import
    /// during Pending, Open or Closing is refused `window_active`.
    pub fn import_guard(&self) -> Result<ImportGuard, Refusal> {
        self.closed_guard(LockMode::Shared)
    }

    /// A repair needs the same closed phase and synced ledger as an
    /// import, but must exclude imports as well as window openings.
    pub(crate) fn repair_guard(&self, data_dir: &Path) -> Result<ImportGuard, Refusal> {
        if self.data_dir().as_deref() != Some(data_dir) {
            return Err(Refusal::StateUnverifiable);
        }
        self.closed_guard(LockMode::Exclusive)
    }

    fn closed_guard(&self, mode: LockMode) -> Result<ImportGuard, Refusal> {
        // Always-on collection is a window that never closes: no import,
        // repair pass or recovery runs beside it under this lock.
        if self.always_on {
            return Err(Refusal::WindowActive);
        }
        let inner = self.lock();
        if inner.fault {
            return Err(Refusal::StateUnverifiable);
        }
        if inner.state.phase != Phase::Closed {
            return Err(Refusal::WindowActive);
        }
        self.store.ensure_dir()?;
        // Keep the controller mutex from the phase check through flock.
        // Window opening takes both in this order. Keep the same file
        // reservation from the ledger check to the end of the pass.
        let lock = FileLock::acquire(&self.store.lock_path(), mode, false)?.ok_or(match mode {
            LockMode::Shared => Refusal::WindowActive,
            LockMode::Exclusive => Refusal::ImportRunning,
        })?;
        if inner.trust.is_some() || mode == LockMode::Exclusive {
            let loaded = self.store.load()?;
            if mode == LockMode::Exclusive {
                if loaded.trust != inner.trust {
                    return Err(Refusal::StateUnverifiable);
                }
                if loaded.state.phase != Phase::Closed {
                    return Err(Refusal::WindowActive);
                }
            }
            if !ledger_synced(&loaded.ledger) {
                return Err(Refusal::HandbackPending);
            }
        }
        Ok(ImportGuard { _lock: lock })
    }
}
