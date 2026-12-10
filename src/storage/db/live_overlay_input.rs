// SPDX-License-Identifier: AGPL-3.0-only

// The read model's sessions the live overlay publishes. The incremental view
// path records which source drives and charges it wrote since the last full
// import; this reads exactly those rows back, as the JSON the read model
// holds, so the overlay never scans the read model.

/// The sessions of the current history view, as stored.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct OverlaySessions {
    /// The vehicle's selected car.
    pub(crate) car_id: i64,
    /// Every drive and charge ID the view lists, ascending.
    pub(crate) drive_ids: Vec<i64>,
    pub(crate) charge_ids: Vec<i64>,
    /// (drive ID, `ProjectionDrive` JSON) of those that are in the read model.
    pub(crate) drives: Vec<(i64, String)>,
    /// (charge ID, `ProjectionCharge` JSON).
    pub(crate) charges: Vec<(i64, String)>,
    /// (charge ID, sample ID, `ProjectionChargeSample` JSON).
    pub(crate) charge_samples: Vec<(i64, i64, String)>,
    /// (drive ID, stamp of the stored route) of the listed drives that have a
    /// route. The stamp changes whenever the refresh rewrites the route (an
    /// elevation back-fill, an edited position), so the overlay re-reads only
    /// the routes that changed.
    pub(crate) drive_routes: Vec<(i64, u64)>,
}

/// A stamp of a stored route: equal stamps mean equal stored bytes.
fn drive_route_stamp(position_count: i64, json_bytes: i64, blob: &[u8]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    (position_count, json_bytes, blob).hash(&mut hasher);
    hasher.finish()
}

impl HubStore {
    /// The sessions the view lists, or `None` when there is no current view
    /// (nothing is ahead of the last full import). One read transaction.
    pub(crate) fn live_overlay_sessions(&self, vehicle_id: Uuid) -> Result<Option<OverlaySessions>, StoreError> {
        let mut connection = self.open_read_only_connection()?;
        let transaction = connection.transaction().map_err(StoreError::Begin)?;
        let vehicle_key = vehicle_id.to_string();
        let Some((binding, _)) = history_refresh_checkpoint_in(&transaction, vehicle_id)? else {
            return Ok(None);
        };
        let Some(view) = current_history_refresh_view_in(&transaction, &vehicle_key)?
            .filter(|view| !view.superseded && view.binding == binding)
        else {
            return Ok(None);
        };
        let mut sessions = OverlaySessions {
            car_id: binding.selected_car_id,
            drive_ids: view.drives.clone(),
            charge_ids: view.charges.clone(),
            ..OverlaySessions::default()
        };
        sessions.drive_ids.sort_unstable();
        sessions.drive_ids.dedup();
        sessions.charge_ids.sort_unstable();
        sessions.charge_ids.dedup();
        {
            let mut drive = transaction
                .prepare_cached("SELECT drive_json FROM materialised_drives WHERE vehicle_id = ?1 AND drive_id = ?2")
                .map_err(StoreError::Query)?;
            let mut route = transaction
                .prepare_cached(
                    "SELECT position_count, json_bytes, positions FROM drive_route_positions
                      WHERE vehicle_id = ?1 AND drive_id = ?2",
                )
                .map_err(StoreError::Query)?;
            for id in &sessions.drive_ids {
                if let Some(json) = drive
                    .query_row(params![vehicle_key.as_str(), id], |row| row.get::<_, String>(0))
                    .optional()
                    .map_err(StoreError::Query)?
                {
                    sessions.drives.push((*id, json));
                    if let Some(stamp) = route
                        .query_row(params![vehicle_key.as_str(), id], |row| {
                            Ok(drive_route_stamp(row.get(0)?, row.get(1)?, &row.get::<_, Vec<u8>>(2)?))
                        })
                        .optional()
                        .map_err(StoreError::Query)?
                    {
                        sessions.drive_routes.push((*id, stamp));
                    }
                }
            }
            let mut charge = transaction
                .prepare_cached("SELECT charge_json FROM materialised_charges WHERE vehicle_id = ?1 AND charge_id = ?2")
                .map_err(StoreError::Query)?;
            let mut samples = transaction
                .prepare_cached(
                    "SELECT sample_id, sample_json FROM materialised_charge_samples
                      WHERE vehicle_id = ?1 AND charge_id = ?2 ORDER BY sample_id",
                )
                .map_err(StoreError::Query)?;
            for id in &sessions.charge_ids {
                let Some(json) = charge
                    .query_row(params![vehicle_key.as_str(), id], |row| row.get::<_, String>(0))
                    .optional()
                    .map_err(StoreError::Query)?
                else {
                    continue;
                };
                sessions.charges.push((*id, json));
                let rows = samples
                    .query_map(params![vehicle_key.as_str(), id], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?)))
                    .map_err(StoreError::Query)?;
                for row in rows {
                    let (sample_id, json) = row.map_err(StoreError::Query)?;
                    sessions.charge_samples.push((*id, sample_id, json));
                }
            }
        }
        Ok(Some(sessions))
    }

    /// The stored route of one drive and its stamp (see
    /// [`OverlaySessions::drive_routes`]), or `None` when it has none yet.
    pub(crate) fn live_overlay_drive_route(
        &self,
        vehicle_id: Uuid,
        drive_id: i64,
    ) -> Result<Option<(u64, Vec<crate::hub_pack::ProjectionPosition>)>, StoreError> {
        let stored: Option<(i64, i64, Vec<u8>)> = self
            .open_read_only_connection()?
            .query_row(
                "SELECT position_count, json_bytes, positions FROM drive_route_positions
                  WHERE vehicle_id = ?1 AND drive_id = ?2",
                params![vehicle_id.to_string(), drive_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()
            .map_err(StoreError::Query)?;
        let Some((count, json_bytes, blob)) = stored else { return Ok(None) };
        let stamp = drive_route_stamp(count, json_bytes, &blob);
        Ok(Some((stamp, decode_drive_route(&blob, json_bytes, count, drive_id)?)))
    }
}

impl HubStore {
    /// The `target_raw_sha256` the 1.4 changed set that published
    /// `receipt_id` signed: the commitment a client that reached the head
    /// through it holds. `None` when no stored changed set published the head.
    pub(crate) fn physical_v3_published_target_raw_sha256(
        &self,
        vehicle_id: Uuid,
        receipt_id: &str,
    ) -> Result<Option<String>, StoreError> {
        let receipt: Option<Vec<u8>> = self
            .open_read_only_connection()?
            .query_row(
                "SELECT receipt_json FROM physical_v3_delta_transitions
                  WHERE target_receipt_id = ?1 AND vehicle_id = ?2",
                rusqlite::params![receipt_id, vehicle_id.to_string()],
                |row| row.get(0),
            )
            .optional()
            .map_err(StoreError::Query)?;
        let Some(receipt) = receipt else { return Ok(None) };
        let receipt: serde_json::Value =
            serde_json::from_slice(&receipt).map_err(|_| StoreError::PhysicalV3AdmissionInvalid)?;
        match receipt.get("target_raw_sha256").and_then(serde_json::Value::as_str) {
            Some(digest) if digest.len() == 64 && digest.bytes().all(|byte| byte.is_ascii_hexdigit()) => {
                Ok(Some(digest.to_owned()))
            }
            _ => Err(StoreError::PhysicalV3AdmissionInvalid),
        }
    }
}
