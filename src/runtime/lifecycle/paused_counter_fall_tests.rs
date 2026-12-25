// SPDX-License-Identifier: AGPL-3.0-only

//! One low counter reading while a charge is paused or complete: the fall
//! waits for the next charge reading, as an active one does (issue #13).
//! Synthetic data only.

use super::charge_tests::{MIN, T0, cv};
use super::*;

const ODOMETER: Option<f64> = Some(1000.0);

fn v(id: i64, state: &str, energy: f64) -> LifecycleSample {
    cv(id, T0 + id * MIN, state, Some(energy), Some(60), ODOMETER)
}

/// Every reading applied with the state stored and read back between them.
fn stored(samples: &[LifecycleSample]) -> (OpenSessionState, LifecycleDelta) {
    let mut state = OpenSessionState::new();
    let mut total = LifecycleDelta::default();
    for sample in samples {
        let step = apply_sample(state, 1, sample).expect("apply sample");
        merge_step_delta(&mut total, step.delta);
        state = OpenSessionState::decode(&step.state.encode().expect("encode")).expect("decode");
    }
    (state, total)
}

/// Energy of every closed row and of the row still open.
fn rows(samples: &[LifecycleSample]) -> Vec<Option<f64>> {
    let (state, delta) = stored(samples);
    delta
        .charges
        .iter()
        .map(|charge| charge.charge_energy_added)
        .chain(
            state
                .open_charge
                .as_ref()
                .map(|open| charge_energy_totals(open).added_kwh),
        )
        .collect()
}

#[test]
fn one_low_reading_while_paused_is_one_charge_counted_once() {
    for paused in ["Stopped", "NoPower", "Starting"] {
        let samples = [
            v(1, "Charging", 37.32),
            v(2, paused, 37.25),
            v(3, "Stopped", 37.33),
            v(4, "Charging", 37.40),
        ];
        assert_eq!(rows(&samples), vec![Some(37.40)], "{paused}");
    }
}

/// A contradicted `Complete` reading still ends its row where it was taken.
#[test]
fn a_contradicted_complete_reading_still_ends_the_charge() {
    let samples = [
        v(1, "Charging", 37.32),
        v(2, "Complete", 37.25),
        v(3, "Charging", 37.40),
    ];
    let (state, delta) = stored(&samples);
    assert_eq!(delta.charges.len(), 1);
    assert_eq!(delta.charges[0].charge_energy_added, Some(37.32));
    assert_eq!(delta.charges[0].end_date_ms, Some(T0 + 2 * MIN));
    let top_up = state.open_charge.expect("top-up");
    assert_eq!(charge_energy_totals(&top_up).added_kwh, Some(0.08));
}

/// The row of a completed charge is already closed: the low reading must not
/// renew the session ledger alone, or the top-up counts the whole counter.
#[test]
fn one_low_reading_after_completion_keeps_the_plug_in() {
    for paused in ["Stopped", "NoPower", "Complete"] {
        let samples = [
            v(1, "Charging", 37.32),
            v(2, "Complete", 37.32),
            v(3, paused, 37.25),
            v(4, "Stopped", 37.33),
            v(5, "Charging", 37.40),
        ];
        assert_eq!(rows(&samples), vec![Some(37.32), Some(0.08)], "{paused}");
    }
}

/// Two low readings are a corroborated fall, as for an active charge. The
/// second row starts from zero and counts the earlier energy again: a lasting
/// fall beyond the tolerance reads as a new Tesla session (C2 R76). This pins
/// that limit; the change does not remove it.
#[test]
fn a_lasting_fall_while_paused_still_reads_as_a_new_session() {
    for paused in ["Stopped", "NoPower", "Complete"] {
        let samples = [
            v(1, "Charging", 37.32),
            v(2, paused, 37.25),
            v(3, "Charging", 37.25),
        ];
        assert_eq!(rows(&samples), vec![Some(37.32), Some(37.25)], "{paused}");
    }
}

#[test]
fn a_new_session_on_the_same_plug_in_starts_one_reading_later() {
    let samples = [
        v(1, "Charging", 37.32),
        v(2, "Stopped", 0.0),
        v(3, "Charging", 0.50),
    ];
    let (state, delta) = stored(&samples);
    assert_eq!(delta.charges.len(), 1);
    assert_eq!(delta.charges[0].charge_energy_added, Some(37.32));
    assert_eq!(delta.charges[0].end_date_ms, Some(T0 + MIN));
    let open = state.open_charge.expect("successor");
    assert_eq!(open.start_date_ms, T0 + 3 * MIN);
    assert_eq!(charge_energy_totals(&open).added_kwh, Some(0.50));
}

