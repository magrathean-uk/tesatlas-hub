// SPDX-License-Identifier: AGPL-3.0-only

// hub-sync-v1@1.8.0 stable chunks. A physical head is published head-bound
// (its packs name the head) as before; beside it the Hub keeps a second,
// stable representation of the same rows whose packs name no head, so an
// unchanged month is the same object in the next head. The stable manifest
// is served only to a compatible selector (1.8 or 1.9). These rows are
// part of the pack reference set, so reclaim, repair and backup keep the
// objects they name.

/// The stable chunk catalogue, added at the end of the migration chain like
/// the offer leases. Rows of a head that left the catalogue are pruned when
/// the vehicle's next stable set is recorded.
const PHYSICAL_V3_STABLE_CHUNKS_SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS physical_v3_stable_chunks (
    vehicle_id TEXT NOT NULL CHECK(length(vehicle_id) = 36),
    snapshot_id TEXT NOT NULL CHECK(length(snapshot_id) = 36),
    ordinal INTEGER NOT NULL CHECK(ordinal BETWEEN 0 AND 1770),
    sha256 TEXT NOT NULL CHECK(length(sha256) = 64),
    compressed_bytes INTEGER NOT NULL CHECK(compressed_bytes BETWEEN 1 AND 16777216),
    PRIMARY KEY(vehicle_id, snapshot_id, ordinal)
) STRICT, WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS physical_v3_stable_chunks_digest ON physical_v3_stable_chunks(sha256);
CREATE TABLE IF NOT EXISTS device_bundle_selections (
    device_id TEXT NOT NULL,
    vehicle_id TEXT NOT NULL,
    snapshot_id TEXT NOT NULL CHECK(length(snapshot_id) = 36),
    stable INTEGER NOT NULL CHECK(stable IN (0, 1)),
    PRIMARY KEY(device_id, vehicle_id),
    FOREIGN KEY (device_id, vehicle_id) REFERENCES device_vehicle_grants(device_id, vehicle_id) ON DELETE CASCADE
) STRICT, WITHOUT ROWID;
-- A pre-selection binary can serve a different layout during rollback.
-- Its physical offer upsert must invalidate the previous decision, even if
-- the clock went back and the lease timestamps did not change. A current
-- writer records or preserves the choice in the same transaction.
CREATE TRIGGER IF NOT EXISTS invalidate_bundle_on_physical_offer
BEFORE INSERT ON device_pack_offers WHEN NEW.kind = 'physical'
BEGIN
    DELETE FROM device_bundle_selections
    WHERE device_id = NEW.device_id AND vehicle_id = NEW.vehicle_id;
END;";

/// The 1.3.0 bound on the chunks of one manifest.
const MAX_STABLE_CHUNKS: usize = 1771;

/// One chunk of a head's stable manifest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct StableChunk {
    pub(crate) ordinal: u32,
    pub(crate) sha256: Sha256Digest,
    pub(crate) compressed_bytes: u64,
}

/// One month chunk of the vehicle's last stable build: a digest of all that
/// decided its bytes, and the pack that came of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct StableChunkInput {
    pub(crate) input: Sha256Digest,
    pub(crate) sha256: Sha256Digest,
    pub(crate) compressed_bytes: u64,
    pub(crate) uncompressed_bytes: u64,
}

/// The `hub_metadata` key of a vehicle's last [`StableChunkInput`] list. Each
/// entry stands on its own, so a list an older program left behind, or one
/// whose packs are gone, costs a rebuild and nothing else.
fn stable_inputs_key(vehicle_id: Uuid) -> String {
    format!("physical_v3_stable_inputs:{vehicle_id}")
}

// Binds both representations. Old writers do not write this witness; changing
// either set on rollback invalidates it. Unwitnessed legacy sets are declined.
fn stable_witness_key(vehicle_id: Uuid, snapshot_id: Uuid) -> String {
    format!("physical_v3_stable_witness:{vehicle_id}:{snapshot_id}")
}

