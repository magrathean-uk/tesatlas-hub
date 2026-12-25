// SPDX-License-Identifier: AGPL-3.0-only

// An import stores the source's open drive and charge as the collector's own
// open session. Once the source has finished one, closing it again from the
// rows the import saw would overwrite the finished row, so it is retired: when
// an incremental refresh commits (which does not reseed the state, as a full
// import does), and when always-on recording starts, for a store that already
// holds one. A refresh asks the source, by ID; at the start only the history can
// speak. A session with rows the Hub collected is never touched.

use super::*;

/// What one incremental refresh read about the sessions of the source.
pub(super) struct RefreshedSessions<'a> {
    pub(super) source_id: Uuid,
    pub(super) current: &'a crate::source_db_reader::SourceDbPositionCheckpoint,
    pub(super) drive_ids: &'a [i64],
    /// The affected drives the source has ended.
    pub(super) drives: &'a [crate::hub_pack::ProjectionDrive],
    pub(super) charge_ids: &'a [i64],
    /// The affected charging processes the source still has open, and the
    /// samples of the affected processes.
    pub(super) open_charges: &'a [crate::source_db_projection::SourceDbChargingProcess],
    pub(super) charge_samples: &'a [crate::source_db_projection::SourceDbCharge],
}

/// Whether the history holds the finished row of this inherited session: with
/// the start that the projection gives it (a charge starts at its first sample
/// when that is earlier than its process), and ending no earlier than its newest
/// position or sample. A row that ends earlier was closed from fewer rows.
fn finished_session_row_in(
    connection: &Connection,
    source: &str,
    vehicle_key: &str,
    drive: bool,
    id: i64,
    start_date_ms: i64,
) -> Result<bool, StoreError> {
    let (first, newest): (Option<i64>, Option<i64>) = connection
        .query_row(
            "SELECT MIN(json_extract(row_json, '$.date_ms')), MAX(json_extract(row_json, '$.date_ms'))
               FROM lifecycle_open_rows
              WHERE source_id = ?1 AND vehicle_id = ?2 AND domain = ?3 AND parent_source_row_id = ?4",
            params![source, vehicle_key, if drive { "position" } else { "charge_sample" }, id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .map_err(StoreError::Query)?;
    let (start_date_ms, sql) = if drive {
        (
            start_date_ms,
            "SELECT EXISTS(SELECT 1 FROM materialised_drives WHERE vehicle_id = ?1 AND drive_id = ?2
                AND json_extract(drive_json, '$.start_date_ms') = ?3
                AND json_extract(drive_json, '$.end_date_ms') >= ?4)",
        )
    } else {
        (
            first.map_or(start_date_ms, |first| first.min(start_date_ms)),
            "SELECT EXISTS(SELECT 1 FROM materialised_charges WHERE vehicle_id = ?1 AND charge_id = ?2
                AND json_extract(charge_json, '$.start_date_ms') = ?3
                AND json_extract(charge_json, '$.end_date_ms') >= ?4)",
        )
    };
    let newest = newest.unwrap_or(start_date_ms);
    connection
        .query_row(sql, params![vehicle_key, id, start_date_ms, newest], |row| row.get(0))
        .map_err(StoreError::Query)
}

