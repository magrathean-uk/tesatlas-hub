// SPDX-License-Identifier: AGPL-3.0-only

// The recorder's main write: one transaction that stores the open-session state
// and the completed history rows, and the read of those rows.

impl HubStore {
    /// Persist open-session state and append newly completed history rows.
    pub fn commit_lifecycle_delta(&self, commit: &LifecycleCommit<'_>) -> Result<(), StoreError> {
        self.commit_lifecycle_delta_counted(commit).map(drop)
    }

    /// [`Self::commit_lifecycle_delta`], returning what it kept.
    pub(crate) fn commit_lifecycle_delta_counted(
        &self,
        commit: &LifecycleCommit<'_>,
    ) -> Result<LifecycleCommitCounts, StoreError> {
        if commit.vehicle_id.is_nil() {
            return Err(StoreError::NilVehicleId);
        }
        if commit.car_id <= 0 {
            return Err(StoreError::InvalidLifecycleCarId);
        }
        if commit.last_observation_id < 0 {
            return Err(StoreError::InvalidLifecycleCursor);
        }
        validate_timestamp("lifecycle updated_at_ms", commit.updated_at_ms)?;
        if commit.open_session_json.len() < 2 || commit.open_session_json.len() > 65_536 {
            return Err(StoreError::InvalidLifecycleSession);
        }
        let mut connection = self.open()?;
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(StoreError::Begin)?;
        let mut charges = crate::lifecycle::ChargeLog::default();
        let counts =
            Self::commit_lifecycle_delta_in_transaction(&transaction, commit, &mut charges)?;
        transaction.commit().map_err(StoreError::LifecycleWrite)?;
        charges.committed();
        Ok(counts)
    }

    /// [`Self::commit_lifecycle_delta`] with the page size of the stored-children
    /// reads given and the page statistics returned (C1 R88, tests).
    #[cfg(test)]
    pub(crate) fn commit_lifecycle_delta_with_page_rows(
        &self,
        commit: &LifecycleCommit<'_>,
        page_rows: usize,
    ) -> Result<(usize, usize, ClosePageStats), StoreError> {
        let mut connection = self.open()?;
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(StoreError::Begin)?;
        let mut stats = ClosePageStats::default();
        let mut charges = crate::lifecycle::ChargeLog::default();
        let (positions, samples, _charges) = Self::commit_lifecycle_delta_paged(
            &transaction,
            commit,
            page_rows,
            &mut stats,
            &mut charges,
        )?;
        transaction.commit().map_err(StoreError::LifecycleWrite)?;
        charges.committed();
        Ok((positions, samples, stats))
    }

    /// Add the ids of one parent's stored open children to `ids`, reading ids
    /// only, `page_rows` at a time (C1 R88, the collector's count).
    pub(crate) fn open_child_ids_paged(
        &self,
        vehicle_id: Uuid,
        kind: OpenChildKind,
        parent_id: i64,
        page_rows: usize,
        ids: &mut std::collections::HashSet<i64>,
        stats: &mut ClosePageStats,
    ) -> Result<(), StoreError> {
        let connection = self.open()?;
        collect_open_child_ids(
            &connection,
            &vehicle_id.to_string(),
            kind,
            parent_id,
            page_rows,
            ids,
            stats,
        )
    }

    fn maybe_stream_fault(&self, point: StreamFaultPoint) -> Result<(), StoreError> {
        #[cfg(test)]
        {
            let mut fault = self.stream_fault.lock().expect("stream fault lock");
            if fault.as_ref().is_some_and(|value| *value == point) {
                *fault = None;
                return Err(StoreError::InjectedStreamFault(point.label()));
            }
        }
        #[cfg(not(test))]
        let _ = point;
        Ok(())
    }

    #[cfg(test)]
    pub fn inject_stream_fault(&self, point: StreamFaultPoint) {
        *self.stream_fault.lock().expect("stream fault lock") = Some(point);
    }