/// A fall that nothing contradicts takes effect: the row keeps its known
/// energy, and is not left open or unknown.
#[test]
fn lost_evidence_after_a_paused_fall_closes_the_row_with_its_energy() {
    for ending in ["handback", "asleep", "no_counter"] {
        let last = match ending {
            "handback" => LifecycleSample {
                observation_id: 3,
                observed_at_ms: T0 + 3 * MIN,
                vehicle_state: "unknown".to_owned(),
                payload: serde_json::json!({
                    "record_type": "hub_lifecycle_event_v1", "event": "handback"}),
            },
            "asleep" => LifecycleSample {
                observation_id: 3,
                observed_at_ms: T0 + 3 * MIN,
                vehicle_state: "asleep".to_owned(),
                payload: serde_json::json!({
                    "record_type": "owner_api_discovery_v1",
                    "source_vehicle_id": "9",
                    "source_vehicle_state": "asleep"}),
            },
            _ => cv(3, T0 + 3 * MIN, "Stopped", None, Some(60), ODOMETER),
        };
        let samples = [v(1, "Charging", 37.32), v(2, "Stopped", 37.25), last];
        let (state, delta) = stored(&samples);
        assert!(state.open_charge.is_none(), "{ending}");
        assert!(state.pending_counter_reset.is_none(), "{ending}");
        assert_eq!(delta.charges.len(), 1, "{ending}");
        assert_eq!(delta.charges[0].charge_energy_added, Some(37.32), "{ending}");
        assert_eq!(delta.charges[0].end_date_ms, Some(T0 + MIN), "{ending}");
    }
}

/// After a long silence the old value proves nothing: a new session may have
/// charged back past it.
#[test]
fn a_paused_fall_is_not_withdrawn_after_a_long_silence() {
    for first in [false, true] {
        let mut samples = vec![v(1, "Charging", 37.32)];
        if first {
            samples.push(v(2, "Complete", 37.32));
        }
        samples.push(v(3, "Stopped", 0.0));
        samples.push(v(30, "Charging", 37.40));
        assert_eq!(rows(&samples), vec![Some(37.32), Some(37.40)], "parked {first}");
    }
}

/// A new session that has charged back to the old value by the next reading
/// reads like a returning counter. It is not merged: its energy would be lost.
#[test]
fn a_new_session_that_can_have_charged_back_is_not_merged() {
    for parked in [false, true] {
        let mut samples = vec![v(1, "Charging", 0.31)];
        if parked {
            samples.push(v(2, "Complete", 0.31));
        }
        samples.push(v(3, "Stopped", 0.03));
        samples.push(v(4, "Charging", 0.31));
        assert_eq!(rows(&samples), vec![Some(0.31), Some(0.31)], "parked {parked}");
    }
}

/// A higher battery level makes the fallen reading a charge of its own
/// (C1 R70), so it takes effect at once.
#[test]
fn a_fall_with_a_higher_battery_level_is_not_held() {
    let samples = [
        v(1, "Charging", 37.32),
        cv(2, T0 + 2 * MIN, "Complete", Some(10.0), Some(80), ODOMETER),
    ];
    assert_eq!(rows(&samples), vec![Some(37.32), Some(10.0)]);
}

/// The same higher level with a fall only just beyond the dip tolerance: the
/// earlier energy is counted again, as before.
#[test]
fn a_small_fall_with_a_higher_battery_level_is_not_held() {
    let samples = [
        v(1, "Charging", 37.32),
        cv(2, T0 + 2 * MIN, "Stopped", Some(37.25), Some(61), ODOMETER),
    ];
    assert_eq!(rows(&samples), vec![Some(37.32), Some(37.25)]);
}

fn silent(id: i64, at_ms: i64) -> LifecycleSample {
    cv(id, at_ms, "Stopped", None, Some(60), ODOMETER)
}

