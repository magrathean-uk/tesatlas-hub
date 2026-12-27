// SPDX-License-Identifier: AGPL-3.0-only

// The price of a charge: at its close, and when the owner fills missing costs.

use super::*;

/// The close sequence of C2 R46, run inside the lifecycle commit's
/// transaction for every charge in `commit.delta.charges`, in delta order.
///
/// 1. The row's samples: its stored open samples plus the delta's own, by id,
///    folded in constant space into the facts the cost rules read (the first
///    sample, the last two in sample order, the largest counter, the two brand
///    flags of C2 R78 (d), and any draw), never held or sorted as a list.
/// 2. Label and tariff copy from the start-coordinates entry of the delta, by
///    the one geofence rule over the vehicle's fences (C1 R72): the label is
///    the fence name; the copy is the fence's tariff when complete and valid
///    ([`ChargeTariff::of_fence`]), with the session fee waived when the row
///    continues the previous row's plug-in (R44a). No entry, no match, or an
///    unusable tariff leaves the copy empty, and with no match the label too.
/// 3. `free_supercharging` of the car's settings, read once per commit; no
///    row, or a row of another car, means false, because a missing setting is
///    not an entitlement.
/// 4. The cost. A stored row with the same `(vehicle_id, charge_id)` and a
///    known cost keeps that cost and its tariff copy (R47: no field tells a
///    manual or imported cost from a computed one). Otherwise the cost is
///    [`calculate_charge_cost`] over the row's own copy and the context, whose
///    `brand_is_tesla` is read from the folded facts. The
///    stored row is matched by its key; its `car_id` column does not matter,
///    because a cost already stored must not be lost.
/// 5. The upsert and one `charge` sync mutation, skipped when the stored JSON
///    already equals the new JSON (R6), so a replay adds no mutation.
///
/// Energies are taken as `finalize_charge` produced them (R26). The car's
/// efficiency is recomputed by the caller once the closed charges' samples are
/// materialised too (R67), because the figure reads those samples. Nothing
/// here logs; the only identifiers that could be reported are ids (R7).
///
/// A new continuation row that added and drew nothing and costs nothing is not
/// written: a car that stays plugged in can alternate between charging at 0 kW
/// and `Complete`. The ids of such rows are returned, so that the caller drops
/// their samples and address work.
pub(super) fn close_charges_in_transaction(
    transaction: &Transaction<'_>,
    commit: &LifecycleCommit<'_>,
) -> Result<std::collections::HashSet<i64>, StoreError> {
    let mut discarded = std::collections::HashSet::new();
    if commit.delta.charges.is_empty() {
        return Ok(discarded);
    }
    let vehicle_key = commit.vehicle_id.to_string();
    let flag_stored = charge_flag_column_present(transaction)?;
    let fences = load_geofence_fences(transaction, commit.vehicle_id)?;
    let free_supercharging = match load_car_settings_row(transaction, commit.vehicle_id)? {
        Some((car_id, settings)) if car_id == commit.car_id => settings.free_supercharging,
        _ => false,
    };
    for charge in &commit.delta.charges {
        let mut row = charge.clone();
        // The cost rules read the facts of every sample of the charge (the
        // span, the plug-in continuation and the brand evidence, C2 R46 step 4,
        // C2 R78 (d)), so they are folded in constant space: the delta's own
        // samples first, then the stored open samples one row at a time,
        // skipping the ones the delta carries again (by id, in a set the size
        // of the delta). Each sample is offered once, whichever of the two
        // holds it, and the close of a long charge holds no sample list and
        // sorts nothing (C2 R46 step 1).
        let mut facts = crate::lifecycle::ChargeSampleFacts::default();
        let mut carried_by_delta = std::collections::HashSet::new();
        for sample in commit
            .delta
            .charge_samples
            .iter()
            .filter(|sample| sample.charge_process_id == row.id)
        {
            if carried_by_delta.insert(sample.id) {
                facts.observe(sample);
            }
        }
        fold_open_charge_samples_for_parent(
            transaction,
            &vehicle_key,
            row.id,
            &carried_by_delta,
            &mut facts,
        )?;

        let start = commit
            .delta
            .charge_start_coordinates
            .iter()
            .find(|(id, _, _)| *id == row.id);
        let fence = start.and_then(|(_, latitude, longitude)| {
            crate::lifecycle::match_geofence(*latitude, *longitude, &fences)
        });
        row.geofence = fence.map(|fence| fence.name.clone());
        // The row's continuation flag (design 2.5): the delta's when the
        // lifecycle fixed it, else the stored one; `NULL` in both (a row from
        // an older build or an import) leaves the fee rules to infer it. A v83
        // catalogue (no flag column yet) reads every stored flag as `NULL`.
        let stored_select = if flag_stored {
            "SELECT charge_json, continues_plug_in FROM materialised_charges
             WHERE vehicle_id = ?1 AND charge_id = ?2"
        } else {
            "SELECT charge_json, NULL FROM materialised_charges
             WHERE vehicle_id = ?1 AND charge_id = ?2"
        };
        let stored: Option<(String, Option<bool>)> = transaction
            .query_row(
                stored_select,
                params![vehicle_key, row.id],
                |stored| Ok((stored.get(0)?, stored.get(1)?)),
            )
            .optional()
            .map_err(StoreError::LifecycleWrite)?;
        let (stored_json, stored_continues) = match stored {
            Some((json, continues)) => (Some(json), continues),
            None => (None, None),
        };
        row.continues_plug_in = row.continues_plug_in.or(stored_continues);
        let continues = crate::lifecycle::charge_continues_plug_in_from(&row, &facts);
        let tariff = fence
            .and_then(crate::lifecycle::ChargeTariff::of_fence)
            .map(|tariff| {
                if continues {
                    tariff.waive_fee()
                } else {
                    tariff
                }
            });
        row.billing_type = tariff.map(|tariff| tariff.billing_type);
        row.cost_per_unit = tariff.and_then(|tariff| tariff.cost_per_unit);
        row.session_fee = tariff.and_then(|tariff| tariff.session_fee);

        let stored_row = stored_json
            .as_deref()
            .map(serde_json::from_str::<crate::hub_pack::ProjectionCharge>)
            .transpose()
            .map_err(StoreError::DeserializeLifecycleRow)?;
        match stored_row.filter(|stored| stored.cost.is_some()) {
            Some(stored) => {
                row.cost = stored.cost;
                row.billing_type = stored.billing_type;
                row.cost_per_unit = stored.cost_per_unit;
                row.session_fee = stored.session_fee;
            }
            None => {
                let context = crate::lifecycle::ChargeCostContext {
                    free_supercharging,
                    brand_is_tesla: facts.brand_is_tesla(),
                    span_observed: crate::lifecycle::charge_span_observed_from(&row, &facts),
                };
                row.cost = crate::lifecycle::calculate_charge_cost(
                    &row,
                    crate::lifecycle::ChargeTariff::of_charge(&row),
                    context,
                );
            }
        }

        // Only the lifecycle's own flag counts here, not a stored or inferred
        // one, and only for a row of the Hub's that has never been written.
        let idle = charge.continues_plug_in == Some(true)
            && crate::db::hub_ids::is_hub_id(row.id)
            && stored_json.is_none()
            && row.charge_energy_added == Some(0.0)
            // A lone sample can give zero used even without a power
            // reading. A gap can hide grid draw at an unchanged counter.
            && row.charge_energy_used_kwh == Some(0.0)
            && row.max_charger_power_kw == Some(0.0);
        // An unknown cost may be positive only where a unit price could apply:
        // a continuation's session fee is waived. With no start coordinates,
        // any fence's price could.
        let priced = |fence: &crate::lifecycle::GeofenceFence| {
            // A missing time rate can be supplied later. Only a stated
            // zero rate rules out a time charge at such a fence.
            match fence.cost_per_unit {
                Some(rate) => rate != 0.0,
                None => fence.billing_type == Some(crate::hub_pack::GeofenceBillingType::PerMinute),
            }
        };
        let may_cost = match row.cost {
            Some(cost) => cost != 0.0,
            None if start.is_some() => fence.is_some_and(priced),
            None => fences.iter().any(priced),
        };
        if idle
            && !may_cost
            && !facts.shows_draw()
            && !charge_has_stored_history(transaction, &vehicle_key, row.id)?
        {
            discarded.insert(row.id);
            continue;
        }

        let charge_json =
            serde_json::to_string(&row).map_err(StoreError::SerializeLifecycleRow)?;
        let json_unchanged = stored_json.as_deref() == Some(charge_json.as_str());
        if json_unchanged && (!flag_stored || stored_continues == row.continues_plug_in) {
            continue;
        }
        if !flag_stored {
            // A v83 catalogue keeps no flag; the first upgraded start adds the
            // column and later closes fill it.
            transaction
                .execute(
                    "INSERT INTO materialised_charges(vehicle_id, charge_id, car_id, charge_json)
                     VALUES (?1, ?2, ?3, ?4)
                     ON CONFLICT(vehicle_id, charge_id) DO UPDATE SET
                        car_id = excluded.car_id,
                        charge_json = excluded.charge_json",
                    params![vehicle_key, row.id, commit.car_id, charge_json],
                )
                .map_err(StoreError::LifecycleWrite)?;
        } else {
            // The flag is not part of `charge_json` (pack and physical row
            // bytes are unchanged); a known stored flag is never cleared.
            transaction
                .execute(
                "INSERT INTO materialised_charges(
                    vehicle_id, charge_id, car_id, charge_json, continues_plug_in
                ) VALUES (?1, ?2, ?3, ?4, ?5)
                ON CONFLICT(vehicle_id, charge_id) DO UPDATE SET
                    car_id = excluded.car_id,
                    charge_json = excluded.charge_json,
                    continues_plug_in = COALESCE(
                        excluded.continues_plug_in,
                        materialised_charges.continues_plug_in
                    )",
                    params![vehicle_key, row.id, commit.car_id, charge_json, row.continues_plug_in],
                )
                .map_err(StoreError::LifecycleWrite)?;
        }
        if json_unchanged {
            // Only the flag changed: no row the devices see changed.
            continue;
        }
        record_sync_mutation_in_transaction(
            transaction,
            commit.vehicle_id,
            "charge",
            row.id,
            commit.car_id,
            "upsert",
            &charge_json,
        )?;
    }
    Ok(discarded)
}

