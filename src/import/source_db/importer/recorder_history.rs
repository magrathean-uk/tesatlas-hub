// SPDX-License-Identifier: AGPL-3.0-only

struct RecorderRoots {
    car: crate::hub_pack::ProjectionCar,
    states: Vec<crate::hub_pack::ProjectionState>,
    updates: Vec<crate::hub_pack::ProjectionUpdate>,
}

impl RecorderRoots {
    /// Read all six domains under one SQLite snapshot. Drop the reader
    /// before writing the stage so it cannot pin the WAL during packing.
    fn read(
        store: &HubStore,
        vehicle_id: Uuid,
    ) -> Result<(Self, crate::db::ImportSeamStoredRows), StoreError> {
        let history = store.materialised_history(vehicle_id)?;
        let car = history.car.ok_or(StoreError::LineageCatalogConflict)?;
        if history.drives.iter().any(|r| r.car_id != car.id)
            || history.charges.iter().any(|r| r.car_id != car.id)
            || history.positions.iter().any(|r| r.car_id != car.id)
            || history.states.iter().any(|r| r.car_id != car.id)
            || history.updates.iter().any(|r| r.car_id != car.id)
        {
            return Err(StoreError::LineageCatalogConflict);
        }
        Ok((
            Self {
                car,
                states: history.states,
                updates: history.updates,
            },
            crate::db::ImportSeamStoredRows {
                drives: history.drives,
                positions: history.positions,
                charges: history.charges,
                charge_samples: history.charge_samples,
            },
        ))
    }
}

/// Schema 2.2 requires settings and vehicle roots even on a recorder with
/// no PostgreSQL source. Keep the stored car and measured state timeline.
/// The common handback planner adds the sessions and their children.
fn open_recorder_stage(
    store: &HubStore,
    binding: &ProjectionBinding,
    scratch: &Path,
    roots: RecorderRoots,
) -> Result<crate::source_db_stage::OwnedSourceDbStage, String> {
    use crate::hub_pack::{
        ProjectionPreferredRangeV2_2, ProjectionUnitOfLengthV2_2, ProjectionUnitOfPressureV2_2,
        ProjectionUnitOfTemperatureV2_2,
    };
    use crate::source_db_projection::{
        SourceDbCarPhysicalV2_2, SourceDbCarSettingsPhysicalV2_2, SourceDbSettingsPhysicalV2_2,
    };

    let created = store
        .recorder_car_created(binding.vehicle_id)
        .map_err(|e| e.to_string())?
        .ok_or("no active recorder car")?;
    // The schema stores root creation times at whole-second precision.
    // Session, state and sample times keep their original milliseconds.
    let created = created.div_euclid(1000) * 1000;
    let car = roots.car;
    let settings = SourceDbSettingsPhysicalV2_2 {
        id: 1,
        unit_of_length: ProjectionUnitOfLengthV2_2::Kilometers,
        unit_of_temperature: ProjectionUnitOfTemperatureV2_2::Celsius,
        unit_of_pressure: ProjectionUnitOfPressureV2_2::Bar,
        preferred_range: ProjectionPreferredRangeV2_2::Rated,
        base_url: None,
        grafana_url: None,
        language: "en".into(),
        theme_mode: "system".into(),
        inserted_at_pg_us: pg_us(created),
        updated_at_pg_us: pg_us(created),
    };
    let car_settings = SourceDbCarSettingsPhysicalV2_2 {
        id: 1,
        suspend_min: i32::try_from(car.settings.suspend_min)
            .map_err(|_| "invalid suspend duration")?,
        suspend_after_idle_min: i32::try_from(car.settings.suspend_after_idle_min)
            .map_err(|_| "invalid idle duration")?,
        req_not_unlocked: car.settings.req_not_unlocked,
        free_supercharging: car.settings.free_supercharging,
        use_streaming_api: car.settings.use_streaming_api,
        enabled: car.settings.enabled,
        lfp_battery: car.settings.lfp_battery,
    };
    let row = SourceDbCarPhysicalV2_2 {
        id: i16::try_from(binding.selected_car_id).map_err(|_| "missing physical recorder key")?,
        eid: car.source_eid.ok_or("missing provider vehicle id")?,
        // Only positive legacy VIDs carry identity. A recorder may lack one.
        vid: car.source_vid.unwrap_or_default(),
        vin: car.vin,
        name: Some(car.name),
        model: Some(car.model),
        efficiency: car.efficiency_wh_per_km.map(|value| value / 1000.0),
        trim_badging: car.trim_badging,
        marketing_name: car.marketing_name,
        exterior_color: car.exterior_color,
        wheel_type: car.wheel_type,
        spoiler_type: car.spoiler_type,
        display_priority: 1,
        inserted_at_pg_us: pg_us(created),
        updated_at_pg_us: pg_us(created),
        settings_id: car_settings.id,
    };
    let stage = SourceDbStage::create_physical_v3(scratch, Default::default())
        .map_err(|e| e.to_string())?;
    let mut working = crate::source_db_stage::OwnedSourceDbStage::new(stage);
    let stage = working.stage_mut();
    stage
        .insert(SourceDbStageTable::GlobalSettings, settings.id, &settings)
        .map_err(|e| e.to_string())?;
    stage
        .insert(
            SourceDbStageTable::CarSettings,
            car_settings.id,
            &car_settings,
        )
        .map_err(|e| e.to_string())?;
    stage
        .insert(SourceDbStageTable::Cars, i64::from(row.id), &row)
        .map_err(|e| e.to_string())?;
    for state in roots.states {
        use crate::hub_pack::ProjectionStateStatusV2_2 as Status;
        let physical = crate::source_db_projection::SourceDbStatePhysicalV2_2 {
            id: i32::try_from(state.id).map_err(|_| "invalid recorder state key")?,
            car_id: row.id,
            state: match state.state.as_str() {
                "online" => Status::Online,
                "asleep" => Status::Asleep,
                "offline" => Status::Offline,
                _ => return Err("unrecognised recorder state".into()),
            },
            start_date_pg_us: pg_us(state.start_date_ms),
            end_date_pg_us: state.end_date_ms.map(pg_us),
        };
        stage
            .insert(SourceDbStageTable::States, state.id, &physical)
            .map_err(|e| e.to_string())?;
    }
    for update in roots.updates {
        let physical = crate::source_db_projection::SourceDbUpdatePhysicalV2_2 {
            id: i32::try_from(update.id).map_err(|_| "invalid recorder update key")?,
            car_id: row.id,
            start_date_pg_us: pg_us(update.start_date_ms),
            end_date_pg_us: Some(pg_us(update.end_date_ms)),
            version: Some(update.version),
        };
        stage
            .insert(SourceDbStageTable::Updates, update.id, &physical)
            .map_err(|e| e.to_string())?;
    }
    stage.seal().map_err(|e| e.to_string())?;
    Ok(working)
}
