// SPDX-License-Identifier: AGPL-3.0-only

//! `fleet-summary`: summarises one final receiver-v1 export from standard
//! input in memory and answers with one JSON object. It opens no file. The
//! diagnostics carry no value, identifier or text from the input.

use std::{
    io::{BufRead, Write},
    process::ExitCode,
};

use serde::Serialize;
use tesatlas_hub::fleet_telemetry::replay::{
    ReplaySummary, SummaryError, summarise_ordered_signal_lines, summarise_signal_lines,
};

const FORMAT: &str = "tesatlas-fleet-summary-v1";

const OUTPUT_FAILED: &str = "tesatlas-hub: fleet-summary could not write its answer";

#[derive(Serialize)]
struct Answer {
    format: &'static str,
    #[serde(flatten)]
    summary: ReplaySummary,
}

pub(super) fn run(
    ordered: bool,
    input: impl BufRead,
    stdout: &mut impl Write,
    stderr: &mut impl Write,
) -> ExitCode {
    match answer(ordered, input).and_then(|line| {
        stdout
            .write_all(&line)
            .and_then(|()| stdout.flush())
            .map_err(|_| OUTPUT_FAILED)
    }) {
        Ok(()) => ExitCode::SUCCESS,
        Err(diagnostic) => {
            let _ = writeln!(stderr, "{diagnostic}");
            ExitCode::FAILURE
        }
    }
}

/// The whole answer line, made only after all of the input has been accepted.
fn answer(ordered: bool, input: impl BufRead) -> Result<Vec<u8>, &'static str> {
    let summary = if ordered {
        summarise_ordered_signal_lines(input)
    } else {
        summarise_signal_lines(input)
    }
    .map_err(diagnostic)?;
    let mut line = serde_json::to_vec(&Answer { format: FORMAT, summary })
        .map_err(|_| OUTPUT_FAILED)?;
    line.push(b'\n');
    Ok(line)
}

pub(super) fn diagnostic(error: SummaryError) -> &'static str {
    match error {
        SummaryError::Read => "tesatlas-hub: fleet-summary could not read standard input",
        SummaryError::Envelope => {
            "tesatlas-hub: fleet-summary needs one valid receiver-v1 envelope per line"
        }
        SummaryError::Vehicle => "tesatlas-hub: fleet-summary needs an export for a single vehicle",
        SummaryError::Limit => {
            "tesatlas-hub: fleet-summary export or its totals exceed the supported limits"
        }
        SummaryError::Store => "tesatlas-hub: fleet-summary could not summarise the export in memory",
        SummaryError::Order => {
            "tesatlas-hub: fleet-summary --ordered needs signal and connection times that never decrease"
        }
    }
}