/// Whether a charge is named by a seam decision, as loser or winner (a source
/// charge can be skipped in favour of a Hub one), or has materialised samples.
/// Asked only for a row that would otherwise be discarded.
fn charge_has_stored_history(
    transaction: &Transaction<'_>,
    vehicle_key: &str,
    charge_id: i64,
) -> Result<bool, StoreError> {
    transaction
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM import_seam_links
                            WHERE vehicle_id = ?1 AND entity = 'charge'
                              AND (loser_id = ?2 OR winner_id = ?2))
                 OR EXISTS(SELECT 1 FROM materialised_charge_samples
                            WHERE vehicle_id = ?1 AND charge_id = ?2)",
            params![vehicle_key, charge_id],
            |row| row.get(0),
        )
        .map_err(StoreError::Query)
}

/// Whether the catalogue has the v84 `continues_plug_in` column. A v83 store
/// that a control command or a history import opens before its first upgraded
/// start has none yet: its rows then read the flag as `NULL`, and the fee rules
/// infer the continuation.
fn charge_flag_column_present(transaction: &Transaction<'_>) -> Result<bool, StoreError> {
    transaction
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM pragma_table_info('materialised_charges')
                            WHERE name = 'continues_plug_in')",
            [],
            |row| row.get(0),
        )
        .map_err(StoreError::Query)
}

/// The walk of the retroactive fill (C2 R50): fill every unknown cost of a Hub
/// charge whose start the one geofence rule puts in `target`, with `tariff`
/// (the target's complete and valid tariff). Returns the rows changed.
///
/// The walk takes the vehicle's charge rows by id, a bounded page at a time,
/// and checks the cheap conditions before it loads a row's samples: only a row
/// that passes them can need the continuation, span and brand checks (C2
/// R43a, C2 R44a, C2 R78 (d)), which read every stored sample, one row at a time.
pub(super) fn fill_missing_charge_costs_in_transaction(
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
