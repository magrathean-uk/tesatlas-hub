// SPDX-License-Identifier: AGPL-3.0-only

fn schema_version(connection: &Connection) -> Result<i32, StoreError> {
    connection
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(StoreError::Query)
}

fn read_only_count(connection: &Connection, sql: &'static str) -> Result<u64, StoreError> {
    let count: i64 = connection
        .query_row(sql, [], |row| row.get(0))
        .map_err(StoreError::Query)?;
    u64::try_from(count).map_err(|_| StoreError::InvalidStoredCount)
}

fn referenced_pack_rows_at(
    connection: &Connection,
    retired_expiry_cutoff_ms: i64,
) -> Result<Vec<(String, String, i64)>, StoreError> {
    referenced_pack_rows_with(connection, retired_expiry_cutoff_ms, true)
}

/// [`referenced_pack_rows_at`], optionally without the frozen bases. Only
/// `doctor`'s read-only inventory leaves them out, and only to describe a
/// store whose frozen record is damaged; no sweep or backup does.
fn referenced_pack_rows_with(
    connection: &Connection,
    retired_expiry_cutoff_ms: i64,
    with_frozen_bases: bool,
) -> Result<Vec<(String, String, i64)>, StoreError> {
    let mut rows = {
        let mut statement = connection
            .prepare("SELECT sha256, relative_path, compressed_bytes FROM sync_packs")
            .map_err(StoreError::Query)?;
        statement
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
            .map_err(StoreError::Query)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(StoreError::Query)?
    };
    rows.extend(pending_physical_v3_pack_rows(connection)?);
    // DEC-250: every pack a frozen physical base names, current or not; a
    // record that does not read back refuses the whole set.
    if with_frozen_bases {
        rows.extend(frozen_physical_base_pack_rows(connection)?);
    }
    rows.extend(retained_physical_v3_pack_rows(
        connection,
        retired_expiry_cutoff_ms,
    )?);
    rows.extend(prepared_map_pack_rows(connection, retired_expiry_cutoff_ms)?);
    rows.extend(physical_delta_pack_rows(connection, retired_expiry_cutoff_ms)?);
    rows.extend(pack_offer_rows(connection, retired_expiry_cutoff_ms)?);
    // hub-sync-v1@1.8.0: the stable chunks of a vehicle's current and
    // publishing heads.
    rows.extend(stable_chunk_pack_rows(connection)?);
    // A compaction can retire only a suffix. Read each checkpoint once
    // while the outer statement holds the same snapshot for its bindings.
    let mut checkpoints = connection
        .prepare(
            "SELECT vehicle_id, head_digest, manifest_json
               FROM sync_retired_lineages AS lineage
              WHERE expires_at_ms > ?1
                AND EXISTS (SELECT 1 FROM sync_retired_lineage_packs AS packs
                             WHERE packs.vehicle_id = lineage.vehicle_id
                               AND packs.head_digest = lineage.head_digest)",
        )
        .map_err(StoreError::Query)?;
    let mut bindings = connection
        .prepare(
            "SELECT pack_digest, relative_path, compressed_bytes
               FROM sync_retired_lineage_packs WHERE vehicle_id = ?1 AND head_digest = ?2",
        )
        .map_err(StoreError::Query)?;
    let mut retired = checkpoints
        .query([retired_expiry_cutoff_ms])
        .map_err(StoreError::Query)?;
    while let Some(row) = retired.next().map_err(StoreError::Query)? {
        let vehicle: String = row.get(0).map_err(StoreError::Query)?;
        let head: String = row.get(1).map_err(StoreError::Query)?;
        let json: Vec<u8> = row.get(2).map_err(StoreError::Query)?;
        let manifest = decode_retired_manifest(&vehicle, &head, &json)?;
        let mut descriptors = HashMap::new();
        for pack in manifest
            .base
            .packs
            .iter()
            .chain(manifest.deltas.iter().map(|d| &d.pack))
        {
            descriptors.entry(pack.sha256).or_insert(pack);
        }
        let mut packs = bindings
            .query(params![vehicle, head])
            .map_err(StoreError::Query)?;
        while let Some(pack) = packs.next().map_err(StoreError::Query)? {
            let digest: String = pack.get(0).map_err(StoreError::Query)?;
            let path: String = pack.get(1).map_err(StoreError::Query)?;
            let bytes: i64 = pack.get(2).map_err(StoreError::Query)?;
            let parsed = digest
                .parse::<Sha256Digest>()
                .map_err(|_| StoreError::LineageCatalogConflict)?;
            let descriptor = descriptors
                .get(&parsed)
                .ok_or(StoreError::LineageCatalogConflict)?;
            validate_retired_pack_descriptor(descriptor, &path, bytes)?;
            rows.push((digest, path, bytes));
        }
    }
    rows.sort_unstable();
    let mut deduplicated: Vec<(String, String, i64)> = Vec::with_capacity(rows.len());
    for row in rows {
        if let Some(existing) = deduplicated.last()
            && existing.0 == row.0
        {
            if existing != &row {
                return Err(StoreError::LineageCatalogConflict);
            }
            continue;
        }
        deduplicated.push(row);
    }
    Ok(deduplicated)
}

/// One rotation looks at this many of the oldest due receipts and retires at
/// most [`DELIVERY_CLEANUP_GROUPS`] of them. A receipt that is refused or is
/// still owned keeps its place without holding back the receipts behind it.
const DELIVERY_CLEANUP_CANDIDATES: usize = 4;
const DELIVERY_CLEANUP_GROUPS: usize = 2;

/// Limit automatic cleanup to whole, small receipts of this vehicle.
/// Large migrations and unrelated objects stay on the explicit reclaim path.
#[derive(PartialEq, Eq)]
struct ExpiredPhysicalDelivery {
    receipt: String,
    objects: Vec<ExpiredDeliveryObject>,
    bytes: i64,
}

#[derive(PartialEq, Eq)]
struct ExpiredDeliveryObject {
    digest: Sha256Digest,
    bytes: i64,
    prepared_map: bool,
}

impl ExpiredPhysicalDelivery {
    /// A single forward clock step must never trigger a removal by a rotation.
    /// The service's own storage reclaim goes by the wall clock alone.
    /// Require an earlier public rotation at or after expiry, followed by
    /// at least the full deletion grace. An idle vehicle can keep more.
    fn due(
        connection: &Connection,
        head: &PendingPhysicalV3Admission,
        now: i64,
    ) -> Result<Vec<Self>, StoreError> {
        let vehicle = head.vehicle_id.to_string();
        let cutoff = now.saturating_sub(RETIRED_LINEAGE_PACK_DELETE_GRACE_MS);
        let mut query = connection
            .prepare(
                // Skip pinned groups before the candidate limit. A long
                // backup or offer must not block the rest of the queue.
                // The full owner check still runs under the write lock.
                "WITH pinned AS (
                     SELECT sha256 FROM backup_pack_pins WHERE expires_at_ms > ?7
                     UNION SELECT sha256 FROM device_pack_offers WHERE expires_at_ms > ?3
                 )
                 SELECT receipt_id FROM retained_physical_v3_admissions AS old
                  WHERE vehicle_id = ?1 AND chunk_count <= ?5
                    AND expires_at_ms - retained_at_ms = ?2
                    AND expires_at_ms <= (
                        SELECT retained_at_ms FROM retained_physical_v3_admissions
                         WHERE vehicle_id = ?1 AND retained_at_ms <= ?3
                         ORDER BY head_sequence DESC LIMIT 1)
                    AND EXISTS (SELECT 1 FROM pending_physical_v3_admissions
                                 WHERE vehicle_id = ?1 AND receipt_id = ?4 AND serve_state = 'public_first')
                    AND NOT EXISTS (SELECT 1 FROM physical_v3_delta_transitions
                                     WHERE base_receipt_id = old.receipt_id)
                    AND (SELECT sum(compressed_bytes) FROM retained_physical_v3_packs
                          WHERE receipt_id = old.receipt_id)
                        + (SELECT coalesce(sum(compressed_bytes), 0) FROM prepared_map_months
                            WHERE vehicle_id = ?1 AND input_receipt_id = old.receipt_id) <= ?6
                    AND NOT EXISTS (SELECT 1 FROM retained_physical_v3_packs
                                     WHERE receipt_id = old.receipt_id AND sha256 IN pinned)
                    AND NOT EXISTS (SELECT 1 FROM prepared_map_months
                                     WHERE vehicle_id = ?1 AND input_receipt_id = old.receipt_id
                                       AND pack_sha256 IN pinned)
                    AND (SELECT count(*) FROM prepared_map_months
                          WHERE vehicle_id = ?1 AND input_receipt_id = old.receipt_id)
                        <= ?5 - chunk_count
                  ORDER BY expires_at_ms, head_sequence LIMIT ?8",
            )
            .map_err(StoreError::Query)?;
        let mut receipts = query
            .query(params![
                vehicle,
                RETIRED_LINEAGE_PACK_RETENTION_MS,
                cutoff,
                head.receipt_id,
                DELIVERY_CLEANUP_BATCH as i64,
                DELIVERY_CLEANUP_BYTES,
                now,
                DELIVERY_CLEANUP_CANDIDATES as i64
            ])
            .map_err(StoreError::Query)?;
        let mut due = Vec::new();
        while let Some(row) = receipts.next().map_err(StoreError::Query)? {
            let receipt: String = row.get(0).map_err(StoreError::Query)?;
            let mut members: Vec<_> =
                retained_physical_v3_rows_for(connection, -1, Some(&receipt))?
                    .into_iter()
                    .map(|(digest, _, bytes)| (digest, bytes, false))
                    .collect();
            if members.is_empty() {
                return Err(StoreError::PhysicalV3AdmissionConflict);
            }
            let mut maps = connection
                .prepare(
                    "SELECT pack_sha256, compressed_bytes FROM prepared_map_months
                      WHERE vehicle_id = ?1 AND input_receipt_id = ?2 ORDER BY month LIMIT ?3",
                )
                .map_err(StoreError::Query)?;
            let mut rows = maps
                .query(params![vehicle, receipt, DELIVERY_CLEANUP_BATCH as i64 + 1])
                .map_err(StoreError::Query)?;
            while let Some(row) = rows.next().map_err(StoreError::Query)? {
                members.push((
                    row.get(0).map_err(StoreError::Query)?,
                    row.get(1).map_err(StoreError::Query)?,
                    true,
                ));
            }
            if members.len() > DELIVERY_CLEANUP_BATCH {
                continue;
            }
            let mut group = Self {
                receipt,
                objects: Vec::new(),
                bytes: 0,
            };
            for (digest, bytes, prepared_map) in members {
                if !(1..=DELIVERY_CLEANUP_BYTES).contains(&bytes) {
                    return Err(StoreError::LineageCatalogConflict);
                }
                group.bytes += bytes;
                group.objects.push(ExpiredDeliveryObject {
                    digest: digest
                        .parse()
                        .map_err(|_| StoreError::LineageCatalogConflict)?,
                    bytes,
                    prepared_map,
                });
            }
            due.push(group);
        }
        Ok(due)
    }

    fn forget(
        &self,
        transaction: &Transaction<'_>,
        vehicle_id: Uuid,
        cutoff: i64,
    ) -> Result<(), StoreError> {
        let vehicle = vehicle_id.to_string();
        transaction
            .execute(
                "DELETE FROM prepared_map_months WHERE vehicle_id = ?1 AND input_receipt_id = ?2",
                params![vehicle, self.receipt],
            )
            .map_err(StoreError::LineageCatalog)?;
        let deleted = transaction
            .execute(
                "DELETE FROM retained_physical_v3_admissions WHERE vehicle_id = ?1 AND receipt_id = ?2",
                params![vehicle, self.receipt],
            )
            .map_err(StoreError::LineageCatalog)?;
        if deleted != 1 {
            return Err(StoreError::PhysicalV3AdmissionConflict);
        }
        // Every member is absent on disk. Retire spent leases and markers
        // for just these names, without sweeping unrelated offers.
        if device_pack_offers_present(transaction)? {
            let mut leases = transaction
                .prepare(
                    "DELETE FROM device_pack_offers
                      WHERE sha256 = ?1 AND vehicle_id = ?2 AND expires_at_ms <= ?3",
                )
                .map_err(StoreError::LineageCatalog)?;
            let mut markers = transaction
                .prepare("DELETE FROM hub_metadata WHERE key = 'expired_pack_offer:' || ?1")
                .map_err(StoreError::LineageCatalog)?;
            for object in &self.objects {
                let name = object.digest.to_string();
                leases
                    .execute(params![name, vehicle, cutoff])
                    .map_err(StoreError::LineageCatalog)?;
                markers
                    .execute([name])
                    .map_err(StoreError::LineageCatalog)?;
            }
        }
        Ok(())
    }
}

