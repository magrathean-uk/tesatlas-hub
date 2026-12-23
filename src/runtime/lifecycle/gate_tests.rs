// SPDX-License-Identifier: AGPL-3.0-only

//! The historical charge-gate measurement (C2 section 11, C2 R74 and C2 R75): a
//! test-only fold of one charging session's gate facts, a pure report over one
//! car's sessions, a strict reader of the three export files, and the manual
//! runner that applies them to an export directory. Test builds only: the
//! measurement is not a product feature.
//!
//! The children are `fold` (C2 R74 (b)), `report` (C2 R75 (c)) and `reader` (C2 R75 (a)
//! and (b)); `support` holds the sample builders the tests share; `fold_tests`,
//! `report_tests` and `reader_tests` are the spec tests of the three parts, and `counter_restart`
//! the gate-level tests of C2 R76 (C2 T79, C2 T83 (d), C2 T84); `brand_rule` the
//! gate-level test of C2 R78 (C2 T82). The ignored
//! runner `g2_10_historical_charge_gates` is registered here, apart from the
//! ordinary tests.

use std::collections::BTreeSet;
use std::fs;
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};

use super::*;

#[path = "gate_tests/fold.rs"]
mod fold;
#[path = "gate_tests/reader.rs"]
mod reader;
#[path = "gate_tests/report.rs"]
mod report;
#[path = "gate_tests/support.rs"]
mod support;

#[path = "gate_tests/counter_restart_tests.rs"]
mod counter_restart;
#[path = "gate_tests/brand_rule_tests.rs"]
mod brand_rule;
#[path = "gate_tests/fold_tests.rs"]
mod fold_tests;
#[path = "gate_tests/report_tests.rs"]
mod report_tests;
#[path = "gate_tests/reader_tests.rs"]
mod reader_tests;

use reader::{
    CARS_FILE, GateReadError, OPERATORS_FILE, SESSIONS_FILE, read_cars, read_operators,
    read_sessions,
};
use report::charge_gate_report;

/// The directory the runner reads (C2 R75 (b)).
const HISTORICAL_DIR_VAR: &str = "TESATLAS_G2_10_HISTORICAL_DIR";

/// Hash the same stream the bounded CSV reader consumes. Reopening
/// the export path can instead hash the next export generation.
struct ExportReader {
    input: fs::File,
    digest: Sha256,
}

impl Read for ExportReader {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        let n = self.input.read(out)?;
        self.digest.update(&out[..n]);
        Ok(n)
    }
}

fn read_export<T>(
    dir: &Path,
    file: &str,
    parse: impl FnOnce(&mut BufReader<ExportReader>) -> Result<T, GateReadError>,
    count: impl FnOnce(&T) -> u64,
) -> Result<Option<(T, Value)>, GateReadError> {
    let input = match fs::File::open(dir.join(file)) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(GateReadError::Io(format!("{file}: {error}"))),
    };
    let mut reader = BufReader::new(ExportReader {
        input,
        digest: Sha256::new(),
    });
    let data = parse(&mut reader)?;
    let digest = hex::encode(reader.into_inner().digest.finalize());
    let receipt = json!({"sha256": digest, "rows": count(&data)});
    Ok(Some((data, receipt)))
}

/// Read the export in `dir`, report each car and write `report-<car_id>.json`
/// beside it with the files' SHA-256 digests and row counts (C2 R75 (b), (c)).
/// Nothing is written to a Hub store and no network connection is opened (C2 R75
/// (d)). `cars.csv` and `operators.csv` are optional. Returns the paths written.
fn run_historical_gates(dir: &Path) -> Result<Vec<PathBuf>, GateReadError> {
    let (sessions, session_receipt) =
        read_export(dir, SESSIONS_FILE, |r| read_sessions(r), |s| s.rows)?.ok_or_else(|| {
            GateReadError::Io(format!(
                "{SESSIONS_FILE}: not found in the export directory"
            ))
        })?;
    let (cars, car_receipt) = read_export(dir, CARS_FILE, |r| read_cars(r), |c| c.len() as u64)?
        .map_or((None, Value::Null), |(rows, value)| (Some(rows), value));
    let (answers, operator_receipt) = read_export(
        dir,
        OPERATORS_FILE,
        |r| read_operators(r),
        |a| a.len() as u64,
    )?
    .map_or((None, Value::Null), |(rows, value)| (Some(rows), value));
    let export = json!({
        SESSIONS_FILE: session_receipt,
        CARS_FILE: car_receipt,
        OPERATORS_FILE: operator_receipt,
    });
    let car_ids = sessions
        .processes
        .iter()
        .map(|process| process.car_id)
        .collect::<BTreeSet<_>>();
    let mut written = Vec::new();
    for car_id in car_ids {
        let lfp_battery = cars
            .iter()
            .flatten()
            .find(|(id, _)| *id == car_id)
            .and_then(|(_, lfp)| *lfp);
        let report = charge_gate_report(
            &sessions.processes,
            car_id,
            lfp_battery,
            answers.as_deref().unwrap_or(&[]),
        );
        let document = json!({
            "measurement": "g2_10_historical_charge_gates",
            "fold": "C2-A fold applies R76 to counter tolerance, signed intervals and final declines. G6 applies C2-B R78 to brand evidence and operator checks. C2-C and C1 ST-G4 are not claimed.",
            "export": export,
            "report": report.to_json(),
        });
        let path = dir.join(format!("report-{car_id}.json"));
        let text = serde_json::to_string_pretty(&document)
            .map_err(|error| GateReadError::Io(error.to_string()))?;
        fs::write(&path, text + "\n")
            .map_err(|error| GateReadError::Io(format!("{}: {error}", path.display())))?;
        written.push(path);
    }
    Ok(written)
}

