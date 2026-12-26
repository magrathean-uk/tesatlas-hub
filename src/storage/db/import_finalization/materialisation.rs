// SPDX-License-Identifier: AGPL-3.0-only

// The imported lifecycle materialisation an import finalisation reconciles.

#[derive(Clone, Copy)]
pub(crate) struct DirectImportMaterialisation<'a> {
    pub(crate) car: &'a ProjectionCar,
    pub(crate) drives: &'a [ProjectionDrive],
    pub(crate) charges: Option<&'a [crate::hub_pack::ProjectionCharge]>,
    pub(crate) standalone_history: Option<&'a crate::source_db_stage::SourceDbStage>,
    pub(crate) charge_sample_stage: Option<&'a crate::source_db_stage::SourceDbStage>,
    pub(crate) sample_pack_plan: Option<&'a crate::import::source_db::seam::SeamPackPlan>,
    pub(crate) sample_stage_planned: bool,
}

#[cfg(test)]
impl<'a> DirectImportMaterialisation<'a> {
    pub(crate) fn car_and_drives(car: &'a ProjectionCar, drives: &'a [ProjectionDrive]) -> Self {
        Self {
            car,
            drives,
            charges: None,
            standalone_history: None,
            charge_sample_stage: None,
            sample_pack_plan: None,
            sample_stage_planned: false,
        }
    }
}

#[derive(Clone, Copy)]
enum ImportedProjectionRows {
    Attached,
    Durable,
}

#[derive(Clone, Copy)]
enum PriorImportedDriveRows {
    None,
    Durable,
    Legacy,
}

