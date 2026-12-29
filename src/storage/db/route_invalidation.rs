// SPDX-License-Identifier: AGPL-3.0-only

//! A marker per vehicle that changes whenever source drive routes are
//! dropped or rewritten, so that a route backfill which started earlier does
//! not store what it read before.

use super::*;

fn drive_route_invalidation_key(vehicle_id: Uuid) -> String {
    format!("drive_route_invalidation:{vehicle_id}")
}

/// Call in the transaction that drops or rewrites source routes of the
/// vehicle, or could have but found none stored. A new value each time, so a
/// source that changes and changes back does not look untouched.
pub(super) fn mark_drive_routes_invalidated_in(connection: &Connection, vehicle_id: Uuid) -> Result<(), StoreError> {
    put_metadata_in(connection, &drive_route_invalidation_key(vehicle_id), &Uuid::new_v4().to_string())
}

impl HubStore {
    /// `None` before the first invalidation.
    pub(crate) fn drive_route_invalidation(&self, vehicle_id: Uuid) -> Result<Option<String>, StoreError> {
        metadata_value_in(&self.open_read_only_connection()?, &drive_route_invalidation_key(vehicle_id))
    }
}
