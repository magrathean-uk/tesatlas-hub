// SPDX-License-Identifier: AGPL-3.0-only

use std::io::BufReader;

use super::*;

fn lines(recording: &[Vec<u8>]) -> Vec<u8> {
    recording.join(&b'\n')
}

fn summed(recording: &[Vec<u8>]) -> ReplaySummary {
    summarise_signal_lines(lines(recording).as_slice()).unwrap()
}

fn measure(value: &Value) -> SummaryMeasure {
    let sum = value.as_f64();
    SummaryMeasure { known: u64::from(sum.is_some()), sum }
}

/// The time the closed rows cover, or `None` if no row has ended.
fn fleet_summary_elapsed(rows: &[Value]) -> Option<u64> {
    rows.iter()
        .filter(|row| !row["end_date_ms"].is_null())
        .map(|row| {
            let start = row["start_date_ms"].as_i64().unwrap();
            u64::try_from(row["end_date_ms"].as_i64().unwrap() - start).unwrap()
        })
        .reduce(|total, elapsed| total + elapsed)
}

#[test]
fn fleet_summary_agrees_with_an_ordinary_replay() {
    let (_home, report, stored) = run(&recording());
    let summary = summed(&recording());
    assert_eq!(summary.supplied, recording().len() as u64);
    assert_eq!(summary.observations_inserted, report.observations_inserted as u64);
    assert_eq!((summary.drives_closed, summary.charges_closed), (1, 1));
    assert_eq!((summary.drive_open, summary.charge_open), (false, false));
    assert!(stored.drives[0]["distance_km"].as_f64().is_some_and(|km| km > 0.0));
    assert_eq!(summary.distance_km, measure(&stored.drives[0]["distance_km"]));
    assert_eq!(summary.energy_added_kwh, SummaryMeasure { known: 1, sum: Some(10.0) });
    let used = stored.charges[0].get("charge_energy_used_kwh").unwrap();
    assert_eq!(summary.energy_used_kwh, measure(used));
    assert!(summary.drive_elapsed_ms.is_some_and(|elapsed| elapsed > 0));
    assert!(summary.charge_elapsed_ms.is_some_and(|elapsed| elapsed > 0));
    assert_eq!(summary.drive_elapsed_ms, fleet_summary_elapsed(&stored.drives));
    assert_eq!(summary.charge_elapsed_ms, fleet_summary_elapsed(&stored.charges));
}

#[test]
fn fleet_summary_sums_elapsed_time_over_repeated_sessions() {
    // Envelope IDs follow their times, so no later session repeats a delivery.
    let mut given = recording();
    given.extend(drive(T0 + 120 * MINUTE));
    given.extend(charge(T0 + 180 * MINUTE));
    let (_home, _, stored) = run(&given);
    let summary = summed(&given);
    assert_eq!((summary.drives_closed, summary.charges_closed), (2, 2));
    assert_eq!([stored.drives.len(), stored.charges.len()], [2, 2]);
    assert_eq!(summary.drive_elapsed_ms, fleet_summary_elapsed(&stored.drives));
    assert_eq!(summary.charge_elapsed_ms, fleet_summary_elapsed(&stored.charges));
}

#[test]
fn fleet_summary_only_flags_an_unfinished_session() {
    let mut unfinished = drive(T0);
    unfinished.pop();
    let summary = summed(&unfinished);
    assert_eq!((summary.drive_open, summary.charge_open), (true, false));
    assert_eq!(summary.drives_closed, 0);
    assert_eq!(summary.distance_km, SummaryMeasure::default());
    assert_eq!((summary.drive_elapsed_ms, summary.charge_elapsed_ms), (None, None));

    let summary = summed(&charge(T0)[..10]);
    assert_eq!((summary.drive_open, summary.charge_open), (false, true));
    assert_eq!(summary.charges_closed, 0);
    assert_eq!(summary.energy_added_kwh, SummaryMeasure::default());
    assert_eq!(summary.energy_used_kwh, SummaryMeasure::default());
    assert_eq!((summary.drive_elapsed_ms, summary.charge_elapsed_ms), (None, None));

    // An open charge adds no time beside a closed drive.
    let mut mixed = drive(T0);
    mixed.extend_from_slice(&charge(T0 + 60 * MINUTE)[..10]);
    let (_home, _, stored) = run(&mixed);
    let summary = summed(&mixed);
    assert_eq!((summary.drives_closed, summary.charge_open), (1, true));
    assert_eq!(summary.drive_elapsed_ms, fleet_summary_elapsed(&stored.drives));
    assert_eq!(summary.charge_elapsed_ms, None);
}