impl HubStore {
    fn reclaim_expired_physical_deliveries(
        &self,
        gate: &PublicationGate,
        connection: &Connection,
        head: &PendingPhysicalV3Admission,
        now: i64,
    ) -> Result<(), StoreError> {
        let now = now.min(retired_lineage_clock_ms()?);
        let mut remaining = (DELIVERY_CLEANUP_BATCH, DELIVERY_CLEANUP_BYTES);
        let mut retired = 0;
        let mut refused = None;
        for group in ExpiredPhysicalDelivery::due(connection, head, now)? {
            if retired == DELIVERY_CLEANUP_GROUPS {
                break;
            }
            if group.objects.len() > remaining.0 || group.bytes > remaining.1 {
                continue;
            }
            // Every attempt reads its files, so each one is charged.
            remaining.0 -= group.objects.len();
            remaining.1 -= group.bytes;
            let content = self.packs_dir.join("sha256");
            let paths = group
                .objects
                .iter()
                .map(|object| content.join(format!("{}.sqlite.zst", object.digest)))
                .collect::<Vec<_>>();
            let mut outcomes = Vec::new();
            let result = self.remove_unretained_packs_into(
                gate,
                group
                    .objects
                    .iter()
                    .map(|object| object.digest)
                    .zip(paths.iter().map(PathBuf::as_path)),
                &mut outcomes,
                Some((&group, head, now)),
            );
            match result {
                // A receipt that still has an owner, or is no longer due
                // under the lock, reports nothing and keeps every row and file.
                Ok(()) if outcomes.is_empty() => {}
                Ok(()) => retired += 1,
                // A refusal keeps that receipt for a later attempt. Go on to
                // the receipts behind it and report the first error. A busy
                // catalogue ends the pass, so the gate is not held for a
                // second wait.
                Err(error) => {
                    let busy = matches!(error, StoreError::Begin(_));
                    refused.get_or_insert(error);
                    if busy {
                        break;
                    }
                }
            }
        }
        refused.map_or(Ok(()), Err)
    }
}

/// Delete the retention rows that expired before `cutoff_ms`. Shared by repair
/// and storage reclamation; each runs it after its file removal, so the rows
/// stay retryable when a removal fails.
fn delete_expired_pack_retention_rows(
    transaction: &Transaction<'_>,
    packs_dir: &std::path::Path,
    cutoff_ms: i64,
) -> Result<(), StoreError> {
    transaction
        .execute(
            "DELETE FROM sync_retired_lineages WHERE expires_at_ms <= ?1",
            params![cutoff_ms],
        )
        .map_err(StoreError::LineageCatalog)?;
    transaction
        .execute(
            "DELETE FROM prepared_map_months AS p
                 WHERE NOT EXISTS (
                     SELECT 1 FROM pending_physical_v3_admissions AS h
                     WHERE h.vehicle_id = p.vehicle_id
                       AND h.receipt_id = p.input_receipt_id
                       AND h.serve_state = 'public_first'
                 ) AND NOT EXISTS (
                     SELECT 1 FROM retained_physical_v3_admissions AS r
                     WHERE r.vehicle_id = p.vehicle_id
                       AND r.receipt_id = p.input_receipt_id
                       AND r.expires_at_ms > ?1
                 )",
            params![cutoff_ms],
        )
        .map_err(StoreError::LineageCatalog)?;
    transaction
        .execute(
            "DELETE FROM retained_physical_v3_admissions WHERE expires_at_ms <= ?1",
            params![cutoff_ms],
        )
        .map_err(StoreError::LineageCatalog)?;
    delete_expired_pack_offers(transaction, cutoff_ms)?;
    forget_removed_pack_offers(transaction, packs_dir)
}

/// The most journal rows one reclaim walks, and the rows of one of
/// its transactions: a long backlog is worked off over several reclaims, and a
/// collector's write waits for one small batch at a time.
const SYNC_JOURNAL_PRUNE_ROWS: i64 = 100_000;
const SYNC_JOURNAL_PRUNE_BATCH: i64 = 2_000;

#[derive(Clone, Default)]
struct JournalPruneCursor {
    // Last committed revision, high-water mark and first pending revision at
    // the start of this pass. The pending revision is only a revisit hint.
    after: HashMap<String, (i64, i64, Option<i64>)>,
    next_vehicle: Option<String>,
}

impl std::fmt::Debug for JournalPruneCursor {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("JournalPruneCursor(..)")
    }
}

#[cfg(test)]
fn prune_published_sync_mutations(
    connection: &mut Connection,
    batch_rows: i64,
    cancelled: &dyn Fn() -> bool,
) -> Result<u64, StoreError> {
    prune_published_sync_mutations_from(connection, batch_rows, cancelled, &mut JournalPruneCursor::default())
}

