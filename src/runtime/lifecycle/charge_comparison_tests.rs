// SPDX-License-Identifier: AGPL-3.0-only

//! Every short sequence of readings after a finished charge, run twice: with
//! the empty rows kept, as before the rule, and with the rule. The session
//! state is encoded and decoded between readings, as the store does.
//! Synthetic data only.

use serde_json::json;

use super::charge_tests::{HOUR, MIN, T0};
use super::*;
use crate::hub_pack::ProjectionCharge;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    Idle,
    Power,
    Stopped,
    NoPower,
    Starting,
    Complete,
    Disconnected,
    IdleNoCounter,
    CompleteNoCounter,
    Service,
    Handback,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Counter {
    Same,
    Lower,
    Higher,
    Restart,
}

#[derive(Debug, Clone, Copy)]
struct Symbol {
    kind: Kind,
    counter: Counter,
    level_up: bool,
    long_gap: bool,
}

const fn symbol(kind: Kind, counter: Counter) -> Symbol {
    Symbol { kind, counter, level_up: false, long_gap: false }
}

const fn later(kind: Kind, counter: Counter) -> Symbol {
    Symbol { kind, counter, level_up: false, long_gap: true }
}

/// What the car last said, and when.
#[derive(Debug, Clone, Copy)]
struct Car {
    id: i64,
    at_ms: i64,
    counter: f64,
    level: i64,
}

fn reading(car: &mut Car, symbol: Symbol) -> LifecycleSample {
    car.id += 1;
    car.at_ms += if symbol.long_gap { 10 * HOUR } else { MIN };
    let state = match symbol.kind {
        Kind::Idle | Kind::Power | Kind::IdleNoCounter | Kind::Service => "Charging",
        Kind::Stopped => "Stopped",
        Kind::NoPower => "NoPower",
        Kind::Starting => "Starting",
        Kind::Complete | Kind::CompleteNoCounter => "Complete",
        Kind::Disconnected => "Disconnected",
        Kind::Handback => {
            return LifecycleSample {
                observation_id: car.id,
                observed_at_ms: car.at_ms,
                vehicle_state: "unknown".to_owned(),
                payload: json!({"record_type": "hub_lifecycle_event_v1", "event": "handback"}),
            };
        }
    };
    let without_counter = matches!(symbol.kind, Kind::IdleNoCounter | Kind::CompleteNoCounter);
    if !without_counter {
        car.counter = match symbol.counter {
            Counter::Same => car.counter,
            Counter::Lower => (car.counter - 0.02).max(0.0),
            Counter::Higher => car.counter + 0.28,
            Counter::Restart => 0.1,
        };
    }
    car.level += i64::from(symbol.level_up);
    let power = if matches!(symbol.kind, Kind::Power | Kind::Service) { 2 } else { 0 };
    let mut charge = json!({
        "timestamp": car.at_ms,
        "charging_state": state,
        "battery_level": car.level,
        "charger_power": power,
    });
    if !without_counter {
        charge["charge_energy_added"] = json!((car.counter * 100.0).round() / 100.0);
    }
    let mut vehicle = json!({"timestamp": car.at_ms, "odometer": 1000.0});
    if symbol.kind == Kind::Service {
        vehicle["service_mode"] = json!(true);
    }
    LifecycleSample {
        observation_id: car.id,
        observed_at_ms: car.at_ms,
        vehicle_state: "online".to_owned(),
        payload: json!({
            "record_type": "owner_api_vehicle_data_v1",
            "source_vehicle_id": "9",
            "source_vehicle_state": "online",
            "provider_raw_json": {"response": {"charge_state": charge, "vehicle_state": vehicle}},
        }),
    }
}

/// One side of the comparison between two readings.
#[derive(Clone)]
struct Side {
    state: Vec<u8>,
    rows: Vec<ProjectionCharge>,
}

impl Side {
    fn read(&mut self, sample: &LifecycleSample, keep_empty: bool) {
        let state = OpenSessionState::decode(&self.state).expect("decode");
        KEEP_EMPTY_CHARGES.set(keep_empty);
        let step = apply_sample(state, 1, sample).expect("apply");
        KEEP_EMPTY_CHARGES.set(false);
        self.state = step.state.encode().expect("encode");
        self.rows.extend(step.delta.charges);
    }
}

fn holds_no_energy(row: &ProjectionCharge) -> bool {
    row.charge_energy_added == Some(0.0) && row.charge_energy_used_kwh.unwrap_or(0.0) == 0.0
}

/// What differs, `None` when the rule's rows are the old rows without the
/// empty ones that follow another row of the same plug-in.
fn difference(old: &Side, new: &Side) -> Option<&'static str> {
    let kept = |row: &&ProjectionCharge| !holds_no_energy(row) || row.continues_plug_in != Some(true);
    let expected = old.rows.iter().filter(kept).collect::<Vec<_>>();
    let actual = new.rows.iter().collect::<Vec<_>>();
    let total = |rows: &[&ProjectionCharge]| -> f64 {
        rows.iter().filter_map(|row| row.charge_energy_added).sum()
    };
    if total(&expected) - total(&actual) > 1e-9 {
        Some("energy lost")
    } else if total(&actual) - total(&expected) > 1e-9 {
        Some("energy added")
    } else if expected != actual {
        Some("rows differ")
    } else if old.state != new.state {
        Some("state differs")
    } else {
        None
    }
}

