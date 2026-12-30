// SPDX-License-Identifier: AGPL-3.0-only

//! Every short sequence of readings, under the rule that lets a paused fall
//! wait and under the earlier rule (`PAUSED_FALL_AT_ONCE`). The side under test
//! has its state encoded and decoded between readings, as the store does.
//! Synthetic data only.
//!
//! The model of the car: each sequence starts with `Charging`. The session's
//! true counter rises by 0.28 or restarts near zero (a new session); a lower
//! reading is a low *reading* and leaves the true value as it was. The true
//! energy of a sequence is the sum of the highest value of each session.
//!
//! Which fall must wait, and whether the next reading contradicts it, is told
//! here from the readings and from what the earlier rule holds, never from the
//! state of the new rule. What must hold, for every sequence: the new rows are
//! the rows of the earlier rule for the same readings with each contradicted
//! low counter replaced by the one it fell from. Disabling the wait of an open
//! row or of a parked car fails both sweeps.
//!
//! Covered, after the first reading:
//!
//! - from 37.32, three readings deep: `Charging`, `Stopped`, `Starting`,
//!   `Complete` and `Disconnected` with every counter after a minute and four of
//!   them after half an hour, a few `NoPower` and zero-power `Charging` ones, a
//!   stream frame, service mode and a hand-back;
//! - from 37.32, five deep, and from 0.31 (a small first charge), four deep:
//!   the nine readings that decide a fall, among them one without a counter
//!   after a minute and after half an hour.
//!
//! Not covered: `NoPower` and `Starting` deeper than three, a low reading
//! followed by more than four others, moving or cached odometers, changing
//! battery levels other than a rise with the counter.
//!
//! Where the rows differ from the earlier rule's, and why that is right. They
//! are always the rows the same readings give without the low one, so:
//!
//! - Fewer rows, or less energy, "above" the truth before: the earlier rule
//!   split a charge on the low reading and counted its energy twice.
//! - The same energy: only where a row ends differs. It stays open to later
//!   evidence instead of ending at the reading before the low one.
//! - Still "above" the truth after: a further low reading that nothing
//!   contradicts (two in a row, one after a long silence) reads as a new
//!   session, as before.
//! - "Below" the truth, by 0.03 kWh: a new session that only paused readings
//!   report opens no row (C1 R61), under either rule. Where the earlier total
//!   was "above", its double count hid this.
//! - An unknown total that the earlier rule knew: an active charge's counter
//!   falls in the last reading, so the fall of issue #13 is never decided and
//!   the row's total is unknown, exactly as without the low reading. The earlier
//!   rule had closed the row before that, at the low reading.
//! - A known total that the earlier rule left unknown: the earlier rule had
//!   opened a second row on the low reading's account, and a later reading
//!   without a counter fell into it.

use std::collections::BTreeMap;

use serde_json::json;

