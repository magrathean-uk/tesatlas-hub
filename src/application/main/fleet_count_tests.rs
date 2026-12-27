// SPDX-License-Identifier: AGPL-3.0-only

//! The `fleet-count` command: its grammar, its one JSON object and its failures.

use super::*;
use serde_json::{Value, json};

const VIN: &str = "5YJ3E1EA7KF000001";
const OTHER_VIN: &str = "5YJ3E1EA7KF000002";
const DAY: i64 = 24 * 60 * 60 * 1000;
/// 2027-01-15T08:00:00Z, so day 20833.
const T0: i64 = 1_800_000_000_000;
const MIDNIGHT: i64 = 20_834 * DAY;

fn envelope(at: i64, tx_type: &str, payload: Value) -> String {
    json!({
        "version": 1,
        "vin": VIN,
        "txid": format!("synthetic-{at}"),
        "tx_type": tx_type,
        "received_at_ms": at + 100,
        "timestamp_ms": at,
        "payload": payload,
    })
    .to_string()
}

fn signals(at: i64, data: Value) -> String {
    envelope(at, "V", json!({"vin": VIN, "data": data}))
}

/// Two days of data records and a third with a skipped record only, out of
/// time order and with one delivery twice.
fn recording() -> Vec<String> {
    let number = |value: f64| json!({"doubleValue": value});
    let gear = json!({"shiftStateValue": "ShiftStateD"});
    let place = json!({"locationValue": {"latitude": 10.01, "longitude": 20.02}});
    let mapped = signals(
        MIDNIGHT - 1,
        json!({
            "Soc": number(50.125), "Gear": null, "VehicleSpeed": number(-1.0),
            "Location": {"invalid": true}, "SyntheticUnused": "synthetic-token",
            "soc": number(1.0),
        }),
    );
    let listed = signals(
        MIDNIGHT,
        json!([
            {"key": "Soc", "value": number(51.375)},
            {"key": "Gear", "value": gear},
            {"key": "Location", "value": place},
            {"key": "PackVoltage", "value": {"invalid": true}},
            {"key": "SyntheticUnused", "value": null},
            {"key": "SyntheticOther", "value": number(1.0)},
        ]),
    );
    vec![
        listed.clone(),
        mapped,
        listed,
        envelope(MIDNIGHT, "connectivity", json!({"status": "CONNECTED"})),
        envelope(MIDNIGHT, "alerts", json!({})),
        envelope(MIDNIGHT, "errors", json!({})),
        envelope(MIDNIGHT, "V", json!({})),
        envelope(MIDNIGHT, "V", json!({"data": null})),
        envelope(MIDNIGHT + DAY, "alerts", json!({})),
    ]
}

fn lines(envelopes: &[String]) -> Vec<u8> {
    envelopes.iter().flat_map(|line| [line.as_str(), "\n"]).collect::<String>().into_bytes()
}

fn count(input: &[u8]) -> (ExitCode, String, String) {
    let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
    let code = super::fleet_count::run(input, &mut stdout, &mut stderr);
    (code, String::from_utf8(stdout).unwrap(), String::from_utf8(stderr).unwrap())
}

fn assert_code(actual: ExitCode, expected: ExitCode) {
    // `ExitCode` has no equality.
    assert_eq!(format!("{actual:?}"), format!("{expected:?}"));
}

/// The one object of a successful count, on one line of its own.
fn counted(input: &[u8]) -> (String, Value) {
    let (code, stdout, stderr) = count(input);
    assert_code(code, ExitCode::SUCCESS);
    assert_eq!(stderr, "");
    assert!(stdout.ends_with('\n'), "{stdout:?}");
    assert_eq!(stdout.matches('\n').count(), 1, "{stdout:?}");
    let value = serde_json::from_str(&stdout).unwrap();
    (stdout, value)
}

fn assert_hides_input(output: &str) {
    let times = [T0, MIDNIGHT - 1, MIDNIGHT, MIDNIGHT + DAY].map(|at| at.to_string());
    let hidden = [VIN, OTHER_VIN, "synthetic-", "SyntheticUnused", "SyntheticOther", "\"soc\"",
        "ShiftState", "CONNECTED", "10.01", "20.02", "50.125", "51.375"];
    for text in hidden.into_iter().chain(times.iter().map(String::as_str)) {
        assert!(!output.contains(text), "{text}: {output}");
    }
}