/// Install the direct snapshot's bounded query projection and remove only
/// rows which the prior import projection owned. Rows created solely by live
/// collection are deliberately outside that prior set and survive a reimport.
fn reconcile_imported_materialisation_in_transaction(
    transaction: &Transaction<'_>,
    vehicle_id: Uuid,
    car_id: i64,
    materialisation: DirectImportMaterialisation<'_>,
    current_rows: ImportedProjectionRows,
    prior_rows: PriorImportedDriveRows,
) -> Result<(), StoreError> {
    let car = materialisation.car;
    let drives = materialisation.drives;
    if vehicle_id.is_nil() || car_id <= 0 || car.id != car_id {
        return Err(StoreError::InvalidImportGeneration);
    }

    let vehicle_key = vehicle_id.to_string();

    let projection_rows = |entity_ordinal: u8| -> Result<Vec<(i64, i64, Vec<u8>)>, StoreError> {
        match current_rows {
            ImportedProjectionRows::Attached => {
                let mut statement = transaction
                    .prepare(concat!(
                        "SELECT entity_id, car_id, projection_sha256
                           FROM ",
                        crate::db::import_table_names::import_state_spool_alias!(),
                        ".current_rows
                          WHERE entity_ordinal = ?1
                          ORDER BY entity_id ASC"
                    ))
                    .map_err(StoreError::LineageCatalog)?;
                let rows = statement
                    .query_map(params![i64::from(entity_ordinal)], |row| {
                        Ok((row.get(0)?, row.get(1)?, row.get(2)?))
                    })
                    .map_err(StoreError::LineageCatalog)?;
                rows.collect::<Result<Vec<_>, _>>()
                    .map_err(StoreError::LineageCatalog)
            }
            ImportedProjectionRows::Durable => {
                let mut statement = transaction
                    .prepare(concat!(
                        "SELECT entity_id, car_id, projection_sha256
                           FROM ",
                        crate::db::import_table_names::import_projection_state_rows_table!(),
                        "
                          WHERE vehicle_id = ?1 AND entity_ordinal = ?2
                          ORDER BY entity_id ASC"
                    ))
                    .map_err(StoreError::LineageCatalog)?;
                let rows = statement
                    .query_map(
                        params![vehicle_key.as_str(), i64::from(entity_ordinal)],
                        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
                    )
                    .map_err(StoreError::LineageCatalog)?;
                rows.collect::<Result<Vec<_>, _>>()
                    .map_err(StoreError::LineageCatalog)
            }
        }
    };

    let car_digest =
        canonical_payload_and_digest(SourceDbProjectionStateEntity::Car, car_id, car_id, car)
            .map_err(StoreError::SourceDbProjectionState)?
            .1;
    let car_rows = projection_rows(SourceDbProjectionStateEntity::Car.ordinal())?;
    if car_rows.len() != 1
        || car_rows[0].0 != car_id
        || car_rows[0].1 != car_id
        || car_rows[0].2.as_slice() != car_digest.as_bytes().as_slice()
    {
        return Err(StoreError::LineageCatalogConflict);
    }

    let mut previous_id = 0_i64;
    for drive in drives {
        // A source id inside the Hub's range would be taken for a Hub row.
        if drive.id <= previous_id
            || drive.id >= crate::db::hub_ids::HUB_ID_BASE
            || drive.car_id != car_id
        {
            return Err(StoreError::InvalidImportGeneration);
        }
        previous_id = drive.id;
    }
    let projected_drive_rows = projection_rows(SourceDbProjectionStateEntity::Drive.ordinal())?;
    if projected_drive_rows.len() != drives.len() {
        return Err(StoreError::LineageCatalogConflict);
    }
    for ((id, projected_car_id, projected_digest), drive) in projected_drive_rows.iter().zip(drives)
    {
        let digest = canonical_payload_and_digest(
            SourceDbProjectionStateEntity::Drive,
            drive.id,
            drive.car_id,
            drive,
        )
        .map_err(StoreError::SourceDbProjectionState)?
        .1;
        if *id != drive.id
            || *projected_car_id != drive.car_id
            || projected_digest.as_slice() != digest.as_bytes().as_slice()
        {
            return Err(StoreError::LineageCatalogConflict);
        }
    }

    let prior_imported_drive_ids = match prior_rows {
        PriorImportedDriveRows::None => Vec::new(),
        PriorImportedDriveRows::Durable => {
            durable_prior_imported_drive_ids_in_transaction(transaction, &vehicle_key)?
                .into_iter()
                .collect()
        }
        PriorImportedDriveRows::Legacy => {
            let mut statement = transaction
                .prepare(concat!(
                    "SELECT entity_id
                       FROM ",
                    crate::db::import_table_names::import_projection_rows_table!(),
                    "
                      WHERE vehicle_id = ?1 AND entity = 'drive'
                      ORDER BY entity_id ASC"
                ))
                .map_err(StoreError::LineageCatalog)?;
            let rows = statement
                .query_map(params![vehicle_key.as_str()], |row| row.get(0))
                .map_err(StoreError::LineageCatalog)?;
            rows.collect::<Result<Vec<i64>, _>>()
                .map_err(StoreError::LineageCatalog)?
        }
    };
    let prior_imported_drive_ids = prior_imported_drive_ids.into_iter().collect::<HashSet<_>>();

    let car_json = serde_json::to_string(car).map_err(StoreError::SerializeLifecycleRow)?;
    transaction
        .execute(
            "INSERT INTO materialised_cars(vehicle_id, car_id, car_json)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(vehicle_id) DO UPDATE SET
                car_id = excluded.car_id,
                car_json = excluded.car_json
             WHERE materialised_cars.car_id IS NOT excluded.car_id
                OR materialised_cars.car_json IS NOT excluded.car_json",
            params![vehicle_key.as_str(), car_id, car_json],
        )
        .map_err(StoreError::LifecycleWrite)?;

    // Ownership is the id range, not the prior inventory or a digest: the
    // seam plan decides which side keeps each drive and position, and writes
    // its losers to `import_seam_links` with tombstones for the Hub's.
    apply_import_seam_to_drives_in_transaction(
        transaction,
        vehicle_id,
        drives,
        &prior_imported_drive_ids,
    )?;
    transaction
        .execute_batch(
            "CREATE TEMP TABLE IF NOT EXISTS import_listed_standalone (id INTEGER PRIMARY KEY);
             DELETE FROM temp.import_listed_standalone; INSERT INTO temp.import_listed_standalone VALUES (0);",
        )
        .map_err(StoreError::LifecycleWrite)?;
    if let Some(stage) = materialisation.standalone_history {
        let coverage = import_seam_coverage_in_transaction(transaction, &vehicle_key)?;
        let stage_error = |error: crate::source_db_stage::SourceDbStageError| {
            StoreError::SourceDbStage(error.to_string())
        };
        let expected = stage.stats().map_err(stage_error)?.row_count;
        let mut visited = 0_u64;
        let mut after = 0;
        loop {
            let page = stage
                .page::<crate::source_db_projection::SourceDbPosition>(
                    crate::source_db_stage::SourceDbStageTable::Positions,
                    after,
                    512,
                )
                .map_err(stage_error)?;
            for row in &page.rows {
                if row.source_id <= after || row.source_id != row.value.id {
                    return Err(StoreError::InvalidImportGeneration);
                }
                after = row.source_id;
                visited += 1;
            }
            materialise_standalone_positions(
                transaction,
                &vehicle_key,
                car_id,
                &coverage,
                page.rows.iter().map(|row| &row.value),
            )?;
            if page.next_after_id.is_none() {
                break;
            }
        }
        if visited != expected {
            return Err(StoreError::InvalidImportGeneration);
        }
    }
    // This import reconciles the whole read model: its committed checkpoint
    // is the next refresh's basis again (H6 P2).
    supersede_history_refresh_view_in(transaction, &vehicle_key)
}

