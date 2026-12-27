// SPDX-License-Identifier: AGPL-3.0-only

//! The directed changed-set builder. It reads only the live store: no scan of
//! either head, no comparison of two packs. Every pending live row is a
//! changed row; its roots are closed over their own children; the head's
//! context rows ride along. The output is a `teslatlas-physical-v3-delta-v1`
//! pack set and a signed receipt whose base and target are the one head and
//! which advances `live_sequence` by one.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{self, Read},
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
};

use rusqlite::{Connection, params, params_from_iter, types::Value};
use serde_json::json;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use super::{
    row::{DELTA_SQL, LiveRow, LiveValue, static_table},
    store::{
        LiveHeadIdentity, LiveHeadState, LiveStore, LiveStoreError, RotationReason, RotationRoot, StoredRow, children_of, head_of,
        stored_row,
    },
};
use crate::{
    hub_pack::{
        PHYSICAL_DELTA_TEMP_RANDOM_BYTES, PHYSICAL_TABLES_2_2, ProjectionBinding, available_bytes,
        ensure_private_staging_directory,
    },
    manifest_signing::ManifestSigning,
    platform::private_directory::create_directory_all_durably,
    protocol::{CursorKey, Sha256Digest},
};

const FORMAT: &str = "teslatlas-physical-v3-delta-v1"; // rename:keep - frozen Hub format
const MAX_DECODED: u64 = 256 * 1024 * 1024;
const MAX_COMPRESSED: u64 = 16 * 1024 * 1024;
const MAX_PACKS: usize = 64;
const MAX_ROOTS: usize = 10_000;
const MAX_ROWS: usize = 2_000_000;
const MAX_MONTHS: usize = 120;

/// How much one live step may carry. Past a limit the publication is split
/// into consecutive steps, each closed over its own roots.
#[derive(Debug, Clone, Copy)]
pub(crate) struct LiveStepLimits {
    pub max_roots: usize,
    pub max_rows: usize,
    /// Decoded bytes at which a pack is closed and the next one started.
    pub chunk_target_decoded: u64,
}

impl Default for LiveStepLimits {
    fn default() -> Self {
        Self { max_roots: 200, max_rows: 200_000, chunk_target_decoded: 16 * 1024 * 1024 }
    }
}

pub(crate) struct StepContext<'a> {
    pub binding: &'a ProjectionBinding,
    pub cursor_key: &'a CursorKey,
    pub packs_dir: &'a Path,
    pub minimum_free_bytes: u64,
    pub limits: LiveStepLimits,
}

#[derive(Debug, Clone)]
pub(crate) struct StepPack {
    pub ordinal: u32,
    pub sha256: Sha256Digest,
    pub compressed_bytes: u64,
    pub uncompressed_bytes: u64,
    pub path: PathBuf,
    created: bool,
}

/// One built live step. Dropping it before `commit_step` removes the packs it
/// created; building the same step again yields the same bytes.
pub(crate) struct PreparedLiveStep {
    pub vehicle_id: Uuid,
    pub head: LiveHeadIdentity,
    pub from_live: u64,
    pub to_live: u64,
    pub from_revision: i64,
    pub to_revision: i64,
    pub receipt_json: Vec<u8>,
    pub packs: Vec<StepPack>,
    #[cfg(test)]
    pub impacted_roots: u64,
    pub total_compressed_bytes: u64,
    mark: Vec<(&'static str, i64)>,
    cleanup: bool,
}

impl PreparedLiveStep {
    fn retain(&mut self) {
        self.cleanup = false;
    }
}

impl Drop for PreparedLiveStep {
    fn drop(&mut self) {
        if self.cleanup {
            for pack in &self.packs {
                if pack.created {
                    crate::physical_publication::cleanup_unpublished_builder_pack(&pack.path, pack.sha256);
                }
            }
        }
    }
}

/// The physical table of a step's root kind.
fn root_table(kind: &str) -> &'static str {
    if kind == "drive" { "drives" } else { "charging_processes" }
}