fn stable_witness(bound: &[TransportPack], stable: &[StableChunk]) -> String {
    let mut digest = Sha256::new();
    digest.update(b"physical-v3-stable-witness-v1\0");
    digest.update((bound.len() as u64).to_be_bytes());
    for pack in bound {
        digest.update(pack.sha256.as_bytes());
        digest.update(pack.compressed_bytes.to_be_bytes());
    }
    digest.update((stable.len() as u64).to_be_bytes());
    for chunk in stable {
        digest.update(chunk.sha256.as_bytes());
        digest.update(chunk.compressed_bytes.to_be_bytes());
    }
    hex::encode(digest.finalize())
}

/// Whether the stable chunk table exists. A store that has not had its first
/// upgraded writable start lacks it; read-only paths treat that as empty.
fn physical_v3_stable_chunks_present(connection: &Connection) -> Result<bool, StoreError> {
    connection
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_schema
             WHERE type = 'table' AND name = 'physical_v3_stable_chunks')",
            [],
            |row| row.get(0),
        )
        .map_err(StoreError::Query)
}

fn physical_v3_stable_chunks_table(connection: &Connection) -> Result<(), StoreError> {
    let present = |connection: &Connection| -> Result<bool, StoreError> {
        connection.query_row(
            "SELECT COUNT(*) = 3 FROM sqlite_schema
              WHERE (type = 'table' AND name IN ('physical_v3_stable_chunks', 'device_bundle_selections'))
                 OR (type = 'trigger' AND name = 'invalidate_bundle_on_physical_offer')",
            [], |row| row.get(0),
        ).map_err(StoreError::Migrate)
    };
    if present(connection)? {
        return Ok(());
    }
    let transaction = Transaction::new_unchecked(connection, TransactionBehavior::Immediate)
        .map_err(StoreError::Migrate)?;
    admit_writable_catalogue(&transaction)?;
    if schema_version(&transaction)? == SCHEMA_VERSION && !present(&transaction)? {
        transaction
            .execute_batch(PHYSICAL_V3_STABLE_CHUNKS_SCHEMA)
            .map_err(StoreError::Migrate)?;
    }
    transaction.commit().map_err(StoreError::Migrate)
}

/// The objects the stable catalogue keeps, for the shared reference set.
/// Every row counts, including the rows of a head that is still being
/// admitted, so an object is never reclaimed between its write and its head.
fn stable_chunk_pack_rows(connection: &Connection) -> Result<Vec<(String, String, i64)>, StoreError> {
    if !physical_v3_stable_chunks_present(connection)? {
        return Ok(Vec::new());
    }
    let mut statement = connection
        .prepare("SELECT DISTINCT sha256, compressed_bytes FROM physical_v3_stable_chunks")
        .map_err(StoreError::Query)?;
    statement
        .query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)))
        .map_err(StoreError::Query)?
        .map(|row| {
            let (digest, bytes) = row.map_err(StoreError::Query)?;
            let parsed = digest
                .parse::<Sha256Digest>()
                .map_err(|_| StoreError::LineageCatalogConflict)?;
            if !(1..=16 * 1024 * 1024).contains(&bytes) {
                return Err(StoreError::LineageCatalogConflict);
            }
            Ok((digest, format!("/v1/packs/sha256/{parsed}.sqlite.zst"), bytes))
        })
        .collect()
}