    #[cfg(test)]
    pub(crate) fn inject_projection_state_detach_fault(&self) {
        *self
            .projection_state_detach_fault
            .lock()
            .expect("projection-state detach fault lock") = true;
    }

    /// Write one lifecycle commit and return what it kept, counting the open
    /// children of closed and discarded sessions it pulled from
    /// `lifecycle_open_rows` (C1 R11, R48).
    pub(crate) fn commit_lifecycle_delta_in_transaction(
        transaction: &Transaction<'_>,
        commit: &LifecycleCommit<'_>,
        charge_log: &mut crate::lifecycle::ChargeLog,
    ) -> Result<LifecycleCommitCounts, StoreError> {
        let mut stats = ClosePageStats::default();
        let (positions, charge_samples, charges) = Self::commit_lifecycle_delta_paged(
            transaction,
            commit,
            crate::lifecycle::K_CLOSE_PAGE_ROWS,
            &mut stats,
            charge_log,
        )?;
        Ok(LifecycleCommitCounts {
            charges,
            positions,
            charge_samples,
        })
    }

    /// The commit of [`Self::commit_lifecycle_delta_in_transaction`] with the
    /// page size of the stored-children reads as an argument (C1 R88).
    /// Production passes `K_CLOSE_PAGE_ROWS`. Returns the positions and charge
    /// samples written and the closed charges kept.
    fn commit_lifecycle_delta_paged(
        transaction: &Transaction<'_>,
        commit: &LifecycleCommit<'_>,
        page_rows: usize,
        stats: &mut ClosePageStats,
        charge_log: &mut crate::lifecycle::ChargeLog,
    ) -> Result<(usize, usize, usize), StoreError> {
        let mut delta = commit.delta.clone();
        let session = crate::lifecycle::OpenSessionState::decode(commit.open_session_json)
            .map_err(|_| StoreError::InvalidLifecycleSession)?;
        let lifecycle_source_id: String = transaction
            .query_row(
                "SELECT source_id FROM vehicles WHERE vehicle_id = ?1",
                params![commit.vehicle_id.to_string()],
                |row| row.get(0),
            )
            .map_err(StoreError::LifecycleWrite)?;
        let vehicle_key = commit.vehicle_id.to_string();
        for position in &delta.open_drive_positions {
            insert_open_row(
                transaction,
                &lifecycle_source_id,
                "positions",
                position.id,
                &vehicle_key,
                commit.car_id,
                "position",
                position.drive_id,
                &Self::recorder_position_value(position)?,
            )?;
        }
        for sample in &delta.open_charge_samples {
            insert_open_row(
                transaction,
                &lifecycle_source_id,
                "charges",
                sample.id,
                &vehicle_key,
                commit.car_id,
                "charge_sample",
                Some(sample.charge_process_id),
                sample,
            )?;
        }
        // A drive or charge that closes without a full in-memory child buffer
        // has its stored children materialised after the closing rows, a page at
        // a time (C1 R88), never all at once.
        //
        // Child placement (C1 R48, R48a): a closed drive keeps the children
        // dated at or before its end; those dated later (the stationary tail a
        // lack-of-evidence close cuts off) and every child of a discarded drive
        // are materialised as standalone positions (`drive_id` NULL) instead of
        // being kept under the drive or deleted. The Hub stores positions
        // losslessly and the observations behind them are pruned after commit.
        //
        // The in-delta rows are written first, in delta order; the set of
        // placed ids starts with their ids and receives each stored child's id
        // as it is placed, so a stored child already in the delta is skipped.
        let mut placed_position_ids = delta
            .positions
            .iter()
            .map(|position| position.id)
            .collect::<std::collections::HashSet<_>>();
        for position in &mut delta.positions {
            if let Some(drive_id) = position.drive_id
                && (delta.discarded_drive_ids.contains(&drive_id)
                    || delta
                        .drives
                        .iter()
                        .any(|drive| drive.id == drive_id && position.date_ms > drive.end_date_ms))
            {
                position.drive_id = None;
            }
        }
        let mut placed_sample_ids = delta
            .charge_samples
            .iter()
            .map(|sample| sample.id)
            .collect::<std::collections::HashSet<_>>();
        let fences = load_geofence_fences(transaction, commit.vehicle_id)?;
        // Only closed drives carry labels, so a delta without drives needs no
        // matching pass (C1 R59).
        //
        // The unit emits drives without labels, so for live rows every label is
        // set here. A row that already carries a label (an imported or
        // externally supplied row) keeps it: relabelling after a fence change
        // is the job of `relabel_materialised_locations_in_transaction`.
        if !delta.drives.is_empty() {
            let existing = delta
                .drives
                .iter()
                .map(|drive| (drive.start_geofence.clone(), drive.end_geofence.clone()))
                .collect::<Vec<_>>();
            crate::lifecycle::apply_geofence_labels(&mut delta, &fences);
            for (drive, (start, end)) in delta.drives.iter_mut().zip(existing) {
                if start.is_some() {
                    drive.start_geofence = start;
                }
                if end.is_some() {
                    drive.end_geofence = end;
                }
            }
        }
        if let Some(patch) = session.car_metadata.as_ref() {
            let existing_json: Option<String> = transaction
                .query_row(
                    "SELECT car_json FROM materialised_cars WHERE vehicle_id = ?1",
                    params![commit.vehicle_id.to_string()],
                    |row| row.get(0),
                )
                .optional()
                .map_err(StoreError::LifecycleWrite)?;
            let existing = existing_json
                .as_deref()
                .map(serde_json::from_str)
                .transpose()
                .map_err(StoreError::DeserializeLifecycleRow)?;
            let (fallback_name, fallback_vin): (Option<String>, Option<String>) = transaction
                .query_row(
                    "SELECT display_name, vin FROM vehicles WHERE vehicle_id = ?1",
                    params![commit.vehicle_id.to_string()],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .map_err(StoreError::LifecycleWrite)?;
            let mut car = patch.into_car(
                commit.car_id,
                existing.as_ref(),
                fallback_name,
                fallback_vin,
            );
            if existing.is_none()
                && let Some((_, stored)) = load_car_settings_row(transaction, commit.vehicle_id)?
            {
                car.settings = stored;
            }
            let car_json =
                serde_json::to_string(&car).map_err(StoreError::SerializeLifecycleRow)?;
            let car_name = car.name.clone();
            let car_vin = car.vin.clone();
            transaction
                .execute(
                    "UPDATE vehicles SET display_name = COALESCE(?1, display_name), \
                         vin = COALESCE(?2, vin), last_seen_at_ms = MAX(last_seen_at_ms, ?3) \
                     WHERE vehicle_id = ?4",
                    params![
                        car_name,
                        car_vin,
                        commit.updated_at_ms,
                        commit.vehicle_id.to_string()
                    ],
                )
                .map_err(StoreError::LifecycleWrite)?;
            if existing.as_ref() != Some(&car) {
                transaction
                    .execute(
                        "INSERT INTO materialised_cars(vehicle_id, car_id, car_json) \
                         VALUES (?1, ?2, ?3) \
                         ON CONFLICT(vehicle_id) DO UPDATE SET \
                             car_id = excluded.car_id, car_json = excluded.car_json",
                        params![commit.vehicle_id.to_string(), car.id, car_json],
                    )
                    .map_err(StoreError::LifecycleWrite)?;
                record_sync_mutation_in_transaction(
                    transaction,
                    commit.vehicle_id,
                    "car",
                    car.id,
                    commit.car_id,
                    "upsert",
                    &car_json,
                )?;
            }
        }

        transaction
            .execute(
                "INSERT INTO vehicle_lifecycle_state(
                    vehicle_id, car_id, last_observation_id, open_session_json,
                    quarantined, updated_at_ms
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(vehicle_id) DO UPDATE SET
                    car_id = excluded.car_id,
                    last_observation_id = excluded.last_observation_id,
                    open_session_json = excluded.open_session_json,
                    quarantined = excluded.quarantined,
                    updated_at_ms = excluded.updated_at_ms",
                params![
                    commit.vehicle_id.to_string(),
                    commit.car_id,
                    commit.last_observation_id,
                    commit.open_session_json,
                    i64::from(commit.quarantined),
                    commit.updated_at_ms,
                ],
            )
            .map_err(StoreError::LifecycleWrite)?;
        mark_export_dirty_in_transaction(transaction, commit.vehicle_id)?;

        for drive in &delta.drives {
            let drive_json =
                serde_json::to_string(drive).map_err(StoreError::SerializeLifecycleRow)?;
            transaction
                .execute(
                    "INSERT INTO materialised_drives(
                        vehicle_id, drive_id, car_id, drive_json,
                        inside_temp_avg, power_max, power_min,
                        start_ideal_range_km, end_ideal_range_km, ascent, descent
                    ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
                    ON CONFLICT(vehicle_id, drive_id) DO UPDATE SET
                        car_id = excluded.car_id,
                        drive_json = excluded.drive_json,
                        inside_temp_avg = excluded.inside_temp_avg,
                        power_max = excluded.power_max,
                        power_min = excluded.power_min,
                        start_ideal_range_km = excluded.start_ideal_range_km,
                        end_ideal_range_km = excluded.end_ideal_range_km,
                        ascent = excluded.ascent,
                        descent = excluded.descent",
                    params![
                        commit.vehicle_id.to_string(),
                        drive.id,
                        commit.car_id,
                        drive_json,
                        drive.inside_temp_avg,
                        drive.power_max,
                        drive.power_min,
                        drive.start_ideal_range_km,
                        drive.end_ideal_range_km,
                        drive.ascent,
                        drive.descent
                    ],
                )
                .map_err(StoreError::LifecycleWrite)?;
            record_sync_mutation_in_transaction(
                transaction,
                commit.vehicle_id,
                "drive",
                drive.id,
                commit.car_id,
                "upsert",
                &drive_json,
            )?;
        }
        let mut terrain_requests = TerrainRecomputeRequests::default();
        let mut positions_written = 0usize;
        for position in &delta.positions {
            terrain_requests.extend(
                Self::write_materialised_position(transaction, commit, position)?
                    .recompute_drive_ids,
            );
            positions_written += 1;
        }
        // When a close also moves or rewrites a position, the terrain
        // consumer compares the complete group of journal rows, including
        // children from later pages. Keep that whole drive in full form.
        let rewritten_drives = delta
            .positions
            .iter()
            .filter_map(|position| position.drive_id)
            .chain(delta.recompute_drive_ids.iter().copied())
            .collect::<std::collections::HashSet<_>>();
        for drive in &delta.drives {
            let compact = !rewritten_drives.contains(&drive.id);
            drain_open_child_pages(
                transaction,
                &vehicle_key,
                OpenChildKind::Position,
                drive.id,
                page_rows,
                stats,
                |_, json| {
                    let mut position: crate::hub_pack::ProjectionPosition =
                        serde_json::from_str(json).map_err(StoreError::DeserializeLifecycleRow)?;
                    if !placed_position_ids.insert(position.id) {
                        return Ok(());
                    }
                    if position.date_ms > drive.end_date_ms {
                        position.drive_id = None;
                    }
                    let applied = if compact && position.drive_id == Some(drive.id) {
                        let json =
                            serde_json::to_string(&Self::recorder_position_value(&position)?)
                                .map_err(StoreError::SerializeLifecycleRow)?;
                        Self::write_materialised_position_json(
                            transaction,
                            commit,
                            &position,
                            json,
                        )?
                    } else {
                        Self::write_materialised_position(transaction, commit, &position)?
                    };
                    terrain_requests.extend(applied.recompute_drive_ids);
                    positions_written += 1;
                    Ok(())
                },
            )?;
        }
        for drive_id in &delta.discarded_drive_ids {
            drain_open_child_pages(
                transaction,
                &vehicle_key,
                OpenChildKind::Position,
                *drive_id,
                page_rows,
                stats,
                |_, json| {
                    let mut position: crate::hub_pack::ProjectionPosition =
                        serde_json::from_str(json).map_err(StoreError::DeserializeLifecycleRow)?;
                    if !placed_position_ids.insert(position.id) {
                        return Ok(());
                    }
                    position.drive_id = None;
                    terrain_requests.extend(
                        Self::write_materialised_position(transaction, commit, &position)?
                            .recompute_drive_ids,
                    );
                    positions_written += 1;
                    Ok(())
                },
            )?;
        }
        // C1 R93, C9 R64: all positions precede C1's eligible ids and then C9 requests.
        finalise_position_drives_in_transaction(
            transaction,
            commit.vehicle_id,
            &delta.drives,
            &delta.recompute_drive_ids,
            &terrain_requests.ids,
        )?;
        let discarded_charge_ids = close_charges_in_transaction(transaction, commit)?;
        // Drain a discarded charge's open samples as usual. Neither those
        // samples nor the ones in this batch enter the history.
        delta
            .charge_samples
            .retain(|sample| !discarded_charge_ids.contains(&sample.charge_process_id));
        // Samples follow the same order after the close step: the in-delta
        // rows, then each closed charge's stored samples in `delta.charges`
        // order and id order, a page at a time (C1 R88).
        let mut samples_written = 0usize;
        for sample in &delta.charge_samples {
            Self::write_materialised_charge_sample(transaction, commit, sample)?;
            samples_written += 1;
        }
        for charge in &delta.charges {
            let discard = discarded_charge_ids.contains(&charge.id);
            drain_open_child_pages(
                transaction,
                &vehicle_key,
                OpenChildKind::ChargeSample,
                charge.id,
                page_rows,
                stats,
                |_, json| {
                    let sample = parse_open_charge_sample(json)?;
                    if discard || !placed_sample_ids.insert(sample.id) {
                        return Ok(());
                    }
                    Self::write_materialised_charge_sample(transaction, commit, &sample)?;
                    samples_written += 1;
                    Ok(())
                },
            )?;
        }
        // R67: once per commit that closes at least one charge, after the
        // closing rows and their samples are materialised, because the
        // session figure reads the samples; the commit's own session counts.
        if delta
            .charges
            .iter()
            .any(|charge| !discarded_charge_ids.contains(&charge.id))
        {
            recompute_car_efficiency(transaction, commit.vehicle_id, commit.car_id)?;
        }

        for drive in &delta.drives {
            transaction
                .execute(
                    "DELETE FROM lifecycle_open_rows
                     WHERE vehicle_id = ?1 AND domain = 'drive' AND source_row_id = ?2",
                    params![vehicle_key, drive.id],
                )
                .map_err(StoreError::LifecycleWrite)?;
        }
        for drive_id in &delta.discarded_drive_ids {
            transaction
                .execute(
                    "DELETE FROM lifecycle_open_rows
                     WHERE vehicle_id = ?1 AND domain = 'drive' AND source_row_id = ?2",
                    params![vehicle_key, drive_id],
                )
                .map_err(StoreError::LifecycleWrite)?;
        }
        for charge in &delta.charges {
            transaction
                .execute(
                    "DELETE FROM lifecycle_open_rows
                     WHERE vehicle_id = ?1 AND domain = 'charge' AND source_row_id = ?2",
                    params![vehicle_key, charge.id],
                )
                .map_err(StoreError::LifecycleWrite)?;
        }
        for state in &delta.states {
            if state.end_date_ms.is_some() {
                transaction
                    .execute(
                        "DELETE FROM lifecycle_open_rows
                         WHERE vehicle_id = ?1 AND domain = 'state' AND source_row_id = ?2",
                        params![vehicle_key, state.id],
                    )
                    .map_err(StoreError::LifecycleWrite)?;
            }
        }
        for state in &delta.states {
            let state_json =
                serde_json::to_string(state).map_err(StoreError::SerializeLifecycleRow)?;
            transaction
                .execute(
                    "INSERT INTO materialised_states(
                        vehicle_id, state_id, car_id, state_json
                     ) VALUES (?1, ?2, ?3, ?4)
                     ON CONFLICT(vehicle_id, state_id) DO UPDATE SET
                        car_id = excluded.car_id,
                        state_json = excluded.state_json",
                    params![
                        commit.vehicle_id.to_string(),
                        state.id,
                        commit.car_id,
                        state_json
                    ],
                )
                .map_err(StoreError::LifecycleWrite)?;
            record_sync_mutation_in_transaction(
                transaction,
                commit.vehicle_id,
                "state",
                state.id,
                commit.car_id,
                "upsert",
                &state_json,
            )?;
        }
        for update in &delta.updates {
            let update_json =
                serde_json::to_string(update).map_err(StoreError::SerializeLifecycleRow)?;
            transaction
                .execute(
                    "INSERT INTO materialised_updates(
                        vehicle_id, update_id, car_id, update_json
                     ) VALUES (?1, ?2, ?3, ?4)
                     ON CONFLICT(vehicle_id, update_id) DO UPDATE SET
                        car_id = excluded.car_id,
                        update_json = excluded.update_json",
                    params![
                        commit.vehicle_id.to_string(),
                        update.id,
                        commit.car_id,
                        update_json
                    ],
                )
                .map_err(StoreError::LifecycleWrite)?;
            record_sync_mutation_in_transaction(
                transaction,
                commit.vehicle_id,
                "update",
                update.id,
                commit.car_id,
                "upsert",
                &update_json,
            )?;
        }

