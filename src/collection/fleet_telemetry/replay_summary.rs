// SPDX-License-Identifier: AGPL-3.0-only

//! Totals of one final export, replayed into a store that lives only in memory.
//! It opens no file, and the answer and its errors carry no value, identifier or
//! time from the input.

use std::io::BufRead;

use rusqlite::{Connection, TransactionBehavior};
use serde::Serialize;
use serde::de::DeserializeOwned;
use thiserror::Error;

use super::decoder::{self, Envelope, Seen};
use super::{
    HubStore, ReplayError, ReplayReport, SettledReplayError, SignalCountError, SignalInputError,
};
use crate::hub_pack::{ProjectionCharge, ProjectionDrive};
use crate::lifecycle::OpenSessionState;

/// All of the input, line endings included.
const MAX_BYTES: usize = 32 * 1024 * 1024;
/// All envelopes, skipped ones included.
const MAX_LINES: usize = 120_000;

/// Why [`summarise_signal_lines`] or [`summarise_ordered_signal_lines`] failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum SummaryError {
    #[error("the summary input could not be read")]
    Read,
    #[error("the summary input holds an invalid envelope")]
    Envelope,
    #[error("the summary input is for more than one vehicle")]
    Vehicle,
    #[error("the summary input or a total is too large")]
    Limit,
    #[error("the summary could not be calculated")]
    Store,
    #[error("the summary input is not in time order")]
    Order,
}

impl From<SignalInputError> for SummaryError {
    fn from(error: SignalInputError) -> Self {
        match error {
            SignalInputError::Read => Self::Read,
            SignalInputError::Count(SignalCountError::Replay(error)) => replay_failure(error),
            SignalInputError::Count(SignalCountError::Days | SignalCountError::Overflow) => {
                Self::Limit
            }
        }
    }
}

/// The sum of one value over the closed sessions that state it.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct SummaryMeasure {
    /// Closed sessions with a value.
    pub known: u64,
    /// `None` if there are none, which is not the same as a sum of zero.
    pub sum: Option<f64>,
}

impl SummaryMeasure {
    fn add(&mut self, value: Option<f64>) -> Result<(), SummaryError> {
        let Some(value) = value else {
            return Ok(());
        };
        if !value.is_finite() || value < 0.0 {
            return Err(SummaryError::Store);
        }
        let sum = self.sum.unwrap_or(0.0) + value;
        if !sum.is_finite() {
            return Err(SummaryError::Limit);
        }
        self.known += 1;
        self.sum = Some(sum);
        Ok(())
    }
}

/// What one export adds up to.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct ReplaySummary {
    /// All valid envelopes, skipped ones included.
    pub supplied: u64,
    pub observations_inserted: u64,
    pub drives_closed: u64,
    pub charges_closed: u64,
    pub drive_open: bool,
    pub charge_open: bool,
    pub distance_km: SummaryMeasure,
    pub energy_added_kwh: SummaryMeasure,
    pub energy_used_kwh: SummaryMeasure,
    /// The elapsed milliseconds of all closed drives, or `None` if none closed.
    pub drive_elapsed_ms: Option<u64>,
    /// The same for closed charges.
    pub charge_elapsed_ms: Option<u64>,
}

/// Add the time from `start` to `end`, both in milliseconds, to `total`. A
/// failure leaves `total` as it was.
fn add_elapsed(total: &mut Option<u64>, start: i64, end: i64) -> Result<(), SummaryError> {
    if end < start {
        return Err(SummaryError::Store);
    }
    let sum = total.unwrap_or(0).checked_add(end.abs_diff(start));
    *total = Some(sum.ok_or(SummaryError::Limit)?);
    Ok(())
}

/// Replay newline-delimited receiver-v1 envelopes, framed as for
/// [`super::count_signal_lines`], as one final recording and total its closed
/// drives and charges. Every envelope, skipped ones included, must name the same
/// car. Input of up to 32 MiB and 120,000 envelopes is held in memory. Any
/// failure returns no summary.
pub fn summarise_signal_lines(input: impl BufRead) -> Result<ReplaySummary, SummaryError> {
    summarise_with_limits(input, MAX_BYTES, MAX_LINES)
}

/// [`summarise_signal_lines`] with limits a test can reach.
pub(super) fn summarise_with_limits(
    input: impl BufRead,
    max_bytes: usize,
    max_lines: usize,
) -> Result<ReplaySummary, SummaryError> {
    let mut parsed = Vec::new();
    let supplied = visit_envelopes(input, max_bytes, max_lines, |envelope| {
        parsed.push(envelope);
        Ok(())
    })?;
    let summary = ReplaySummary { supplied, ..ReplaySummary::default() };
    if parsed.is_empty() {
        return Ok(summary);
    }
    let mut connection = HubStore::open_replay_in_memory().map_err(|_| SummaryError::Store)?;
    let report = super::replay_in_memory(parsed, &mut connection).map_err(replay_failure)?;
    total(&connection, &report, summary)
}

/// [`summarise_signal_lines`] for input whose kept envelopes are in time order,
/// stored as they are read and not gathered first. The limits are the same. A
/// kept envelope that is out of order is [`SummaryError::Order`]. Any failure
/// returns no summary.
pub fn summarise_ordered_signal_lines(
    input: impl BufRead,
) -> Result<ReplaySummary, SummaryError> {
    let mut connection = HubStore::open_replay_in_memory().map_err(|_| SummaryError::Store)?;
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|_| SummaryError::Store)?;
    let mut ordered = super::ordered::Ordered::new(&transaction, None);
    let mut kept = false;
    let supplied = visit_envelopes(input, MAX_BYTES, MAX_LINES, |envelope| {
        kept = true;
        ordered.push(envelope).map_err(|error| match error {
            SettledReplayError::Order => SummaryError::Order,
            SettledReplayError::Replay(error) => replay_failure(error),
        })
    })?;
    let summary = ReplaySummary { supplied, ..ReplaySummary::default() };
    if !kept {
        return Ok(summary);
    }
    let report = ordered.finish().map_err(replay_failure)?;
    transaction.commit().map_err(|_| SummaryError::Store)?;
    total(&connection, &report, summary)
}