/// Remove the published journal rows that nothing reads again, and return how
/// many. A compaction reads an unbroken revision range inside the live spans,
/// so only rows below a vehicle's oldest live span go; a base swap or a retired
/// lineage takes the spans away and so frees their rows. The newest row of each
/// drive and charge stays: drive repair and the always-on coverage marks read
/// it. The caller holds the publication gate, which also keeps this away from
/// an import that compares the journal with its own read of it.
fn prune_published_sync_mutations_from(
    connection: &mut Connection,
    batch_rows: i64,
    cancelled: &dyn Fn() -> bool,
    cursor: &mut JournalPruneCursor,
) -> Result<u64, StoreError> {
    let vehicles = connection
        .prepare("SELECT vehicle_id FROM vehicles ORDER BY vehicle_id")
        .map_err(StoreError::Query)?
        .query_map([], |row| row.get::<_, String>(0))
        .map_err(StoreError::Query)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(StoreError::Query)?;
    cursor.after.retain(|vehicle, _| vehicles.binary_search(vehicle).is_ok());
    if vehicles.is_empty() {
        cursor.next_vehicle = None;
        return Ok(0);
    }
    let start = cursor.next_vehicle.as_ref()
        .map_or(0, |next| vehicles.partition_point(|vehicle| vehicle < next) % vehicles.len());
    // Only a range resumed from an earlier reclaim can rejoin for a fresh pass
    // here. A pass started in this reclaim leaves on exhaustion.
    let mut resumed: std::collections::HashSet<String> = cursor.after.keys().cloned().collect();
    let mut active: std::collections::VecDeque<usize> =
        (start..vehicles.len()).chain(0..start).collect();
    let mut removed = 0_u64;
    let mut batches_left = SYNC_JOURNAL_PRUNE_ROWS / batch_rows.max(1);
    while batches_left > 0 && !active.is_empty() && !cancelled() {
        let Some(index) = active.pop_front() else { break };
        let vehicle = &vehicles[index];
        batches_left -= 1;
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(StoreError::Begin)?;
        let (after, through, pending) = match cursor.after.get(vehicle).copied() {
            Some(range) => range,
            None => {
                // The primary key supports this seek on both the full and the
                // partial pending-index schema, without walking unpublished rows.
                let through = transaction.query_row(
                    "SELECT MAX(revision) FROM sync_mutations WHERE vehicle_id = ?1",
                    params![vehicle],
                    |row| row.get::<_, Option<i64>>(0),
                ).map_err(StoreError::LineageCatalog)?.unwrap_or(0);
                // Both supported queue indexes seek by vehicle and published
                // state, then return the first revision without a journal scan.
                let pending = transaction.query_row(
                    "SELECT MIN(revision) FROM sync_mutations INDEXED BY sync_mutations_pending
                      WHERE vehicle_id = ?1 AND published = 0",
                    params![vehicle],
                    |row| row.get::<_, Option<i64>>(0),
                ).map_err(StoreError::LineageCatalog)?;
                (0, through, pending)
            }
        };
        // Count every row in the revision range, including unpublished rows.
        // Otherwise a long unpublished run can make one write transaction
        // scan far more than the batch limit. A completed pass is discarded so
        // rows published after it passed them are revisited on the next pass.
        let last: Option<i64> = transaction
            .query_row(
                "SELECT MAX(revision) FROM (
                         SELECT revision FROM sync_mutations
                          WHERE vehicle_id = ?1 AND revision > ?2 AND revision <= ?4
                            AND revision < COALESCE(
                                (SELECT MIN(from_revision) FROM sync_live_delta_spans
                                  WHERE vehicle_id = ?1), 9223372036854775807)
                          ORDER BY revision LIMIT ?3)",
                params![vehicle, after, batch_rows, through],
                |row| row.get(0),
            )
            .map_err(StoreError::LineageCatalog)?;
        let Some(last) = last else {
            // A rebind may publish visited rows, and a newer mutation can
            // make a visited drive or charge obsolete. Both checks are
            // indexed seeks; an unchanged range needs no second pass.
            let revisit = if resumed.remove(vehicle) {
                let published = if pending.is_some_and(|revision| revision <= after) {
                    !transaction.query_row(
                        "SELECT EXISTS(SELECT 1 FROM sync_mutations
                          WHERE vehicle_id = ?1 AND revision = ?2 AND published = 0)",
                        params![vehicle, pending],
                        |row| row.get::<_, bool>(0),
                    ).map_err(StoreError::LineageCatalog)?
                } else {
                    false
                };
                published || transaction.query_row(
                    "SELECT EXISTS(SELECT 1 FROM sync_mutations
                      WHERE vehicle_id = ?1 AND revision > ?2)",
                    params![vehicle, through],
                    |row| row.get::<_, bool>(0),
                ).map_err(StoreError::LineageCatalog)?
            } else {
                false
            };
            transaction.commit().map_err(StoreError::LineageCatalog)?;
            cursor.after.remove(vehicle);
            if revisit {
                // Rejoin at the back: the fresh pass consumes the same batch
                // budget and takes its turn behind the other vehicles.
                active.push_back(index);
            }
            let next = active.front().copied().unwrap_or((index + 1) % vehicles.len());
            cursor.next_vehicle = Some(vehicles[next].clone());
            continue;
        };
        let deleted = transaction
            .execute(
                "DELETE FROM sync_mutations
                      WHERE vehicle_id = ?1 AND published = 1
                        AND revision > ?2 AND revision <= ?3
                        AND (entity NOT IN ('drive', 'charge') OR EXISTS (
                            SELECT 1 FROM sync_mutations AS newer
                             WHERE newer.vehicle_id = sync_mutations.vehicle_id
                               AND newer.entity = sync_mutations.entity
                               AND newer.entity_id = sync_mutations.entity_id
                               AND newer.revision > sync_mutations.revision))",
                params![vehicle, after, last],
            )
            .map_err(StoreError::LineageCatalog)?;
        transaction.commit().map_err(StoreError::LineageCatalog)?;
        removed = removed.saturating_add(deleted as u64);
        cursor.after.insert(vehicle.clone(), (last, through, pending));
        active.push_back(index);
        cursor.next_vehicle = active.front().map(|next| vehicles[*next].clone());
    }
    Ok(removed)
}

/// One class of pack files in a storage census: how many files and bytes it
/// holds, and how many of them no reference, download, recovery path or
/// backup pin needs. Counts and sizes only, never a place or a name.
#[derive(Debug, Clone, Copy, Default, serde::Serialize, PartialEq, Eq)]
pub struct StorageCensusClass {
    pub files: u64,
    pub bytes: u64,
    pub reclaimable_files: u64,
    pub reclaimable_bytes: u64,
}

impl StorageCensusClass {
    fn add(&mut self, bytes: u64, reclaimable: bool) {
        self.files += 1;
        self.bytes = self.bytes.saturating_add(bytes);
        if reclaimable {
            self.reclaimable_files += 1;
            self.reclaimable_bytes = self.reclaimable_bytes.saturating_add(bytes);
        }
    }
}

/// The pack storage of a store by class (M08-T29): pack files under `packs`
/// and `packs/sha256`, and the import stages kept under `packs/physical-kept`.
/// A pack referenced by more than one class is counted once, in the first
/// class of this order. The current heads are the served physical heads and
/// the lineage head; the frozen bases are the packs each vehicle's frozen
/// physical base names, kept after its head stops being current; the import bases are each vehicle's kept import stage
/// and its source sessions, which every hand-back republishes from, decided by
/// the validated kept records alone. A kept file no record names (a stage copy
/// or archive generation left by an interrupted hand-back, keep or conversion,
/// an orphan vehicle's files) is an orphan; one whose ownership is unclear is
/// refused and held.
#[derive(Debug, Clone, Copy, Default, serde::Serialize, PartialEq, Eq)]
pub struct StorageCensus {
    pub current_heads: StorageCensusClass,
    /// Packs of the vehicles' frozen physical bases that are not a current
    /// head; always needed (DEC-250).
    /// Absent (and left out of the JSON) while the store has no frozen
    /// record, so a store that never froze keeps its earlier census shape.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub frozen_bases: Option<StorageCensusClass>,
    pub import_bases: StorageCensusClass,
    pub retained_prior_heads: StorageCensusClass,
    pub deltas: StorageCensusClass,
    pub prepared_maps: StorageCensusClass,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub handback_candidates: Option<StorageCensusClass>,
    /// Kept files held back because their ownership is unclear: links,
    /// damaged or unattributable records, an archive of the wrong size.
    pub refused: StorageCensusClass,
    pub orphans: StorageCensusClass,
    pub total: StorageCensusClass,
}

