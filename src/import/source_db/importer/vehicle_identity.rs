// SPDX-License-Identifier: AGPL-3.0-only

// How an import names the selected car: its stable key, the ids it registers
// and the check that the exported snapshot still holds the same car.

/// A recorder keeps zero for a Tesla id it never learned. Only a positive id
/// identifies a car, so any other value is registered as absent.
fn known_tesla_id(value: i64) -> Option<i64> {
    (value > 0).then_some(value)
}

fn stable_vehicle_key_for_car(car: &SourceDbCar) -> Result<String, SourceDbImportError> {
    let eid = car.eid;
    if eid > 0 {
        return Ok(format!("eid:{eid}"));
    }
    if let Some(vin) = nonblank(car.vin.as_deref()) {
        return Ok(format!("vin:{vin}"));
    }
    Err(SourceDbImportError::StableVehicleIdentityMissing)
}

fn validate_exported_vehicle_identity(
    registered_car: &SourceDbCar,
    exported: &DirectUpdatesSourceV2_2,
) -> Result<(), SourceDbImportError> {
    if i64::from(exported.car.id) != registered_car.id
        || exported.car.eid != registered_car.eid
        || Some(exported.car.vid) != registered_car.vid
        || exported.car.vin != registered_car.vin
    {
        return Err(SourceDbImportError::SourceVehicleIdentityChangedDuringCapture);
    }
    Ok(())
}

fn nonblank(value: Option<&str>) -> Option<&str> {
    value.filter(|value| !value.trim().is_empty())
}
