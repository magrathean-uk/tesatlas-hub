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
    /// Positions of the drives whose route the change re-reads.
    pub(crate) route_positions: u64,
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
    /// The affected charging processes the source still has open, and their
    /// samples as read: what an inherited open charge is rebuilt from.
    pub(crate) open_charges: Vec<SourceDbChargingProcess>,
    pub(crate) open_charge_samples: Vec<crate::source_db_projection::SourceDbCharge>,
    /// Every sample of the affected charges, in source ID order.
    pub(crate) charge_samples: Vec<crate::hub_pack::ProjectionChargeSample>,
    /// The whole route (every position) of each re-projected drive the
    /// change names, drive IDs ascending.
    pub(crate) routes: Vec<(i64, Vec<crate::hub_pack::ProjectionPosition>)>,
    /// Named drives whose route was too large to re-read within this refresh:
    /// their stored route is discarded and read again by the backfill.
    pub(crate) unrouted: Vec<i64>,
    /// Affected drives whose own positions the change added, edited or
    /// removed (not drives that only share a changed checkpoint range with
    /// such rows), ascending. Each counts as changed: a stored route cannot
    /// clear it, as the backfill may have stored the edited bytes already.
    pub(crate) positions_changed: Vec<i64>,
    /// A stored position was edited or removed, with or without a drive.
    pub(crate) positions_rewritten: bool,
    pub(crate) reads: DirectViewReads,
}

/// The most positions one incremental view refresh re-reads for the routes of
/// the drives a change names (a new drive has a few thousand). A larger
/// change discards those routes and leaves them to the backfill.
pub(crate) const DIRECT_VIEW_MAX_ROUTE_POSITIONS: usize = 400_000;

/// Drives read in one `COPY`.
const DIRECT_ROUTE_DRIVES_PER_QUERY: usize = 32;

/// Every position of each of `drive_ids` (ascending, closed drives of the
/// selected car) from the connection's snapshot, projected as the full
/// capture projects them: one entry per drive, empty when it has none.
/// `Ok(None)`: together they hold more than `maximum` positions.
pub(crate) async fn read_direct_drive_routes(
    client: &Client,
    selected_car_id: i64,
    selected_car_id_i16: i16,
    drive_ids: &[i64],
    limits: SourceDbReadLimits,
    maximum: usize,
) -> Result<Option<Vec<(i64, Vec<crate::hub_pack::ProjectionPosition>)>>, SourceDbDirectError> {
    let mut routes: std::collections::BTreeMap<i64, Vec<crate::hub_pack::ProjectionPosition>> =
        drive_ids.iter().map(|id| (*id, Vec::new())).collect();
    let reply_deadline = source_reply_deadline(limits);
    let mut total = 0_usize;
    for batch in drive_ids.chunks(DIRECT_ROUTE_DRIVES_PER_QUERY) {
        let ids = batch
            .iter()
            .map(|id| i32::try_from(*id).map_err(|_| SourceDbDirectError::InvalidRelatedPosition(*id)))
            .collect::<Result<Vec<_>, _>>()?;
        let sql = drive_positions_binary_copy_sql(selected_car_id_i16, &ids);
        let mut rows = within_source_reply_deadline(
            reply_deadline,
            open_bounded_copy(client, &sql, position_copy_types(), "positions", DIRECT_COPY_ROW_BUDGET),
        )
        .await?;
        while let Some(row) = within_source_reply_deadline(reply_deadline, rows.next_row()).await? {
            let position = decode_binary_position(&row)?;
            total += 1;
            if total > maximum {
                return Ok(None);
            }
            let Some(drive_id) = position.drive_id else {
                continue;
            };
            let Some(route) = routes.get_mut(&drive_id) else {
                return Err(SourceDbDirectError::NonProgressingPage("positions"));
            };
            if let Some(projected) = project_position(&position, selected_car_id, true)? {
                route.push(projected);
            }
        }
    }
    Ok(Some(routes.into_iter().collect()))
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
    let updates =
        read_direct_update_summary(client, selected_car_id, selected_car_id_i16, limits, false)
            .await?;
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
    // The routes of the drives the change itself names (a new or closed
    // drive, an edited position range); one that only refers to a changed
    // address keeps its stored route.
    let named_routes: Vec<i64> = projected_drives
        .iter()
        .map(|drive| drive.id)
        .filter(|id| changes.drives.binary_search(id).is_ok())
        .collect();
    let (routes, unrouted) = if named_routes.is_empty() {
        (Vec::new(), Vec::new())
    } else {
        match read_direct_drive_routes(
            client, selected_car_id, selected_car_id_i16, &named_routes, limits, DIRECT_VIEW_MAX_ROUTE_POSITIONS,
        )
        .await?
        {
            Some(routes) => (routes, Vec::new()),
            None => (Vec::new(), named_routes),
        }
    };
    let (mut positions_changed, positions_rewritten) =
        crate::source_db_reader::read_drives_with_changed_positions(client, selected_car_id_i16, limits, changes).await?;
    positions_changed.retain(|id| drive_ids.binary_search(id).is_ok());
    let reads = DirectViewReads {
        session_rows,
        related_positions: u64::try_from(related_positions.len()).unwrap_or(u64::MAX),
        charge_samples: u64::try_from(samples.len()).unwrap_or(u64::MAX),
        route_positions: routes.iter().map(|(_, route)| u64::try_from(route.len()).unwrap_or(u64::MAX)).sum(),
    };
    let open_charges: Vec<SourceDbChargingProcess> =
        processes.into_iter().filter(|process| process.end_date_ms.is_none()).collect();
    let open_charge_samples = samples
        .into_iter()
        .filter(|sample| open_charges.iter().any(|process| process.id == sample.charging_process_id))
        .collect();
    Ok(Some(DirectViewSubset {
        open_charges,
        open_charge_samples,
        car,
        drive_ids,
        drives: projected_drives,
        charge_ids,
        charges: projected_charges,
        charge_samples,
        routes,
        unrouted,
        positions_changed,
        positions_rewritten,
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
