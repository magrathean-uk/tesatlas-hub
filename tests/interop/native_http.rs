// SPDX-License-Identifier: AGPL-3.0-only
//! Additional catalogue rows and single-use devices for the native HTTP runner.
//! Like the ordinary fixture, this exercises query responses, not import or Sync.
use super::*;
use rusqlite::{Transaction, params};
use tesatlas_hub::hub_pack::{ProjectionChargeSample, ProjectionPosition};

const LARGE_DRIVE: i64 = 30_000;
const LARGE_CHARGE: i64 = 40_000;
const HOUR: i64 = 3_600_000;

fn device(store: &HubStore, label: &str, at: i64) -> Result<String> {
    let pair = store.create_pairing(label, at - 1, at + 60_000)?;
    let device = store.claim_pairing(pair.pairing_id, pair.secret(), label, at)?;
    Ok(device.access_token.as_bearer().to_string())
}

fn points(
    tx: &Transaction<'_>,
    vehicle: Uuid,
    car: i64,
    drive: i64,
    start: i64,
    count: i64,
) -> Result<()> {
    let mut statement = tx.prepare(
        "INSERT INTO materialised_positions(vehicle_id,position_id,drive_id,car_id,position_json)
         VALUES (?1,?2,?3,?4,?5)",
    )?;
    for n in 0..count {
        let position: ProjectionPosition = serde_json::from_value(json!({
            "id":drive*10_000+n,"drive_id":drive,"car_id":car,"date_ms":start+n*1000,
            "latitude":51.0+n as f64/100_000.0,"longitude":-1.0,
            "speed":12,"power":3.25,"odometer":12345.678+n as f64/1000.0,
            "battery_level":70,"usable_battery_level":69,"elevation":50,
            "inside_temp":21.5,"outside_temp":12.5,"is_climate_on":true,
            "driver_temp_setting":20.5,"passenger_temp_setting":21.0,
            "tpms_pressure_fl":2.9,"tpms_pressure_fr":2.9,"tpms_pressure_rl":2.9,"tpms_pressure_rr":2.9
        }))?;
        statement.execute(params![
            vehicle.to_string(),
            position.id,
            drive,
            car,
            serde_json::to_string(&position)?
        ])?;
    }
    Ok(())
}

fn samples(tx: &Transaction<'_>, vehicle: Uuid, charge: i64, start: i64, count: i64) -> Result<()> {
    let mut statement = tx.prepare(
        "INSERT INTO materialised_charge_samples(vehicle_id,sample_id,charge_id,sample_json)
         VALUES (?1,?2,?3,?4)",
    )?;
    for n in 0..count {
        let sample: ProjectionChargeSample = serde_json::from_value(json!({
            "id":charge*10_000+n,"charge_process_id":charge,"timestamp_ms":start+n*1000,
            "battery_level":40,"usable_battery_level":39,"charge_energy_added_kwh":n as f64/500.0,
            "charger_power_kw":7.2,"charger_voltage":240.0,"charger_actual_current":30.0,
            "charger_pilot_current":32.0,"charger_phases":1,"outside_temp_c":12.5,
            "battery_heater_on":false,"battery_heater":false,"battery_heater_no_power":false,
            "fast_charger_present":false,"charge_cable":"Synthetic AC connector for HTTP page tests"
        }))?;
        statement.execute(params![
            vehicle.to_string(),
            sample.id,
            charge,
            serde_json::to_string(&sample)?
        ])?;
    }
    Ok(())
}