/// Manual run of the historical gates (C2 R75 (b)): reads the export directory
/// named by `TESATLAS_G2_10_HISTORICAL_DIR` and writes one report per car
/// beside it. Ignored: run by hand, under the heavy-build lock and the memory
/// guard, never in a mutation run (resource decision 2026-10-11).
#[test]
#[ignore = "manual: reads the export in TESATLAS_G2_10_HISTORICAL_DIR; run by hand under the heavy-build lock and the memory guard, never in a mutation run"]
fn g2_10_historical_charge_gates() {
    let dir = std::env::var_os(HISTORICAL_DIR_VAR)
        .map(PathBuf::from)
        .unwrap_or_else(|| panic!("set {HISTORICAL_DIR_VAR} to the export directory"));
    let written = run_historical_gates(&dir).unwrap_or_else(|error| panic!("{error}"));
    assert!(!written.is_empty(), "the export held no session");
    for path in written {
        println!("wrote {}", path.display());
    }
}

#[test]
fn historical_receipts_follow_the_bytes_measured_across_replacement() {
    let dir = crate::private_tempdir().unwrap();
    let path = dir.path().join(CARS_FILE);
    let measured = "car_id,lfp_battery\r\n1,t\r\n".to_owned() + &"2,f\r\n".repeat(6000);
    fs::write(&path, &measured).unwrap();
    let (cars, receipt) = read_export(
        dir.path(),
        CARS_FILE,
        |input| {
            let rows = read_cars(input)?;
            // A new export replaced this path before report assembly.
            fs::rename(&path, dir.path().join("previous.csv")).unwrap();
            fs::write(&path, b"car_id,lfp_battery\n9,t\n").unwrap();
            Ok(rows)
        },
        |cars| cars.len() as u64,
    )
    .unwrap()
    .unwrap();
    assert_eq!(cars.len(), 6001);
    assert_eq!(
        receipt,
        json!({"sha256":hex::encode(Sha256::digest(measured.as_bytes())),"rows":6001})
    );
}

#[test]
fn historical_receipts_preserve_optional_inputs_and_exact_file_hashes() {
    let dir = crate::private_tempdir().unwrap();
    let d = dir.path();
    let sessions = format!(
        "{}\n1,7,100000,3700000,1,100000,50,0.2,20,2,0,,200.00,12.5,f,,t,Supercharger,Tesla\n",
        reader::SESSIONS_HEADER.join(",")
    );
    let cars = "car_id,lfp_battery\n1,t";
    let operators = "charging_process_id,operator\r\n7,tesla\r\n";
    let report = || {
        let paths = run_historical_gates(d).unwrap();
        assert_eq!(paths.len(), 1);
        let doc: Value = serde_json::from_slice(&fs::read(&paths[0]).unwrap()).unwrap();
        let scope = doc["fold"].as_str().unwrap();
        assert!(scope.contains("C2-A"));
        assert!(scope.contains("G6 applies C2-B R78"));
        assert!(scope.contains("C2-C and C1 ST-G4 are not claimed"));
        doc["export"].clone()
    };
    let receipt =
        |text: &str| json!({"rows":1,"sha256":hex::encode(Sha256::digest(text.as_bytes()))});
    fs::write(d.join(SESSIONS_FILE), &sessions).unwrap();
    assert_eq!(
        report(),
        json!({SESSIONS_FILE:receipt(&sessions),CARS_FILE:null,OPERATORS_FILE:null})
    );
    fs::write(d.join(CARS_FILE), cars).unwrap();
    fs::write(d.join(OPERATORS_FILE), operators).unwrap();
    assert_eq!(
        report(),
        json!({SESSIONS_FILE:receipt(&sessions),CARS_FILE:receipt(cars),OPERATORS_FILE:receipt(operators)})
    );
}
