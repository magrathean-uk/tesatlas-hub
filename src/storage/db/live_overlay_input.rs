// SPDX-License-Identifier: AGPL-3.0-only

// The read model's sessions the live overlay publishes. The incremental view
// path records which source drives and charges it wrote since the last full
// import; this reads exactly those rows back, as the JSON the read model
// holds, so the overlay never scans the read model.

/// The sessions of the current history view, as stored.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct OverlaySessions {
    /// The vehicle's selected car.
    pub(crate) car_id: i64,
    /// Every drive and charge ID the view lists, ascending.
    pub(crate) drive_ids: Vec<i64>,
    pub(crate) charge_ids: Vec<i64>,
    /// (drive ID, `ProjectionDrive` JSON) of those that are in the read model.
    pub(crate) drives: Vec<(i64, String)>,
    /// (charge ID, `ProjectionCharge` JSON).
    pub(crate) charges: Vec<(i64, String)>,
    /// (charge ID, sample ID, `ProjectionChargeSample` JSON).
    pub(crate) charge_samples: Vec<(i64, i64, String)>,
    /// (drive ID, stamp of the stored route) of the listed drives that have a
    /// route. The stamp changes whenever the refresh rewrites the route (an
    /// elevation back-fill, an edited position), so the overlay re-reads only
    /// the routes that changed.
    pub(crate) drive_routes: Vec<(i64, u64)>,
    /// What the view path changed since the last full import, as opposed to
    /// what it only re-read (see `HistoryRefreshView::changed`): drives and
    /// charges whose rows it wrote, and those it removed. A record of an
    /// earlier build lists every ID as changed.
    pub(crate) changed_drive_ids: Vec<i64>,
    pub(crate) changed_charge_ids: Vec<i64>,
    pub(crate) removed_drive_ids: Vec<i64>,
    pub(crate) removed_charge_ids: Vec<i64>,
}

/// A stamp of a stored route: equal stamps mean equal stored bytes.
fn drive_route_stamp(position_count: i64, json_bytes: i64, blob: &[u8]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    (position_count, json_bytes, blob).hash(&mut hasher);
    hasher.finish()
}

impl HubStore {
    /// The sessions the view lists, or `None` when there is no current view
    /// (nothing is ahead of the last full import). One read transaction.
    pub(crate) fn live_overlay_sessions(&self, vehicle_id: Uuid) -> Result<Option<OverlaySessions>, StoreError> {
        let mut connection = self.open_read_only_connection()?;
        let transaction = connection.transaction().map_err(StoreError::Begin)?;
        let vehicle_key = vehicle_id.to_string();
        let Some((binding, _)) = history_refresh_checkpoint_in(&transaction, vehicle_id)? else {
            return Ok(None);
        };
        let Some(view) = current_history_refresh_view_in(&transaction, &vehicle_key)?
            .filter(|view| !view.superseded && view.binding == binding)
        else {
            return Ok(None);
        };
        let changed = view.changed.clone().unwrap_or_else(|| HistoryViewChanged {
            drives: view.drives.clone(),
            charges: view.charges.clone(),
            ..HistoryViewChanged::default()
        });
        let mut sessions = OverlaySessions {
            car_id: binding.selected_car_id,
            drive_ids: view.drives.clone(),
            charge_ids: view.charges.clone(),
            changed_drive_ids: changed.drives,
            changed_charge_ids: changed.charges,
            removed_drive_ids: changed.removed_drives,
            removed_charge_ids: changed.removed_charges,
            ..OverlaySessions::default()
        };
        sessions.drive_ids.sort_unstable();
        sessions.drive_ids.dedup();
        sessions.charge_ids.sort_unstable();
        sessions.charge_ids.dedup();
        {
            let mut drive = transaction
                .prepare_cached("SELECT drive_json FROM materialised_drives WHERE vehicle_id = ?1 AND drive_id = ?2")
                .map_err(StoreError::Query)?;
            let mut route = transaction
                .prepare_cached(
                    "SELECT position_count, json_bytes, positions FROM drive_route_positions
                      WHERE vehicle_id = ?1 AND drive_id = ?2",
                )
                .map_err(StoreError::Query)?;
            for id in &sessions.drive_ids {
                if let Some(json) = drive
                    .query_row(params![vehicle_key.as_str(), id], |row| row.get::<_, String>(0))
                    .optional()
                    .map_err(StoreError::Query)?
                {
                    sessions.drives.push((*id, json));
                    if let Some(stamp) = route
                        .query_row(params![vehicle_key.as_str(), id], |row| {
                            Ok(drive_route_stamp(row.get(0)?, row.get(1)?, &row.get::<_, Vec<u8>>(2)?))
                        })
                        .optional()
                        .map_err(StoreError::Query)?
                    {
                        sessions.drive_routes.push((*id, stamp));
                    }
                }
            }
            let mut charge = transaction
                .prepare_cached("SELECT charge_json FROM materialised_charges WHERE vehicle_id = ?1 AND charge_id = ?2")
                .map_err(StoreError::Query)?;
            let mut samples = transaction
                .prepare_cached(
                    "SELECT sample_id, sample_json FROM materialised_charge_samples
                      WHERE vehicle_id = ?1 AND charge_id = ?2 ORDER BY sample_id",
                )
                .map_err(StoreError::Query)?;
            for id in &sessions.charge_ids {
                let Some(json) = charge
                    .query_row(params![vehicle_key.as_str(), id], |row| row.get::<_, String>(0))
                    .optional()
                    .map_err(StoreError::Query)?
                else {
                    continue;
                };
                sessions.charges.push((*id, json));
                let rows = samples
                    .query_map(params![vehicle_key.as_str(), id], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?)))
                    .map_err(StoreError::Query)?;
                for row in rows {
                    let (sample_id, json) = row.map_err(StoreError::Query)?;
                    sessions.charge_samples.push((*id, sample_id, json));
                }
            }
        }
        Ok(Some(sessions))
    }

}

