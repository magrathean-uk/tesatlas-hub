// SPDX-License-Identifier: AGPL-3.0-only

//! Replays recorded or synthetic Fleet Telemetry envelopes into a Hub store of
//! their own, through the same lifecycle that judges the Hub's own readings.
//! Nothing here listens, logs in or reaches a network.

use std::collections::{BTreeMap, BTreeSet};
use std::io::BufRead;
use std::path::Path;

use rusqlite::{OptionalExtension, Transaction, TransactionBehavior};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use thiserror::Error;
use uuid::Uuid;

use super::COMPLETE_STATE_VERSION;
use super::accumulator::Accumulator;
use super::connections;
use super::decoder::{self, Envelope, Record, Seen};
use crate::collection::window::ledger::create_private_dir;
use crate::db::{
    HubStore, ObservationInput, ReplayFold, SourceDescriptor, StoreError, VehicleDescriptor,
};
use crate::lifecycle::{DEFAULT_OFFLINE_DRIVE_TIMEOUT, ODOMETER_TIME_KEY};

#[path = "ordered.rs"]
mod ordered;
#[path = "replay_summary.rs"]
mod summary;
pub use summary::{
    ReplaySummary, SummaryError, SummaryMeasure, summarise_ordered_signal_lines,
    summarise_signal_lines,
};

const SOURCE_KIND: &str = "fleet_telemetry";
const SOURCE_KEY: &str = "fleet-telemetry";
/// Marks a data directory as made by a replay.
const MARKER: &str = "fleet-telemetry-store";
/// A replay store holds one car.
const CAR_ID: i64 = 1;
/// The `hub_metadata` key that pins the export given to [`replay_settled`].
const EXPORT_KEY: &str = "fleet_telemetry_replay_export_v1";
/// How far behind the newest message [`replay_settled`] stores. It allows 30
/// seconds for the last readings of a charge and then 30 for a connection to
/// open again.
const SETTLE_MS: i64 = 60 * 1000;
/// The most distinct UTC days [`count_signals`] accepts, enough for two months.
pub const MAX_COUNTED_DAYS: usize = 62;
const DAY_MS: i64 = 24 * 60 * 60 * 1000;

