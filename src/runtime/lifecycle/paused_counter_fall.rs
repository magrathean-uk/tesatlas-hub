// SPDX-License-Identifier: AGPL-3.0-only

// A lower counter that waits for the next charge reading (issue #13).
//
// While a charge is Active a fall beyond the dip tolerance already waits for one
// reading. A paused or complete charge (`Stopped`, `NoPower`, `Starting`,
// `Complete`) waits too, with one difference: the fall is withdrawn only by a
// next counter that [`paused_fall_contradicted`] accepts. Anything else (a
// counter still low, none, lost evidence or a longer silence) lets it take
// effect as it did at once before, so a waiting paused fall never leaves a
// total unknown.

#[cfg(test)]
thread_local! {
    /// Test switch for the comparison with the earlier rules: a paused fall
    /// takes effect at once.
    pub(crate) static PAUSED_FALL_AT_ONCE: std::cell::Cell<bool> =
        const { std::cell::Cell::new(false) };
}

/// The most a charger delivers, in kW: the bound on what a new session can have
/// charged between two readings.
const K_PAUSED_FALL_MAX_KW: f64 = 350.0;

/// Whether the next counter `now_kwh` withdraws a paused fall from
/// `before_kwh`, `elapsed_ms` after that value was read: the last reading that
/// carried a usable counter, not the last reading. It must be no restart
/// against that value, come within `T_gap`, and be one that no new session
/// could have charged back to: otherwise a real new session would be folded
/// into the old one and its energy lost.
///
/// The longer the time since that counter, the more a new session can have
/// charged, so the less may be withdrawn. A minute after 37.32 kWh a new
/// session holds at most 5.8 kWh, so a return to 37.32 is the old session; seven
/// minutes after, it can hold 40.8 kWh, so nothing is withdrawn.
fn paused_fall_contradicted(
    before_kwh: f64,
    now_kwh: f64,
    elapsed_ms: i64,
    t_gap_ms: i64,
) -> bool {
    let chargeable_kwh = K_PAUSED_FALL_MAX_KW * elapsed_ms.max(0) as f64 / MS_PER_HOUR;
    elapsed_ms <= t_gap_ms
        && !counter_restarted(before_kwh, now_kwh)
        && counter_restarted(before_kwh, chargeable_kwh)
}

/// Whether a lower counter in this class of reading waits at all.
fn paused_fall_waits(class: ChargeEvidence) -> bool {
    #[cfg(test)]
    if PAUSED_FALL_AT_ONCE.get() {
        return false;
    }
    matches!(class, ChargeEvidence::Hold | ChargeEvidence::Complete)
}

/// Whether the fallen reading of an open paused charge may wait. The time of the
/// counter it fell from must be known, and the row must not already hold an
/// undecided fall (an imported one can): a second one folded on top of it would
/// count the charge twice in one row. A reading whose
/// battery level or range is higher can prove a charge of its own (C1 R70), and
/// a `Complete` one with a lower level is retained for its next reading
/// ([`recover_completed_gap_charge`]); both take effect at once.
fn open_paused_fall_waits(
    open: &OpenCharge,
    parsed: &ParsedSample,
    class: ChargeEvidence,
) -> bool {
    let (higher, lower) = match (parsed.battery_level, open.last_battery_level) {
        (Some(now), Some(before)) => (now > before, now < before),
        _ => (
            matches!((parsed.rated_range_km, open.last_rated_range_km),
                (Some(now), Some(before)) if now > before),
            false,
        ),
    };
    paused_fall_waits(class)
        && open.last_counter_at_ms.is_some()
        && open.pending_counter_reset_kwh.is_none()
        && !higher
        && !(lower && class == ChargeEvidence::Complete)
}

