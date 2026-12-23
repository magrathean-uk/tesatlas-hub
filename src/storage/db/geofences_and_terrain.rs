// SPDX-License-Identifier: AGPL-3.0-only

impl HubStore {
    pub fn geofences(
        &self,
        vehicle_id: Uuid,
    ) -> Result<Vec<crate::source_db_projection::SourceDbGeofence>, StoreError> {
        if vehicle_id.is_nil() {
            return Err(StoreError::NilVehicleId);
        }
        let connection = self.open_read_only_connection()?;
        let mut statement = connection
            .prepare(
                "SELECT source_geofence_id, name, latitude, longitude, radius_m,
                        billing_type, cost_per_unit, session_fee
                 FROM geofences WHERE vehicle_id = ?1 ORDER BY source_geofence_id",
            )
            .map_err(StoreError::Query)?;
        statement
            .query_map(params![vehicle_id.to_string()], |row| {
                let billing_type = row
                    .get::<_, Option<String>>(5)?
                    .and_then(|value| value.parse().ok());
                Ok(crate::source_db_projection::SourceDbGeofence {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    latitude: Some(row.get(2)?),
                    longitude: Some(row.get(3)?),
                    radius_m: Some(row.get(4)?),
                    billing_type,
                    cost_per_unit: row.get(6)?,
                    session_fee: row.get(7)?,
                })
            })
            .map_err(StoreError::Query)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(StoreError::Query)
    }

    /// Fill the missing costs of the Hub charges that started inside one fence,
    /// when the owner asks for it (C2 R49 to R51). Returns the number of rows
    /// changed.
    ///
    /// Everything runs in one `IMMEDIATE` transaction. The errors come first
    /// and in this order: a nil vehicle id, a fence id below one, a fence the
    /// vehicle does not have. Then the walk takes the vehicle's charge rows in
    /// charge-id order, one bounded page at a time, and fills a row iff all of
    /// these hold:
    ///
    /// - its cost is unknown (a known cost, computed, imported or entered by
    ///   hand, is never replaced: R47, R48);
    /// - it is a Hub row, not an imported one (R5, R51);
    /// - its start coordinates are known and the one geofence rule over all of
    ///   the vehicle's fences picks this very fence, so a smaller overlapping
    ///   fence keeps its sessions as it does at close (C1 R57);
    /// - the fence's tariff is complete and valid (R40);
    /// - the cost over that tariff, with the session fee waived when the row
    ///   continues its plug-in (R44a), is known (R44).
    ///
    /// A filled row takes the cost and the tariff copy together, so it never
    /// disagrees with its own tariff fields. The fence's current tariff is
    /// used because the owner has just saved it and asked for it to price the
    /// missing costs; the car's current `free_supercharging` is used because
    /// the historic value is not recorded. Each change is one `upsert` of a
    /// `charge` sync mutation, and the export is marked dirty once. A second
    /// identical call changes nothing and returns 0.
    pub fn recalculate_missing_charge_costs(
        &self,
        vehicle_id: Uuid,
        source_geofence_id: i64,
    ) -> Result<u64, StoreError> {
        if vehicle_id.is_nil() {
            return Err(StoreError::NilVehicleId);
        }
        if source_geofence_id <= 0 {
            return Err(StoreError::InvalidGeofence);
        }
        let mut connection = self.open()?;
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(StoreError::Begin)?;
        let target = geofence_fence_by_id(&transaction, vehicle_id, source_geofence_id)?
            .ok_or(StoreError::UnknownGeofence(source_geofence_id))?;
        let tariff = crate::lifecycle::ChargeTariff::of_fence(&target);
        let changed = match tariff {
            Some(tariff) => {
                fill_missing_charge_costs_in_transaction(&transaction, vehicle_id, &target, tariff)?
            }
            // A fence without a usable tariff prices nothing (R40).
            None => 0,
        };
        if changed > 0 {
            mark_export_dirty_in_transaction(&transaction, vehicle_id)?;
        }
        transaction.commit().map_err(StoreError::LifecycleWrite)?;
        // R59: the vehicle id, the count and the outcome only; never the fence
        // name or any coordinate (R7).
        tracing::info!(
            vehicle_id = %vehicle_id,
            filled = changed,
            "missing charge costs filled"
        );
        Ok(changed)
    }

    /// The digest recorded when the Hub downloaded `tile_name` (G2-3f), if any.
    /// Files without one are unproven and are never admitted.
    /// C9 R4, C9 R14: read-only probes never repair catalogue metadata.
    pub fn terrain_tile_digest(
        &self,
        tile_name: &str,
    ) -> Result<Option<TerrainTileDigest>, StoreError> {
        let connection = self.open_read_only_connection()?;
        connection
            .query_row(
                "SELECT sha256, recorded_at_ms FROM terrain_tile_digests WHERE tile_name = ?1",
                params![tile_name],
                |row| {
                    Ok(TerrainTileDigest {
                        sha256: row.get(0)?,
                        recorded_at_ms: row.get(1)?,
                    })
                },
            )
            .optional()
            .map_err(StoreError::Query)
    }

    /// Record the digest of a tile the Hub has just downloaded, replacing any
    /// earlier one for the same tile. Only the download path calls this.
    pub fn record_terrain_tile_digest(
        &self,
        tile_name: &str,
        sha256: &str,
        recorded_at_ms: i64,
    ) -> Result<(), StoreError> {
        if crate::terrain::TileId::parse(tile_name).is_err()
            || sha256.len() != 64
            || !sha256
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
            || recorded_at_ms < 0
        {
            return Err(StoreError::InvalidTerrainTileDigest);
        }
        let connection = self.open()?;
        connection
            .execute(
                "INSERT INTO terrain_tile_digests(tile_name, sha256, recorded_at_ms)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT(tile_name) DO UPDATE
                 SET sha256 = excluded.sha256, recorded_at_ms = excluded.recorded_at_ms",
                params![tile_name, sha256, recorded_at_ms],
            )
            .map_err(StoreError::LifecycleWrite)?;
        Ok(())
    }
}