#[derive(Default)]
struct Outcome {
    sequences: u64,
    /// Sequences whose old rows include one that the rule drops.
    with_dropped_rows: u64,
    failures: std::collections::BTreeMap<&'static str, (u64, String)>,
}

impl Outcome {
    fn merge(&mut self, other: Self) {
        self.sequences += other.sequences;
        self.with_dropped_rows += other.with_dropped_rows;
        for (kind, (count, example)) in other.failures {
            let entry = self.failures.entry(kind).or_insert_with(|| (0, example.clone()));
            entry.0 += count;
            if example.len() < entry.1.len() {
                entry.1 = example;
            }
        }
    }
}

fn walk(
    alphabet: &[Symbol],
    depth: usize,
    car: Car,
    old: &Side,
    new: &Side,
    path: &mut Vec<Symbol>,
    symbol: Symbol,
    outcome: &mut Outcome,
) {
    let (mut car, mut old, mut new) = (car, old.clone(), new.clone());
    let sample = reading(&mut car, symbol);
    old.read(&sample, true);
    new.read(&sample, false);
    path.push(symbol);
    outcome.sequences += 1;
    outcome.with_dropped_rows += u64::from(old.rows.len() > new.rows.len());
    if let Some(kind) = difference(&old, &new) {
        let example = format!("{path:?}");
        outcome.failures.entry(kind).or_insert((0, example)).0 += 1;
    }
    if depth > 1 {
        for &next in alphabet {
            walk(alphabet, depth - 1, car, &old, &new, path, next, outcome);
        }
    }
    path.pop();
}

/// Every sequence of one to `depth` readings from `alphabet`.
fn compare(alphabet: &[Symbol], depth: usize) -> Outcome {
    let mut car = Car { id: 0, at_ms: T0, counter: 37.30, level: 80 };
    let mut side = Side {
        state: OpenSessionState::new().encode().expect("encode"),
        rows: Vec::new(),
    };
    for start in [symbol(Kind::Power, Counter::Same), symbol(Kind::Complete, Counter::Same)] {
        let mut sample = reading(&mut car, start);
        if start.kind == Kind::Complete {
            car.counter = 37.32;
            sample.payload["provider_raw_json"]["response"]["charge_state"]["charge_energy_added"] =
                json!(37.32);
        }
        side.read(&sample, false);
    }
    assert_eq!(side.rows.len(), 1, "the finished charge");
    let threads = std::thread::available_parallelism().map_or(4, std::num::NonZero::get);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut outcome = Outcome::default();
    std::thread::scope(|scope| {
        let workers = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    let mut outcome = Outcome::default();
                    // One first reading to a job.
                    loop {
                        let job = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some(&first) = alphabet.get(job) else {
                            break outcome;
                        };
                        let mut path = Vec::new();
                        walk(alphabet, depth, car, &side, &side, &mut path, first, &mut outcome);
                    }
                })
            })
            .collect::<Vec<_>>();
        for worker in workers {
            outcome.merge(worker.join().expect("worker"));
        }
    });
    outcome
}

/// Every reading with every counter, level and gap.
fn full() -> Vec<Symbol> {
    use Kind::*;
    let mut alphabet = Vec::new();
    for long_gap in [false, true] {
        alphabet.push(Symbol { kind: Handback, counter: Counter::Same, level_up: false, long_gap });
        for level_up in [false, true] {
            for kind in [IdleNoCounter, CompleteNoCounter] {
                alphabet.push(Symbol { kind, counter: Counter::Same, level_up, long_gap });
            }
            for counter in [Counter::Same, Counter::Lower, Counter::Higher, Counter::Restart] {
                for kind in
                    [Idle, Power, Stopped, NoPower, Starting, Complete, Disconnected, Service]
                {
                    alphabet.push(Symbol { kind, counter, level_up, long_gap });
                }
            }
        }
    }
    alphabet
}

/// The readings that open, hold, end and break a row; the level never rises.
fn middle() -> Vec<Symbol> {
    use Counter::*;
    use Kind::*;
    vec![
        symbol(Idle, Same),
        symbol(Idle, Lower),
        symbol(Idle, Restart),
        symbol(Power, Higher),
        symbol(Stopped, Same),
        symbol(NoPower, Higher),
        symbol(Starting, Same),
        symbol(Complete, Same),
        symbol(Complete, Higher),
        symbol(Complete, Restart),
        symbol(Disconnected, Same),
        later(Disconnected, Higher),
        later(Idle, Same),
        later(Complete, Higher),
        symbol(IdleNoCounter, Same),
        symbol(CompleteNoCounter, Same),
        symbol(Service, Higher),
        symbol(Handback, Same),
    ]
}

fn narrow() -> Vec<Symbol> {
    use Counter::*;
    use Kind::*;
    vec![
        symbol(Idle, Same),
        symbol(Stopped, Same),
        symbol(Complete, Same),
        symbol(Complete, Higher),
        symbol(Disconnected, Same),
        symbol(Service, Higher),
        symbol(Handback, Same),
    ]
}

#[test]
fn the_rule_drops_empty_rows_and_changes_nothing_else() {
    let mut outcome = compare(&full(), 2);
    outcome.merge(compare(&middle(), 4));
    outcome.merge(compare(&narrow(), 6));
    println!(
        "{} sequences, {} with a dropped row, full alphabet {}",
        outcome.sequences,
        outcome.with_dropped_rows,
        full().len()
    );
    assert!(outcome.failures.is_empty(), "{:#?}", outcome.failures);
    assert!(outcome.with_dropped_rows > 0);
}