/// Readings without a counter prove nothing about it: the time a new session
/// may have charged in runs from the last reading that had one.
#[test]
fn readings_without_a_counter_do_not_shorten_the_time_of_an_open_charge() {
    let mut samples = vec![v(1, "Charging", 37.32)];
    samples.extend((1..=12).map(|step| silent(1 + step, T0 + (1 + 5 * step) * MIN)));
    for (id, minute, state, energy) in [
        (14, 62, "Stopped", 37.00),
        (15, 63, "Charging", 37.40),
        (16, 64, "Charging", 37.60),
    ] {
        samples.push(cv(id, T0 + minute * MIN, state, Some(energy), Some(60), ODOMETER));
    }
    assert_eq!(rows(&samples), vec![Some(37.32), Some(37.60)]);
}

#[test]
fn readings_without_a_counter_do_not_shorten_the_time_of_a_parked_car() {
    let samples = [
        v(1, "Charging", 10.00),
        v(2, "Complete", 10.00),
        silent(3, T0 + 3 * MIN),
        cv(4, T0 + 4 * MIN, "Stopped", Some(9.93), Some(60), ODOMETER),
        cv(5, T0 + 4 * MIN + MIN / 2, "Charging", Some(10.01), Some(60), ODOMETER),
    ];
    assert_eq!(rows(&samples), vec![Some(10.00), Some(10.01)]);
}

/// A charge reading without a counter decides a waiting fall against it, with
/// the row open or already closed.
#[test]
fn a_reading_without_a_counter_lets_the_fall_take_effect() {
    for closed in [false, true] {
        let mut samples = vec![v(1, "Charging", 37.32)];
        if closed {
            samples.push(v(2, "Complete", 37.32));
        }
        samples.push(v(3, "Stopped", 37.25));
        samples.push(silent(4, T0 + 4 * MIN));
        samples.push(v(5, "Charging", 37.33));
        assert_eq!(rows(&samples), vec![Some(37.32), Some(37.33)], "closed {closed}");
    }
}

/// The fallen reading can carry a cached vehicle group. Its older odometer must
/// not replace the newer one of the parked car.
#[test]
fn a_cached_odometer_of_a_fallen_reading_does_not_go_back() {
    let mut cached = cv(2, T0 + 2 * MIN, "Stopped", Some(37.25), Some(60), Some(990.0));
    cached.payload["provider_raw_json"]["response"]["vehicle_state"]["timestamp"] =
        serde_json::json!(T0);
    let samples = [
        v(1, "Charging", 37.32),
        cached,
        cv(3, T0 + 3 * MIN, "Stopped", None, Some(60), None),
    ];
    let (state, delta) = stored(&samples);
    assert_eq!(delta.charges.len(), 1);
    let odometer = state.parked_snapshot.expect("parked").odometer_km.expect("odometer");
    assert!(odometer > 1609.0, "{odometer}");
}

/// A row whose counter time is unknown (an older one) does not wait.
#[test]
fn a_fall_from_a_counter_of_unknown_time_is_not_held() {
    let mut state = apply_sample(OpenSessionState::new(), 1, &v(1, "Charging", 37.32))
        .expect("apply")
        .state;
    state.open_charge.as_mut().expect("open").last_counter_at_ms = None;
    let step = apply_sample(state, 1, &v(2, "Stopped", 37.25)).expect("apply");
    assert!(step.state.pending_counter_reset.is_none());
    assert_eq!(step.delta.charges.len(), 1);
}

/// An open charge taken over from an import with these counters, a minute apart,
/// then the live readings applied to it.
fn imported_rows(imported: &[f64], live: &[LifecycleSample]) -> Vec<Option<f64>> {
    let process: SourceDbChargingProcess = serde_json::from_value(serde_json::json!({
        "id": 80, "car_id": 1, "position_id": null, "address_id": null,
        "geofence_id": null, "start_date_ms": T0, "end_date_ms": null,
        "charge_energy_added": null, "charge_energy_used_kwh": null,
        "start_ideal_range_km": null, "end_ideal_range_km": null,
        "start_battery_level": 60, "end_battery_level": 60, "duration_min": null,
        "outside_temp_avg": null, "start_rated_range_km": null,
        "end_rated_range_km": null, "cost": null
    }))
    .expect("imported charging process");
    let samples: Vec<SourceDbCharge> = imported
        .iter()
        .zip(0..)
        .map(|(energy, step)| {
            super::tests::imported_charge_fixture(step + 1, 80, T0 + step * MIN, *energy, 60, 10.0)
        })
        .collect();
    let mut state = OpenSessionState::new();
    state.open_charge = Some(open_charge_from_source(&process, &samples));
    state.charge_ledger = Some(ChargeLedger::default());
    let mut total = LifecycleDelta::default();
    for sample in live {
        let step = apply_sample(state, 1, sample).expect("apply sample");
        merge_step_delta(&mut total, step.delta);
        state = OpenSessionState::decode(&step.state.encode().expect("encode")).expect("decode");
    }
    total
        .charges
        .iter()
        .map(|charge| charge.charge_energy_added)
        .chain(state.open_charge.as_ref().map(|open| charge_energy_totals(open).added_kwh))
        .collect()
}

