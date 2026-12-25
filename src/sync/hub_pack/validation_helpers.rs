// SPDX-License-Identifier: AGPL-3.0-only

fn invalid(message: impl Into<String>) -> ProjectionPackError {
    ProjectionPackError::Invalid(message.into())
}

fn require_positive(value: i64, field: &str) -> Result<(), ProjectionPackError> {
    if value <= 0 {
        return Err(invalid(format!("{field} must be positive")));
    }
    Ok(())
}

fn require_unique_positive(
    ids: &mut HashSet<i64>,
    value: i64,
    field: &str,
) -> Result<(), ProjectionPackError> {
    require_positive(value, field)?;
    if !ids.insert(value) {
        return Err(invalid(format!("duplicate {field}")));
    }
    Ok(())
}

fn require_unique_signed_i32(
    ids: &mut HashSet<i64>,
    value: i32,
    field: &str,
) -> Result<(), ProjectionPackError> {
    if !ids.insert(i64::from(value)) {
        return Err(invalid(format!("duplicate {field}")));
    }
    Ok(())
}

fn require_same_car(value: i64, expected: i64, field: &str) -> Result<(), ProjectionPackError> {
    if value != expected {
        return Err(invalid(format!("{field} does not match selected_car_id")));
    }
    Ok(())
}

fn validate_interval(start: i64, end: i64, field: &str) -> Result<(), ProjectionPackError> {
    require_positive(start, &format!("{field}.start_date_ms"))?;
    require_positive(end, &format!("{field}.end_date_ms"))?;
    if end < start {
        return Err(invalid(format!(
            "{field}.end_date_ms precedes start_date_ms"
        )));
    }
    Ok(())
}

fn validate_timestamp_0_pg_us(value: i64, field: &str) -> Result<(), ProjectionPackError> {
    let is_infinity = matches!(value, i64::MIN | i64::MAX);
    let is_finite_second = (POSTGRES_TIMESTAMP_FINITE_MIN_US
        ..POSTGRES_TIMESTAMP_FINITE_END_EXCLUSIVE_US)
        .contains(&value)
        && value.rem_euclid(1_000_000) == 0;
    if !is_infinity && !is_finite_second {
        return Err(invalid(format!(
            "{field} is outside the PostgreSQL timestamp(0) source domain"
        )));
    }
    Ok(())
}

fn validate_optional_positive(value: Option<i64>, field: &str) -> Result<(), ProjectionPackError> {
    if let Some(value) = value {
        require_positive(value, field)?;
    }
    Ok(())
}

fn validate_bounded_i64(
    value: i64,
    minimum: i64,
    maximum: i64,
    field: &str,
) -> Result<(), ProjectionPackError> {
    if !(minimum..=maximum).contains(&value) {
        return Err(invalid(format!(
            "{field} is outside its pinned source range"
        )));
    }
    Ok(())
}

fn validate_fixed_numeric_v2_2(
    value: ProjectionFixedNumericV2_2,
    minimum: i64,
    maximum: i64,
    field: &str,
) -> Result<(), ProjectionPackError> {
    if let ProjectionFixedNumericV2_2::Finite(value) = value {
        validate_bounded_i64(value, minimum, maximum, field)?;
    }
    Ok(())
}

fn validate_optional_fixed_numeric_v2_2(
    value: Option<ProjectionFixedNumericV2_2>,
    minimum: i64,
    maximum: i64,
    field: &str,
) -> Result<(), ProjectionPackError> {
    if let Some(value) = value {
        validate_fixed_numeric_v2_2(value, minimum, maximum, field)?;
    }
    Ok(())
}

fn validate_optional_nonnegative(
    value: Option<f64>,
    field: &str,
) -> Result<(), ProjectionPackError> {
    if value.is_some_and(|value| !value.is_finite() || value < 0.0) {
        return Err(invalid(format!("{field} must be finite and nonnegative")));
    }
    Ok(())
}

