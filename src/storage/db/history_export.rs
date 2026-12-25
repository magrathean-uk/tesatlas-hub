// SPDX-License-Identifier: AGPL-3.0-only

//! What `control export-history` reads: one car's rows of one period, all from
//! one read transaction, handed over one at a time.
//!
//! A drive or charge belongs to the period `[from, to)` when it overlaps it,
//! and brings all of its positions or samples. A position or sample of no such
//! session belongs to the period when its own time does.

use std::cell::OnceCell;

use rusqlite::{Connection, OptionalExtension, Params, params};
use uuid::Uuid;

use super::{
    HubStore, SourceDbProjectionStateEntity, StoreError, durable_prior_imported_ids_in_connection,
    hub_ids::{HUB_ID_BASE, HUB_ID_MAX},
};
use crate::lifecycle::OpenSessionState;

#[path = "history_track.rs"]
mod track;
pub use track::{DriveTrack, TrackPoint, TrackState};

const DRIVE_START: &str = "CAST(json_extract(d.drive_json, '$.start_date_ms') AS INTEGER)";
const DRIVE_END: &str = "CAST(json_extract(d.drive_json, '$.end_date_ms') AS INTEGER)";
const CHARGE_START: &str = "CAST(json_extract(c.charge_json, '$.start_date_ms') AS INTEGER)";
/// A charge without a stored end lasts until its newest sample.
const CHARGE_END: &str = "COALESCE(
    CAST(json_extract(c.charge_json, '$.end_date_ms') AS INTEGER),
    (SELECT MAX(CAST(json_extract(s.sample_json, '$.timestamp_ms') AS INTEGER))
       FROM materialised_charge_samples s
      WHERE s.vehicle_id = c.vehicle_id AND s.charge_id = c.charge_id),
    CAST(json_extract(c.charge_json, '$.start_date_ms') AS INTEGER))";

/// The SQL condition of a session in the period `?2` to `?3`.
fn overlaps(start: &str, end: &str) -> String {
    format!("{start} < ?3 AND ({end} > ?2 OR {start} >= ?2)")
}

fn drives_sql(coverage: &str) -> String {
    format!(
        "SELECT d.drive_id, d.drive_json, {coverage},
                EXISTS(SELECT 1 FROM materialised_positions p INDEXED BY materialised_positions_drive
                        WHERE p.vehicle_id = d.vehicle_id AND p.drive_id = d.drive_id
                          AND p.position_id BETWEEN {HUB_ID_BASE} AND {HUB_ID_MAX})
           FROM materialised_drives d
          WHERE d.vehicle_id = ?1 AND {}
          ORDER BY {DRIVE_START}, d.drive_id",
        overlaps(DRIVE_START, DRIVE_END),
    )
}

fn charges_sql(continues: &str, owner_cost: &str) -> String {
    format!(
        "SELECT c.charge_id, c.charge_json, {continues}, {owner_cost},
                EXISTS(SELECT 1 FROM materialised_charge_samples h
                        INDEXED BY materialised_charge_samples_charge
                        WHERE h.vehicle_id = c.vehicle_id AND h.charge_id = c.charge_id
                          AND h.sample_id BETWEEN {HUB_ID_BASE} AND {HUB_ID_MAX})
           FROM materialised_charges c
          WHERE c.vehicle_id = ?1 AND {}
          ORDER BY {CHARGE_START}, c.charge_id",
        overlaps(CHARGE_START, CHARGE_END),
    )
}

/// One stored row.
pub struct HistoryRow {
    pub id: i64,
    pub json: String,
    /// The stored values kept beside the JSON, in the order the query names them.
    pub beside: Vec<Option<String>>,
    /// Whether a session holds a position or sample with an id of the Hub.
    pub holds_hub_rows: bool,
}

/// A drive or charge, or a held charge reading, that is not yet a row.
pub struct OpenHistorySession {
    pub kind: OpenHistoryKind,
    pub id: Option<i64>,
    pub start_ms: Option<i64>,
    /// Positions or samples stored for it, none of them exported.
    pub held_rows: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenHistoryKind {
    Drive,
    Charge,
    HeldReading,
}

/// One read snapshot of one car. Drop it as soon as the rows are read: it
/// holds the write-ahead log back.
pub struct HistoryExport {
    connection: Connection,
    vehicle: String,
    from_ms: i64,
    to_ms: i64,
    tracks: OnceCell<track::TrackFacts>,
}

impl HubStore {
    pub fn open_history_export(
        &self,
        vehicle_id: Uuid,
        from_ms: i64,
        to_ms: i64,
    ) -> Result<HistoryExport, StoreError> {
        let connection = self.open_read_only_connection()?;
        // A sort of many positions goes to disk, so memory stays bounded.
        connection
            .execute_batch("PRAGMA temp_store = FILE; BEGIN")
            .map_err(StoreError::Begin)?;
        // The first read fixes what every later read sees.
        connection
            .query_row("SELECT COUNT(*) FROM sqlite_schema", [], |row| row.get::<_, i64>(0))
            .map_err(StoreError::Query)?;
        let vehicle = vehicle_id.to_string();
        Ok(HistoryExport { connection, vehicle, from_ms, to_ms, tracks: OnceCell::new() })
    }
}

impl HistoryExport {
    fn visit<E: From<StoreError>>(
        &self,
        sql: &str,
        parameters: impl Params,
        beside: usize,
        mut visit: impl FnMut(HistoryRow) -> Result<(), E>,
    ) -> Result<(), E> {
        let mut statement = self.connection.prepare(sql).map_err(StoreError::Query)?;
        let mut rows = statement.query(parameters).map_err(StoreError::Query)?;
        while let Some(row) = rows.next().map_err(StoreError::Query)? {
            let read = || -> rusqlite::Result<HistoryRow> {
                Ok(HistoryRow {
                    id: row.get(0)?,
                    json: row.get(1)?,
                    beside: (2..2 + beside).map(|column| row.get(column)).collect::<Result<_, _>>()?,
                    holds_hub_rows: row.get(2 + beside)?,
                })
            };
            visit(read().map_err(StoreError::Query)?)?;
        }
        Ok(())
    }

