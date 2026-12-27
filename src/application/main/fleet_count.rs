// SPDX-License-Identifier: AGPL-3.0-only

//! `fleet-count`: counts the receiver-v1 envelopes on standard input, one per
//! line, and answers with one JSON object. It opens nothing else. The answer
//! and the diagnostics carry no value, identifier or text from the input.

use std::{
    collections::BTreeMap,
    io::{BufRead, Write},
    process::ExitCode,
};

use serde::Serialize;
use tesatlas_hub::fleet_telemetry::replay::{
    ReplayError, SignalCountError, SignalCounts, SignalInputError, count_signal_lines,
};

const FORMAT: &str = "tesatlas-fleet-count-v1";

const INPUT_FAILED: &str = "tesatlas-hub: fleet-count needs one valid receiver-v1 envelope per line";
const TOTAL_FAILED: &str = "tesatlas-hub: fleet-count total is too large";
const OUTPUT_FAILED: &str = "tesatlas-hub: fleet-count could not write its answer";

#[derive(Serialize)]
struct Answer {
    format: &'static str,
    supplied: u64,
    skipped: u64,
    connectivity: u64,
    data: u64,
    entries: u64,
    unknown_entries: u64,
    days: Vec<Day>,
}

#[derive(Serialize)]
struct Day {
    utc_day: i64,
    date_utc: Option<String>,
    entries: u64,
    unknown_entries: u64,
    fields: BTreeMap<&'static str, Field>,
}

#[derive(Serialize)]
struct Field {
    entries: u64,
    usable: u64,
}

pub(super) fn run(
    input: impl BufRead,
    stdout: &mut impl Write,
    stderr: &mut impl Write,
) -> ExitCode {
    match answer(input).and_then(|line| {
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
fn answer(input: impl BufRead) -> Result<Vec<u8>, &'static str> {
    let counts = count_signal_lines(input).map_err(|error| match error {
        SignalInputError::Read => "tesatlas-hub: fleet-count could not read standard input",
        SignalInputError::Count(SignalCountError::Days) => {
            "tesatlas-hub: fleet-count accepts up to 62 distinct UTC days"
        }
        SignalInputError::Count(SignalCountError::Overflow) => TOTAL_FAILED,
        SignalInputError::Count(SignalCountError::Replay(ReplayError::Vehicle)) => {
            "tesatlas-hub: fleet-count needs an export for a single vehicle"
        }
        SignalInputError::Count(SignalCountError::Replay(_)) => INPUT_FAILED,
    })?;
    let mut line = serde_json::to_vec(&totalled(counts)?).map_err(|_| OUTPUT_FAILED)?;
    line.push(b'\n');
    Ok(line)
}

fn totalled(counts: SignalCounts) -> Result<Answer, &'static str> {
    let mut entries = 0_u64;
    let mut unknown_entries = 0_u64;
    let mut days = Vec::with_capacity(counts.days.len());
    for (utc_day, day) in counts.days {
        entries = entries.checked_add(day.entries).ok_or(TOTAL_FAILED)?;
        unknown_entries = unknown_entries
            .checked_add(day.unknown_entries)
            .ok_or(TOTAL_FAILED)?;
        days.push(Day {
            utc_day,
            date_utc: date_utc(utc_day),
            entries: day.entries,
            unknown_entries: day.unknown_entries,
            fields: day
                .fields
                .into_iter()
                .map(|(name, field)| {
                    (name, Field { entries: field.entries, usable: field.usable })
                })
                .collect(),
        });
    }
    Ok(Answer {
        format: FORMAT,
        supplied: counts.supplied,
        skipped: counts.skipped,
        connectivity: counts.connectivity,
        data: counts.data,
        entries,
        unknown_entries,
        days,
    })
}

/// `YYYY-MM-DD`, or nothing for a day that form or the calendar cannot hold.
fn date_utc(utc_day: i64) -> Option<String> {
    let date = time::OffsetDateTime::from_unix_timestamp(utc_day.checked_mul(86_400)?).ok()?;
    (0..=9999).contains(&date.year()).then(|| {
        format!("{:04}-{:02}-{:02}", date.year(), u8::from(date.month()), date.day())
    })
}
