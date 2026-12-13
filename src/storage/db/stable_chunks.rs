// SPDX-License-Identifier: AGPL-3.0-only

// hub-sync-v1@1.8.0 stable chunks. A physical head is published head-bound
// (its packs name the head) as before; beside it the Hub keeps a second,
// stable representation of the same rows whose packs name no head, so an
// unchanged month is the same object in the next head. The stable manifest
// is served only to a manifest request that selects 1.8.0. These rows are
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
CREATE INDEX IF NOT EXISTS physical_v3_stable_chunks_digest ON physical_v3_stable_chunks(sha256);";

/// The 1.3.0 bound on the chunks of one manifest.
const MAX_STABLE_CHUNKS: usize = 1771;

/// One chunk of a head's stable manifest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct StableChunk {
    pub(crate) ordinal: u32,
    pub(crate) sha256: Sha256Digest,
    pub(crate) compressed_bytes: u64,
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
        physical_v3_stable_chunks_present(connection).map_err(|error| match error {
            StoreError::Query(error) => StoreError::Migrate(error),
            other => other,
        })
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

impl HubStore {
    /// Record the stable chunks of head `snapshot_id`, whose objects are in
    /// the shared pack tree, replacing any earlier set of that head. The
    /// vehicle's rows of heads that are no longer in the catalogue go in the
    /// same write. The caller holds the publication gate.
    pub(crate) fn record_physical_v3_stable_chunks(
        &self,
        _publication_gate: &PublicationGate,
        vehicle_id: Uuid,
        snapshot_id: Uuid,
        chunks: &[StableChunk],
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
        transaction
            .execute(
                "DELETE FROM physical_v3_stable_chunks
                  WHERE vehicle_id = ?1
                    AND (snapshot_id = ?2
                         OR snapshot_id NOT IN (SELECT snapshot_id FROM pending_physical_v3_admissions
                                                 WHERE vehicle_id = ?1))",
                params![vehicle, snapshot],
            )
            .map_err(StoreError::Query)?;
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
        transaction.commit().map_err(StoreError::Query)
    }

    /// The stable chunks of head `snapshot_id` in manifest order, or `None`
    /// when the head has none (published before stable chunks, or its stable
    /// build failed).
    pub(crate) fn physical_v3_stable_chunks(
        &self,
        vehicle_id: Uuid,
        snapshot_id: Uuid,
    ) -> Result<Option<Vec<StableChunk>>, StoreError> {
        stable_chunks_in(&self.open_read_only_connection()?, vehicle_id, snapshot_id)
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

    /// After a restart, whether a bundle of head `snapshot_id` for this
    /// device follows the head's stable manifest: the device holds a live
    /// offer lease for every stable chunk of the head and not for every
    /// head-bound one. Stable and head-bound digests never coincide, as their
    /// metadata differs.
    pub(crate) fn device_leases_only_stable_chunks_at(
        &self,
        device_id: Uuid,
        vehicle_id: Uuid,
        snapshot_id: Uuid,
        now_ms: i64,
    ) -> Result<bool, StoreError> {
        let connection = self.open_read_only_connection()?;
        if !physical_v3_stable_chunks_present(&connection)? || !device_pack_offers_present(&connection)? {
            return Ok(false);
        }
        let leased = |sql: &str| -> Result<(i64, i64), StoreError> {
            connection
                .query_row(
                    sql,
                    params![device_id.to_string(), vehicle_id.to_string(), snapshot_id.to_string(), now_ms],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .map_err(StoreError::Query)
        };
        let (stable_total, stable_leased) = leased(
            "SELECT count(*), count(offer.sha256) FROM physical_v3_stable_chunks AS chunk
               LEFT JOIN device_pack_offers AS offer
                 ON offer.sha256 = chunk.sha256 AND offer.device_id = ?1
                AND offer.vehicle_id = ?2 AND offer.expired = 0 AND offer.expires_at_ms > ?4
              WHERE chunk.vehicle_id = ?2 AND chunk.snapshot_id = ?3",
        )?;
        let (bound_total, bound_leased) = leased(
            "SELECT count(*), count(offer.sha256) FROM pending_physical_v3_packs AS pack
               LEFT JOIN device_pack_offers AS offer
                 ON offer.sha256 = pack.sha256 AND offer.device_id = ?1
                AND offer.vehicle_id = ?2 AND offer.expired = 0 AND offer.expires_at_ms > ?4
              WHERE pack.snapshot_id = ?3",
        )?;
        Ok(stable_total > 0 && stable_leased == stable_total && bound_leased < bound_total)
    }
}
