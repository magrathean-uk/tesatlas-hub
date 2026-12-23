// SPDX-License-Identifier: AGPL-3.0-only

//! The live row store, the second mutation cursor, the head ledger and the
//! journal. One SQLite file, one writer; every change is one transaction.

use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior, params};
use thiserror::Error;
use uuid::Uuid;

use super::{
    convert::{self, ConvertContext, SYNTH_POSITION_ID_BASE},
    row::{LiveRow, LiveValue, static_table, table_schema},
};
use crate::{
    db::{SyncMutation, hub_ids::HUB_ID_BASE},
    runtime::history_rebuild::{FoldCause, OverlayState},
    hub_pack::{
        PHYSICAL_TABLES_2_2, PackCheck, ProjectionBinding, ProjectionCar, ProjectionCarSettings,
        ProjectionCharge, ProjectionChargeSample, ProjectionDrive, ProjectionPosition, ProjectionState,
        ProjectionUpdate, open_verified_physical_pack_2_2,
    },
    protocol::SyncManifest,
};

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS live_rows (
    vehicle_id TEXT NOT NULL,
    table_name TEXT NOT NULL,
    row_id INTEGER NOT NULL,
    row_blob BLOB NOT NULL,
    digest BLOB NOT NULL CHECK(length(digest) = 32),
    live_revision INTEGER NOT NULL,
    origin INTEGER NOT NULL CHECK(origin IN (0, 1)),
    parent_id INTEGER,
    published_step INTEGER,
    ever_published INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (vehicle_id, table_name, row_id)
) STRICT, WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS live_rows_parent ON live_rows(vehicle_id, table_name, parent_id)
    WHERE parent_id IS NOT NULL;
CREATE INDEX IF NOT EXISTS live_rows_pending ON live_rows(vehicle_id, live_revision)
    WHERE origin = 1 AND published_step IS NULL;
CREATE TABLE IF NOT EXISTS live_heads (
    vehicle_id TEXT PRIMARY KEY NOT NULL,
    receipt_id TEXT NOT NULL,
    manifest_id TEXT NOT NULL,
    manifest_sha256 TEXT NOT NULL,
    head_sequence INTEGER NOT NULL,
    target_raw_sha256 TEXT NOT NULL,
    live_position INTEGER NOT NULL DEFAULT 0,
    high_water INTEGER NOT NULL DEFAULT 0,
    applied_revision INTEGER NOT NULL,
    max_ids_json TEXT NOT NULL,
    next_address_id INTEGER NOT NULL,
    next_synth_position_id INTEGER NOT NULL,
    rotation_reason TEXT,
    rotation_requested_at_ms INTEGER,
    rotation_roots TEXT
) STRICT;
CREATE TABLE IF NOT EXISTS live_head_ledger (
    vehicle_id TEXT NOT NULL,
    receipt_id TEXT NOT NULL,
    manifest_id TEXT NOT NULL,
    manifest_sha256 TEXT NOT NULL,
    head_sequence INTEGER NOT NULL,
    live_position INTEGER NOT NULL,
    high_water INTEGER NOT NULL,
    retired_at_ms INTEGER NOT NULL,
    PRIMARY KEY (vehicle_id, receipt_id)
) STRICT, WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS live_journal (
    vehicle_id TEXT NOT NULL,
    receipt_id TEXT NOT NULL,
    live_sequence INTEGER NOT NULL CHECK(live_sequence >= 1),
    from_revision INTEGER NOT NULL,
    to_revision INTEGER NOT NULL,
    receipt_json BLOB NOT NULL,
    packs_json TEXT NOT NULL,
    packs_bytes INTEGER NOT NULL,
    published_at_ms INTEGER NOT NULL,
    PRIMARY KEY (vehicle_id, receipt_id, live_sequence)
) STRICT, WITHOUT ROWID;
";

const USER_VERSION: i64 = 1;

