// SPDX-License-Identifier: AGPL-3.0-only

//! The `fleet-summary` command: its grammar, its one JSON object and its failures.

use super::*;
use serde_json::{Value, json};
use std::io::BufRead;
use tesatlas_hub::fleet_telemetry::replay::SummaryError;

const VIN: &str = "5YJ3E1EA7KF000001";
const OTHER_VIN: &str = "5YJ3E1EA7KF000002";
/// 2027-01-15T08:00:00Z.
const T0: i64 = 1_800_000_000_000;

/// A valid envelope that replay skips.
fn skipped(vin: &str) -> String {
    let line = json!({
        "version": 1,
        "vin": vin,
        "txid": "synthetic-transaction",
        "tx_type": "alerts",
        "received_at_ms": T0 + 100,
        "timestamp_ms": T0,
        "payload": {},
    });
    format!("{line}\n")
}

/// A valid envelope that replay keeps, `after` milliseconds past `T0`.
fn kept(tx_type: &str, after: i64, payload: Value) -> String {
    let line = json!({
        "version": 1,
        "vin": VIN,
        "txid": format!("synthetic-{after}"),
        "tx_type": tx_type,
        "received_at_ms": T0 + after + 100,
        "timestamp_ms": T0 + after,
        "payload": payload,
    });
    format!("{line}\n")
}

fn signal(after: i64) -> String {
    kept("V", after, json!({"data": {"VehicleSpeed": {"doubleValue": 0.0}}}))
}

fn connected(after: i64) -> String {
    kept("connectivity", after, json!({"status": "connected"}))
}

fn summarise(input: impl BufRead) -> (ExitCode, String, String) {
    summarise_as(false, input)
}

fn summarise_as(ordered: bool, input: impl BufRead) -> (ExitCode, String, String) {
    let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
    let code = super::fleet_summary::run(ordered, input, &mut stdout, &mut stderr);
    (code, String::from_utf8(stdout).unwrap(), String::from_utf8(stderr).unwrap())
}

fn assert_code(actual: ExitCode, expected: ExitCode) {
    // `ExitCode` has no equality.
    assert_eq!(format!("{actual:?}"), format!("{expected:?}"));
}

/// One fixed line on standard error and nothing on standard output.
fn assert_fails(input: impl BufRead, error: SummaryError) {
    let (code, stdout, stderr) = summarise(input);
    assert_code(code, ExitCode::FAILURE);
    assert_eq!(stdout, "");
    assert_eq!(stderr, format!("{}\n", super::fleet_summary::diagnostic(error)));
}

#[test]
fn fleet_summary_is_a_verb_with_only_the_ordered_switch() {
    let parse = |args: &[&str]| {
        Cli::try_parse_from([&["tesatlas-hub"][..], args].concat()).map(|cli| cli.command)
    };
    for args in [&["fleet-summary"][..], &["--config", "synthetic-file", "fleet-summary"]] {
        assert!(matches!(
            parse(args).expect("fleet-summary"),
            Command::FleetSummary { ordered: false }
        ));
    }
    assert!(matches!(
        parse(&["fleet-summary", "--ordered"]).expect("fleet-summary --ordered"),
        Command::FleetSummary { ordered: true }
    ));
    for args in [
        &["fleet-summary", "synthetic-file"][..],
        &["fleet-summary", "-"],
        &["fleet-summary", "--data-dir", "synthetic-directory"],
        &["fleet-summary", "--input=synthetic-file"],
        &["--config", "synthetic-file", "fleet-summary", "synthetic-other-file"],
        &["fleet-summary", "--ordered=true"],
        &["fleet-summary", "--ordered", "true"],
        &["--ordered", "fleet-summary"],
        &["fleet-count", "--ordered"],
    ] {
        assert!(parse(args).is_err(), "accepted {args:?}");
    }
}