fn validate_optional_finite(value: Option<f64>, field: &str) -> Result<(), ProjectionPackError> {
    if value.is_some_and(|value| !value.is_finite()) {
        return Err(invalid(format!("{field} must be finite")));
    }
    Ok(())
}

fn validate_optional_soc(value: Option<i64>, field: &str) -> Result<(), ProjectionPackError> {
    if value.is_some_and(|value| !(0..=100).contains(&value)) {
        return Err(invalid(format!("{field} must be between 0 and 100")));
    }
    Ok(())
}

fn validate_coordinate_pair(
    latitude: Option<f64>,
    longitude: Option<f64>,
    field: &str,
) -> Result<(), ProjectionPackError> {
    match (latitude, longitude) {
        (None, None) => Ok(()),
        (Some(latitude), Some(longitude)) => validate_coordinate(latitude, longitude, field),
        _ => Err(invalid(format!("{field} coordinate pair is incomplete"))),
    }
}

fn validate_coordinate(
    latitude: f64,
    longitude: f64,
    field: &str,
) -> Result<(), ProjectionPackError> {
    if !latitude.is_finite()
        || !longitude.is_finite()
        || !(-90.0..=90.0).contains(&latitude)
        || !(-180.0..=180.0).contains(&longitude)
        || (latitude == 0.0 && longitude == 0.0)
    {
        return Err(invalid(format!("{field} coordinates are invalid")));
    }
    Ok(())
}

// The rules of one schema 2.1 row, shared by the full and the delta writer. A
// later base is written from the rows that served packs already hold, so what
// one writer accepts the other must accept too. Readings that a delta has
// carried below zero are therefore only required to be finite here; the import
// and the lifecycle clear them when they make the row.

fn validate_drive_row(drive: &ProjectionDrive) -> Result<(), ProjectionPackError> {
    validate_interval(drive.start_date_ms, drive.end_date_ms, "drive")?;
    validate_optional_positive(drive.optimized_at_ms, "drive.optimized_at_ms")?;
    validate_optional_nonnegative(drive.distance_km, "drive.distance_km")?;
    for (value, name) in [
        (drive.efficiency, "drive.efficiency"),
        (drive.power_max, "drive.power_max"),
        (drive.power_min, "drive.power_min"),
        (drive.start_rated_range_km, "drive.start_rated_range_km"),
        (drive.end_rated_range_km, "drive.end_rated_range_km"),
        (drive.outside_temp_avg, "drive.outside_temp_avg"),
    ] {
        validate_optional_finite(value, name)?;
    }
    validate_coordinate_pair(drive.start_latitude, drive.start_longitude, "drive.start")?;
    validate_coordinate_pair(drive.end_latitude, drive.end_longitude, "drive.end")?;
    validate_optional_soc(drive.start_soc, "drive.start_soc")?;
    validate_optional_soc(drive.end_soc, "drive.end_soc")?;
    for (value, name) in [
        (drive.start_address.as_deref(), "drive.start_address"),
        (drive.end_address.as_deref(), "drive.end_address"),
        (drive.start_geofence.as_deref(), "drive.start_geofence"),
        (drive.end_geofence.as_deref(), "drive.end_geofence"),
    ] {
        validate_optional_text(value, name)?;
    }
    Ok(())
}