    /// The rows that `ids_sql` names, in its order, each read by its id. A
    /// sort then holds ids and times, never the rows, so it needs little room.
    fn visit_by_key<E: From<StoreError>>(
        &self,
        ids_sql: &str,
        row_sql: &str,
        mut visit: impl FnMut(HistoryRow) -> Result<(), E>,
    ) -> Result<(), E> {
        let mut ids = self.connection.prepare(ids_sql).map_err(StoreError::Query)?;
        let mut row = self.connection.prepare(row_sql).map_err(StoreError::Query)?;
        let mut rows =
            ids.query(params![self.vehicle, self.from_ms, self.to_ms]).map_err(StoreError::Query)?;
        while let Some(found) = rows.next().map_err(StoreError::Query)? {
            let id: i64 = found.get(0).map_err(StoreError::Query)?;
            let json = row
                .query_row(params![self.vehicle, id], |row| row.get(0))
                .map_err(StoreError::Query)?;
            visit(HistoryRow { id, json, beside: Vec::new(), holds_hub_rows: false })?;
        }
        Ok(())
    }

    fn has(&self, sql: &str) -> Result<bool, StoreError> {
        self.connection
            .query_row(&format!("SELECT EXISTS({sql})"), [], |row| row.get(0))
            .map_err(StoreError::Query)
    }

    /// `beside`: the elevation coverage.
    pub fn drives<E: From<StoreError>>(
        &self,
        visit: impl FnMut(HistoryRow) -> Result<(), E>,
    ) -> Result<(), E> {
        // An older store that no writer has opened since has no coverage table.
        let coverage = if self.has(
            "SELECT 1 FROM sqlite_schema WHERE type = 'table' AND name = 'drive_elevation_coverage'",
        )? {
            "(SELECT e.coverage FROM drive_elevation_coverage e
               WHERE e.vehicle_id = d.vehicle_id AND e.drive_id = d.drive_id)"
        } else {
            "NULL"
        };
        let sql = drives_sql(coverage);
        self.visit(&sql, params![self.vehicle, self.from_ms, self.to_ms], 1, visit)
    }

    /// `beside`: the plug-in continuation flag and the owner price marker.
    pub fn charges<E: From<StoreError>>(
        &self,
        visit: impl FnMut(HistoryRow) -> Result<(), E>,
    ) -> Result<(), E> {
        // An older store lacks these two columns.
        let column = |name: &str| -> Result<String, StoreError> {
            Ok(if self.has(&format!(
                "SELECT 1 FROM pragma_table_info('materialised_charges') WHERE name = '{name}'"
            ))? {
                format!("CAST(c.{name} AS TEXT)")
            } else {
                "NULL".to_owned()
            })
        };
        let sql = charges_sql(&column("continues_plug_in")?, &column("owner_cost_set")?);
        self.visit(&sql, params![self.vehicle, self.from_ms, self.to_ms], 2, visit)
    }

    /// The positions of no stored drive whose own time is in the period. Those
    /// of a stored drive follow their drive: see [`Self::drive_track`].
    pub fn positions_without_a_drive<E: From<StoreError>>(
        &self,
        visit: impl FnMut(HistoryRow) -> Result<(), E>,
    ) -> Result<(), E> {
        let time = "CAST(json_extract(position_json, '$.date_ms') AS INTEGER)";
        let sql = format!(
            "SELECT position_id FROM materialised_positions
              WHERE vehicle_id = ?1 AND {time} >= ?2 AND {time} < ?3
                AND (drive_id IS NULL OR drive_id NOT IN (
                    SELECT drive_id FROM materialised_drives WHERE vehicle_id = ?1))
              ORDER BY {time}, position_id"
        );
        self.visit_by_key(
            &sql,
            "SELECT position_json FROM materialised_positions
              WHERE vehicle_id = ?1 AND position_id = ?2",
            visit,
        )
    }

