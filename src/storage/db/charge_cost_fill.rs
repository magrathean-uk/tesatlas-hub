// SPDX-License-Identifier: AGPL-3.0-only

impl HubStore {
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
}

/// The walk of the retroactive fill (C2 R50): fill every unknown cost of a Hub
/// charge whose start the one geofence rule puts in `target`, with `tariff`
/// (the target's complete and valid tariff). Returns the rows changed.
///
/// The walk takes the vehicle's charge rows by id, a bounded page at a time,
/// and checks the cheap conditions before it loads a row's samples: only a row
/// that passes them can need the continuation, span and brand checks (C2
/// R43a, C2 R44a, C2 R78 (d)), which read every stored sample, one row at a time.
fn fill_missing_charge_costs_in_transaction(
    transaction: &Transaction<'_>,
    vehicle_id: Uuid,
    target: &crate::lifecycle::GeofenceFence,
    tariff: crate::lifecycle::ChargeTariff,
) -> Result<u64, StoreError> {
    let fences = load_geofence_fences(transaction, vehicle_id)?;
    let bound = charge_import_bound(transaction, vehicle_id)?;
    let settings = load_car_settings_row(transaction, vehicle_id)?;
    let vehicle_key = vehicle_id.to_string();
    let flag_stored = charge_flag_column_present(transaction)?;
    let mut changed = 0_u64;
    let mut after_id = 0_i64;
    loop {
        let page = materialised_charge_page(transaction, vehicle_id, after_id)?;
        let Some(last) = page.last().map(|(id, _)| *id) else {
            break;
        };
        after_id = last;
        for (charge_id, charge_json) in page {
            let mut row: crate::hub_pack::ProjectionCharge =
                serde_json::from_str(&charge_json).map_err(StoreError::DeserializeLifecycleRow)?;
            if row.cost.is_some() || bound.is_imported(charge_id) {
                continue;
            }
            let (Some(latitude), Some(longitude)) = (row.start_latitude, row.start_longitude)
            else {
                continue;
            };
            let in_target = crate::lifecycle::match_geofence(latitude, longitude, &fences)
                .is_some_and(|fence| fence.source_geofence_id == target.source_geofence_id);
            if !in_target {
                continue;
            }
            let facts = fold_materialised_charge_samples(transaction, vehicle_id, charge_id)?;
            // The stored continuation flag decides (design 2.5); `NULL` falls
            // back to the inference over the samples.
            if flag_stored {
                row.continues_plug_in = transaction
                    .query_row(
                        "SELECT continues_plug_in FROM materialised_charges
                         WHERE vehicle_id = ?1 AND charge_id = ?2",
                        params![vehicle_key, charge_id],
                        |stored| stored.get(0),
                    )
                    .map_err(StoreError::Query)?;
            }
            let tariff = if crate::lifecycle::charge_continues_plug_in_from(&row, &facts) {
                tariff.waive_fee()
            } else {
                tariff
            };
            // The setting belongs to one car (R46 step 3): a row of another
            // car is not entitled by it.
            let free_supercharging = settings.as_ref().is_some_and(|(car_id, settings)| {
                *car_id == row.car_id && settings.free_supercharging
            });
            let context = crate::lifecycle::ChargeCostContext {
                free_supercharging,
                brand_is_tesla: facts.brand_is_tesla(),
                span_observed: crate::lifecycle::charge_span_observed_from(&row, &facts),
            };
            let Some(cost) = crate::lifecycle::calculate_charge_cost(&row, Some(tariff), context)
            else {
                continue;
            };
            row.cost = Some(cost);
            row.billing_type = Some(tariff.billing_type);
            row.cost_per_unit = tariff.cost_per_unit;
            row.session_fee = tariff.session_fee;
            let filled_json =
                serde_json::to_string(&row).map_err(StoreError::SerializeLifecycleRow)?;
            transaction
                .execute(
                    "UPDATE materialised_charges SET charge_json = ?3
                     WHERE vehicle_id = ?1 AND charge_id = ?2",
                    params![vehicle_key, charge_id, filled_json],
                )
                .map_err(StoreError::LifecycleWrite)?;
            record_sync_mutation_in_transaction(
                transaction,
                vehicle_id,
                "charge",
                charge_id,
                row.car_id,
                "upsert",
                &filled_json,
            )?;
            changed += 1;
        }
    }
    Ok(changed)
}
