// SPDX-License-Identifier: AGPL-3.0-only

/// Where the address lookups stand, as counts: no job, car or position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AddressLookupCounts {
    /// Queued or being looked up, and not failed so far.
    pub(crate) waiting: u64,
    pub(crate) retrying: u64,
    /// Finished jobs whose drive or charge has no address at that field.
    pub(crate) closed_without_address: u64,
    /// The stored error text of the retry that failed last. It may name a
    /// configuration fault: show its class only.
    pub(crate) last_error: Option<String>,
}

/// How long a job waits after its `attempts`th attempt failed.
fn address_retry_delay_ms(attempts: u32) -> i64 {
    let seconds = 5_u64
        .saturating_mul(1_u64 << attempts.min(14))
        .min(24 * 60 * 60);
    i64::try_from(seconds.saturating_mul(1000)).unwrap_or(i64::MAX)
}

impl HubStore {
    pub(crate) fn address_lookup_counts(&self) -> Result<AddressLookupCounts, StoreError> {
        let mut connection = self.open_read_only_connection()?;
        // One read transaction: the counts and the error describe the same moment.
        let connection = connection.transaction().map_err(StoreError::Begin)?;
        let count = |sql: &str| {
            connection
                .query_row(sql, [], |row| row.get::<_, i64>(0))
                .map(|count| u64::try_from(count).unwrap_or(0))
                .map_err(StoreError::Query)
        };
        let waiting = count(
            "SELECT COUNT(*) FROM address_enrichment_jobs
             WHERE status = 'pending' OR (status = 'running' AND last_error IS NULL)",
        )?;
        let retrying = count(
            "SELECT COUNT(*) FROM address_enrichment_jobs
             WHERE status = 'retry' OR (status = 'running' AND last_error IS NOT NULL)",
        )?;
        let closed_without_address = count(
            "SELECT
                (SELECT COUNT(*) FROM address_enrichment_jobs AS job
                 JOIN materialised_drives AS drive
                   ON drive.vehicle_id = job.vehicle_id AND drive.drive_id = job.target_id
                 WHERE job.status = 'complete' AND job.target_type = 'drive'
                   AND json_extract(drive.drive_json, '$.' || job.field) IS NULL)
              + (SELECT COUNT(*) FROM address_enrichment_jobs AS job
                 JOIN materialised_charges AS charge
                   ON charge.vehicle_id = job.vehicle_id AND charge.charge_id = job.target_id
                 WHERE job.status = 'complete' AND job.target_type = 'charge'
                   AND json_extract(charge.charge_json, '$.' || job.field) IS NULL)",
        )?;
        // A job keeps no time of its failure: it is the next attempt less the delay.
        // A running job keeps the error and the next attempt of its last failure,
        // and its claim has raised `attempts` by one since.
        let mut statement = connection
            .prepare(
                "SELECT attempts - (status = 'running'), next_attempt_ms, last_error
                 FROM address_enrichment_jobs
                 WHERE status IN ('retry', 'running') AND last_error IS NOT NULL",
            )
            .map_err(StoreError::Query)?;
        let mut rows = statement.query([]).map_err(StoreError::Query)?;
        let mut last: Option<(i64, String)> = None;
        while let Some(row) = rows.next().map_err(StoreError::Query)? {
            let attempts = u32::try_from(row.get::<_, i64>(0).map_err(StoreError::Query)?)
                .unwrap_or(u32::MAX);
            let failed_at_ms = row
                .get::<_, i64>(1)
                .map_err(StoreError::Query)?
                .saturating_sub(address_retry_delay_ms(attempts));
            if last.as_ref().is_none_or(|(at, _)| failed_at_ms > *at) {
                last = Some((failed_at_ms, row.get(2).map_err(StoreError::Query)?));
            }
        }
        Ok(AddressLookupCounts {
            waiting,
            retrying,
            closed_without_address,
            last_error: last.map(|(_, error)| error),
        })
    }
}
