// SPDX-License-Identifier: AGPL-3.0-only

//! The imported drives that have no route: how many wait for one, how many
//! never get one, and the list of those too large for the backfill.

use super::*;

/// The drives an import brought that have neither a stored route nor positions
/// of their own, by what can still bring the route. `status` reports it and the
/// take-over reads `waiting`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedDriveRoutes {
    /// A backfill from the source can still bring these.
    pub waiting: u64,
    /// Over the backfill's limits for one drive, when it last read them.
    pub too_large: u64,
    /// The import seam merged these with another drive: no backfill can.
    pub merged: u64,
    /// What stops the backfill now, while some wait: `recording`,
    /// `drive_repair` or `open_window`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub held_by: Option<&'static str>,
}

pub(super) fn oversized_drive_routes_key(vehicle_key: &str) -> String {
    format!("oversized_drive_routes:{vehicle_key}")
}

/// The drives of the vehicle whose route the backfill found over its limits for
/// one drive, longest unread first. It orders the reads, and `status` and the
/// take-over, which are other processes, count from it. A drive listed here
/// that no longer misses a route means nothing: every reader intersects the
/// list with those that do. A value that does not read back counts as empty.
pub(super) fn oversized_drive_routes_in(connection: &Connection, vehicle_key: &str) -> Result<Vec<i64>, StoreError> {
    Ok(metadata_value_in(connection, &oversized_drive_routes_key(vehicle_key))?
        .and_then(|value| serde_json::from_str(&value).ok())
        .unwrap_or_default())
}

fn put_oversized_drive_routes_in(connection: &Connection, vehicle_key: &str, drives: &[i64]) -> Result<(), StoreError> {
    let value = serde_json::to_string(drives).map_err(StoreError::SerializeLifecycleRow)?;
    put_metadata_in(connection, &oversized_drive_routes_key(vehicle_key), &value)
}

/// The drives `gone` names are not oversized any more, as far as is known:
/// their route is being stored, or the source changed their positions.
pub(super) fn forget_oversized_routes_in(
    connection: &Connection,
    vehicle_key: &str,
    gone: impl Fn(i64) -> bool,
) -> Result<(), StoreError> {
    let mut drives = oversized_drive_routes_in(connection, vehicle_key)?;
    let listed = drives.len();
    drives.retain(|id| !gone(*id));
    if drives.len() == listed {
        return Ok(());
    }
    put_oversized_drive_routes_in(connection, vehicle_key, &drives)
}

/// Puts the drive at the end of the list.
pub(super) fn defer_oversized_route_in(connection: &Connection, vehicle_key: &str, drive_id: i64) -> Result<(), StoreError> {
    let mut drives = oversized_drive_routes_in(connection, vehicle_key)?;
    drives.retain(|id| *id != drive_id);
    drives.push(drive_id);
    put_oversized_drive_routes_in(connection, vehicle_key, &drives)
}

/// Whether the route's JSON is within the limit of the route table. A position
/// takes less than 2 KiB, so only a long route is measured.
pub(super) fn drive_route_fits((_, positions): &DriveRoute) -> bool {
    struct Counted(u64);
    impl std::io::Write for Counted {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0 += bytes.len() as u64;
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let limit = drive_route_max_json_bytes().unsigned_abs();
    if positions.len() as u64 * 2_048 <= limit {
        return true;
    }
    let mut counted = Counted(0);
    // A route that does not serialise is refused where it is stored.
    serde_json::to_writer(&mut counted, positions).is_err() || counted.0 <= limit
}

impl HubStore {
    /// The backfill found this drive over its limit for one drive. It stays
    /// without a route and is read again after every other one.
    pub(crate) fn defer_oversized_route(&self, vehicle_id: Uuid, drive_id: i64) -> Result<(), StoreError> {
        let mut connection = self.open()?;
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(StoreError::Begin)?;
        defer_oversized_route_in(&transaction, &vehicle_id.to_string(), drive_id)?;
        transaction.commit().map_err(StoreError::LifecycleWrite)
    }

    /// See [`ImportedDriveRoutes`]. It counts the drives a backfill could
    /// bring: those an import names and, without an import seam, every source
    /// drive of a history with a refresh checkpoint. It answers also while the
    /// backfill is held, which is when the owner needs it.
    pub fn imported_drive_routes(&self, vehicle_id: Uuid) -> Result<ImportedDriveRoutes, StoreError> {
        if vehicle_id.is_nil() {
            return Err(StoreError::NilVehicleId);
        }
        let mut connection = self.open_read_only_connection()?;
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Deferred)
            .map_err(StoreError::Begin)?;
        let key = vehicle_id.to_string();
        let imported = durable_prior_imported_ids_in_connection(&transaction, &key, SourceDbProjectionStateEntity::Drive)?;
        let (merged, every) = if import_seam_present_in_connection(&transaction, &key)? {
            (merged_source_drives(&seam_links_in_connection(&transaction, &key, "drive")?), false)
        } else {
            let checkpoint = metadata_value_in(&transaction, &history_position_checkpoint_key(vehicle_id))?;
            (HashSet::new(), checkpoint.is_some())
        };
        let oversized: HashSet<i64> = oversized_drive_routes_in(&transaction, &key)?.into_iter().collect();
        let mut counts = ImportedDriveRoutes::default();
        for drive in drive_ids_without_route_in(&transaction, vehicle_id, u32::MAX, |_| true)? {
            if !every && !imported.contains(&drive) && !import_inventory_contains_closed_drive(&transaction, &key, drive)? {
                continue;
            }
            if merged.contains(&drive) {
                counts.merged += 1;
            } else if oversized.contains(&drive) {
                counts.too_large += 1;
            } else {
                counts.waiting += 1;
            }
        }
        if counts.waiting > 0 {
            counts.held_by = match drive_route_backfill_in(&transaction, vehicle_id) {
                Ok(RouteBackfill::Held) if drive_repair_layer_in(&transaction, vehicle_id)?.is_some() => {
                    Some("drive_repair")
                }
                Ok(RouteBackfill::Held) => Some("open_window"),
                Ok(_) => None,
                Err(StoreError::AlwaysOnRecorder { .. }) => Some("recording"),
                Err(error) => return Err(error),
            };
        }
        Ok(counts)
    }
}