fn validate_charge_row(charge: &ProjectionCharge) -> Result<(), ProjectionPackError> {
    require_positive(charge.start_date_ms, "charge.start_date_ms")?;
    if charge
        .end_date_ms
        .is_some_and(|end| end < charge.start_date_ms)
    {
        return Err(invalid("charge.end_date_ms precedes charge.start_date_ms"));
    }
    validate_optional_nonnegative(charge.charge_energy_added, "charge.charge_energy_added")?;
    for (value, name) in [
        (charge.cost, "charge.cost"),
        (charge.cost_per_unit, "charge.cost_per_unit"),
        (charge.session_fee, "charge.session_fee"),
        (charge.charge_energy_used_kwh, "charge.charge_energy_used_kwh"),
        (charge.charge_rate_km_per_hour, "charge.charge_rate_km_per_hour"),
        (charge.max_charger_power_kw, "charge.max_charger_power_kw"),
        (charge.start_rated_range_km, "charge.start_rated_range_km"),
        (charge.end_rated_range_km, "charge.end_rated_range_km"),
        (charge.outside_temp_avg, "charge.outside_temp_avg"),
    ] {
        validate_optional_finite(value, name)?;
    }
    validate_optional_soc(charge.start_battery_level, "charge.start_battery_level")?;
    validate_optional_soc(charge.end_battery_level, "charge.end_battery_level")?;
    for (value, name) in [
        (charge.address.as_deref(), "charge.address"),
        (charge.location_name.as_deref(), "charge.location_name"),
        (charge.geofence.as_deref(), "charge.geofence"),
        (charge.fast_charger_type.as_deref(), "charge.fast_charger_type"),
    ] {
        validate_optional_text(value, name)?;
    }
    Ok(())
}

fn validate_position_row(position: &ProjectionPosition) -> Result<(), ProjectionPackError> {
    require_positive(position.date_ms, "position.date_ms")?;
    validate_coordinate(position.latitude, position.longitude, "position")?;
    validate_optional_soc(position.battery_level, "position.battery_level")?;
    validate_optional_soc(
        position.usable_battery_level,
        "position.usable_battery_level",
    )?;
    validate_optional_nonnegative(position.odometer, "position.odometer")?;
    validate_optional_nonnegative(
        position.ideal_battery_range_km,
        "position.ideal_battery_range_km",
    )?;
    for (value, name) in [
        (position.power, "position.power"),
        (position.rated_battery_range_km, "position.rated_battery_range_km"),
        (position.inside_temp, "position.inside_temp"),
        (position.outside_temp, "position.outside_temp"),
    ] {
        validate_optional_finite(value, name)?;
    }
    Ok(())
}

fn validate_charge_sample_row(sample: &ProjectionChargeSample) -> Result<(), ProjectionPackError> {
    require_positive(sample.timestamp_ms, "charge_sample.timestamp_ms")?;
    validate_optional_soc(sample.battery_level, "charge_sample.battery_level")?;
    validate_optional_soc(
        sample.usable_battery_level,
        "charge_sample.usable_battery_level",
    )?;
    validate_optional_nonnegative(
        sample.charge_energy_added_kwh,
        "charge_sample.charge_energy_added_kwh",
    )?;
    for (value, name) in [
        (sample.charger_power_kw, "charge_sample.charger_power_kw"),
        (sample.charger_voltage, "charge_sample.charger_voltage"),
        (sample.charger_actual_current, "charge_sample.charger_actual_current"),
        (sample.charger_pilot_current, "charge_sample.charger_pilot_current"),
        (sample.ideal_range_km, "charge_sample.ideal_range_km"),
        (sample.rated_range_km, "charge_sample.rated_range_km"),
        (sample.outside_temp_c, "charge_sample.outside_temp_c"),
    ] {
        validate_optional_finite(value, name)?;
    }
    for (value, name) in [
        (sample.fast_charger_brand.as_deref(), "charge_sample.fast_charger_brand"),
        (sample.fast_charger_type.as_deref(), "charge_sample.fast_charger_type"),
        (sample.charge_cable.as_deref(), "charge_sample.charge_cable"),
    ] {
        validate_optional_text(value, name)?;
    }
    Ok(())
}

fn validate_required_text(value: &str, field: &str) -> Result<(), ProjectionPackError> {
    if value.is_empty() {
        return Err(invalid(format!("{field} must not be empty")));
    }
    validate_optional_text(Some(value), field)
}

fn validate_required_text_with_source_width(
    value: &str,
    maximum_characters: usize,
    field: &str,
) -> Result<(), ProjectionPackError> {
    // PostgreSQL `varchar(n) NOT NULL` accepts the empty string. The Rust
    // field itself represents the non-null part of the source contract.
    validate_optional_text(Some(value), field)?;
    if value.chars().count() > maximum_characters {
        return Err(invalid(format!("{field} exceeds its pinned source width")));
    }
    Ok(())
}

