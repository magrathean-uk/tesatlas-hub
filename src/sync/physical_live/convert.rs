// SPDX-License-Identifier: AGPL-3.0-only

//! Lineage rows (what the read model keeps and `SyncMutation` carries) to
//! exact physical rows.
//!
//! Only closed drives and charges are converted: the collector produces no
//! mutation for an open drive, so a live root is always closed. Address ids
//! come from the head's id space (seeded when the head activates) and extend
//! it; geofences are owner-defined, so a label that names no seeded geofence
//! leaves the id empty. A live charge has no position id in the read model:
//! it gets one stationary position at the charge's start, numbered from
//! `SYNTH_POSITION_ID_BASE` so it can never collide with a collector id.
//! Nothing here reads the clock: a replay converts to identical bytes.

use std::collections::BTreeMap;

use super::{
    row::{LiveRow, RowBuilder, pg_us},
    store::LiveStoreError,
};
use crate::hub_pack::{
    ProjectionCar, ProjectionCarSettings, ProjectionCharge, ProjectionChargeSample, ProjectionDrive,
    ProjectionPosition, ProjectionState, ProjectionUpdate,
};

/// First id given to a synthesised stationary position. The collector's own
/// ids are small and ascending; this range is above anything it will reach.
pub(crate) const SYNTH_POSITION_ID_BASE: i64 = 2_000_000_000;

fn rounded(value: Option<f64>) -> Result<Option<i64>, LiveStoreError> {
    match value {
        None => Ok(None),
        Some(value) if value.is_finite() && value.abs() < 9.0e15 => Ok(Some(value.round() as i64)),
        Some(_) => Err(LiveStoreError::Value("a number is not finite")),
    }
}

/// Address and geofence id spaces and the stationary-position counter.
#[derive(Debug, Clone)]
pub(crate) struct ConvertContext {
    pub addresses: BTreeMap<String, i64>,
    pub geofences: BTreeMap<String, i64>,
    pub next_address_id: i64,
    pub next_synth_position_id: i64,
    /// Rows created by conversion (new addresses), for the caller to store.
    pub created: Vec<LiveRow>,
}

impl ConvertContext {
    /// The address a label names, creating its row on first use. `at_pg_us`
    /// stamps a new row so conversion stays a pure function of its input.
    pub(crate) fn address_for(
        &mut self,
        label: Option<&str>,
        latitude: Option<f64>,
        longitude: Option<f64>,
        at_pg_us: i64,
    ) -> Result<Option<i64>, LiveStoreError> {
        let Some(label) = label.filter(|label| !label.is_empty()) else {
            return Ok(None);
        };
        if let Some(id) = self.addresses.get(label) {
            return Ok(Some(*id));
        }
        let id = self.next_address_id;
        if id > 2_147_483_647 {
            return Err(LiveStoreError::Value("the address id space is exhausted"));
        }
        let mut row = RowBuilder::new("addresses", id);
        row.text("display_name", Some(label));
        row.fixed("latitude_e6", "latitude_e6_is_nan", latitude, 1e6)?;
        row.fixed("longitude_e6", "longitude_e6_is_nan", longitude, 1e6)?;
        row.int("inserted_at_pg_us", Some(at_pg_us));
        row.int("updated_at_pg_us", Some(at_pg_us));
        self.created.push(row.finish()?);
        self.addresses.insert(label.to_owned(), id);
        self.next_address_id += 1;
        Ok(Some(id))
    }

    pub(crate) fn geofence_for(&self, name: Option<&str>) -> Option<i64> {
        name.and_then(|name| self.geofences.get(name)).copied()
    }
}