enum ImportedChargeSamples<'a> {
    Reconcile(Option<&'a crate::source_db_stage::SourceDbStage>),
    Unchanged,
}

/// Compare the exact, planned rows in source ID order before taking the
/// catalogue writer. Return the first revision outside the read snapshot
/// when the rows match, so promotion can check for intervening mutations.
fn match_imported_charge_samples(
    connection: &Connection,
    vehicle_id: Uuid,
    stage: &crate::source_db_stage::SourceDbStage,
    pack_plan: Option<&crate::import::source_db::seam::SeamPackPlan>,
    stage_planned: bool,
) -> Result<Option<i64>, StoreError> {
    use crate::db::hub_ids::HUB_ID_BASE;

    let snapshot = connection
        .unchecked_transaction()
        .map_err(StoreError::Begin)?;
    let vehicle_key = vehicle_id.to_string();
    let next_revision: i64 = snapshot
        .query_row(
            "SELECT COALESCE(
                (SELECT next_revision FROM sync_mutation_sequences WHERE vehicle_id = ?1), 1)",
            [vehicle_key.as_str()],
            |row| row.get(0),
        )
        .map_err(StoreError::Query)?;
    let mut statement = snapshot
        .prepare(
            "SELECT sample_id, charge_id, sample_json FROM materialised_charge_samples
             WHERE vehicle_id = ?1 AND sample_id < ?2 ORDER BY sample_id",
        )
        .map_err(StoreError::Query)?;
    let mut rows = statement
        .query(params![vehicle_key, HUB_ID_BASE])
        .map_err(StoreError::Query)?;
    let all_match = visit_imported_charge_samples(stage, pack_plan, stage_planned, |sample| {
        let Some(row) = rows.next().map_err(StoreError::Query)? else {
            return Ok(false);
        };
        let id: i64 = row.get(0).map_err(StoreError::Query)?;
        let charge_id: i64 = row.get(1).map_err(StoreError::Query)?;
        let json: String = row.get(2).map_err(StoreError::Query)?;
        let expected = serde_json::to_string(&sample).map_err(StoreError::SerializeLifecycleRow)?;
        Ok(id == sample.id && charge_id == sample.charge_process_id && json == expected)
    })?;
    let matches = all_match && rows.next().map_err(StoreError::Query)?.is_none();
    Ok(matches.then_some(next_revision))
}

