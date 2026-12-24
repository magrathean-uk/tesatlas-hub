// SPDX-License-Identifier: AGPL-3.0-only

//! Editing a sealed physical stage before it is published (M03-T21): the
//! import seam's plan for the negotiated 1.4 route. The stage stays sealed;
//! its accounting is worked out again and bounded in the same transaction,
//! so the content digest a publication derives covers exactly the edit.

use rusqlite::{OptionalExtension, Transaction, TransactionBehavior, params};
use serde::{Serialize, de::DeserializeOwned};

use super::{
    META_PAYLOAD_BYTES, META_ROW_COUNT, STAGE_JOURNAL_RECORD_BYTES, STAGE_PAGE_BYTES,
    STAGE_PAGE_WRITE_SLACK_BYTES, SourceDbStage, SourceDbStageError, SourceDbStageFormat,
    SourceDbStageLimits, SourceDbStageState, SourceDbStageTable, encode_row, map_write_error,
    stage_available_bytes, write_meta,
};

/// A child table whose parent and instant the seam reads without decoding
/// the row: positions (drive) and charges (charging process).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StageChildTable {
    Positions,
    Charges,
}

impl StageChildTable {
    const fn scan_sql(self) -> &'static str {
        match self {
            Self::Positions => {
                "SELECT source_id, json_extract(row_json, '$.drive_id'),
                        json_extract(row_json, '$.date_pg_us')
                   FROM stage_rows WHERE table_name = 'positions' ORDER BY source_id"
            }
            Self::Charges => {
                "SELECT source_id, json_extract(row_json, '$.charging_process_id'),
                        json_extract(row_json, '$.date_pg_us')
                   FROM stage_rows WHERE table_name = 'charges' ORDER BY source_id"
            }
        }
    }
}

/// One open edit of a sealed physical stage.
pub(crate) struct SealedStageEdit<'a> {
    transaction: Transaction<'a>,
}