fn validate_optional_text(value: Option<&str>, field: &str) -> Result<(), ProjectionPackError> {
    if value.is_some_and(|value| value.len() > MAX_TEXT_BYTES || value.as_bytes().contains(&0)) {
        return Err(invalid(format!("{field} is unsafe or too large")));
    }
    Ok(())
}

fn validate_optional_text_with_source_width(
    value: Option<&str>,
    maximum_characters: usize,
    field: &str,
) -> Result<(), ProjectionPackError> {
    validate_optional_text(value, field)?;
    if value.is_some_and(|value| value.chars().count() > maximum_characters) {
        return Err(invalid(format!("{field} exceeds its pinned source width")));
    }
    Ok(())
}

/// Create `path` and any missing ancestors at mode 0700, whatever the umask
/// (a group-writable umask must not leave an `imports` or `packs` folder at
/// 0755 for a later strict check to refuse). Existing folders are untouched.
pub(crate) fn create_private_directories(path: &Path) -> io::Result<()> {
    fs::DirBuilder::new().recursive(true).mode(PRIVATE_STAGING_DIRECTORY_MODE).create(path)
}

pub(crate) fn ensure_private_staging_directory(path: &Path) -> Result<(), ProjectionPackError> {
    // The caller may run with a group-writable umask. Create this sensitive
    // leaf at its private mode rather than admitting and repairing an unsafe
    // directory after the fact.
    crate::platform::file_attempts::note(path);
    create_private_directories(path.parent().expect("staging path has a parent")).map_err(|source| {
        ProjectionPackError::CreateDirectory {
            path: path.to_path_buf(),
            source,
        }
    })?;
    match fs::DirBuilder::new()
        .mode(PRIVATE_STAGING_DIRECTORY_MODE)
        .create(path)
    {
        Ok(()) => {}
        Err(source) if source.kind() == io::ErrorKind::AlreadyExists => {}
        Err(source) => {
            return Err(ProjectionPackError::CreateDirectory {
                path: path.to_path_buf(),
                source,
            });
        }
    }
    let metadata =
        fs::symlink_metadata(path).map_err(|source| ProjectionPackError::InspectStaging {
            path: path.to_path_buf(),
            source,
        })?;
    let mode = metadata.permissions().mode() & 0o777;
    if metadata.file_type().is_symlink()
        || !metadata.is_dir()
        || metadata.uid() != rustix::process::geteuid().as_raw()
        || mode & 0o022 != 0
    {
        return Err(ProjectionPackError::UnsafeStaging(path.to_path_buf()));
    }
    if mode != PRIVATE_STAGING_DIRECTORY_MODE {
        fs::set_permissions(
            path,
            fs::Permissions::from_mode(PRIVATE_STAGING_DIRECTORY_MODE),
        )
        .map_err(|source| ProjectionPackError::ProtectStaging {
            path: path.to_path_buf(),
            source,
        })?;
    }
    Ok(())
}

pub(crate) const PHYSICAL_DELTA_TEMP_RANDOM_BYTES: usize = 6;

fn is_owned_staging_name(name: &std::ffi::OsStr) -> bool {
    let Some(name) = name.to_str() else {
        return false;
    };
    // Match the names already written by the physical changed-set builder.
    let physical = |prefix: &str, suffix: &str| {
        name.strip_prefix(prefix)
            .and_then(|rest| rest.strip_suffix(suffix))
            .is_some_and(|random| {
                random.len() == PHYSICAL_DELTA_TEMP_RANDOM_BYTES
                    && random.bytes().all(|byte| byte.is_ascii_alphanumeric())
            })
    };
    if physical("physical-delta-", ".sqlite")
        || physical("physical-delta-", ".zst")
        || physical("physical-compare-", ".sqlite")
    {
        return true;
    }
    [
        ".projection.sqlite.tmp",
        ".projection.zst.tmp",
        ".projection-2-2.sqlite.tmp",
        ".projection-2-2.zst.tmp",
        ".projection-delta.sqlite.tmp",
        ".projection-delta.sqlite.tmp-journal",
        ".projection-delta.zst.tmp",
        ".physical-admission.sqlite.tmp",
        ".physical-scan.sqlite.tmp",
        // The scratch fold of a fresh compatibility base and the decoded
        // copy of the pack it is reading (issue #106).
        ".lineage-fold.sqlite.tmp",
        ".lineage-fold-pack.sqlite.tmp",
    ]
    .iter()
    .any(|suffix| {
        name.strip_suffix(suffix)
            .is_some_and(|uuid| uuid.len() == 36 && Uuid::parse_str(uuid).is_ok())
    })
}

