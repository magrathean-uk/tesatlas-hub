// SPDX-License-Identifier: AGPL-3.0-only

impl HubStore {
    /// When the newest stream request or session of the window that was never
    /// completed began, or `None`. A killed process leaves such rows for good,
    /// so the doctor compares this time with the last successful subscription:
    /// only a row newer than that is still a fault.
    pub(crate) fn last_unresolved_stream_start_since(
        &self,
        since_ms: i64,
    ) -> Result<Option<i64>, StoreError> {
        self.open_read_only_connection()?
            .query_row(
                "SELECT MAX(started_at_ms) FROM (
                     SELECT started_at_ms FROM outbound_request_receipts
                      WHERE transport = 'stream' AND outcome = 'started' AND started_at_ms >= ?1
                     UNION ALL
                     SELECT started_at_ms FROM stream_session_receipts
                      WHERE outcome = 'started' AND started_at_ms >= ?1
                 )",
                params![since_ms],
                |row| row.get(0),
            )
            .map_err(StoreError::StreamSessionReceipt)
    }
}