#[derive(Debug, Error)]
pub(crate) enum LiveStoreError {
    #[error("live store SQLite failed: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("live store JSON failed: {0}")]
    Json(serde_json::Error),
    #[error("live store file failed: {0}")]
    Io(#[from] std::io::Error),
    #[error("live store value is invalid: {0}")]
    Value(&'static str),
    #[error("live store conflict: {0}")]
    Conflict(&'static str),
    #[error("the vehicle has no active live head")]
    NoHead,
    #[error("mutation revisions are not contiguous: expected {expected}, found {found}")]
    Gap { expected: i64, found: i64 },
    #[error("live pack failed: {0}")]
    Pack(String),
    #[error("live store layout is from another version")]
    Version,
}

/// The identity of the head the overlay is bound to. `manifest_sha256` is the
/// digest of the 1.5 manifest of the head; `target_raw_sha256` is the head's
/// own all-history commitment, identical in every live step of the head.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LiveHeadIdentity {
    pub manifest_id: String,
    pub receipt_id: String,
    pub manifest_sha256: String,
    pub sequence: u64,
    pub target_raw_sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LiveHeadState {
    pub identity: LiveHeadIdentity,
    pub live_position: u64,
    pub high_water: u64,
    pub applied_revision: i64,
}

/// What the head contributes to the overlay: the rows a changed set carries as
/// context (global settings, the car and its settings, addresses, geofences,
/// the latest update) and the highest id of each table, which separates a head
/// row (an edit of history) from a live row.
#[derive(Debug, Clone, Default)]
pub(crate) struct HeadSeed {
    pub rows: Vec<LiveRow>,
    pub max_ids: BTreeMap<&'static str, i64>,
}

const CONTEXT_TABLES: [&str; 5] = ["global_settings", "car_settings", "cars", "addresses", "geofences"];

// Only recorder sessions are overlaid. A head after hand-back may contain
// Hub sessions above every ID the recorder will ever allocate.
pub(super) fn overlay_table_max(connection: &Connection, table: &'static str) -> rusqlite::Result<Option<i64>> {
    if matches!(table, "drives" | "charging_processes") {
        connection.query_row(&format!("SELECT MAX(id) FROM {table} WHERE id < ?1"), [HUB_ID_BASE], |row| row.get(0))
    } else {
        connection.query_row(&format!("SELECT MAX(id) FROM {table}"), [], |row| row.get(0))
    }
}

impl HeadSeed {
    pub(crate) fn from_rows(rows: Vec<LiveRow>, max_ids: BTreeMap<&'static str, i64>) -> Self {
        Self { rows, max_ids }
    }

    /// Reads the seed from the head's packs: one pass over their small tables
    /// and a `MAX(id)` per table, once per head activation.
    pub(crate) fn from_head_packs(
        manifest: &SyncManifest,
        binding: &ProjectionBinding,
        packs_dir: &Path,
    ) -> Result<Self, LiveStoreError> {
        let mut rows = Vec::new();
        let mut latest_update: Option<(i64, LiveRow)> = None;
        let mut max_ids: BTreeMap<&'static str, i64> = BTreeMap::new();
        for pack in &manifest.chunks {
            let path = packs_dir.join("sha256").join(format!("{}.sqlite.zst", pack.sha256));
            let verified = open_verified_physical_pack_2_2(pack, manifest, binding, &path, PackCheck::Authenticated)
                .map_err(|error| LiveStoreError::Pack(error.to_string()))?;
            let connection = verified.connection();
            for table in PHYSICAL_TABLES_2_2 {
                if let Some(top) = overlay_table_max(connection, table)? {
                    let entry = max_ids.entry(table).or_insert(top);
                    *entry = (*entry).max(top);
                }
                if CONTEXT_TABLES.contains(&table) || table == "updates" {
                    for row in read_table(connection, table)? {
                        if table == "updates" {
                            let started = row.int("start_date_pg_us").unwrap_or(i64::MIN);
                            if latest_update
                                .as_ref()
                                .is_none_or(|(best, current)| (started, row.id) > (*best, current.id))
                            {
                                latest_update = Some((started, row));
                            }
                        } else {
                            rows.push(row);
                        }
                    }
                }
            }
        }
        rows.extend(latest_update.map(|(_, row)| row));
        Ok(Self { rows, max_ids })
    }
}

/// Every row of one table of a published head, as its packs hold it: what a
/// full publication carries, for comparing the overlay with it.
#[cfg(test)]
pub(crate) fn head_table_rows(
    manifest: &SyncManifest,
    binding: &ProjectionBinding,
    packs_dir: &Path,
    table: &'static str,
) -> Result<Vec<LiveRow>, LiveStoreError> {
    let mut rows = Vec::new();
    for pack in &manifest.chunks {
        let path = packs_dir.join("sha256").join(format!("{}.sqlite.zst", pack.sha256));
        let verified = open_verified_physical_pack_2_2(pack, manifest, binding, &path, PackCheck::Authenticated)
            .map_err(|error| LiveStoreError::Pack(error.to_string()))?;
        rows.extend(read_table(verified.connection(), table)?);
    }
    Ok(rows)
}

pub(super) fn read_table(connection: &Connection, table: &'static str) -> Result<Vec<LiveRow>, LiveStoreError> {
    let columns = table_schema(table).ok_or(LiveStoreError::Value("unknown physical table"))?.columns.len();
    let mut statement = connection.prepare(&format!("SELECT * FROM {table} ORDER BY id"))?;
    let mut rows = statement.query([])?;
    let mut out = Vec::new();
    while let Some(row) = rows.next()? {
        let mut values = Vec::with_capacity(columns);
        for index in 0..columns {
            values.push(match row.get_ref(index)? {
                rusqlite::types::ValueRef::Null => LiveValue::Null,
                rusqlite::types::ValueRef::Integer(value) => LiveValue::Int(value),
                rusqlite::types::ValueRef::Text(value) => LiveValue::Text(
                    String::from_utf8(value.to_vec()).map_err(|_| LiveStoreError::Value("a pack text is not UTF-8"))?,
                ),
                rusqlite::types::ValueRef::Blob(value) => LiveValue::Blob(value.to_vec()),
                rusqlite::types::ValueRef::Real(_) => return Err(LiveStoreError::Value("a pack holds an untyped REAL")),
            });
        }
        let id = match values.first() {
            Some(LiveValue::Int(id)) => *id,
            _ => return Err(LiveStoreError::Value("a pack row has no id")),
        };
        out.push(LiveRow { table, id, values });
    }
    Ok(out)
}

/// The recorder's exact rows of the sessions being published, by table and id.
pub(crate) type ExactRows = BTreeMap<(&'static str, i64), LiveRow>;

/// What a drive and a charging process name in the context tables.
const DRIVE_CONTEXT: &[(&str, &str)] = &[
    ("addresses", "start_address_id"),
    ("addresses", "end_address_id"),
    ("geofences", "start_geofence_id"),
    ("geofences", "end_geofence_id"),
];
const CHARGE_CONTEXT: &[(&str, &str)] = &[("addresses", "address_id"), ("geofences", "geofence_id")];

/// `rows` keyed for [`LiveStore::apply_mutations_exact`].
pub(crate) fn exact_rows_by_key(rows: Vec<LiveRow>) -> ExactRows {
    rows.into_iter().map(|row| ((row.table, row.id), row)).collect()
}

/// A change the overlay cannot publish as a small step. The caller folds the
/// live rows into a new head instead; nothing was stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RotationReason {
    /// A tombstone: live changed sets never delete.
    Tombstone,
    /// An entity with no typed physical row (address or geofence edits).
    UnsupportedEntity,
    /// A drive or charge, or a child of one, that belongs to the head's own
    /// history. Its closure is not in the live store.
    HeadRootEdit,
    /// A child whose root is neither in the store nor in the batch.
    OrphanChild,
    /// The head contributed no car row to edit.
    MissingSeed,
    /// One root alone exceeds the 1.4 changed-set limits.
    RootTooLarge,
    /// A client holds a live position above the one the store holds (a lost
    /// journal tail): the head is rotated before live service resumes.
    LiveRegression,
    /// The head's steps were signed with another all-history commitment than
    /// the one its publication recorded (an overlay bound by an earlier
    /// build): a new head is published rather than changing it mid-head.
    CommitmentRepair,
    /// The head's all-history commitment cannot be established (a head an
    /// earlier build published whose record is gone): no step is signed
    /// against it; a new head is published instead.
    CommitmentUnknown,
}

/// A root (physical table and id) whose change forced a rotation: the ids a
/// diagnosis needs, never a row's content.
pub(crate) type RotationRoot = (&'static str, i64);

/// The rotation a head waits for, as stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PendingRotation {
    /// The stored reason as written.
    pub stored: String,
    /// The reason, or none when this build does not know it.
    pub reason: Option<RotationReason>,
    /// When the rotation was first requested; none for a request an earlier
    /// build recorded.
    pub requested_at_ms: Option<i64>,
    /// The roots that forced it, as logged (may be empty).
    pub roots: String,
}

impl PendingRotation {
    /// Fails closed: a reason this build does not know pauses.
    pub(crate) fn pauses_live_service(&self) -> bool {
        self.reason.is_none_or(RotationReason::pauses_live_service)
    }

    /// How long the fold has waited, in seconds, when known.
    pub(crate) fn age_secs(&self, now_ms: i64) -> Option<i64> {
        self.requested_at_ms.map(|at| (now_ms - at).max(0) / 1000)
    }
}

/// The most root ids a rotation records; the rest are counted.
const MAX_LOGGED_ROOTS: usize = 16;

fn format_roots(roots: &[RotationRoot]) -> String {
    let mut out: Vec<String> = roots.iter().take(MAX_LOGGED_ROOTS).map(|(table, id)| format!("{table}:{id}")).collect();
    if roots.len() > MAX_LOGGED_ROOTS {
        out.push(format!("+{} more", roots.len() - MAX_LOGGED_ROOTS));
    }
    out.join(" ")
}

fn epoch_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX))
}

