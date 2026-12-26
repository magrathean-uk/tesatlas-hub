// SPDX-License-Identifier: AGPL-3.0-only

//! Replays recorded or synthetic Fleet Telemetry envelopes into a Hub store of
//! their own, through the same lifecycle that judges the Hub's own readings.
//! Nothing here listens, logs in or reaches a network.

use std::collections::BTreeMap;
use std::path::Path;

use rusqlite::{OptionalExtension, Transaction, TransactionBehavior};
use serde_json::{Map, Value, json};
use thiserror::Error;
use uuid::Uuid;

use super::COMPLETE_STATE_VERSION;
use super::accumulator::Accumulator;
use super::connections;
use super::decoder::{self, Envelope};
use crate::collection::window::ledger::create_private_dir;
use crate::db::{HubStore, ObservationInput, SourceDescriptor, StoreError, VehicleDescriptor};
use crate::lifecycle::DEFAULT_OFFLINE_DRIVE_TIMEOUT;

const SOURCE_KIND: &str = "fleet_telemetry";
const SOURCE_KEY: &str = "fleet-telemetry";
/// Marks a data directory as made by a replay.
const MARKER: &str = "fleet-telemetry-store";
/// A replay store holds one car.
const CAR_ID: i64 = 1;

#[derive(Debug, Error)]
pub enum ReplayError {
    #[error("a Fleet Telemetry envelope is not a valid receiver-v1 envelope")]
    Envelope,
    #[error("the envelopes or the store belong to more than one vehicle")]
    Vehicle,
    #[error("the data directory was not made for Fleet Telemetry")]
    DataDirectory,
    #[error("the data directory could not be prepared")]
    Prepare(#[source] std::io::Error),
    #[error(transparent)]
    Store(#[from] StoreError),
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ReplayReport {
    /// The vehicle in the replay store; nil when there was nothing to apply.
    pub vehicle_id: Uuid,
    pub observations_inserted: usize,
    pub drives_closed: usize,
    pub charges_closed: usize,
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
pub fn replay<T: AsRef<[u8]>>(
    envelopes: &[T],
    data_dir: &Path,
) -> Result<ReplayReport, ReplayError> {
    let mut parsed: Vec<Envelope> = Vec::with_capacity(envelopes.len());
    for envelope in envelopes {
        parsed.extend(decoder::parse(envelope.as_ref())?);
    }
    // Checked for a recording that states nothing too.
    check_own_directory(data_dir)?;
    let Some(vin) = parsed.first().map(|first| first.vin.clone()) else {
        return Ok(ReplayReport::default());
    };
    if parsed.iter().any(|envelope| envelope.vin != vin) {
        return Err(ReplayError::Vehicle);
    }
    // The content breaks a tie, so the order of arrival never matters.
    parsed.sort_by(|a, b| {
        (a.timestamp_ms, &a.record, &a.txid).cmp(&(b.timestamp_ms, &b.record, &b.txid))
    });
    let resumed = connections::settle(&mut parsed);

    let store = open_own_store(data_dir)?;
    let first_received_at_ms = parsed[0].received_at_ms;
    // One commit for the recording and for the car it registers: a failed replay
    // leaves no vehicle behind that would refuse the next one.
    let mut connection = store.open()?;
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(StoreError::Begin)?;
    let (source, _) = HubStore::register_source_in_transaction(
        &transaction,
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
        &transaction,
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

    let mut report = ReplayReport { vehicle_id: vehicle.vehicle_id, ..ReplayReport::default() };
    let mut accumulator = Accumulator::default();
    let mut newest = None;
    let mut applied = 0;
    for batch in parsed.chunk_by(|a, b| a.timestamp_ms == b.timestamp_ms) {
        let time_ms = batch[0].timestamp_ms;
        applied += batch.len();
        let records: Vec<_> = batch.iter().map(|envelope| &envelope.record).collect();
        if resumed.contains(&time_ms) {
            accumulator.lose();
        }
        let later = parsed[applied..]
            .iter()
            .map(|envelope| (envelope.timestamp_ms, &envelope.record));
        let (mut response, online) = accumulator.apply(time_ms, &records, later);
        response.insert("vin".to_owned(), Value::from(vin.clone()));
        newest = Some((time_ms, response.clone()));
        let input = ObservationInput {
            source_id: source.source_id,
            vehicle_id: vehicle.vehicle_id,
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
        if let Some((stored_ms, payload)) = &stored
            && (time_ms < *stored_ms
                || (time_ms == *stored_ms
                    && *payload
                        == serde_json::to_string(&input.payload)
                            .map_err(StoreError::SerializeObservation)?))
        {
            continue;
        }
        let received_at_ms =
            batch.iter().map(|envelope| envelope.received_at_ms).fold(time_ms, i64::max);
        let result = store.accept_owner_observation_and_lifecycle_in_transaction(
            &transaction,
            &input,
            received_at_ms,
            CAR_ID,
            DEFAULT_OFFLINE_DRIVE_TIMEOUT,
        )?;
        report.observations_inserted += usize::from(result.append.inserted);
        report.drives_closed += result.drives_closed;
        report.charges_closed += result.charges_closed;
    }
    if let Some((time_ms, response)) = newest {
        let clocks = accumulator.clocks();
        keep_signal_times(&transaction, vehicle.vehicle_id, &vin, time_ms, response, clocks)?;
    }
    transaction.commit().map_err(StoreError::LifecycleWrite)?;
    Ok(report)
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
