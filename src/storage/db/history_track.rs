// SPDX-License-Identifier: AGPL-3.0-only

//! The track of one drive, as `control export-history` and `control export-gpx`
//! read it.
//!
//! An imported drive keeps its positions in `drive_route_positions`, a drive the
//! Hub recorded in `materialised_positions`, and a drive both took part in may
//! have rows in either. The track is the union of the two, by position id. What
//! is in neither (a route not fetched yet, or positions that only a sync pack
//! holds) cannot be read here, so the track says when it may not be whole.

use std::collections::{BTreeMap, HashSet};

use rusqlite::{OptionalExtension, params};

use super::HistoryExport;
use super::super::{
    SourceDbProjectionStateEntity, StoreError, decode_drive_route,
    durable_prior_imported_ids_in_connection, hub_ids::{HUB_ID_BASE, is_hub_id},
};

/// How much of a drive's track the database holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackState {
    Complete,
    /// Some positions are here; others are, or may be, somewhere else.
    PartlyHeld,
    /// The drive has, or may have, positions, and none of them is here.
    NotHeld,
}

/// One position of a track.
pub struct TrackPoint {
    pub id: i64,
    pub date_ms: i64,
    pub json: String,
}

/// The positions of one drive in `(date_ms, id)` order.
pub struct DriveTrack {
    pub points: Vec<TrackPoint>,
    pub state: TrackState,
}

/// What is the same for every drive of the car.
pub(super) struct TrackFacts {
    routes: bool,
    imported: HashSet<i64>,
    /// Drives that may have positions neither table holds, whatever they hold.
    incomplete: HashSet<i64>,
}

pub(super) const DRIVE_POSITIONS_SQL: &str =
    "SELECT position_id, CAST(json_extract(position_json, '$.date_ms') AS INTEGER), position_json
       FROM materialised_positions INDEXED BY materialised_positions_drive
      WHERE vehicle_id = ?1 AND drive_id = ?2";

impl HistoryExport {
    fn table(&self, name: &str) -> Result<bool, StoreError> {
        self.has(&format!("SELECT 1 FROM sqlite_schema WHERE type = 'table' AND name = '{name}'"))
    }

    fn track_facts(&self) -> Result<&TrackFacts, StoreError> {
        if let Some(facts) = self.tracks.get() {
            return Ok(facts);
        }
        let imported = durable_prior_imported_ids_in_connection(
            &self.connection,
            &self.vehicle,
            SourceDbProjectionStateEntity::Drive,
        )?;
        let mut incomplete = HashSet::new();
        // A drive that won over a source drive took over that drive's time, but
        // not its positions: those the Hub's own did not replace are only in
        // the sync packs, all of them under the winner the link names.
        if self.table("import_seam_links")? {
            self.drive_ids(
                &format!(
                    "SELECT winner_id FROM import_seam_links
                      WHERE vehicle_id = ?1 AND entity = 'drive'
                        AND loser_id < {HUB_ID_BASE} AND loser_id <> winner_id"
                ),
                &mut incomplete,
            )?;
        }
        // A repair moves the fragments into one drive; their routes go with
        // the fragments.
        if self.table("drive_repair_changes")? {
            self.drive_ids(
                "SELECT destination_drive_id FROM drive_repair_changes
                  WHERE vehicle_id = ?1 AND state = 'active'",
                &mut incomplete,
            )?;
        }
        let facts = TrackFacts { routes: self.table("drive_route_positions")?, imported, incomplete };
        Ok(self.tracks.get_or_init(|| facts))
    }

    fn drive_ids(&self, sql: &str, ids: &mut HashSet<i64>) -> Result<(), StoreError> {
        let mut statement = self.connection.prepare(sql).map_err(StoreError::Query)?;
        let rows = statement
            .query_map(params![self.vehicle], |row| row.get::<_, i64>(0))
            .map_err(StoreError::Query)?;
        for id in rows {
            ids.insert(id.map_err(StoreError::Query)?);
        }
        Ok(())
    }

    /// The positions of one drive. Memory holds one drive at a time.
    pub fn drive_track(&self, drive_id: i64) -> Result<DriveTrack, StoreError> {
        let facts = self.track_facts()?;
        let mut points = BTreeMap::new();
        let mut routed = false;
        if facts.routes {
            let stored: Option<(i64, i64, Vec<u8>)> = self
                .connection
                .query_row(
                    "SELECT position_count, json_bytes, positions FROM drive_route_positions
                      WHERE vehicle_id = ?1 AND drive_id = ?2",
                    params![self.vehicle, drive_id],
                    |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
                )
                .optional()
                .map_err(StoreError::Query)?;
            if let Some((count, json_bytes, blob)) = stored {
                routed = true;
                for position in decode_drive_route(&blob, json_bytes, count, drive_id)? {
                    let json = serde_json::to_string(&position)
                        .map_err(StoreError::SerializeLifecycleRow)?;
                    points.insert(position.id, (position.date_ms, json));
                }
            }
        }
        // A row of the collector's table stands over the route's copy.
        let mut statement =
            self.connection.prepare_cached(DRIVE_POSITIONS_SQL).map_err(StoreError::Query)?;
        let mut rows = statement.query(params![self.vehicle, drive_id]).map_err(StoreError::Query)?;
        while let Some(row) = rows.next().map_err(StoreError::Query)? {
            let read = || -> rusqlite::Result<(i64, (i64, String))> {
                Ok((row.get(0)?, (row.get(1)?, row.get(2)?)))
            };
            let (id, point) = read().map_err(StoreError::Query)?;
            points.insert(id, point);
        }
        let mut points: Vec<TrackPoint> = points
            .into_iter()
            .map(|(id, (date_ms, json))| TrackPoint { id, date_ms, json })
            .collect();
        points.sort_unstable_by_key(|point| (point.date_ms, point.id));
        let waits_for_route =
            !routed && !is_hub_id(drive_id) && facts.imported.contains(&drive_id);
        // A drive may have no position anywhere: one recorded without access to
        // the location, or a fetched route that is empty.
        let state = if !waits_for_route && !facts.incomplete.contains(&drive_id) {
            TrackState::Complete
        } else if points.is_empty() {
            TrackState::NotHeld
        } else {
            TrackState::PartlyHeld
        };
        Ok(DriveTrack { points, state })
    }
}