fn source_charge_samples_changed_since(
    transaction: &Transaction<'_>,
    vehicle_id: Uuid,
    revision: i64,
) -> Result<bool, StoreError> {
    use crate::db::hub_ids::HUB_ID_BASE;

    transaction
        .query_row(
            "SELECT EXISTS(
                SELECT 1 FROM sync_mutations WHERE vehicle_id = ?1 AND revision >= ?2
                  AND entity = 'charge_sample' AND entity_id < ?3
            )",
            params![vehicle_id.to_string(), revision, HUB_ID_BASE],
            |row| row.get(0),
        )
        .map_err(StoreError::Query)
}

/// Visit the planned source samples until they are exhausted or the caller
/// returns false. Hub samples in a planned physical stage stay in the read
/// model under their existing IDs.
fn visit_imported_charge_samples(
    stage: &crate::source_db_stage::SourceDbStage,
    pack_plan: Option<&crate::import::source_db::seam::SeamPackPlan>,
    stage_planned: bool,
    mut visit: impl FnMut(crate::hub_pack::ProjectionChargeSample) -> Result<bool, StoreError>,
) -> Result<bool, StoreError> {
    use crate::db::hub_ids::is_hub_id;
    use crate::import::source_db::seam::{ChildRow, PackedChild};

    let mut after_id = 0_i64;
    loop {
        let page = stage
            .charge_samples_page::<crate::source_db_projection::SourceDbChargePhysicalV2_2>(
                after_id, 512,
            )
            .map_err(|error| StoreError::SourceDbStage(error.to_string()))?;
        for row in page.rows {
            if row.source_id <= after_id
                || i64::from(row.value.id) != row.source_id
                || row.value.charging_process_id <= 0
            {
                return Err(StoreError::InvalidImportGeneration);
            }
            after_id = row.source_id;
            if is_hub_id(row.source_id) {
                continue;
            }
            let mut sample =
                crate::source_db_projection::project_physical_charge_sample_v2_2(&row.value);
            if let Some(plan) = pack_plan.filter(|_| !stage_planned) {
                match plan.charge_sample(ChildRow {
                    id: sample.id,
                    at_ms: sample.timestamp_ms,
                    parent: Some(sample.charge_process_id),
                }) {
                    PackedChild::Skip => continue,
                    PackedChild::Keep { parent } => {
                        sample.charge_process_id = parent.unwrap_or(sample.charge_process_id);
                    }
                }
            }
            if !visit(sample)? {
                return Ok(false);
            }
        }
        match page.next_after_id {
            Some(next) => after_id = next,
            None => return Ok(true),
        }
    }
}