/// The bytes that `cleanup_stale_pack_staging` frees: its own names that no
/// published pack shares. Reads only, and counts nothing it cannot read and
/// nothing behind a link, which the cleanup refuses.
pub(crate) fn stale_pack_staging_bytes(packs_dir: &Path) -> u64 {
    let staging = packs_dir.join(".staging");
    if !fs::symlink_metadata(&staging).is_ok_and(|metadata| metadata.is_dir()) {
        return 0;
    }
    fs::read_dir(staging)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| is_owned_staging_name(&entry.file_name()))
        .filter_map(|entry| fs::symlink_metadata(entry.path()).ok())
        .filter(|file| file.is_file() && file.nlink() == 1)
        .fold(0, |bytes, file| bytes.saturating_add(file.blocks().saturating_mul(512)))
}

/// Remove only exact, Hub-owned projection temporary files. The caller must
/// hold the publication gate so no active writer can still own these names.
pub(crate) fn cleanup_stale_pack_staging(
    packs_dir: &Path,
) -> Result<(usize, u64), ProjectionPackError> {
    let staging = packs_dir.join(".staging");
    match fs::symlink_metadata(&staging) {
        Ok(_) => ensure_private_staging_directory(&staging)?,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok((0, 0)),
        Err(source) => {
            return Err(ProjectionPackError::InspectStaging {
                path: staging,
                source,
            });
        }
    }

    let mut candidates = Vec::new();
    for entry in fs::read_dir(&staging).map_err(|source| ProjectionPackError::InspectStaging {
        path: staging.clone(),
        source,
    })? {
        let entry = entry.map_err(|source| ProjectionPackError::InspectStaging {
            path: staging.clone(),
            source,
        })?;
        if !is_owned_staging_name(&entry.file_name()) {
            continue;
        }
        let path = entry.path();
        let metadata =
            fs::symlink_metadata(&path).map_err(|source| ProjectionPackError::InspectStaging {
                path: path.clone(),
                source,
            })?;
        let mode = metadata.permissions().mode() & 0o777;
        if !metadata.file_type().is_file()
            || metadata.uid() != rustix::process::geteuid().as_raw()
            || !matches!(mode, 0o600 | SHARED_IMMUTABLE_PACK_MODE)
            || !(1..=2).contains(&metadata.nlink())
        {
            return Err(ProjectionPackError::UnsafeStaging(path));
        }
        candidates.push((path, metadata.len(), metadata.nlink()));
    }

    let mut removed = 0_usize;
    let mut freed_bytes = 0_u64;
    for (path, bytes, links) in candidates {
        crate::platform::file_attempts::note(&path);
        match fs::remove_file(&path) {
            Ok(()) => {
                removed += 1;
                if links == 1 {
                    freed_bytes = freed_bytes.saturating_add(bytes);
                }
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(source) => return Err(ProjectionPackError::CleanupStaging { path, source }),
        }
    }
    if removed != 0 {
        crate::platform::file_attempts::note(&staging);
        File::open(&staging)
            .and_then(|directory| directory.sync_all())
            .map_err(|source| ProjectionPackError::CleanupStaging {
                path: staging,
                source,
            })?;
    }
    Ok((removed, freed_bytes))
}

// The fold of a served compatibility lineage into one fresh base (issue #106).
include!("lineage_fold.rs");