pub(crate) enum PrepareOutcome {
    Nothing,
    Step(Box<PreparedLiveStep>),
    /// The overlay folds the live rows whatever the reason; tests check it.
    NeedsRotation(#[allow(dead_code)] RotationReason),
}

type Key = (&'static str, i64);

struct Unit {
    revision: i64,
    /// Rows of the unit's closure with whether each is pending.
    rows: Vec<(LiveRow, bool)>,
    /// (root type, id, base state, child count) of a drive or charge root.
    root: Option<(&'static str, i64, &'static str, i64)>,
}

fn is_pending(stored: &StoredRow) -> bool {
    stored.origin == 1 && stored.published_step.is_none()
}

impl LiveStore {
    fn pending_rows(&self, vehicle_id: Uuid) -> Result<Vec<StoredRow>, LiveStoreError> {
        let mut statement = self.connection.prepare(
            "SELECT table_name, row_id, row_blob, origin, published_step, live_revision, ever_published FROM live_rows
             WHERE vehicle_id = ?1 AND origin = 1 AND published_step IS NULL
             ORDER BY live_revision, table_name, row_id",
        )?;
        let mut rows = statement.query(params![vehicle_id.to_string()])?;
        let mut out = Vec::new();
        while let Some(row) = rows.next()? {
            let table: String = row.get(0)?;
            let table = static_table(&table).ok_or(LiveStoreError::Value("unknown physical table"))?;
            out.push(StoredRow {
                row: LiveRow::decode(table, row.get(1)?, &row.get::<_, Vec<u8>>(2)?)?,
                origin: row.get(3)?,
                published_step: row.get(4)?,
                live_revision: row.get(5)?,
                ever_published: row.get(6)?,
            });
        }
        Ok(out)
    }

    fn table_rows(&self, vehicle_id: Uuid, table: &'static str) -> Result<Vec<StoredRow>, LiveStoreError> {
        let mut statement = self.connection.prepare(
            "SELECT row_id, row_blob, origin, published_step, live_revision, ever_published FROM live_rows
             WHERE vehicle_id = ?1 AND table_name = ?2 ORDER BY row_id",
        )?;
        let mut rows = statement.query(params![vehicle_id.to_string(), table])?;
        let mut out = Vec::new();
        while let Some(row) = rows.next()? {
            out.push(StoredRow {
                row: LiveRow::decode(table, row.get(0)?, &row.get::<_, Vec<u8>>(1)?)?,
                origin: row.get(2)?,
                published_step: row.get(3)?,
                live_revision: row.get(4)?,
                ever_published: row.get(5)?,
            });
        }
        Ok(out)
    }

    fn reference(&self, vehicle_id: Uuid, table: &'static str, id: Option<i64>) -> Result<Option<(LiveRow, bool)>, LiveStoreError> {
        let Some(id) = id else { return Ok(None) };
        Ok(stored_row(&self.connection, vehicle_id, table, id)?.map(|stored| {
            let pending = is_pending(&stored);
            (stored.row, pending)
        }))
    }

    /// Builds the next live step from the pending rows, or says why it
    /// cannot. Writes only the content-addressed packs, and the rotation
    /// request when the answer is `NeedsRotation`.
    pub(crate) fn prepare_step(&self, vehicle_id: Uuid, context: &StepContext<'_>) -> Result<PrepareOutcome, LiveStoreError> {
        self.prepare_step_inner(vehicle_id, context)
    }

    /// Records the rotation and answers it.
    fn needs_rotation(
        &self,
        vehicle_id: Uuid,
        reason: RotationReason,
        roots: &[RotationRoot],
    ) -> Result<PrepareOutcome, LiveStoreError> {
        self.request_rotation_for(vehicle_id, reason, roots)?;
        Ok(PrepareOutcome::NeedsRotation(reason))
    }

    fn prepare_step_inner(&self, vehicle_id: Uuid, context: &StepContext<'_>) -> Result<PrepareOutcome, LiveStoreError> {
        let head = head_of(&self.connection, vehicle_id)?.ok_or(LiveStoreError::NoHead)?;
        let pending = self.pending_rows(vehicle_id)?;
        if pending.is_empty() {
            return Ok(PrepareOutcome::Nothing);
        }
        let mut drive_roots = BTreeSet::new();
        let mut charge_roots = BTreeSet::new();
        for stored in &pending {
            match stored.row.table {
                "drives" => {
                    drive_roots.insert(stored.row.id);
                }
                "positions" => {
                    if let Some(drive_id) = stored.row.int("drive_id") {
                        drive_roots.insert(drive_id);
                    }
                }
                "charging_processes" => {
                    charge_roots.insert(stored.row.id);
                }
                "charges" => {
                    if let Some(id) = stored.row.int("charging_process_id") {
                        charge_roots.insert(id);
                    }
                }
                _ => {}
            }
        }
        let mut units: Vec<Unit> = Vec::new();
        let mut consumed: BTreeSet<Key> = BTreeSet::new();
        let revisions: BTreeMap<Key, i64> =
            pending.iter().map(|stored| ((stored.row.table, stored.row.id), stored.live_revision)).collect();
        for id in &drive_roots {
            let Some(root) = stored_row(&self.connection, vehicle_id, "drives", *id)? else {
                return self.needs_rotation(vehicle_id, RotationReason::OrphanChild, &[("drives", *id)]);
            };
            let children = children_of(&self.connection, vehicle_id, "positions", *id)?;
            let mut rows = vec![(root.row.clone(), is_pending(&root))];
            let base = if root.ever_published == 1 { "closed" } else { "absent" };
            let child_count = children.len() as i64;
            for child in children {
                let pending = is_pending(&child);
                rows.push((child.row, pending));
            }
            for (table, column) in [
                ("addresses", "start_address_id"),
                ("addresses", "end_address_id"),
                ("geofences", "start_geofence_id"),
                ("geofences", "end_geofence_id"),
            ] {
                if let Some(found) = self.reference(vehicle_id, table, root.row.int(column))? {
                    rows.push(found);
                }
            }
            units.push(unit_of(rows, Some(("drive", *id, base, child_count)), &mut consumed, &revisions));
        }
        for id in &charge_roots {
            let Some(root) = stored_row(&self.connection, vehicle_id, "charging_processes", *id)? else {
                return self.needs_rotation(vehicle_id, RotationReason::OrphanChild, &[("charging_processes", *id)]);
            };
            let children = children_of(&self.connection, vehicle_id, "charges", *id)?;
            let mut rows = vec![(root.row.clone(), is_pending(&root))];
            let base = if root.ever_published == 1 { "closed" } else { "absent" };
            let child_count = children.len() as i64;
            for child in children {
                let pending = is_pending(&child);
                rows.push((child.row, pending));
            }
            for (table, column) in [("positions", "position_id"), ("addresses", "address_id"), ("geofences", "geofence_id")] {
                if let Some(found) = self.reference(vehicle_id, table, root.row.int(column))? {
                    rows.push(found);
                }
            }
            units.push(unit_of(rows, Some(("charge", *id, base, child_count)), &mut consumed, &revisions));
        }
        for stored in &pending {
            let key = (stored.row.table, stored.row.id);
            if consumed.contains(&key) {
                continue;
            }
            units.push(Unit { revision: stored.live_revision, rows: vec![(stored.row.clone(), true)], root: None });
        }
        units.sort_by_key(|unit| {
            (unit.revision, unit.root.map_or(("", 0), |root| (root.0, root.1)), unit.rows.first().map_or(("", 0), |row| (row.0.table, row.0.id)))
        });

        // Greedy prefix: a root is never split across steps.
        let limits = context.limits;
        let (mut selected, mut rows_total, mut roots_total) = (Vec::new(), 0_usize, 0_usize);
        for unit in units {
            let size = unit.rows.len();
            if size > limits.max_rows.min(MAX_ROWS) {
                let root: Vec<RotationRoot> = unit.root.map(|(kind, id, _, _)| (root_table(kind), id)).into_iter().collect();
                return self.needs_rotation(vehicle_id, RotationReason::RootTooLarge, &root);
            }
            let is_root = usize::from(unit.root.is_some());
            if !selected.is_empty() && (rows_total + size > limits.max_rows || roots_total + is_root > limits.max_roots.min(MAX_ROOTS)) {
                break;
            }
            rows_total += size;
            roots_total += is_root;
            selected.push(unit);
        }

        // The rows of the step, with their roles.
        let mut rows: BTreeMap<Key, (LiveRow, bool)> = BTreeMap::new();
        let mut roots: BTreeSet<(&'static str, i64, &'static str, i64)> = BTreeSet::new();
        let mut children_of_roots: BTreeSet<(&'static str, i64)> = BTreeSet::new();
        for unit in &selected {
            if let Some(root) = unit.root {
                roots.insert(root);
            }
            for (row, pending) in &unit.rows {
                let entry = rows.entry((row.table, row.id)).or_insert_with(|| (row.clone(), false));
                entry.1 |= *pending;
            }
        }
        for root in &roots {
            let (child_table, column, projected_root, projected_child) = if root.0 == "drive" {
                ("positions", "drive_id", "drives", "positions")
            } else {
                ("charges", "charging_process_id", "charges", "charge_samples")
            };
            children_of_roots.insert((projected_root, root.1));
            for ((table, id), (row, _)) in &rows {
                if *table == child_table && row.int(column) == Some(root.1) {
                    children_of_roots.insert((projected_child, *id));
                }
            }
        }
        // Head context: every step carries the global settings, the car and
        // its settings; the latest update when the car is affected.
        for table in ["global_settings", "cars", "car_settings"] {
            for stored in self.table_rows(vehicle_id, table)? {
                let pending = is_pending(&stored);
                let entry = rows.entry((stored.row.table, stored.row.id)).or_insert_with(|| (stored.row.clone(), false));
                entry.1 |= pending;
            }
        }
        let cars_affected = rows.iter().any(|((table, _), (_, changed))| *changed && matches!(*table, "cars" | "car_settings" | "updates"));
        if cars_affected {
            let latest = self
                .table_rows(vehicle_id, "updates")?
                .into_iter()
                .max_by_key(|stored| (stored.row.int("start_date_pg_us").unwrap_or(i64::MIN), stored.row.id));
            if let Some(stored) = latest {
                let pending = is_pending(&stored);
                let entry = rows.entry((stored.row.table, stored.row.id)).or_insert_with(|| (stored.row.clone(), false));
                entry.1 |= pending;
            }
        }
        if rows.len() > MAX_ROWS {
            let roots: Vec<RotationRoot> = roots.iter().map(|(kind, id, _, _)| (root_table(kind), *id)).collect();
            return self.needs_rotation(vehicle_id, RotationReason::RootTooLarge, &roots);
        }

        // Affected projected ids (all "recompute": a live step never deletes).
        let mut affected: BTreeSet<(&'static str, i64)> = children_of_roots;
        let projected = |table: &str| match table {
            "cars" => Some("cars"),
            "car_settings" => Some("car_settings"),
            "drives" => Some("drives"),
            "positions" => Some("positions"),
            "charging_processes" => Some("charges"),
            "charges" => Some("charge_samples"),
            "states" => Some("car_states"),
            "updates" => Some("car_updates"),
            _ => None,
        };
        let (mut car_dirty, mut settings_dirty) = (false, false);
        for ((table, id), (_, changed)) in &rows {
            if !*changed {
                continue;
            }
            if let Some(name) = projected(table) {
                affected.insert((name, *id));
            }
            car_dirty |= matches!(*table, "cars" | "car_settings" | "updates");
            settings_dirty |= matches!(*table, "cars" | "car_settings");
        }
        if car_dirty {
            affected.insert(("cars", context.binding.selected_car_id));
        }
        if settings_dirty {
            affected.insert(("car_settings", context.binding.selected_car_id));
        }
        let months = months_of(&rows, &affected)?;
        let mut affected_hash = Sha256::new();
        for (table, id) in &affected {
            affected_hash.update(format!("{table}\t{id}\trecompute\n").as_bytes());
        }
        let mut root_hash = Sha256::new();
        for (kind, id, base, children) in &roots {
            root_hash.update(format!("{kind}\t{id}\t{base}\tclosed\t{children}\n").as_bytes());
        }

        let metadata = metadata_of(&head.identity, context.binding);
        let staging = context.packs_dir.join(".staging");
        ensure_private_staging_directory(&staging).map_err(|error| LiveStoreError::Pack(error.to_string()))?;
        let mut writer = PackWriter::new(context, &staging, &metadata)?;
        for (table, id) in &affected {
            writer.evidence(|c| c.execute("INSERT INTO affected_projected_ids VALUES (?1, ?2, 'recompute')", params![table, id]))?;
        }
        for (kind, id, base, children) in &roots {
            writer.evidence(|c| {
                c.execute("INSERT INTO impacted_roots VALUES (?1, ?2, ?3, 'closed', ?4)", params![kind, id, base, children])
            })?;
        }
        let mut marked = Vec::new();
        let (mut from_revision, mut to_revision) = (i64::MAX, 0_i64);
        let mut total_rows = 0_u64;
        for table in PHYSICAL_TABLES_2_2 {
            for ((row_table, id), (row, changed)) in rows.iter().filter(|((row_table, _), _)| *row_table == table) {
                let _ = (row_table, id);
                writer.row(row, *changed)?;
                total_rows += 1;
                if *changed {
                    marked.push((row.table, row.id));
                }
            }
        }
        for stored in &pending {
            if rows.get(&(stored.row.table, stored.row.id)).is_some_and(|(_, changed)| *changed) {
                from_revision = from_revision.min(stored.live_revision);
                to_revision = to_revision.max(stored.live_revision);
            }
        }
        let packs = writer.finish(context)?;
        let total_compressed: u64 = packs.0.iter().map(|pack| pack.compressed_bytes).sum();
        let total_decoded: u64 = packs.0.iter().map(|pack| pack.uncompressed_bytes).sum();
        let chunks: Vec<_> = packs
            .0
            .iter()
            .map(|pack| {
                json!({"chunk_index": pack.ordinal, "pack": {
                    "object_name": format!("{}.sqlite.zst", pack.sha256),
                    "sha256": pack.sha256.to_string(),
                    "compressed_bytes": pack.compressed_bytes,
                }})
            })
            .collect();
        let checkpoint = json!({
            "manifest_id": head.identity.manifest_id,
            "receipt_id": head.identity.receipt_id,
            "manifest_sha256": head.identity.manifest_sha256,
            "sequence": head.identity.sequence,
            "schema_version": "2.2",
        });
        let (from_live, to_live) = (head.live_position, head.live_position + 1);
        let receipt = json!({
            "kind": "physical_changed_set",
            "payload_format": FORMAT,
            "vehicle_id": context.binding.vehicle_id,
            "source": {
                "installation_id": context.binding.installation_id,
                "account_id": context.binding.account_id,
                "vehicle_id": context.binding.vehicle_id,
                "generation": context.binding.generation,
                "selected_car_id": context.binding.selected_car_id,
            },
            "base": checkpoint,
            "target": checkpoint,
            "target_raw_sha256": head.identity.target_raw_sha256,
            "chunks": chunks,
            "total_compressed_bytes": total_compressed,
            "total_uncompressed_bytes": total_decoded,
            "total_rows": total_rows,
            "affected_projected_ids_sha256": hex::encode(affected_hash.finalize()),
            "affected_projected_ids_count": affected.len(),
            "impacted_roots_sha256": hex::encode(root_hash.finalize()),
            "impacted_roots_count": roots.len(),
            "affected_months": months,
            "live_sequence": to_live,
            "from_live_sequence": from_live,
            "to_live_sequence": to_live,
        });
        let receipt_json = ManifestSigning::from_cursor_key(context.cursor_key)
            .signed_control_document(&receipt)
            .map_err(LiveStoreError::Json)?;
        Ok(PrepareOutcome::Step(Box::new(PreparedLiveStep {
            vehicle_id,
            head: head.identity,
            from_live,
            to_live,
            from_revision: if from_revision == i64::MAX { 0 } else { from_revision },
            to_revision,
            receipt_json,
            packs: packs.into_packs(),
            #[cfg(test)]
            impacted_roots: roots.len() as u64,
            total_compressed_bytes: total_compressed,
            mark: marked,
            cleanup: true,
        })))
    }

    /// Makes the step the journal's: one transaction inserts the journal row,
    /// marks the rows published and advances the position and the high-water
    /// mark. Committing a step that is already the journal's, with identical
    /// content, is a no-op (crash replay); different content for a signed
    /// position is refused.
    pub(crate) fn commit_step(&mut self, step: &mut PreparedLiveStep, now_ms: i64) -> Result<(), LiveStoreError> {
        let tx = self.connection.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let key = step.vehicle_id.to_string();
        let head: LiveHeadState = head_of(&tx, step.vehicle_id)?.ok_or(LiveStoreError::NoHead)?;
        if head.identity.receipt_id != step.head.receipt_id || head.identity.manifest_sha256 != step.head.manifest_sha256 {
            return Err(LiveStoreError::Conflict("the step belongs to another head"));
        }
        if head.live_position >= step.to_live {
            let stored: Option<Vec<u8>> = tx
                .query_row(
                    "SELECT receipt_json FROM live_journal WHERE vehicle_id = ?1 AND receipt_id = ?2 AND live_sequence = ?3",
                    params![key, step.head.receipt_id, step.to_live as i64],
                    |row| row.get(0),
                )
                .ok();
            return match stored {
                Some(stored) if stored == step.receipt_json => {
                    step.retain();
                    Ok(())
                }
                _ => Err(LiveStoreError::Conflict("a live step is issued once, with one content")),
            };
        }
        if head.live_position != step.from_live {
            return Err(LiveStoreError::Conflict("the overlay moved since the step was built"));
        }
        let packs: Vec<(u32, String, u64, u64)> = step
            .packs
            .iter()
            .map(|pack| (pack.ordinal, pack.sha256.to_string(), pack.compressed_bytes, pack.uncompressed_bytes))
            .collect();
        tx.execute(
            "INSERT INTO live_journal
             (vehicle_id, receipt_id, live_sequence, from_revision, to_revision, receipt_json,
              packs_json, packs_bytes, published_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                key,
                step.head.receipt_id,
                step.to_live as i64,
                step.from_revision,
                step.to_revision,
                step.receipt_json,
                serde_json::to_string(&packs).map_err(LiveStoreError::Json)?,
                step.total_compressed_bytes as i64,
                now_ms
            ],
        )?;
        for (table, id) in &step.mark {
            tx.execute(
                "UPDATE live_rows SET published_step = ?4, ever_published = 1 WHERE vehicle_id = ?1 AND table_name = ?2 AND row_id = ?3",
                params![key, table, id, step.to_live as i64],
            )?;
        }
        tx.execute(
            "UPDATE live_heads SET live_position = ?2, high_water = MAX(high_water, ?2) WHERE vehicle_id = ?1",
            params![key, step.to_live as i64],
        )?;
        tx.commit()?;
        step.retain();
        Ok(())
    }
}

/// Marks a unit's pending rows as consumed so they are not a unit of their own.
fn unit_of(
    rows: Vec<(LiveRow, bool)>,
    root: Option<(&'static str, i64, &'static str, i64)>,
    consumed: &mut BTreeSet<Key>,
    revisions: &BTreeMap<Key, i64>,
) -> Unit {
    let mut revision = 0_i64;
    for (row, is_pending) in &rows {
        if *is_pending {
            consumed.insert((row.table, row.id));
            revision = revision.max(revisions.get(&(row.table, row.id)).copied().unwrap_or(0));
        }
    }
    Unit { revision, rows, root }
}

fn metadata_of(head: &LiveHeadIdentity, binding: &ProjectionBinding) -> Vec<(&'static str, String)> {
    vec![
        ("payload_format", FORMAT.to_owned()),
        ("base_manifest_id", head.manifest_id.clone()),
        ("base_receipt_id", head.receipt_id.clone()),
        ("base_manifest_sha256", head.manifest_sha256.clone()),
        ("base_sequence", head.sequence.to_string()),
        ("target_manifest_id", head.manifest_id.clone()),
        ("target_receipt_id", head.receipt_id.clone()),
        ("target_manifest_sha256", head.manifest_sha256.clone()),
        ("target_sequence", head.sequence.to_string()),
        ("target_raw_sha256", head.target_raw_sha256.clone()),
        ("installation_id", binding.installation_id.to_string()),
        ("account_id", binding.account_id.to_string()),
        ("vehicle_id", binding.vehicle_id.to_string()),
        ("generation", binding.generation.to_string()),
        ("selected_car_id", binding.selected_car_id.to_string()),
    ]
}

/// The months of the affected drives and positions, as the 1.4 builder
/// reports them (charges carry no month).
fn months_of(
    rows: &BTreeMap<Key, (LiveRow, bool)>,
    affected: &BTreeSet<(&'static str, i64)>,
) -> Result<Vec<String>, LiveStoreError> {
    let mut months = BTreeSet::new();
    for (table, id) in affected {
        let (raw, column) = match *table {
            "drives" => ("drives", "start_date_pg_us"),
            "positions" => ("positions", "date_pg_us"),
            _ => continue,
        };
        let Some((row, _)) = rows.get(&(raw, *id)) else { continue };
        let Some(pg_us) = row.int(column) else { continue };
        let unix_ns = (i128::from(pg_us) + 946_684_800_000_000) * 1_000;
        let datetime = time::OffsetDateTime::from_unix_timestamp_nanos(unix_ns)
            .map_err(|_| LiveStoreError::Value("a timestamp is out of range"))?;
        months.insert(format!("{:04}-{:02}", datetime.year(), u8::from(datetime.month())));
        if months.len() > MAX_MONTHS {
            return Err(LiveStoreError::Value("a step touches more than 120 months"));
        }
    }
    Ok(months.into_iter().collect())
}

struct PackSet(Vec<StepPack>);

impl PackSet {
    fn into_packs(mut self) -> Vec<StepPack> {
        std::mem::take(&mut self.0)
    }
}

impl Drop for PackSet {
    fn drop(&mut self) {
        for pack in &self.0 {
            if pack.created {
                crate::physical_publication::cleanup_unpublished_builder_pack(&pack.path, pack.sha256);
            }
        }
    }
}

struct PackWriter<'a> {
    staging: PathBuf,
    metadata: &'a [(&'static str, String)],
    packs_dir: PathBuf,
    minimum_free_bytes: u64,
    chunk_target: u64,
    sqlite: tempfile::NamedTempFile,
    connection: Connection,
    evidence_rows: u64,
    done: PackSet,
}

fn open_output(staging: &Path, metadata: &[(&'static str, String)]) -> Result<(tempfile::NamedTempFile, Connection), LiveStoreError> {
    let sqlite = tempfile::Builder::new()
        .prefix("physical-delta-")
        .suffix(".sqlite")
        .rand_bytes(PHYSICAL_DELTA_TEMP_RANDOM_BYTES)
        .tempfile_in(staging)?;
    let connection = Connection::open(sqlite.path())?;
    connection.execute_batch("PRAGMA journal_mode=OFF; PRAGMA synchronous=OFF; PRAGMA temp_store=MEMORY;")?;
    connection.pragma_update(None, "max_page_count", (MAX_DECODED / 4096) as i64)?;
    // One transaction for the whole pack: a commit for each row would cost far
    // more than the row. `PackWriter::publish` ends it.
    connection.execute_batch("BEGIN")?;
    connection.execute_batch(DELTA_SQL)?;
    for (key, value) in metadata {
        connection.execute("INSERT INTO delta_metadata(key,value) VALUES (?1,?2)", params![key, value])?;
    }
    Ok((sqlite, connection))
}

fn decoded_bytes(connection: &Connection) -> Result<u64, LiveStoreError> {
    let pages: i64 = connection.query_row("PRAGMA page_count", [], |row| row.get(0))?;
    let size: i64 = connection.query_row("PRAGMA page_size", [], |row| row.get(0))?;
    Ok((pages as u64) * (size as u64))
}

impl<'a> PackWriter<'a> {
    fn new(context: &StepContext<'_>, staging: &Path, metadata: &'a [(&'static str, String)]) -> Result<Self, LiveStoreError> {
        let required = MAX_DECODED + MAX_COMPRESSED + context.minimum_free_bytes;
        if available_bytes(staging).map_err(|error| LiveStoreError::Pack(error.to_string()))? < required {
            return Err(LiveStoreError::Pack("not enough free space for a live step".into()));
        }
        let (sqlite, connection) = open_output(staging, metadata)?;
        Ok(Self {
            staging: staging.to_path_buf(),
            metadata,
            packs_dir: context.packs_dir.to_path_buf(),
            minimum_free_bytes: context.minimum_free_bytes,
            chunk_target: context.limits.chunk_target_decoded,
            sqlite,
            connection,
            evidence_rows: 0,
            done: PackSet(Vec::new()),
        })
    }

    fn evidence(&mut self, insert: impl FnOnce(&Connection) -> rusqlite::Result<usize>) -> Result<(), LiveStoreError> {
        insert(&self.connection)?;
        self.evidence_rows += 1;
        self.rotate_if_full()
    }

    fn row(&mut self, row: &LiveRow, changed: bool) -> Result<(), LiveStoreError> {
        let placeholders = std::iter::repeat_n("?", row.values.len()).collect::<Vec<_>>().join(",");
        let values: Vec<Value> = row
            .values
            .iter()
            .map(|value| match value {
                LiveValue::Null => Value::Null,
                LiveValue::Int(value) => Value::Integer(*value),
                LiveValue::Text(value) => Value::Text(value.clone()),
                LiveValue::Blob(value) => Value::Blob(value.clone()),
            })
            .collect();
        self.connection
            .prepare_cached(&format!("INSERT INTO {} VALUES ({placeholders})", row.table))?
            .execute(params_from_iter(values.iter()))?;
        self.connection
            .prepare_cached("INSERT INTO row_roles VALUES (?1, ?2, ?3)")?
            .execute(params![row.table, row.id, if changed { "changed" } else { "context" }])?;
        self.evidence_rows += 1;
        self.rotate_if_full()
    }

    fn rotate_if_full(&mut self) -> Result<(), LiveStoreError> {
        if !self.evidence_rows.is_multiple_of(128) || decoded_bytes(&self.connection)? < self.chunk_target {
            return Ok(());
        }
        if self.done.0.len() >= MAX_PACKS {
            return Err(LiveStoreError::Pack("a live step needs more than 64 packs".into()));
        }
        let (sqlite, connection) = open_output(&self.staging, self.metadata)?;
        let finished_sqlite = std::mem::replace(&mut self.sqlite, sqlite);
        let finished_connection = std::mem::replace(&mut self.connection, connection);
        self.evidence_rows = 0;
        self.publish(finished_sqlite, finished_connection)
    }

    fn publish(&mut self, sqlite: tempfile::NamedTempFile, connection: Connection) -> Result<(), LiveStoreError> {
        if decoded_bytes(&connection)? > MAX_DECODED {
            return Err(LiveStoreError::Pack("a live pack exceeds the decoded bound".into()));
        }
        connection.execute_batch("COMMIT")?;
        drop(connection);
        let mut pack = publish_pack(sqlite.path(), &self.packs_dir, self.minimum_free_bytes)?;
        pack.ordinal = u32::try_from(self.done.0.len()).map_err(|_| LiveStoreError::Pack("too many packs".into()))?;
        self.done.0.push(pack);
        Ok(())
    }

    fn finish(mut self, _context: &StepContext<'_>) -> Result<PackSet, LiveStoreError> {
        if self.evidence_rows > 0 {
            if self.done.0.len() >= MAX_PACKS {
                return Err(LiveStoreError::Pack("a live step needs more than 64 packs".into()));
            }
            let (spare_sqlite, spare_connection) = open_output(&self.staging, self.metadata)?;
            let sqlite = std::mem::replace(&mut self.sqlite, spare_sqlite);
            let connection = std::mem::replace(&mut self.connection, spare_connection);
            self.publish(sqlite, connection)?;
        }
        if self.done.0.is_empty() {
            return Err(LiveStoreError::Pack("a live step has no rows".into()));
        }
        Ok(PackSet(std::mem::take(&mut self.done.0)))
    }
}

fn publish_pack(source: &Path, packs_dir: &Path, minimum_free_bytes: u64) -> Result<StepPack, LiveStoreError> {
    let staging = packs_dir.join(".staging");
    let mut compressed = tempfile::Builder::new()
        .prefix("physical-delta-")
        .suffix(".zst")
        .rand_bytes(PHYSICAL_DELTA_TEMP_RANDOM_BYTES)
        .tempfile_in(&staging)?;
    {
        let source_file = fs::File::open(source)?;
        let mut encoder = zstd::stream::write::Encoder::new(compressed.as_file_mut(), 4)?;
        io::copy(&mut source_file.take(MAX_DECODED + 1), &mut encoder)?;
        encoder.finish()?;
    }
    // Final mode first, so one sync covers the bytes and the permissions
    // before the pack has a name under sha256/.
    fs::set_permissions(compressed.path(), fs::Permissions::from_mode(0o640))?;
    compressed.as_file().sync_all()?;
    // Read the length before making the link so a failed stat cannot strand a pack.
    let uncompressed_bytes = fs::metadata(source)?.len();
    let bytes = fs::metadata(compressed.path())?.len();
    if bytes == 0
        || bytes > MAX_COMPRESSED
        || available_bytes(&staging).map_err(|error| LiveStoreError::Pack(error.to_string()))? < minimum_free_bytes
    {
        return Err(LiveStoreError::Pack("a live pack exceeds its compressed bound".into()));
    }
    let mut hash = Sha256::new();
    let mut input = fs::File::open(compressed.path())?;
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let read = input.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hash.update(&buffer[..read]);
    }
    let sha256 = Sha256Digest::from_bytes(hash.finalize().into());
    let content = packs_dir.join("sha256");
    // The overlay normally creates this directory at startup. A direct
    // caller may be preparing its first pack in a new tree.
    create_directory_all_durably(&content)?;
    let path = content.join(format!("{sha256}.sqlite.zst"));
    let created = match fs::hard_link(compressed.path(), &path) {
        Ok(()) => true,
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
            crate::sync::physical_delta_pack::verified_immutable_pack(&path, bytes, sha256, MAX_COMPRESSED)?;
            false
        }
        Err(error) => return Err(error.into()),
    };
    fs::File::open(&content).and_then(|directory| directory.sync_all())?;
    Ok(StepPack { ordinal: 0, sha256, compressed_bytes: bytes, uncompressed_bytes, path, created })
}
