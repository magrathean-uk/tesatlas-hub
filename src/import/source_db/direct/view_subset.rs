// SPDX-License-Identifier: AGPL-3.0-only

// The incremental history view (H6 P2): the car, and the drives and charging
// processes a source change affects, projected by the same per-row functions
// as the full capture (`project_car`, `project_drive`, `project_charge` over
// `ChargeProjectionFacts`, and the physical sample projection the read model
// stores), so the two paths cannot drift. Reads are proportional to the
// sessions of the car and the change, never to its positions.

/// The most drives, and separately charging processes, one incremental view
/// refresh re-projects. A larger change takes the full path.
pub(crate) const DIRECT_VIEW_MAX_SESSIONS: usize = 1024;

/// Source rows one incremental view refresh read, by kind.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct DirectViewReads {
    /// Car, update, address, geofence, drive and charging-process rows: the
    /// car's sessions, read whole.
    pub(crate) session_rows: u64,
    /// Start, end and charging positions of the affected sessions.
    pub(crate) related_positions: u64,
    /// Charge samples of the affected charging processes (each read once in
    /// each of its two forms; counted once).
    pub(crate) charge_samples: u64,
}

/// The re-projected view of the affected sessions.
#[derive(Debug)]
pub(crate) struct DirectViewSubset {
    pub(crate) car: crate::hub_pack::ProjectionCar,
    /// Every affected drive ID, ascending, whether or not it still projects.
    pub(crate) drive_ids: Vec<i64>,
    /// The affected drives that project (closed ones), ascending.
    pub(crate) drives: Vec<ProjectionDrive>,
    /// Every affected charging process ID, ascending.
    pub(crate) charge_ids: Vec<i64>,
    pub(crate) charges: Vec<ProjectionCharge>,
    /// Every sample of the affected charges, in source ID order.
    pub(crate) charge_samples: Vec<crate::hub_pack::ProjectionChargeSample>,
    pub(crate) reads: DirectViewReads,
}

/// The affected session IDs: those the basis comparison named, and those
/// whose row refers to a changed address or to a position in a changed range.
fn affected_session_ids<T>(
    rows: &[T],
    named: &[i64],
    id: impl Fn(&T) -> i64,
    refers_to_change: impl Fn(&T) -> bool,
) -> Vec<i64> {
    let mut ids: Vec<i64> = rows
        .iter()
        .filter(|row| named.binary_search(&id(row)).is_ok() || refers_to_change(row))
        .map(&id)
        .chain(named.iter().copied())
        .collect();
    ids.sort_unstable();
    ids.dedup();
    ids
}