/// Reconcile the source charge history copied into the public HTTP read
/// model. Summaries are already bounded in the direct capture; samples page
/// from the sealed source stage so a long history never enters memory at
/// once. When a seam was planned, only source sessions the packs retain are
/// written and source samples follow the same instant and parent rules.
fn reconcile_imported_charge_history_in_transaction(
    transaction: &Transaction<'_>,
    vehicle_id: Uuid,
    car_id: i64,
    charges: &[crate::hub_pack::ProjectionCharge],
    samples: ImportedChargeSamples<'_>,
    seam: Option<&crate::import::source_db::seam::SeamPlan>,
    sample_pack_plan: Option<&crate::import::source_db::seam::SeamPackPlan>,
    sample_stage_planned: bool,
    current_rows: ImportedProjectionRows,
) -> Result<(), StoreError> {
    use crate::db::hub_ids::{HUB_ID_BASE, is_hub_id};
    use crate::import::source_db::seam::PackedSession;

    if vehicle_id.is_nil() || car_id <= 0 {
        return Err(StoreError::InvalidImportGeneration);
    }
    let vehicle_key = vehicle_id.to_string();
    let kept_by_hub =
        |id| seam.is_some_and(|plan| plan.charges.hub_kept.binary_search(&id).is_ok());
    let retained_charge =
        |id| kept_by_hub(id) || sample_pack_plan.is_some_and(|plan| plan.retains_charge(id));
    transaction
        .execute_batch(
            "CREATE TEMP TABLE IF NOT EXISTS import_kept_charge_ids (id INTEGER PRIMARY KEY);
         DELETE FROM import_kept_charge_ids;",
        )
        .map_err(StoreError::LifecycleWrite)?;
    {
        let mut query = transaction.prepare(
            "SELECT charge_id FROM materialised_charges WHERE vehicle_id = ?1 AND charge_id < ?2",
        ).map_err(StoreError::LifecycleWrite)?;
        let ids = query
            .query_map(params![vehicle_key.as_str(), HUB_ID_BASE], |row| {
                row.get::<_, i64>(0)
            })
            .map_err(StoreError::LifecycleWrite)?;
        for id in ids {
            let id = id.map_err(StoreError::LifecycleWrite)?;
            if retained_charge(id) {
                transaction
                    .execute("INSERT INTO import_kept_charge_ids VALUES (?1)", [id])
                    .map_err(StoreError::LifecycleWrite)?;
            }
        }
    }

    // A replacement may remove source rows while keeping Hub-range rows.
    // The attached capture owns the complete current set; use it for a
    // bounded SQL anti-join instead of building another history-sized set.
    let delete_missing = |table: &str, id_column: &str, ordinal: u8| {
        let retained = if table == "materialised_charges" {
            "AND charge_id NOT IN (SELECT id FROM import_kept_charge_ids)"
        } else {
            ""
        };
        let sql = match current_rows {
            ImportedProjectionRows::Attached => format!(
                "DELETE FROM {table} WHERE vehicle_id = ?1 AND {id_column} < ?2
                 {retained}
                 AND NOT EXISTS(
                    SELECT 1 FROM {alias}.current_rows AS current
                     WHERE current.entity_ordinal = ?3 AND current.entity_id = {table}.{id_column}
                 )",
                alias = crate::db::import_table_names::import_state_spool_alias!(),
            ),
            ImportedProjectionRows::Durable => format!(
                "DELETE FROM {table} WHERE vehicle_id = ?1 AND {id_column} < ?2
                 {retained}
                 AND NOT EXISTS(
                    SELECT 1 FROM {rows} AS current
                     WHERE current.vehicle_id = ?1 AND current.entity_ordinal = ?3
                       AND current.entity_id = {table}.{id_column}
                 )",
                rows = crate::db::import_table_names::import_projection_state_rows_table!(),
            ),
        };
        transaction
            .execute(
                &sql,
                params![vehicle_key.as_str(), HUB_ID_BASE, i64::from(ordinal)],
            )
            .map_err(StoreError::LifecycleWrite)
    };
    delete_missing(
        "materialised_charges",
        "charge_id",
        SourceDbProjectionStateEntity::Charge.ordinal(),
    )?;
    let imported_charge = |id: i64| {
        seam.map_or_else(
            || {
                sample_pack_plan
                    .is_none_or(|plan| matches!(plan.charge(id), Some(PackedSession::Keep { .. })))
            },
            |plan| plan.charges.imported.binary_search(&id).is_ok(),
        )
    };
    let mut priced_charge = transaction
        .prepare_cached(
            "SELECT charge_json, owner_cost_set FROM materialised_charges
             WHERE vehicle_id = ?1 AND charge_id = ?2 AND owner_cost_set IN (1, 2)",
        )
        .map_err(StoreError::Query)?;
    let mut previous_id = 0_i64;
    for charge in charges {
        if charge.id <= previous_id
            || is_hub_id(charge.id)
            || charge.id <= 0
            || charge.car_id != car_id
        {
            return Err(StoreError::InvalidImportGeneration);
        }
        previous_id = charge.id;
        if !imported_charge(charge.id) {
            if retained_charge(charge.id) {
                continue;
            }
            transaction
                .execute(
                    "DELETE FROM materialised_charges
                      WHERE vehicle_id = ?1 AND charge_id = ?2 AND charge_id < ?3",
                    params![vehicle_key.as_str(), charge.id, HUB_ID_BASE],
                )
                .map_err(StoreError::LifecycleWrite)?;
            continue;
        }
        let bounds = seam.and_then(|plan| {
            let widened = &plan.charges.widened;
            let index = widened
                .binary_search_by_key(&charge.id, |bounds| bounds.id)
                .ok()?;
            Some((widened[index].start_ms, widened[index].end_ms))
        });
        let bounds =
            bounds.or_else(
                || match sample_pack_plan.and_then(|plan| plan.charge(charge.id)) {
                    Some(PackedSession::Keep { bounds }) => bounds,
                    _ => None,
                },
            );
        let mut planned = planned_import_charge(charge, bounds);
        let stored: Option<(String, i64)> = priced_charge
            .query_row(params![vehicle_key.as_str(), planned.id], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })
            .optional()
            .map_err(StoreError::Query)?;
        let price_marker = match stored {
            Some((json, marker)) => apply_import_charge_price(&mut planned, &json, marker)?,
            None => 0,
        };
        let json = serde_json::to_string(&planned).map_err(StoreError::SerializeLifecycleRow)?;
        transaction
            .execute(
                "INSERT INTO materialised_charges(vehicle_id, charge_id, car_id, charge_json, owner_cost_set)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(vehicle_id, charge_id) DO UPDATE SET
                    car_id = excluded.car_id, charge_json = excluded.charge_json,
                    owner_cost_set = excluded.owner_cost_set
                 WHERE materialised_charges.car_id IS NOT excluded.car_id
                    OR materialised_charges.charge_json IS NOT excluded.charge_json
                    OR materialised_charges.owner_cost_set IS NOT excluded.owner_cost_set",
                params![vehicle_key.as_str(), planned.id, planned.car_id, json, price_marker],
            )
            .map_err(StoreError::LifecycleWrite)?;
    }

    let ImportedChargeSamples::Reconcile(sample_stage) = samples else {
        return Ok(());
    };
    let Some(stage) = sample_stage else {
        delete_missing(
            "materialised_charge_samples",
            "sample_id",
            SourceDbProjectionStateEntity::ChargeSample.ordinal(),
        )?;
        return Ok(());
    };
    transaction
        .execute_batch(
            "CREATE TEMP TABLE IF NOT EXISTS import_seen_charge_samples (id INTEGER PRIMARY KEY);
             DELETE FROM import_seen_charge_samples;",
        )
        .map_err(StoreError::LifecycleWrite)?;
    visit_imported_charge_samples(stage, sample_pack_plan, sample_stage_planned, |sample| {
        if seam.is_some()
            && !imported_charge(sample.charge_process_id)
            && !kept_by_hub(sample.charge_process_id)
        {
            return Err(StoreError::InvalidImportGeneration);
        }
        transaction
            .execute("INSERT INTO import_seen_charge_samples VALUES (?1)", [sample.id])
            .map_err(StoreError::LifecycleWrite)?;
        let json = serde_json::to_string(&sample).map_err(StoreError::SerializeLifecycleRow)?;
        transaction
            .execute(
                "INSERT INTO materialised_charge_samples(vehicle_id, sample_id, charge_id, sample_json)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(vehicle_id, sample_id) DO UPDATE SET
                    charge_id = excluded.charge_id, sample_json = excluded.sample_json
                 WHERE materialised_charge_samples.charge_id IS NOT excluded.charge_id
                    OR materialised_charge_samples.sample_json IS NOT excluded.sample_json",
                params![vehicle_key.as_str(), sample.id, sample.charge_process_id, json],
            )
            .map_err(StoreError::LifecycleWrite)?;
        Ok(true)
    })?;
    transaction
        .execute(
            "DELETE FROM materialised_charge_samples
             WHERE vehicle_id = ?1 AND sample_id < ?2
               AND sample_id NOT IN (SELECT id FROM import_seen_charge_samples)",
            params![vehicle_key.as_str(), HUB_ID_BASE],
        )
        .map_err(StoreError::LifecycleWrite)?;
    Ok(())
}