/// The recorder's exact rows of a few sessions as typed live rows: written
/// with a full pack's schema and inserts and read back as a pack is read, so
/// each row is byte for byte the row a full publication carries.
pub(crate) fn exact_session_rows(
    sessions: &crate::source_db_reader::LiveSessionRows,
) -> Result<Vec<LiveRow>, LiveStoreError> {
    let rows = crate::hub_pack::PhysicalSessionRowsV2_2 {
        drives: sessions.drives.iter().cloned().map(Into::into).collect(),
        positions: sessions.positions.iter().cloned().map(Into::into).collect(),
        charging_processes: sessions.charging_processes.iter().cloned().map(Into::into).collect(),
        charges: sessions.charges.iter().cloned().map(Into::into).collect(),
        addresses: sessions.addresses.iter().cloned().map(Into::into).collect(),
        geofences: sessions.geofences.iter().cloned().map(Into::into).collect(),
    };
    let connection = rusqlite::Connection::open_in_memory()?;
    crate::hub_pack::write_physical_session_rows_v2_2(&connection, &rows)
        .map_err(|error| LiveStoreError::Pack(error.to_string()))?;
    let mut out = Vec::new();
    for table in ["addresses", "geofences", "drives", "positions", "charging_processes", "charges"] {
        out.extend(super::store::read_table(&connection, table)?);
    }
    Ok(out)
}

pub(crate) fn position_row(position: &ProjectionPosition) -> Result<LiveRow, LiveStoreError> {
    let mut row = RowBuilder::new("positions", position.id);
    row.int32("car_id", Some(position.car_id))?;
    row.int32("drive_id", position.drive_id)?;
    row.int("date_pg_us", Some(pg_us(position.date_ms)?));
    row.fixed("latitude_e6", "latitude_e6_is_nan", Some(position.latitude), 1e6)?;
    row.fixed("longitude_e6", "longitude_e6_is_nan", Some(position.longitude), 1e6)?;
    row.small("elevation", position.elevation)?;
    row.small("speed", position.speed)?;
    row.small("power", rounded(position.power)?)?;
    row.float_bits("odometer_f64_be", position.odometer);
    row.fixed("ideal_battery_range_km_e2", "ideal_battery_range_km_e2_is_nan", position.ideal_battery_range_km, 100.0)?;
    row.fixed("est_battery_range_km_e2", "est_battery_range_km_e2_is_nan", position.est_battery_range_km, 100.0)?;
    row.fixed("rated_battery_range_km_e2", "rated_battery_range_km_e2_is_nan", position.rated_battery_range_km, 100.0)?;
    row.small("battery_level", position.battery_level)?;
    row.small("usable_battery_level", position.usable_battery_level)?;
    row.boolean("battery_heater", position.battery_heater);
    row.boolean("battery_heater_on", position.battery_heater_on);
    row.boolean("battery_heater_no_power", position.battery_heater_no_power);
    row.fixed("outside_temp_e1", "outside_temp_e1_is_nan", position.outside_temp, 10.0)?;
    row.fixed("inside_temp_e1", "inside_temp_e1_is_nan", position.inside_temp, 10.0)?;
    row.int32("fan_status", position.fan_status)?;
    row.fixed("driver_temp_setting_e1", "driver_temp_setting_e1_is_nan", position.driver_temp_setting, 10.0)?;
    row.fixed("passenger_temp_setting_e1", "passenger_temp_setting_e1_is_nan", position.passenger_temp_setting, 10.0)?;
    row.boolean("is_climate_on", position.is_climate_on);
    row.boolean("is_rear_defroster_on", position.is_rear_defroster_on);
    row.boolean("is_front_defroster_on", position.is_front_defroster_on);
    row.fixed("tpms_pressure_fl_e1", "tpms_pressure_fl_e1_is_nan", position.tpms_pressure_fl, 10.0)?;
    row.fixed("tpms_pressure_fr_e1", "tpms_pressure_fr_e1_is_nan", position.tpms_pressure_fr, 10.0)?;
    row.fixed("tpms_pressure_rl_e1", "tpms_pressure_rl_e1_is_nan", position.tpms_pressure_rl, 10.0)?;
    row.fixed("tpms_pressure_rr_e1", "tpms_pressure_rr_e1_is_nan", position.tpms_pressure_rr, 10.0)?;
    row.finish()
}