/// The receipt of one reclamation: the census before and after, and the bytes
/// actually removed, measured at each removal.
#[derive(Debug, Clone, Copy, serde::Serialize, PartialEq, Eq)]
pub struct StorageReclaimReport {
    pub before: StorageCensus,
    pub reclaimed_files: u64,
    pub reclaimed_bytes: u64,
    pub after: StorageCensus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PackStorageClass {
    CurrentHead,
    /// A pack of a vehicle's frozen physical base (DEC-250).
    FrozenBase,
    ImportBase,
    RetainedPriorHead,
    Delta,
    PreparedMap,
    HandbackCandidate,
    /// A kept file no deletion may touch: a link, a damaged record's file.
    Refused,
}

/// A pack-tree file, held by the opened directory that holds it and its
/// plain name there, so reclamation unlinks the entry it counted and never
/// resolves the path again.
struct PackStorageFile {
    directory: std::rc::Rc<std::os::fd::OwnedFd>,
    name: String,
    path: PathBuf,
    bytes: u64,
    class: Option<PackStorageClass>,
    needed: bool,
}

fn is_pack_object_name(digest: &str) -> bool {
    digest.len() == 64 && digest.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

/// Open one directory of the pack tree without following a link: `parent` is
/// an already opened directory and `name` a plain entry of it, or with no
/// parent `path` is the packs root. A missing directory is `None`; a link or
/// any other non-directory is refused, so the census never reads, and
/// reclamation never unlinks, outside the store.
fn open_pack_tree_directory(
    parent: Option<&std::os::fd::OwnedFd>,
    name: &str,
    path: &Path,
) -> Result<Option<std::rc::Rc<std::os::fd::OwnedFd>>, StoreError> {
    let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    let opened = match parent {
        Some(parent) => openat(parent, name, flags, Mode::empty()),
        None => open(path, flags, Mode::empty()),
    };
    match opened {
        Ok(descriptor) => Ok(Some(std::rc::Rc::new(descriptor))),
        Err(Errno::NOENT) => Ok(None),
        Err(error) => Err(StoreError::InspectCatalogPack {
            path: path.to_path_buf(),
            source: error.into(),
        }),
    }
}

/// The regular files of an opened pack-tree directory, by UTF-8 name, with
/// their sizes. Links and other entries are left out, as is an entry that
/// vanished while it was read.
fn pack_tree_regular_files(
    directory: &std::os::fd::OwnedFd,
    path: &Path,
) -> Result<Vec<(String, u64)>, StoreError> {
    let inspect = |source: Errno| StoreError::InspectCatalogPack {
        path: path.to_path_buf(),
        source: source.into(),
    };
    let mut files = Vec::new();
    for entry in Dir::read_from(directory).map_err(inspect)? {
        let entry = entry.map_err(inspect)?;
        let Ok(name) = std::str::from_utf8(entry.file_name().to_bytes()) else {
            continue;
        };
        if name == "." || name == ".." {
            continue;
        }
        let stat = match statat(directory, name, AtFlags::SYMLINK_NOFOLLOW) {
            Ok(stat) => stat,
            Err(Errno::NOENT) => continue,
            Err(source) => return Err(inspect(source)),
        };
        if FileType::from_raw_mode(stat.st_mode) != FileType::RegularFile {
            continue;
        }
        files.push((name.to_owned(), u64::try_from(stat.st_size).unwrap_or(0)));
    }
    Ok(files)
}

/// Every digest any catalogue row names, current or expired, by class.
fn pack_storage_classes(
    connection: &Connection,
) -> Result<HashMap<String, PackStorageClass>, StoreError> {
    let mut classes = HashMap::new();
    let leases = device_pack_offers_present(connection)?;
    let frozen = frozen_physical_base_pack_rows(connection)?;
    for (class, sql) in [
        (PackStorageClass::CurrentHead, "SELECT sha256 FROM pending_physical_v3_packs"),
        (PackStorageClass::CurrentHead, "SELECT sha256 FROM sync_packs"),
        (PackStorageClass::CurrentHead, "SELECT sha256 FROM physical_v3_stable_chunks"),
        (PackStorageClass::FrozenBase, ""),
        (PackStorageClass::RetainedPriorHead, "SELECT sha256 FROM retained_physical_v3_packs"),
        (PackStorageClass::RetainedPriorHead, "SELECT pack_digest FROM sync_retired_lineage_packs"),
        (PackStorageClass::Delta, "SELECT sha256 FROM physical_v3_delta_packs"),
        (PackStorageClass::PreparedMap, "SELECT pack_sha256 FROM prepared_map_months"),
        // Issues #98/#109: an offer lease outlives the rows that named it.
        (PackStorageClass::RetainedPriorHead, "SELECT sha256 FROM device_pack_offers WHERE kind = 'physical'"),
        (PackStorageClass::Delta, "SELECT sha256 FROM device_pack_offers WHERE kind = 'delta'"),
        (PackStorageClass::PreparedMap, "SELECT sha256 FROM device_pack_offers WHERE kind = 'prepared'"),
    ] {
        if class == PackStorageClass::FrozenBase {
            for (digest, _, _) in &frozen {
                classes.entry(digest.clone()).or_insert(class);
            }
            continue;
        }
        if !leases && sql.contains("device_pack_offers") {
            continue;
        }
        if sql.contains("physical_v3_stable_chunks") && !physical_v3_stable_chunks_present(connection)? {
            continue;
        }
        let digests = connection
            .prepare(sql)
            .map_err(StoreError::Query)?
            .query_map([], |row| row.get::<_, String>(0))
            .map_err(StoreError::Query)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(StoreError::Query)?;
        for digest in digests {
            classes.entry(digest).or_insert(class);
        }
    }
    Ok(classes)
}

/// The pack files under the two pack directories, with what the catalogue
/// says of each. A file is needed when repair's reference set holds it (the
/// current heads, import bases, unexpired retention plus the delete grace that
/// covers a download in progress, and a blocked rotation's predecessor) or a
/// live backup pins it. Only regular files with a content-addressed name are
/// counted; the packs' own staging files are repair's.
fn pack_storage_files(
    connection: &Connection,
    packs_dir: &Path,
    now_ms: i64,
) -> Result<Vec<PackStorageFile>, StoreError> {
    if now_ms < 0 {
        return Err(StoreError::LineageCatalogConflict);
    }
    let cutoff_ms = now_ms.saturating_sub(RETIRED_LINEAGE_PACK_DELETE_GRACE_MS);
    let mut needed = referenced_pack_rows_at(connection, cutoff_ms)?
        .into_iter()
        .map(|(digest, _, _)| digest)
        .collect::<HashSet<_>>();
    needed.extend(crate::data_recovery::live_backup_pack_pins(connection, now_ms)?);
    let classes = pack_storage_classes(connection)?;
    let mut files = Vec::new();
    let Some(root) = open_pack_tree_directory(None, "", packs_dir)? else {
        return Ok(files);
    };
    let objects = packs_dir.join("sha256");
    let directories = [
        Some((root.clone(), packs_dir.to_path_buf())),
        open_pack_tree_directory(Some(&root), "sha256", &objects)?
            .map(|directory| (directory, objects)),
    ];
    for (directory, path) in directories.into_iter().flatten() {
        for (name, bytes) in pack_tree_regular_files(&directory, &path)? {
            let Some(digest) = name
                .strip_suffix(".sqlite.zst")
                .filter(|digest| is_pack_object_name(digest))
                .map(str::to_owned)
            else {
                continue;
            };
            files.push(PackStorageFile {
                directory: directory.clone(),
                path: path.join(&name),
                name,
                bytes,
                class: classes.get(&digest).copied(),
                needed: needed.contains(&digest),
            });
        }
    }
    files.extend(kept_stage_files(connection, &root, packs_dir)?);
    Ok(files)
}

/// PG-4 names a whole private build directory before creating it. No
/// published file lives there. Only this exact generated shape permits a
/// recursive removal, and only the holder of the run lock calls it.
fn handback_build_directory_name(relative: &Path) -> Option<&str> {
    if relative.parent()? != Path::new(".staging") {
        return None;
    }
    let name = relative.file_name()?.to_str()?;
    let id = name.strip_prefix("handback-")?;
    let uuid = id.parse::<Uuid>().ok()?;
    (id == uuid.to_string()).then_some(name)
}

fn remove_handback_build_directory(
    root: &std::os::fd::OwnedFd,
    packs_dir: &Path,
    name: &str,
) -> Result<(), StoreError> {
    let staging_path = packs_dir.join(".staging");
    let Some(staging) = open_pack_tree_directory(Some(root), ".staging", &staging_path)? else {
        return Ok(());
    };
    let stat = fstat(&*staging).map_err(|source| StoreError::InspectCatalogPack {
        path: staging_path,
        source: source.into(),
    })?;
    if stat.st_uid != rustix::process::geteuid().as_raw() || stat.st_mode & 0o077 != 0 {
        return Ok(());
    }
    let path = packs_dir.join(".staging").join(name);
    let failed = |source| StoreError::CleanupUnpublishedPack {
        path: path.clone(),
        source,
    };
    match statat(&*staging, name, AtFlags::SYMLINK_NOFOLLOW) {
        Ok(stat)
            if FileType::from_raw_mode(stat.st_mode) == FileType::Directory
                && stat.st_uid == rustix::process::geteuid().as_raw()
                && stat.st_mode & 0o077 == 0 =>
        {
            fs::remove_dir_all(&path).map_err(failed)?;
            rustix::fs::fsync(&*staging).map_err(|source| failed(source.into()))?;
        }
        Ok(_) | Err(Errno::NOENT) => {}
        Err(source) => return Err(failed(source.into())),
    }
    Ok(())
}

/// Inspect exactly one reserved name, opening every directory without
/// following links. Missing names are legal: reservation precedes creation.
fn inspect_handback_candidate(
    root: &std::rc::Rc<std::os::fd::OwnedFd>,
    packs_dir: &Path,
    relative: &Path,
) -> Result<Option<PackStorageFile>, StoreError> {
    let mut directory = root.clone();
    let mut parent = packs_dir.to_path_buf();
    for component in relative.parent().expect("validated parent") {
        let component = component.to_str().expect("validated component");
        parent.push(component);
        let Some(child) = open_pack_tree_directory(Some(&directory), component, &parent)? else {
            return Ok(None);
        };
        directory = child;
    }
    let name = relative
        .file_name()
        .and_then(|name| name.to_str())
        .expect("validated name");
    let path = parent.join(name);
    let stat = match statat(&*directory, name, AtFlags::SYMLINK_NOFOLLOW) {
        Ok(stat) => stat,
        Err(Errno::NOENT) => return Ok(None),
        Err(source) => {
            return Err(StoreError::InspectCatalogPack {
                path,
                source: source.into(),
            });
        }
    };
    let file_type = FileType::from_raw_mode(stat.st_mode);
    let regular = file_type.is_file();
    let private_build = file_type == FileType::Directory
        && stat.st_uid == rustix::process::geteuid().as_raw()
        && stat.st_mode & 0o077 == 0
        && handback_build_directory_name(relative).is_some();
    let class = if (regular && stat.st_nlink == 1) || private_build {
        PackStorageClass::HandbackCandidate
    } else {
        PackStorageClass::Refused
    };
    Ok(Some(PackStorageFile {
        directory,
        name: name.to_owned(),
        path,
        bytes: if regular {
            u64::try_from(stat.st_size).unwrap_or(0)
        } else {
            0
        },
        class: Some(class),
        needed: true,
    }))
}

fn kept_candidate_is_referenced(
    shape: KeptShape,
    kept: &PhysicalV3KeptReferences,
    holds: &ImportPublicationHolds,
) -> bool {
    let vehicle = match shape {
        KeptShape::Stage(vehicle)
        | KeptShape::LegacySource(vehicle)
        | KeptShape::Partial(vehicle)
        | KeptShape::Archive(vehicle, _)
        | KeptShape::Source(vehicle, _) => vehicle,
    };
    if kept.unattributable || holds.holds_vehicle(vehicle) {
        return true;
    }
    let record = match kept.records.get(&vehicle) {
        Some(Some(record)) => Some(record),
        Some(None) => return true,
        None => None,
    };
    match shape {
        KeptShape::Stage(_) | KeptShape::LegacySource(_) => {
            record.is_some_and(|record| record.archive.is_none())
        }
        KeptShape::Archive(_, generation) | KeptShape::Source(_, generation) => {
            holds.holds(vehicle, generation)
                || record
                    .and_then(|record| record.archive.as_ref())
                    .is_some_and(|archive| archive.generation == generation)
        }
        KeptShape::Partial(_) => false,
    }
}

/// SQLite's side files share the staging database's name.
pub(crate) fn sqlite_base_name(name: &str) -> &str {
    ["-journal", "-wal", "-shm"]
        .iter()
        .find_map(|side| name.strip_suffix(side))
        .unwrap_or(name)
}

pub(crate) fn capture_file_owner(name: &str) -> Option<(Uuid, Uuid)> {
    let vehicle = kept_uuid(name.get(..36)?)?;
    let rest = name.get(36..)?.strip_prefix('.')?;
    let generation = kept_uuid(rest.get(..36)?)?;
    rest.get(36..)?.strip_prefix('.')?;
    Some((vehicle, generation))
}

/// The folder under the packs directory that holds the kept import stages
/// (the importer's `PHYSICAL_KEPT_DIRECTORY`).
const KEPT_STAGES_DIRECTORY: &str = "physical-kept";

/// One entry of the kept directory or its staging folder, as an opened
/// directory sees it without following links.
struct KeptTreeEntry {
    name: String,
    bytes: u64,
    regular: bool,
    single_link: bool,
}

fn kept_tree_entries(
    directory: &std::os::fd::OwnedFd,
    path: &Path,
) -> Result<Vec<KeptTreeEntry>, StoreError> {
    let inspect = |source: Errno| StoreError::InspectCatalogPack {
        path: path.to_path_buf(),
        source: source.into(),
    };
    let mut entries = Vec::new();
    for entry in Dir::read_from(directory).map_err(inspect)? {
        let entry = entry.map_err(inspect)?;
        let Ok(name) = std::str::from_utf8(entry.file_name().to_bytes()) else {
            continue;
        };
        if name == "." || name == ".." {
            continue;
        }
        let stat = match statat(directory, name, AtFlags::SYMLINK_NOFOLLOW) {
            Ok(stat) => stat,
            Err(Errno::NOENT) => continue,
            Err(source) => return Err(inspect(source)),
        };
        let regular = FileType::from_raw_mode(stat.st_mode) == FileType::RegularFile;
        entries.push(KeptTreeEntry {
            name: name.to_owned(),
            bytes: if regular { u64::try_from(stat.st_size).unwrap_or(0) } else { 0 },
            regular,
            single_link: stat.st_nlink == 1,
        });
    }
    Ok(entries)
}

/// The shape of a kept file name; the uuids are the vehicle and, for the
/// archive shapes, the generation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum KeptShape {
    /// `.staging/<vehicle>.sqlite`: a legacy raw stage, or an unnamed
    /// candidate or working copy.
    Stage(Uuid),
    /// `<vehicle>.source.json`: a legacy source.
    LegacySource(Uuid),
    Archive(Uuid, Uuid),
    Source(Uuid, Uuid),
    /// A generation's partial archive or temporary source, never named.
    Partial(Uuid),
}

fn kept_uuid(text: &str) -> Option<Uuid> {
    (text.len() == 36).then(|| Uuid::parse_str(text).ok()).flatten()
}

fn kept_shape(name: &str, staging: bool) -> Option<KeptShape> {
    if staging {
        return Some(KeptShape::Stage(kept_uuid(name.strip_suffix(".sqlite")?)?));
    }
    let vehicle = kept_uuid(name.get(..36)?)?;
    let rest = name.get(36..)?.strip_prefix('.')?;
    if rest == "source.json" {
        return Some(KeptShape::LegacySource(vehicle));
    }
    let generation = kept_uuid(rest.get(..36)?)?;
    match rest.get(36..)? {
        ".kept" => Some(KeptShape::Archive(vehicle, generation)),
        ".source.json" => Some(KeptShape::Source(vehicle, generation)),
        ".kept.partial" => Some(KeptShape::Partial(vehicle)),
        tail => tail
            .strip_prefix(".source.")
            .and_then(|temporary| temporary.strip_suffix(".tmp"))
            .and_then(kept_uuid)
            .map(|_| KeptShape::Partial(vehicle)),
    }
}

/// The current base must be established before reclaim can discard another
/// generation of the same vehicle.
fn kept_pair_matches_record(
    directory: &std::os::fd::OwnedFd,
    path: &Path,
    vehicle: Uuid,
    record: &PhysicalV3Kept,
) -> bool {
    if let Some(archive) = &record.archive {
        let stem = format!("{vehicle}.{}", archive.generation);
        kept_member_matches(directory, &format!("{stem}.source.json"), &record.source, None)
            && kept_member_matches(
                directory,
                &format!("{stem}.kept"),
                &archive.digest,
                Some(archive.bytes),
            )
    } else {
        use crate::source_db_stage::{SourceDbStage, SourceDbStageFormat};

        let stage_path = path.join(".staging").join(format!("{vehicle}.sqlite"));
        kept_member_matches(directory, &format!("{vehicle}.source.json"), &record.source, None)
            && SourceDbStage::open_sealed_to_copy(stage_path).is_ok_and(|stage| {
                matches!(stage.format(), Ok(SourceDbStageFormat::PhysicalV3))
                    && stage
                        .sealed_logical_digest()
                        .is_ok_and(|digest| digest.to_string() == record.stage)
            })
    }
}

fn kept_member_matches(
    directory: &std::os::fd::OwnedFd,
    name: &str,
    digest: &str,
    bytes: Option<u64>,
) -> bool {
    let flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK;
    let Ok(descriptor) = openat(directory, name, flags, Mode::empty()) else {
        return false;
    };
    let Ok(stat) = fstat(&descriptor) else {
        return false;
    };
    if FileType::from_raw_mode(stat.st_mode) != FileType::RegularFile
        || stat.st_nlink != 1
        || bytes.is_some_and(|bytes| u64::try_from(stat.st_size).ok() != Some(bytes))
    {
        return false;
    }
    sha256_open_file_hex(&mut std::fs::File::from(descriptor)).is_ok_and(|actual| actual == digest)
}

fn is_kept_replay_member(
    shape: KeptShape,
    kept: &std::os::fd::OwnedFd,
    staging: Option<&std::os::fd::OwnedFd>,
) -> bool {
    let exists = |directory: &std::os::fd::OwnedFd, name: String| {
        !matches!(statat(directory, name, AtFlags::SYMLINK_NOFOLLOW), Err(Errno::NOENT))
    };
    match shape {
        KeptShape::Archive(..) | KeptShape::Source(..) => true,
        // A raw stage without its corresponding source, or a source
        // without its stage, cannot be a surviving legacy replay pair.
        KeptShape::Stage(vehicle) => exists(kept, format!("{vehicle}.source.json")),
        KeptShape::LegacySource(vehicle) => {
            staging.is_some_and(|directory| exists(directory, format!("{vehicle}.sqlite")))
        }
        KeptShape::Partial(_) => false,
    }
}

/// The kept archives, legacy raw stages and source sessions, decided by the
/// catalogue's validated `physical_v3_kept` records and nothing else (DEC-250):
/// not by the vehicles table and not by a name. A file the vehicle's record
/// names (its current archive generation and source, or the legacy pair of a
/// record without an archive) is an import base and needed. A file of a
/// recognised shape that no record names (an orphan vehicle, a vehicle whose
/// record is gone, an old generation, a partial, a stray stage copy) is an
/// orphan, which only a run that holds the publication gate removes. A file
/// is held and reported as refused, never removed, when it is a link or
/// not a regular file, has more than one hard link, belongs to a record that
/// does not read back or whose archive size differs from the file, or when
/// any record cannot be attributed to a vehicle. When another generation
/// might be removed, verify the recorded pair before treating it as an
/// orphan. Other shapes are not counted.
/// A pending import publication's capture, moved here before its kept swap,
/// is an import base too (issue #60); every kept file of a vehicle whose
/// intent does not read back is refused and held.
fn kept_stage_files(
    connection: &Connection,
    root: &std::os::fd::OwnedFd,
    packs_dir: &Path,
) -> Result<Vec<PackStorageFile>, StoreError> {
    let mut files = Vec::new();
    let kept_path = packs_dir.join(KEPT_STAGES_DIRECTORY);
    let Some(kept) = open_pack_tree_directory(Some(root), KEPT_STAGES_DIRECTORY, &kept_path)?
    else {
        return Ok(files);
    };
    let references = physical_v3_kept_references_in(connection)?;
    let holds = import_publication_holds_in(connection)?;
    let staging_path = kept_path.join(".staging");
    let staging_directory = open_pack_tree_directory(Some(&kept), ".staging", &staging_path)?;
    let directories = [
        staging_directory.clone().map(|directory| (directory, staging_path, true)),
        Some((kept.clone(), kept_path.clone(), false)),
    ];
    let mut established_bases = HashMap::new();
    for (directory, path, staging) in directories.into_iter().flatten() {
        for entry in kept_tree_entries(&directory, &path)? {
            let Some(shape) = kept_shape(&entry.name, staging) else {
                continue;
            };
            let (vehicle, named_by) = match shape {
                KeptShape::Stage(vehicle) | KeptShape::LegacySource(vehicle) => (vehicle, None),
                KeptShape::Archive(vehicle, generation) | KeptShape::Source(vehicle, generation) => {
                    (vehicle, Some(generation))
                }
                KeptShape::Partial(vehicle) => (vehicle, None),
            };
            let record = references.records.get(&vehicle);
            let (class, needed) = if !entry.regular
                || !entry.single_link
                || references.unattributable
                || matches!(record, Some(None))
                || holds.holds_vehicle(vehicle)
            {
                (Some(PackStorageClass::Refused), true)
            } else if named_by.is_some_and(|generation| holds.holds(vehicle, generation)) {
                (Some(PackStorageClass::ImportBase), true)
            } else if let Some(Some(record)) = record {
                let archive = record.archive.as_ref();
                let named = match shape {
                    KeptShape::Stage(_) | KeptShape::LegacySource(_) => archive.is_none(),
                    KeptShape::Archive(..) | KeptShape::Source(..) => {
                        archive.is_some_and(|archive| Some(archive.generation) == named_by)
                    }
                    KeptShape::Partial(_) => false,
                };
                let wrong_size = named
                    && matches!(shape, KeptShape::Archive(..))
                    && archive.is_some_and(|archive| archive.bytes != entry.bytes);
                match (named, wrong_size) {
                    (true, true) => (Some(PackStorageClass::Refused), true),
                    (true, false) => (Some(PackStorageClass::ImportBase), true),
                    (false, _) if is_kept_replay_member(shape, &kept, staging_directory.as_deref()) => {
                        // Checking the contents is only needed when there is
                        // an apparent orphan of this vehicle to discard.
                        let established = established_bases.entry(vehicle).or_insert_with(|| {
                            kept_pair_matches_record(&kept, &kept_path, vehicle, record)
                        });
                        if *established {
                            (None, false)
                        } else {
                            (Some(PackStorageClass::Refused), true)
                        }
                    }
                    (false, _) => (None, false),
                }
            } else {
                (None, false)
            };
            files.push(PackStorageFile {
                directory: directory.clone(),
                path: path.join(&entry.name),
                name: entry.name,
                bytes: entry.bytes,
                class,
                needed,
            });
        }
    }
    Ok(files)
}

fn storage_census_of(
    connection: &Connection,
    files: &[PackStorageFile],
) -> Result<StorageCensus, StoreError> {
    let mut census = StorageCensus::default();
    for file in files {
        let reclaimable = !file.needed;
        let class = match file.class {
            Some(PackStorageClass::CurrentHead) => &mut census.current_heads,
            Some(PackStorageClass::FrozenBase) => census.frozen_bases.get_or_insert_default(),
            Some(PackStorageClass::ImportBase) => &mut census.import_bases,
            Some(PackStorageClass::RetainedPriorHead) => &mut census.retained_prior_heads,
            Some(PackStorageClass::Delta) => &mut census.deltas,
            Some(PackStorageClass::PreparedMap) => &mut census.prepared_maps,
            Some(PackStorageClass::HandbackCandidate) => {
                census.handback_candidates.get_or_insert_default()
            }
            Some(PackStorageClass::Refused) => &mut census.refused,
            None => &mut census.orphans,
        };
        class.add(file.bytes, reclaimable);
        census.total.add(file.bytes, reclaimable);
    }
    // A frozen record whose packs are all current heads still has its class.
    if !frozen_physical_bases_in(connection)?.is_empty() {
        census.frozen_bases.get_or_insert_default();
    }
    Ok(census)
}

impl HubStore {
    /// Count the pack files by class, and the bytes no reference, download,
    /// recovery path or backup pin needs. Read-only; it verifies no pack body.
    pub fn storage_census(&self) -> Result<StorageCensus, StoreError> {
        self.storage_census_at(retired_lineage_clock_ms()?)
    }