/// Adds the rotation's time and roots to a store an earlier build created.
/// Additive nullable columns: an earlier build still opens the file.
fn add_rotation_detail_columns(connection: &Connection) -> Result<(), LiveStoreError> {
    let mut statement = connection.prepare("SELECT name FROM pragma_table_info('live_heads')")?;
    let columns: BTreeSet<String> = statement.query_map([], |row| row.get(0))?.collect::<Result<_, _>>()?;
    for (column, kind) in [("rotation_requested_at_ms", "INTEGER"), ("rotation_roots", "TEXT")] {
        if !columns.contains(column) {
            connection.execute_batch(&format!("ALTER TABLE live_heads ADD COLUMN {column} {kind}"))?;
        }
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ApplyOutcome {
    Applied { upserted: usize, applied_revision: i64 },
    NeedsRotation(RotationReason),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PendingSummary {
    pub rows: u64,
    pub drives: u64,
    pub charges: u64,
}

/// Bounds on the journal of one head. A client that starts at
/// `live_sequence` 0 replays every step, so the journal is bounded in steps
/// and bytes, and the live rows in count; past any bound the head is folded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FoldBound {
    pub max_steps: u64,
    pub max_journal_bytes: u64,
    pub max_live_rows: u64,
}

impl Default for FoldBound {
    fn default() -> Self {
        Self { max_steps: 400, max_journal_bytes: 64 * 1024 * 1024, max_live_rows: 2_000_000 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FoldReason {
    Steps,
    JournalBytes,
    LiveRows,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct JournalPack {
    pub ordinal: u32,
    pub sha256: String,
    pub compressed_bytes: u64,
    pub uncompressed_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct JournalEntry {
    pub live_sequence: u64,
    pub from_revision: i64,
    pub to_revision: i64,
    pub receipt_json: Vec<u8>,
    pub packs: Vec<JournalPack>,
    pub packs_bytes: u64,
    pub published_at_ms: i64,
}

pub(crate) struct LiveStore {
    pub(super) connection: Connection,
}

pub(super) struct StoredRow {
    pub row: LiveRow,
    pub origin: i64,
    /// The step that published this content; none while it is pending.
    pub published_step: Option<i64>,
    pub live_revision: i64,
    /// Whether any step ever published the row (the App then holds it).
    pub ever_published: i64,
}

impl RotationReason {
    const ALL: [Self; 9] = [
        Self::Tombstone,
        Self::UnsupportedEntity,
        Self::HeadRootEdit,
        Self::OrphanChild,
        Self::MissingSeed,
        Self::RootTooLarge,
        Self::LiveRegression,
        Self::CommitmentRepair,
        Self::CommitmentUnknown,
    ];

    /// Whether a pending rotation for this reason pauses live service for the
    /// head to serve. A regression (the profile's rotation) and a head whose
    /// steps carry a commitment the Hub cannot stand behind pause it until the
    /// new head is published. The other reasons are changes a step cannot
    /// carry: they wait for the fold, while the head and the steps already
    /// signed for it stay valid and are served. Exhaustive on purpose: a new
    /// reason has to decide.
    pub(crate) fn pauses_live_service(self) -> bool {
        match self {
            Self::LiveRegression | Self::CommitmentRepair | Self::CommitmentUnknown => true,
            Self::Tombstone
            | Self::UnsupportedEntity
            | Self::HeadRootEdit
            | Self::OrphanChild
            | Self::MissingSeed
            | Self::RootTooLarge => false,
        }
    }

    /// The reason a stored value names; none for one this build does not know
    /// (written by another build).
    pub(crate) fn parse(stored: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|reason| reason.as_str() == stored)
    }

    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Tombstone => "tombstone",
            Self::UnsupportedEntity => "unsupported_entity",
            Self::HeadRootEdit => "head_root_edit",
            Self::OrphanChild => "orphan_child",
            Self::MissingSeed => "missing_seed",
            Self::RootTooLarge => "root_too_large",
            Self::LiveRegression => "live_regression",
            Self::CommitmentRepair => "commitment_repair",
            Self::CommitmentUnknown => "commitment_unknown",
        }
    }
}

impl LiveStore {
    pub(crate) fn open(path: &Path) -> Result<Self, LiveStoreError> {
        let connection = Connection::open(path)?;
        connection.execute_batch("PRAGMA journal_mode = WAL; PRAGMA synchronous = FULL; PRAGMA busy_timeout = 5000;")?;
        let version: i64 = connection.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        if version != 0 && version != USER_VERSION {
            return Err(LiveStoreError::Version);
        }
        connection.execute_batch(SCHEMA)?;
        add_rotation_detail_columns(&connection)?;
        connection.pragma_update(None, "user_version", USER_VERSION)?;
        Ok(Self { connection })
    }

    pub(crate) fn head(&self, vehicle_id: Uuid) -> Result<Option<LiveHeadState>, LiveStoreError> {
        head_of(&self.connection, vehicle_id)
    }

    /// Binds the overlay to a head and stores the head's context rows.
    /// `cursor_revision` is the last mutation revision the head already
    /// contains; later mutations are applied live. Re-activating the same head
    /// is a no-op; a different head must be rotated to.
    pub(crate) fn activate_head(
        &mut self,
        vehicle_id: Uuid,
        identity: &LiveHeadIdentity,
        seed: &HeadSeed,
        cursor_revision: i64,
    ) -> Result<(), LiveStoreError> {
        let tx = self.connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        if let Some(existing) = head_of(&tx, vehicle_id)? {
            return if existing.identity == *identity {
                Ok(())
            } else {
                Err(LiveStoreError::Conflict("another head is active; rotate to the new head"))
            };
        }
        install_head(&tx, vehicle_id, identity, seed, cursor_revision)?;
        tx.commit()?;
        Ok(())
    }

    /// Retires the active head into the ledger (identity, the position the
    /// store held, the highest `live_sequence` it ever signed), drops its live
    /// rows and journal, and binds the new head at position 0. The new head's
    /// seed is expected to already contain the folded live rows.
    pub(crate) fn rotate_head(
        &mut self,
        vehicle_id: Uuid,
        identity: &LiveHeadIdentity,
        seed: &HeadSeed,
        cursor_revision: i64,
        now_ms: i64,
    ) -> Result<(), LiveStoreError> {
        let tx = self.connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let key = vehicle_id.to_string();
        if let Some(old) = head_of(&tx, vehicle_id)? {
            if old.identity == *identity {
                return Err(LiveStoreError::Conflict("rotation to the head that is already active"));
            }
            tx.execute(
                "INSERT OR REPLACE INTO live_head_ledger
                 (vehicle_id, receipt_id, manifest_id, manifest_sha256, head_sequence,
                  live_position, high_water, retired_at_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    key,
                    old.identity.receipt_id,
                    old.identity.manifest_id,
                    old.identity.manifest_sha256,
                    old.identity.sequence as i64,
                    old.live_position as i64,
                    old.high_water as i64,
                    now_ms
                ],
            )?;
        }
        tx.execute("DELETE FROM live_rows WHERE vehicle_id = ?1", params![key])?;
        tx.execute("DELETE FROM live_journal WHERE vehicle_id = ?1", params![key])?;
        tx.execute("DELETE FROM live_heads WHERE vehicle_id = ?1", params![key])?;
        install_head(&tx, vehicle_id, identity, seed, cursor_revision)?;
        tx.commit()?;
        Ok(())
    }

    /// A retired head's recorded position and high-water mark, for base
    /// resolution after a rotation.
    pub(crate) fn ledger_entry(
        &self,
        vehicle_id: Uuid,
        receipt_id: &str,
    ) -> Result<Option<(LiveHeadIdentity, u64, u64)>, LiveStoreError> {
        Ok(self
            .connection
            .query_row(
                "SELECT manifest_id, manifest_sha256, head_sequence, live_position, high_water
                 FROM live_head_ledger WHERE vehicle_id = ?1 AND receipt_id = ?2",
                params![vehicle_id.to_string(), receipt_id],
                |row| {
                    Ok((
                        LiveHeadIdentity {
                            manifest_id: row.get(0)?,
                            receipt_id: receipt_id.to_owned(),
                            manifest_sha256: row.get(1)?,
                            sequence: row.get::<_, i64>(2)? as u64,
                            target_raw_sha256: String::new(),
                        },
                        row.get::<_, i64>(3)? as u64,
                        row.get::<_, i64>(4)? as u64,
                    ))
                },
            )
            .optional()?)
    }

    /// Applies the read model's mutations after the cursor, in one
    /// transaction. Mutations at or below the cursor are skipped (a replay);
    /// a gap above it is an error. Nothing is stored when the answer is
    /// `NeedsRotation`.
    pub(crate) fn apply_mutations(
        &mut self,
        vehicle_id: Uuid,
        mutations: &[SyncMutation],
    ) -> Result<ApplyOutcome, LiveStoreError> {
        self.apply_mutations_exact(vehicle_id, mutations, &ExactRows::new())
    }

    /// [`Self::apply_mutations`] with the recorder's exact rows of the
    /// sessions: a drive, charging process, position or sample found in
    /// `exact` is stored as it is there (with the positions, addresses and
    /// geofences the session names) instead of being converted from the read
    /// model, so the live row is the row a full publication carries. The
    /// mutations still decide what is published and what folds.
    pub(crate) fn apply_mutations_exact(
        &mut self,
        vehicle_id: Uuid,
        mutations: &[SyncMutation],
        exact: &ExactRows,
    ) -> Result<ApplyOutcome, LiveStoreError> {
        let tx = self.connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let head = head_of(&tx, vehicle_id)?.ok_or(LiveStoreError::NoHead)?;
        let fresh: Vec<&SyncMutation> =
            mutations.iter().filter(|mutation| mutation.revision > head.applied_revision).collect();
        let Some(first) = fresh.first() else {
            return Ok(ApplyOutcome::Applied { upserted: 0, applied_revision: head.applied_revision });
        };
        if first.revision != head.applied_revision + 1 {
            return Err(LiveStoreError::Gap { expected: head.applied_revision + 1, found: first.revision });
        }
        for window in fresh.windows(2) {
            if window[1].revision != window[0].revision + 1 {
                return Err(LiveStoreError::Gap { expected: window[0].revision + 1, found: window[1].revision });
            }
        }
        let last_revision = fresh.last().map_or(head.applied_revision, |m| m.revision);
        let max_ids: BTreeMap<String, i64> = serde_json::from_str(&head_max_ids(&tx, vehicle_id)?).map_err(LiveStoreError::Json)?;
        let mut work = ApplyWork::load(&tx, vehicle_id, max_ids)?;
        match work.run(&tx, vehicle_id, &fresh, exact)? {
            Some((reason, root)) => {
                drop(work);
                drop(tx); // nothing of the batch is kept
                self.request_rotation_for(vehicle_id, reason, &[root])?;
                Ok(ApplyOutcome::NeedsRotation(reason))
            }
            None => {
                work.persist(&tx, vehicle_id, last_revision)?;
                let upserted = work.upserted;
                tx.commit()?;
                Ok(ApplyOutcome::Applied { upserted, applied_revision: last_revision })
            }
        }
    }

    /// The highest id the overlay knows for a table: the head's own maximum
    /// or a live row of the table, whichever is higher. A row above it is
    /// new; a row at or below it is either a head row (an edit of history) or
    /// one the overlay already holds.
    pub(crate) fn known_max_id(&self, vehicle_id: Uuid, table: &'static str) -> Result<i64, LiveStoreError> {
        let head_max: BTreeMap<String, i64> =
            serde_json::from_str(&head_max_ids(&self.connection, vehicle_id)?).map_err(LiveStoreError::Json)?;
        let live: Option<i64> = self.connection.query_row(
            "SELECT MAX(row_id) FROM live_rows WHERE vehicle_id = ?1 AND table_name = ?2 AND origin = 1",
            params![vehicle_id.to_string(), table],
            |row| row.get(0),
        )?;
        Ok(head_max.get(table).copied().unwrap_or(0).max(live.unwrap_or(0)))
    }

    /// The upper bound used by the active head for this table.
    #[cfg(test)]
    pub(crate) fn head_max_id(&self, vehicle_id: Uuid, table: &'static str) -> Result<i64, LiveStoreError> {
        let head_max: BTreeMap<String, i64> =
            serde_json::from_str(&head_max_ids(&self.connection, vehicle_id)?).map_err(LiveStoreError::Json)?;
        Ok(head_max.get(table).copied().unwrap_or(0))
    }

    /// Repair the cached maxima of an already bound mixed head once, from
    /// its verified packs. Leave the head, signed steps and journal intact.
    pub(crate) fn source_session_bounds(
        &self,
        vehicle_id: Uuid,
        reseed: impl FnOnce() -> Result<HeadSeed, LiveStoreError>,
    ) -> Result<(i64, i64), LiveStoreError> {
        let mut maxima: BTreeMap<String, i64> =
            serde_json::from_str(&head_max_ids(&self.connection, vehicle_id)?).map_err(LiveStoreError::Json)?;
        let sessions = ["drives", "charging_processes"];
        if sessions.iter().any(|table| maxima.get(*table).is_some_and(|id| *id >= HUB_ID_BASE)) {
            let seed = reseed()?;
            for table in sessions {
                maxima.insert(table.to_owned(), seed.max_ids.get(table).copied().unwrap_or(0));
            }
            self.connection.execute(
                "UPDATE live_heads SET max_ids_json = ?2 WHERE vehicle_id = ?1",
                params![vehicle_id.to_string(), serde_json::to_string(&maxima).map_err(LiveStoreError::Json)?],
            )?;
        }
        Ok((maxima.get("drives").copied().unwrap_or(0), maxima.get("charging_processes").copied().unwrap_or(0)))
    }

    /// Whether the overlay holds a live row.
    pub(crate) fn has_live_row(&self, vehicle_id: Uuid, table: &'static str, id: i64) -> Result<bool, LiveStoreError> {
        Ok(stored_row(&self.connection, vehicle_id, table, id)?.is_some_and(|stored| stored.origin == 1))
    }

    /// The ids of the live rows of a table (the roots and rows the overlay
    /// published or holds for publication, never the head's seeded context).
    pub(crate) fn live_ids(&self, vehicle_id: Uuid, table: &'static str) -> Result<BTreeSet<i64>, LiveStoreError> {
        let mut statement = self.connection.prepare_cached(
            "SELECT row_id FROM live_rows WHERE vehicle_id = ?1 AND table_name = ?2 AND origin = 1",
        )?;
        let rows = statement.query_map(params![vehicle_id.to_string(), table], |row| row.get::<_, i64>(0))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// The ids of the stored children of one parent (the positions of a
    /// drive, the samples of a charge).
    pub(crate) fn child_ids(
        &self,
        vehicle_id: Uuid,
        table: &'static str,
        parent_id: i64,
    ) -> Result<BTreeSet<i64>, LiveStoreError> {
        let mut statement = self.connection.prepare_cached(
            "SELECT row_id FROM live_rows WHERE vehicle_id = ?1 AND table_name = ?2 AND parent_id = ?3",
        )?;
        let rows =
            statement.query_map(params![vehicle_id.to_string(), table, parent_id], |row| row.get::<_, i64>(0))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// The vehicle and size of the journal pack a digest names, if the active
    /// head's journal holds it.
    pub(crate) fn journal_pack(&self, digest: &str) -> Result<Option<(Uuid, u64)>, LiveStoreError> {
        let mut statement = self.connection.prepare(
            "SELECT vehicle_id, packs_json FROM live_journal WHERE packs_json LIKE ?1
              AND receipt_id = (SELECT receipt_id FROM live_heads WHERE live_heads.vehicle_id = live_journal.vehicle_id)",
        )?;
        let mut rows = statement.query(params![format!("%{digest}%")])?;
        while let Some(row) = rows.next()? {
            let vehicle: String = row.get(0)?;
            let packs: Vec<(u32, String, u64, u64)> =
                serde_json::from_str(&row.get::<_, String>(1)?).map_err(LiveStoreError::Json)?;
            if let Some((_, _, bytes, _)) = packs.iter().find(|pack| pack.1 == digest) {
                let vehicle = Uuid::parse_str(&vehicle).map_err(|_| LiveStoreError::Value("a stored vehicle id is invalid"))?;
                return Ok(Some((vehicle, *bytes)));
            }
        }
        Ok(None)
    }

    /// The digest and size of every pack the journal of the vehicle's active
    /// head names.
    pub(crate) fn journal_packs(&self, vehicle_id: Uuid) -> Result<Vec<(String, u64)>, LiveStoreError> {
        let mut statement = self.connection.prepare(
            "SELECT packs_json FROM live_journal WHERE vehicle_id = ?1
              AND receipt_id = (SELECT receipt_id FROM live_heads WHERE live_heads.vehicle_id = live_journal.vehicle_id)",
        )?;
        let mut rows = statement.query(params![vehicle_id.to_string()])?;
        let mut out = Vec::new();
        while let Some(row) = rows.next()? {
            let packs: Vec<(u32, String, u64, u64)> =
                serde_json::from_str(&row.get::<_, String>(0)?).map_err(LiveStoreError::Json)?;
            out.extend(packs.into_iter().map(|(_, digest, bytes, _)| (digest, bytes)));
        }
        Ok(out)
    }

    /// Every pack digest the journal of any vehicle's active head still names.
    pub(crate) fn journal_pack_digests(&self) -> Result<BTreeSet<String>, LiveStoreError> {
        let mut statement = self.connection.prepare(
            "SELECT packs_json FROM live_journal
              WHERE receipt_id = (SELECT receipt_id FROM live_heads WHERE live_heads.vehicle_id = live_journal.vehicle_id)",
        )?;
        let mut rows = statement.query([])?;
        let mut out = BTreeSet::new();
        while let Some(row) = rows.next()? {
            let packs: Vec<(u32, String, u64, u64)> =
                serde_json::from_str(&row.get::<_, String>(0)?).map_err(LiveStoreError::Json)?;
            out.extend(packs.into_iter().map(|pack| pack.1));
        }
        Ok(out)
    }

    /// Sets the commitment of the active head `identity` names, only while it
    /// has never signed a step (position and high-water mark 0). `false` when
    /// the head has signed one, or is another head.
    pub(crate) fn rebind_unsigned_commitment(&self, vehicle_id: Uuid, identity: &LiveHeadIdentity) -> Result<bool, LiveStoreError> {
        let changed = self.connection.execute(
            "UPDATE live_heads SET target_raw_sha256 = ?3
              WHERE vehicle_id = ?1 AND receipt_id = ?2 AND live_position = 0 AND high_water = 0",
            params![vehicle_id.to_string(), identity.receipt_id, identity.target_raw_sha256],
        )?;
        Ok(changed == 1)
    }

    /// Records that the head must be folded: the answer survives a restart
    /// and clears only when the head rotates.
    pub(crate) fn request_rotation(&self, vehicle_id: Uuid, reason: RotationReason) -> Result<(), LiveStoreError> {
        self.request_rotation_for(vehicle_id, reason, &[])
    }

    /// As [`Self::request_rotation`], naming the roots whose change forced it.
    /// The first request is kept, except that a reason that pauses live
    /// service replaces one that does not: every request for the head is then
    /// answered the same way until the new head is published. The time of the
    /// first request is kept, so the age is the fold's.
    pub(crate) fn request_rotation_for(
        &self,
        vehicle_id: Uuid,
        reason: RotationReason,
        roots: &[RotationRoot],
    ) -> Result<(), LiveStoreError> {
        let pending = self.rotation_requested(vehicle_id)?;
        let replaces = match &pending {
            None => true,
            Some(pending) => reason.pauses_live_service() && !pending.pauses_live_service(),
        };
        if !replaces {
            return Ok(());
        }
        let roots = format_roots(roots);
        // Compare and set: only over the value read above.
        let changed = self.connection.execute(
            "UPDATE live_heads
             SET rotation_reason = ?2,
                 rotation_requested_at_ms = CASE WHEN rotation_reason IS NULL THEN ?4
                                                 ELSE COALESCE(rotation_requested_at_ms, ?4) END,
                 rotation_roots = ?5
             WHERE vehicle_id = ?1 AND rotation_reason IS ?3",
            params![
                vehicle_id.to_string(),
                reason.as_str(),
                pending.as_ref().map(|pending| pending.stored.as_str()),
                epoch_ms(),
                roots
            ],
        )?;
        if changed == 1 {
            tracing::info!(
                %vehicle_id,
                reason = reason.as_str(),
                roots = roots.as_str(),
                replaced = pending.as_ref().map_or("none", |pending| pending.stored.as_str()),
                pauses_live_service = reason.pauses_live_service(),
                "live head fold requested"
            );
        }
        Ok(())
    }

    pub(crate) fn rotation_requested(&self, vehicle_id: Uuid) -> Result<Option<PendingRotation>, LiveStoreError> {
        Ok(self
            .connection
            .query_row(
                "SELECT rotation_reason, rotation_requested_at_ms, rotation_roots FROM live_heads
                 WHERE vehicle_id = ?1 AND rotation_reason IS NOT NULL",
                params![vehicle_id.to_string()],
                |row| {
                    let stored: String = row.get(0)?;
                    Ok(PendingRotation {
                        reason: RotationReason::parse(&stored),
                        stored,
                        requested_at_ms: row.get(1)?,
                        roots: row.get::<_, Option<String>>(2)?.unwrap_or_default(),
                    })
                },
            )
            .optional()?)
    }

    /// What the rebuild scheduler needs to know: no head, appends the overlay
    /// serves, or a fold (a change a step cannot carry, or a journal past its
    /// bound).
    pub(crate) fn overlay_state(&self, vehicle_id: Uuid, bound: &FoldBound) -> Result<OverlayState, LiveStoreError> {
        if head_of(&self.connection, vehicle_id)?.is_none() {
            return Ok(OverlayState::Unavailable);
        }
        if self.rotation_requested(vehicle_id)?.is_some() {
            return Ok(OverlayState::FoldRequired(FoldCause::UnpublishableChange));
        }
        if self.fold_due(vehicle_id, bound)?.is_some() {
            return Ok(OverlayState::FoldRequired(FoldCause::JournalBound));
        }
        Ok(OverlayState::Serving)
    }

    pub(crate) fn pending_summary(&self, vehicle_id: Uuid) -> Result<PendingSummary, LiveStoreError> {
        let key = vehicle_id.to_string();
        let count = |sql: &str| -> Result<u64, LiveStoreError> {
            Ok(self.connection.query_row(sql, params![key], |row| row.get::<_, i64>(0))? as u64)
        };
        Ok(PendingSummary {
            rows: count("SELECT COUNT(*) FROM live_rows WHERE vehicle_id = ?1 AND origin = 1 AND published_step IS NULL")?,
            drives: count("SELECT COUNT(*) FROM live_rows WHERE vehicle_id = ?1 AND origin = 1 AND published_step IS NULL AND table_name = 'drives'")?,
            charges: count("SELECT COUNT(*) FROM live_rows WHERE vehicle_id = ?1 AND origin = 1 AND published_step IS NULL AND table_name = 'charging_processes'")?,
        })
    }

    /// Every row the overlay holds (head context and live), for a fold or a
    /// comparison. Live rows only with `live_only`.
    pub(crate) fn rows(&self, vehicle_id: Uuid, live_only: bool) -> Result<Vec<LiveRow>, LiveStoreError> {
        let mut statement = self.connection.prepare(
            "SELECT table_name, row_id, row_blob FROM live_rows
             WHERE vehicle_id = ?1 AND (?2 = 0 OR origin = 1) ORDER BY table_name, row_id",
        )?;
        let mut rows = statement.query(params![vehicle_id.to_string(), i64::from(live_only)])?;
        let mut out = Vec::new();
        while let Some(row) = rows.next()? {
            let table: String = row.get(0)?;
            let table = static_table(&table).ok_or(LiveStoreError::Value("unknown physical table"))?;
            out.push(LiveRow::decode(table, row.get(1)?, &row.get::<_, Vec<u8>>(2)?)?);
        }
        Ok(out)
    }

    pub(crate) fn journal_entry(
        &self,
        vehicle_id: Uuid,
        receipt_id: &str,
        live_sequence: u64,
    ) -> Result<Option<JournalEntry>, LiveStoreError> {
        self.connection
            .query_row(
                "SELECT live_sequence, from_revision, to_revision, receipt_json, packs_json,
                        packs_bytes, published_at_ms
                 FROM live_journal WHERE vehicle_id = ?1 AND receipt_id = ?2 AND live_sequence = ?3",
                params![vehicle_id.to_string(), receipt_id, live_sequence as i64],
                journal_from_row,
            )
            .optional()?
            .transpose()
    }

    /// The journal of the active head: steps, compressed bytes.
    pub(crate) fn journal_totals(&self, vehicle_id: Uuid) -> Result<(u64, u64), LiveStoreError> {
        let (steps, bytes): (i64, i64) = self.connection.query_row(
            "SELECT COUNT(*), COALESCE(SUM(packs_bytes), 0) FROM live_journal WHERE vehicle_id = ?1
               AND receipt_id = (SELECT receipt_id FROM live_heads WHERE vehicle_id = ?1)",
            params![vehicle_id.to_string()],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        Ok((steps as u64, bytes as u64))
    }

    /// Whether the active head must be folded into a new one before more
    /// steps are published: the journal or the live rows passed a bound.
    pub(crate) fn fold_due(&self, vehicle_id: Uuid, bound: &FoldBound) -> Result<Option<FoldReason>, LiveStoreError> {
        let (steps, bytes) = self.journal_totals(vehicle_id)?;
        if steps >= bound.max_steps {
            return Ok(Some(FoldReason::Steps));
        }
        if bytes >= bound.max_journal_bytes {
            return Ok(Some(FoldReason::JournalBytes));
        }
        let live: i64 = self.connection.query_row(
            "SELECT COUNT(*) FROM live_rows WHERE vehicle_id = ?1 AND origin = 1",
            params![vehicle_id.to_string()],
            |row| row.get(0),
        )?;
        Ok((live as u64 >= bound.max_live_rows).then_some(FoldReason::LiveRows))
    }

    pub(super) fn stored_row(
        &self,
        vehicle_id: Uuid,
        table: &'static str,
        id: i64,
    ) -> Result<Option<StoredRow>, LiveStoreError> {
        stored_row(&self.connection, vehicle_id, table, id)
    }

    pub(super) fn children(
        &self,
        vehicle_id: Uuid,
        table: &'static str,
        parent_id: i64,
    ) -> Result<Vec<StoredRow>, LiveStoreError> {
        children_of(&self.connection, vehicle_id, table, parent_id)
    }
}

fn journal_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Result<JournalEntry, LiveStoreError>> {
    let packs_json: String = row.get(4)?;
    let entry = (|| {
        let packs: Vec<(u32, String, u64, u64)> = serde_json::from_str(&packs_json).map_err(LiveStoreError::Json)?;
        Ok(JournalEntry {
            live_sequence: row.get::<_, i64>(0)? as u64,
            from_revision: row.get(1)?,
            to_revision: row.get(2)?,
            receipt_json: row.get(3)?,
            packs: packs
                .into_iter()
                .map(|(ordinal, sha256, compressed_bytes, uncompressed_bytes)| JournalPack {
                    ordinal,
                    sha256,
                    compressed_bytes,
                    uncompressed_bytes,
                })
                .collect(),
            packs_bytes: row.get::<_, i64>(5)? as u64,
            published_at_ms: row.get(6)?,
        })
    })();
    Ok(entry)
}

pub(super) fn head_of(connection: &Connection, vehicle_id: Uuid) -> Result<Option<LiveHeadState>, LiveStoreError> {
    Ok(connection
        .query_row(
            "SELECT receipt_id, manifest_id, manifest_sha256, head_sequence, target_raw_sha256,
                    live_position, high_water, applied_revision
             FROM live_heads WHERE vehicle_id = ?1",
            params![vehicle_id.to_string()],
            |row| {
                Ok(LiveHeadState {
                    identity: LiveHeadIdentity {
                        receipt_id: row.get(0)?,
                        manifest_id: row.get(1)?,
                        manifest_sha256: row.get(2)?,
                        sequence: row.get::<_, i64>(3)? as u64,
                        target_raw_sha256: row.get(4)?,
                    },
                    live_position: row.get::<_, i64>(5)? as u64,
                    high_water: row.get::<_, i64>(6)? as u64,
                    applied_revision: row.get(7)?,
                })
            },
        )
        .optional()?)
}

fn head_max_ids(connection: &Connection, vehicle_id: Uuid) -> Result<String, LiveStoreError> {
    Ok(connection.query_row(
        "SELECT max_ids_json FROM live_heads WHERE vehicle_id = ?1",
        params![vehicle_id.to_string()],
        |row| row.get(0),
    )?)
}

fn install_head(
    tx: &Transaction<'_>,
    vehicle_id: Uuid,
    identity: &LiveHeadIdentity,
    seed: &HeadSeed,
    cursor_revision: i64,
) -> Result<(), LiveStoreError> {
    let key = vehicle_id.to_string();
    let mut next_address = 1_i64;
    for row in &seed.rows {
        if row.table == "addresses" {
            next_address = next_address.max(row.id + 1);
        }
        put_row(tx, &key, row, 0, 0, None, None, 0)?;
    }
    if let Some(top) = seed.max_ids.get("addresses") {
        next_address = next_address.max(top + 1);
    }
    let max_ids: BTreeMap<&str, i64> = seed.max_ids.iter().map(|(table, id)| (*table, *id)).collect();
    tx.execute(
        "INSERT INTO live_heads
         (vehicle_id, receipt_id, manifest_id, manifest_sha256, head_sequence, target_raw_sha256,
          live_position, high_water, applied_revision, max_ids_json, next_address_id,
          next_synth_position_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0, 0, ?7, ?8, ?9, ?10)",
        params![
            key,
            identity.receipt_id,
            identity.manifest_id,
            identity.manifest_sha256,
            identity.sequence as i64,
            identity.target_raw_sha256,
            cursor_revision,
            serde_json::to_string(&max_ids).map_err(LiveStoreError::Json)?,
            next_address,
            SYNTH_POSITION_ID_BASE
        ],
    )?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub(super) fn put_row(
    tx: &Connection,
    vehicle: &str,
    row: &LiveRow,
    origin: i64,
    revision: i64,
    parent_id: Option<i64>,
    published_step: Option<i64>,
    ever_published: i64,
) -> Result<(), LiveStoreError> {
    tx.execute(
        "INSERT OR REPLACE INTO live_rows
         (vehicle_id, table_name, row_id, row_blob, digest, live_revision, origin, parent_id, published_step,
          ever_published)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            vehicle,
            row.table,
            row.id,
            row.encode()?,
            row.digest().as_slice(),
            revision,
            origin,
            parent_id,
            published_step,
            ever_published
        ],
    )?;
    Ok(())
}

fn stored_from(row: &rusqlite::Row<'_>, table: &'static str) -> rusqlite::Result<Result<StoredRow, LiveStoreError>> {
    let id: i64 = row.get(0)?;
    let blob: Vec<u8> = row.get(1)?;
    let origin: i64 = row.get(2)?;
    let published_step: Option<i64> = row.get(3)?;
    let live_revision: i64 = row.get(4)?;
    let ever_published: i64 = row.get(5)?;
    Ok(LiveRow::decode(table, id, &blob).map(|row| StoredRow { row, origin, published_step, live_revision, ever_published }))
}

pub(super) fn stored_row(
    connection: &Connection,
    vehicle_id: Uuid,
    table: &'static str,
    id: i64,
) -> Result<Option<StoredRow>, LiveStoreError> {
    connection
        .query_row(
            "SELECT row_id, row_blob, origin, published_step, live_revision, ever_published FROM live_rows
             WHERE vehicle_id = ?1 AND table_name = ?2 AND row_id = ?3",
            params![vehicle_id.to_string(), table, id],
            |row| stored_from(row, table),
        )
        .optional()?
        .transpose()
}

pub(super) fn children_of(
    connection: &Connection,
    vehicle_id: Uuid,
    table: &'static str,
    parent_id: i64,
) -> Result<Vec<StoredRow>, LiveStoreError> {
    let mut statement = connection.prepare(
        "SELECT row_id, row_blob, origin, published_step, live_revision, ever_published FROM live_rows
         WHERE vehicle_id = ?1 AND table_name = ?2 AND parent_id = ?3 ORDER BY row_id",
    )?;
    let rows = statement.query_map(params![vehicle_id.to_string(), table, parent_id], |row| stored_from(row, table))?;
    rows.map(|row| row?).collect()
}

/// One application of a mutation batch: the parsed rows, the id spaces and
/// the rows written so far.
struct ApplyWork {
    context: ConvertContext,
    max_ids: BTreeMap<String, i64>,
    upserted: usize,
    /// Roots (drives, charges) created or seen live in this batch.
    batch_drives: BTreeSet<i64>,
    batch_charges: BTreeSet<i64>,
}

impl ApplyWork {
    fn load(tx: &Transaction<'_>, vehicle_id: Uuid, max_ids: BTreeMap<String, i64>) -> Result<Self, LiveStoreError> {
        let key = vehicle_id.to_string();
        let (next_address_id, next_synth_position_id): (i64, i64) = tx.query_row(
            "SELECT next_address_id, next_synth_position_id FROM live_heads WHERE vehicle_id = ?1",
            params![key],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        let mut addresses = BTreeMap::new();
        let mut geofences = BTreeMap::new();
        for (table, target) in [("addresses", &mut addresses), ("geofences", &mut geofences)] {
            let mut statement = tx.prepare(
                "SELECT row_id, row_blob FROM live_rows WHERE vehicle_id = ?1 AND table_name = ?2",
            )?;
            let table_static = static_table(table).ok_or(LiveStoreError::Value("unknown physical table"))?;
            let mut rows = statement.query(params![key, table])?;
            while let Some(row) = rows.next()? {
                let decoded = LiveRow::decode(table_static, row.get(0)?, &row.get::<_, Vec<u8>>(1)?)?;
                let name = if table == "addresses" { decoded.text("display_name") } else { decoded.text("name") };
                if let Some(name) = name {
                    target.entry(name.to_owned()).or_insert(decoded.id);
                }
            }
        }
        Ok(Self {
            context: ConvertContext { addresses, geofences, next_address_id, next_synth_position_id, created: Vec::new() },
            max_ids,
            upserted: 0,
            batch_drives: BTreeSet::new(),
            batch_charges: BTreeSet::new(),
        })
    }

    fn persist(&self, tx: &Transaction<'_>, vehicle_id: Uuid, applied_revision: i64) -> Result<(), LiveStoreError> {
        tx.execute(
            "UPDATE live_heads SET applied_revision = ?2, next_address_id = ?3, next_synth_position_id = ?4
             WHERE vehicle_id = ?1",
            params![
                vehicle_id.to_string(),
                applied_revision,
                self.context.next_address_id,
                self.context.next_synth_position_id
            ],
        )?;
        Ok(())
    }

    fn head_max(&self, table: &str) -> i64 {
        self.max_ids.get(table).copied().unwrap_or(0)
    }

    /// Stores `row` if it is new or differs from the stored one. A seeded
    /// head row that changes becomes a live row.
    fn upsert(
        &mut self,
        tx: &Transaction<'_>,
        key: &str,
        row: &LiveRow,
        revision: i64,
        parent_id: Option<i64>,
    ) -> Result<(), LiveStoreError> {
        let existing: Option<(Vec<u8>, i64)> = tx
            .query_row(
                "SELECT digest, ever_published FROM live_rows WHERE vehicle_id = ?1 AND table_name = ?2 AND row_id = ?3",
                params![key, row.table, row.id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        if existing.as_ref().is_some_and(|(digest, _)| digest.as_slice() == row.digest().as_slice()) {
            return Ok(());
        }
        let ever = existing.map_or(0, |(_, ever)| ever);
        put_row(tx, key, row, 1, revision, parent_id, None, ever)?;
        self.upserted += 1;
        Ok(())
    }

    /// The addresses and geofences `row` names, from `exact`. One the head
    /// holds unchanged is not stored again (its digest is equal).
    fn upsert_named_context(
        &mut self,
        tx: &Transaction<'_>,
        key: &str,
        row: &LiveRow,
        exact: &ExactRows,
        revision: i64,
        columns: &[(&'static str, &'static str)],
    ) -> Result<(), LiveStoreError> {
        for (table, column) in columns {
            if let Some(named) = row.int(column).and_then(|id| exact.get(&(*table, id))) {
                self.upsert(tx, key, named, revision, None)?;
            }
        }
        Ok(())
    }

    fn run(
        &mut self,
        tx: &Transaction<'_>,
        vehicle_id: Uuid,
        mutations: &[&SyncMutation],
        exact: &ExactRows,
    ) -> Result<Option<(RotationReason, RotationRoot)>, LiveStoreError> {
        let key = vehicle_id.to_string();
        // Parse everything first: a refusal must leave nothing stored.
        let mut positions = Vec::new();
        let mut drives = Vec::new();
        let mut charges = Vec::new();
        let mut samples = Vec::new();
        let mut states = Vec::new();
        let mut updates = Vec::new();
        let mut cars = Vec::new();
        let mut settings = Vec::new();
        for mutation in mutations {
            if mutation.operation == "tombstone" {
                return Ok(Some((RotationReason::Tombstone, (entity_table(&mutation.entity), mutation.entity_id))));
            }
            if mutation.operation != "upsert" {
                return Err(LiveStoreError::Value("a mutation has an unknown operation"));
            }
            let revision = mutation.revision;
            let json = mutation.payload_json.as_str();
            match mutation.entity.as_str() {
                "position" => positions.push((revision, parse::<ProjectionPosition>(json)?)),
                "drive" => drives.push((revision, parse::<ProjectionDrive>(json)?)),
                "charge" => charges.push((revision, parse::<ProjectionCharge>(json)?)),
                "charge_sample" => samples.push((revision, parse::<ProjectionChargeSample>(json)?)),
                "state" => states.push((revision, parse::<ProjectionState>(json)?)),
                "update" => updates.push((revision, parse::<ProjectionUpdate>(json)?)),
                "car" => cars.push((revision, parse::<ProjectionCar>(json)?)),
                "car_setting" => settings.push((revision, mutation.entity_id, parse::<ProjectionCarSettings>(json)?)),
                _ => {
                    return Ok(Some((RotationReason::UnsupportedEntity, (entity_table(&mutation.entity), mutation.entity_id))));
                }
            }
        }
        for (_, drive) in &drives {
            if drive.id >= HUB_ID_BASE || drive.id <= self.head_max("drives") {
                return Ok(Some((RotationReason::HeadRootEdit, ("drives", drive.id))));
            }
            self.batch_drives.insert(drive.id);
        }
        for (_, charge) in &charges {
            if charge.id >= HUB_ID_BASE || charge.id <= self.head_max("charging_processes") {
                return Ok(Some((RotationReason::HeadRootEdit, ("charging_processes", charge.id))));
            }
            if charge.end_date_ms.is_some() {
                self.batch_charges.insert(charge.id);
            }
        }
        // Children first, so a root sees all of its children.
        for (revision, position) in &positions {
            if let Some(drive_id) = position.drive_id {
                if drive_id >= HUB_ID_BASE || drive_id <= self.head_max("drives") {
                    return Ok(Some((RotationReason::HeadRootEdit, ("drives", drive_id))));
                }
                let known = self.batch_drives.contains(&drive_id)
                    || stored_row(tx, vehicle_id, "drives", drive_id)?.is_some_and(|stored| stored.origin == 1);
                if !known {
                    return Ok(Some((RotationReason::OrphanChild, ("drives", drive_id))));
                }
            }
            let row = match exact.get(&("positions", position.id)) {
                Some(row) => row.clone(),
                None => convert::position_row(position)?,
            };
            self.upsert(tx, &key, &row, *revision, position.drive_id)?;
        }
        for (revision, sample) in &samples {
            if sample.charge_process_id >= HUB_ID_BASE || sample.charge_process_id <= self.head_max("charging_processes") {
                return Ok(Some((RotationReason::HeadRootEdit, ("charging_processes", sample.charge_process_id))));
            }
            let known = self.batch_charges.contains(&sample.charge_process_id)
                || stored_row(tx, vehicle_id, "charging_processes", sample.charge_process_id)?
                    .is_some_and(|stored| stored.origin == 1);
            if !known {
                return Ok(Some((RotationReason::OrphanChild, ("charging_processes", sample.charge_process_id))));
            }
            let row = match exact.get(&("charges", sample.id)) {
                Some(row) => row.clone(),
                None => convert::sample_row(sample)?,
            };
            self.upsert(tx, &key, &row, *revision, Some(sample.charge_process_id))?;
        }
        // Roots in revision order, drives and charges together, so the ids
        // handed out for new addresses and stationary positions depend only on
        // the mutations' order, never on how they were batched.
        enum Root<'a> {
            Drive(&'a ProjectionDrive),
            Charge(&'a ProjectionCharge),
        }
        let mut roots: Vec<(i64, Root<'_>)> = drives
            .iter()
            .map(|(revision, drive)| (*revision, Root::Drive(drive)))
            .chain(charges.iter().map(|(revision, charge)| (*revision, Root::Charge(charge))))
            .collect();
        roots.sort_by_key(|(revision, _)| *revision);
        for (revision, root) in roots {
            match root {
                Root::Drive(drive) => {
                    if let Some(row) = exact.get(&("drives", drive.id)) {
                        // The recorder's own drive row and every one of its
                        // positions, as a full publication carries them.
                        for position in exact.range(("positions", i64::MIN)..=("positions", i64::MAX)).map(|(_, row)| row) {
                            if position.int("drive_id") == Some(drive.id) {
                                self.upsert(tx, &key, position, revision, Some(drive.id))?;
                            }
                        }
                        self.upsert(tx, &key, row, revision, None)?;
                        self.upsert_named_context(tx, &key, row, exact, revision, DRIVE_CONTEXT)?;
                        continue;
                    }
                    let mut children = children_of(tx, vehicle_id, "positions", drive.id)?;
                    children.sort_by_key(|child| (child.row.int("date_pg_us").unwrap_or(i64::MIN), child.row.id));
                    let row = convert::drive_row(
                        drive,
                        children.first().map(|child| &child.row),
                        children.last().map(|child| &child.row),
                        &mut self.context,
                    )?;
                    self.upsert(tx, &key, &row, revision, None)?;
                }
                Root::Charge(charge) => {
                    if charge.end_date_ms.is_none() {
                        continue; // open charges are not published; the closing mutation brings the row
                    }
                    if let Some(row) = exact.get(&("charging_processes", charge.id)) {
                        // The recorder's own process row, the position it
                        // names, and its address and geofence. The position
                        // is stored even at or below the head's highest ID: an
                        // edited head position, or one the head never held
                        // (committed out of order), must reach the App with
                        // the charge. An unchanged head position is sent once
                        // more with the charge, as the very row the App holds.
                        // Only a child of a drive the overlay
                        // does not hold is left out: an edit of it is an edit
                        // of that drive.
                        if let Some(position) = row.int("position_id").and_then(|id| exact.get(&("positions", id))) {
                            let parent = position.int("drive_id");
                            let parent_live = match parent {
                                None => true,
                                Some(drive_id) => {
                                    self.batch_drives.contains(&drive_id)
                                        || stored_row(tx, vehicle_id, "drives", drive_id)?.is_some_and(|stored| stored.origin == 1)
                                }
                            };
                            if parent_live {
                                self.upsert(tx, &key, position, revision, parent)?;
                            }
                        }
                        self.upsert(tx, &key, row, revision, None)?;
                        self.upsert_named_context(tx, &key, row, exact, revision, CHARGE_CONTEXT)?;
                        continue;
                    }
                    let existing = stored_row(tx, vehicle_id, "charging_processes", charge.id)?
                        .and_then(|stored| stored.row.int("position_id"));
                    for row in convert::charge_rows(charge, existing, &mut self.context)? {
                        self.upsert(tx, &key, &row, revision, None)?;
                    }
                }
            }
        }
        // A live drive whose positions changed without the drive itself being
        // re-sent: only what it derives from its positions is recomputed.
        let mut touched: BTreeMap<i64, i64> = BTreeMap::new();
        for (revision, position) in &positions {
            if let Some(drive_id) = position.drive_id.filter(|id| !self.batch_drives.contains(id)) {
                touched.insert(drive_id, *revision);
            }
        }
        for (drive_id, revision) in touched {
            let Some(existing) = stored_row(tx, vehicle_id, "drives", drive_id)? else { continue };
            let mut children = children_of(tx, vehicle_id, "positions", drive_id)?;
            children.sort_by_key(|child| (child.row.int("date_pg_us").unwrap_or(i64::MIN), child.row.id));
            let row = convert::repatch_drive(
                &existing.row,
                children.first().map(|child| &child.row),
                children.last().map(|child| &child.row),
            )?;
            self.upsert(tx, &key, &row, revision, None)?;
        }
        for (revision, state) in &states {
            self.upsert(tx, &key, &convert::state_row(state)?, *revision, None)?;
        }
        for (revision, update) in &updates {
            self.upsert(tx, &key, &convert::update_row(update)?, *revision, None)?;
        }
        for (revision, car) in &cars {
            let Some(existing) = stored_row(tx, vehicle_id, "cars", car.id)? else {
                return Ok(Some((RotationReason::MissingSeed, ("cars", car.id))));
            };
            self.upsert(tx, &key, &convert::merge_car(&existing.row, car)?, *revision, None)?;
        }
        for (revision, car_id, patch) in &settings {
            let Some(car) = stored_row(tx, vehicle_id, "cars", *car_id)? else {
                return Ok(Some((RotationReason::MissingSeed, ("cars", *car_id))));
            };
            let Some(settings_id) = car.row.int("settings_id") else {
                return Ok(Some((RotationReason::MissingSeed, ("cars", *car_id))));
            };
            let Some(existing) = stored_row(tx, vehicle_id, "car_settings", settings_id)? else {
                return Ok(Some((RotationReason::MissingSeed, ("car_settings", settings_id))));
            };
            self.upsert(tx, &key, &convert::merge_car_settings(&existing.row, patch)?, *revision, None)?;
        }
        // Rows the conversion created (new addresses) carry the revision of
        // the batch's last mutation that could have created them.
        let created = std::mem::take(&mut self.context.created);
        let revision = mutations.last().map_or(0, |mutation| mutation.revision);
        for row in created {
            self.upsert(tx, &key, &row, revision, None)?;
        }
        Ok(None)
    }
}

/// The physical table a read-model entity names, for a rotation's roots.
fn entity_table(entity: &str) -> &'static str {
    match entity {
        "position" => "positions",
        "drive" => "drives",
        "charge" => "charging_processes",
        "charge_sample" => "charges",
        "state" => "states",
        "update" => "updates",
        "car" => "cars",
        "car_setting" => "car_settings",
        "address" => "addresses",
        "geofence" => "geofences",
        _ => "other",
    }
}

fn parse<T: serde::de::DeserializeOwned>(json: &str) -> Result<T, LiveStoreError> {
    serde_json::from_str(json).map_err(LiveStoreError::Json)
}