fn odometer(row: Option<&LiveRow>) -> Option<Vec<u8>> {
    match row?.column("odometer_f64_be")? {
        super::row::LiveValue::Blob(bytes) => Some(bytes.clone()),
        _ => None,
    }
}

/// The columns a drive derives from its positions: where it starts and ends
/// and the odometer at each end.
fn set_drive_ends(row: &mut RowBuilder, first: Option<&LiveRow>, last: Option<&LiveRow>) -> Result<(), LiveStoreError> {
    row.int32("start_position_id", first.map(|row| row.id))?;
    row.int32("end_position_id", last.map(|row| row.id))?;
    match odometer(first) {
        Some(bytes) => row.cells_blob("start_km_f64_be", bytes),
        None => row.int("start_km_f64_be", None),
    };
    match odometer(last) {
        Some(bytes) => row.cells_blob("end_km_f64_be", bytes),
        None => row.int("end_km_f64_be", None),
    };
    Ok(())
}

/// A live drive whose positions changed after it was converted keeps every
/// other column; only what it derives from its positions is recomputed.
pub(crate) fn repatch_drive(
    existing: &LiveRow,
    first: Option<&LiveRow>,
    last: Option<&LiveRow>,
) -> Result<LiveRow, LiveStoreError> {
    let mut row = RowBuilder::from_existing(existing)?;
    set_drive_ends(&mut row, first, last)?;
    row.finish()
}

/// A closed drive. `first` and `last` are its earliest and latest position
/// rows (by date, then id): they give the start and end position ids and the
/// odometer at each end.
pub(crate) fn drive_row(
    drive: &ProjectionDrive,
    first: Option<&LiveRow>,
    last: Option<&LiveRow>,
    context: &mut ConvertContext,
) -> Result<LiveRow, LiveStoreError> {
    let start = pg_us(drive.start_date_ms)?;
    let end = pg_us(drive.end_date_ms)?;
    let start_address = context.address_for(drive.start_address.as_deref(), drive.start_latitude, drive.start_longitude, end)?;
    let end_address = context.address_for(drive.end_address.as_deref(), drive.end_latitude, drive.end_longitude, end)?;
    let mut row = RowBuilder::new("drives", drive.id);
    row.int32("car_id", Some(drive.car_id))?;
    row.int("start_date_pg_us", Some(start));
    row.int("end_date_pg_us", Some(end));
    set_drive_ends(&mut row, first, last)?;
    row.int32("start_address_id", start_address)?;
    row.int32("end_address_id", end_address)?;
    row.int32("start_geofence_id", context.geofence_for(drive.start_geofence.as_deref()))?;
    row.int32("end_geofence_id", context.geofence_for(drive.end_geofence.as_deref()))?;
    row.fixed("outside_temp_avg_e1", "outside_temp_avg_e1_is_nan", drive.outside_temp_avg, 10.0)?;
    row.fixed("inside_temp_avg_e1", "inside_temp_avg_e1_is_nan", drive.inside_temp_avg, 10.0)?;
    row.small("speed_max", drive.speed_max)?;
    row.small("power_max", rounded(drive.power_max)?)?;
    row.small("power_min", rounded(drive.power_min)?)?;
    row.fixed("start_ideal_range_km_e2", "start_ideal_range_km_e2_is_nan", drive.start_ideal_range_km, 100.0)?;
    row.fixed("end_ideal_range_km_e2", "end_ideal_range_km_e2_is_nan", drive.end_ideal_range_km, 100.0)?;
    row.fixed("start_rated_range_km_e2", "start_rated_range_km_e2_is_nan", drive.start_rated_range_km, 100.0)?;
    row.fixed("end_rated_range_km_e2", "end_rated_range_km_e2_is_nan", drive.end_rated_range_km, 100.0)?;
    row.float_bits("distance_f64_be", drive.distance_km);
    row.small("duration_min", drive.duration_min)?;
    row.small("ascent", drive.ascent)?;
    row.small("descent", drive.descent)?;
    row.finish()
}

