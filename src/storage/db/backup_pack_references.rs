// SPDX-License-Identifier: AGPL-3.0-only

// What an encrypted backup and a restore ask the catalogue about its packs:
// the referenced set a backup carries, and two forms of `catalogue_check`, one
// a stopping run can end and one for a tree whose packs are hashed elsewhere.

/// The digests of the pack objects that `repair` keeps at `now_ms` because the
/// catalogue names them: every referenced one, those of a replaced head that
/// wait out their delete grace, and those an unfinished handback reserved.
/// `None` means a reservation this build cannot read; `repair` then keeps all.
pub(crate) fn pack_digests_repair_keeps(
    connection: &Connection,
    now_ms: i64,
) -> Result<Option<HashSet<String>>, StoreError> {
    let Some(reserved) = handback_candidate_files_in(connection)? else {
        return Ok(None);
    };
    let cutoff_ms = now_ms.saturating_sub(RETIRED_LINEAGE_PACK_DELETE_GRACE_MS);
    let mut kept: HashSet<String> = referenced_pack_rows_at(connection, cutoff_ms)?
        .into_iter()
        .map(|(digest, _, _)| digest)
        .collect();
    kept.extend(reserved.iter().filter_map(|path| {
        let name = path.strip_prefix("sha256").ok()?.to_str()?;
        name.strip_suffix(".sqlite.zst").map(str::to_owned)
    }));
    Ok(Some(kept))
}

impl HubBackupSnapshot<'_> {
    /// Digest and size of every pack `copied`, the catalogue copy taken under
    /// this snapshot, references, in digest order: the set a directory backup
    /// copies. Each must lie in the live store at its recorded size, so a
    /// missing pack refuses the backup before anything is written.
    pub(crate) fn referenced_packs(
        &self,
        copied: &Connection,
    ) -> Result<Vec<(String, u64)>, StoreError> {
        self.store
            .packs_present(referenced_pack_rows_at(copied, self.selection_time_ms)?)
    }
}

impl HubStore {
    /// The packs the live catalogue references now: how many, and their bytes.
    pub(crate) fn referenced_pack_totals(&self) -> Result<(u64, u64), StoreError> {
        let rows = referenced_pack_rows_at(
            &self.open_read_only_connection()?,
            retired_lineage_clock_ms()?,
        )?;
        let (mut count, mut total) = (0_u64, 0_u64);
        for (_, _, bytes) in rows {
            let bytes = u64::try_from(bytes).map_err(|_| StoreError::PackSizeTooLarge)?;
            count += 1;
            total = total
                .checked_add(bytes)
                .ok_or(StoreError::BackupCapacityOverflow)?;
        }
        Ok((count, total))
    }

    /// [`Self::catalogue_check`] for a run that can be stopped: false once
    /// `stopped` is set, which is asked while SQLite checks the catalogue and
    /// between the chunks of every pack.
    pub(crate) fn catalogue_check_unless(
        &self,
        stopped: &std::sync::Arc<std::sync::atomic::AtomicBool>,
    ) -> Result<bool, StoreError> {
        let is_stopped = || stopped.load(std::sync::atomic::Ordering::SeqCst);
        let mut connection = self.open_read_only_connection()?;
        let flag = std::sync::Arc::clone(stopped);
        connection
            .progress_handler(
                1_000,
                Some(move || flag.load(std::sync::atomic::Ordering::SeqCst)),
            )
            .map_err(StoreError::Query)?;
        let checked = catalogue_quick_check_label(&connection);
        drop(connection);
        if is_stopped() {
            return Ok(false);
        }
        checked?;
        self.readiness_check()?;
        let rows = referenced_pack_rows_at(
            &self.open_read_only_connection()?,
            retired_lineage_clock_ms()?,
        )?;
        for (sha256, _) in self.packs_present(rows)? {
            let path = self.packs_dir.join("sha256").join(format!("{sha256}.sqlite.zst"));
            match sha256_file_hex_cancellable(&path, &is_stopped)? {
                None => return Ok(false),
                Some(actual) if actual == sha256 => {}
                Some(_) => return Err(StoreError::CatalogPackDigestMismatch { path }),
            }
        }
        Ok(true)
    }

    /// [`Self::catalogue_check`] without reading a pack: every referenced one
    /// must be there under its name at its recorded size. For a restored tree,
    /// whose files are all hashed against their names once, last.
    ///
    /// `backup_ms` is when the backup was made. A clock behind it counts as
    /// that moment: a replaced head that had expired by then is still a row,
    /// but the backup left its packs out.
    pub(crate) fn catalogue_check_without_pack_digests(
        &self,
        backup_ms: i64,
    ) -> Result<(), StoreError> {
        self.quick_check()?;
        self.readiness_check()?;
        let rows = referenced_pack_rows_at(
            &self.open_read_only_connection()?,
            retired_lineage_clock_ms()?.max(backup_ms),
        )?;
        self.packs_present(rows).map(drop)
    }

    /// The digests and sizes of `rows`, each checked as a regular file under
    /// its canonical name in this store at its recorded size.
    fn packs_present(
        &self,
        rows: Vec<(String, String, i64)>,
    ) -> Result<Vec<(String, u64)>, StoreError> {
        rows.into_iter()
            .map(|(sha256, relative_path, compressed_bytes)| {
                if !is_sha256_hex(&sha256)
                    || relative_path != format!("/v1/packs/sha256/{sha256}.sqlite.zst")
                {
                    return Err(StoreError::UnsafeStoredPackPath);
                }
                self.verify_catalogued_pack_file_metadata(&sha256, compressed_bytes)?;
                let bytes =
                    u64::try_from(compressed_bytes).map_err(|_| StoreError::PackSizeTooLarge)?;
                Ok((sha256, bytes))
            })
            .collect()
    }
}
