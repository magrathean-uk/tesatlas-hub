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

    pub fn publish_terrain_revision(
        &self,
        vehicle_id: Uuid,
        cursor_key: &CursorKey,
        minimum_free_bytes: u64,
    ) -> Result<bool, StoreError> {
        self.publish_terrain_revision_guarded(
            vehicle_id,
            cursor_key,
            minimum_free_bytes,
            &mut |_| false,
        )
    }

    /// [`Self::publish_terrain_revision`] for a caller that must not write after it lost
    /// the right to: `refused` is asked immediately before each independent mutation
    /// (the sequence reservation, the pack output and the snapshot's finalisation),
    /// with the name of the boundary, and a `true` ends the publication with
    /// [`StoreError::WriteRefused`] before that mutation.
    pub fn publish_terrain_revision_guarded(
        &self,
        vehicle_id: Uuid,
        cursor_key: &CursorKey,
        minimum_free_bytes: u64,
        refused: &mut dyn FnMut(&'static str) -> bool,
    ) -> Result<bool, StoreError> {
        if self.vehicle_has_v2_base(vehicle_id)? {
            // The durable terrain mutations are already in the live sync
            // journal. Once an immutable base exists, the normal export
            // outbox must publish those mutations as sparse deltas; creating
            // another full snapshot here would replace neither the base nor
            // its head and could incorrectly acknowledge the journal.
            return Ok(false);
        }
        let history = self.materialised_history(vehicle_id)?;
        let Some(car) = history.car.clone() else {
            return Err(StoreError::TerrainCarMissing(vehicle_id));
        };
        let connection = self.open()?;
        let (source_id, generation): (String, i64) = connection
            .query_row(
                "SELECT v.source_id, s.generation
                 FROM vehicles v JOIN sources s ON s.source_id = v.source_id
                 WHERE v.vehicle_id = ?1",
                params![vehicle_id.to_string()],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .map_err(StoreError::Query)?;
        let account_id = Uuid::parse_str(&source_id).map_err(|_| StoreError::InvalidSourceId)?;
        let generation =
            u64::try_from(generation).map_err(|_| StoreError::InvalidStoredSequence)?;
        let snapshot = ProjectionSnapshot {
            cars: vec![car],
            drives: history.drives,
            positions: history.positions,
            charges: history.charges,
            charge_samples: history.charge_samples,
        };
        let fingerprint = Sha256Digest::from_bytes(
            Sha256::digest(
                serde_json::to_vec(&(&snapshot, &history.states, &history.updates))
                    .map_err(StoreError::SerializeLifecycleRow)?,
            )
            .into(),
        );
        if self.snapshot_fingerprint_is_current(vehicle_id, fingerprint)? {
            return Ok(false);
        }
        // The collector invokes terrain publication under the same outer
        // publication gate as its outbox and lifecycle writes.
        if refused("terrain-publish-sequence") {
            return Err(StoreError::WriteRefused("terrain-publish-sequence"));
        }
        let sequence = self.next_full_snapshot_sequence_while_gated(vehicle_id)?;
        let binding = ProjectionBinding {
            installation_id: self.installation_id()?,
            account_id,
            vehicle_id,
            generation,
            selected_car_id: snapshot.cars[0].id,
        };
        let request = ProjectionPackRequest {
            pack_id: Uuid::new_v4(),
            snapshot_id: Uuid::new_v4(),
            ordinal: 0,
            binding: binding.clone(),
            sequence: SequenceRange {
                from_exclusive: sequence,
                to_inclusive: sequence,
            },
            snapshot: &snapshot,
        };
        let writer =
            ProjectionPackWriter::new(self.packs_dir()).with_minimum_free_bytes(minimum_free_bytes);
        if refused("terrain-publish-pack") {
            return Err(StoreError::WriteRefused("terrain-publish-pack"));
        }
        let built = writer
            .write_full_snapshot_with_states_and_updates(
                &request,
                &history.states,
                &history.updates,
            )
            .map_err(StoreError::TerrainPack)?;
        let manifest = request
            .signed_manifest_with_states_and_updates(
                &built,
                &history.states,
                &history.updates,
                cursor_key,
            )
            .map_err(StoreError::TerrainPack)?;
        if refused("terrain-publish-finalize") {
            return Err(StoreError::WriteRefused("terrain-publish-finalize"));
        }
        self.finalize_import_snapshot_with_binding(&manifest, fingerprint, &[], &binding)?;
        Ok(true)
    }
}