/// Validate every line of `input` within the limits, check that all of them name
/// one car, and give `keep` each envelope the parser keeps, in the order given.
/// Returns the number of envelopes, skipped ones included.
fn visit_envelopes(
    input: impl BufRead,
    max_bytes: usize,
    max_lines: usize,
    mut keep: impl FnMut(Envelope) -> Result<(), SummaryError>,
) -> Result<u64, SummaryError> {
    let mut supplied = 0_usize;
    let mut car: Option<String> = None;
    super::visit_signal_lines(
        input,
        Some((max_bytes, SummaryError::Limit)),
        |bytes| -> Result<(), SummaryError> {
            if supplied >= max_lines {
                return Err(SummaryError::Limit);
            }
            let mut another_car = false;
            let envelope = decoder::parse_seen(bytes, &mut |seen| {
                if let Seen::Header { vin, .. } = seen {
                    another_car |= car.get_or_insert_with(|| vin.to_owned()) != vin;
                }
            })
            .map_err(replay_failure)?;
            if another_car {
                return Err(SummaryError::Vehicle);
            }
            supplied += 1;
            envelope.map_or(Ok(()), &mut keep)
        },
    )?;
    Ok(supplied as u64)
}

fn replay_failure(error: ReplayError) -> SummaryError {
    match error {
        ReplayError::Envelope => SummaryError::Envelope,
        ReplayError::Vehicle => SummaryError::Vehicle,
        _ => SummaryError::Store,
    }
}

/// Add to `summary` what the replay stored, if it agrees with `report`.
fn total(
    connection: &Connection,
    report: &ReplayReport,
    mut summary: ReplaySummary,
) -> Result<ReplaySummary, SummaryError> {
    let drives = closed_rows(
        connection,
        "SELECT drive_json FROM materialised_drives ORDER BY drive_id",
        |drive: ProjectionDrive| {
            summary.distance_km.add(drive.distance_km)?;
            add_elapsed(&mut summary.drive_elapsed_ms, drive.start_date_ms, drive.end_date_ms)
        },
    )?;
    let charges = closed_rows(
        connection,
        "SELECT charge_json FROM materialised_charges
          WHERE json_extract(charge_json, '$.end_date_ms') IS NOT NULL ORDER BY charge_id",
        |charge: ProjectionCharge| {
            summary.energy_added_kwh.add(charge.charge_energy_added)?;
            summary.energy_used_kwh.add(charge.charge_energy_used_kwh)?;
            let end = charge.end_date_ms.ok_or(SummaryError::Store)?;
            add_elapsed(&mut summary.charge_elapsed_ms, charge.start_date_ms, end)
        },
    )?;
    if drives != report.drives_closed || charges != report.charges_closed {
        return Err(SummaryError::Store);
    }

    // Exactly one car's state. A quarantined one has passed over a reading, so
    // its totals could mislead.
    let (session, quarantined, states): (Vec<u8>, bool, i64) = connection
        .query_row(
            "SELECT open_session_json, quarantined,
                    (SELECT COUNT(*) FROM vehicle_lifecycle_state)
               FROM vehicle_lifecycle_state LIMIT 1",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .map_err(|_| SummaryError::Store)?;
    if quarantined || states != 1 {
        return Err(SummaryError::Store);
    }
    let session = OpenSessionState::decode(&session).map_err(|_| SummaryError::Store)?;

    summary.observations_inserted = report.observations_inserted as u64;
    summary.drives_closed = drives as u64;
    summary.charges_closed = charges as u64;
    summary.drive_open = session.open_drive.is_some();
    summary.charge_open = session.open_charge.is_some();
    Ok(summary)
}

/// Give each stored row of `query` to `add`, and return how many there were.
fn closed_rows<T: DeserializeOwned>(
    connection: &Connection,
    query: &str,
    mut add: impl FnMut(T) -> Result<(), SummaryError>,
) -> Result<usize, SummaryError> {
    let mut statement = connection.prepare(query).map_err(|_| SummaryError::Store)?;
    let mut rows = statement.query([]).map_err(|_| SummaryError::Store)?;
    let mut found = 0;
    while let Some(row) = rows.next().map_err(|_| SummaryError::Store)? {
        let json: String = row.get(0).map_err(|_| SummaryError::Store)?;
        add(serde_json::from_str(&json).map_err(|_| SummaryError::Store)?)?;
        found += 1;
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::{SummaryError, add_elapsed};

    #[test]
    fn fleet_summary_elapsed_time_is_exact_and_checked() {
        let mut total = None;
        assert_eq!(add_elapsed(&mut total, 1, 0), Err(SummaryError::Store));
        assert_eq!(total, None);

        assert_eq!(add_elapsed(&mut total, 7, 7), Ok(()));
        assert_eq!(total, Some(0));

        assert_eq!(add_elapsed(&mut total, i64::MIN, i64::MAX), Ok(()));
        assert_eq!(total, Some(u64::MAX));
        assert_eq!(add_elapsed(&mut total, 0, 1), Err(SummaryError::Limit));
        assert_eq!(total, Some(u64::MAX));
    }
}