#[derive(Debug, Error)]
pub enum ReplayError {
    #[error("a Fleet Telemetry envelope is not a valid receiver-v1 envelope")]
    Envelope,
    #[error("the envelopes or the store belong to more than one vehicle")]
    Vehicle,
    #[error("the data directory was not made for Fleet Telemetry")]
    DataDirectory,
    #[error("the export or its store cannot be verified against earlier settled replays")]
    ChangedExport,
    #[error("the data directory could not be prepared")]
    Prepare(#[source] std::io::Error),
    #[error(transparent)]
    Store(#[from] StoreError),
}

/// Why [`replay_settled`] failed.
#[derive(Debug, Error)]
pub enum SettledReplayError {
    #[error("the envelopes of a settled replay are not in time order")]
    Order,
    #[error(transparent)]
    Replay(#[from] ReplayError),
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ReplayReport {
    /// The vehicle in the replay store; nil when there was nothing to apply.
    pub vehicle_id: Uuid,
    pub observations_inserted: usize,
    pub drives_closed: usize,
    pub charges_closed: usize,
}

/// What a store keeps of a growing export, to know it again.
#[derive(Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct ExportMark {
    /// All envelopes of the latest accepted call.
    count: u64,
    /// SHA-256 of them, each after its length as a big-endian `u64`.
    sha256: String,
    /// [`replay`] has finished the export, so nothing may be added.
    finished: bool,
}

/// Why [`count_signals`] failed.
#[derive(Debug, Error)]
pub enum SignalCountError {
    #[error(transparent)]
    Replay(#[from] ReplayError),
    #[error("the envelopes cover more UTC days than can be counted")]
    Days,
    #[error("a signal count is too large")]
    Overflow,
}

/// Why [`count_signal_lines`] failed.
#[derive(Debug, Error)]
pub enum SignalInputError {
    /// The reader failed. Its error is dropped, as it can hold a path or data.
    #[error("the signal input could not be read")]
    Read,
    /// What was read cannot be counted.
    #[error("the signal input could not be counted")]
    Count(#[from] SignalCountError),
}

/// What was supplied to a replay. It holds counts, days and the names of
/// signals the Hub uses, and nothing else from the envelopes. Entries are those
/// of the parsed JSON. Parsing may already have collapsed duplicate keys of an
/// object, while a list that repeats a signal name is refused.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct SignalCounts {
    /// All envelopes: `skipped`, `connectivity` and `data` together.
    pub supplied: u64,
    /// Alerts, errors and data records whose `data` is absent or null.
    pub skipped: u64,
    pub connectivity: u64,
    pub data: u64,
    /// Each UTC day of an envelope time, as days since 1970-01-01. A day can
    /// have no entries.
    pub days: BTreeMap<i64, DayCounts>,
}

/// The signal entries of one UTC day's data records.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct DayCounts {
    /// All entries, under any name.
    pub entries: u64,
    /// Those under names the Hub does not use.
    pub unknown_entries: u64,
    /// Those under names the Hub uses, by name.
    pub fields: BTreeMap<&'static str, FieldCount>,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct FieldCount {
    /// Times the name was in a data record, whatever its value.
    pub entries: u64,
    /// Those with a value the parser can read.
    pub usable: u64,
}

impl SignalCounts {
    /// Validate and count one envelope. `car` is that of the envelopes before
    /// it. After a failure the counts are incomplete and must be discarded.
    fn add_envelope(
        &mut self,
        envelope: &[u8],
        car: &mut Option<String>,
    ) -> Result<(), SignalCountError> {
        let mut day = 0;
        let mut failure = None;
        let parsed = decoder::parse_seen(envelope, &mut |seen| {
            if failure.is_none() {
                failure = self.add(seen, car, &mut day).err();
            }
        })?;
        if let Some(failure) = failure {
            return Err(failure);
        }
        count(&mut self.supplied, 1)?;
        let kind = match parsed.map(|envelope| envelope.record) {
            None => &mut self.skipped,
            Some(Record::Connection { .. }) => &mut self.connectivity,
            Some(Record::Signals(_)) => &mut self.data,
        };
        count(kind, 1)
    }

    /// `car` and `day` are those of the envelope being read.
    fn add(
        &mut self,
        seen: Seen<'_>,
        car: &mut Option<String>,
        day: &mut i64,
    ) -> Result<(), SignalCountError> {
        match seen {
            Seen::Header { vin, timestamp_ms } => {
                if car.get_or_insert_with(|| vin.to_owned()) != vin {
                    return Err(ReplayError::Vehicle.into());
                }
                *day = timestamp_ms.div_euclid(DAY_MS);
                if self.days.len() == MAX_COUNTED_DAYS && !self.days.contains_key(day) {
                    return Err(SignalCountError::Days);
                }
                self.days.entry(*day).or_default();
            }
            Seen::Entry { field, usable } => {
                let total = self.days.entry(*day).or_default();
                count(&mut total.entries, 1)?;
                let Some(field) = field else {
                    return count(&mut total.unknown_entries, 1);
                };
                let total = total.fields.entry(field).or_default();
                count(&mut total.entries, 1)?;
                count(&mut total.usable, u64::from(usable))?;
            }
        }
        Ok(())
    }
}

fn count(total: &mut u64, more: u64) -> Result<(), SignalCountError> {
    *total = total.checked_add(more).ok_or(SignalCountError::Overflow)?;
    Ok(())
}

/// Count what `envelopes` supply, before unused names are discarded or repeats
/// are reduced. It opens no store and changes nothing.
///
/// Every envelope is validated as for [`replay`], and every one, skipped ones
/// included, must name the same car. A repeated delivery is counted each time.
/// The order does not matter. Any failure returns no counts, as do more than
/// [`MAX_COUNTED_DAYS`] distinct UTC days.
///
/// The counts cover this call only. For a growing export, give the whole export
/// again and replace the earlier counts. Adding them would count messages twice.
/// These figures cannot establish delivery, billing or a spending limit.
pub fn count_signals<T: AsRef<[u8]>>(
    envelopes: &[T],
) -> Result<SignalCounts, SignalCountError> {
    let mut counts = SignalCounts::default();
    let mut car = None;
    for envelope in envelopes {
        counts.add_envelope(envelope.as_ref(), &mut car)?;
    }
    Ok(counts)
}

/// [`count_signals`] for newline-delimited JSON: one receiver-v1 envelope on each
/// line, ended by LF or CRLF. The last line may have no ending. Input with no
/// bytes gives zero counts, while an empty line is an invalid envelope.
///
/// A line may hold as many bytes as an envelope, its ending not included. One
/// line at a time is kept, apart from the reader's own buffer, so the length of
/// the input does not add to the memory used. It reads to the end of the input
/// or to the first failure, and a failure returns no counts.
///
/// ```text
/// let file = std::io::BufReader::new(std::fs::File::open(path)?);
/// let counts = count_signal_lines(file)?;
/// ```
pub fn count_signal_lines(input: impl BufRead) -> Result<SignalCounts, SignalInputError> {
    let mut counts = SignalCounts::default();
    let mut car = None;
    visit_signal_lines(input, None, |envelope| -> Result<(), SignalInputError> {
        counts.add_envelope(envelope, &mut car)?;
        Ok(())
    })?;
    Ok(counts)
}

/// Give `visit` each line of `input` without its LF or CRLF, as
/// [`count_signal_lines`] reads them. `max_bytes` limits the whole input, line
/// endings included, and holds the error for input that is longer.
fn visit_signal_lines<E: From<SignalInputError>>(
    mut input: impl BufRead,
    mut max_bytes: Option<(usize, E)>,
    mut visit: impl FnMut(&[u8]) -> Result<(), E>,
) -> Result<(), E> {
    // The longest envelope and the CR of a CRLF. The line never grows past it.
    let longest = decoder::MAX_ENVELOPE_BYTES + 1;
    let mut line = Vec::with_capacity(longest);
    loop {
        let buffer = match input.fill_buf() {
            Ok(buffer) => buffer,
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => return Err(SignalInputError::Read.into()),
        };
        if buffer.is_empty() {
            break;
        }
        let end = buffer.iter().position(|&byte| byte == b'\n');
        let part = &buffer[..end.unwrap_or(buffer.len())];
        let used = part.len() + usize::from(end.is_some());
        if let Some((left, exceeded)) = max_bytes.take() {
            let Some(left) = left.checked_sub(used) else {
                return Err(exceeded);
            };
            max_bytes = Some((left, exceeded));
        }
        if part.len() > longest - line.len() {
            let error = SignalCountError::from(ReplayError::Envelope);
            return Err(SignalInputError::from(error).into());
        }
        line.extend_from_slice(part);
        input.consume(used);
        if end.is_some() {
            // The parser refuses a line that is still too long without a CR.
            visit(line.strip_suffix(b"\r").unwrap_or(&line))?;
            line.clear();
        }
    }
    if !line.is_empty() {
        visit(&line)?;
    }
    Ok(())
}

/// Apply `envelopes` to the store in `data_dir`, which must be empty or made by
/// an earlier replay. Every envelope is validated before anything is written.
///
/// Give each call the recording from its start. A repeat stores nothing twice.
/// A longer recording can add to earlier results but cannot correct them.
/// Keep messages with the same time together. Do not cut the recording within
/// 30 seconds after a charge or a connection ends, or between a reading after
/// more than ten minutes of silence and a connection that opens within 30
/// seconds of that reading. If a cut splits these messages or an earlier
/// reading was missing, replay the whole recording in an empty directory.
/// The two waits can overlap. If the connection drops just before a final
/// counter arrives, a new connection up to 30 seconds after the drop can
/// still decide whether to count that energy, almost a minute after the
/// charge ended.
///
/// The whole recording is held in memory. The vehicle and its observations are
/// stored in one transaction: a replay that fails or is stopped stores none of
/// them.
///
/// In a store made by [`replay_settled`], give the whole export: its earlier
/// envelopes must be unchanged and the kept times in order, or the call fails
/// with [`ReplayError::ChangedExport`]. It finishes the export, so later calls
/// of either function accept only the identical envelopes.
pub fn replay<T: AsRef<[u8]>>(
    envelopes: &[T],
    data_dir: &Path,
) -> Result<ReplayReport, ReplayError> {
    let envelopes: Vec<&[u8]> = envelopes.iter().map(AsRef::as_ref).collect();
    apply(parse_all(&envelopes, data_dir)?, &envelopes, data_dir)
}

/// Store the settled part of an export that is still growing. This is for trying
/// an export offline, with the same kind of directory as [`replay`], which
/// should be a private one for this export.
///
/// Give each call the whole export from its start, unedited, with new messages
/// appended in time order. Equal times are allowed. Every envelope is validated,
/// and order and time are then judged on the data and connectivity envelopes
/// that the parser keeps. It keeps a data record with an empty `data` or only
/// unknown signals. It skips alerts, errors and a data record whose `data` is
/// absent or null. A decreasing time is [`SettledReplayError::Order`].
///
/// With the newest kept time at M, only times strictly before M minus 60 seconds
/// are stored. The wait for the last readings of a charge and the wait for a new
/// connection, 30 seconds each, can add up to almost that. Later messages are
/// only read ahead. If nothing is old enough, the report is the default one and
/// no store is created.
///
/// The store keeps a count and digest of every envelope of the latest accepted
/// call, skipped and unsettled ones included. A later call must begin with the
/// same bytes in the same order, and a store that holds a car without them is
/// refused, both with [`ReplayError::ChangedExport`]. Nothing shows that the
/// first call began at the start of the capture or that the export holds every
/// message. Silence does not move the limit. When the capture has truly ended,
/// call [`replay`] once. For a message that came late, replay the whole export
/// in another empty directory.
///
/// The envelopes are decoded twice, to validate and then to write. Of the
/// decoded ones, about the last 70 seconds of capture time are held, however
/// many messages that is. The caller still holds every envelope.
pub fn replay_settled<T: AsRef<[u8]>>(
    envelopes: &[T],
    data_dir: &Path,
) -> Result<ReplayReport, SettledReplayError> {
    let envelopes: Vec<&[u8]> = envelopes.iter().map(AsRef::as_ref).collect();
    let times = check_in_order(&envelopes, data_dir)?;
    // With nothing old enough, nothing is written.
    let due = times
        .filter(|&(oldest_ms, newest_ms)| oldest_ms < newest_ms.saturating_sub(SETTLE_MS));
    store_replay(
        &envelopes,
        data_dir,
        true,
        true,
        due,
        |_, transaction, store| -> Result<_, SettledReplayError> {
            let mut ordered = ordered::Ordered::new(transaction, Some(store));
            for envelope in &envelopes {
                if let Some(envelope) = decoder::parse(envelope)? {
                    ordered.push(envelope)?;
                }
            }
            Ok(ordered.finish_settled()?)
        },
    )
}

/// The checks of [`parse_all`], and that the kept times do not decrease, holding
/// one decoded envelope at a time. Returns the oldest and newest kept time.
fn check_in_order(
    envelopes: &[&[u8]],
    data_dir: &Path,
) -> Result<Option<(i64, i64)>, SettledReplayError> {
    let mut times: Option<(i64, i64)> = None;
    let mut car: Option<String> = None;
    let (mut another_car, mut ordered) = (false, true);
    for envelope in envelopes {
        let Some(envelope) = decoder::parse(envelope)? else {
            continue;
        };
        let time_ms = envelope.timestamp_ms;
        let (oldest_ms, newest_ms) = times.unwrap_or((time_ms, time_ms));
        ordered &= time_ms >= newest_ms;
        times = Some((oldest_ms, time_ms));
        another_car |= *car.get_or_insert_with(|| envelope.vin.clone()) != envelope.vin;
    }
    check_own_directory(data_dir)?;
    if another_car {
        return Err(ReplayError::Vehicle.into());
    }
    if !ordered {
        return Err(SettledReplayError::Order);
    }
    Ok(times)
}

/// Every envelope the parser keeps, in the order given, once all of them and the
/// directory have passed their checks. Nothing is written.
fn parse_all(
    envelopes: &[&[u8]],
    data_dir: &Path,
) -> Result<Vec<Envelope>, ReplayError> {
    let mut parsed: Vec<Envelope> = Vec::with_capacity(envelopes.len());
    for envelope in envelopes {
        parsed.extend(decoder::parse(envelope)?);
    }
    // Checked for a recording that states nothing too.
    check_own_directory(data_dir)?;
    if let Some(first) = parsed.first()
        && parsed.iter().any(|envelope| envelope.vin != first.vin)
    {
        return Err(ReplayError::Vehicle);
    }
    Ok(parsed)
}

/// Store all that [`parse_all`] returned.
fn apply(
    mut parsed: Vec<Envelope>,
    envelopes: &[&[u8]],
    data_dir: &Path,
) -> Result<ReplayReport, ReplayError> {
    // Judged before the sort, for a store that pins its export.
    let ordered = parsed.is_sorted_by_key(|envelope| envelope.timestamp_ms);
    let resumed = order_and_settle(&mut parsed);
    store_replay(
        envelopes,
        data_dir,
        ordered,
        false,
        parsed.first(),
        |first, transaction, store| -> Result<_, ReplayError> {
            let mut charges = crate::lifecycle::ChargeLog::default();
            let report =
                write_replay(transaction, Some(store), &parsed, first, &resumed, &mut charges)?;
            Ok((report, charges))
        },
    )
}

/// Store in one commit what `write` makes of `due`, with the export mark of
/// `envelopes`. `due` is absent when there is nothing to write.
fn store_replay<T, E: From<ReplayError>>(
    envelopes: &[&[u8]],
    data_dir: &Path,
    ordered: bool,
    settled: bool,
    due: Option<T>,
    write: impl FnOnce(
        T,
        &Transaction<'_>,
        &HubStore,
    ) -> Result<(ReplayReport, crate::lifecycle::ChargeLog), E>,
) -> Result<ReplayReport, E> {
    // There is nothing to store yet, so no store is made and no car is pinned.
    // An existing store must still agree with its export.
    if due.is_none() && !is_replay_store(data_dir) {
        return Ok(ReplayReport::default());
    }

    let store = open_own_store(data_dir)?;
    // One commit for the recording and for the car it registers: a failed replay
    // leaves no vehicle behind that would refuse the next one.
    let mut connection = store.open().map_err(ReplayError::from)?;
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(StoreError::Begin)
        .map_err(ReplayError::from)?;
    let mark = check_export(&transaction, envelopes, ordered, settled)?;
    let Some(due) = due else {
        return Ok(ReplayReport::default());
    };
    let (report, charges) = write(due, &transaction, &store)?;
    if let Some(mark) = mark {
        let value = serde_json::to_string(&mark)
            .map_err(StoreError::SerializeObservation)
            .map_err(ReplayError::from)?;
        transaction
            .execute(
                "INSERT INTO hub_metadata(key, value) VALUES (?1, ?2)
                  ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                [EXPORT_KEY, value.as_str()],
            )
            .map_err(StoreError::LifecycleWrite)
            .map_err(ReplayError::from)?;
    }
    transaction
        .commit()
        .map_err(StoreError::LifecycleWrite)
        .map_err(ReplayError::from)?;
    charges.committed();
    Ok(report)
}

/// [`replay`] into `connection`, a new migrated in-memory database. The caller
/// has validated every envelope and that they name one car. No directory or
/// export mark applies, no path is made and no charge line is said.
fn replay_in_memory(
    mut parsed: Vec<Envelope>,
    connection: &mut rusqlite::Connection,
) -> Result<ReplayReport, ReplayError> {
    let resumed = order_and_settle(&mut parsed);
    let Some(first) = parsed.first() else {
        return Ok(ReplayReport::default());
    };
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(StoreError::Begin)?;
    // Dropped unsaid: nothing of this replay is kept.
    let mut charges = crate::lifecycle::ChargeLog::default();
    let report = write_replay(&transaction, None, &parsed, first, &resumed, &mut charges)?;
    transaction.commit().map_err(StoreError::LifecycleWrite)?;
    Ok(report)
}

/// Put `parsed` in the order every replay applies, and return the times at which
/// [`connections::settle`] says a connection resumed.
fn order_and_settle(parsed: &mut [Envelope]) -> BTreeSet<i64> {
    order(parsed);
    connections::settle(parsed)
}

/// Sort `parsed` by time. The content breaks a tie, so the order of arrival never
/// matters.
fn order(parsed: &mut [Envelope]) {
    parsed.sort_by(|a, b| {
        (a.timestamp_ms, &a.record, &a.txid).cmp(&(b.timestamp_ms, &b.record, &b.txid))
    });
}

/// Write the car and what `parsed` states in the caller's transaction, which the
/// caller commits before it says `charges`. `first` is the earliest envelope,
/// and `store` is absent for an in-memory replay.
fn write_replay(
    transaction: &Transaction<'_>,
    store: Option<&HubStore>,
    parsed: &[Envelope],
    first: &Envelope,
    resumed: &BTreeSet<i64>,
    charges: &mut crate::lifecycle::ChargeLog,
) -> Result<ReplayReport, ReplayError> {
    let mut writer = ReplayWriter::new(transaction, store, first)?;
    writer.write(parsed, resumed, None, charges)?;
    writer.finish()
}

/// Writes a replay in one or more parts, all in the caller's transaction.
struct ReplayWriter<'a, 'db> {
    transaction: &'a Transaction<'db>,
    /// Absent for an in-memory replay.
    store: Option<&'a HubStore>,
    vin: String,
    source_id: Uuid,
    /// The time and payload of the row stored before this replay.
    stored: Option<(i64, String)>,
    /// The original odometer time at the last stored row. Use it when
    /// completing that row, or on the next new row if it was unchanged.
    restored_odometer_ms: Option<i64>,
    accumulator: Accumulator,
    /// The time and response of the latest row submitted.
    newest: Option<(i64, Map<String, Value>)>,
    report: ReplayReport,
}

impl<'a, 'db> ReplayWriter<'a, 'db> {
    /// Register the car of `first`, the earliest envelope, and look up its row.
    fn new(
        transaction: &'a Transaction<'db>,
        store: Option<&'a HubStore>,
        first: &Envelope,
    ) -> Result<Self, ReplayError> {
        let (vin, first_received_at_ms) = (first.vin.clone(), first.received_at_ms);
        let (source, _) = HubStore::register_source_in_transaction(
            transaction,
            &SourceDescriptor::new(SOURCE_KIND, SOURCE_KEY),
            first_received_at_ms,
        )?;
        let others: i64 = transaction
            .query_row(
                "SELECT COUNT(*) FROM vehicles WHERE source_id != ?1 OR source_vehicle_key != ?2",
                [source.source_id.to_string(), vin.clone()],
                |row| row.get(0),
            )
            .map_err(StoreError::Query)?;
        if others > 0 {
            return Err(ReplayError::Vehicle);
        }
        let mut descriptor = VehicleDescriptor::new(source.source_id, vin.clone());
        descriptor.vin = Some(vin.clone());
        let vehicle = HubStore::register_vehicle_in_transaction(
            transaction,
            &descriptor,
            first_received_at_ms,
            None,
        )?;

        // What earlier replays stored last. Older times are merged and not submitted
        // again: after a loss that row states no group, so every older row would
        // pass for a newer reading and move the states back.
        let stored: Option<(i64, String)> = transaction
            .query_row(
                "SELECT observed_at_ms, payload_json FROM current_observations
                  WHERE vehicle_id = ?1 AND record_type = 'fleet_api_vehicle_data_v1'",
                [vehicle.vehicle_id.to_string()],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(StoreError::Query)?;

        Ok(Self {
            transaction,
            store,
            vin,
            source_id: source.source_id,
            stored,
            restored_odometer_ms: None,
            accumulator: Accumulator::default(),
            newest: None,
            report: ReplayReport { vehicle_id: vehicle.vehicle_id, ..ReplayReport::default() },
        })
    }

    /// Apply complete groups before `limit_ms`. Each sorted slice begins with
    /// the first group still to write. Later groups supply the lookahead.
    fn write(
        &mut self,
        parsed: &[Envelope],
        resumed: &BTreeSet<i64>,
        limit_ms: Option<i64>,
        charges: &mut crate::lifecycle::ChargeLog,
    ) -> Result<(), ReplayError> {
        let mut applied = 0;
        for batch in parsed.chunk_by(|a, b| a.timestamp_ms == b.timestamp_ms) {
            let time_ms = batch[0].timestamp_ms;
            if limit_ms.is_some_and(|limit| time_ms >= limit) {
                break;
            }
            applied += batch.len();
            let records: Vec<_> = batch.iter().map(|envelope| &envelope.record).collect();
            if resumed.contains(&time_ms) {
                self.accumulator.lose();
            }
            let later = parsed[applied..]
                .iter()
                .map(|envelope| (envelope.timestamp_ms, &envelope.record));
            let (mut response, online) = self.accumulator.apply(time_ms, &records, later);
            response.insert("vin".to_owned(), Value::from(self.vin.clone()));
            // Rows before the newest stored time are not submitted again.
            if self.stored.as_ref().is_some_and(|(stored_ms, _)| time_ms < *stored_ms) {
                continue;
            }
            let mut input = ObservationInput {
                source_id: self.source_id,
                vehicle_id: self.report.vehicle_id,
                observed_at_ms: time_ms,
                payload: json!({
                    "record_type": "fleet_api_vehicle_data_v1",
                    "provider_feed": SOURCE_KIND,
                    "source_vehicle_state": if online { "online" } else { "offline" },
                    "provider_raw_json": {"response": response},
                }),
            };
            // The newest stored time is submitted again only if it now says more:
            // even a row the store already has would mark the export as changed.
            let repeated = self.stored.as_ref().filter(|(stored_ms, _)| time_ms == *stored_ms);
            let odometer_ms = self.accumulator.clocks().get("odometer").copied();
            if let Some((_, payload)) = repeated {
                // Another signal can complete the stored millisecond without
                // refreshing its odometer. Recover its age before either a
                // correction to this row or an extension after a repeat.
                self.restored_odometer_ms = odometer_ms.filter(|at| *at < time_ms);
                // A row from before the hint can match only without it.
                if *payload
                    == serde_json::to_string(&input.payload)
                        .map_err(StoreError::SerializeObservation)?
                {
                    continue;
                }
            }
            if let Some(at) = odometer_ms {
                input.payload[ODOMETER_TIME_KEY] = Value::from(at);
            }
            if let Some((_, payload)) = repeated {
                let hinted = serde_json::to_string(&input.payload)
                    .map_err(StoreError::SerializeObservation)?;
                if *payload == hinted {
                    continue;
                }
                // Earlier replays dated an odometer restored after a loss by the
                // charge counter that restored it, later than it was stated. A row
                // that differs only by its older time says no more.
                if let Some(at) = odometer_ms
                    && let Ok(old) = serde_json::from_str::<Value>(payload)
                    && let Some(kept) = old[ODOMETER_TIME_KEY].as_i64()
                    && at < kept
                {
                    input.payload[ODOMETER_TIME_KEY] = Value::from(kept);
                    if *payload
                        == serde_json::to_string(&input.payload)
                            .map_err(StoreError::SerializeObservation)?
                    {
                        continue;
                    }
                    input.payload[ODOMETER_TIME_KEY] = Value::from(at);
                }
            }
            let received_at_ms =
                batch.iter().map(|envelope| envelope.received_at_ms).fold(time_ms, i64::max);
            let result = HubStore::accept_observation_in_replay_transaction(
                ReplayFold {
                    store: self.store,
                    odometer_time_ms: self.restored_odometer_ms.take(),
                },
                self.transaction,
                &input,
                received_at_ms,
                CAR_ID,
                DEFAULT_OFFLINE_DRIVE_TIMEOUT,
                charges,
            )?;
            self.report.observations_inserted += usize::from(result.append.inserted);
            self.report.drives_closed += result.drives_closed;
            self.report.charges_closed += result.charges_closed;
            self.newest = Some((time_ms, response));
        }
        Ok(())
    }

    /// Keep the clocks of the newest row, once, and return what was written.
    fn finish(self) -> Result<ReplayReport, ReplayError> {
        if let Some((time_ms, response)) = self.newest {
            let clocks = self.accumulator.clocks();
            let vehicle_id = self.report.vehicle_id;
            keep_signal_times(self.transaction, vehicle_id, &self.vin, time_ms, response, clocks)?;
        }
        Ok(self.report)
    }
}

/// Verify `envelopes` against the store's pinned export and return the mark to
/// write, if any. [`replay`] pins nothing in a store that has none.
fn check_export(
    transaction: &Transaction<'_>,
    envelopes: &[&[u8]],
    ordered: bool,
    settled: bool,
) -> Result<Option<ExportMark>, ReplayError> {
    // The inner `None` is a mark that cannot be read.
    let stored: Option<Option<ExportMark>> = transaction
        .query_row("SELECT value FROM hub_metadata WHERE key = ?1", [EXPORT_KEY], |row| {
            Ok(row.get_ref(0)?.as_str().ok().and_then(|value| serde_json::from_str(value).ok()))
        })
        .optional()
        .map_err(StoreError::Query)?;
    let mut hash = Sha256::new();
    let (old, added) = match stored {
        None if !settled => return Ok(None),
        None => {
            // Without a mark, what a stored car came from cannot be verified.
            let held: bool = transaction
                .query_row("SELECT EXISTS(SELECT 1 FROM vehicles)", [], |row| row.get(0))
                .map_err(StoreError::Query)?;
            if held {
                return Err(ReplayError::ChangedExport);
            }
            (None, envelopes)
        }
        Some(mark) => {
            let mark = mark.ok_or(ReplayError::ChangedExport)?;
            let (prefix, added) = usize::try_from(mark.count)
                .ok()
                .and_then(|count| envelopes.split_at_checked(count))
                .ok_or(ReplayError::ChangedExport)?;
            hash_framed(&mut hash, prefix);
            if !ordered
                || hex::encode(hash.clone().finalize()) != mark.sha256
                || (mark.finished && !added.is_empty())
            {
                return Err(ReplayError::ChangedExport);
            }
            (Some(mark), added)
        }
    };
    hash_framed(&mut hash, added);
    let new = ExportMark {
        count: envelopes.len() as u64,
        sha256: hex::encode(hash.finalize()),
        finished: !settled || old.as_ref().is_some_and(|mark| mark.finished),
    };
    Ok((old.as_ref() != Some(&new)).then_some(new))
}

/// Each envelope after its length, so that moving a boundary changes the digest.
fn hash_framed(hash: &mut Sha256, envelopes: &[&[u8]]) {
    for envelope in envelopes {
        hash.update((envelope.len() as u64).to_be_bytes());
        hash.update(envelope);
    }
}

/// Keep when each value of the newest row was stated, in the form the current
/// summary reads: without it a fresh speed or power is not shown. A shorter
/// recording replayed again leaves the newer times in place.
fn keep_signal_times(
    transaction: &Transaction<'_>,
    vehicle_id: Uuid,
    vin: &str,
    time_ms: i64,
    mut response: Map<String, Value>,
    clocks: &BTreeMap<String, i64>,
) -> Result<(), ReplayError> {
    // The newest row keeps them: an ending needs them. The state does not.
    super::forget_unplugged(&mut response);
    let state = serde_json::to_vec(&json!({
        "version": COMPLETE_STATE_VERSION,
        "vin": vin,
        "owner_data": response,
        "field_watermarks": clocks,
        "pack_voltage": null,
        "pack_current": null,
        "ac_power": null,
        "dc_power": null,
        "connection_id": null,
        "connection_boundary_ms": null,
        "created_at_ms": time_ms,
    }))
    .map_err(|_| ReplayError::Envelope)?;
    let kept: i64 = transaction
        .query_row(
            "SELECT COALESCE(MAX(updated_at_ms), 0) FROM fleet_telemetry_accumulator_states
              WHERE vehicle_id = ?1",
            [vehicle_id.to_string()],
            |row| row.get(0),
        )
        .map_err(StoreError::Query)?;
    if kept <= time_ms {
        HubStore::put_receiver_state_in_transaction(transaction, vehicle_id, &state, time_ms)?;
    }
    Ok(())
}

/// A directory that is absent, empty or made by an earlier replay, so that
/// telemetry never shares one with another source or with a login.
fn check_own_directory(data_dir: &Path) -> Result<(), ReplayError> {
    if is_replay_store(data_dir) {
        return Ok(());
    }
    match std::fs::read_dir(data_dir) {
        Ok(mut entries) => match entries.next() {
            None => Ok(()),
            Some(_) => Err(ReplayError::DataDirectory),
        },
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(ReplayError::Prepare(error)),
    }
}

/// The store of a directory [`check_own_directory`] has accepted.
fn open_own_store(data_dir: &Path) -> Result<HubStore, ReplayError> {
    create_private_dir(data_dir).map_err(|_| {
        ReplayError::Prepare(std::io::Error::other("it could not be made private"))
    })?;
    std::fs::write(data_dir.join(MARKER), b"").map_err(ReplayError::Prepare)?;
    Ok(HubStore::initialize(data_dir)?)
}

/// Whether `data_dir` was made by a replay.
pub fn is_replay_store(data_dir: &Path) -> bool {
    data_dir.join(MARKER).is_file()
}

#[cfg(test)]
#[path = "replay_tests.rs"]
mod tests;