/// Read and project the sessions a source change affects on one exported
/// snapshot. `Ok(None)`: more sessions are affected than one incremental
/// refresh takes.
pub(crate) async fn read_direct_view_subset(
    client: &Client,
    selected_car_id: i64,
    selected_car_id_i16: i16,
    limits: SourceDbReadLimits,
    changes: &crate::source_db_reader::SourceDbRefreshChanges,
) -> Result<Option<DirectViewSubset>, SourceDbDirectError> {
    let mut retained = 0_usize;
    let cars = read_cars(client, selected_car_id_i16, limits, &mut retained).await?;
    ensure_direct_retained_table_rows("cars", cars.len(), 1)?;
    let car = cars.first().ok_or(SourceDbDirectError::SelectedCarMissing)?;
    let updates = read_direct_update_summary(client, selected_car_id, selected_car_id_i16, limits).await?;
    let car = project_car(car, updates.latest_firmware.clone())?;
    let addresses = read_addresses(client, selected_car_id_i16, limits, &mut retained).await?;
    let geofences = read_geofences(client, selected_car_id_i16, limits, &mut retained).await?;
    let drives = read_drives(client, selected_car_id_i16, limits, &mut retained).await?;
    ensure_direct_retained_table_rows("drives", drives.len(), DIRECT_MAX_RETAINED_DRIVE_ROWS)?;
    let processes = read_charging_processes(client, selected_car_id_i16, limits, &mut retained).await?;
    ensure_direct_retained_table_rows(
        "charging_processes",
        processes.len(),
        DIRECT_MAX_RETAINED_CHARGING_PROCESS_ROWS,
    )?;
    let session_rows = u64::try_from(retained)
        .ok()
        .and_then(|rows| rows.checked_add(updates.observed_rows))
        .ok_or(SourceDbDirectError::DirectRetentionAccountingOverflow)?;

    let changed_address = |id: Option<i64>| id.is_some_and(|id| changes.addresses.binary_search(&id).is_ok());
    let drive_ids = affected_session_ids(&drives, &changes.drives, |drive| drive.id, |drive| {
        changed_address(drive.start_address_id)
            || changed_address(drive.end_address_id)
            || changes.touches_position(drive.start_position_id)
            || changes.touches_position(drive.end_position_id)
    });
    let charge_ids = affected_session_ids(&processes, &changes.charging_processes, |process| process.id, |process| {
        changed_address(process.address_id) || changes.touches_position(process.position_id)
    });
    if drive_ids.len() > DIRECT_VIEW_MAX_SESSIONS || charge_ids.len() > DIRECT_VIEW_MAX_SESSIONS {
        return Ok(None);
    }
    let drives: Vec<SourceDbDrive> =
        drives.into_iter().filter(|drive| drive_ids.binary_search(&drive.id).is_ok()).collect();
    let processes: Vec<SourceDbChargingProcess> = processes
        .into_iter()
        .filter(|process| charge_ids.binary_search(&process.id).is_ok())
        .collect();

    let address_by_id = direct_rows_by_id("addresses", addresses, DIRECT_MAX_RETAINED_ADDRESS_ROWS)?;
    let geofence_by_id = direct_rows_by_id("geofences", geofences, DIRECT_MAX_RETAINED_GEOFENCE_ROWS)?;
    let mut related_positions = HashMap::new();
    prefetch_related_positions(
        client,
        selected_car_id_i16,
        &drives,
        &processes,
        &mut related_positions,
        usize::try_from(DIRECT_MAX_RELATED_POSITION_CACHE_IDS).unwrap_or(usize::MAX),
        source_reply_deadline(limits),
    )
    .await?;

    let mut projected_drives = Vec::with_capacity(drives.len());
    for drive in &drives {
        let start_position = related_position(drive.start_position_id, &related_positions)?;
        let end_position = related_position(drive.end_position_id, &related_positions)?;
        if let Some(projected) = project_drive(
            drive,
            selected_car_id,
            DriveRelations {
                start_position: start_position.as_ref(),
                end_position: end_position.as_ref(),
                start_address: related(&address_by_id, drive.start_address_id),
                end_address: related(&address_by_id, drive.end_address_id),
                start_geofence: related(&geofence_by_id, drive.start_geofence_id),
                end_geofence: related(&geofence_by_id, drive.end_geofence_id),
            },
        )? {
            projected_drives.push(projected);
        }
    }

    let process_ids = processes
        .iter()
        .map(|process| i32::try_from(process.id).map_err(|_| SourceDbDirectError::MissingChargingProcess { process_id: process.id }))
        .collect::<Result<Vec<_>, _>>()?;
    let samples = crate::source_db_reader::read_charges_of_processes(
        client,
        selected_car_id_i16,
        &process_ids,
        limits,
        &mut retained,
    )
    .await?;
    let mut facts = HashMap::<i64, ChargeProjectionFacts>::with_capacity(processes.len());
    for sample in &samples {
        if charge_ids.binary_search(&sample.charging_process_id).is_err() {
            return Err(SourceDbDirectError::MissingChargingProcess { process_id: sample.charging_process_id });
        }
        observe_charge_for_process(sample, &mut facts);
    }
    let empty_charge_facts = ChargeProjectionFacts::default();
    let mut projected_charges = Vec::with_capacity(processes.len());
    for process in &processes {
        let position = related_position(process.position_id, &related_positions)?;
        projected_charges.push(project_charge(
            process,
            selected_car_id,
            position.as_ref(),
            related(&address_by_id, process.address_id),
            related(&geofence_by_id, process.geofence_id),
            facts.get(&process.id).unwrap_or(&empty_charge_facts),
        )?);
    }

    let physical = crate::source_db_reader::read_physical_charges_of_processes(
        client,
        selected_car_id_i16,
        &process_ids,
        limits,
        &mut retained,
    )
    .await?;
    // Both reads see one exported snapshot, so they hold the same rows.
    if physical.len() != samples.len()
        || physical.iter().zip(&samples).any(|(row, sample)| i64::from(row.id) != sample.id)
    {
        return Err(SourceDbDirectError::NonProgressingPage("charges"));
    }
    let charge_samples = physical
        .iter()
        .map(crate::source_db_projection::project_physical_charge_sample_v2_2)
        .collect();
    let reads = DirectViewReads {
        session_rows,
        related_positions: u64::try_from(related_positions.len()).unwrap_or(u64::MAX),
        charge_samples: u64::try_from(samples.len()).unwrap_or(u64::MAX),
    };
    Ok(Some(DirectViewSubset {
        car,
        drive_ids,
        drives: projected_drives,
        charge_ids,
        charges: projected_charges,
        charge_samples,
        reads,
    }))
}

#[cfg(test)]
#[test]
fn affected_sessions_are_the_named_ones_and_those_referring_to_a_change() {
    let rows = [(10_i64, false), (11, true), (12, false), (13, false)];
    // Named 12 and a deleted 99 (no longer a row); 11 refers to a change.
    assert_eq!(
        affected_session_ids(&rows, &[12, 99], |row| row.0, |row| row.1),
        [11, 12, 99]
    );
    assert!(affected_session_ids(&rows, &[], |row| row.0, |_| false).is_empty());
}