#[test]
fn fleet_summary_keeps_zero_apart_from_unknown() {
    let empty = summed(&[]);
    assert_eq!(empty, ReplaySummary::default());
    assert_eq!((empty.drive_elapsed_ms, empty.charge_elapsed_ms), (None, None));
    assert_eq!(SummaryMeasure::default(), SummaryMeasure { known: 0, sum: None });

    let unknown = summed(&without("DCChargingEnergyIn"));
    assert_eq!(unknown.charges_closed, 1);
    assert_eq!(unknown.energy_added_kwh, SummaryMeasure::default());

    let flat: Vec<Vec<u8>> = charge(T0)
        .iter()
        .map(|bytes| {
            let mut envelope: Value = serde_json::from_slice(bytes).unwrap();
            if let Some(counter) = envelope["payload"]["data"].get_mut("DCChargingEnergyIn") {
                *counter = number(0.0);
            }
            serde_json::to_vec(&envelope).unwrap()
        })
        .collect();
    let (_home, _, stored) = run(&flat);
    assert_eq!(stored.charges[0]["charge_energy_added"], 0.0);
    let zero = summed(&flat);
    assert_eq!(zero.energy_added_kwh, SummaryMeasure { known: 1, sum: Some(0.0) });
}

#[test]
fn fleet_summary_validates_skipped_and_late_envelopes() {
    let mut given = drive(T0);
    given.push(envelope(T0 + 10 * MINUTE, "alerts", json!({})));
    assert_eq!(summed(&given).supplied, given.len() as u64);

    let alert = given.pop().unwrap();
    let other = String::from_utf8(alert).unwrap().replace(VIN, "5YJ3E1EA7KF000002");
    given.push(other.into_bytes());
    assert!(matches!(
        summarise_signal_lines(lines(&given).as_slice()),
        Err(SummaryError::Vehicle)
    ));

    let mut late = drive(T0);
    late.push(b"{".to_vec());
    assert!(matches!(
        summarise_signal_lines(lines(&late).as_slice()),
        Err(SummaryError::Envelope)
    ));
}

#[test]
fn fleet_summary_limits_count_line_endings_and_the_last_line() {
    let two = drive(T0)[..2].join(&b"\r\n"[..]);
    let limited = |input: &[u8], bytes: usize, count: usize| {
        summary::summarise_with_limits(BufReader::with_capacity(7, input), bytes, count)
    };
    assert_eq!(limited(&two, two.len(), 2).unwrap().supplied, 2);
    assert!(matches!(limited(&two, two.len() - 1, 2), Err(SummaryError::Limit)));
    assert!(matches!(limited(&two, two.len(), 1), Err(SummaryError::Limit)));

    let mut ended = two.clone();
    ended.extend_from_slice(b"\r\n");
    assert_eq!(limited(&ended, ended.len(), 2).unwrap().supplied, 2);
    assert!(matches!(limited(&ended, two.len(), 2), Err(SummaryError::Limit)));
}

#[test]
fn fleet_summary_store_is_bounded_and_in_memory() {
    let connection = HubStore::open_replay_in_memory().unwrap();
    let file: String = connection
        .query_row("SELECT file FROM pragma_database_list WHERE name = 'main'", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(file, "");
    let pragma = |name: &str| -> i64 {
        connection.query_row(&format!("PRAGMA {name}"), [], |row| row.get(0)).unwrap()
    };
    assert_eq!(pragma("foreign_keys"), 1);
    assert_eq!(pragma("temp_store"), 2);
    assert!(pragma("max_page_count") * pragma("page_size") <= 512 * 1024 * 1024);
}