    fn storage_census_at(&self, now_ms: i64) -> Result<StorageCensus, StoreError> {
        let connection = self.open_read_only_connection()?;
        storage_census_of(
            &connection,
            &self.reclaim_inventory(&connection, now_ms)?,
        )
    }

    fn reclaim_inventory(
        &self,
        connection: &Connection,
        now_ms: i64,
    ) -> Result<Vec<PackStorageFile>, StoreError> {
        let mut files = pack_storage_files(connection, self.packs_dir(), now_ms)?;
        let Some(mut candidates) = handback_candidate_files_in(connection)? else {
            for file in &mut files {
                file.class.get_or_insert(PackStorageClass::Refused);
                file.needed = true;
            }
            return Ok(files);
        };
        if !candidates.is_empty() {
            for file in &mut files {
                let relative = file
                    .path
                    .strip_prefix(self.packs_dir())
                    .expect("pack inventory path");
                if candidates.remove(relative) {
                    file.class
                        .get_or_insert(PackStorageClass::HandbackCandidate);
                    file.needed = true;
                }
            }
            if !candidates.is_empty()
                && let Some(root) = open_pack_tree_directory(None, "", self.packs_dir())?
            {
                for path in candidates {
                    files.extend(inspect_handback_candidate(&root, self.packs_dir(), &path)?);
                }
            }
        }
        Ok(files)
    }

