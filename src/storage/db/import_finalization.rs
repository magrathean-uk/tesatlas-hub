// SPDX-License-Identifier: AGPL-3.0-only

/// A bridge keeps its deletion inventory alongside the durable digests.
/// A direct import can advance only the digests and a compatibility import
/// can advance only the inventory. Compare their import sequences, not the
/// live head, which can also advance through ordinary collection. Preserve
/// legacy ownership when both import sequences tie.
struct ImportInventoryHead {
    source_id: String,
    base_snapshot_id: String,
    selected_car_id: i64,
    use_digest_state: bool,
    head_sequence: i64,
}

fn latest_import_inventory_head(
    connection: &Connection,
    vehicle_id: &str,
) -> Result<Option<ImportInventoryHead>, StoreError> {
    connection
        .prepare_cached(concat!(
            "SELECT source_id, base_snapshot_id, selected_car_id, 0 AS digest_state, head_sequence
               FROM ",
            crate::db::import_table_names::import_projection_heads_table!(),
            " WHERE vehicle_id = ?1
              UNION ALL
             SELECT source_id, base_snapshot_id, selected_car_id, 1, head_sequence
               FROM ",
            crate::db::import_table_names::import_projection_state_heads_table!(),
            " WHERE vehicle_id = ?1
              ORDER BY head_sequence DESC, digest_state ASC LIMIT 1"
        ))
        .map_err(StoreError::LineageCatalog)?
        .query_row([vehicle_id], |row| {
            Ok(ImportInventoryHead {
                source_id: row.get(0)?,
                base_snapshot_id: row.get(1)?,
                selected_car_id: row.get(2)?,
                use_digest_state: row.get(3)?,
                head_sequence: row.get(4)?,
            })
        })
        .optional()
        .map_err(StoreError::LineageCatalog)
}

/// C9 R40: inventory membership identifies copied closed drives even when empty.
fn import_inventory_contains_closed_drive(
    transaction: &Transaction<'_>,
    vehicle_id: &str,
    drive_id: i64,
) -> Result<bool, StoreError> {
    let Some(head) = latest_import_inventory_head(transaction, vehicle_id)? else {
        return Ok(false);
    };
    let query = if head.use_digest_state {
        concat!(
            "SELECT EXISTS(SELECT 1 FROM ",
            crate::db::import_table_names::import_projection_state_rows_table!(),
            " r JOIN sources s ON s.source_id = ?3
              WHERE r.vehicle_id = ?1 AND r.entity_ordinal = 1 AND r.entity_id = ?2
                AND s.source_kind = ?4)"
        )
    } else {
        concat!(
            "SELECT EXISTS(SELECT 1 FROM ",
            crate::db::import_table_names::import_projection_rows_table!(),
            " r JOIN sources s ON s.source_id = ?3
              WHERE r.vehicle_id = ?1 AND r.entity = 'drive' AND r.entity_id = ?2
                AND s.source_kind = ?4)"
        )
    };
    transaction
        .prepare_cached(query)
        .map_err(StoreError::Query)?
        .query_row(
            params![vehicle_id, drive_id, head.source_id, IMPORT_SOURCE_KIND],
            |row| row.get(0),
        )
        .map_err(StoreError::Query)
}

/// Who publishes a full snapshot: a source import, which must plan the seam
/// once the Hub has collected the vehicle, or the store's own materialised
/// history, which is the seam's outcome and has nothing to plan.
#[derive(Clone, Copy, PartialEq, Eq)]
enum SnapshotPublisher {
    SourceImport,
    OwnHistory,
}

fn same_unpublished_pack(a: &rustix::fs::Stat, b: &rustix::fs::Stat) -> bool {
    a.st_dev == b.st_dev
        && a.st_ino == b.st_ino
        && a.st_size == b.st_size
        && a.st_mode == b.st_mode
        && a.st_uid == b.st_uid
        && a.st_gid == b.st_gid
        && a.st_nlink == b.st_nlink
        && a.st_mtime == b.st_mtime
        && a.st_mtime_nsec == b.st_mtime_nsec
        && a.st_ctime == b.st_ctime
        && a.st_ctime_nsec == b.st_ctime_nsec
}

fn verify_unpublished_pack(
    content: &File,
    name: &str,
    path: &Path,
    digest: &str,
    expired: Option<&ExpiredDeliveryObject>,
) -> Result<Option<(File, rustix::fs::Stat)>, StoreError> {
    let failure = |source: Errno| StoreError::CleanupUnpublishedPack {
        path: path.to_path_buf(),
        source: source.into(),
    };
    let before = match statat(content, name, AtFlags::SYMLINK_NOFOLLOW) {
        Ok(value) => value,
        Err(Errno::NOENT) => return Ok(None),
        Err(source) => return Err(failure(source)),
    };
    if !FileType::from_raw_mode(before.st_mode).is_file()
        || before.st_uid != rustix::process::geteuid().as_raw()
        // Prepared months are persisted from private NamedTempFiles. Allow
        // their original permissions only for a bound map in this receipt.
        || !(stat_mode(before.st_mode) == 0o640
            || (stat_mode(before.st_mode) == 0o600 && expired.is_some_and(|item| item.prepared_map)))
        || expired.is_some_and(|item| item.bytes != before.st_size || item.digest.to_string() != digest)
        || !(1..=2).contains(&before.st_nlink)
    {
        return Err(StoreError::UnsafeUnpublishedPackPath(path.to_path_buf()));
    }
    let descriptor = openat(
        content,
        name,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK,
        Mode::empty(),
    )
    .map_err(failure)?;
    let mut file = File::from(descriptor);
    let opened = fstat(&file).map_err(failure)?;
    if !same_unpublished_pack(&before, &opened) {
        return Err(StoreError::UnsafeUnpublishedPackPath(path.to_path_buf()));
    }
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let read = file
            .read(&mut buffer)
            .map_err(|source| StoreError::CleanupUnpublishedPack {
                path: path.to_path_buf(),
                source,
            })?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    if hex::encode(hasher.finalize()) != digest {
        return Err(StoreError::UnpublishedPackDigestMismatch(
            path.to_path_buf(),
        ));
    }
    Ok(Some((file, opened)))
}

impl HubStore {
    /// Publish a client-valid import successor under the immutable V2 base.
    ///
    /// The pack must already be a typed delta bound to the base snapshot ID and
    /// the half-open sequence `(from_exclusive, to_inclusive]`. Full-snapshot
    /// packs with a new snapshot identity are refused.
    pub fn finalize_import_delta_successor(
        &self,
        vehicle_id: Uuid,
        delta: &LineageDelta,
        cursor_key: &CursorKey,
        terminal_cursor: &OpaqueCursor,
        fingerprint: Sha256Digest,
        geofences: &[crate::source_db_projection::SourceDbGeofence],
    ) -> Result<(), StoreError> {
        self.finalize_import_delta_successor_with_inventory(
            vehicle_id,
            delta,
            cursor_key,
            terminal_cursor,
            fingerprint,
            geofences,
            None,
            None,
        )
    }

    /// As [`Self::finalize_import_delta_successor`], but atomically advances
    /// the source-owned source database history inventory with the lineage head.
    pub fn finalize_source_db_import_delta_successor(
        &self,
        vehicle_id: Uuid,
        delta: &LineageDelta,
        cursor_key: &CursorKey,
        terminal_cursor: &OpaqueCursor,
        fingerprint: Sha256Digest,
        geofences: &[crate::source_db_projection::SourceDbGeofence],
        inventory: &SourceDbImportProjectionInventory,
    ) -> Result<(), StoreError> {
        self.finalize_import_delta_successor_with_inventory(
            vehicle_id,
            delta,
            cursor_key,
            terminal_cursor,
            fingerprint,
            geofences,
            Some(inventory),
            None,
        )
    }

    /// As [`Self::finalize_source_db_import_delta_successor`], but also
    /// atomically replaces the digest-only current projection state. This is
    /// the required completion path for a changed-history successor.
    pub fn finalize_source_db_import_delta_successor_with_projection_state(
        &self,
        vehicle_id: Uuid,
        delta: &LineageDelta,
        cursor_key: &CursorKey,
        terminal_cursor: &OpaqueCursor,
        fingerprint: Sha256Digest,
        geofences: &[crate::source_db_projection::SourceDbGeofence],
        inventory: &SourceDbImportProjectionInventory,
        projection_state: &SourceDbProjectionState,
    ) -> Result<(), StoreError> {
        self.finalize_import_delta_successor_with_inventory(
            vehicle_id,
            delta,
            cursor_key,
            terminal_cursor,
            fingerprint,
            geofences,
            Some(inventory),
            Some(projection_state),
        )
    }

    /// Atomically publish every bounded direct-import successor produced from
    /// one sealed PostgreSQL snapshot. A source rewrite may exceed one pack,
    /// but clients must never observe only a prefix of its ordered deltas.
    /// `retain_legacy_inventory` is only for the older staged importer; the
    /// direct PostgreSQL path derives that view from digest state instead.
    pub fn finalize_import_generation_delta_successors_with_projection_state(
        &self,
        run_id: Uuid,
        source_id: Uuid,
        vehicle_id: Uuid,
        car_id: i64,
        updated_at_ms: i64,
        deltas: &[LineageDelta],
        cursor_key: &CursorKey,
        terminal_cursor: &OpaqueCursor,
        fingerprint: Sha256Digest,
        geofences: &[crate::source_db_projection::SourceDbGeofence],
        projection_state: &SourceDbProjectionState,
        retain_legacy_inventory: bool,
    ) -> Result<(), StoreError> {
        self.finalize_import_generation_delta_successors_with_projection_state_inner(
            run_id,
            source_id,
            vehicle_id,
            car_id,
            updated_at_ms,
            deltas,
            cursor_key,
            terminal_cursor,
            fingerprint,
            geofences,
            projection_state,
            None,
            retain_legacy_inventory,
            None,
            None,
        )
    }

    /// Direct PostgreSQL successor publication also reconciles the bounded
    /// car/drive query projection inside the same catalogue transaction.
    /// Without a seam digest, publication applies the seam to the store but
    /// cannot prove the packs carry the same plan; only tests use it.
    #[cfg(test)]
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn finalize_import_generation_delta_successors_with_projection_state_and_materialisation(
        &self,
        run_id: Uuid,
        source_id: Uuid,
        vehicle_id: Uuid,
        car_id: i64,
        updated_at_ms: i64,
        deltas: &[LineageDelta],
        cursor_key: &CursorKey,
        terminal_cursor: &OpaqueCursor,
        fingerprint: Sha256Digest,
        geofences: &[crate::source_db_projection::SourceDbGeofence],
        projection_state: &SourceDbProjectionState,
        materialised_car: &ProjectionCar,
        materialised_drives: &[ProjectionDrive],
    ) -> Result<(), StoreError> {
        self.finalize_import_generation_delta_successors_with_projection_state_inner(
            run_id,
            source_id,
            vehicle_id,
            car_id,
            updated_at_ms,
            deltas,
            cursor_key,
            terminal_cursor,
            fingerprint,
            geofences,
            projection_state,
            Some(DirectImportMaterialisation::car_and_drives(
                materialised_car,
                materialised_drives,
            )),
            false,
            None,
            None,
        )
    }