/// The all-history commitment each physical head was published with, when a
/// 1.4 changed set published it: the `target_raw_sha256` that receipt signed,
/// which a client that reached the head through it holds. Written in the
/// transaction that publishes the head, so it outlives the transition, which
/// expires with its base (review H-8). Rows of heads that are neither pending
/// nor retained are pruned when the vehicle's next head is published.
const PHYSICAL_V3_HEAD_COMMITMENTS_SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS physical_v3_head_commitments (
    receipt_id TEXT PRIMARY KEY NOT NULL CHECK(length(receipt_id) = 68),
    vehicle_id TEXT NOT NULL CHECK(length(vehicle_id) = 36),
    target_raw_sha256 TEXT NOT NULL
        CHECK(length(target_raw_sha256) = 64 AND target_raw_sha256 NOT GLOB '*[^0-9a-f]*')
) STRICT, WITHOUT ROWID;";

/// Heads published before the table existed: the commitment of every head
/// whose transition is still stored.
const PHYSICAL_V3_HEAD_COMMITMENTS_BACKFILL: &str = "
INSERT OR IGNORE INTO physical_v3_head_commitments(receipt_id, vehicle_id, target_raw_sha256)
SELECT target_receipt_id, vehicle_id, digest FROM (
    SELECT target_receipt_id, vehicle_id,
           json_extract(CAST(receipt_json AS TEXT), '$.target_raw_sha256') AS digest
      FROM physical_v3_delta_transitions
     WHERE json_valid(CAST(receipt_json AS TEXT))
)
WHERE typeof(digest) = 'text' AND length(digest) = 64 AND digest NOT GLOB '*[^0-9a-f]*'
  AND length(target_receipt_id) = 68 AND length(vehicle_id) = 36;";

fn physical_v3_head_commitments_present(connection: &Connection) -> Result<bool, StoreError> {
    connection
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_schema
             WHERE type = 'table' AND name = 'physical_v3_head_commitments')",
            [],
            |row| row.get(0),
        )
        .map_err(StoreError::Migrate)
}

fn physical_v3_head_commitments_table(connection: &Connection) -> Result<(), StoreError> {
    if physical_v3_head_commitments_present(connection)? {
        return Ok(());
    }
    let transaction = Transaction::new_unchecked(connection, TransactionBehavior::Immediate)
        .map_err(StoreError::Migrate)?;
    admit_writable_catalogue(&transaction)?;
    if schema_version(&transaction)? == SCHEMA_VERSION && !physical_v3_head_commitments_present(&transaction)? {
        transaction
            .execute_batch(PHYSICAL_V3_HEAD_COMMITMENTS_SCHEMA)
            .map_err(StoreError::Migrate)?;
        transaction
            .execute_batch(PHYSICAL_V3_HEAD_COMMITMENTS_BACKFILL)
            .map_err(StoreError::Migrate)?;
    }
    transaction.commit().map_err(StoreError::Migrate)
}

