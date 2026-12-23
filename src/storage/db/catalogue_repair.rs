// SPDX-License-Identifier: AGPL-3.0-only

impl HubStore {
    /// Check database integrity, report quarantined lifecycle state, and remove
    /// orphaned transport packs, preserving catalogue references, backup pins
    /// and handback reservations.
    ///
    /// A quarantine is evidence of a semantic projection failure. Clearing it
    /// without reconstructing from the immutable journal would make a damaged
    /// cursor appear healthy, so this safe repair deliberately preserves it.
    ///
    /// The pass also drops the sealed successor of every rotation grace window
    /// that has ended, so a rotated device that never authenticates again does
    /// not keep one in the catalogue.
    pub fn repair(&self) -> Result<RepairReport, StoreError> {
        self.repair_at(retired_lineage_clock_ms()?)
    }

    fn repair_at(&self, now_ms: i64) -> Result<RepairReport, StoreError> {
        if now_ms < 0 {
            return Err(StoreError::LineageCatalogConflict);
        }
        let _publication_gate = self.try_acquire_publication_gate()?;
        let mut connection = self.open()?;
        let retired_cleanup_cutoff = now_ms.saturating_sub(RETIRED_LINEAGE_PACK_DELETE_GRACE_MS);
        self.verify_referenced_packs_at(now_ms)?;
        let quarantined_sessions_preserved: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM vehicle_lifecycle_state WHERE quarantined != 0",
                [],
                |row| row.get::<_, i64>(0),
            )
            .map_err(StoreError::Query)?;
        let quarantined_sessions_preserved = usize::try_from(quarantined_sessions_preserved)
            .map_err(|_| StoreError::InvalidStoredCount)?;

        let mut catalog_shas = std::collections::HashSet::new();
        for (sha, _, _) in referenced_pack_rows_at(&connection, retired_cleanup_cutoff)? {
            catalog_shas.insert(sha);
        }
        // A pack an encrypted backup is streaming stays while its pin row does.
        catalog_shas.extend(crate::data_recovery::live_backup_pack_pins(&connection, now_ms)?);
        let reserved = handback_candidate_files_in(&connection)?;

        let sqlite_integrity = catalogue_quick_check_label(&connection)?;
        let (mut orphaned_packs_removed, mut freed_bytes) =
            cleanup_pack_staging_with_reservations(self.packs_dir(), reserved.as_ref())?;
        let packs = self.packs_dir();
        if let Some(reserved) = &reserved
            && let Some(root) = open_pack_tree_directory(None, "", packs)?
        {
            let objects = packs.join("sha256");
            let directories = [
                Some((root.clone(), packs.to_path_buf())),
                open_pack_tree_directory(Some(&root), "sha256", &objects)?
                    .map(|directory| (directory, objects)),
            ];
            for (directory, path) in directories.into_iter().flatten() {
                let inspect = |source: Errno| StoreError::InspectCatalogPack {
                    path: path.clone(),
                    source: source.into(),
                };
                for entry in Dir::read_from(&*directory).map_err(inspect)? {
                    let entry = entry.map_err(inspect)?;
                    let Ok(name) = entry.file_name().to_str() else {
                        continue;
                    };
                    let Some(digest) = name
                        .strip_suffix(".sqlite.zst")
                        .filter(|s| is_pack_object_name(s))
                    else {
                        continue;
                    };
                    let file = path.join(name);
                    if catalog_shas.contains(digest)
                        || reserved.contains(file.strip_prefix(packs).expect("pack scan path"))
                    {
                        continue;
                    }
                    let stat = match statat(&*directory, name, AtFlags::SYMLINK_NOFOLLOW) {
                        Ok(stat) => stat,
                        Err(Errno::NOENT) => continue,
                        Err(error) => return Err(inspect(error)),
                    };
                    if !FileType::from_raw_mode(stat.st_mode).is_file() {
                        return Err(StoreError::UnsafeUnpublishedPackPath(file));
                    }
                    match unlinkat(&*directory, name, AtFlags::empty()) {
                        Ok(()) => {
                            orphaned_packs_removed += 1;
                            if stat.st_nlink == 1 {
                                freed_bytes = freed_bytes
                                    .saturating_add(u64::try_from(stat.st_size).unwrap_or(0));
                            }
                        }
                        Err(Errno::NOENT) => continue,
                        Err(source) => {
                            return Err(StoreError::CleanupUnpublishedPack {
                                path: file,
                                source: source.into(),
                            });
                        }
                    }
                }
            }
        }
        // Retention metadata stays retryable if any validation or filesystem
        // cleanup above fails; make its deletion the final fallible operation.
        let transaction = connection.transaction().map_err(StoreError::Query)?;
        delete_expired_pack_retention_rows(&transaction, self.packs_dir(), retired_cleanup_cutoff)?;
        // An ended grace window (`valid_until_ms <= now`, the bound a grace
        // retry and a grace authentication refuse at) has no use for the
        // successor sealed in it. The row and its digest stay.
        transaction
            .execute(
                "UPDATE paired_device_token_grace SET sealed_successor = NULL
                 WHERE valid_until_ms <= ?1 AND sealed_successor IS NOT NULL",
                params![now_ms],
            )
            .map_err(StoreError::RotateDevice)?;
        transaction.commit().map_err(StoreError::LineageCatalog)?;

        Ok(RepairReport {
            status: "ok".to_owned(),
            sqlite_integrity,
            quarantined_sessions_preserved,
            orphaned_packs_removed,
            freed_bytes,
        })
    }
}