    /// The importer's successor publication: as the materialising variant,
    /// and the seam is planned again inside the transaction. The publication
    /// refuses with [`StoreError::ImportGenerationConflict`] unless that plan
    /// is the one the packs were written from (`seam_digest`, from
    /// [`Self::apply_import_seam_ahead_of_packs`]).
    /// The importer publishes with its staged seam; this remains for the
    /// store's own tests of the seam applied ahead.
    #[cfg(test)]
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn finalize_import_generation_delta_successors_with_projection_state_and_seam_plan(
        &self,
        run_id: Uuid,
        source_id: Uuid,
        vehicle_id: Uuid,
        car_id: i64,
        updated_at_ms: i64,
        deltas: &[LineageDelta],
        cursor_key: &CursorKey,
        terminal_cursor: &OpaqueCursor,
        fingerprint: Sha256Digest,
        geofences: &[crate::source_db_projection::SourceDbGeofence],
        projection_state: &SourceDbProjectionState,
        materialised_car: &ProjectionCar,
        materialised_drives: &[ProjectionDrive],
        materialised_charges: &[crate::hub_pack::ProjectionCharge],
        seam_digest: [u8; 32],
    ) -> Result<(), StoreError> {
        self.finalize_import_generation_delta_successors_with_projection_state_inner(
            run_id,
            source_id,
            vehicle_id,
            car_id,
            updated_at_ms,
            deltas,
            cursor_key,
            terminal_cursor,
            fingerprint,
            geofences,
            projection_state,
            Some(DirectImportMaterialisation::car_and_drives(
                materialised_car,
                materialised_drives,
            )),
            false,
            Some(ImportSeamPublication {
                digest: seam_digest,
                charges: materialised_charges,
                prices: None,
                staged: None,
            }),
            None,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn finalize_import_generation_delta_successors_with_projection_state_inner(
        &self,
        run_id: Uuid,
        source_id: Uuid,
        vehicle_id: Uuid,
        car_id: i64,
        updated_at_ms: i64,
        deltas: &[LineageDelta],
        cursor_key: &CursorKey,
        terminal_cursor: &OpaqueCursor,
        fingerprint: Sha256Digest,
        geofences: &[crate::source_db_projection::SourceDbGeofence],
        projection_state: &SourceDbProjectionState,
        materialisation: Option<DirectImportMaterialisation<'_>>,
        retain_legacy_inventory: bool,
        seam: Option<ImportSeamPublication<'_>>,
        history: Option<&PreparedHistorySuccessor<'_>>,
    ) -> Result<(), StoreError> {
        let successors = DeltaSuccessorPublication {
            run_id,
            source_id,
            vehicle_id,
            car_id,
            updated_at_ms,
            deltas,
            terminal_cursor,
            fingerprint,
            geofences,
            materialisation,
            retain_legacy_inventory,
            seam,
        };
        let final_delta = successors.final_delta()?;
        let binding = self.v2_projection_binding(vehicle_id)?;
        // A direct import may only advance the immutable source/car binding
        // that created the base. Never let a caller reuse the vehicle UUID
        // with another source or selected source car while replacing its
        // durable digest state and lifecycle session.
        if source_id != binding.account_id || car_id != binding.selected_car_id {
            return Err(StoreError::LineageCatalogConflict);
        }
        let existing = self
            .lineage_manifest_for_vehicle(vehicle_id)?
            .ok_or(StoreError::LineageCatalogConflict)?;
        self.verify_delta_successors(&successors, &binding, cursor_key)?;
        successors.validate_lineage(existing)?;
        let transfer = projection_state
            .sealed_transfer_for_import_generation(run_id, binding.selected_car_id)?;
        let mut connection = self.open()?;
        attach_source_db_projection_state_transfer(&connection, &transfer)?;
        let result = (|| -> Result<(), StoreError> {
            let prepared = if retain_legacy_inventory {
                None
            } else {
                PreparedProjectionDelta::prepare(
                    &mut connection,
                    &binding,
                    final_delta.pack.snapshot_id,
                    &transfer,
                )?
            };
            let transaction = connection
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(StoreError::Begin)?;
            if let Some(history) = history {
                history.check_predecessor(&transaction, run_id, &binding)?;
            }
            publish_delta_successors_in_transaction(
                &transaction,
                &successors,
                &binding,
                SuccessorProjectionState::Replace(&transfer, prepared.as_ref()),
            )?;
            if let Some(history) = history {
                history.write(self, &transaction)?;
            }
            self.commit_catalogue_receipted_transaction(
                transaction,
                "import_generation_delta_batch",
                vehicle_id,
                final_delta.pack.snapshot_id,
                StoreError::ImportGeneration,
            )
        })();
        finish_source_db_projection_state_transfer(
            result,
            detach_source_db_projection_state_transfer(self, &connection),
        )
    }

    fn finalize_import_delta_successor_with_inventory(
        &self,
        vehicle_id: Uuid,
        delta: &LineageDelta,
        cursor_key: &CursorKey,
        terminal_cursor: &OpaqueCursor,
        fingerprint: Sha256Digest,
        geofences: &[crate::source_db_projection::SourceDbGeofence],
        inventory: Option<&SourceDbImportProjectionInventory>,
        projection_state: Option<&SourceDbProjectionState>,
    ) -> Result<(), StoreError> {
        if vehicle_id.is_nil() {
            return Err(StoreError::NilVehicleId);
        }
        delta
            .pack
            .validate(ProtocolLimits::default())
            .map_err(StoreError::Manifest)?;
        if delta.pack.snapshot_id.is_nil()
            || delta.from_sequence >= delta.to_sequence
            || delta.pack_digest != delta.pack.sha256
            || delta.pack.schema != HUB_PROJECTION_SCHEMA_V2
            || delta.pack.format != crate::protocol::PackFormat::HubProjectionSqlite
            || delta.pack.compression != crate::protocol::PackCompression::Zstd
            || delta.pack.sequence
                != (SequenceRange {
                    from_exclusive: delta.from_sequence,
                    to_inclusive: delta.to_sequence,
                })
            || delta.chain_digest
                != canonical_delta_chain_digest(delta.parent_chain_digest, delta.pack.sha256)
        {
            return Err(StoreError::LineageCatalogConflict);
        }
        let binding = self.v2_projection_binding(vehicle_id)?;
        self.verify_import_delta_pack(delta, &binding)?;
        if let Some(inventory) = inventory {
            validate_source_db_import_delta_inventory(delta, &binding, inventory)?;
        }
        if projection_state.is_some() && inventory.is_none() {
            return Err(StoreError::LineageCatalogConflict);
        }
        let cursor_claims = terminal_cursor
            .verify(cursor_key)
            .map_err(StoreError::Manifest)?;
        if cursor_claims.protocol != crate::protocol::PROTOCOL_V1
            || cursor_claims.schema != HUB_PROJECTION_SCHEMA_V2
            || cursor_claims.installation_id != binding.installation_id
            || cursor_claims.account_id != binding.account_id
            || cursor_claims.vehicle_id != binding.vehicle_id
            || cursor_claims.generation != binding.generation
            || cursor_claims.sequence != delta.to_sequence
        {
            return Err(StoreError::LineageCatalogConflict);
        }
        // Admission applies to the complete prospective lineage, not just
        // this pack: IDs and aggregate limits include the immutable base
        // and every earlier successor. Reject before any catalogue write.
        let mut candidate = self
            .lineage_manifest_for_vehicle(vehicle_id)?
            .ok_or(StoreError::LineageCatalogConflict)?;
        candidate.deltas.push(delta.clone());
        candidate.head_sequence = delta.to_sequence;
        candidate.head_digest = delta.chain_digest;
        candidate.terminal_cursor = terminal_cursor.clone();
        candidate
            .validate_with_limits(ProtocolLimits::default())
            .map_err(StoreError::Manifest)?;
        let terminal_cursor_json =
            serde_json::to_string(terminal_cursor).map_err(StoreError::SerializeManifest)?;
        let vehicle_key = vehicle_id.to_string();
        let mut connection = self.open()?;
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(StoreError::Begin)?;
        // A publication that does not plan the seam may not publish over
        // the Hub's own collection (design M03-SEAM-R3, section 4).
        refuse_unplanned_import_seam_in_transaction(&transaction, &vehicle_id.to_string())?;
        let base_snapshot: String = transaction
            .query_row(
                "SELECT snapshot_id FROM sync_bases WHERE vehicle_id = ?1",
                params![vehicle_key.as_str()],
                |row| row.get(0),
            )
            .optional()
            .map_err(StoreError::LineageCatalog)?
            .ok_or(StoreError::LineageCatalogConflict)?;
        if base_snapshot != delta.pack.snapshot_id.to_string() {
            return Err(StoreError::LineageCatalogConflict);
        }
        let current: Option<(i64, String)> = transaction
            .query_row(
                "SELECT head_sequence, head_digest FROM sync_heads WHERE vehicle_id = ?1",
                params![vehicle_key.as_str()],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(StoreError::LineageCatalog)?;
        let Some((head_sequence, head_digest)) = current else {
            return Err(StoreError::LineageCatalogConflict);
        };
        if head_sequence
            != i64::try_from(delta.from_sequence).map_err(|_| StoreError::SequenceTooLarge)?
            || head_digest != delta.parent_chain_digest.to_string()
        {
            return Err(StoreError::LineageCatalogConflict);
        }
        let pack_json = serde_json::to_vec(delta).map_err(StoreError::SerializeManifest)?;
        let inserted = transaction
            .execute(
                "INSERT INTO sync_deltas(
                    vehicle_id, from_sequence, to_sequence, parent_chain_digest,
                    chain_digest, pack_digest, pack_json
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                 ON CONFLICT(vehicle_id, from_sequence, to_sequence) DO NOTHING",
                params![
                    vehicle_key.as_str(),
                    i64::try_from(delta.from_sequence).map_err(|_| StoreError::SequenceTooLarge)?,
                    i64::try_from(delta.to_sequence).map_err(|_| StoreError::SequenceTooLarge)?,
                    delta.parent_chain_digest.to_string(),
                    delta.chain_digest.to_string(),
                    delta.pack_digest.to_string(),
                    pack_json,
                ],
            )
            .map_err(StoreError::LineageCatalog)?;
        if inserted != 1 {
            return Err(StoreError::LineageCatalogConflict);
        }
        Self::register_lineage_pack_snapshot(
            &transaction,
            &vehicle_key,
            &delta.pack,
            delta.to_sequence,
            &pack_json,
        )?;
        let existing_pack: Option<(String, i64, String, i64, i64)> = transaction
            .query_row(
                "SELECT snapshot_id, ordinal, relative_path,
                        compressed_bytes, uncompressed_bytes
                 FROM sync_packs WHERE sha256 = ?1",
                params![delta.pack.sha256.to_string()],
                |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        row.get(4)?,
                    ))
                },
            )
            .optional()
            .map_err(StoreError::LineageCatalog)?;
        if let Some((snapshot_id, ordinal, relative_path, compressed_bytes, uncompressed_bytes)) =
            existing_pack
        {
            if snapshot_id != delta.pack.snapshot_id.to_string()
                || ordinal != i64::from(delta.pack.ordinal)
                || relative_path != delta.pack.relative_path
                || compressed_bytes
                    != i64::try_from(delta.pack.compressed_bytes)
                        .map_err(|_| StoreError::PackSizeTooLarge)?
                || uncompressed_bytes
                    != i64::try_from(delta.pack.uncompressed_bytes)
                        .map_err(|_| StoreError::PackSizeTooLarge)?
            {
                return Err(StoreError::LineageCatalogConflict);
            }
        } else {
            let occupied: Option<String> = transaction
                .query_row(
                    "SELECT sha256 FROM sync_packs
                     WHERE snapshot_id = ?1 AND ordinal = ?2",
                    params![
                        delta.pack.snapshot_id.to_string(),
                        i64::from(delta.pack.ordinal)
                    ],
                    |row| row.get(0),
                )
                .optional()
                .map_err(StoreError::LineageCatalog)?;
            if occupied.is_some() {
                return Err(StoreError::LineageCatalogConflict);
            }
            transaction
                .execute(
                    "INSERT INTO sync_packs(
                        sha256, snapshot_id, ordinal, relative_path,
                        compressed_bytes, uncompressed_bytes
                     ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![
                        delta.pack.sha256.to_string(),
                        delta.pack.snapshot_id.to_string(),
                        i64::from(delta.pack.ordinal),
                        delta.pack.relative_path,
                        i64::try_from(delta.pack.compressed_bytes)
                            .map_err(|_| StoreError::PackSizeTooLarge)?,
                        i64::try_from(delta.pack.uncompressed_bytes)
                            .map_err(|_| StoreError::PackSizeTooLarge)?,
                    ],
                )
                .map_err(StoreError::LineageCatalog)?;
        }
        let updated = transaction
            .execute(
                "UPDATE sync_heads SET head_sequence = ?1, head_digest = ?2,
                        terminal_cursor = ?3
                 WHERE vehicle_id = ?4 AND head_sequence = ?5
                   AND head_digest = ?6",
                params![
                    i64::try_from(delta.to_sequence).map_err(|_| StoreError::SequenceTooLarge)?,
                    delta.chain_digest.to_string(),
                    terminal_cursor_json,
                    vehicle_key.as_str(),
                    head_sequence,
                    head_digest,
                ],
            )
            .map_err(StoreError::LineageCatalog)?;
        if updated != 1 {
            return Err(StoreError::LineageCatalogConflict);
        }
        if let Some(inventory) = inventory {
            replace_source_db_import_inventory_in_transaction(
                &transaction,
                vehicle_id,
                delta.pack.snapshot_id,
                delta.to_sequence,
                inventory,
                // A direct-only base has no legacy table entry. Creation is
                // safe only alongside replacement of its verified existing
                // digest state in this very transaction.
                projection_state.is_some(),
            )?;
        }
        if let Some(projection_state) = projection_state {
            replace_source_db_import_projection_state_in_transaction(
                &transaction,
                vehicle_id,
                binding.account_id,
                delta.pack.snapshot_id,
                delta.to_sequence,
                binding.selected_car_id,
                projection_state,
                false,
            )?;
        }
        upsert_geofences_in_transaction(&transaction, vehicle_id, geofences)?;
        transaction
            .execute(
                "INSERT INTO snapshot_fingerprints(
                    vehicle_id, fingerprint_sha256, snapshot_id, head_sequence
                 ) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(vehicle_id) DO UPDATE SET
                    fingerprint_sha256 = excluded.fingerprint_sha256,
                    snapshot_id = excluded.snapshot_id,
                    head_sequence = excluded.head_sequence",
                params![
                    vehicle_key.as_str(),
                    fingerprint.as_bytes().as_slice(),
                    delta.pack.snapshot_id.to_string(),
                    i64::try_from(delta.to_sequence).map_err(|_| StoreError::SequenceTooLarge)?,
                ],
            )
            .map_err(StoreError::PublishManifest)?;
        self.commit_catalogue_receipted_transaction(
            transaction,
            "import_delta_successor",
            vehicle_id,
            delta.pack.snapshot_id,
            StoreError::LineageCatalog,
        )
    }

    /// Load the exact source-owned history rows from the most recent
    /// successful source database import. New direct imports derive this legacy
    /// view from their durable digest state; older imports retain the original
    /// inventory table. Missing or mismatched provenance is a hard failure:
    /// callers must not guess deletes from mutable history.
    pub fn source_db_import_projection_inventory(
        &self,
        vehicle_id: Uuid,
        source_id: Uuid,
        selected_car_id: i64,
    ) -> Result<SourceDbImportProjectionInventory, StoreError> {
        if vehicle_id.is_nil() {
            return Err(StoreError::NilVehicleId);
        }
        if source_id.is_nil() || selected_car_id <= 0 {
            return Err(StoreError::LineageCatalogConflict);
        }
        // Choose the header and read every key on the same SQLite snapshot.
        let mut database = self.open_read_only_connection()?;
        let connection = database.transaction().map_err(StoreError::Begin)?;
        let ImportInventoryHead {
            source_id: stored_source_id,
            base_snapshot_id,
            selected_car_id: stored_selected_car_id,
            use_digest_state,
            ..
        } = latest_import_inventory_head(&connection, &vehicle_id.to_string())?
            .ok_or(StoreError::SourceDbImportInventoryMissing(vehicle_id))?;
        if stored_source_id != source_id.to_string()
            || stored_selected_car_id != selected_car_id
            || !connection
                .query_row(
                    "SELECT EXISTS(
                        SELECT 1 FROM sync_bases
                         WHERE vehicle_id = ?1 AND snapshot_id = ?2
                    )",
                    params![vehicle_id.to_string(), base_snapshot_id],
                    |row| row.get::<_, bool>(0),
                )
                .map_err(StoreError::LineageCatalog)?
        {
            return Err(StoreError::LineageCatalogConflict);
        }
        let query = if use_digest_state {
            // The state rows name their entity by ordinal alone (schema
            // v81); the inventory is a set, so its key order serves.
            concat!(
                "SELECT ",
                crate::db::import_table_names::import_state_entity_name_sql!("entity_ordinal"),
                ", entity_id
               FROM ",
                crate::db::import_table_names::import_projection_state_rows_table!(),
                "
              WHERE vehicle_id = ?1 AND entity_ordinal BETWEEN 1 AND 6
              ORDER BY entity_ordinal, entity_id"
            )
        } else {
            concat!(
                "SELECT entity, entity_id
               FROM ",
                crate::db::import_table_names::import_projection_rows_table!(),
                "
              WHERE vehicle_id = ?1
              ORDER BY entity, entity_id"
            )
        };
        let mut statement = connection
            .prepare(query)
            .map_err(StoreError::LineageCatalog)?;
        let rows = statement
            .query_map(params![vehicle_id.to_string()], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
            })
            .map_err(StoreError::LineageCatalog)?;
        let mut inventory_rows = Vec::new();
        for row in rows {
            let (entity, id) = row.map_err(StoreError::LineageCatalog)?;
            inventory_rows.push(ProjectionTombstone {
                entity: source_db_inventory_entity(&entity)
                    .ok_or(StoreError::LineageCatalogConflict)?,
                id,
                car_id: selected_car_id,
            });
        }
        if use_digest_state {
            // The digest state is read in its ordinal key order; the
            // inventory keeps the order by entity name it had before v81.
            inventory_rows.sort_by_key(|row| (source_db_inventory_entity_name(row.entity), row.id));
        }
        validate_source_db_import_inventory_rows(selected_car_id, &inventory_rows)?;
        Ok(SourceDbImportProjectionInventory {
            source_id,
            selected_car_id,
            rows: inventory_rows,
        })
    }

    /// Open a bounded digest lookup for a verified prior source database import.
    /// A legacy deletion inventory is not a substitute: this deliberately
    /// fails if the separate durable digest state was never persisted.
    pub fn source_db_import_projection_state_lookup(
        &self,
        vehicle_id: Uuid,
        source_id: Uuid,
        selected_car_id: i64,
    ) -> Result<SourceDbImportProjectionStateLookup, StoreError> {
        if vehicle_id.is_nil() {
            return Err(StoreError::NilVehicleId);
        }
        if source_id.is_nil() || selected_car_id <= 0 {
            return Err(StoreError::LineageCatalogConflict);
        }
        let connection = self.open_read_only_connection()?;
        // Keep every digest lookup/page on one SQLite read snapshot. If a
        // publisher advances the lineage concurrently, the later atomic
        // finalizer revalidates its head and refuses this stale capture.
        connection
            .execute_batch("BEGIN")
            .map_err(StoreError::Begin)?;
        let header: Option<(String, String, i64, i64)> = connection
            .query_row(
                concat!(
                    "SELECT source_id, base_snapshot_id, selected_car_id, head_sequence
                   FROM ",
                    crate::db::import_table_names::import_projection_state_heads_table!(),
                    "
                  WHERE vehicle_id = ?1"
                ),
                params![vehicle_id.to_string()],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .optional()
            .map_err(StoreError::LineageCatalog)?;
        let Some((
            stored_source_id,
            stored_base_snapshot_id,
            stored_selected_car_id,
            head_sequence,
        )) = header
        else {
            return Err(StoreError::SourceDbImportProjectionStateMissing(vehicle_id));
        };
        let stored_source_id = Uuid::parse_str(&stored_source_id)
            .map_err(|_| StoreError::InvalidStoredUuid("projection-state source id"))?;
        let base_snapshot_id = Uuid::parse_str(&stored_base_snapshot_id)
            .map_err(|_| StoreError::InvalidStoredUuid("projection-state base snapshot id"))?;
        // Older compatibility writers could advance the inventory alone.
        // Its keys cannot prove the contents needed for a sparse diff.
        if latest_import_inventory_head(&connection, &vehicle_id.to_string())?
            .is_some_and(|head| head.head_sequence > head_sequence)
        {
            return Err(StoreError::SourceDbImportProjectionStateMissing(vehicle_id));
        }
        let head_sequence =
            u64::try_from(head_sequence).map_err(|_| StoreError::InvalidStoredSequence)?;
        let header = SourceDbImportProjectionStateHeader {
            source_id: stored_source_id,
            base_snapshot_id,
            selected_car_id: stored_selected_car_id,
            head_sequence,
        };
        if header.source_id != source_id || header.selected_car_id != selected_car_id {
            return Err(StoreError::LineageCatalogConflict);
        }
        let current: Option<(String, i64)> = connection
            .query_row(
                "SELECT base.snapshot_id, head.head_sequence
                   FROM sync_bases AS base
                   JOIN sync_heads AS head
                     ON head.vehicle_id = base.vehicle_id
                    AND head.base_snapshot_id = base.snapshot_id
                  WHERE base.vehicle_id = ?1",
                params![vehicle_id.to_string()],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(StoreError::LineageCatalog)?;
        let Some((current_base_snapshot_id, current_head_sequence)) = current else {
            return Err(StoreError::LineageCatalogConflict);
        };
        let current_head_sequence =
            u64::try_from(current_head_sequence).map_err(|_| StoreError::InvalidStoredSequence)?;
        // The projection-state head records the last completed source database
        // import. Normal Hub collection may advance the same immutable
        // lineage afterward. Reject a different base or a regressed head;
        // the atomic import finalizer revalidates the newer live head before
        // publishing a successor.
        if current_base_snapshot_id != header.base_snapshot_id.to_string()
            || current_head_sequence < header.head_sequence
        {
            return Err(StoreError::LineageCatalogConflict);
        }
        let binding: Option<(String, String, i64)> = connection
            .query_row(
                "SELECT snapshot_id, account_id, selected_car_id
                   FROM v2_base_bindings
                  WHERE vehicle_id = ?1",
                params![vehicle_id.to_string()],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()
            .map_err(StoreError::LineageCatalog)?;
        let Some((binding_base_snapshot_id, binding_account_id, binding_selected_car_id)) = binding
        else {
            return Err(StoreError::ImmutableBaseBindingMissing(vehicle_id));
        };
        if binding_base_snapshot_id != header.base_snapshot_id.to_string()
            || binding_account_id != header.source_id.to_string()
            || binding_selected_car_id != header.selected_car_id
        {
            return Err(StoreError::LineageCatalogConflict);
        }
        Ok(SourceDbImportProjectionStateLookup {
            connection,
            vehicle_id,
            header,
            digest_caches: Vec::new(),
            #[cfg(test)]
            digest_cache_loads: 0,
        })
    }

    /// Read one ordered bounded page of a verified prior state without
    /// exposing its SQLite connection to the caller.
    pub fn source_db_import_projection_state_page(
        &self,
        vehicle_id: Uuid,
        source_id: Uuid,
        selected_car_id: i64,
        after: Option<SourceDbProjectionStateCursor>,
        limit: u32,
    ) -> Result<SourceDbProjectionStateDigestPage, StoreError> {
        let mut lookup =
            self.source_db_import_projection_state_lookup(vehicle_id, source_id, selected_car_id)?;
        lookup.page_after_store(after, limit)
    }

    /// Whether this V2 vehicle already has a durable projection-state head.
    /// The direct importer uses this narrow predicate only to decide whether
    /// an old inventory-only base may attempt the one-time bridge; full
    /// binding and head validation remains in the lookup/finalizer paths.
    pub(crate) fn source_db_import_projection_state_exists(
        &self,
        vehicle_id: Uuid,
    ) -> Result<bool, StoreError> {
        if vehicle_id.is_nil() {
            return Err(StoreError::NilVehicleId);
        }
        self.open()?
            .query_row(
                concat!(
                    "SELECT EXISTS(
                    SELECT 1 FROM ",
                    crate::db::import_table_names::import_projection_state_heads_table!(),
                    "
                     WHERE vehicle_id = ?1
                )"
                ),
                params![vehicle_id.to_string()],
                |row| row.get(0),
            )
            .map_err(StoreError::LineageCatalog)
    }

    /// True only for the exact legacy direct-import shape that can be safely
    /// upgraded in place. Anything less precise must use an owner-approved
    /// rebase rather than guessing a sparse successor.
    pub(crate) fn legacy_source_db_direct_bridge_is_eligible(
        &self,
        vehicle_id: Uuid,
        source_id: Uuid,
        selected_car_id: i64,
    ) -> Result<bool, StoreError> {
        let connection = self.open()?;
        Ok(
            legacy_direct_bridge_candidate(&connection, vehicle_id, source_id, selected_car_id)?
                .is_some(),
        )
    }

    /// Atomically attach a sealed digest state to one verified legacy direct
    /// base and replace its retired physical fingerprint with the current
    /// fragment-independent logical fingerprint. This never publishes a pack,
    /// delta, or sequence. Any failed compatibility check rolls all writes
    /// back and reports that a rebase is required.
    #[cfg(test)]
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn bridge_legacy_source_db_direct_import(
        &self,
        run_id: Uuid,
        source_id: Uuid,
        vehicle_id: Uuid,
        selected_car_id: i64,
        legacy_fingerprint: Sha256Digest,
        logical_fingerprint: Sha256Digest,
        projection_state: &SourceDbProjectionState,
    ) -> Result<SourceDbLegacyDirectBridgeResult, StoreError> {
        self.bridge_legacy_source_db_direct_import_inner(
            run_id,
            source_id,
            vehicle_id,
            selected_car_id,
            legacy_fingerprint,
            logical_fingerprint,
            projection_state,
            None,
            None,
        )
    }

    #[cfg(test)]
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn bridge_legacy_source_db_direct_import_with_materialisation(
        &self,
        run_id: Uuid,
        source_id: Uuid,
        vehicle_id: Uuid,
        selected_car_id: i64,
        legacy_fingerprint: Sha256Digest,
        logical_fingerprint: Sha256Digest,
        projection_state: &SourceDbProjectionState,
        materialised_car: &ProjectionCar,
        materialised_drives: &[ProjectionDrive],
        history: Option<&PreparedHistorySuccessor<'_>>,
    ) -> Result<SourceDbLegacyDirectBridgeResult, StoreError> {
        self.bridge_legacy_source_db_direct_import_with_charge_history(
            run_id,
            source_id,
            vehicle_id,
            selected_car_id,
            legacy_fingerprint,
            logical_fingerprint,
            projection_state,
            DirectImportMaterialisation::car_and_drives(
                materialised_car,
                materialised_drives,
            ),
            history,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn bridge_legacy_source_db_direct_import_with_charge_history(
        &self,
        run_id: Uuid,
        source_id: Uuid,
        vehicle_id: Uuid,
        selected_car_id: i64,
        legacy_fingerprint: Sha256Digest,
        logical_fingerprint: Sha256Digest,
        projection_state: &SourceDbProjectionState,
        materialisation: DirectImportMaterialisation<'_>,
        history: Option<&PreparedHistorySuccessor<'_>>,
    ) -> Result<SourceDbLegacyDirectBridgeResult, StoreError> {
        self.bridge_legacy_source_db_direct_import_inner(
            run_id,
            source_id,
            vehicle_id,
            selected_car_id,
            legacy_fingerprint,
            logical_fingerprint,
            projection_state,
            Some(materialisation),
            history,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn bridge_legacy_source_db_direct_import_inner(
        &self,
        run_id: Uuid,
        source_id: Uuid,
        vehicle_id: Uuid,
        selected_car_id: i64,
        legacy_fingerprint: Sha256Digest,
        logical_fingerprint: Sha256Digest,
        projection_state: &SourceDbProjectionState,
        materialisation: Option<DirectImportMaterialisation<'_>>,
        history: Option<&PreparedHistorySuccessor<'_>>,
    ) -> Result<SourceDbLegacyDirectBridgeResult, StoreError> {
        if run_id.is_nil() || source_id.is_nil() || vehicle_id.is_nil() || selected_car_id <= 0 {
            return Err(StoreError::InvalidImportGeneration);
        }
        let transfer = projection_state
            .sealed_transfer_for_import_generation(run_id, selected_car_id)
            .map_err(|error| {
                legacy_direct_bridge_state_error(
                    vehicle_id,
                    StoreError::SourceDbProjectionState(error),
                )
            })?;
        let mut connection = self.open()?;
        attach_source_db_projection_state_transfer(&connection, &transfer)?;
        let result = (|| -> Result<SourceDbLegacyDirectBridgeResult, StoreError> {
            let transaction = connection
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(StoreError::Begin)?;
            if let Some(history) = history {
                let binding = &history.intent.binding;
                if binding.vehicle_id != vehicle_id || binding.account_id != source_id
                    || binding.selected_car_id != selected_car_id
                {
                    return Err(StoreError::ImportGenerationConflict);
                }
                history.check_predecessor(&transaction, run_id, binding)?;
            }
            // A publication that does not plan the seam may not publish over
            // the Hub's own collection (design M03-SEAM-R3, section 4).
            refuse_unplanned_import_seam_in_transaction(&transaction, &vehicle_id.to_string())?;
            let generation_is_staging: bool = transaction
                .query_row(
                    "SELECT EXISTS(
                    SELECT 1 FROM import_generations
                     WHERE run_id = ?1 AND source_id = ?2 AND vehicle_id = ?3
                       AND car_id = ?4 AND status = 'staging'
                )",
                    params![
                        run_id.to_string(),
                        source_id.to_string(),
                        vehicle_id.to_string(),
                        selected_car_id,
                    ],
                    |row| row.get(0),
                )
                .map_err(StoreError::ImportGeneration)?;
            if !generation_is_staging {
                return Err(StoreError::ImportGenerationNotFound);
            }
            let candidate = legacy_direct_bridge_candidate(
                &transaction,
                vehicle_id,
                source_id,
                selected_car_id,
            )?
            .ok_or(StoreError::SourceDbLegacyDirectRebaseRequired(vehicle_id))?;
            if candidate.legacy_fingerprint != legacy_fingerprint {
                return Err(StoreError::SourceDbLegacyDirectRebaseRequired(vehicle_id));
            }
            if let Some(materialisation) = materialisation {
                reconcile_imported_materialisation_in_transaction(
                    &transaction,
                    vehicle_id,
                    selected_car_id,
                    materialisation,
                    ImportedProjectionRows::Attached,
                    PriorImportedDriveRows::Legacy,
                )
                .map_err(|error| legacy_direct_bridge_state_error(vehicle_id, error))?;
                if let Some(charges) = materialisation.charges {
                    reconcile_imported_charge_history_in_transaction(
                        &transaction,
                        vehicle_id,
                        selected_car_id,
                        charges,
                        ImportedChargeSamples::Reconcile(materialisation.charge_sample_stage),
                        None,
                        materialisation.sample_pack_plan,
                        materialisation.sample_stage_planned,
                        ImportedProjectionRows::Attached,
                    )
                    .map_err(|error| legacy_direct_bridge_state_error(vehicle_id, error))?;
                }
            }
            replace_source_db_import_projection_state_from_attached_in_transaction(
                &transaction,
                vehicle_id,
                source_id,
                candidate.snapshot_id,
                candidate.head_sequence,
                selected_car_id,
                &transfer,
                ProjectionInstall::Base,
            )
            .map_err(|error| legacy_direct_bridge_state_error(vehicle_id, error))?;
            if !legacy_projection_inventory_matches_state_in_transaction(&transaction, vehicle_id)?
            {
                return Err(StoreError::SourceDbLegacyDirectRebaseRequired(vehicle_id));
            }
            if transaction
                .execute(
                    "UPDATE snapshot_fingerprints
                    SET fingerprint_sha256 = ?1
                  WHERE vehicle_id = ?2
                    AND fingerprint_sha256 = ?3
                    AND snapshot_id = ?4
                    AND head_sequence = ?5",
                    params![
                        logical_fingerprint.as_bytes().as_slice(),
                        vehicle_id.to_string(),
                        legacy_fingerprint.as_bytes().as_slice(),
                        candidate.snapshot_id.to_string(),
                        i64::try_from(candidate.head_sequence)
                            .map_err(|_| StoreError::SequenceTooLarge)?,
                    ],
                )
                .map_err(StoreError::PublishManifest)?
                != 1
            {
                return Err(StoreError::SourceDbLegacyDirectRebaseRequired(vehicle_id));
            }
            transaction
                .execute(
                    concat!(
                        "INSERT INTO ",
                        crate::db::import_table_names::import_projection_state_bridges_table!(),
                        "(
                    vehicle_id, base_snapshot_id, head_sequence, algorithm,
                    legacy_fingerprint_sha256, logical_fingerprint_sha256
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)"
                    ),
                    params![
                        vehicle_id.to_string(),
                        candidate.snapshot_id.to_string(),
                        i64::try_from(candidate.head_sequence)
                            .map_err(|_| StoreError::SequenceTooLarge)?,
                        SOURCE_DB_LEGACY_DIRECT_BRIDGE_ALGORITHM,
                        legacy_fingerprint.as_bytes().as_slice(),
                        logical_fingerprint.as_bytes().as_slice(),
                    ],
                )
                .map_err(StoreError::LineageCatalog)?;
            consume_import_generation_in_transaction(&transaction, run_id)?;
            if let Some(history) = history {
                history.write(self, &transaction)?;
                self.commit_catalogue_receipted_transaction(
                    transaction,
                    "history_direct_bridge",
                    vehicle_id,
                    candidate.snapshot_id,
                    StoreError::ImportGeneration,
                )?;
            } else {
                transaction.commit().map_err(StoreError::ImportGeneration)?;
            }
            Ok(SourceDbLegacyDirectBridgeResult {
                snapshot_id: candidate.snapshot_id,
                head_sequence: candidate.head_sequence,
                total_rows: candidate.total_rows,
            })
        })();
        finish_source_db_projection_state_transfer(
            result,
            detach_source_db_projection_state_transfer(self, &connection),
        )
    }

    /// True when the vehicle's current source fingerprint equals `fingerprint`.
    /// Unlike [`Self::manifest_for_snapshot_fingerprint`], this does not require
    /// a legacy full-snapshot `sync_manifests` row, so import deltas can skip.
    pub fn source_fingerprint_matches(
        &self,
        vehicle_id: Uuid,
        fingerprint: Sha256Digest,
    ) -> Result<bool, StoreError> {
        if vehicle_id.is_nil() {
            return Err(StoreError::NilVehicleId);
        }
        let connection = self.open()?;
        connection
            .query_row(
                "SELECT EXISTS(
                    SELECT 1 FROM snapshot_fingerprints
                     WHERE vehicle_id = ?1 AND fingerprint_sha256 = ?2
                )",
                params![vehicle_id.to_string(), fingerprint.as_bytes().as_slice()],
                |row| row.get(0),
            )
            .map_err(StoreError::Query)
    }

    pub fn manifest_for_vehicle(
        &self,
        vehicle_id: Uuid,
    ) -> Result<Option<SyncManifest>, StoreError> {
        let connection = self.open()?;
        let payload = connection
            .query_row(
                "SELECT manifest_json FROM sync_manifests \
                 WHERE vehicle_id = ?1
                   AND json_extract(manifest_json, '$.mode') = 'full_snapshot'
                 ORDER BY head_sequence DESC LIMIT 1",
                params![vehicle_id.to_string()],
                |row| row.get::<_, Vec<u8>>(0),
            )
            .optional()
            .map_err(StoreError::Query)?;
        payload.map(decode_manifest).transpose()
    }

    /// Load the exact manifest atomically associated with a source snapshot
    /// fingerprint. Legacy unbound fingerprints deliberately return `None`.
    pub fn manifest_for_snapshot_fingerprint(
        &self,
        vehicle_id: Uuid,
        fingerprint: Sha256Digest,
    ) -> Result<Option<SyncManifest>, StoreError> {
        if vehicle_id.is_nil() {
            return Err(StoreError::NilVehicleId);
        }
        let connection = self.open()?;
        let payload = connection
            .query_row(
                "SELECT manifests.manifest_json
                 FROM snapshot_fingerprints AS fingerprints
                 JOIN sync_manifests AS manifests
                   ON manifests.snapshot_id = fingerprints.snapshot_id
                  AND manifests.vehicle_id = fingerprints.vehicle_id
                  AND manifests.head_sequence = fingerprints.head_sequence
                 WHERE fingerprints.vehicle_id = ?1
                   AND fingerprints.fingerprint_sha256 = ?2",
                params![vehicle_id.to_string(), fingerprint.as_bytes().as_slice()],
                |row| row.get::<_, Vec<u8>>(0),
            )
            .optional()
            .map_err(StoreError::Query)?;
        payload.map(decode_manifest).transpose()
    }

    pub fn snapshot_fingerprint_is_current(
        &self,
        vehicle_id: Uuid,
        fingerprint: Sha256Digest,
    ) -> Result<bool, StoreError> {
        Ok(self
            .manifest_for_snapshot_fingerprint(vehicle_id, fingerprint)?
            .is_some())
    }

    /// Whether a pack is still authorized by any live catalogue row or by a
    /// retired lineage inside its physical-delete grace window. Candidate
    /// cleanup must use this stronger predicate: a retired client may still
    /// be reading an immutable object after it leaves `sync_packs`.
    #[cfg(test)]
    pub(crate) fn pack_sha256_is_retained(&self, sha256: &str) -> Result<bool, StoreError> {
        let now_ms = retired_lineage_clock_ms()?;
        let cutoff_ms = now_ms.saturating_sub(RETIRED_LINEAGE_PACK_DELETE_GRACE_MS);
        let connection = self.open()?;
        Ok(referenced_pack_rows_at(&connection, cutoff_ms)?
            .iter()
            .any(|(candidate, _, _)| candidate == sha256))
    }

    /// Snapshot all pack digests retained by the validated catalogue predicate.
    #[cfg(test)]
    pub(crate) fn retained_pack_sha256s(&self) -> Result<HashSet<String>, StoreError> {
        let now_ms = retired_lineage_clock_ms()?;
        let cutoff_ms = now_ms.saturating_sub(RETIRED_LINEAGE_PACK_DELETE_GRACE_MS);
        let connection = self.open()?;
        Ok(referenced_pack_rows_at(&connection, cutoff_ms)?
            .into_iter()
            .map(|(sha256, _, _)| sha256)
            .collect())
    }

    pub(crate) fn remove_unretained_pack(
        &self,
        publication_gate: &PublicationGate,
        sha256: Sha256Digest,
        candidate_path: &Path,
    ) -> Result<PackCleanupOutcome, StoreError> {
        let mut outcomes =
            self.remove_unretained_packs(publication_gate, [(sha256, candidate_path)])?;
        Ok(outcomes.pop().expect("one cleanup candidate"))
    }

    /// Verify newly created objects outside SQLite's writer lock. Bound the
    /// number of open files, then read all ownership facts once per batch
    /// under BEGIN IMMEDIATE. An older ungated writer cannot take ownership
    /// between that check and unlink. Keep the file open until the final
    /// descriptor-relative identity check to prevent inode reuse.
    pub(crate) fn remove_unretained_packs<'p>(
        &self,
        publication_gate: &PublicationGate,
        candidates: impl IntoIterator<Item = (Sha256Digest, &'p Path)>,
    ) -> Result<Vec<PackCleanupOutcome>, StoreError> {
        let report = self.remove_unretained_packs_reporting(publication_gate, candidates);
        match report.error {
            None => Ok(report.outcomes),
            Some(error) => Err(error),
        }
    }

    /// As [`Self::remove_unretained_packs`], but an error part-way keeps the
    /// outcomes of the candidates already handled (some may be unlinked).
    pub(crate) fn remove_unretained_packs_reporting<'p>(
        &self,
        publication_gate: &PublicationGate,
        candidates: impl IntoIterator<Item = (Sha256Digest, &'p Path)>,
    ) -> PackCleanupReport {
        let mut outcomes = Vec::new();
        let error = self
            .remove_unretained_packs_into(publication_gate, candidates, &mut outcomes, None)
            .err();
        PackCleanupReport { outcomes, error }
    }

    fn remove_unretained_packs_into<'p>(
        &self,
        _gate: &PublicationGate,
        candidates: impl IntoIterator<Item = (Sha256Digest, &'p Path)>,
        outcomes: &mut Vec<PackCleanupOutcome>,
        expiry: Option<(&ExpiredPhysicalDelivery, &PendingPhysicalV3Admission, i64)>,
    ) -> Result<(), StoreError> {
        let mut candidates = candidates.into_iter().peekable();
        if candidates.peek().is_none() {
            return Ok(());
        }
        let directory = self.packs_dir.join("sha256");
        let mut connection = self.open()?;
        while candidates.peek().is_some() {
            let mut prepared = Vec::with_capacity(DELIVERY_CLEANUP_BATCH);
            let content = open_directory_path_nofollow(&directory).map_err(|source| {
                StoreError::CleanupUnpublishedPack {
                    path: directory.clone(),
                    source,
                }
            })?;
            for (sha256, path) in candidates.by_ref().take(DELIVERY_CLEANUP_BATCH) {
                let digest = sha256.to_string();
                let name = format!("{digest}.sqlite.zst");
                if path != directory.join(&name) {
                    return Err(StoreError::UnsafeUnpublishedPackPath(path.to_path_buf()));
                }
                // A retained object is never ours to remove, even if opening
                // or validating its body failed. Defer that result until the
                // authoritative ownership check below.
                let expired = expiry.and_then(|(group, _, _)| group.objects.get(prepared.len()));
                let check = verify_unpublished_pack(&content, &name, path, &digest, expired);
                prepared.push((digest, name, path, check));
            }

            let transaction = connection
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(StoreError::Begin)?;
            let wall = retired_lineage_clock_ms()?;
            let now = expiry.map_or(wall, |(_, _, at)| wall.min(at));
            if let Some((group, head, _)) = expiry {
                // A whole expired head must fit one batch. Recheck the
                // public head, deadline and exact members under the lock.
                if candidates.peek().is_some()
                    || !ExpiredPhysicalDelivery::due(&transaction, head, now)?.contains(group)
                {
                    return Ok(());
                }
            }
            let cutoff = now.saturating_sub(RETIRED_LINEAGE_PACK_DELETE_GRACE_MS);
            let mut retained: HashSet<_> = referenced_pack_rows_at(&transaction, cutoff)?
                .into_iter()
                .map(|(digest, _, _)| digest)
                .collect();
            retained.extend(crate::data_recovery::live_backup_pack_pins(
                &transaction,
                now,
            )?);
            let reserved = handback_candidate_files_in(&transaction)?;
            let protected = |digest: &str, name: &str| {
                retained.contains(digest)
                    || reserved
                        .as_ref()
                        .is_none_or(|paths| paths.contains(&Path::new("sha256").join(name)))
            };
            // Preserve the complete expired receipt while any of its
            // objects has an owner, including a backup or slow reader.
            if expiry.is_some() {
                if prepared
                    .iter()
                    .any(|(digest, name, _, _)| protected(digest, name))
                {
                    return Ok(());
                }
                // Report any known error before unlinking even the first
                // member. A later filesystem failure still leaves the
                // receipt in place for retry.
                if let Some(index) = prepared.iter().position(|(_, _, _, check)| check.is_err()) {
                    return prepared.swap_remove(index).3.map(|_| ());
                }
            }
            let mut removed = HashSet::new();
            for (digest, name, path, check) in prepared {
                if protected(&digest, &name) {
                    outcomes.push(PackCleanupOutcome::Retained);
                    continue;
                }
                if removed.contains(&digest) {
                    outcomes.push(PackCleanupOutcome::Missing);
                    continue;
                }
                let Some((_held, opened)) = check? else {
                    outcomes.push(PackCleanupOutcome::Missing);
                    continue;
                };
                let failure = |source: Errno| StoreError::CleanupUnpublishedPack {
                    path: path.to_path_buf(),
                    source: source.into(),
                };
                let current =
                    statat(&content, name.as_str(), AtFlags::SYMLINK_NOFOLLOW).map_err(failure)?;
                if !same_unpublished_pack(&current, &opened) {
                    return Err(StoreError::UnsafeUnpublishedPackPath(path.to_path_buf()));
                }
                unlinkat(&content, name.as_str(), AtFlags::empty()).map_err(failure)?;
                content
                    .sync_all()
                    .map_err(|source| StoreError::CleanupUnpublishedPack {
                        path: path.to_path_buf(),
                        source,
                    })?;
                removed.insert(digest);
                outcomes.push(PackCleanupOutcome::Removed);
            }
            if let Some((group, head, _)) = expiry {
                group.forget(&transaction, head.vehicle_id, cutoff)?;
            }
            transaction.commit().map_err(StoreError::LineageCatalog)?;
        }
        Ok(())
    }

    pub fn record_snapshot_fingerprint(
        &self,
        manifest: &SyncManifest,
        fingerprint: Sha256Digest,
    ) -> Result<(), StoreError> {
        if manifest.vehicle_id.is_nil() {
            return Err(StoreError::NilVehicleId);
        }
        let mut connection = self.open()?;
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(StoreError::Begin)?;
        record_snapshot_fingerprint_in_transaction(&transaction, manifest, fingerprint)?;
        transaction.commit().map_err(StoreError::PublishManifest)
    }

    /// Reserve a full-snapshot marker while the caller owns the publication
    /// gate. Other modules cannot reserve a marker without this token.
    pub(crate) fn reserve_next_full_snapshot_sequence(
        &self,
        _publication_gate: &PublicationGate,
        vehicle_id: Uuid,
    ) -> Result<u64, StoreError> {
        self.next_full_snapshot_sequence_while_gated(vehicle_id)
    }

    /// Durably reserve the next full-snapshot marker while owning the
    /// publication gate for this single reservation.
    ///
    /// This compatibility seam keeps callers from bypassing publication
    /// serialization without exposing the gate token itself. Workflows that
    /// already hold the gate should use `reserve_next_full_snapshot_sequence`.
    pub fn next_full_snapshot_sequence(&self, vehicle_id: Uuid) -> Result<u64, StoreError> {
        let publication_gate = self.try_acquire_publication_gate()?;
        self.reserve_next_full_snapshot_sequence(&publication_gate, vehicle_id)
    }

    /// Durably reserve the next full-snapshot marker for one Hub vehicle.
    ///
    /// Reservation happens before pack construction, so a failed unpublished
    /// build can leave a harmless gap. It cannot reuse a marker already handed
    /// to another process, keeping successful publications totally ordered.
    fn next_full_snapshot_sequence_while_gated(&self, vehicle_id: Uuid) -> Result<u64, StoreError> {
        if vehicle_id.is_nil() {
            return Err(StoreError::NilVehicleId);
        }
        let mut connection = self.open()?;
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(StoreError::Begin)?;
        // The counter records reservations, while the catalogue can also be
        // advanced by a live publisher. The caller holds the publication gate.
        let next_counter: Option<i64> = transaction
            .query_row(
                "SELECT next_sequence FROM vehicle_snapshot_sequences WHERE vehicle_id = ?1",
                params![vehicle_id.to_string()],
                |row| row.get(0),
            )
            .optional()
            .map_err(StoreError::Query)?;
        let catalog_head: Option<i64> = transaction
            .query_row(
                "SELECT MAX(head_sequence) FROM (
                    SELECT head_sequence FROM sync_manifests WHERE vehicle_id = ?1
                    UNION ALL
                    SELECT head_sequence FROM sync_heads WHERE vehicle_id = ?1
                 )",
                params![vehicle_id.to_string()],
                |row| row.get(0),
            )
            .map_err(StoreError::Query)?;
        let reserved = catalog_head
            .unwrap_or(0)
            .max(next_counter.unwrap_or(1).saturating_sub(1))
            .checked_add(1)
            .ok_or(StoreError::SequenceExhausted)?;
        let next_sequence = reserved
            .checked_add(1)
            .ok_or(StoreError::SequenceExhausted)?;
        transaction
            .execute(
                "INSERT INTO vehicle_snapshot_sequences (vehicle_id, next_sequence)
                 VALUES (?1, ?2)
                 ON CONFLICT(vehicle_id) DO UPDATE SET
                    next_sequence = MAX(vehicle_snapshot_sequences.next_sequence, excluded.next_sequence)",
                params![vehicle_id.to_string(), next_sequence],
            )
            .map_err(StoreError::Query)?;
        transaction.commit().map_err(StoreError::Query)?;
        u64::try_from(reserved)
            .ok()
            .filter(|sequence| *sequence >= 1)
            .ok_or(StoreError::SequenceExhausted)
    }

    /// Make the pack catalogue, imported lifecycle recovery state, geofences,
    /// fingerprint, and staging cleanup visible in one SQLite transaction.
    /// Callers retain immutable pack chunks before this transaction starts.
    pub fn finalize_import_generation(
        &self,
        run_id: Uuid,
        source_id: Uuid,
        vehicle_id: Uuid,
        car_id: i64,
        updated_at_ms: i64,
        manifest: &SyncManifest,
        fingerprint: Sha256Digest,
        geofences: &[crate::source_db_projection::SourceDbGeofence],
    ) -> Result<(), StoreError> {
        self.finalize_import_generation_with_metadata(
            run_id,
            source_id,
            vehicle_id,
            car_id,
            updated_at_ms,
            manifest,
            fingerprint,
            geofences,
            None,
        )
    }

    /// Finalize an imported V2 base while retaining the exact immutable
    /// projection binding that wrote it.
    pub fn finalize_import_generation_with_binding(
        &self,
        run_id: Uuid,
        source_id: Uuid,
        vehicle_id: Uuid,
        car_id: i64,
        updated_at_ms: i64,
        manifest: &SyncManifest,
        fingerprint: Sha256Digest,
        geofences: &[crate::source_db_projection::SourceDbGeofence],
        binding: &ProjectionBinding,
    ) -> Result<(), StoreError> {
        self.finalize_import_generation_with_metadata(
            run_id,
            source_id,
            vehicle_id,
            car_id,
            updated_at_ms,
            manifest,
            fingerprint,
            geofences,
            Some(binding),
        )
    }

    /// Finalize a direct source database V2 base together with its sealed,
    /// digest-only state. That state is the sole current-history catalogue:
    /// legacy deletion inventory requests derive their non-car view from it
    /// instead of retaining a second multi-million-row copy. Set
    /// `retain_legacy_inventory` only for the older staged importer.
    pub fn finalize_import_generation_with_projection_state(
        &self,
        run_id: Uuid,
        source_id: Uuid,
        vehicle_id: Uuid,
        car_id: i64,
        updated_at_ms: i64,
        manifest: &SyncManifest,
        fingerprint: Sha256Digest,
        geofences: &[crate::source_db_projection::SourceDbGeofence],
        binding: &ProjectionBinding,
        projection_state: &SourceDbProjectionState,
        retain_legacy_inventory: bool,
    ) -> Result<(), StoreError> {
        self.finalize_import_generation_with_projection_state_inner(
            run_id,
            source_id,
            vehicle_id,
            car_id,
            updated_at_ms,
            manifest,
            fingerprint,
            geofences,
            binding,
            projection_state,
            None,
            retain_legacy_inventory,
            None,
            None,
        )
    }

    /// As [`Self::finalize_import_generation_with_projection_state`], while
    /// atomically seeding the selected car and completed-drive read models.
    #[cfg(test)]
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn finalize_import_generation_with_projection_state_and_materialisation(
        &self,
        run_id: Uuid,
        source_id: Uuid,
        vehicle_id: Uuid,
        car_id: i64,
        updated_at_ms: i64,
        manifest: &SyncManifest,
        fingerprint: Sha256Digest,
        geofences: &[crate::source_db_projection::SourceDbGeofence],
        binding: &ProjectionBinding,
        projection_state: &SourceDbProjectionState,
        materialised_car: &ProjectionCar,
        materialised_drives: &[ProjectionDrive],
        retain_legacy_inventory: bool,
    ) -> Result<(), StoreError> {
        self.finalize_import_generation_with_projection_state_and_charge_history(
            run_id,
            source_id,
            vehicle_id,
            car_id,
            updated_at_ms,
            manifest,
            fingerprint,
            geofences,
            binding,
            projection_state,
            DirectImportMaterialisation::car_and_drives(
                materialised_car,
                materialised_drives,
            ),
            retain_legacy_inventory,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn finalize_import_generation_with_projection_state_and_charge_history(
        &self,
        run_id: Uuid,
        source_id: Uuid,
        vehicle_id: Uuid,
        car_id: i64,
        updated_at_ms: i64,
        manifest: &SyncManifest,
        fingerprint: Sha256Digest,
        geofences: &[crate::source_db_projection::SourceDbGeofence],
        binding: &ProjectionBinding,
        projection_state: &SourceDbProjectionState,
        materialisation: DirectImportMaterialisation<'_>,
        retain_legacy_inventory: bool,
    ) -> Result<(), StoreError> {
        self.finalize_import_generation_with_projection_state_inner(
            run_id,
            source_id,
            vehicle_id,
            car_id,
            updated_at_ms,
            manifest,
            fingerprint,
            geofences,
            binding,
            projection_state,
            Some(materialisation),
            retain_legacy_inventory,
            None,
            None,
        )
    }

    /// Rotate only a verified import lineage; generic second-base publication
    /// remains forbidden. Current state and prior checkpoint retention commit together.
    #[cfg(test)]
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn finalize_import_generation_replacing_base_with_materialisation(
        &self,
        gate: &PublicationGate,
        expected: &LineageManifestV2,
        run_id: Uuid,
        source_id: Uuid,
        vehicle_id: Uuid,
        car_id: i64,
        updated_at_ms: i64,
        manifest: &SyncManifest,
        fingerprint: Sha256Digest,
        geofences: &[crate::source_db_projection::SourceDbGeofence],
        binding: &ProjectionBinding,
        projection_state: &SourceDbProjectionState,
        car: &ProjectionCar,
        drives: &[ProjectionDrive],
        history: Option<&PreparedHistorySuccessor<'_>>,
    ) -> Result<(), StoreError> {
        self.finalize_import_generation_replacing_base_with_charge_history(
            gate,
            expected,
            run_id,
            source_id,
            vehicle_id,
            car_id,
            updated_at_ms,
            manifest,
            fingerprint,
            geofences,
            binding,
            projection_state,
            DirectImportMaterialisation::car_and_drives(car, drives),
            history,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn finalize_import_generation_replacing_base_with_charge_history(
        &self,
        _gate: &PublicationGate,
        expected: &LineageManifestV2,
        run_id: Uuid,
        source_id: Uuid,
        vehicle_id: Uuid,
        car_id: i64,
        updated_at_ms: i64,
        manifest: &SyncManifest,
        fingerprint: Sha256Digest,
        geofences: &[crate::source_db_projection::SourceDbGeofence],
        binding: &ProjectionBinding,
        projection_state: &SourceDbProjectionState,
        materialisation: DirectImportMaterialisation<'_>,
        history: Option<&PreparedHistorySuccessor<'_>>,
    ) -> Result<(), StoreError> {
        let current = self
            .lineage_manifest_for_vehicle(vehicle_id)?
            .ok_or(StoreError::LineageCatalogConflict)?;
        if serde_json::to_vec(&current).map_err(StoreError::SerializeManifest)?
            != serde_json::to_vec(expected).map_err(StoreError::SerializeManifest)?
            || expected.schema != HUB_PROJECTION_SCHEMA_V2
            || expected.installation_id != binding.installation_id
            || expected.account_id != binding.account_id
            || expected.vehicle_id != binding.vehicle_id
            || expected.generation != binding.generation
            || manifest.snapshot_id == expected.base.snapshot_id
            || manifest.head_sequence <= expected.head_sequence
        {
            return Err(StoreError::LineageCatalogConflict);
        }
        self.finalize_import_generation_with_projection_state_inner(
            run_id,
            source_id,
            vehicle_id,
            car_id,
            updated_at_ms,
            manifest,
            fingerprint,
            geofences,
            binding,
            projection_state,
            Some(materialisation),
            false,
            Some(BaseReplacement::Import(expected)),
            history,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn finalize_import_generation_with_projection_state_inner(
        &self,
        run_id: Uuid,
        source_id: Uuid,
        vehicle_id: Uuid,
        car_id: i64,
        updated_at_ms: i64,
        manifest: &SyncManifest,
        fingerprint: Sha256Digest,
        geofences: &[crate::source_db_projection::SourceDbGeofence],
        binding: &ProjectionBinding,
        projection_state: &SourceDbProjectionState,
        materialisation: Option<DirectImportMaterialisation<'_>>,
        retain_legacy_inventory: bool,
        replacement: Option<BaseReplacement<'_>>,
        history: Option<&PreparedHistorySuccessor<'_>>,
    ) -> Result<(), StoreError> {
        let publication = ImportBasePublication {
            run_id,
            source_id,
            vehicle_id,
            car_id,
            updated_at_ms,
            manifest,
            geofences,
            binding,
            materialisation,
            retain_legacy_inventory,
            replacement,
        };
        publication.validate()?;
        let transfer = projection_state
            .sealed_transfer_for_import_generation(run_id, binding.selected_car_id)?;
        let mut connection = self.open()?;
        attach_source_db_projection_state_transfer(&connection, &transfer)?;
        let result = (|| -> Result<(), StoreError> {
            let transaction = connection
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(StoreError::Begin)?;
            if let Some(history) = history {
                history.check_predecessor(&transaction, run_id, binding)?;
            }
            publish_import_base_in_transaction(&transaction, &publication, &transfer)?;
            finish_import_base_generation_in_transaction(&transaction, &publication, fingerprint)?;
            if let Some(history) = history {
                history.write(self, &transaction)?;
            }
            self.commit_catalogue_receipted_transaction(
                transaction,
                "import_generation_projection_state",
                vehicle_id,
                manifest.snapshot_id,
                StoreError::ImportGeneration,
            )
        })();
        finish_source_db_projection_state_transfer(
            result,
            detach_source_db_projection_state_transfer(self, &connection),
        )
    }
    /// Atomically publish a first schema-2.1 import and its prepared
    /// schema-2.2 successor. The immutable schema-2.2 no-op must be durable
    /// before this catalogue transaction; neither manifest is visible alone.
    #[allow(clippy::too_many_arguments)]
    #[cfg(test)]
    pub(crate) fn finalize_import_generation_with_projection_state_and_schema_22(
        &self,
        publication_gate: &PublicationGate,
        run_id: Uuid,
        source_id: Uuid,
        vehicle_id: Uuid,
        car_id: i64,
        updated_at_ms: i64,
        manifest: &SyncManifest,
        fingerprint: Sha256Digest,
        geofences: &[crate::source_db_projection::SourceDbGeofence],
        binding: &ProjectionBinding,
        projection_state: &SourceDbProjectionState,
        schema_22_manifest: &SyncManifest,
        schema_22_noop: &crate::updates_delivery::SignedNoOpState,
    ) -> Result<(), StoreError> {
        self.finalize_import_generation_with_projection_state_and_schema_22_inner(
            publication_gate,
            run_id,
            source_id,
            vehicle_id,
            car_id,
            updated_at_ms,
            manifest,
            fingerprint,
            geofences,
            binding,
            projection_state,
            None,
            schema_22_manifest,
            schema_22_noop,
            None,
        )
    }

    #[cfg(test)]
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn finalize_import_generation_with_projection_state_and_schema_22_and_materialisation(
        &self,
        publication_gate: &PublicationGate,
        run_id: Uuid,
        source_id: Uuid,
        vehicle_id: Uuid,
        car_id: i64,
        updated_at_ms: i64,
        manifest: &SyncManifest,
        fingerprint: Sha256Digest,
        geofences: &[crate::source_db_projection::SourceDbGeofence],
        binding: &ProjectionBinding,
        projection_state: &SourceDbProjectionState,
        materialised_car: &ProjectionCar,
        materialised_drives: &[ProjectionDrive],
        schema_22_manifest: &SyncManifest,
        schema_22_noop: &crate::updates_delivery::SignedNoOpState,
        physical_head: Option<(
            &crate::sync::physical_fragments::StagedPhysicalProjectionV3,
            &ImportPublicationIntent,
        )>,
    ) -> Result<(), StoreError> {
        self.finalize_import_generation_with_projection_state_and_schema_22_and_charge_history(
            publication_gate,
            run_id,
            source_id,
            vehicle_id,
            car_id,
            updated_at_ms,
            manifest,
            fingerprint,
            geofences,
            binding,
            projection_state,
            DirectImportMaterialisation::car_and_drives(
                materialised_car,
                materialised_drives,
            ),
            schema_22_manifest,
            schema_22_noop,
            physical_head,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn finalize_import_generation_with_projection_state_and_schema_22_and_charge_history(
        &self,
        publication_gate: &PublicationGate,
        run_id: Uuid,
        source_id: Uuid,
        vehicle_id: Uuid,
        car_id: i64,
        updated_at_ms: i64,
        manifest: &SyncManifest,
        fingerprint: Sha256Digest,
        geofences: &[crate::source_db_projection::SourceDbGeofence],
        binding: &ProjectionBinding,
        projection_state: &SourceDbProjectionState,
        materialisation: DirectImportMaterialisation<'_>,
        schema_22_manifest: &SyncManifest,
        schema_22_noop: &crate::updates_delivery::SignedNoOpState,
        physical_head: Option<(
            &crate::sync::physical_fragments::StagedPhysicalProjectionV3,
            &ImportPublicationIntent,
        )>,
    ) -> Result<(), StoreError> {
        self.finalize_import_generation_with_projection_state_and_schema_22_inner(
            publication_gate,
            run_id,
            source_id,
            vehicle_id,
            car_id,
            updated_at_ms,
            manifest,
            fingerprint,
            geofences,
            binding,
            projection_state,
            Some(materialisation),
            schema_22_manifest,
            schema_22_noop,
            physical_head,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn finalize_import_generation_with_projection_state_and_schema_22_inner(
        &self,
        publication_gate: &PublicationGate,
        run_id: Uuid,
        source_id: Uuid,
        vehicle_id: Uuid,
        car_id: i64,
        updated_at_ms: i64,
        manifest: &SyncManifest,
        fingerprint: Sha256Digest,
        geofences: &[crate::source_db_projection::SourceDbGeofence],
        binding: &ProjectionBinding,
        projection_state: &SourceDbProjectionState,
        materialisation: Option<DirectImportMaterialisation<'_>>,
        schema_22_manifest: &SyncManifest,
        schema_22_noop: &crate::updates_delivery::SignedNoOpState,
        physical_head: Option<(
            &crate::sync::physical_fragments::StagedPhysicalProjectionV3,
            &ImportPublicationIntent,
        )>,
    ) -> Result<(), StoreError> {
        if run_id.is_nil()
            || source_id.is_nil()
            || vehicle_id.is_nil()
            || car_id <= 0
            || manifest.vehicle_id != vehicle_id
        {
            return Err(StoreError::InvalidImportGeneration);
        }
        validate_immutable_v2_base_binding(manifest, binding)?;
        if source_id != binding.account_id || car_id != binding.selected_car_id {
            return Err(StoreError::LineageCatalogConflict);
        }
        if schema_22_manifest.vehicle_id != vehicle_id
            || schema_22_manifest.installation_id != binding.installation_id
            || schema_22_manifest.account_id != binding.account_id
            || schema_22_manifest.generation != binding.generation
            || schema_22_manifest.head_sequence <= manifest.head_sequence
        {
            return Err(StoreError::LineageCatalogConflict);
        }
        let physical_head = physical_head
            .map(|(candidate, intent)| {
                if &candidate.binding != binding
                    || &intent.binding != binding
                    || intent.run_id != run_id
                    || candidate.manifest.head_sequence != 1
                {
                    return Err(StoreError::PhysicalV3AdmissionInvalid);
                }
                self.verify_physical_v3_candidate(candidate)
                    .map(|admission| (admission, intent))
            })
            .transpose()?;
        self.prepare_schema_22_manifest_pair(
            publication_gate,
            schema_22_manifest,
            schema_22_noop,
            None,
        )?;
        let transfer = projection_state
            .sealed_transfer_for_import_generation(run_id, binding.selected_car_id)?;
        let mut connection = self.open()?;
        attach_source_db_projection_state_transfer(&connection, &transfer)?;
        let result = (|| -> Result<(), StoreError> {
            let transaction = connection
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(StoreError::Begin)?;
            // A publication that does not plan the seam may not publish over
            // the Hub's own collection (design M03-SEAM-R3, section 4).
            refuse_unplanned_import_seam_in_transaction(&transaction, &vehicle_id.to_string())?;
            let (encoded, base_last_observation_id, base_updated_at_ms): (String, i64, i64) =
                transaction
                    .query_row(
                        "SELECT sessions.session_json, generations.base_last_observation_id,
                            generations.base_updated_at_ms
                         FROM import_generation_sessions AS sessions
                         JOIN import_generations AS generations USING(run_id)
                         WHERE generations.run_id = ?1 AND generations.source_id = ?2
                           AND generations.vehicle_id = ?3 AND generations.car_id = ?4
                           AND generations.status = 'staging'",
                        params![
                            run_id.to_string(),
                            source_id.to_string(),
                            vehicle_id.to_string(),
                            car_id
                        ],
                        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
                    )
                    .optional()
                    .map_err(StoreError::ImportGeneration)?
                    .ok_or(StoreError::ImportGenerationNotFound)?;
            let session =
                serde_json::from_str(&encoded).map_err(|_| StoreError::InvalidLifecycleSession)?;
            publish_manifest_in_transaction(&transaction, manifest, Some(binding))?;
            publish_schema_22_manifest_in(&transaction, schema_22_manifest)?;
            if let Some(materialisation) = materialisation {
                reconcile_imported_materialisation_in_transaction(
                    &transaction,
                    vehicle_id,
                    car_id,
                    materialisation,
                    ImportedProjectionRows::Attached,
                    PriorImportedDriveRows::None,
                )?;
                if let Some(charges) = materialisation.charges {
                    reconcile_imported_charge_history_in_transaction(
                        &transaction,
                        vehicle_id,
                        car_id,
                        charges,
                        ImportedChargeSamples::Reconcile(materialisation.charge_sample_stage),
                        None,
                        materialisation.sample_pack_plan,
                        materialisation.sample_stage_planned,
                        ImportedProjectionRows::Attached,
                    )?;
                }
            }
            promote_imported_open_session_in_transaction(
                &transaction,
                source_id,
                vehicle_id,
                car_id,
                &session,
                updated_at_ms,
                Some((base_last_observation_id, base_updated_at_ms)),
            )?;
            replace_source_db_import_projection_state_from_attached_in_transaction(
                &transaction,
                vehicle_id,
                binding.account_id,
                manifest.snapshot_id,
                manifest.head_sequence,
                binding.selected_car_id,
                &transfer,
                ProjectionInstall::Base,
            )?;
            upsert_geofences_in_transaction(&transaction, vehicle_id, geofences)?;
            record_snapshot_fingerprint_in_transaction(&transaction, manifest, fingerprint)?;
            consume_import_generation_in_transaction(&transaction, run_id)?;
            if let Some((admission, intent)) = &physical_head {
                publish_first_physical_v3_admission_in(&transaction, admission)?;
                finish_history_import_revision_in(&transaction, intent, None, admission.snapshot_id)?;
                if !self.physical_v3_admission_served_in(&transaction, vehicle_id, admission.snapshot_id)? {
                    return Err(StoreError::ImportGenerationConflict);
                }
            }
            self.commit_catalogue_receipted_transaction(
                transaction,
                "import_generation_projection_state_schema_22",
                vehicle_id,
                schema_22_manifest.snapshot_id,
                StoreError::ImportGeneration,
            )
        })();
        finish_source_db_projection_state_transfer(
            result,
            detach_source_db_projection_state_transfer(self, &connection),
        )
    }

    fn finalize_import_generation_with_metadata(
        &self,
        run_id: Uuid,
        source_id: Uuid,
        vehicle_id: Uuid,
        car_id: i64,
        updated_at_ms: i64,
        manifest: &SyncManifest,
        fingerprint: Sha256Digest,
        geofences: &[crate::source_db_projection::SourceDbGeofence],
        binding: Option<&ProjectionBinding>,
    ) -> Result<(), StoreError> {
        if run_id.is_nil()
            || source_id.is_nil()
            || vehicle_id.is_nil()
            || car_id <= 0
            || manifest.vehicle_id != vehicle_id
        {
            return Err(StoreError::InvalidImportGeneration);
        }
        if manifest.schema == HUB_PROJECTION_SCHEMA_V2 && binding.is_none() {
            return Err(StoreError::ImmutableBaseBindingMissing(vehicle_id));
        }
        if let Some(binding) = binding {
            validate_immutable_v2_base_binding(manifest, binding)?;
        }
        let mut connection = self.open()?;
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(StoreError::Begin)?;
        // A publication that does not plan the seam may not publish over
        // the Hub's own collection (design M03-SEAM-R3, section 4).
        refuse_unplanned_import_seam_in_transaction(&transaction, &vehicle_id.to_string())?;
        let (encoded, base_last_observation_id, base_updated_at_ms): (String, i64, i64) =
            transaction
                .query_row(
                    "SELECT sessions.session_json, generations.base_last_observation_id,
                        generations.base_updated_at_ms
                 FROM import_generation_sessions AS sessions
                 JOIN import_generations AS generations USING(run_id)
                 WHERE generations.run_id = ?1 AND generations.source_id = ?2
                   AND generations.vehicle_id = ?3 AND generations.car_id = ?4
                   AND generations.status = 'staging'",
                    params![
                        run_id.to_string(),
                        source_id.to_string(),
                        vehicle_id.to_string(),
                        car_id
                    ],
                    |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
                )
                .optional()
                .map_err(StoreError::ImportGeneration)?
                .ok_or(StoreError::ImportGenerationNotFound)?;
        let session =
            serde_json::from_str(&encoded).map_err(|_| StoreError::InvalidLifecycleSession)?;
        publish_manifest_in_transaction(&transaction, manifest, binding)?;
        promote_imported_open_session_in_transaction(
            &transaction,
            source_id,
            vehicle_id,
            car_id,
            &session,
            updated_at_ms,
            Some((base_last_observation_id, base_updated_at_ms)),
        )?;
        upsert_geofences_in_transaction(&transaction, vehicle_id, geofences)?;
        record_snapshot_fingerprint_in_transaction(&transaction, manifest, fingerprint)?;
        consume_import_generation_in_transaction(&transaction, run_id)?;
        self.commit_catalogue_receipted_transaction(
            transaction,
            "import_generation",
            vehicle_id,
            manifest.snapshot_id,
            StoreError::ImportGeneration,
        )
    }

    /// Atomically catalogue a sealed import history snapshot and its source
    /// fingerprint. Callers retain immutable pack chunks before this call.
    pub fn finalize_import_snapshot(
        &self,
        manifest: &SyncManifest,
        fingerprint: Sha256Digest,
        geofences: &[crate::source_db_projection::SourceDbGeofence],
    ) -> Result<(), StoreError> {
        self.finalize_import_snapshot_with_metadata(
            manifest,
            fingerprint,
            geofences,
            None,
            None,
            None,
        )
    }

    /// As [`Self::finalize_import_snapshot`], but records the exact V2 base
    /// binding that was used to write the immutable pack.  All production V2
    /// publishers must use this entry point; a later delta must never infer
    /// account, generation, or selected car from mutable local state.
    /// Its producers publish the store's own materialised history (the
    /// collector and terrain), which the seam guard does not refuse.
    pub fn finalize_import_snapshot_with_binding(
        &self,
        manifest: &SyncManifest,
        fingerprint: Sha256Digest,
        geofences: &[crate::source_db_projection::SourceDbGeofence],
        binding: &ProjectionBinding,
    ) -> Result<(), StoreError> {
        self.finalize_snapshot_with_metadata(
            manifest,
            fingerprint,
            geofences,
            Some(binding),
            None,
            None,
            SnapshotPublisher::OwnHistory,
        )
    }

    /// Atomically catalogue a source database V2 base together with the exact
    /// source-owned projection inventory.  The inventory is what permits a
    /// future source rewrite to emit precise tombstones rather than silently
    /// retaining removed rows on a client.
    pub fn finalize_source_db_import_snapshot(
        &self,
        manifest: &SyncManifest,
        fingerprint: Sha256Digest,
        geofences: &[crate::source_db_projection::SourceDbGeofence],
        binding: &ProjectionBinding,
        inventory: &SourceDbImportProjectionInventory,
    ) -> Result<(), StoreError> {
        self.finalize_import_snapshot_with_metadata(
            manifest,
            fingerprint,
            geofences,
            Some(binding),
            Some(inventory),
            None,
        )
    }

    /// Atomically catalogue a source database V2 base with both legacy deletion
    /// inventory and the digest-only state needed by a later sparse successor.
    pub fn finalize_source_db_import_snapshot_with_projection_state(
        &self,
        manifest: &SyncManifest,
        fingerprint: Sha256Digest,
        geofences: &[crate::source_db_projection::SourceDbGeofence],
        binding: &ProjectionBinding,
        inventory: &SourceDbImportProjectionInventory,
        projection_state: &SourceDbProjectionState,
    ) -> Result<(), StoreError> {
        self.finalize_import_snapshot_with_metadata(
            manifest,
            fingerprint,
            geofences,
            Some(binding),
            Some(inventory),
            Some(projection_state),
        )
    }

    fn finalize_import_snapshot_with_metadata(
        &self,
        manifest: &SyncManifest,
        fingerprint: Sha256Digest,
        geofences: &[crate::source_db_projection::SourceDbGeofence],
        binding: Option<&ProjectionBinding>,
        inventory: Option<&SourceDbImportProjectionInventory>,
        projection_state: Option<&SourceDbProjectionState>,
    ) -> Result<(), StoreError> {
        self.finalize_snapshot_with_metadata(
            manifest,
            fingerprint,
            geofences,
            binding,
            inventory,
            projection_state,
            SnapshotPublisher::SourceImport,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn finalize_snapshot_with_metadata(
        &self,
        manifest: &SyncManifest,
        fingerprint: Sha256Digest,
        geofences: &[crate::source_db_projection::SourceDbGeofence],
        binding: Option<&ProjectionBinding>,
        inventory: Option<&SourceDbImportProjectionInventory>,
        projection_state: Option<&SourceDbProjectionState>,
        publisher: SnapshotPublisher,
    ) -> Result<(), StoreError> {
        if manifest.schema == HUB_PROJECTION_SCHEMA_V2 && binding.is_none() {
            return Err(StoreError::ImmutableBaseBindingMissing(manifest.vehicle_id));
        }
        if let Some(binding) = binding {
            validate_immutable_v2_base_binding(manifest, binding)?;
        }
        if let Some(inventory) = inventory {
            let binding = binding.ok_or(StoreError::LineageCatalogConflict)?;
            validate_source_db_import_inventory(manifest, binding, inventory)?;
        }
        if projection_state.is_some() && inventory.is_none() {
            return Err(StoreError::LineageCatalogConflict);
        }
        let mut connection = self.open()?;
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(StoreError::Begin)?;
        // An import publication that does not plan the seam may not publish
        // over the Hub's own collection (design M03-SEAM-R3, section 4). The
        // store's own history is not an import: it is what the seam left, so
        // it has nothing to plan, and the Hub's collection must publish.
        if publisher == SnapshotPublisher::SourceImport {
            refuse_unplanned_import_seam_in_transaction(
                &transaction,
                &manifest.vehicle_id.to_string(),
            )?;
        }
        publish_manifest_in_transaction(&transaction, manifest, binding)?;
        if let Some(inventory) = inventory {
            replace_source_db_import_inventory_in_transaction(
                &transaction,
                manifest.vehicle_id,
                manifest.snapshot_id,
                manifest.head_sequence,
                inventory,
                true,
            )?;
        }
        if let Some(projection_state) = projection_state {
            let binding = binding.ok_or(StoreError::LineageCatalogConflict)?;
            replace_source_db_import_projection_state_in_transaction(
                &transaction,
                manifest.vehicle_id,
                binding.account_id,
                manifest.snapshot_id,
                manifest.head_sequence,
                binding.selected_car_id,
                projection_state,
                true,
            )?;
        }
        upsert_geofences_in_transaction(&transaction, manifest.vehicle_id, geofences)?;
        record_snapshot_fingerprint_in_transaction(&transaction, manifest, fingerprint)?;
        self.commit_catalogue_receipted_transaction(
            transaction,
            "import_snapshot",
            manifest.vehicle_id,
            manifest.snapshot_id,
            StoreError::PublishManifest,
        )
    }

    /// Start an inactive import generation. Nothing in this generation is
    /// visible to lifecycle reads or published manifests.
    pub fn begin_import_generation(
        &self,
        source_id: Uuid,
        vehicle_id: Uuid,
        car_id: i64,
        created_at_ms: i64,
    ) -> Result<Uuid, StoreError> {
        if source_id.is_nil() {
            return Err(StoreError::NilSourceId);
        }
        if vehicle_id.is_nil() {
            return Err(StoreError::NilVehicleId);
        }
        require_positive_db(car_id, "import car_id")?;
        validate_timestamp("import generation created_at_ms", created_at_ms)?;
        let run_id = Uuid::new_v4();
        let connection = self.open()?;
        // Third always-on review: a recording Hub starts no import generation.
        refuse_while_recording(&connection)?;
        let (base_last_observation_id, base_updated_at_ms): (i64, i64) = connection
            .query_row(
                "SELECT last_observation_id, updated_at_ms
                 FROM vehicle_lifecycle_state WHERE vehicle_id = ?1",
                params![vehicle_id.to_string()],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(StoreError::ImportGeneration)?
            .unwrap_or((0, 0));
        connection
            .execute(
                "INSERT INTO import_generations(
                    run_id, source_id, vehicle_id, car_id, status, created_at_ms,
                    base_last_observation_id, base_updated_at_ms
                 ) VALUES (?1, ?2, ?3, ?4, 'staging', ?5, ?6, ?7)",
                params![
                    run_id.to_string(),
                    source_id.to_string(),
                    vehicle_id.to_string(),
                    car_id,
                    created_at_ms,
                    base_last_observation_id,
                    base_updated_at_ms
                ],
            )
            .map_err(StoreError::ImportGeneration)?;
        Ok(run_id)
    }

    /// Replace the inactive generation's open-session image. This is safe to
    /// call after each bounded source read; active lifecycle state is untouched.
    pub fn stage_import_generation_session(
        &self,
        run_id: Uuid,
        session: &SourceDbOpenSession,
    ) -> Result<(), StoreError> {
        if run_id.is_nil() {
            return Err(StoreError::InvalidImportGeneration);
        }
        session
            .validate()
            .map_err(|_| StoreError::InvalidLifecycleSession)?;
        let encoded = serde_json::to_string(session).map_err(StoreError::SerializeLifecycleRow)?;
        let connection = self.open()?;
        let updated = connection
            .execute(
                "INSERT INTO import_generation_sessions(run_id, session_json)
                 SELECT ?1, ?2 WHERE EXISTS(
                    SELECT 1 FROM import_generations
                    WHERE run_id = ?1 AND status = 'staging' AND car_id = ?3
                 )
                 ON CONFLICT(run_id) DO UPDATE SET session_json = excluded.session_json",
                params![run_id.to_string(), encoded, session.car_id],
            )
            .map_err(StoreError::ImportGeneration)?;
        if updated == 0 {
            return Err(StoreError::ImportGenerationNotFound);
        }
        Ok(())
    }

    /// Atomically promote the already validated inactive session into the
    /// existing lifecycle tables and consume its staging generation. The
    /// caller invokes this after either pack publication or an unchanged
    /// completed-history fingerprint match.
    pub fn promote_import_generation(
        &self,
        run_id: Uuid,
        source_id: Uuid,
        vehicle_id: Uuid,
        car_id: i64,
        updated_at_ms: i64,
    ) -> Result<OpenSessionSeedReport, StoreError> {
        self.promote_import_generation_inner(
            run_id,
            source_id,
            vehicle_id,
            car_id,
            updated_at_ms,
            None,
            None,
        )
    }

    #[cfg(test)]
    pub(crate) fn promote_import_generation_with_materialisation(
        &self,
        run_id: Uuid,
        source_id: Uuid,
        vehicle_id: Uuid,
        car_id: i64,
        updated_at_ms: i64,
        materialised_car: &ProjectionCar,
        materialised_drives: &[ProjectionDrive],
        history: Option<&PreparedHistorySuccessor<'_>>,
    ) -> Result<OpenSessionSeedReport, StoreError> {
        self.promote_import_generation_inner(
            run_id,
            source_id,
            vehicle_id,
            car_id,
            updated_at_ms,
            Some(DirectImportMaterialisation::car_and_drives(
                materialised_car,
                materialised_drives,
            )),
            history,
        )
    }

    pub(crate) fn promote_import_generation_with_charge_history(
        &self,
        _publication_gate: &PublicationGate,
        run_id: Uuid,
        source_id: Uuid,
        vehicle_id: Uuid,
        car_id: i64,
        updated_at_ms: i64,
        materialisation: DirectImportMaterialisation<'_>,
        history: Option<&PreparedHistorySuccessor<'_>>,
    ) -> Result<OpenSessionSeedReport, StoreError> {
        self.promote_import_generation_inner(
            run_id,
            source_id,
            vehicle_id,
            car_id,
            updated_at_ms,
            Some(materialisation),
            history,
        )
    }

    fn promote_import_generation_inner(
        &self,
        run_id: Uuid,
        source_id: Uuid,
        vehicle_id: Uuid,
        car_id: i64,
        updated_at_ms: i64,
        materialisation: Option<DirectImportMaterialisation<'_>>,
        history: Option<&PreparedHistorySuccessor<'_>>,
    ) -> Result<OpenSessionSeedReport, StoreError> {
        let mut connection = self.open()?;
        let matching_sample_revision = if let Some(materialisation) = materialisation
            && materialisation.charges.is_some()
            && let Some(stage) = materialisation.charge_sample_stage
        {
            match_imported_charge_samples(
                &connection,
                vehicle_id,
                stage,
                materialisation.sample_pack_plan,
                materialisation.sample_stage_planned,
            )?
        } else {
            None
        };
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(StoreError::Begin)?;
        if let Some(history) = history {
            let binding = Self::v2_projection_binding_in(&transaction, vehicle_id)?;
            history.check_predecessor(&transaction, run_id, &binding)?;
        }
        let (encoded, base_last_observation_id, base_updated_at_ms): (String, i64, i64) =
            transaction
                .query_row(
                    "SELECT sessions.session_json, generations.base_last_observation_id,
                        generations.base_updated_at_ms
                 FROM import_generation_sessions AS sessions
                 JOIN import_generations AS generations USING(run_id)
                 WHERE run_id = ?1 AND source_id = ?2 AND vehicle_id = ?3
                   AND car_id = ?4 AND status = 'staging'",
                    params![
                        run_id.to_string(),
                        source_id.to_string(),
                        vehicle_id.to_string(),
                        car_id
                    ],
                    |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
                )
                .optional()
                .map_err(StoreError::ImportGeneration)?
                .ok_or(StoreError::ImportGenerationNotFound)?;
        let session: SourceDbOpenSession =
            serde_json::from_str(&encoded).map_err(|_| StoreError::InvalidLifecycleSession)?;
        if let Some(materialisation) = materialisation {
            // The source can return to the published snapshot after an
            // incremental edit. Reusing the physical head then skips the
            // usual publication check. Retire the edited routes before
            // superseding that view, in the same read-model transaction.
            if history.is_none()
                && current_history_refresh_view_in(&transaction, &vehicle_id.to_string())?
                    .is_some_and(|view| !view.superseded)
                && let Some((_, checkpoint)) =
                    history_refresh_checkpoint_in(&transaction, vehicle_id)?
            {
                invalidate_retained_drive_routes_in(
                    &transaction,
                    vehicle_id,
                    Some(&checkpoint),
                    None,
                )?;
            }
            reconcile_imported_materialisation_in_transaction(
                &transaction,
                vehicle_id,
                car_id,
                materialisation,
                ImportedProjectionRows::Durable,
                PriorImportedDriveRows::Durable,
            )?;
            if let Some(charges) = materialisation.charges {
                // The publication gate serialises imports and handbacks.
                // A collector can still close an inherited charge and
                // journal source-range samples while the comparison runs.
                let charge_samples = if let Some(revision) = matching_sample_revision
                    && !source_charge_samples_changed_since(&transaction, vehicle_id, revision)?
                {
                    ImportedChargeSamples::Unchanged
                } else {
                    ImportedChargeSamples::Reconcile(materialisation.charge_sample_stage)
                };
                reconcile_imported_charge_history_in_transaction(
                    &transaction,
                    vehicle_id,
                    car_id,
                    charges,
                    charge_samples,
                    None,
                    materialisation.sample_pack_plan,
                    materialisation.sample_stage_planned,
                    ImportedProjectionRows::Durable,
                )?;
            }
        }
        let report = promote_imported_open_session_in_transaction(
            &transaction,
            source_id,
            vehicle_id,
            car_id,
            &session,
            updated_at_ms,
            Some((base_last_observation_id, base_updated_at_ms)),
        )?;
        consume_unchanged_import_generation_in_transaction(&transaction, run_id)?;
        if let Some(history) = history {
            history.write(self, &transaction)?;
            self.commit_catalogue_receipted_transaction(
                transaction,
                "import_generation_history_tail",
                vehicle_id,
                history.physical.publication().admission.snapshot_id,
                StoreError::ImportGeneration,
            )?;
        } else {
            transaction.commit().map_err(StoreError::ImportGeneration)?;
        }
        Ok(report)
    }

    pub fn abort_import_generation(&self, run_id: Uuid) -> Result<(), StoreError> {
        if run_id.is_nil() {
            return Ok(());
        }
        let mut connection = self.open()?;
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(StoreError::Begin)?;
        drop_uncommitted_import_publication_intent_in(&transaction, run_id)?;
        transaction
            .execute(
                "DELETE FROM import_generations WHERE run_id = ?1",
                params![run_id.to_string()],
            )
            .map_err(StoreError::ImportGeneration)?;
        transaction.commit().map_err(StoreError::ImportGeneration)
    }
}

// A delta successor batch's publication in a catalogue transaction (M03-T24).
include!("import_finalization/delta_successors.rs");

// An import base's publication in a catalogue transaction (M03-T24).
include!("import_finalization/base_publication.rs");

// The imported lifecycle materialisation (M03-T24 split).
include!("import_finalization/materialisation.rs");

// Lineage retirement and the window rebind (DEC-150, DEC-151).
include!("import_finalization/lineage_retirement.rs");
include!("import_finalization/window_rebind.rs");

// The import seam ahead of the packs (M03-T16).
include!("import_seam_ahead.rs");