#[test]
fn fleet_count_is_a_verb_without_parameters() {
    let parse = |args: &[&str]| {
        Cli::try_parse_from([&["tesatlas-hub"][..], args].concat()).map(|cli| cli.command)
    };
    assert!(matches!(parse(&["fleet-count"]).expect("fleet-count"), Command::FleetCount));
    for args in [
        &["fleet-count", "synthetic-file"][..],
        &["fleet-count", "-"],
        &["fleet-count", "--data-dir", "synthetic-directory"],
        &["fleet-count", "--input", "synthetic-file"],
    ] {
        assert!(parse(args).is_err(), "{args:?}");
    }
}

#[test]
fn fleet_count_prints_the_exact_totals_of_each_utc_day() {
    let field = |entries: u64, usable: u64| json!({"entries": entries, "usable": usable});
    let expected = json!({
        "format": "tesatlas-fleet-count-v1",
        "supplied": 9,
        "skipped": 5,
        "connectivity": 1,
        "data": 3,
        "entries": 18,
        "unknown_entries": 6,
        "days": [
            {
                "utc_day": 20_833, "date_utc": "2027-01-15", "entries": 6, "unknown_entries": 2,
                "fields": {
                    "Gear": field(1, 0), "Location": field(1, 0), "Soc": field(1, 1),
                    "VehicleSpeed": field(1, 0),
                },
            },
            {
                "utc_day": 20_834, "date_utc": "2027-01-16", "entries": 12, "unknown_entries": 4,
                "fields": {
                    "Gear": field(2, 2), "Location": field(2, 2), "PackVoltage": field(2, 0),
                    "Soc": field(2, 2),
                },
            },
            {
                "utc_day": 20_835, "date_utc": "2027-01-17", "entries": 0, "unknown_entries": 0,
                "fields": {},
            },
        ],
    });
    let mut recording = recording();
    let (stdout, value) = counted(&lines(&recording));
    assert_eq!(value, expected);
    assert_hides_input(&stdout);

    // The bytes depend on neither the run nor the order of arrival.
    assert_eq!(counted(&lines(&recording)).0, stdout);
    recording.reverse();
    assert_eq!(counted(&lines(&recording)).0, stdout);
}

#[test]
fn fleet_count_gives_no_date_to_a_day_beyond_the_calendar() {
    let at = i64::MAX - 100;
    let (_, value) = counted(&lines(&[envelope(at, "alerts", json!({}))]));
    assert_eq!(
        value["days"],
        json!([{
            "utc_day": at / DAY, "date_utc": null, "entries": 0, "unknown_entries": 0,
            "fields": {},
        }])
    );
}

#[test]
fn fleet_count_of_empty_input_is_all_zeros() {
    let (_, value) = counted(b"");
    assert_eq!(
        value,
        json!({
            "format": "tesatlas-fleet-count-v1", "supplied": 0, "skipped": 0, "connectivity": 0,
            "data": 0, "entries": 0, "unknown_entries": 0, "days": [],
        })
    );
}

#[test]
fn fleet_count_prints_nothing_of_a_count_that_fails_late() {
    let failure = |last: String| {
        let mut recording = recording();
        recording.push(last);
        let (code, stdout, stderr) = count(&lines(&recording));
        assert_code(code, ExitCode::FAILURE);
        assert_eq!(stdout, "");
        assert!(stderr.ends_with('\n') && stderr.len() <= 200, "{stderr:?}");
        assert_eq!(stderr.matches('\n').count(), 1, "{stderr:?}");
        assert_hides_input(&stderr);
        stderr
    };
    // The diagnostic for a malformed envelope never quotes the input.
    assert_eq!(
        failure("synthetic-token".to_owned()),
        failure(envelope(MIDNIGHT, "V", json!({"data": "synthetic-other-token"}))),
    );
    failure("{\"vin\":".to_owned());
    failure(envelope(MIDNIGHT, "synthetic-type", json!({})));
    failure(signals(MIDNIGHT, json!({})).replace(VIN, OTHER_VIN));
}

/// A writer that refuses either every write or only the flush.
struct FailingWriter {
    accepts_writes: bool,
}

impl Write for FailingWriter {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        if self.accepts_writes {
            Ok(bytes.len())
        } else {
            Err(std::io::Error::other("synthetic-write-failure"))
        }
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Err(std::io::Error::other("synthetic-flush-failure"))
    }
}

#[test]
fn fleet_count_fails_when_its_output_cannot_be_written() {
    for accepts_writes in [false, true] {
        let mut stderr = Vec::new();
        let code = super::fleet_count::run(
            lines(&recording()).as_slice(),
            &mut FailingWriter { accepts_writes },
            &mut stderr,
        );
        assert_code(code, ExitCode::FAILURE);
        let stderr = String::from_utf8(stderr).unwrap();
        assert!(!stderr.is_empty() && stderr.len() <= 200, "{stderr:?}");
        assert_hides_input(&stderr);
    }
}