    pub fn charge_samples<E: From<StoreError>>(
        &self,
        visit: impl FnMut(HistoryRow) -> Result<(), E>,
    ) -> Result<(), E> {
        let time = "CAST(json_extract(sample_json, '$.timestamp_ms') AS INTEGER)";
        let sql = format!(
            "SELECT sample_id FROM materialised_charge_samples
              WHERE vehicle_id = ?1
                AND (({time} >= ?2 AND {time} < ?3
                      AND charge_id NOT IN (SELECT charge_id FROM materialised_charges
                                             WHERE vehicle_id = ?1))
                  OR charge_id IN (SELECT c.charge_id FROM materialised_charges c
                                    WHERE c.vehicle_id = ?1 AND {}))
              ORDER BY {time}, sample_id",
            overlaps(CHARGE_START, CHARGE_END),
        );
        self.visit_by_key(
            &sql,
            "SELECT sample_json FROM materialised_charge_samples
              WHERE vehicle_id = ?1 AND sample_id = ?2",
            visit,
        )
    }

    /// Whether an import or a history refresh brought rows of this car.
    pub fn has_imported_history(&self) -> Result<bool, StoreError> {
        for entity in [SourceDbProjectionStateEntity::Drive, SourceDbProjectionStateEntity::Charge] {
            let ids = durable_prior_imported_ids_in_connection(&self.connection, &self.vehicle, entity)?;
            if !ids.is_empty() {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// What is still open and started before the end of the period. `None` in
    /// the second place means the car's open-session record cannot be read.
    pub fn open_sessions(&self) -> Result<(Vec<OpenHistorySession>, bool), StoreError> {
        let mut sessions = Vec::new();
        let mut statement = self
            .connection
            .prepare(
                "SELECT domain, source_row_id,
                        CAST(json_extract(row_json, '$.start_date_ms') AS INTEGER)
                   FROM lifecycle_open_rows
                  WHERE vehicle_id = ?1 AND domain IN ('drive', 'charge')
                  ORDER BY domain, source_row_id",
            )
            .map_err(StoreError::Query)?;
        let mut rows = statement.query(params![self.vehicle]).map_err(StoreError::Query)?;
        while let Some(row) = rows.next().map_err(StoreError::Query)? {
            let domain: String = row.get(0).map_err(StoreError::Query)?;
            sessions.push(OpenHistorySession {
                kind: if domain == "drive" { OpenHistoryKind::Drive } else { OpenHistoryKind::Charge },
                id: Some(row.get(1).map_err(StoreError::Query)?),
                start_ms: row.get(2).map_err(StoreError::Query)?,
                held_rows: 0,
            });
        }
        let stored: Option<Vec<u8>> = self
            .connection
            .query_row(
                "SELECT open_session_json FROM vehicle_lifecycle_state WHERE vehicle_id = ?1",
                params![self.vehicle],
                |row| row.get(0),
            )
            .optional()
            .map_err(StoreError::Query)?;
        let state = stored.map(|bytes| OpenSessionState::decode(&bytes));
        let readable = !matches!(state, Some(Err(_)));
        if let Some(Ok(mut state)) = state {
            let drive = state.open_drive.take();
            let charge = state.open_charge.take();
            let held_reading = charge.is_none()
                && (state.pending_gap_charge.is_some() || state.pending_counter_reset.is_some());
            let open = [
                drive.map(|drive| (OpenHistoryKind::Drive, drive.id, drive.start_date_ms)),
                charge.map(|charge| (OpenHistoryKind::Charge, charge.id, charge.start_date_ms)),
            ];
            for (kind, id, start_ms) in open.into_iter().flatten() {
                if !sessions.iter().any(|known| known.kind == kind && known.id == Some(id)) {
                    sessions.push(OpenHistorySession {
                        kind,
                        id: Some(id),
                        start_ms: Some(start_ms),
                        held_rows: 0,
                    });
                }
            }
            if held_reading {
                sessions.push(OpenHistorySession {
                    kind: OpenHistoryKind::HeldReading,
                    id: None,
                    start_ms: state.earliest_open_session_ms(),
                    held_rows: 0,
                });
            }
        }
        sessions.retain(|session| session.start_ms.is_none_or(|start| start < self.to_ms));
        for session in &mut sessions {
            let child = match session.kind {
                OpenHistoryKind::Drive => "position",
                OpenHistoryKind::Charge => "charge_sample",
                OpenHistoryKind::HeldReading => continue,
            };
            let held: i64 = self
                .connection
                .query_row(
                    "SELECT COUNT(*) FROM lifecycle_open_rows
                      WHERE vehicle_id = ?1 AND domain = ?2 AND parent_source_row_id = ?3",
                    params![self.vehicle, child, session.id],
                    |row| row.get(0),
                )
                .map_err(StoreError::Query)?;
            session.held_rows = held.unsigned_abs();
        }
        Ok((sessions, readable))
    }
}

#[cfg(test)]
#[path = "history_export_plan_tests.rs"]
mod tests;