/// Resolve a provisional counter reset (issue #13) before this observation's
/// closes. Only lost evidence or the next sample-anchoring observation decides
/// it; anything else (a discovery, a stream frame) leaves it waiting.
///
/// For a fall of an Active charge:
///
/// - A usable counter that is still a restart against the open charge's last
///   counter corroborates the reset: the charge closes at its own evidence,
///   which the pending sample never touched, and the pending sample starts the
///   successor; the restart against the ledger's last counter gives it a zero
///   baseline and the session fee (design 2.3), as the close at the fall would
///   have done.
/// - Anything else attaches the unchanged sample to the open charge: a
///   returning counter contradicts the reset and the fold leaves that reading
///   out of the derived energy; a missing counter, lost evidence or hand-back
///   leaves the counter-dependent totals unknown ([`fold_energy_counter`]).
///
/// A fall of a paused charge is attached only when the next counter contradicts
/// it ([`paused_fall_contradicted`]); otherwise [`apply_paused_fall`] applies
/// it.
fn resolve_pending_counter_reset(
    state: &mut OpenSessionState,
    observation: &Observation<'_>,
    lost_evidence: bool,
    delta: &mut LifecycleDelta,
) -> Result<(), LifecycleError> {
    let Some(pending) = state.pending_counter_reset.as_ref() else {
        return Ok(());
    };
    let Some(open) = state
        .open_charge
        .as_ref()
        .filter(|open| open.id == pending.charge_id)
    else {
        state.pending_counter_reset = None;
        return Ok(());
    };
    if !lost_evidence && !anchors_charge_sample(state, observation) {
        return Ok(());
    }
    let next = usable_energy_counter_of(observation.parsed).zip(open.last_energy_added);
    let corroborated =
        !lost_evidence && next.is_some_and(|(now, last)| counter_restarted(last, now));
    let paused = pending.paused;
    let elapsed_ms = open
        .last_counter_at_ms
        .map(|at| observation.parsed.charge_timestamp_ms.saturating_sub(at));
    let withdrawn = !lost_evidence
        && next.zip(elapsed_ms).is_some_and(|((now, last), elapsed_ms)| {
            paused_fall_contradicted(last, now, elapsed_ms, observation.t_gap_ms)
        });
    let Some(pending) = state.pending_counter_reset.take() else {
        return Ok(());
    };
    if paused && !withdrawn {
        return apply_paused_fall(state, pending, delta);
    }
    if !corroborated {
        let id = allocate_charge_sample_id(state)?;
        let mut sample = pending.sample;
        sample.id = id;
        if let Some(open) = state.open_charge.as_mut() {
            sample.charge_process_id = open.id;
            observe_charge_aggregate(open, &sample);
            observe_charge_sample(open, &sample);
            open.last_sample_timestamp_ms = Some(sample.timestamp_ms);
        }
        delta.open_charge_samples.push(sample);
        if pending.completed {
            // The contradicted reading still said `Complete`, so the row ends
            // there (C1 R63). Its counter is already decided.
            if let Some(open) = state.open_charge.as_mut() {
                open.pending_counter_reset_kwh = None;
            }
            let end_ms = state.open_charge.as_ref().map(OpenCharge::last_evidence_ms);
            if let Some(end_ms) = end_ms {
                close_open_charge(state, delta, end_ms, false, "complete")?;
            }
        }
        return Ok(());
    }
    let end_ms = open.last_evidence_ms();
    close_open_charge(state, delta, end_ms, false, "counter_restart")?;
    let start = pending.sample.timestamp_ms.max(end_ms);
    let ledger = open_from_ledger(
        state,
        usable_energy_counter(&pending.sample),
        pending
            .odometer_km
            .map(|km| (km, pending.odometer_coarse.unwrap_or(true))),
    );
    let id = allocate_charge_id(state)?;
    let mut open = OpenCharge::empty(id, observation.car_id, start);
    open.start_battery_level = pending.sample.battery_level;
    open.start_ideal_range_km = pending.sample.ideal_range_km;
    open.start_rated_range_km = pending.sample.rated_range_km;
    let coordinates = pending.coordinates.or_else(|| {
        state
            .parked_snapshot
            .as_ref()
            .and_then(|snapshot| valid_coordinates(snapshot.latitude, snapshot.longitude))
    });
    if let Some((latitude, longitude)) = coordinates {
        open.start_latitude = Some(latitude);
        open.start_longitude = Some(longitude);
    }
    open.last_odometer_km = pending.odometer_km;
    open.last_odometer_coarse = pending.odometer_coarse;
    ledger.preset(&mut open);
    let mut sample = pending.sample;
    sample.id = allocate_charge_sample_id(state)?;
    sample.charge_process_id = id;
    observe_charge_aggregate(&mut open, &sample);
    observe_charge_sample(&mut open, &sample);
    open.last_sample_timestamp_ms = Some(sample.timestamp_ms);
    delta.open_charge_samples.push(sample);
    state.open_charge = Some(open);
    delta.charge_transitions.push(ChargeTransition::new(true, "counter_restart"));
    Ok(())
}