impl SourceDbStage {
    /// Complete a direct capture on the private image decoded from the verified
    /// predecessor. The caller has visited every reused position in disjoint
    /// unchanged ranges. The open capture contains every other row, including
    /// the complete contents of each changed range. Each key must already be
    /// present, so equal total counts also exclude an unnoticed deletion.
    ///
    /// Only overwrite equal-length cells. A different key, width, or a large
    /// edit takes the ordinary fresh-capture path with no edits committed.
    pub(crate) fn try_correct_capture(
        &mut self,
        incoming: &SourceDbStage,
        reused_positions: u64,
    ) -> Result<bool, SourceDbStageError> {
        const MAX_CHANGES: usize = 256;
        const MAX_BYTES: u64 = 512 * 1024;
        let original = self.stats()?;
        let partial = incoming.stats()?;
        if !self.writable
            || self.fresh_seal.is_some()
            || !self.file_name.to_str().is_some_and(super::direct_capture_file)
            || self.format != SourceDbStageFormat::PhysicalV3
            || incoming.format != self.format
            || original.state != SourceDbStageState::Sealed
            || partial.state != SourceDbStageState::Open
            || partial.limits != original.limits
            || reused_positions == 0
            || partial.row_count.checked_add(reused_positions) != Some(original.row_count)
        {
            return Ok(false);
        }
        let image = self.capture_image()?;
        incoming.verify_path_identity()?;
        incoming.verify_accounting(partial)?;
        incoming.verify_integrity()?;
        let mut corrections = Vec::new();
        let mut bytes = 0_u64;
        {
            let mut select = incoming.connection.prepare(
                "SELECT table_name, source_id, row_json, encoded_bytes FROM stage_rows
                 ORDER BY table_name, source_id",
            )?;
            let mut previous = self.connection.prepare(
                "SELECT encoded_bytes = ?3 AND length(CAST(row_json AS BLOB)) = ?3,
                        row_json = ?4 FROM stage_rows WHERE table_name = ?1 AND source_id = ?2",
            )?;
            let mut rows = select.query([])?;
            while let Some(row) = rows.next()? {
                let table: String = row.get(0)?;
                let id: i64 = row.get(1)?;
                let json: String = row.get(2)?;
                let length: i64 = row.get(3)?;
                if usize::try_from(length).ok() != Some(json.len()) {
                    return Err(SourceDbStageError::InvalidStoredAccounting);
                }
                let found: Option<(bool, bool)> = previous
                    .query_row(params![table, id, length, json], |r| Ok((r.get(0)?, r.get(1)?)))
                    .optional()?;
                match found {
                    Some((true, true)) => continue,
                    Some((true, false)) => {}
                    _ => return Ok(false),
                }
                bytes = bytes.saturating_add(json.len() as u64);
                if corrections.len() == MAX_CHANGES || bytes > MAX_BYTES {
                    return Ok(false);
                }
                corrections.push((table, id, json));
            }
        }
        if corrections.is_empty() {
            return Ok(false);
        }
        // Use the two-tree bound even for a change outside the charge index.
        let bound = super::stage_page_write_bound(
            SourceDbStageTable::Charges,
            corrections.len() as u64,
            bytes,
            self.file_bytes()?,
        );
        super::ensure_stage_room(
            &self.directory.path,
            bound.saturating_add(original.limits.minimum_free_bytes),
        )?;
        self.verify_integrity()?;
        if self.capture_image()? != image {
            return Err(SourceDbStageError::KeptArchiveInvalid("the correction base changed"));
        }
        let secure: i64 = self.connection.pragma_update_and_check(
            None, "secure_delete", true, |row| row.get(0),
        )?;
        if secure != 1 || self.connection.query_row(
            "PRAGMA freelist_count", [], |row| row.get::<_, i64>(0),
        )? != 0 {
            return Ok(false);
        }
        let transaction = self.connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let pages: i64 = transaction.query_row("PRAGMA page_count", [], |row| row.get(0))?;
        for (table, id, json) in &corrections {
            if transaction.execute(
                "UPDATE stage_rows SET row_json = ?3 WHERE table_name = ?1 AND source_id = ?2
                 AND encoded_bytes = length(CAST(?3 AS BLOB))",
                params![table, id, json],
            )? != 1 {
                return Err(SourceDbStageError::InvalidStoredAccounting);
            }
        }
        if transaction.query_row("PRAGMA page_count", [], |row| row.get::<_, i64>(0))? != pages
            || transaction.query_row("PRAGMA freelist_count", [], |row| row.get::<_, i64>(0))? != 0
        {
            transaction.rollback()?;
            return Ok(false);
        }
        crate::durability_fault::check(crate::durability_fault::DurabilityFaultPoint::StagePageCommit)
            .map_err(SourceDbStageError::Durability)?;
        transaction.commit().map_err(|error| map_write_error(error, original.limits.max_stage_bytes))?;
        self.verify_accounting(original)?;
        self.verify_integrity()?;
        self.fresh_seal = Some(self.capture_image()?);
        Ok(true)
    }

    // The overlap is edited in a single DELETE-journal transaction. Even
    // removing rows can journal the entire original stage. SQLite journals
    // each old page once. Allow a fresh sector-aligned header on every
    // spill, including padding (at most one page each on our Unix VFS).
    // Recalculate on every attempt, after the working copy is on disk.
    fn reserve_sealed_edit(&self, limits: SourceDbStageLimits) -> Result<(), SourceDbStageError> {
        let existing = self.file_bytes()?;
        let required = existing
            .div_ceil(STAGE_PAGE_BYTES)
            .checked_mul(STAGE_JOURNAL_RECORD_BYTES + 2 * STAGE_PAGE_BYTES)
            .and_then(|bytes| bytes.checked_add(STAGE_PAGE_WRITE_SLACK_BYTES))
            .and_then(|bytes| bytes.checked_add(limits.minimum_free_bytes))
            .ok_or(SourceDbStageError::StageCapacityOverflow)?;
        let available = stage_available_bytes(&self.directory.path)?;
        let growth =
            available
                .checked_sub(required)
                .ok_or(SourceDbStageError::InsufficientFreeSpace {
                    required,
                    available,
                })?;
        // New pages have no preimage. Bound growth separately so it cannot
        // spend the journal allowance, even when the stage cap is generous.
        let pages = limits.max_stage_bytes.min(existing.saturating_add(growth)) / STAGE_PAGE_BYTES;
        if pages == 0 || existing > pages * STAGE_PAGE_BYTES {
            return Err(SourceDbStageError::PersistedBoundsExceeded);
        }
        let pages = i64::try_from(pages).expect("validated page limit");
        let applied: i64 =
            self.connection
                .pragma_update_and_check(None, "max_page_count", pages, |row| row.get(0))?;
        if applied <= 0 || applied > pages {
            return Err(SourceDbStageError::PersistedBoundsExceeded);
        }
        Ok(())
    }