    /// The caller holds both the run lock and the publication gate. Catalogue
    /// rows, pins and held import files outlive any stale reservation.
    pub(crate) fn sweep_dead_handback_candidates(
        &self,
        _run: &crate::import::source_db::importer::HandbackRunGuard<'_>,
        _gate: &PublicationGate,
        now_ms: i64,
    ) -> Result<(), StoreError> {
        if !self.has_handback_candidates()? {
            return Ok(());
        }
        let mut connection = self.open()?;
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(StoreError::Begin)?;
        // An incompatible marker cannot authorise removal of any file.
        // With the run lock held, clearing the dead rows is safe.
        let candidates = handback_candidate_files_in(&transaction)?.unwrap_or_default();
        if !candidates.is_empty()
            && let Some(root) = open_pack_tree_directory(None, "", self.packs_dir())?
        {
            // Drop the private links before considering shared objects. A
            // crash can leave both names for a single content inode.
            for relative in &candidates {
                if let Some(name) = handback_build_directory_name(relative) {
                    remove_handback_build_directory(&root, self.packs_dir(), name)?;
                }
            }
            // Even expired catalogue rows are ownership here. General reclaim
            // removes them on its own terms, along with their retention rows.
            let packs = pack_storage_classes(&transaction)?;
            let pins: HashSet<_> =
                crate::data_recovery::live_backup_pack_pins(&transaction, now_ms)?
                    .into_iter()
                    .collect();
            let kept = physical_v3_kept_references_in(&transaction)?;
            let holds = import_publication_holds_in(&transaction)?;
            for relative in candidates {
                if handback_build_directory_name(&relative).is_some() {
                    continue;
                }
                let name = relative
                    .file_name()
                    .and_then(|name| name.to_str())
                    .expect("validated name");
                let parent = relative
                    .parent()
                    .and_then(Path::to_str)
                    .expect("validated parent");
                let referenced = match parent {
                    "" | "sha256" => {
                        let digest = name
                            .strip_suffix(".sqlite.zst")
                            .expect("validated pack name");
                        packs.contains_key(digest) || pins.contains(digest)
                    }
                    "physical-kept" | "physical-kept/.staging" => {
                        let staging = parent.ends_with("/.staging");
                        let shape = kept_shape(sqlite_base_name(name), staging)
                            .expect("validated kept name");
                        kept_candidate_is_referenced(shape, &kept, &holds)
                    }
                    "import-publication" => capture_file_owner(name)
                        .is_some_and(|(vehicle, generation)| holds.holds(vehicle, generation)),
                    _ => false,
                };
                if !referenced
                    && let Some(file) =
                        inspect_handback_candidate(&root, self.packs_dir(), &relative)?
                    && file.class != Some(PackStorageClass::Refused)
                    && remove_storage_file(&file)?.is_some()
                {
                    rustix::fs::fsync(&*file.directory).map_err(|source| {
                        StoreError::CleanupUnpublishedPack {
                            path: file.path.clone(),
                            source: source.into(),
                        }
                    })?;
                }
            }
        }
        transaction
            .execute(
                "DELETE FROM hub_metadata WHERE key GLOB ?1",
                [HANDBACK_CANDIDATE_KEYS],
            )
            .map_err(StoreError::Query)?;
        transaction.commit().map_err(StoreError::Query)?;
        Ok(())
    }

    /// Remove exactly the pack files the census counts as reclaimable, then
    /// the expired retention rows. It runs under the publication gate, never
    /// at start, and verifies no pack body: what it keeps is decided by the
    /// catalogue's references alone. Each removal stands on its own and the
    /// rows go last, so a run that stops part way is finished by the next. The
    /// published journal rows no reader needs go with them, a bounded number
    /// per run.
    pub fn reclaim_storage(&self) -> Result<StorageReclaimReport, StoreError> {
        self.reclaim_storage_at(retired_lineage_clock_ms()?)
    }

    /// [`Self::reclaim_storage`] for the running service: it reclaims when a
    /// replaced head has outlived its retention and delete grace, or when the
    /// caller's periodic `sweep` is due. `None` means that nothing ran, either
    /// because nothing is due or because a publication, import or backup holds
    /// the gate; the caller asks again later. Only a due run takes the gate. A
    /// long run stops between two files once `cancelled` says so, also with
    /// `None`; the next one finishes it.
    pub fn reclaim_storage_if_due(
        &self,
        sweep: bool,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<Option<StorageReclaimReport>, StoreError> {
        self.reclaim_storage_if_due_at(sweep, retired_lineage_clock_ms()?, cancelled)
    }

    fn reclaim_storage_if_due_at(
        &self,
        sweep: bool,
        now_ms: i64,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<Option<StorageReclaimReport>, StoreError> {
        if !sweep && !self.replaced_head_outlived_retention_at(now_ms)? {
            return Ok(None);
        }
        match self.reclaim_storage_until(now_ms, cancelled) {
            Err(StoreError::PublicationGateBusy) => Ok(None),
            result => result.map(|(report, finished)| finished.then_some(report)),
        }
    }

    /// Whether a reclaim at `now_ms` would delete a retention row, by the
    /// cutoff [`delete_expired_pack_retention_rows`] uses.
    fn replaced_head_outlived_retention_at(&self, now_ms: i64) -> Result<bool, StoreError> {
        self.open_read_only_connection()?
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM retained_physical_v3_admissions
                                WHERE expires_at_ms <= ?1)
                     OR EXISTS(SELECT 1 FROM sync_retired_lineages WHERE expires_at_ms <= ?1)",
                [now_ms.saturating_sub(RETIRED_LINEAGE_PACK_DELETE_GRACE_MS)],
                |row| row.get(0),
            )
            .map_err(StoreError::Query)
    }

    fn reclaim_storage_at(&self, now_ms: i64) -> Result<StorageReclaimReport, StoreError> {
        self.reclaim_storage_until(now_ms, &|| false).map(|(report, _)| report)
    }

