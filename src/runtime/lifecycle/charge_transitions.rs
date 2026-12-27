// SPDX-License-Identifier: AGPL-3.0-only

// How a charge row closes, and what is said about each open and close. The
// steps record a transition in the delta; the store holds it in a
// [`ChargeLog`] that is said after the commit, so a replay of the pure
// function and a rolled back transaction say nothing.

/// One charge that opened or closed. Fixed words and two numbers only: a log
/// line made of it names no car, place or account.
#[derive(Debug, Clone, PartialEq)]
pub struct ChargeTransition {
    opened: bool,
    rule: &'static str,
    charging_state: &'static str,
    source: &'static str,
    power_kw: Option<f64>,
    since_last_sample_s: Option<i64>,
    /// The row a close ended, never logged.
    closed_id: Option<i64>,
    /// The store kept no history row for this close.
    discarded: bool,
}

/// The most charge lines one transaction holds; the rest are only counted.
const K_CHARGE_LOG_LINES: usize = 32;

/// The charge lines of one transaction, held until it commits. Dropping it says
/// nothing.
#[derive(Debug, Default)]
pub(crate) struct ChargeLog {
    lines: Vec<ChargeTransition>,
    omitted: usize,
}

impl ChargeLog {
    pub(crate) fn push(
        &mut self,
        mut transition: ChargeTransition,
        discarded_ids: &std::collections::HashSet<i64>,
    ) {
        if self.lines.len() < K_CHARGE_LOG_LINES {
            transition.discarded = transition
                .closed_id
                .is_some_and(|id| discarded_ids.contains(&id));
            self.lines.push(transition);
        } else {
            self.omitted += 1;
        }
    }

    /// Say the lines. Only for a transaction whose commit succeeded.
    pub(crate) fn committed(self) {
        for transition in &self.lines {
            transition.log();
        }
        if self.omitted > 0 {
            tracing::info!(
                target: "collector.decision",
                omitted = self.omitted,
                "charge lines omitted"
            );
        }
    }
}

impl ChargeTransition {
    /// The observation's part is filled by [`describe_charge_transitions`].
    fn new(opened: bool, rule: &'static str) -> Self {
        Self {
            opened,
            rule,
            charging_state: "none",
            source: "none",
            power_kw: None,
            since_last_sample_s: None,
            closed_id: None,
            discarded: false,
        }
    }

    fn log(&self) {
        let Self {
            opened,
            rule,
            charging_state,
            source,
            power_kw,
            since_last_sample_s,
            discarded,
            ..
        } = *self;
        if discarded {
            tracing::info!(
                target: "collector.decision",
                rule, charging_state, source, power_kw, since_last_sample_s,
                "charge discarded"
            );
        } else if opened {
            tracing::info!(
                target: "collector.decision",
                rule, charging_state, source, power_kw, since_last_sample_s,
                "charge opened"
            );
        } else {
            tracing::info!(
                target: "collector.decision",
                rule, charging_state, source, power_kw, since_last_sample_s,
                "charge closed"
            );
        }
    }
}

/// The time "since the last sample" counts from: the open charge's last
/// evidence, or the last reading when no charge is open.
fn last_sample_ms(state: &OpenSessionState) -> Option<i64> {
    state
        .open_charge
        .as_ref()
        .map(OpenCharge::last_evidence_ms)
        .or(state.last_observed_at_ms)
}

/// Add this observation's facts to the transitions its steps recorded.
fn describe_charge_transitions(
    observation: &Observation<'_>,
    last_sample_ms: Option<i64>,
    delta: &mut LifecycleDelta,
) {
    let parsed = observation.parsed;
    // Known words only, so provider text never reaches a log line.
    let state_word = match parsed.charging_state.as_deref().and_then(normalise_enum_text) {
        Some("Charging") => "Charging",
        Some("Starting") => "Starting",
        Some("Stopped") => "Stopped",
        Some("NoPower") => "NoPower",
        Some("Complete") => "Complete",
        Some("Disconnected") => "Disconnected",
        Some(_) => "other",
        None => "none",
    };
    let source = match parsed.kind {
        SourceKind::Full => "full",
        SourceKind::Sparse => "sparse",
        SourceKind::Stream => "stream",
        SourceKind::Discovery => "vehicle_list",
        SourceKind::HubEvent => "hub_event",
        SourceKind::Unknown => "none",
    };
    for transition in &mut delta.charge_transitions {
        transition.charging_state = state_word;
        transition.source = source;
        transition.power_kw = nonnegative(parsed.charger_power_kw);
        // Dated by the observation itself: a sleeping car's reply can repeat a
        // cached charge group with an old time. Unknown (`None`) when there is
        // no earlier time, or when clock skew puts it after this observation.
        // It never means zero.
        transition.since_last_sample_s = last_sample_ms
            .map(|last| observation.t_obs().saturating_sub(last))
            .filter(|elapsed_ms| *elapsed_ms >= 0)
            .map(|elapsed_ms| elapsed_ms / 1_000);
    }
}

/// Which lack of evidence closed a charge in [`charge_close_step`].
fn charge_close_rule(
    state: &OpenSessionState,
    observation: &Observation<'_>,
    counter_fell: bool,
) -> &'static str {
    if observation.reach == Some(Reach::Asleep) {
        "asleep"
    } else if state.service_mode == Some(true) {
        "service_mode"
    } else if observation.drive == DriveEvidence::Motion {
        "motion"
    } else if observation.event() == Some(HubEventKind::Handback) {
        "handback"
    } else if counter_fell {
        "counter_restart"
    } else {
        "gap"
    }
}

/// Close the open charge (C1 R63, R64, R69, R71).
///
/// The end is never earlier than the start, so the closed row always passes
/// the timeline check of `finalize_charge`. The row is assembled by the
/// retained `finalize_charge`; the unit adds one `(charge id, latitude,
/// longitude)` entry when the start coordinates are known, which storage uses
/// to label the charge with the one geofence rule (R11, R81). Children travel
/// in the delta (R11), so a buffer kept in memory by a pure test is forwarded
/// like any other child and is empty in production. The close leaves the
/// parked snapshot behind (R69), with `unplugged` set when a `Disconnected`
/// sample ended the session, and writes the row's counter back to the session
/// ledger (design 2.4). `rule` is the short code of what closed it.
fn close_open_charge(
    state: &mut OpenSessionState,
    delta: &mut LifecycleDelta,
    end_ms: i64,
    unplugged: bool,
    rule: &'static str,
) -> Result<(), LifecycleError> {
    let Some(open) = state.open_charge.take() else {
        return Ok(());
    };
    let end_ms = end_ms.max(open.start_date_ms);
    state.parked_snapshot = Some(snapshot_after_charge(&open, end_ms, unplugged));
    write_ledger_at_close(state, &open, unplugged);
    let charge_id = open.id;
    let start_coordinates = open.start_latitude.zip(open.start_longitude);
    let closed = finalize_charge(open, Some(end_ms))?;
    delta.charges.push(closed.charge);
    if let Some((latitude, longitude)) = start_coordinates {
        delta
            .charge_start_coordinates
            .push((charge_id, latitude, longitude));
    }
    delta.open_charge_samples.extend(closed.samples);
    delta.charge_transitions.push(ChargeTransition {
        closed_id: Some(charge_id),
        ..ChargeTransition::new(false, rule)
    });
    Ok(())
}
