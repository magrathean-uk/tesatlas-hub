// SPDX-License-Identifier: AGPL-3.0-only

// The background full rebuild's own record (progress while it runs, the last
// result, the next scheduled attempt). One metadata row, separate from the
// refresh result so an earlier Hub still reads that row unchanged.

#[cfg(unix)]
const HISTORY_REBUILD_STATE_KEY: &str = "history_rebuild_state";

#[cfg(unix)]
impl HubStore {
    /// The rebuild record; a Hub that never rebuilt has the empty one.
    pub fn history_rebuild_state(
        &self,
    ) -> Result<crate::runtime::history_rebuild::HistoryRebuildState, StoreError> {
        Ok(metadata_value_in(&self.open_read_only_connection()?, HISTORY_REBUILD_STATE_KEY)?
            .map(|value| serde_json::from_str(&value).map_err(|_| StoreError::ImportGenerationConflict))
            .transpose()?
            .unwrap_or_default())
    }

    /// The source rows the published history was built from, as its stored
    /// checkpoint counts them; none when the history has no usable checkpoint.
    pub fn history_rebuild_source_rows(&self, vehicle_id: Uuid) -> Result<Option<u64>, StoreError> {
        Ok(self
            .history_refresh_basis(vehicle_id)?
            .map(|(_, checkpoint)| checkpoint.source_rows()))
    }

    /// Whether any App device is paired and not revoked or expired at
    /// `now_ms`: the only readers of the App's sync packs.
    pub fn has_active_paired_device(&self, now_ms: i64) -> Result<bool, StoreError> {
        self.open_read_only_connection()?
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM paired_devices
                  WHERE revoked_at_ms IS NULL AND expires_at_ms > ?1)",
                params![now_ms],
                |row| row.get(0),
            )
            .map_err(StoreError::Query)
    }

    /// Whether any of `device_ids` is paired and not revoked or expired at
    /// `now_ms`.
    pub fn has_active_paired_device_among(&self, device_ids: &[Uuid], now_ms: i64) -> Result<bool, StoreError> {
        if device_ids.is_empty() {
            return Ok(false);
        }
        let connection = self.open_read_only_connection()?;
        let mut statement = connection
            .prepare_cached(
                "SELECT EXISTS(SELECT 1 FROM paired_devices
                  WHERE device_id = ?1 AND revoked_at_ms IS NULL AND expires_at_ms > ?2)",
            )
            .map_err(StoreError::Query)?;
        for device_id in device_ids {
            let active: bool = statement
                .query_row(params![device_id.to_string(), now_ms], |row| row.get(0))
                .map_err(StoreError::Query)?;
            if active {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// The incremental refresh has brought the JSON read model ahead of the
    /// last full import (the App's sync packs are bound to that import) and
    /// no full import has reconciled it since.
    pub fn history_refresh_view_is_ahead(&self, vehicle_id: Uuid) -> Result<bool, StoreError> {
        let connection = self.open_read_only_connection()?;
        let Some((binding, _)) = history_refresh_checkpoint_in(&connection, vehicle_id)? else {
            return Ok(false);
        };
        Ok(current_history_refresh_view_in(&connection, &vehicle_id.to_string())?
            .is_some_and(|view| !view.superseded && view.binding == binding))
    }

    /// Change the rebuild record in one transaction. An unreadable stored row
    /// is replaced: it holds progress and pacing only, never history.
    pub fn update_history_rebuild_state(
        &self,
        change: impl FnOnce(&mut crate::runtime::history_rebuild::HistoryRebuildState),
    ) -> Result<(), StoreError> {
        let mut connection = self.open()?;
        let transaction = connection.transaction().map_err(StoreError::Begin)?;
        let mut state = metadata_value_in(&transaction, HISTORY_REBUILD_STATE_KEY)?
            .and_then(|value| serde_json::from_str(&value).ok())
            .unwrap_or_default();
        change(&mut state);
        let value = serde_json::to_string(&state).map_err(StoreError::SerializeLifecycleRow)?;
        put_metadata_in(&transaction, HISTORY_REBUILD_STATE_KEY, &value)?;
        transaction.commit().map_err(StoreError::LifecycleWrite)
    }
}