use super::charge_tests::{MIN, T0, cv, sframe};
use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Reading {
    Car(&'static str, Counter, Gap),
    /// A position and battery frame with no charge state and no counter.
    Stream,
    Service,
    Handback,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Counter {
    Same,
    Low02,
    Low07,
    Up,
    Restart,
    Missing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Gap {
    Normal,
    Long,
}

/// The default `T_gap`, restated so that the expectation is the test's own.
const T_GAP: i64 = 15 * MIN;

/// Start, end, energy added and whether the row continues a plug-in.
type Row = (i64, Option<i64>, Option<f64>, Option<bool>);

#[derive(Clone)]
struct Side {
    state: OpenSessionState,
    rows: Vec<Row>,
}

/// A paused fall that the next charge reading may contradict.
#[derive(Clone, Copy)]
struct Fall {
    /// The counter it fell from, and when that was read.
    before: f64,
    at: i64,
    /// A row was open: lost evidence then decides the fall too.
    in_row: bool,
}

#[derive(Clone)]
struct Node {
    old: Side,
    new: Side,
    /// The earlier rule over the readings with every contradicted fall removed;
    /// `None` while nothing was contradicted and it is `old`.
    clean: Option<Side>,
    /// `clean` as it will be if the waiting fall is contradicted.
    if_contradicted: Option<Side>,
    fall: Option<Fall>,
    /// When the counter that the next one is judged against was read.
    counter_at: Option<i64>,
    id: i64,
    t: i64,
    /// True counter of the current session and energy of the finished ones.
    session: f64,
    finished: f64,
    level: i64,
    /// Energy of new sessions that only paused readings reported.
    paused_only: f64,
}

fn row(charge: &ProjectionCharge) -> Row {
    (
        charge.start_date_ms,
        charge.end_date_ms,
        charge.charge_energy_added,
        charge.continues_plug_in,
    )
}

fn apply(side: &mut Side, sample: &LifecycleSample, at_once: bool) {
    PAUSED_FALL_AT_ONCE.set(at_once);
    let step = apply_sample(std::mem::take(&mut side.state), 1, sample).expect("apply");
    PAUSED_FALL_AT_ONCE.set(false);
    side.rows.extend(step.delta.charges.iter().map(row));
    // Only the side under test goes through the store's encoding, for speed.
    side.state = if at_once {
        step.state
    } else {
        OpenSessionState::decode(&step.state.encode().expect("encode")).expect("decode")
    };
}

fn handback(id: i64, t: i64) -> LifecycleSample {
    LifecycleSample {
        observation_id: id,
        observed_at_ms: t,
        vehicle_state: "unknown".to_owned(),
        payload: json!({"record_type": "hub_lifecycle_event_v1", "event": "handback"}),
    }
}

/// The reading as a sample, and the counter it carries.
fn sample(node: &mut Node, reading: Reading) -> (LifecycleSample, Option<f64>) {
    node.id += 1;
    let (state, counter, gap) = match reading {
        Reading::Handback => {
            node.t += MIN;
            return (handback(node.id, node.t), None);
        }
        Reading::Stream => {
            node.t += MIN;
            return (sframe(node.id, node.t, node.level, Some(1000.0)), None);
        }
        Reading::Service => ("Charging", Counter::Same, Gap::Normal),
        Reading::Car(state, counter, gap) => (state, counter, gap),
    };
    node.t += if gap == Gap::Long { 30 * MIN } else { MIN };
    let value = match counter {
        Counter::Same | Counter::Missing => node.session,
        Counter::Low02 => node.session - 0.02,
        Counter::Low07 => node.session - 0.07,
        Counter::Up => {
            node.session += 0.28;
            node.level += 1;
            node.session
        }
        Counter::Restart => {
            node.finished += node.session;
            node.session = 0.03;
            node.session
        }
    };
    let value = (counter != Counter::Missing).then(|| (value.max(0.0) * 100.0).round() / 100.0);
    let name = if state == "Charging0" { "Charging" } else { state };
    let mut built = cv(node.id, node.t, name, value, Some(node.level), Some(1000.0));
    let response = &mut built.payload["provider_raw_json"]["response"];
    response["charge_state"]["charger_power"] = json!(if state == "Charging" { 2 } else { 0 });
    if reading == Reading::Service {
        response["vehicle_state"]["service_mode"] = json!(true);
    }
    (built, value)
}

/// The counter the earlier rule would judge the next one against.
fn reference(state: &OpenSessionState) -> Option<f64> {
    match &state.open_charge {
        Some(open) => open.last_energy_added,
        None => state
            .charge_ledger
            .filter(|ledger| ledger.live)
            .and_then(|ledger| ledger.last_kwh.or(ledger.accounted_kwh)),
    }
}

/// Whether this reading is a paused fall that must wait, told from the reading
/// and from what the earlier rule holds before it.
fn paused_fall(node: &Node, reading: Reading, counter: Option<f64>) -> Option<Fall> {
    let Reading::Car("Stopped" | "NoPower" | "Starting" | "Complete", ..) = reading else {
        return None;
    };
    let state = &node.clean.as_ref().unwrap_or(&node.old).state;
    let now = counter?;
    let mut before = reference(state)?;
    let mut at = node.counter_at?;
    let mut last_sample_ms = state
        .open_charge
        .as_ref()
        .and_then(|open| open.last_sample_timestamp_ms);
    // A fall of an active charge that this reading confirms opens a new row
    // from that reading first.
    if counter_restarted(before, now)
        && let Some(active) = &state.pending_counter_reset
    {
        before = active.sample.charge_energy_added_kwh?;
        at = active.sample.timestamp_ms;
        last_sample_ms = Some(at);
    }
    if !counter_restarted(before, now) {
        return None;
    }
    if let Some(open) = &state.open_charge {
        // A silence breaks the row, and a higher level proves a charge of its own.
        let silent = last_sample_ms.is_some_and(|last| node.t - last > T_GAP);
        if silent || open.last_battery_level.is_some_and(|level| node.level > level) {
            return None;
        }
    }
    Some(Fall {
        before,
        at,
        in_row: state.open_charge.is_some(),
    })
}

/// A contradicting counter comes within `T_gap` of the one the fall was from,
/// is no fall from it, and no new session can have charged back to it.
fn contradicts(fall: Fall, now: f64, t: i64) -> bool {
    let elapsed = t - fall.at;
    let chargeable = 350.0 * elapsed as f64 / (60.0 * MIN as f64);
    elapsed <= T_GAP
        && !counter_restarted(fall.before, now)
        && counter_restarted(fall.before, chargeable)
}

fn advance(parent: &Node, reading: Reading) -> Node {
    let mut node = parent.clone();
    let (sample, counter) = sample(&mut node, reading);
    // A new session that only paused readings report gets no row (C1 R61),
    // under either rule: the truth counts its near-zero start.
    if matches!(reading, Reading::Car(state, Counter::Restart, _) if !state.starts_with("Charging"))
    {
        node.paused_only += 0.03;
    }
    if let Some(fall) = node.fall {
        // The next charge reading decides; in a row, lost evidence does too.
        let lost = fall.in_row && matches!(reading, Reading::Service | Reading::Handback);
        if lost || matches!(reading, Reading::Car(..) | Reading::Service) {
            node.fall = None;
            let side = node.if_contradicted.take();
            if !lost && counter.is_some_and(|now| contradicts(fall, now, node.t)) {
                node.clean = side;
            }
        }
    }
    if let Some(fall) = paused_fall(&node, reading, counter) {
        // The same reading with the counter it fell from.
        let mut cleaned = sample.clone();
        cleaned.payload["provider_raw_json"]["response"]["charge_state"]["charge_energy_added"] =
            json!(fall.before);
        let mut side = node.clean.as_ref().unwrap_or(&node.old).clone();
        apply(&mut side, &cleaned, true);
        if let Some(waiting) = node.if_contradicted.as_mut() {
            apply(waiting, &sample, true);
        }
        node.fall = Some(fall);
        apply_sides(&mut node, &sample);
        node.if_contradicted = Some(side);
    } else {
        if let Some(waiting) = node.if_contradicted.as_mut() {
            apply(waiting, &sample, true);
        }
        apply_sides(&mut node, &sample);
    }
    let read = &node.clean.as_ref().unwrap_or(&node.old).state;
    if counter.is_some() && counter == reference(read) {
        node.counter_at = Some(node.t);
    }
    node
}

fn apply_sides(node: &mut Node, sample: &LifecycleSample) {
    apply(&mut node.old, sample, true);
    apply(&mut node.new, sample, false);
    if let Some(clean) = node.clean.as_mut() {
        apply(clean, sample, true);
    }
}

/// The rows once a hand-back has closed whatever is open.
fn closed(node: &Node, side: &Side, at_once: bool) -> Vec<Row> {
    if side.state.open_charge.is_none() {
        return side.rows.clone();
    }
    let mut side = side.clone();
    apply(&mut side, &handback(node.id + 1, node.t + MIN), at_once);
    side.rows
}

fn total(rows: &[Row]) -> f64 {
    rows.iter().filter_map(|row| row.2).sum()
}

fn unknown(rows: &[Row]) -> usize {
    rows.iter().filter(|row| row.2.is_none()).count()
}

#[derive(Default)]
struct Report {
    sequences: u64,
    differing: u64,
    /// Class of difference to its count and first example.
    classes: BTreeMap<String, (u64, String)>,
    failures: Vec<String>,
}

impl Report {
    fn fail(&mut self, failure: impl FnOnce() -> String) {
        if self.failures.len() < 8 {
            self.failures.push(failure());
        }
    }

    fn merge(&mut self, branch: Report) {
        self.sequences += branch.sequences;
        self.differing += branch.differing;
        for (class, (count, example)) in branch.classes {
            self.classes.entry(class).or_insert_with(|| (0, example)).0 += count;
        }
        self.failures.extend(branch.failures);
        self.failures.truncate(8);
    }
}

fn judge(node: &Node, path: &[Reading], report: &mut Report) {
    report.sequences += 1;
    let old = closed(node, &node.old, true);
    let new = closed(node, &node.new, false);
    let clean = node.clean.as_ref().map(|side| closed(node, side, true));
    let expected = clean.as_ref().unwrap_or(&old);
    let truth = node.finished + node.session;
    let example = || {
        format!(
            "{path:?}\n  before {old:?}\n  after {new:?}\n  clean {expected:?}\n  truth {truth:.2}"
        )
    };
    if new != *expected {
        report.fail(|| format!("not the rows without the contradicted falls: {}", example()));
    }
    if old == new {
        return;
    }
    report.differing += 1;
    let (before, after) = (total(&old), total(&new));
    let against = |value: f64| {
        if (value - truth).abs() < 0.005 {
            "true"
        } else if value > truth {
            "above"
        } else {
            "below"
        }
    };
    let energy = if (before - after).abs() < 0.005 {
        "same energy"
    } else if after < before {
        "less energy"
    } else {
        "more energy"
    };
    let lost = if unknown(&new) > unknown(&old) {
        ", one more unknown total"
    } else {
        ""
    };
    let class = format!(
        "rows {}, {energy}, before {} truth, after {} truth{lost}",
        match new.len().cmp(&old.len()) {
            std::cmp::Ordering::Less => "fewer",
            std::cmp::Ordering::Equal => "as many",
            std::cmp::Ordering::Greater => "more",
        },
        against(before),
        against(after)
    );
    report
        .classes
        .entry(class)
        .or_insert_with(|| (0, example()))
        .0 += 1;
    let known = unknown(&old) + unknown(&new) == 0;
    if known && after > before.max(truth) + 0.005 {
        report.fail(|| format!("energy above both the earlier rule and the truth: {}", example()));
    } else if known && after < before.min(truth - node.paused_only) - 0.005 {
        report.fail(|| format!("energy below both the earlier rule and the truth: {}", example()));
    }
}

fn walk(node: &Node, alphabet: &[Reading], depth: usize, path: &mut Vec<Reading>, report: &mut Report) {
    for &reading in alphabet {
        visit(node, reading, alphabet, depth, path, report);
    }
}

fn visit(node: &Node, reading: Reading, alphabet: &[Reading], depth: usize, path: &mut Vec<Reading>, report: &mut Report) {
    let next = advance(node, reading);
    path.push(reading);
    judge(&next, path, report);
    if depth > 1 {
        walk(&next, alphabet, depth - 1, path, report);
    }
    path.pop();
}

/// Every sequence of up to `depth` readings after a first `Charging` one at
/// `first_kwh`. Each reading of the alphabet starts its own thread; the reports
/// are merged in the order of the alphabet, as one walk would fill them.
fn sweep(first_kwh: f64, alphabet: &[Reading], depth: usize) -> Report {
    let side = Side {
        state: OpenSessionState::new(),
        rows: Vec::new(),
    };
    let start = Node {
        old: side.clone(),
        new: side,
        clean: None,
        if_contradicted: None,
        fall: None,
        counter_at: None,
        id: 0,
        t: T0,
        session: first_kwh,
        finished: 0.0,
        level: 60,
        paused_only: 0.0,
    };
    let start = advance(&start, Reading::Car("Charging", Counter::Same, Gap::Normal));
    let mut report = Report::default();
    std::thread::scope(|scope| {
        let start = &start;
        let branches: Vec<_> = alphabet
            .iter()
            .map(|&reading| {
                scope.spawn(move || {
                    let mut branch = Report::default();
                    visit(start, reading, alphabet, depth, &mut Vec::new(), &mut branch);
                    branch
                })
            })
            .collect();
        for branch in branches {
            match branch.join() {
                Ok(branch) => report.merge(branch),
                Err(panic) => std::panic::resume_unwind(panic),
            }
        }
    });
    for (class, (count, example)) in &report.classes {
        println!("{count} x {class}\n  e.g. {example}");
    }
    println!("{} sequences, {} differ", report.sequences, report.differing);
    report
}

fn check(report: &Report) {
    assert!(report.failures.is_empty(), "{}", report.failures.join("\n"));
}

#[test]
fn every_three_readings_keep_energy_and_differ_only_after_a_contradicted_fall() {
    use Counter::{Low07, Missing, Same, Up};
    let mut alphabet = vec![Reading::Service, Reading::Handback, Reading::Stream];
    for state in ["Charging", "Stopped", "Starting", "Complete", "Disconnected"] {
        for counter in [Same, Counter::Low02, Low07, Up, Counter::Restart, Missing] {
            alphabet.push(Reading::Car(state, counter, Gap::Normal));
        }
        for counter in [Same, Low07, Up, Missing] {
            alphabet.push(Reading::Car(state, counter, Gap::Long));
        }
    }
    for (state, counter) in [("NoPower", Same), ("NoPower", Low07), ("Charging0", Same), ("Charging0", Up)] {
        alphabet.push(Reading::Car(state, counter, Gap::Normal));
    }
    let report = sweep(37.32, &alphabet, 3);
    assert_eq!(report.sequences, 57 + 57 * 57 + 57 * 57 * 57);
    assert!(report.differing > 0, "the comparison must reach the new rule");
    check(&report);
}

/// The readings that decide a fall, five deep, so that a fall, its answer and a
/// later charge all fit; then four deep from a first charge too small for any
/// fall to be withdrawn.
#[test]
fn deciding_readings_keep_energy_and_differ_only_after_a_contradicted_fall() {
    use Counter::{Low07, Missing, Restart, Same, Up};
    let car = |state, counter| Reading::Car(state, counter, Gap::Normal);
    let alphabet = [
        car("Charging", Same),
        car("Charging", Up),
        car("Stopped", Same),
        car("Stopped", Low07),
        car("Stopped", Missing),
        Reading::Car("Stopped", Missing, Gap::Long),
        car("Stopped", Restart),
        car("Complete", Same),
        Reading::Handback,
    ];
    let report = sweep(37.32, &alphabet, 5);
    assert_eq!(report.sequences, 66_429);
    assert!(report.differing > 0, "the comparison must reach the new rule");
    check(&report);
    let small = sweep(0.31, &alphabet, 4);
    assert_eq!(small.sequences, 7_380);
    assert_eq!(small.differing, 0, "no fall of a small counter is withdrawn");
    check(&small);
}