#[test]
fn fleet_summary_prints_one_flat_object_on_one_line() {
    let none = json!({"known": 0, "sum": null});
    for (input, supplied) in [(String::new(), 0), (skipped(VIN), 1)] {
        let (code, stdout, stderr) = summarise(input.as_bytes());
        assert_code(code, ExitCode::SUCCESS);
        assert_eq!(stderr, "");
        assert!(stdout.ends_with('\n'), "{stdout:?}");
        assert_eq!(stdout.matches('\n').count(), 1, "{stdout:?}");
        assert_eq!(
            serde_json::from_str::<Value>(&stdout).unwrap(),
            json!({
                "format": "tesatlas-fleet-summary-v1", "supplied": supplied,
                "observations_inserted": 0, "drives_closed": 0, "charges_closed": 0,
                "drive_open": false, "charge_open": false, "distance_km": none.clone(),
                "energy_added_kwh": none.clone(), "energy_used_kwh": none.clone(),
                "drive_elapsed_ms": null, "charge_elapsed_ms": null,
            })
        );
    }
}

#[test]
fn fleet_summary_prints_nothing_of_an_export_that_fails_late() {
    for (last, error) in [
        ("synthetic-token\n".to_owned(), SummaryError::Envelope),
        ("{\"vin\":".to_owned(), SummaryError::Envelope),
        (skipped(OTHER_VIN), SummaryError::Vehicle),
    ] {
        assert_fails((skipped(VIN) + &last).as_bytes(), error);
    }
}

#[test]
fn fleet_summary_ordered_refuses_a_late_decrease_that_the_default_accepts() {
    for last in [signal(1_000), connected(1_000)] {
        let input = signal(0) + &signal(2_000) + &last;

        let (code, stdout, stderr) = summarise(input.as_bytes());
        assert_code(code, ExitCode::SUCCESS);
        assert_eq!(stderr, "");
        assert_eq!(serde_json::from_str::<Value>(&stdout).unwrap()["supplied"], 3);

        // The fixed line alone, so nothing of the export.
        let (code, stdout, stderr) = summarise_as(true, input.as_bytes());
        assert_code(code, ExitCode::FAILURE);
        assert_eq!(stdout, "");
        assert_eq!(
            stderr,
            "tesatlas-hub: fleet-summary --ordered needs signal and connection times that never decrease\n"
        );
    }
}

#[test]
fn fleet_summary_ordered_answers_as_the_default_does() {
    // Equal times pass, as does an earlier time on a message that is skipped.
    let input = connected(0) + &signal(1_000) + &signal(1_000) + &skipped(VIN) + &signal(2_000);
    let (code, stdout, stderr) = summarise_as(true, input.as_bytes());
    assert_code(code, ExitCode::SUCCESS);
    assert_eq!(stderr, "");
    assert_eq!(stdout, summarise(input.as_bytes()).1);
}

struct FailingReader;

impl Read for FailingReader {
    fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
        Err(std::io::Error::other("synthetic-read-failure"))
    }
}

#[test]
fn fleet_summary_reports_a_failed_read() {
    assert_fails(std::io::BufReader::new(FailingReader), SummaryError::Read);
}

#[test]
fn fleet_summary_has_a_distinct_diagnostic_for_each_error() {
    let lines = [
        SummaryError::Read,
        SummaryError::Envelope,
        SummaryError::Vehicle,
        SummaryError::Limit,
        SummaryError::Store,
        SummaryError::Order,
    ]
    .map(super::fleet_summary::diagnostic);
    for (index, line) in lines.iter().enumerate() {
        assert!(line.starts_with("tesatlas-hub: fleet-summary "), "{line}");
        assert!(!line.contains('\n') && line.len() <= 200, "{line}");
        assert!(!lines[..index].contains(line), "{line}");
    }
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
fn fleet_summary_fails_when_its_output_cannot_be_written() {
    for accepts_writes in [false, true] {
        let mut stderr = Vec::new();
        let code = super::fleet_summary::run(
            false,
            skipped(VIN).as_bytes(),
            &mut FailingWriter { accepts_writes },
            &mut stderr,
        );
        assert_code(code, ExitCode::FAILURE);
        assert_eq!(
            String::from_utf8(stderr).unwrap(),
            "tesatlas-hub: fleet-summary could not write its answer\n"
        );
    }
}