/// What a paused fall does once nothing withdrew it: the row closes at its own
/// evidence, the plug-in ends (design 2.2 D4) and the parked car takes the
/// fallen reading's facts. No record opens from it, because only flowing energy
/// starts one (C1 R61); the current observation does that, from a zero baseline.
fn apply_paused_fall(
    state: &mut OpenSessionState,
    pending: PendingCounterReset,
    delta: &mut LifecycleDelta,
) -> Result<(), LifecycleError> {
    let Some(end_ms) = state.open_charge.as_ref().map(OpenCharge::last_evidence_ms) else {
        return Ok(());
    };
    close_open_charge(state, delta, end_ms, false, "counter_restart")?;
    state.charge_ledger = Some(ChargeLedger::default());
    let Some(snapshot) = state.parked_snapshot.as_mut() else {
        return Ok(());
    };
    let sample = pending.sample;
    let at_ms = sample.timestamp_ms.max(end_ms);
    snapshot.at_ms = Some(at_ms);
    snapshot.seen_at_ms = at_ms;
    snapshot.battery_level = sample.battery_level.or(snapshot.battery_level);
    snapshot.ideal_range_km = sample.ideal_range_km.or(snapshot.ideal_range_km);
    snapshot.rated_range_km = sample.rated_range_km.or(snapshot.rated_range_km);
    snapshot.energy_added_kwh = sample.charge_energy_added_kwh;
    // The fallen reading's vehicle group may be a cached one: never go back.
    if let Some(odometer) = pending.odometer_km
        && snapshot.odometer_km.is_none_or(|known| odometer >= known)
    {
        snapshot.odometer_km = Some(odometer);
        snapshot.odometer_coarse = pending.odometer_coarse.unwrap_or(true);
    }
    if let Some((latitude, longitude)) = pending.coordinates {
        snapshot.latitude = Some(latitude);
        snapshot.longitude = Some(longitude);
    }
    Ok(())
}

/// The same wait while no record is open, so that one low paused reading does
/// not renew the session ledger. As for an open row, the next charge reading
/// decides, with or without a counter. `Some(())` means this observation is
/// done with the ledger; `None` that it is judged as usual. `restarted` is
/// whether its counter is a restart against the ledger's. A row that closed
/// with a fall still undecided leaves nothing to wait for.
fn parked_paused_fall(
    ledger: &mut ChargeLedger,
    observation: &Observation<'_>,
    counter: Option<f64>,
    restarted: bool,
) -> Option<()> {
    let parsed = observation.parsed;
    let elapsed_ms = ledger
        .last_kwh_at_ms
        .map(|at| parsed.charge_timestamp_ms.saturating_sub(at));
    if !ledger.paused_fall_waiting {
        let waits = restarted
            && ledger.pending_fall_kwh.is_none()
            && paused_fall_waits(observation.charge)
            && elapsed_ms.is_some_and(|elapsed| elapsed <= observation.t_gap_ms);
        ledger.paused_fall_waiting = waits;
        return waits.then_some(());
    }
    if !observation.fresh.charge_session
        || (parsed.charging_state.is_none() && parsed.charge_energy_added.is_none())
    {
        return None;
    }
    ledger.paused_fall_waiting = false;
    let withdrawn = counter
        .zip(ledger.reference_kwh())
        .zip(elapsed_ms)
        .is_some_and(|((now, before), elapsed_ms)| {
            paused_fall_contradicted(before, now, elapsed_ms, observation.t_gap_ms)
        });
    if withdrawn {
        return None;
    }
    // Nothing withdrew it: the plug-in ended at the fall, as it did at once.
    *ledger = ChargeLedger::default();
    Some(())
}
