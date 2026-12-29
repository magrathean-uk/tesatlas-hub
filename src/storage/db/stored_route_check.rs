// SPDX-License-Identifier: AGPL-3.0-only

//! The check of a vehicle's stored drive routes against the positions an
//! import captured, for an import that recorded no source checkpoint (#531).

use super::*;
use crate::{hub_pack::ProjectionPosition, import::source_db::seam::HubCoverage};

/// The positions of one drive as an import captured them, hashed in ID order.
#[derive(Default)]
struct CapturedRoute {
    every: Sha256,
    /// Without those inside the Hub's coverage: a route stored beside the
    /// import seam leaves them out (`SeamRoutes::published`).
    outside: Sha256,
}

impl CapturedRoute {
    fn add(&mut self, position: &ProjectionPosition, covered: bool) -> Result<(), StoreError> {
        let json = serde_json::to_vec(position).map_err(StoreError::SerializeLifecycleRow)?;
        self.every.update(&json);
        if !covered {
            self.outside.update(&json);
        }
        Ok(())
    }
}

/// Compares a vehicle's stored routes with the positions of an import that
/// recorded no source checkpoint. Such an import cannot name the ranges the
/// source changed, and no backfill follows it, so only the routes that differ
/// from its own capture may go.
pub(crate) struct StoredRouteCheck {
    vehicle_id: Uuid,
    coverage: HubCoverage,
    captured: std::collections::BTreeMap<i64, CapturedRoute>,
}

impl StoredRouteCheck {
    /// The next captured position, in ascending ID order.
    pub(crate) fn observe(&mut self, position: &ProjectionPosition) -> Result<(), StoreError> {
        match position.drive_id.and_then(|drive| self.captured.get_mut(&drive)) {
            Some(route) => route.add(position, self.coverage.contains(position.date_ms)),
            None => Ok(()),
        }
    }

    /// The drives whose stored route is not what the import captured. One that
    /// does not decode is among them.
    pub(crate) fn unproved(self, store: &HubStore) -> Result<Vec<i64>, StoreError> {
        let connection = store.open_read_only_connection()?;
        let mut statement = connection
            .prepare(
                "SELECT position_count, json_bytes, positions FROM drive_route_positions
                 WHERE vehicle_id = ?1 AND drive_id = ?2",
            )
            .map_err(StoreError::Query)?;
        let vehicle_key = self.vehicle_id.to_string();
        let mut unproved = Vec::new();
        for (drive_id, captured) in self.captured {
            let stored: Option<(i64, i64, Vec<u8>)> = statement
                .query_row(params![vehicle_key, drive_id], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
                .optional()
                .map_err(StoreError::Query)?;
            // It went with its drive.
            let Some((count, json_bytes, blob)) = stored else { continue };
            let mut stored = CapturedRoute::default();
            let proved = match decode_drive_route(&blob, json_bytes, count, drive_id) {
                Ok(mut positions) => {
                    positions.sort_unstable_by_key(|position| position.id);
                    for position in &positions {
                        stored.add(position, false)?;
                    }
                    let stored = stored.every.finalize();
                    stored == captured.every.finalize() || stored == captured.outside.finalize()
                }
                Err(_) => false,
            };
            if !proved {
                unproved.push(drive_id);
            }
        }
        Ok(unproved)
    }
}

impl HubStore {
    /// Starts the check of the vehicle's stored routes against an import's
    /// capture; `None` when it has none. The caller holds the publication gate
    /// until that import commits, so no route changes in between.
    pub(crate) fn stored_route_check(
        &self,
        _publication_gate: &PublicationGate,
        vehicle_id: Uuid,
    ) -> Result<Option<StoredRouteCheck>, StoreError> {
        let connection = self.open_read_only_connection()?;
        let vehicle_key = vehicle_id.to_string();
        let captured = connection
            .prepare("SELECT drive_id FROM drive_route_positions WHERE vehicle_id = ?1")
            .map_err(StoreError::Query)?
            .query_map(params![vehicle_key], |row| Ok((row.get(0)?, CapturedRoute::default())))
            .map_err(StoreError::Query)?
            .collect::<Result<std::collections::BTreeMap<_, _>, _>>()
            .map_err(StoreError::Query)?;
        if captured.is_empty() {
            return Ok(None);
        }
        // Coverage that does not read back excuses no difference.
        let coverage = HubCoverage::for_store(&connection, &vehicle_key)
            .unwrap_or_else(|_| HubCoverage::from_intervals([]));
        Ok(Some(StoredRouteCheck { vehicle_id, coverage, captured }))
    }
}