        delta
            .charges
            .retain(|charge| !discarded_charge_ids.contains(&charge.id));
        enqueue_address_jobs(transaction, commit.vehicle_id, &delta)?;
        prune_processed_observations(transaction, commit.vehicle_id, commit.last_observation_id)?;

        // Held for whoever commits to say. Pushed after the last fallible write,
        // so a failed commit of this delta, rolled back to a savepoint or not,
        // holds none of its lines.
        for transition in delta.charge_transitions {
            charge_log.push(transition, &discarded_charge_ids);
        }

        Ok((positions_written, samples_written, delta.charges.len()))
    }

    /// Only for private recorder rows. A stream position often has no
    /// climate, heater or tyre readings. Omit those nulls from the open
    /// row and its copies on a plain drive close.
    /// Previous readers decode an omitted option as None. Keep the parent
    /// link explicit even for a standalone position. Public rows and both
    /// sync layouts still use the ordinary ProjectionPosition serialiser.
    fn recorder_position_value(
        position: &crate::hub_pack::ProjectionPosition,
    ) -> Result<serde_json::Value, StoreError> {
        let mut value =
            serde_json::to_value(position).map_err(StoreError::SerializeLifecycleRow)?;
        if let serde_json::Value::Object(fields) = &mut value {
            fields.retain(|field, item| !item.is_null() || field == "drive_id");
        }
        Ok(value)
    }

    /// Write one materialised position and its sync mutation (C1 R11, R48).
    fn write_materialised_position(
        transaction: &Transaction<'_>,
        commit: &LifecycleCommit<'_>,
        position: &crate::hub_pack::ProjectionPosition,
    ) -> Result<TerrainRewriteApplied, StoreError> {
        // Standalone positions, detached children and explicit rewrites
        // retain the complete row, including null fields, in both copies.
        let position_json =
            serde_json::to_string(position).map_err(StoreError::SerializeLifecycleRow)?;
        Self::write_materialised_position_json(transaction, commit, position, position_json)
    }

    fn write_materialised_position_json(
        transaction: &Transaction<'_>,
        commit: &LifecycleCommit<'_>,
        position: &crate::hub_pack::ProjectionPosition,
        position_json: String,
    ) -> Result<TerrainRewriteApplied, StoreError> {
        // A long trip closes thousands of rows under the recorder's writer
        // lock. Reuse statements on this connection while retaining the
        // per-row terrain check, mutation order and single commit.
        transaction
            .prepare_cached(
                "INSERT INTO materialised_positions(
                    vehicle_id, position_id, drive_id, car_id, position_json,
                    speed, power, est_battery_range_km, fan_status,
                    driver_temp_setting, passenger_temp_setting,
                    is_climate_on, is_rear_defroster_on, is_front_defroster_on,
                    battery_heater, battery_heater_on, battery_heater_no_power,
                    tpms_pressure_fl, tpms_pressure_fr, tpms_pressure_rl, tpms_pressure_rr
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12,
                           ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21)
                 ON CONFLICT(vehicle_id, position_id) DO UPDATE SET
                    drive_id = excluded.drive_id,
                    car_id = excluded.car_id,
                    position_json = excluded.position_json,
                    speed = excluded.speed,
                    power = excluded.power,
                    est_battery_range_km = excluded.est_battery_range_km,
                    fan_status = excluded.fan_status,
                    driver_temp_setting = excluded.driver_temp_setting,
                    passenger_temp_setting = excluded.passenger_temp_setting,
                    is_climate_on = excluded.is_climate_on,
                    is_rear_defroster_on = excluded.is_rear_defroster_on,
                    is_front_defroster_on = excluded.is_front_defroster_on,
                    battery_heater = excluded.battery_heater,
                    battery_heater_on = excluded.battery_heater_on,
                    battery_heater_no_power = excluded.battery_heater_no_power,
                    tpms_pressure_fl = excluded.tpms_pressure_fl,
                    tpms_pressure_fr = excluded.tpms_pressure_fr,
                    tpms_pressure_rl = excluded.tpms_pressure_rl,
                    tpms_pressure_rr = excluded.tpms_pressure_rr",
            )
            .map_err(StoreError::LifecycleWrite)?
            .execute(
                params![
                    commit.vehicle_id.to_string(),
                    position.id,
                    position.drive_id,
                    commit.car_id,
                    position_json,
                    position.speed,
                    position.power,
                    position.est_battery_range_km,
                    position.fan_status,
                    position.driver_temp_setting,
                    position.passenger_temp_setting,
                    position.is_climate_on.map(i64::from),
                    position.is_rear_defroster_on.map(i64::from),
                    position.is_front_defroster_on.map(i64::from),
                    position.battery_heater.map(i64::from),
                    position.battery_heater_on.map(i64::from),
                    position.battery_heater_no_power.map(i64::from),
                    position.tpms_pressure_fl,
                    position.tpms_pressure_fr,
                    position.tpms_pressure_rl,
                    position.tpms_pressure_rr,
                ],
            )
            .map_err(StoreError::LifecycleWrite)?;
        let applied = terrain_after_position_write_in_transaction(
            transaction,
            commit.vehicle_id,
            position.id,
            commit.updated_at_ms,
        )?;
        let position_json = if applied.outcome == TerrainRewrite::Unchanged {
            position_json
        } else {
            transaction
                .query_row(
                    "SELECT position_json FROM materialised_positions \
                     WHERE vehicle_id = ?1 AND position_id = ?2",
                    params![commit.vehicle_id.to_string(), position.id],
                    |row| row.get::<_, String>(0),
                )
                .map_err(StoreError::Query)?
        };
        record_sync_mutation_in_transaction(
            transaction,
            commit.vehicle_id,
            "position",
            position.id,
            commit.car_id,
            "upsert",
            &position_json,
        )?;
        Ok(applied)
    }

    /// Write one materialised charge sample and its sync mutation (C1 R11).
    fn write_materialised_charge_sample(
        transaction: &Transaction<'_>,
        commit: &LifecycleCommit<'_>,
        sample: &crate::hub_pack::ProjectionChargeSample,
    ) -> Result<(), StoreError> {
        let sample_json =
            serde_json::to_string(sample).map_err(StoreError::SerializeLifecycleRow)?;
        transaction
            .prepare_cached(
                "INSERT INTO materialised_charge_samples(
                    vehicle_id, sample_id, charge_id, sample_json
                ) VALUES (?1, ?2, ?3, ?4)
                ON CONFLICT(vehicle_id, sample_id) DO UPDATE SET
                    charge_id = excluded.charge_id,
                    sample_json = excluded.sample_json",
            )
            .map_err(StoreError::LifecycleWrite)?
            .execute(
                params![
                    commit.vehicle_id.to_string(),
                    sample.id,
                    sample.charge_process_id,
                    sample_json
                ],
            )
            .map_err(StoreError::LifecycleWrite)?;
        record_sync_mutation_in_transaction(
            transaction,
            commit.vehicle_id,
            "charge_sample",
            sample.id,
            commit.car_id,
            "upsert",
            &sample_json,
        )?;
        Ok(())
    }

    /// Load completed history used when publishing a phone snapshot.
    pub fn materialised_history(
        &self,
        vehicle_id: Uuid,
    ) -> Result<MaterialisedHistory, StoreError> {
        self.materialised_history_with(vehicle_id, || {})
    }

    fn materialised_history_with(
        &self,
        vehicle_id: Uuid,
        after_drives: impl FnOnce(),
    ) -> Result<MaterialisedHistory, StoreError> {
        if vehicle_id.is_nil() {
            return Err(StoreError::NilVehicleId);
        }
        let connection = self.open_read_only_connection()?;
        let connection = connection.unchecked_transaction().map_err(StoreError::Begin)?;
        let vehicle_key = vehicle_id.to_string();

        let drives = load_json_rows(
            &connection,
            "SELECT drive_json FROM materialised_drives WHERE vehicle_id = ?1 ORDER BY drive_id ASC",
            &vehicle_key,
        )?;
        after_drives();
        let positions = load_json_rows(
            &connection,
            "SELECT position_json FROM materialised_positions WHERE vehicle_id = ?1 ORDER BY position_id ASC",
            &vehicle_key,
        )?;
        let charges = load_json_rows(
            &connection,
            "SELECT charge_json FROM materialised_charges WHERE vehicle_id = ?1 ORDER BY charge_id ASC",
            &vehicle_key,
        )?;
        let charge_samples = load_json_rows(
            &connection,
            "SELECT sample_json FROM materialised_charge_samples WHERE vehicle_id = ?1 ORDER BY sample_id ASC",
            &vehicle_key,
        )?;
        let states = load_json_rows(
            &connection,
            "SELECT state_json FROM materialised_states WHERE vehicle_id = ?1 ORDER BY state_id ASC",
            &vehicle_key,
        )?;
        let updates = load_json_rows(
            &connection,
            "SELECT update_json FROM materialised_updates WHERE vehicle_id = ?1 ORDER BY update_id ASC",
            &vehicle_key,
        )?;
        let car = connection
            .query_row(
                "SELECT car_json FROM materialised_cars WHERE vehicle_id = ?1",
                params![vehicle_key],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .map_err(StoreError::Query)?
            .map(|value| serde_json::from_str(&value))
            .transpose()
            .map_err(StoreError::DeserializeLifecycleRow)?;
        Ok(MaterialisedHistory {
            car,
            drives,
            positions,
            charges,
            charge_samples,
            states,
            updates,
        })
    }
}