/// A closed charging process and, when `existing_position_id` is none, the
/// stationary position it needs (the process's position id is NOT NULL).
pub(crate) fn charge_rows(
    charge: &ProjectionCharge,
    existing_position_id: Option<i64>,
    context: &mut ConvertContext,
) -> Result<Vec<LiveRow>, LiveStoreError> {
    let start = pg_us(charge.start_date_ms)?;
    let end = charge.end_date_ms.map(pg_us).transpose()?;
    let mut rows = Vec::with_capacity(2);
    let position_id = match existing_position_id {
        Some(id) => id,
        None => {
            let id = context.next_synth_position_id;
            if id > 2_147_483_647 {
                return Err(LiveStoreError::Value("the stationary position id space is exhausted"));
            }
            context.next_synth_position_id += 1;
            let mut position = RowBuilder::new("positions", id);
            position.int32("car_id", Some(charge.car_id))?;
            position.int("date_pg_us", Some(start));
            position.fixed("latitude_e6", "latitude_e6_is_nan", charge.start_latitude, 1e6)?;
            position.fixed("longitude_e6", "longitude_e6_is_nan", charge.start_longitude, 1e6)?;
            position.small("battery_level", charge.start_battery_level)?;
            rows.push(position.finish()?);
            id
        }
    };
    let address = context.address_for(charge.address.as_deref(), charge.start_latitude, charge.start_longitude, end.unwrap_or(start))?;
    let mut row = RowBuilder::new("charging_processes", charge.id);
    row.int32("car_id", Some(charge.car_id))?;
    row.int32("position_id", Some(position_id))?;
    row.int32("address_id", address)?;
    row.int32("geofence_id", context.geofence_for(charge.geofence.as_deref()))?;
    row.int("start_date_pg_us", Some(start));
    row.int("end_date_pg_us", end);
    row.fixed("charge_energy_added_e2", "charge_energy_added_e2_is_nan", charge.charge_energy_added, 100.0)?;
    row.fixed("charge_energy_used_e2", "charge_energy_used_e2_is_nan", charge.charge_energy_used_kwh, 100.0)?;
    row.fixed("start_ideal_range_km_e2", "start_ideal_range_km_e2_is_nan", charge.start_ideal_range_km, 100.0)?;
    row.fixed("end_ideal_range_km_e2", "end_ideal_range_km_e2_is_nan", charge.end_ideal_range_km, 100.0)?;
    row.fixed("start_rated_range_km_e2", "start_rated_range_km_e2_is_nan", charge.start_rated_range_km, 100.0)?;
    row.fixed("end_rated_range_km_e2", "end_rated_range_km_e2_is_nan", charge.end_rated_range_km, 100.0)?;
    row.small("start_battery_level", charge.start_battery_level)?;
    row.small("end_battery_level", charge.end_battery_level)?;
    row.small("duration_min", charge.duration_min)?;
    row.fixed("outside_temp_avg_e1", "outside_temp_avg_e1_is_nan", charge.outside_temp_avg, 10.0)?;
    row.fixed("cost_e2", "cost_e2_is_nan", charge.cost, 100.0)?;
    rows.push(row.finish()?);
    Ok(rows)
}