    /// The reclaim, and whether it ran to its end. One that `cancelled` stopped
    /// keeps the retention rows and reports the census it started from.
    fn reclaim_storage_until(
        &self,
        now_ms: i64,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<(StorageReclaimReport, bool), StoreError> {
        let _publication_gate = self.try_acquire_publication_gate()?;
        let mut connection = self.open()?;
        let files = self.reclaim_inventory(&connection, now_ms)?;
        let before = storage_census_of(&connection, &files)?;
        let (mut reclaimed_files, mut reclaimed_bytes) = (0_u64, 0_u64);
        for file in files.iter().filter(|file| !file.needed) {
            if cancelled() {
                return Ok((StorageReclaimReport { before, reclaimed_files, reclaimed_bytes, after: before }, false));
            }
            if let Some(bytes) = remove_storage_file(file)? {
                reclaimed_files += 1;
                reclaimed_bytes = reclaimed_bytes.saturating_add(bytes);
            }
        }
        let transaction = connection.transaction().map_err(StoreError::Query)?;
        delete_expired_pack_retention_rows(
            &transaction,
            self.packs_dir(),
            now_ms.saturating_sub(RETIRED_LINEAGE_PACK_DELETE_GRACE_MS),
        )?;
        transaction.commit().map_err(StoreError::LineageCatalog)?;
        // The publication gate serialises reclaims. Never hold the cursor lock
        // across database work; only committed batches update this local copy.
        let mut cursor = self.journal_prune_cursor.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner).clone();
        let journal_rows = prune_published_sync_mutations_from(
            &mut connection, SYNC_JOURNAL_PRUNE_BATCH, cancelled, &mut cursor,
        );
        *self.journal_prune_cursor.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = cursor;
        let journal_rows = journal_rows?;
        if journal_rows > 0 {
            tracing::info!(journal_rows, "published sync journal rows removed");
        }
        let after =
            storage_census_of(&connection, &self.reclaim_inventory(&connection, now_ms)?)?;
        Ok((StorageReclaimReport { before, reclaimed_files, reclaimed_bytes, after }, true))
    }
}

fn remove_storage_file(file: &PackStorageFile) -> Result<Option<u64>, StoreError> {
    let bytes = match statat(
        &*file.directory,
        file.name.as_str(),
        AtFlags::SYMLINK_NOFOLLOW,
    ) {
        Ok(stat) if FileType::from_raw_mode(stat.st_mode).is_file() && stat.st_nlink == 1 => {
            u64::try_from(stat.st_size).unwrap_or(0)
        }
        Ok(_) | Err(Errno::NOENT) => return Ok(None),
        Err(source) => {
            return Err(StoreError::InspectCatalogPack {
                path: file.path.clone(),
                source: source.into(),
            });
        }
    };
    match unlinkat(&*file.directory, file.name.as_str(), AtFlags::empty()) {
        Ok(()) => Ok(Some(bytes)),
        Err(Errno::NOENT) => Ok(None),
        Err(source) => Err(StoreError::CleanupUnpublishedPack {
            path: file.path.clone(),
            source: source.into(),
        }),
    }
}

fn physical_delta_pack_rows(
    connection: &Connection,
    expiry_cutoff_ms: i64,
) -> Result<Vec<(String, String, i64)>, StoreError> {
    let mut statement = connection
        .prepare(
            "SELECT packs.sha256,packs.relative_path,packs.compressed_bytes
               FROM physical_v3_delta_packs AS packs
               JOIN physical_v3_delta_transitions AS delta
                 ON delta.target_receipt_id=packs.target_receipt_id
               JOIN pending_physical_v3_admissions AS target
                 ON target.receipt_id=delta.target_receipt_id
               JOIN retained_physical_v3_admissions AS base
                 ON base.receipt_id=delta.base_receipt_id
              WHERE base.expires_at_ms > ?1",
        )
        .map_err(StoreError::Query)?;
    statement
        .query_map([expiry_cutoff_ms], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?, row.get::<_, i64>(2)?))
        })
        .map_err(StoreError::Query)?
        .map(|row| {
            let (digest, path, bytes) = row.map_err(StoreError::Query)?;
            let parsed = digest
                .parse::<Sha256Digest>()
                .map_err(|_| StoreError::LineageCatalogConflict)?;
            if path != format!("/v1/packs/sha256/{parsed}.sqlite.zst")
                || !(1..=16 * 1024 * 1024).contains(&bytes)
            {
                return Err(StoreError::LineageCatalogConflict);
            }
            Ok((digest, path, bytes))
        })
        .collect()
}

fn prepared_map_pack_rows(
    connection: &Connection,
    expiry_cutoff_ms: i64,
) -> Result<Vec<(String, String, i64)>, StoreError> {
    let mut statement = connection
        .prepare(
            "SELECT p.pack_sha256, p.compressed_bytes FROM prepared_map_months AS p
             WHERE EXISTS (
                 SELECT 1 FROM pending_physical_v3_admissions AS h
                 WHERE h.vehicle_id = p.vehicle_id
                   AND h.receipt_id = p.input_receipt_id
                   AND h.serve_state = 'public_first'
             ) OR EXISTS (
                 SELECT 1 FROM retained_physical_v3_admissions AS r
                 WHERE r.vehicle_id = p.vehicle_id
                   AND r.receipt_id = p.input_receipt_id
                   AND r.expires_at_ms > ?1
             )",
        )
        .map_err(StoreError::Query)?;
    statement
        .query_map([expiry_cutoff_ms], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
        })
        .map_err(StoreError::Query)?
        .map(|row| {
            let (digest, bytes) = row.map_err(StoreError::Query)?;
            digest
                .parse::<Sha256Digest>()
                .map_err(|_| StoreError::LineageCatalogConflict)?;
            if !(1..=16 * 1024 * 1024).contains(&bytes) {
                return Err(StoreError::LineageCatalogConflict);
            }
            let path = format!("/v1/packs/sha256/{digest}.sqlite.zst");
            Ok((digest, path, bytes))
        })
        .collect()
}

fn retained_physical_v3_pack_rows(
    connection: &Connection,
    expiry_cutoff_ms: i64,
) -> Result<Vec<(String, String, i64)>, StoreError> {
    retained_physical_v3_rows_for(connection, expiry_cutoff_ms, None)
}

/// A single expired receipt goes through the same manifest and ordered
/// descriptor checks as the live reference set, even on a cleanup retry.
fn retained_physical_v3_rows_for(
    connection: &Connection,
    expiry_cutoff_ms: i64,
    receipt: Option<&str>,
) -> Result<Vec<(String, String, i64)>, StoreError> {
    let admissions = connection
        .prepare(
            "SELECT vehicle_id, snapshot_id, installation_id, account_id,
                    generation, selected_car_id, profile, head_sequence,
                    chunk_count, manifest_sha256, ordered_chunks_sha256,
                    receipt_id, retained_at_ms, expires_at_ms, manifest_json
               FROM retained_physical_v3_admissions
              WHERE expires_at_ms > ?1 AND (?2 IS NULL OR receipt_id = ?2)
              ORDER BY vehicle_id",
        )
        .map_err(StoreError::Query)?
        .query_map(params![expiry_cutoff_ms, receipt], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, i64>(4)?,
                row.get::<_, i64>(5)?,
                row.get::<_, String>(6)?,
                row.get::<_, i64>(7)?,
                row.get::<_, i64>(8)?,
                row.get::<_, String>(9)?,
                row.get::<_, String>(10)?,
                row.get::<_, String>(11)?,
                row.get::<_, i64>(12)?,
                row.get::<_, i64>(13)?,
                row.get::<_, Vec<u8>>(14)?,
            ))
        })
        .map_err(StoreError::Query)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(StoreError::Query)?;
    let mut rows = Vec::new();
    for (
        vehicle_id,
        snapshot_id,
        installation_id,
        account_id,
        generation,
        selected_car_id,
        profile,
        head_sequence,
        chunk_count,
        manifest_sha256,
        ordered_chunks_sha256,
        receipt_id,
        retained_at_ms,
        expires_at_ms,
        manifest_json,
    ) in admissions
    {
        let manifest: SyncManifest = serde_json::from_slice(&manifest_json)
            .map_err(StoreError::DeserializeManifest)?;
        validate_pending_physical_v3_manifest(&manifest)?;
        let computed = physical_v3_admission_from_manifest(&manifest, selected_car_id)?;
        if profile != HUB_SYNC_V1_1_3_PROFILE
            || vehicle_id != computed.vehicle_id.to_string()
            || snapshot_id != computed.snapshot_id.to_string()
            || installation_id != computed.installation_id.to_string()
            || account_id != computed.account_id.to_string()
            || u64::try_from(generation).ok() != Some(computed.manifest.generation)
            || u64::try_from(head_sequence).ok() != Some(computed.head_sequence)
            || u32::try_from(chunk_count).ok() != Some(computed.chunk_count)
            || manifest_sha256 != computed.manifest_sha256.to_string()
            || ordered_chunks_sha256 != computed.ordered_chunks_sha256.to_string()
            || receipt_id != computed.receipt_id
            || retained_at_ms < 0
            || expires_at_ms <= retained_at_ms
        {
            return Err(StoreError::PhysicalV3AdmissionConflict);
        }
        let stored = connection
            .prepare(
                "SELECT ordinal, sha256, relative_path,
                        compressed_bytes, uncompressed_bytes
                   FROM retained_physical_v3_packs
                  WHERE receipt_id = ?1 ORDER BY ordinal",
            )
            .map_err(StoreError::Query)?
            .query_map([receipt_id], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, i64>(3)?,
                    row.get::<_, i64>(4)?,
                ))
            })
            .map_err(StoreError::Query)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(StoreError::Query)?;
        if stored.len() != manifest.chunks.len() {
            return Err(StoreError::PhysicalV3AdmissionConflict);
        }
        for (stored, pack) in stored.into_iter().zip(&manifest.chunks) {
            let expected = (
                i64::from(pack.ordinal),
                pack.sha256.to_string(),
                pack.relative_path.clone(),
                i64::try_from(pack.compressed_bytes).map_err(|_| StoreError::PackSizeTooLarge)?,
                i64::try_from(pack.uncompressed_bytes)
                    .map_err(|_| StoreError::PackSizeTooLarge)?,
            );
            if stored != expected {
                return Err(StoreError::PhysicalV3AdmissionConflict);
            }
            rows.push((expected.1, expected.2, expected.3));
        }
    }
    Ok(rows)
}