fn populate(store: &HubStore) -> Result<()> {
    let mut connection = store.open()?;
    let tx = connection.transaction()?;
    let primary = DEFAULT_PRIMARY_VEHICLE_ID;
    points(&tx, primary, 9, 101, OBSERVED_AT_MS - 500_000, 5)?;
    samples(&tx, primary, 201, OBSERVED_AT_MS - HOUR, 5)?;
    for n in 1..=2 {
        let start = OBSERVED_AT_MS - (n + 1) * HOUR;
        let charge: ProjectionCharge = serde_json::from_value(json!({
            "id":201+n,"car_id":9,"start_date_ms":start,"end_date_ms":start+HOUR/2,
            "charge_energy_added":3.6,"duration_min":30,"cost":1.25,"is_dc":false
        }))?;
        tx.execute("INSERT INTO materialised_charges(vehicle_id,charge_id,car_id,charge_json) VALUES (?1,?2,?3,?4)",
            params![primary.to_string(),charge.id,charge.car_id,serde_json::to_string(&charge)?])?;
    }
    // Larger addresses reach the 1 MiB cap before the 500-row limit.
    // Keep all four large pages on a separate car, outside the small-page walks.
    let place = "Synthetic stop ".repeat(220);
    let large = DYNAMIC_VEHICLE_ID;
    for n in 0..350 {
        let start = OBSERVED_AT_MS - (n + 1) * 2 * HOUR;
        let drive: ProjectionDrive = serde_json::from_value(json!({
            "id":LARGE_DRIVE+n,"car_id":DYNAMIC_CAR_ID,"start_date_ms":start,
            "end_date_ms":start+HOUR,"duration_min":60,"distance_km":12.0,
            "start_address":place,"end_address":"Synthetic charging point"
        }))?;
        tx.execute("INSERT INTO materialised_drives(vehicle_id,drive_id,car_id,drive_json) VALUES (?1,?2,?3,?4)",
            params![large.to_string(),drive.id,drive.car_id,serde_json::to_string(&drive)?])?;
        let charge: ProjectionCharge = serde_json::from_value(json!({
            "id":LARGE_CHARGE+n,"car_id":DYNAMIC_CAR_ID,"start_date_ms":start+HOUR,
            "end_date_ms":start+2*HOUR,"duration_min":60,"charge_energy_added":7.2,
            "cost":2.5,"address":place,"is_dc":false
        }))?;
        tx.execute("INSERT INTO materialised_charges(vehicle_id,charge_id,car_id,charge_json) VALUES (?1,?2,?3,?4)",
            params![large.to_string(),charge.id,charge.car_id,serde_json::to_string(&charge)?])?;
    }
    points(
        &tx,
        large,
        DYNAMIC_CAR_ID,
        LARGE_DRIVE,
        OBSERVED_AT_MS - 2 * HOUR,
        2048,
    )?;
    samples(&tx, large, LARGE_CHARGE, OBSERVED_AT_MS - HOUR, 2048)?;
    tx.commit()?;
    Ok(())
}

pub fn prepare(root: &Path) -> Result<()> {
    let (store, _) = open_owned_fixture(root)?;
    let scenario: serde_json::Value =
        serde_json::from_slice(&fs::read(root.join("scenario.json"))?)?;
    if scenario["name"] != "two-vehicles-five-drives"
        || scenario["provenance"] != "synthetic-only"
        || store
            .source_vehicle_key(DEFAULT_PRIMARY_VEHICLE_ID)?
            .as_deref()
            != Some("9")
        || store
            .source_vehicle_key(DEFAULT_SECONDARY_VEHICLE_ID)?
            .as_deref()
            != Some("10")
        || store.source_vehicle_key(DYNAMIC_VEHICLE_ID)?.is_some()
        || root.join("ready.json").exists()
    {
        return Err("fresh synthetic two-car fixture required".into());
    }
    write_private(&root.join("http.started"), b"single native run\n")?;
    let now = i64::try_from(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_millis(),
    )?;
    // Grant the restricted device before adding the third vehicle. Rotate
    // another device in fixture time to exercise the full 24 h grace boundary.
    let second = device(&store, "limited reader", now)?;
    let past = now - 25 * HOUR;
    let expired = device(&store, "expired grace", past)?;
    store.rotate_device(&expired, past + 1)?;
    expose_dynamic_vehicle(root)?;
    populate(&store)?;
    let manifest = store
        .manifest_for_vehicle(DYNAMIC_VEHICLE_ID)?
        .ok_or("missing dynamic manifest")?;
    let digest = manifest
        .chunks
        .first()
        .ok_or("missing dynamic pack")?
        .sha256;
    let inputs = json!({
        "bearer":device(&store,"HTTP reader",now)?,"second_bearer":second,
        "disposable_bearer":device(&store,"revoke",now)?,"rotation_bearer":device(&store,"rotate",now)?,
        "expired_grace_bearer":expired,"vehicle_id":DEFAULT_PRIMARY_VEHICLE_ID,
        "other_vehicle_id":DEFAULT_SECONDARY_VEHICLE_ID,"empty_vehicle_id":DEFAULT_SECONDARY_VEHICLE_ID,
        "ungranted_vehicle_id":DYNAMIC_VEHICLE_ID,"ungranted_pack_digest":digest.to_string(),
        "full_page_vehicle_id":DYNAMIC_VEHICLE_ID,"drive_id":101,"other_drive_id":102,
        "charge_id":201,"other_charge_id":202,"full_page_drive_id":LARGE_DRIVE,
        "full_page_charge_id":LARGE_CHARGE
    });
    store.checkpoint_catalogue_for_immutable_read()?;
    write_private(
        &root.join("http-inputs.json"),
        &serde_json::to_vec(&inputs)?,
    )
}
