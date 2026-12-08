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
            .history_refresh_checkpoint(vehicle_id)?
            .map(|(_, checkpoint)| checkpoint.source_rows()))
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