pub(crate) fn sample_row(sample: &ProjectionChargeSample) -> Result<LiveRow, LiveStoreError> {
    let mut row = RowBuilder::new("charges", sample.id);
    row.int32("charging_process_id", Some(sample.charge_process_id))?;
    row.int("date_pg_us", Some(pg_us(sample.timestamp_ms)?));
    row.boolean("battery_heater", sample.battery_heater);
    row.boolean("battery_heater_on", sample.battery_heater_on);
    row.boolean("battery_heater_no_power", sample.battery_heater_no_power);
    row.small("battery_level", sample.battery_level)?;
    row.small("usable_battery_level", sample.usable_battery_level)?;
    row.fixed("charge_energy_added_e2", "charge_energy_added_e2_is_nan", Some(sample.charge_energy_added_kwh.unwrap_or(0.0)), 100.0)?;
    row.small("charger_actual_current", rounded(sample.charger_actual_current)?)?;
    row.small("charger_phases", sample.charger_phases)?;
    row.small("charger_pilot_current", rounded(sample.charger_pilot_current)?)?;
    row.small("charger_power", Some(rounded(sample.charger_power_kw)?.unwrap_or(0)))?;
    row.small("charger_voltage", rounded(sample.charger_voltage)?)?;
    row.text("conn_charge_cable", sample.charge_cable.as_deref());
    row.boolean("fast_charger_present", sample.fast_charger_present);
    row.text("fast_charger_brand", sample.fast_charger_brand.as_deref());
    row.text("fast_charger_type", sample.fast_charger_type.as_deref());
    row.fixed("ideal_battery_range_km_e2", "ideal_battery_range_km_e2_is_nan", Some(sample.ideal_range_km.unwrap_or(0.0)), 100.0)?;
    row.fixed("rated_battery_range_km_e2", "rated_battery_range_km_e2_is_nan", sample.rated_range_km, 100.0)?;
    row.boolean("not_enough_power_to_heat", sample.not_enough_power_to_heat);
    row.fixed("outside_temp_e1", "outside_temp_e1_is_nan", sample.outside_temp_c, 10.0)?;
    row.finish()
}

pub(crate) fn state_row(state: &ProjectionState) -> Result<LiveRow, LiveStoreError> {
    if !matches!(state.state.as_str(), "online" | "offline" | "asleep") {
        return Err(LiveStoreError::Value("a car state is not a known status"));
    }
    let mut row = RowBuilder::new("states", state.id);
    row.int32("car_id", Some(state.car_id))?;
    row.text("state", Some(&state.state));
    row.int("start_date_pg_us", Some(pg_us(state.start_date_ms)?));
    row.int("end_date_pg_us", state.end_date_ms.map(pg_us).transpose()?);
    row.finish()
}

pub(crate) fn update_row(update: &ProjectionUpdate) -> Result<LiveRow, LiveStoreError> {
    let mut row = RowBuilder::new("updates", update.id);
    row.int32("car_id", Some(update.car_id))?;
    row.int("start_date_pg_us", Some(pg_us(update.start_date_ms)?));
    row.int("end_date_pg_us", Some(pg_us(update.end_date_ms)?));
    row.text("version", Some(&update.version));
    row.finish()
}

/// A car edit over the car row the head holds: the fields the read model
/// owns change, the source's identifiers, efficiency and timestamps stay.
pub(crate) fn merge_car(existing: &LiveRow, car: &ProjectionCar) -> Result<LiveRow, LiveStoreError> {
    let mut row = RowBuilder::from_existing(existing)?;
    row.text("name", Some(&car.name));
    if !car.model.is_empty() {
        row.text("model", Some(&car.model));
    }
    if car.vin.is_some() {
        row.text("vin", car.vin.as_deref());
    }
    row.text("trim_badging", car.trim_badging.as_deref());
    row.text("marketing_name", car.marketing_name.as_deref());
    row.text("exterior_color", car.exterior_color.as_deref());
    row.text("wheel_type", car.wheel_type.as_deref());
    row.text("spoiler_type", car.spoiler_type.as_deref());
    row.finish()
}

pub(crate) fn merge_car_settings(
    existing: &LiveRow,
    settings: &ProjectionCarSettings,
) -> Result<LiveRow, LiveStoreError> {
    let mut row = RowBuilder::from_existing(existing)?;
    row.small("suspend_min", Some(settings.suspend_min))?;
    row.small("suspend_after_idle_min", Some(settings.suspend_after_idle_min))?;
    row.boolean("req_not_unlocked", Some(settings.req_not_unlocked));
    row.boolean("free_supercharging", Some(settings.free_supercharging));
    row.boolean("use_streaming_api", Some(settings.use_streaming_api));
    row.boolean("enabled", Some(settings.enabled));
    row.boolean("lfp_battery", Some(settings.lfp_battery));
    row.finish()
}