    /// Edits this sealed physical stage in one transaction: `edit` reads and
    /// changes rows, then the row count and payload bytes are counted again,
    /// checked against the stage's limits and recorded. Any error rolls the
    /// whole edit back.
    pub(crate) fn edit_sealed<E: From<SourceDbStageError>>(
        &mut self,
        edit: impl FnOnce(&SealedStageEdit<'_>) -> Result<(), E>,
    ) -> Result<(), E> {
        if !self.writable {
            return Err(SourceDbStageError::StageReadOnly.into());
        }
        let format = self.format()?;
        if format != SourceDbStageFormat::PhysicalV3 {
            return Err(SourceDbStageError::TableFormatMismatch {
                format: format.as_str(),
                table: "stage_rows",
            }
            .into());
        }
        let stats = self.stats()?;
        if stats.state != SourceDbStageState::Sealed {
            return Err(SourceDbStageError::StageNotSealed.into());
        }
        self.reserve_sealed_edit(stats.limits)?;
        self.fresh_seal = None;
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(SourceDbStageError::from)?;
        let editor = SealedStageEdit { transaction };
        edit(&editor)?;
        let transaction = editor.transaction;
        let (rows, bytes): (i64, i64) = transaction
            .query_row(
                "SELECT COUNT(*), COALESCE(SUM(encoded_bytes), 0) FROM stage_rows",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .map_err(SourceDbStageError::from)?;
        let rows = u64::try_from(rows).map_err(|_| SourceDbStageError::InvalidStoredAccounting)?;
        let bytes = u64::try_from(bytes).map_err(|_| SourceDbStageError::InvalidStoredAccounting)?;
        if rows > stats.limits.max_rows {
            return Err(SourceDbStageError::RowLimitExceeded {
                maximum: stats.limits.max_rows,
            }
            .into());
        }
        if bytes > stats.limits.max_stage_bytes {
            return Err(SourceDbStageError::PayloadByteLimitExceeded {
                maximum: stats.limits.max_stage_bytes,
            }
            .into());
        }
        write_meta(&transaction, META_ROW_COUNT, rows)?;
        write_meta(&transaction, META_PAYLOAD_BYTES, bytes)?;
        transaction
            .commit()
            .map_err(|error| map_write_error(error, stats.limits.max_stage_bytes))?;
        #[cfg(test)]
        crate::hub_pack::record_verification("stage-write", self.path.display(), true);
        Ok(())
    }
}

impl SealedStageEdit<'_> {
    /// Every row of one table, decoded, in id order. For the small tables
    /// only: drives, charging processes, addresses and geofences.
    pub(crate) fn rows<T: DeserializeOwned>(
        &self,
        table: SourceDbStageTable,
    ) -> Result<Vec<(i64, T)>, SourceDbStageError> {
        let mut statement = self.transaction.prepare(
            "SELECT source_id, row_json FROM stage_rows WHERE table_name = ?1 ORDER BY source_id",
        )?;
        let rows = statement
            .query_map([table.as_str()], |row| {
                Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
            })?
            .map(|row| {
                let (source_id, json) = row?;
                let value = serde_json::from_str(&json).map_err(|source| {
                    SourceDbStageError::StoredRowDecode {
                        table: table.as_str(),
                        source_id,
                        source,
                    }
                })?;
                Ok((source_id, value))
            })
            .collect::<Result<Vec<_>, SourceDbStageError>>()?;
        Ok(rows)
    }

    /// Each child row's id, parent and instant (PostgreSQL microseconds), in
    /// id order, read inside SQLite without decoding the row. `visit` must not
    /// change the stage; it collects what to change.
    pub(crate) fn for_each_child(
        &self,
        table: StageChildTable,
        visit: &mut dyn FnMut(i64, Option<i64>, i64),
    ) -> Result<(), SourceDbStageError> {
        let mut statement = self.transaction.prepare(table.scan_sql())?;
        let mut rows = statement.query([])?;
        while let Some(row) = rows.next()? {
            visit(row.get(0)?, row.get(1)?, row.get(2)?);
        }
        Ok(())
    }

    /// One row, decoded.
    pub(crate) fn get<T: DeserializeOwned>(
        &self,
        table: SourceDbStageTable,
        source_id: i64,
    ) -> Result<Option<T>, SourceDbStageError> {
        let json: Option<String> = self
            .transaction
            .query_row(
                "SELECT row_json FROM stage_rows WHERE table_name = ?1 AND source_id = ?2",
                params![table.as_str(), source_id],
                |row| row.get(0),
            )
            .optional()?;
        json.map(|json| {
            serde_json::from_str(&json).map_err(|source| SourceDbStageError::StoredRowDecode {
                table: table.as_str(),
                source_id,
                source,
            })
        })
        .transpose()
    }

    /// Writes one row, replacing any row with the same id.
    pub(crate) fn put<T: Serialize>(
        &self,
        table: SourceDbStageTable,
        source_id: i64,
        value: &T,
    ) -> Result<(), SourceDbStageError> {
        if source_id <= 0 {
            return Err(SourceDbStageError::InvalidSourceId);
        }
        let json = encode_row(value)?;
        let bytes = i64::try_from(json.len()).map_err(|_| SourceDbStageError::InvalidStoredAccounting)?;
        self.transaction.execute(
            "INSERT INTO stage_rows(table_name, source_id, row_json, encoded_bytes)
             VALUES(?1, ?2, ?3, ?4)
             ON CONFLICT(table_name, source_id) DO UPDATE
                SET row_json = excluded.row_json, encoded_bytes = excluded.encoded_bytes",
            params![table.as_str(), source_id, json, bytes],
        )?;
        Ok(())
    }

    /// Removes one row, if present.
    pub(crate) fn delete(
        &self,
        table: SourceDbStageTable,
        source_id: i64,
    ) -> Result<(), SourceDbStageError> {
        self.transaction.execute(
            "DELETE FROM stage_rows WHERE table_name = ?1 AND source_id = ?2",
            params![table.as_str(), source_id],
        )?;
        Ok(())
    }

    /// The position whose instant is nearest `at_pg_us` (the earlier on a
    /// tie, then the lower id), if the stage holds any.
    pub(crate) fn nearest_position(&self, at_pg_us: i64) -> Result<Option<i64>, SourceDbStageError> {
        let mut statement = self.transaction.prepare(
            "SELECT source_id, json_extract(row_json, '$.date_pg_us')
               FROM stage_rows WHERE table_name = 'positions'",
        )?;
        let mut rows = statement.query([])?;
        let mut nearest = None;
        while let Some(row) = rows.next()? {
            let id = row.get::<_, i64>(0)?;
            let instant = row.get::<_, i64>(1)?;
            let candidate = (instant.abs_diff(at_pg_us), instant, id);
            if nearest.is_none_or(|best| candidate < best) {
                nearest = Some(candidate);
            }
        }
        Ok(nearest.map(|(_, _, id)| id))
    }
}