/// The newest imported sample is the low one, so the row already holds an
/// undecided fall. A further wait would count the charge twice in one row: the
/// rows are those of a fall that takes effect at once, open or parked.
#[test]
fn an_imported_undecided_fall_is_not_held_again() {
    for (first, second, third, expected) in [
        ("Stopped", "Charging", None, 37.33),
        ("Stopped", "Stopped", Some("Charging"), 37.40),
    ] {
        let second_kwh = if third.is_some() { 37.33 } else { expected };
        let mut live = vec![v(2, first, 37.25), v(3, second, second_kwh)];
        if let Some(state) = third {
            live.push(v(4, state, expected));
        }
        let rows = imported_rows(&[37.32, 37.25], &live);
        PAUSED_FALL_AT_ONCE.set(true);
        let at_once = imported_rows(&[37.32, 37.25], &live);
        PAUSED_FALL_AT_ONCE.set(false);
        assert_eq!(rows, at_once, "{second}");
        assert_eq!(rows, vec![None, Some(expected)], "{second}");
    }
}

/// The 350 kW bound, from both sides: 3 min 20 s after 20.0 kWh a new session
/// can hold 19.4 kWh, so a return is the old one; 3 min 30 s after, it can hold
/// 20.4 kWh, so the fall takes effect.
#[test]
fn a_return_is_merged_only_inside_the_charging_bound() {
    for parked in [false, true] {
        for (after_ms, merged) in [(200_000, true), (210_000, false)] {
            let mut samples = vec![v(1, "Charging", 20.0)];
            if parked {
                samples.push(v(2, "Complete", 20.0));
            }
            let known_ms = T0 + if parked { 2 * MIN } else { MIN };
            for (id, at_ms, state, energy) in
                [(3, known_ms + MIN, "Stopped", 19.9), (4, known_ms + after_ms, "Charging", 20.0)]
            {
                samples.push(cv(id, at_ms, state, Some(energy), Some(60), ODOMETER));
            }
            let expected = match (parked, merged) {
                (false, true) => vec![Some(20.0)],
                (true, true) => vec![Some(20.0), Some(0.0)],
                (_, false) => vec![Some(20.0), Some(20.0)],
            };
            assert_eq!(rows(&samples), expected, "parked {parked}, {after_ms} ms");
        }
    }
}

/// Above 87.5 kWh no new session can have charged back within `T_gap`, so only
/// `T_gap` itself stops a late return from being merged.
#[test]
fn a_large_counter_that_returns_after_the_gap_limit_is_not_merged() {
    for parked in [false, true] {
        let mut samples = vec![v(1, "Charging", 95.0)];
        if parked {
            samples.push(v(2, "Complete", 95.0));
        }
        let known = if parked { 2 } else { 1 };
        samples.push(v(known + 1, "Stopped", 94.9));
        samples.push(v(known + 16, "Charging", 95.0));
        assert_eq!(rows(&samples), vec![Some(95.0), Some(95.0)], "parked {parked}");
    }
}

/// A `Complete` reading with a lower battery level takes effect at once.
#[test]
fn a_complete_reading_with_a_lower_battery_level_is_not_held() {
    let samples = [
        v(1, "Charging", 37.32),
        cv(2, T0 + 2 * MIN, "Complete", Some(37.25), Some(59), ODOMETER),
    ];
    let (state, delta) = stored(&samples);
    assert!(state.pending_counter_reset.is_none());
    assert!(state.open_charge.is_none());
    assert_eq!(delta.charges.len(), 1);
    assert_eq!(delta.charges[0].charge_energy_added, Some(37.32));
}