/// Prunes the vehicle's rows of heads the catalogue no longer holds.
fn prune_physical_v3_head_commitments(transaction: &Transaction<'_>, vehicle_key: &str) -> Result<(), StoreError> {
    transaction
        .execute(
            "DELETE FROM physical_v3_head_commitments
              WHERE vehicle_id = ?1
                AND receipt_id NOT IN (SELECT receipt_id FROM pending_physical_v3_admissions)
                AND receipt_id NOT IN (SELECT receipt_id FROM retained_physical_v3_admissions)",
            params![vehicle_key],
        )
        .map_err(StoreError::PublishManifest)?;
    Ok(())
}

/// Records, in the transaction that admits `admission`, the commitment of a
/// head no changed set publishes (a first head, a complete replacement): the
/// digest over its ordered chunk digests, as no client holds another. A
/// changed set that publishes the head replaces it, in the same transaction,
/// with the commitment it signed. So every head this build admits has a row,
/// and a head without one was admitted by an earlier build (review H-8).
fn record_physical_v3_admitted_head_commitment(
    transaction: &Transaction<'_>,
    admission: &PendingPhysicalV3Admission,
) -> Result<(), StoreError> {
    let vehicle_key = admission.vehicle_id.to_string();
    prune_physical_v3_head_commitments(transaction, &vehicle_key)?;
    transaction
        .execute(
            "INSERT OR IGNORE INTO physical_v3_head_commitments(receipt_id, vehicle_id, target_raw_sha256)
             VALUES (?1, ?2, ?3)",
            params![admission.receipt_id, vehicle_key, admission.ordered_chunks_sha256.to_string()],
        )
        .map_err(StoreError::PublishManifest)?;
    Ok(())
}

/// Records, in the transaction that publishes `target` through a 1.4 changed
/// set, the commitment that changed set signed, and prunes the vehicle's rows
/// of heads the catalogue no longer holds.
fn record_physical_v3_head_commitment(
    transaction: &Transaction<'_>,
    target: &PendingPhysicalV3Admission,
    receipt: &serde_json::Value,
) -> Result<(), StoreError> {
    let digest = receipt
        .get("target_raw_sha256")
        .and_then(serde_json::Value::as_str)
        .filter(|digest| digest.len() == 64 && digest.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')));
    let vehicle_key = target.vehicle_id.to_string();
    prune_physical_v3_head_commitments(transaction, &vehicle_key)?;
    // A receipt without a well-formed commitment gave no client one to hold.
    let Some(digest) = digest else { return Ok(()) };
    transaction
        .execute(
            "INSERT OR REPLACE INTO physical_v3_head_commitments(receipt_id, vehicle_id, target_raw_sha256)
             VALUES (?1, ?2, ?3)",
            params![target.receipt_id, vehicle_key, digest],
        )
        .map_err(StoreError::PublishManifest)?;
    Ok(())
}

impl HubStore {
    /// The `target_raw_sha256` the 1.4 changed set that published
    /// `receipt_id` signed: the commitment a client that reached the head
    /// through it holds. Recorded when the head was published, so it is still
    /// known after the transition expires; a head no changed set published
    /// has its ordered-chunk digest. `None` for a head an earlier build
    /// admitted whose transition was gone before this record existed.
    pub(crate) fn physical_v3_published_target_raw_sha256(
        &self,
        vehicle_id: Uuid,
        receipt_id: &str,
    ) -> Result<Option<String>, StoreError> {
        self.open_read_only_connection()?
            .query_row(
                "SELECT target_raw_sha256 FROM physical_v3_head_commitments
                  WHERE receipt_id = ?1 AND vehicle_id = ?2",
                rusqlite::params![receipt_id, vehicle_id.to_string()],
                |row| row.get(0),
            )
            .optional()
            .map_err(StoreError::Query)
    }
}