#[cfg(test)]
#[test]
fn charge_review_seam_indexes_kept_charges_and_widened_bounds() {
    use crate::db::hub_ids::HUB_ID_BASE;
    use crate::hub_pack::{ProjectionCharge, ProjectionFixedNumericV2_2};
    use crate::import::source_db::seam::{Bounds, SeamPlan};
    use crate::source_db_stage::{SourceDbStage, SourceDbStageLimits, SourceDbStageTable};
    use rustix::time::{ClockId, clock_gettime};
    use std::time::Duration;

    let root = crate::private_tempdir().unwrap();
    let store = HubStore::initialize(root.path()).unwrap();
    let source = store
        .register_source(
            &SourceDescriptor::new(IMPORT_SOURCE_KIND, "charge-index"),
            1,
        )
        .unwrap();
    let vehicle = store
        .register_vehicle(&VehicleDescriptor::new(source.source_id, "car"), 1)
        .unwrap()
        .vehicle_id;
    let mut connection = store.open().unwrap();
    let vehicle_key = vehicle.to_string();
    let mut stage = SourceDbStage::create_physical_v3(
        root.path(),
        SourceDbStageLimits {
            max_rows: 16_384,
            max_stage_bytes: 64 * 1024 * 1024,
            minimum_free_bytes: 0,
        },
    )
    .unwrap();
    let mut seam = SeamPlan::default();
    let retained = HUB_ID_BASE + 524_287;
    seam.charges.hub_kept = (HUB_ID_BASE..=retained).collect();
    seam.charges.imported = (500_001..=504_096).collect();
    // Put the sampled winners and imported bounds late in the sorted lists.
    seam.charges.widened = (1..=524_288)
        .map(|id| Bounds {
            id,
            start_ms: 500,
            end_ms: Some(2_500),
        })
        .collect();
    let charge: ProjectionCharge = serde_json::from_value(serde_json::json!({
        "id": 1, "car_id": 1, "start_date_ms": 1_000, "end_date_ms": 2_000,
    }))
    .unwrap();
    let mut imported = Vec::new();
    for id in &seam.charges.imported {
        let mut charge = charge.clone();
        charge.id = *id;
        imported.push(charge);
    }
    let numeric = ProjectionFixedNumericV2_2::Finite(0);
    for ids in (1_i64..=16_384).collect::<Vec<_>>().chunks(512) {
        stage.insert_page(SourceDbStageTable::Charges, ids.iter().map(|&id| (id, serde_json::json!({
            "id": id, "charging_process_id": retained, "date_pg_us": 0,
            "charge_energy_added_e2": numeric, "charger_power": 0, "ideal_battery_range_km_e2": numeric,
        })))).unwrap();
    }
    stage.seal().unwrap();
    let transaction = connection.transaction().unwrap();
    // Measure the reconciliation thread independently of parallel tests.
    let cpu_time = || {
        let now = clock_gettime(ClockId::ThreadCPUTime);
        Duration::new(
            now.tv_sec.try_into().unwrap(),
            now.tv_nsec.try_into().unwrap(),
        )
    };
    let began = cpu_time();
    reconcile_imported_charge_history_in_transaction(
        &transaction,
        vehicle,
        1,
        &imported,
        ImportedChargeSamples::Reconcile(Some(&stage)),
        Some(&seam),
        None,
        true,
        ImportedProjectionRows::Durable,
    )
    .unwrap();
    let elapsed = cpu_time() - began;
    assert!(
        elapsed < Duration::from_secs(30),
        "indexed charge reconciliation used {elapsed:?} CPU time"
    );
    let (start, samples): (i64, i64) = transaction.query_row(
        "SELECT json_extract(charge_json, '$.start_date_ms'),
                (SELECT COUNT(*) FROM materialised_charge_samples WHERE vehicle_id = ?1 AND charge_id = ?2)
           FROM materialised_charges WHERE vehicle_id = ?1 AND charge_id = 504096",
        params![vehicle_key, retained], |row| Ok((row.get(0)?, row.get(1)?)),
    ).unwrap();
    assert_eq!((start, samples), (500, 16_384));
}