fn stable_chunks_in(
    connection: &Connection,
    vehicle_id: Uuid,
    snapshot_id: Uuid,
) -> Result<Option<Vec<StableChunk>>, StoreError> {
    if !physical_v3_stable_chunks_present(connection)? {
        return Ok(None);
    }
    let mut statement = connection
        .prepare(
            "SELECT ordinal, sha256, compressed_bytes FROM physical_v3_stable_chunks
              WHERE vehicle_id = ?1 AND snapshot_id = ?2 ORDER BY ordinal",
        )
        .map_err(StoreError::Query)?;
    let chunks = statement
        .query_map(params![vehicle_id.to_string(), snapshot_id.to_string()], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?, row.get::<_, i64>(2)?))
        })
        .map_err(StoreError::Query)?
        .enumerate()
        .map(|(index, row)| {
            let (ordinal, digest, bytes) = row.map_err(StoreError::Query)?;
            if usize::try_from(ordinal).ok() != Some(index) || !(1..=16 * 1024 * 1024).contains(&bytes) {
                return Err(StoreError::LineageCatalogConflict);
            }
            Ok(StableChunk {
                ordinal: index as u32,
                sha256: digest
                    .parse::<Sha256Digest>()
                    .map_err(|_| StoreError::LineageCatalogConflict)?,
                compressed_bytes: bytes as u64,
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok((!chunks.is_empty()).then_some(chunks))
}

const DELIVERY_CLEANUP_BATCH: usize = 32;
const DELIVERY_CLEANUP_BYTES: i64 = 16 * 1024 * 1024;

/// A publishing writer only considers objects whose catalogue rows it
/// replaces. Keep inline work to one cleanup batch and one pack's byte
/// budget. The ordinary gated sweep can handle anything larger or pinned.
fn displaced_delivery_packs(
    mut rows: rusqlite::Rows<'_>,
    installing: &HashSet<Sha256Digest>,
) -> Result<Vec<Sha256Digest>, StoreError> {
    let mut remaining = DELIVERY_CLEANUP_BYTES;
    let mut displaced = Vec::new();
    while let Some(row) = rows.next().map_err(StoreError::Query)? {
        // Drain DELETE RETURNING even when the budget is exhausted.
        if displaced.len() == DELIVERY_CLEANUP_BATCH || remaining == 0 {
            continue;
        }
        let raw: String = row.get(0).map_err(StoreError::Query)?;
        let bytes: i64 = row.get(1).map_err(StoreError::Query)?;
        if let Ok(digest) = raw.parse::<Sha256Digest>()
            && (1..=remaining).contains(&bytes)
            && !installing.contains(&digest)
            && !displaced.contains(&digest)
        {
            remaining -= bytes;
            displaced.push(digest);
        }
    }
    Ok(displaced)
}

impl HubStore {
    /// The naming transaction has already committed. Recheck every owner,
    /// offer, backup pin and pending handback before unlinking. Neither a
    /// cleanup refusal nor a crash here can undo the publication.
    fn reclaim_displaced_delivery_packs(
        &self,
        gate: &PublicationGate,
        displaced: Vec<Sha256Digest>,
    ) {
        if displaced.is_empty() {
            return;
        }
        let content = self.packs_dir.join("sha256");
        let paths = displaced
            .iter()
            .map(|digest| content.join(format!("{digest}.sqlite.zst")))
            .collect::<Vec<_>>();
        if let Err(error) = self.remove_unretained_packs(
            gate,
            displaced.into_iter().zip(paths.iter().map(PathBuf::as_path)),
        ) {
            tracing::warn!(%error, "displaced delivery pack cleanup deferred to gated reclaim");
        }
    }

    /// Record the stable chunks of head `snapshot_id`, whose objects are in
    /// the shared pack tree, replacing any earlier set of that head. The
    /// vehicle's rows of heads that are no longer in the catalogue go in the
    /// same write. The caller holds the publication gate.
    pub(crate) fn record_physical_v3_stable_chunks(
        &self,
        publication_gate: &PublicationGate,
        vehicle_id: Uuid,
        snapshot_id: Uuid,
        chunks: &[StableChunk],
        bound: &[TransportPack],
    ) -> Result<(), StoreError> {
        if chunks.is_empty()
            || chunks.len() > MAX_STABLE_CHUNKS
            || chunks
                .iter()
                .enumerate()
                .any(|(index, chunk)| chunk.ordinal as usize != index || !(1..=16 * 1024 * 1024).contains(&chunk.compressed_bytes))
        {
            return Err(StoreError::LineageCatalogConflict);
        }
        let content = self.packs_dir.join("sha256");
        for chunk in chunks {
            let path = content.join(format!("{}.sqlite.zst", chunk.sha256));
            let metadata = std::fs::symlink_metadata(&path)
                .map_err(|_| StoreError::LineageCatalogConflict)?;
            if !metadata.is_file() || metadata.len() != chunk.compressed_bytes {
                return Err(StoreError::LineageCatalogConflict);
            }
        }
        let vehicle = vehicle_id.to_string();
        let snapshot = snapshot_id.to_string();
        let mut connection = self.open()?;
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(StoreError::Begin)?;
        if !physical_v3_stable_chunks_present(&transaction)? {
            return Err(StoreError::LineageCatalogConflict);
        }
        let installing = chunks
            .iter()
            .map(|chunk| chunk.sha256)
            .chain(bound.iter().map(|pack| pack.sha256))
            .collect();
        let displaced = displaced_delivery_packs(
            transaction
                .prepare(
                    "DELETE FROM physical_v3_stable_chunks
                      WHERE vehicle_id = ?1
                        AND (snapshot_id = ?2
                             OR snapshot_id NOT IN (SELECT snapshot_id FROM pending_physical_v3_admissions
                                                     WHERE vehicle_id = ?1))
                      RETURNING sha256, compressed_bytes",
                )
                .map_err(StoreError::Query)?
                .query(params![vehicle, snapshot])
                .map_err(StoreError::Query)?,
            &installing,
        )?;
        let witness_prefix = format!("physical_v3_stable_witness:{vehicle_id}:");
        transaction.execute(
            "DELETE FROM hub_metadata WHERE substr(key, 1, ?1) = ?2 AND substr(key, ?3) != ?4
               AND substr(key, ?3) NOT IN (SELECT snapshot_id FROM pending_physical_v3_admissions WHERE vehicle_id = ?5)",
            params![witness_prefix.len() as i64, witness_prefix, (witness_prefix.len() + 1) as i64, snapshot, vehicle],
        ).map_err(StoreError::Query)?;
        for chunk in chunks {
            transaction
                .execute(
                    "INSERT INTO physical_v3_stable_chunks(vehicle_id, snapshot_id, ordinal, sha256, compressed_bytes)
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![
                        vehicle,
                        snapshot,
                        i64::from(chunk.ordinal),
                        chunk.sha256.to_string(),
                        chunk.compressed_bytes as i64
                    ],
                )
                .map_err(StoreError::Query)?;
        }
        transaction.execute(
            "INSERT INTO hub_metadata(key, value) VALUES(?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![stable_witness_key(vehicle_id, snapshot_id), stable_witness(bound, chunks)],
        ).map_err(StoreError::Query)?;
        transaction.commit().map_err(StoreError::Query)?;
        self.reclaim_displaced_delivery_packs(publication_gate, displaced);
        Ok(())
    }

    /// Replace the vehicle's list of what its stable chunks were built from.
    pub(crate) fn record_physical_v3_stable_inputs(
        &self,
        _publication_gate: &PublicationGate,
        vehicle_id: Uuid,
        inputs: &[StableChunkInput],
    ) -> Result<(), StoreError> {
        let value = serde_json::to_string(inputs).map_err(StoreError::SerializeLifecycleRow)?;
        self.open()?
            .execute(
                "INSERT INTO hub_metadata(key, value) VALUES(?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![stable_inputs_key(vehicle_id), value],
            )
            .map_err(StoreError::Query)?;
        Ok(())
    }

    /// What the vehicle's last stable chunks were built from. None recorded,
    /// or a list this program cannot read, is an empty one.
    pub(crate) fn physical_v3_stable_inputs(
        &self,
        vehicle_id: Uuid,
    ) -> Result<Vec<StableChunkInput>, StoreError> {
        let value: Option<String> = self
            .open_read_only_connection()?
            .query_row(
                "SELECT value FROM hub_metadata WHERE key = ?1",
                [stable_inputs_key(vehicle_id)],
                |row| row.get(0),
            )
            .optional()
            .map_err(StoreError::Query)?;
        Ok(value
            .and_then(|value| serde_json::from_str(&value).ok())
            .unwrap_or_default())
    }

    pub(crate) fn stable_chunks_match_head(
        &self,
        vehicle_id: Uuid,
        snapshot_id: Uuid,
        bound: &[TransportPack],
        chunks: &[StableChunk],
    ) -> Result<bool, StoreError> {
        let connection = self.open_read_only_connection()?;
        let witness: Option<String> = connection
            .query_row(
                "SELECT value FROM hub_metadata WHERE key = ?1",
                [stable_witness_key(vehicle_id, snapshot_id)],
                |row| row.get(0),
            )
            .optional()
            .map_err(StoreError::Query)?;
        Ok(witness.as_deref() == Some(stable_witness(bound, chunks).as_str()))
    }

    /// How many stable chunks head `snapshot_id` has, or `None` when it has
    /// none. Reads the catalogue only, so a caller can refuse a head by chunk
    /// count before [`Self::physical_v3_stable_chunks`] hashes every file.
    pub(crate) fn physical_v3_stable_chunk_count(
        &self,
        vehicle_id: Uuid,
        snapshot_id: Uuid,
    ) -> Result<Option<usize>, StoreError> {
        Ok(
            stable_chunks_in(&self.open_read_only_connection()?, vehicle_id, snapshot_id)?
                .map(|chunks| chunks.len()),
        )
    }

    /// The stable chunks of head `snapshot_id` in manifest order, or `None`
    /// when the head has none (published before stable chunks, or its stable
    /// build failed).
    pub(crate) fn physical_v3_stable_chunks(
        &self,
        vehicle_id: Uuid,
        snapshot_id: Uuid,
    ) -> Result<Option<Vec<StableChunk>>, StoreError> {
        let Some(chunks) =
            stable_chunks_in(&self.open_read_only_connection()?, vehicle_id, snapshot_id)?
        else {
            return Ok(None);
        };
        for chunk in &chunks {
            let path = self
                .packs_dir
                .join("sha256")
                .join(format!("{}.sqlite.zst", chunk.sha256));
            let Ok(descriptor) = open(
                &path,
                OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK,
                Mode::empty(),
            ) else {
                return Ok(None);
            };
            let mut file = File::from(descriptor);
            let Ok(before) = file.metadata() else {
                return Ok(None);
            };
            if !before.is_file() || before.len() != chunk.compressed_bytes {
                return Ok(None);
            }
            let key = LineageDigestKey::new(&before, chunk.sha256);
            if !lineage_digest_verified(&key) {
                #[cfg(test)]
                self.record_lineage_pack_hash(chunk.sha256);
                let Ok(digest) = sha256_open_file_hex(&mut file) else {
                    return Ok(None);
                };
                let Ok(after) = file.metadata() else {
                    return Ok(None);
                };
                if LineageDigestKey::new(&after, chunk.sha256) != key
                    || digest != chunk.sha256.to_string()
                {
                    return Ok(None);
                }
                remember_verified_lineage_digest(key);
            }
        }
        Ok(Some(chunks))
    }

    /// A stable chunk of a vehicle's served public head, for the pack route.
    /// The owning vehicle is resolved inside the query, so in a device scope a
    /// chunk of an ungranted vehicle is `Ok(None)`, as for an unknown pack.
    pub(crate) fn stable_physical_v3_pack_for_digest(
        &self,
        digest: Sha256Digest,
        scope: VehicleScope,
        heads: Option<&ServedHeadCache>,
    ) -> Result<Option<StoredPack>, StoreError> {
        let connection = self.open_read_only_connection()?;
        if !physical_v3_stable_chunks_present(&connection)? {
            return Ok(None);
        }
        let rows = {
            let mut statement = connection
                .prepare(
                    "SELECT stable.vehicle_id, stable.snapshot_id, stable.compressed_bytes
                       FROM physical_v3_stable_chunks AS stable
                       JOIN pending_physical_v3_admissions AS head
                         ON head.snapshot_id = stable.snapshot_id
                        AND head.vehicle_id = stable.vehicle_id
                      WHERE stable.sha256 = ?1
                        AND head.serve_state = 'public_first'
                        AND (?2 IS NULL OR EXISTS (SELECT 1 FROM device_vehicle_grants AS grants
                                                    WHERE grants.device_id = ?2
                                                      AND grants.vehicle_id = stable.vehicle_id))",
                )
                .map_err(StoreError::Query)?;
            statement
                .query_map(params![digest.to_string(), scope.grant_device_param()], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?, row.get::<_, i64>(2)?))
                })
                .map_err(StoreError::Query)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(StoreError::Query)?
        };
        drop(connection);
        for (vehicle, snapshot, bytes) in rows {
            let (Ok(vehicle_id), Ok(snapshot_id)) = (vehicle.parse::<Uuid>(), snapshot.parse::<Uuid>()) else {
                return Err(StoreError::LineageCatalogConflict);
            };
            let state = match heads {
                Some(heads) => heads.served_head(self, vehicle_id)?,
                None => self.load_served_physical_v3_head(vehicle_id)?,
            };
            if matches!(state, ServedHeadState::Served(head) if head.snapshot_id == snapshot_id) {
                return Ok(Some(StoredPack {
                    digest,
                    compressed_bytes: u64::try_from(bytes).map_err(|_| StoreError::LineageCatalogConflict)?,
                    path: self.packs_dir.join("sha256").join(format!("{digest}.sqlite.zst")),
                }));
            }
        }
        Ok(None)
    }

    /// Before selections were durable both manifests shared one ID and
    /// only the running process knew which was last. Leases cannot prove
    /// it: they can overlap, expire or be skipped at the byte budget. An
    /// unknown representation requires a new manifest or per-digest GETs.
    pub(crate) fn device_bundle_shape(
        &self,
        device_id: Uuid,
        vehicle_id: Uuid,
        snapshot_id: Uuid,
    ) -> Result<Option<BundleShape>, StoreError> {
        let mut connection = self.open_read_only_connection()?;
        let tx = connection.transaction().map_err(StoreError::Begin)?;
        if !physical_v3_stable_chunks_present(&tx)? {
            return Ok(Some(BundleShape::HeadBound));
        }
        let present: bool = tx
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM sqlite_schema
              WHERE type='table' AND name='device_bundle_selections')",
                [],
                |row| row.get(0),
            )
            .map_err(StoreError::Query)?;
        if present
            && let Some(shape) = recorded_bundle_shape(&tx, device_id, vehicle_id, snapshot_id)?
        {
            return Ok(Some(shape));
        }
        let ambiguous: bool = tx
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM physical_v3_stable_chunks
              WHERE vehicle_id = ?1 AND snapshot_id = ?2)",
                params![vehicle_id.to_string(), snapshot_id.to_string()],
                |row| row.get(0),
            )
            .map_err(StoreError::Query)?;
        Ok((!ambiguous).then_some(BundleShape::HeadBound))
    }
}

fn recorded_bundle_shape(
    connection: &Connection,
    device_id: Uuid,
    vehicle_id: Uuid,
    snapshot_id: Uuid,
) -> Result<Option<BundleShape>, StoreError> {
    connection
        .query_row(
            "SELECT stable FROM device_bundle_selections
          WHERE device_id=?1 AND vehicle_id=?2 AND snapshot_id=?3",
            params![
                device_id.to_string(),
                vehicle_id.to_string(),
                snapshot_id.to_string()
            ],
            |row| {
                Ok(if row.get(0)? {
                    BundleShape::Stable
                } else {
                    BundleShape::HeadBound
                })
            },
        )
        .optional()
        .map_err(StoreError::Query)
}