/// Retire every inherited session of one vehicle that the source has finished
/// or, as a refresh can tell, deleted. With a refresh, also give a charge that
/// is still open its newer rows. The caller's transaction makes it atomic.
pub(super) fn settle_inherited_sessions_in(
    transaction: &Transaction<'_>,
    vehicle_key: &str,
    refreshed: Option<&RefreshedSessions<'_>>,
) -> Result<(), StoreError> {
    use crate::db::hub_ids::is_hub_id;

    let stored: Option<Vec<u8>> = transaction
        .query_row(
            "SELECT open_session_json FROM vehicle_lifecycle_state WHERE vehicle_id = ?1",
            params![vehicle_key],
            |row| row.get(0),
        )
        .optional()
        .map_err(StoreError::Query)?;
    let Some(stored) = stored else {
        return Ok(());
    };
    let mut state = crate::lifecycle::OpenSessionState::decode(&stored)
        .map_err(|_| StoreError::InvalidLifecycleSession)?;
    let Some(source) = state.imported_open.as_ref().map(|refs| refs.source_id.clone()) else {
        return Ok(());
    };
    if refreshed.is_some_and(|refreshed| refreshed.source_id.to_string() != source) {
        return Ok(());
    }
    let mut changed = false;

    if let Some((id, start)) = state.inherited_drive().map(|drive| (drive.id, drive.start_date_ms))
        && !is_hub_id(id)
        // The seam's rule for an open drive the Hub owns.
        && import_seam_open_drive_in_connection(transaction, vehicle_key)?.is_none()
        && match refreshed {
            Some(refreshed) => {
                refreshed.drives.iter().any(|drive| drive.id == id)
                    || (refreshed.drive_ids.binary_search(&id).is_ok() && !refreshed.current.lists_drive(id))
            }
            None => finished_session_row_in(transaction, &source, vehicle_key, true, id, start)?,
        }
    {
        state.retire_inherited_drive();
        transaction
            .execute(
                "DELETE FROM lifecycle_open_rows WHERE source_id = ?1 AND vehicle_id = ?2
                    AND ((domain = 'drive' AND source_row_id = ?3)
                      OR (domain = 'position' AND parent_source_row_id = ?3))",
                params![source, vehicle_key, id],
            )
            .map_err(StoreError::LifecycleWrite)?;
        changed = true;
    }

    if let Some((id, start)) = state.inherited_charge().map(|charge| (charge.id, charge.start_date_ms))
        && !is_hub_id(id)
        && import_seam_owned_open_charge_in_connection(transaction, vehicle_key)?.is_none()
    {
        let newer = refreshed.and_then(|refreshed| refreshed.open_charges.iter().find(|process| process.id == id));
        // An affected charge that is not open was finished or deleted.
        let gone = match refreshed {
            Some(refreshed) => newer.is_none() && refreshed.charge_ids.binary_search(&id).is_ok(),
            None => finished_session_row_in(transaction, &source, vehicle_key, false, id, start)?,
        };
        if gone || newer.is_some() {
            transaction
                .execute(
                    "DELETE FROM lifecycle_open_rows WHERE source_id = ?1 AND vehicle_id = ?2
                        AND ((domain = 'charge' AND source_row_id = ?3)
                          OR (domain = 'charge_sample' AND parent_source_row_id = ?3))",
                    params![source, vehicle_key, id],
                )
                .map_err(StoreError::LifecycleWrite)?;
            changed = true;
        }
        if gone {
            state.retire_inherited_charge();
        } else if let (Some(process), Some(refreshed)) = (newer, refreshed) {
            let samples: Vec<_> = refreshed
                .charge_samples
                .iter()
                .filter(|sample| sample.charging_process_id == id)
                .cloned()
                .collect();
            insert_open_row(
                transaction, &source, "charging_processes", id, vehicle_key, process.car_id, "charge", None, process,
            )?;
            for sample in &samples {
                insert_open_row(
                    transaction, &source, "charges", sample.id, vehicle_key, process.car_id, "charge_sample",
                    Some(id), sample,
                )?;
            }
            state.refresh_inherited_charge(process, &samples);
        }
    }

    if changed {
        let json = state.encode().map_err(|_| StoreError::InvalidLifecycleSession)?;
        transaction
            .execute(
                "UPDATE vehicle_lifecycle_state SET open_session_json = ?2 WHERE vehicle_id = ?1",
                params![vehicle_key, json],
            )
            .map_err(StoreError::LifecycleWrite)?;
    }
    Ok(())
}

/// The check at the start of always-on recording, for every vehicle: only a
/// finished row in the history retires a session here. A vehicle whose check
/// fails is left as it was, so that it does not stop recording for the others.
pub(super) fn retire_finished_inherited_sessions_in(connection: &Transaction<'_>) -> Result<(), CoverageError> {
    for table in ["vehicle_lifecycle_state", "lifecycle_open_rows", "materialised_drives", "materialised_charges"] {
        if !named_table_present(connection, table)? {
            return Ok(());
        }
    }
    let vehicles = connection
        .prepare("SELECT vehicle_id FROM vehicle_lifecycle_state ORDER BY vehicle_id")?
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    for vehicle in vehicles {
        connection.execute_batch("SAVEPOINT retire_inherited")?;
        if let Err(error) = settle_inherited_sessions_in(connection, &vehicle, None) {
            connection.execute_batch("ROLLBACK TO retire_inherited")?;
            let kind = match error {
                StoreError::InvalidLifecycleSession => "invalid lifecycle state",
                _ => "store",
            };
            tracing::warn!(
                vehicle_id = %vehicle,
                error_kind = %kind,
                "always-on start left the vehicle's inherited session as it was"
            );
        }
        connection.execute_batch("RELEASE retire_inherited")?;
    }
    Ok(())
}