fn pending_physical_v3_pack_rows(
    connection: &Connection,
) -> Result<Vec<(String, String, i64)>, StoreError> {
    let admissions = connection
        .prepare(
            "SELECT vehicle_id, snapshot_id, installation_id, account_id,
                    selected_car_id, profile,
                    head_sequence, chunk_count, manifest_sha256,
                    ordered_chunks_sha256, receipt_id, manifest_json
               FROM pending_physical_v3_admissions ORDER BY vehicle_id",
        )
        .map_err(StoreError::Query)?
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, i64>(4)?,
                row.get::<_, String>(5)?,
                row.get::<_, i64>(6)?,
                row.get::<_, i64>(7)?,
                row.get::<_, String>(8)?,
                row.get::<_, String>(9)?,
                row.get::<_, String>(10)?,
                row.get::<_, Vec<u8>>(11)?,
            ))
        })
        .map_err(StoreError::Query)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(StoreError::Query)?;
    let mut rows = Vec::new();
    for (
        vehicle_id,
        snapshot_id,
        installation_id,
        account_id,
        selected_car_id,
        profile,
        head_sequence,
        chunk_count,
        manifest_sha256,
        ordered_chunks_sha256,
        receipt_id,
        manifest_json,
    ) in admissions
    {
        let manifest: SyncManifest = serde_json::from_slice(&manifest_json)
            .map_err(StoreError::DeserializeManifest)?;
        validate_pending_physical_v3_manifest(&manifest)?;
        let computed = physical_v3_admission_from_manifest(&manifest, selected_car_id)?;
        if profile != HUB_SYNC_V1_1_3_PROFILE
            || vehicle_id != computed.vehicle_id.to_string()
            || snapshot_id != computed.snapshot_id.to_string()
            || installation_id != computed.installation_id.to_string()
            || account_id != computed.account_id.to_string()
            || u64::try_from(head_sequence).ok() != Some(computed.head_sequence)
            || u32::try_from(chunk_count).ok() != Some(computed.chunk_count)
            || manifest_sha256 != computed.manifest_sha256.to_string()
            || ordered_chunks_sha256 != computed.ordered_chunks_sha256.to_string()
            || receipt_id != computed.receipt_id
        {
            return Err(StoreError::PhysicalV3AdmissionConflict);
        }
        let stored = connection
            .prepare(
                "SELECT ordinal, sha256, relative_path,
                        compressed_bytes, uncompressed_bytes
                   FROM pending_physical_v3_packs
                  WHERE snapshot_id = ?1 ORDER BY ordinal",
            )
            .map_err(StoreError::Query)?
            .query_map([snapshot_id], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, i64>(3)?,
                    row.get::<_, i64>(4)?,
                ))
            })
            .map_err(StoreError::Query)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(StoreError::Query)?;
        if stored.len() != manifest.chunks.len() {
            return Err(StoreError::PhysicalV3AdmissionConflict);
        }
        for (stored, pack) in stored.into_iter().zip(&manifest.chunks) {
            let expected = (
                i64::from(pack.ordinal),
                pack.sha256.to_string(),
                pack.relative_path.clone(),
                i64::try_from(pack.compressed_bytes).map_err(|_| StoreError::PackSizeTooLarge)?,
                i64::try_from(pack.uncompressed_bytes)
                    .map_err(|_| StoreError::PackSizeTooLarge)?,
            );
            if stored != expected {
                return Err(StoreError::PhysicalV3AdmissionConflict);
            }
            rows.push((expected.1, expected.2, expected.3));
        }
    }
    Ok(rows)
}

#[cfg(test)]
thread_local! {
    static RETIRED_MANIFEST_DECODES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

fn decode_retired_manifest(
    vehicle_id: &str,
    head_digest: &str,
    manifest_json: &[u8],
) -> Result<LineageManifestV2, StoreError> {
    #[cfg(test)]
    RETIRED_MANIFEST_DECODES.set(RETIRED_MANIFEST_DECODES.get() + 1);
    let manifest: LineageManifestV2 =
        serde_json::from_slice(manifest_json).map_err(StoreError::DeserializeManifest)?;
    manifest
        .validate_with_limits(ProtocolLimits::default())
        .map_err(StoreError::Manifest)?;
    if vehicle_id != manifest.vehicle_id.to_string()
        || head_digest != manifest.head_digest.to_string()
    {
        return Err(StoreError::LineageCatalogConflict);
    }
    Ok(manifest)
}

fn validate_retired_lineage_pack_binding(
    vehicle_id: &str,
    head_digest: &str,
    manifest_json: &[u8],
    pack_digest: &str,
    relative_path: &str,
    compressed_bytes: i64,
) -> Result<(), StoreError> {
    let digest = pack_digest
        .parse::<Sha256Digest>()
        .map_err(|_| StoreError::LineageCatalogConflict)?;
    let manifest = decode_retired_manifest(vehicle_id, head_digest, manifest_json)?;
    let descriptor = manifest
        .base
        .packs
        .iter()
        .chain(manifest.deltas.iter().map(|delta| &delta.pack))
        .find(|pack| pack.sha256 == digest)
        .ok_or(StoreError::LineageCatalogConflict)?;
    validate_retired_pack_descriptor(descriptor, relative_path, compressed_bytes)
}

fn validate_retired_pack_descriptor(
    descriptor: &TransportPack,
    relative_path: &str,
    compressed_bytes: i64,
) -> Result<(), StoreError> {
    if relative_path != descriptor.relative_path
        || compressed_bytes
            != i64::try_from(descriptor.compressed_bytes)
                .map_err(|_| StoreError::PackSizeTooLarge)?
    {
        return Err(StoreError::LineageCatalogConflict);
    }
    Ok(())
}

fn outbound_request_clock_ms() -> Result<i64, StoreError> {
    let elapsed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(StoreError::OutboundRequestClock)?;
    i64::try_from(elapsed.as_millis()).map_err(|_| StoreError::OutboundRequestClockOverflow)
}

fn retired_lineage_clock_ms() -> Result<i64, StoreError> {
    let elapsed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(StoreError::RetiredLineageClock)?;
    i64::try_from(elapsed.as_millis()).map_err(|_| StoreError::RetiredLineageClockOverflow)
}

/// Delete the receipts that are past retention.
///
/// The receipts of the legacy credential unit's own completed refreshes that
/// lead from the last externally written pair to the stored pair are kept for
/// as long as that pair is stored (C5 section 3.3, the Owner-wire credential
/// identity). A binding is deleted with its receipt (`ON DELETE CASCADE`), and
/// the identity is read by following the completed bindings back from the
/// stored generation to the generation no binding produced, so a binding
/// pruned from the middle of that chain would make the identity jump to the
/// refresh that followed it, and C3's configuration fingerprint would change
/// about four times a day without the owner doing anything. Only the chain
/// behind the stored pair is held: once an external write stores another pair
/// the old chain is unreachable and expires with the rest. The chain grows by
/// one receipt for each refresh of the stored pair (about four a day for
/// Tesla's token lifetime), so it takes decades to use the shared budget.
fn prune_expired_outbound_request_receipts(
    transaction: &Transaction<'_>,
) -> Result<(), StoreError> {
    let cutoff_ms = outbound_request_clock_ms()?.saturating_sub(OUTBOUND_REQUEST_RETENTION_MS);
    transaction
        .execute(
            &format!(
                concat!(
                    "DELETE FROM outbound_request_receipts
              WHERE outcome <> 'started'
                AND completed_at_ms < ?1
                AND id NOT IN (
",
                    "{}",
                    "
                )"
                ),
                "WITH RECURSIVE credential_chain(slot, generation) AS (
                    SELECT slot, generation FROM credential_pairs
                     WHERE account_id = 1 AND slot = 'owner_api'
                    UNION
                    SELECT a.slot, a.input_generation
                      FROM credential_refresh_attempts a
                      JOIN credential_chain c
                        ON c.slot = a.slot AND c.generation = a.output_generation
                      JOIN outbound_request_receipts r ON r.id = a.receipt_id
                     WHERE a.slot = 'owner_api' AND r.outcome = 'success'
                )
                SELECT a.receipt_id FROM credential_refresh_attempts a
                  JOIN credential_chain c
                    ON c.slot = a.slot AND c.generation = a.output_generation
                  JOIN outbound_request_receipts r ON r.id = a.receipt_id
                 WHERE a.slot = 'owner_api' AND r.outcome = 'success'"
            ),
            params![cutoff_ms],
        )
        .map_err(StoreError::OutboundRequestReceipt)?;
    Ok(())
}

fn ensure_outbound_request_capacity(transaction: &Transaction<'_>) -> Result<(), StoreError> {
    prune_expired_outbound_request_receipts(transaction)?;
    let count = outbound_request_capacity_consumers(transaction)?;
    if count >= MAX_OUTBOUND_REQUEST_RECEIPTS {
        return Err(StoreError::OutboundRequestAuditCapacityExhausted);
    }
    Ok(())
}

/// Every receipt consumes the same bounded audit budget.
fn outbound_request_capacity_consumers(transaction: &Transaction<'_>) -> Result<i64, StoreError> {
    transaction
        .query_row(
            "SELECT COUNT(*) FROM outbound_request_receipts",
            [],
            |row| row.get(0),
        )
        .map_err(StoreError::OutboundRequestReceipt)
}

fn prune_expired_stream_session_receipts(transaction: &Transaction<'_>) -> Result<(), StoreError> {
    let cutoff_ms = outbound_request_clock_ms()?.saturating_sub(OUTBOUND_REQUEST_RETENTION_MS);
    transaction
        .execute(
            "DELETE FROM stream_session_receipts
             WHERE outcome <> 'started' AND completed_at_ms < ?1",
            params![cutoff_ms],
        )
        .map_err(StoreError::StreamSessionReceipt)?;
    Ok(())
}

fn ensure_stream_session_capacity(transaction: &Transaction<'_>) -> Result<(), StoreError> {
    prune_expired_stream_session_receipts(transaction)?;
    let count: i64 = transaction
        .query_row("SELECT COUNT(*) FROM stream_session_receipts", [], |row| {
            row.get(0)
        })
        .map_err(StoreError::StreamSessionReceipt)?;
    if count >= MAX_OUTBOUND_REQUEST_RECEIPTS {
        return Err(StoreError::StreamSessionAuditCapacityExhausted);
    }
    Ok(())
}

fn cleanup_abandoned_import_generations(connection: &Connection) -> Result<(), StoreError> {
    connection
        .execute("DELETE FROM import_generations", [])
        .map_err(StoreError::ImportGeneration)?;
    // Their uncaptured-import markers (issue #60) go with them.
    connection
        .execute(
            "DELETE FROM hub_metadata WHERE key LIKE 'import_publication_uncaptured:%'",
            [],
        )
        .map_err(StoreError::ImportGeneration)?;
    Ok(())
}

fn require_positive_db(value: i64, field: &'static str) -> Result<(), StoreError> {
    if value <= 0 {
        Err(StoreError::InvalidLifecycleCarId)
    } else {
        let _ = field;
        Ok(())
    }
}
