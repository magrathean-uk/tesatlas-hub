// SPDX-License-Identifier: AGPL-3.0-only

/// Schema 2.2 requires settings and vehicle roots even on a recorder with
/// no PostgreSQL source. Keep the stored car and measured state timeline.
/// The common handback planner adds the sessions and their children.
fn open_recorder_stage(
    store: &HubStore,
    binding: &ProjectionBinding,
    scratch: &Path,
    history: &crate::db::RecorderHistory,
) -> Result<crate::source_db_stage::OwnedSourceDbStage, PhysicalPlanError> {
    use crate::hub_pack::{
        ProjectionPreferredRangeV2_2, ProjectionUnitOfLengthV2_2, ProjectionUnitOfPressureV2_2,
        ProjectionUnitOfTemperatureV2_2,
    };
    use crate::source_db_projection::{
        SourceDbCarPhysicalV2_2, SourceDbCarSettingsPhysicalV2_2, SourceDbSettingsPhysicalV2_2,
    };

    let refused = |why: &str| PhysicalPlanError::Unplannable(why.to_owned());
    let created = store
        .recorder_car_created(binding.vehicle_id)
        .map_err(|e| refused(&e.to_string()))?
        .ok_or_else(|| refused("no active recorder car"))?;
    // The schema stores root creation times at whole-second precision.
    // Session, state and sample times keep their original milliseconds.
    let created = created.div_euclid(1000) * 1000;
    let car = history.car.clone();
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
            .map_err(|_| refused("invalid suspend duration"))?,
        suspend_after_idle_min: i32::try_from(car.settings.suspend_after_idle_min)
            .map_err(|_| refused("invalid idle duration"))?,
        req_not_unlocked: car.settings.req_not_unlocked,
        free_supercharging: car.settings.free_supercharging,
        use_streaming_api: car.settings.use_streaming_api,
        enabled: car.settings.enabled,
        lfp_battery: car.settings.lfp_battery,
    };
    let row = SourceDbCarPhysicalV2_2 {
        id: i16::try_from(binding.selected_car_id)
            .map_err(|_| refused("missing physical recorder key"))?,
        eid: car.source_eid.ok_or_else(|| refused("missing provider vehicle id"))?,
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
    let stage = SourceDbStage::create_physical_v3(scratch, Default::default())?;
    let mut working = crate::source_db_stage::OwnedSourceDbStage::new(stage);
    let stage = working.stage_mut();
    stage.insert(SourceDbStageTable::GlobalSettings, settings.id, &settings)?;
    stage.insert(
        SourceDbStageTable::CarSettings,
        car_settings.id,
        &car_settings,
    )?;
    stage.insert(SourceDbStageTable::Cars, i64::from(row.id), &row)?;
    history.state_pages(|states| {
        use crate::hub_pack::ProjectionStateStatusV2_2 as Status;
        let mut page = Vec::with_capacity(states.len());
        for state in states {
            let physical = crate::source_db_projection::SourceDbStatePhysicalV2_2 {
                id: i32::try_from(state.id).map_err(|_| refused("invalid recorder state key"))?,
                car_id: row.id,
                state: match state.state.as_str() {
                    "online" => Status::Online,
                    "asleep" => Status::Asleep,
                    "offline" => Status::Offline,
                    _ => return Err(refused("unrecognised recorder state")),
                },
                start_date_pg_us: pg_us(state.start_date_ms),
                end_date_pg_us: state.end_date_ms.map(pg_us),
            };
            page.push((state.id, physical));
        }
        stage
            .insert_page(SourceDbStageTable::States, page)
            .map_err(PhysicalPlanError::Stage)
    })?;
    history.update_pages(|updates| {
        let mut page = Vec::with_capacity(updates.len());
        for update in updates {
            let physical = crate::source_db_projection::SourceDbUpdatePhysicalV2_2 {
                id: i32::try_from(update.id).map_err(|_| refused("invalid recorder update key"))?,
                car_id: row.id,
                start_date_pg_us: pg_us(update.start_date_ms),
                end_date_pg_us: Some(pg_us(update.end_date_ms)),
                version: Some(update.version),
            };
            page.push((update.id, physical));
        }
        stage
            .insert_page(SourceDbStageTable::Updates, page)
            .map_err(PhysicalPlanError::Stage)
    })?;
    stage.seal()?;
    Ok(working)
}
