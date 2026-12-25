// SPDX-License-Identifier: AGPL-3.0-only

//! A charge that sits at its limit: each `Charging` and `Complete` pair after
//! the charge closes a row with no energy, and none of those rows is kept.
//! Synthetic data only.

use serde_json::json;

use super::charge_tests::{HOUR, MIN, SEC, T0, cv};
use super::*;

/// One reading of a parked car at 80 %. `kw` is `charger_power`.
fn reading(id: i64, t: i64, state: &str, energy: Option<f64>, kw: i64) -> LifecycleSample {
    let mut sample = cv(id, t, state, energy, Some(80), Some(1000.0));
    sample.payload["provider_raw_json"]["response"]["charge_state"]["charger_power"] = json!(kw);
    sample
}

fn run(samples: &[LifecycleSample]) -> LifecycleStep {
    apply_samples(OpenSessionState::new(), 1, samples).expect("apply samples")
}

fn energies(delta: &LifecycleDelta) -> Vec<Option<f64>> {
    delta
        .charges
        .iter()
        .map(|charge| charge.charge_energy_added)
        .collect()
}

/// A charge that reached its limit at 37.32 kWh.
fn finished() -> Vec<LifecycleSample> {
    vec![
        reading(1, T0, "Charging", Some(37.30), 2),
        reading(2, T0 + MIN, "Complete", Some(37.32), 0),
    ]
}

#[test]
fn a_charge_at_its_limit_gives_no_empty_rows() {
    let mut samples = finished();
    let mut id = 3;
    for pair in 0..10 {
        let t = T0 + (2 + pair) * MIN;
        samples.push(reading(id, t, "Charging", Some(37.30), 0));
        samples.push(reading(id + 1, t + SEC, "Complete", Some(37.30), 0));
        id += 2;
    }
    let idle = run(&samples);
    assert_eq!(energies(&idle.delta), vec![Some(37.32)]);
    assert_eq!(idle.delta.discarded_charge_ids.len(), 10);
    // The dropped rows leave no sample and no coordinates behind.
    let kept = idle.delta.charges[0].id;
    assert!(idle.delta.open_charge_samples.iter().all(|s| s.charge_process_id == kept));
    assert!(idle.delta.charge_start_coordinates.iter().all(|(id, _, _)| *id == kept));

    samples.push(reading(id, T0 + 20 * MIN, "Charging", Some(37.28), 1));
    samples.push(reading(id + 1, T0 + 80 * MIN, "Complete", Some(38.84), 0));
    let result = run(&samples);
    assert_eq!(energies(&result.delta), vec![Some(37.32), Some(1.52)]);
    assert_eq!(result.delta.charges[1].start_date_ms, T0 + 20 * MIN);
}

/// Sequences in which holding back the opening of a row lost energy.
#[test]
fn energy_after_an_idle_reading_is_kept() {
    for pause in ["Stopped", "NoPower", "Starting", "Charging"] {
        for end in ["Complete", "Disconnected"] {
            let mut samples = finished();
            samples.push(reading(3, T0 + 2 * MIN, "Charging", Some(37.32), 0));
            samples.push(reading(4, T0 + 3 * MIN, pause, Some(37.32), 0));
            samples.push(reading(5, T0 + 4 * MIN, end, Some(37.60), 0));
            let result = run(&samples);
            assert_eq!(energies(&result.delta), vec![Some(37.32), Some(0.28)], "{pause} {end}");
            assert_eq!(result.delta.charges[1].start_date_ms, T0 + 2 * MIN);
        }
    }
}

/// The first row of a plug-in carries its session fee, so it stays even empty.
#[test]
fn the_first_row_of_a_plug_in_is_kept() {
    let mut samples = finished();
    samples.push(reading(3, T0 + 2 * MIN, "Disconnected", Some(37.32), 0));
    samples.push(reading(4, T0 + HOUR, "Charging", Some(0.0), 0));
    samples.push(reading(5, T0 + HOUR + SEC, "Complete", Some(0.0), 0));
    samples.push(reading(6, T0 + 2 * HOUR, "Charging", Some(0.0), 0));
    samples.push(reading(7, T0 + 2 * HOUR + SEC, "Complete", Some(0.0), 0));
    let result = run(&samples);
    assert_eq!(energies(&result.delta), vec![Some(37.32), Some(0.0)]);
    assert_eq!(result.delta.charges[1].continues_plug_in, Some(false));
}
