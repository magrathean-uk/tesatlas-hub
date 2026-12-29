// SPDX-License-Identifier: AGPL-3.0-only

// Dense positions dominate the source transfer. A range contains no more
// than 256 primary keys, independent of the size of the selected history.
// Digests include older IDs and rows whose fields changed without a new ID.
const POSITION_CHECKPOINT_VERSION: u16 = 1;
const POSITION_CHECKPOINT_WIDTH: i32 = 256;
const MAX_POSITION_CHECKPOINT_RANGES: usize = 131_072;
const MAX_POSITION_CHECKPOINT_BYTES: usize = 16 * 1024 * 1024;
const MAX_CHANGED_POSITION_RANGES: usize = 64;
// A view refresh checks at most 32,768 position IDs for changed prefixes.
// Session, route and sample budgets apply independently. Keep the smaller
// archive-reuse and charge budgets: neither needs to grow for long drives.
const MAX_VIEW_POSITION_RANGES: usize = 128;
// One checkpoint statement digests at most this many ranges (262,144 primary
// keys), so its cost no longer grows with the selected car's whole history.
const POSITION_CHECKPOINT_WINDOW_RANGES: i32 = 1024;

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct SourceDbPositionCheckpoint {
    version: u16,
    ranges: Vec<SourceDbPositionRange>,
    /// Everything else the projection reads, from the same snapshot. Absent
    /// on checkpoints written before it existed and when it could not be
    /// read; a refresh then cannot prove the source unchanged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    basis: Option<SourceDbRefreshBasis>,
}

// A refresh compares the whole basis, so a source schema migration or a
// deliberate projection revision forces one full pass even when no row
// changed. A Hub upgrade alone does not.
const REFRESH_BASIS_VERSION: u16 = 2;

// How a row is encoded before it is hashed. Encoding 1, the original, hashes
// `record_send(ROW(<pinned columns>))`. Those bytes carry each column's type
// OID, and a restore of a recorder dump creates its enums afresh with new
// OIDs, so identical rows digest differently and a restore of the same data
// looks like a changed source. Encoding 2 casts every recorder enum column to
// text first; every other pinned type is a PostgreSQL built-in, whose OID is
// the same in every cluster, so a digest depends on row values alone. Only
// the tables of `REFRESH_BASIS_TABLES` have enum columns: every range and row
// digest is the same under both encodings. The basis keeps `tables` in
// encoding 1 for every build that reads it, earlier ones included, and adds
// `value_tables` in encoding 2 (see [`SourceDbRefreshBasis`]).
const LEGACY_DIGEST_ENCODING: u16 = 1;
const REFRESH_DIGEST_ENCODING: u16 = 2;

/// The `record_send` expression a digest hashes for one row of `table`
/// under `alias`, in `encoding`.
fn digest_row_sql(table: SourceTable, alias: &str, encoding: u16) -> String {
    let columns = crate::source_db_schema::pinned_source_columns(table)
        .map(|(column, value_type)| {
            if encoding >= REFRESH_DIGEST_ENCODING && value_type.is_recorder_type() {
                format!("{alias}.\"{column}\"::pg_catalog.text")
            } else {
                format!("{alias}.\"{column}\"")
            }
        })
        .collect::<Vec<_>>()
        .join(", ");
    format!("pg_catalog.record_send(ROW({columns}))")
}

/// Whether a basis table has a column whose digest the encoding changed.
fn has_recorder_types(table: SourceTable) -> bool {
    crate::source_db_schema::pinned_source_columns(table).any(|(_, value_type)| value_type.is_recorder_type())
}

/// The revision of the history projection: what the Hub publishes (read
/// model, published state, the App's history) for the same source rows.
/// Bump it on purpose, in the change itself, when that output can differ:
/// projection or decoding fixes, new or changed published fields, a changed
/// session rule. Every Hub whose stored basis names another revision then
/// runs one full pass. A build that leaves it alone (a new version, a new
/// commit, a change elsewhere) keeps the stored basis, so an upgrade with no
/// new source data neither rebuilds the history nor moves a published head.
/// `the_history_sources_are_pinned_to_the_projection_revision` (in
/// `reader/projection_revision_tests.rs`) fails on any change to the sources
/// that shape published or physically captured history until a ledger entry
/// records the decision: a bump, or a reviewed same-output reason.
pub(crate) const HISTORY_PROJECTION_REVISION: u32 = 9;

/// The key records only the projection revision and basis layout. The
/// recorder schema has its own fingerprint. Hub migrations follow I11.
fn projector_revision() -> String {
    projector_revision_for(HISTORY_PROJECTION_REVISION)
}

pub(crate) fn projector_revision_for(projection_revision: u32) -> String {
    format!("projection-{projection_revision}/refresh-basis-{REFRESH_BASIS_VERSION}")
}

/// The rest of the source a history projection depends on: the charge
/// samples of the car in the same 256-ID ranges as positions, one digest per
/// smaller table, the observed schema and the projector revision.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct SourceDbRefreshBasis {
    version: u16,
    projector: String,
    schema: String,
    charge_ranges: Vec<SourceDbPositionRange>,
    tables: Vec<SourceDbTableDigest>,
    /// One digest per drive and charging process of the car, so a change
    /// names the sessions it affects.
    drives: Vec<SourceDbRowDigest>,
    charging_processes: Vec<SourceDbRowDigest>,
    /// One digest per address a session of the car refers to, so an edited
    /// address names the sessions that show it.
    #[serde(default)]
    addresses: Vec<SourceDbRowDigest>,
    /// The digests of the tables with recorder enum columns in the value
    /// encoding (`REFRESH_DIGEST_ENCODING`), from the same snapshot as
    /// `tables`, which stays in the legacy encoding: an earlier build ignores
    /// this field and compares `tables` as it always did, so a downgrade
    /// over an unchanged source reports no change either. Absent on a basis
    /// stored by an earlier build.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    value_tables: Vec<SourceDbTableDigest>,
}

impl SourceDbRefreshBasis {
    /// The table digests by value: `tables` with each enum table's digest
    /// replaced by its `value_tables` one. `None` when the basis lacks one
    /// (stored by an earlier build).
    fn tables_by_value(&self) -> Option<Vec<SourceDbTableDigest>> {
        if self.value_tables.is_empty() {
            return None;
        }
        self.tables
            .iter()
            .map(|table| {
                let by_value = REFRESH_BASIS_TABLES
                    .iter()
                    .any(|(basis, _)| basis.name() == table.table && has_recorder_types(*basis));
                if by_value {
                    self.value_tables.iter().find(|value| value.table == table.table).cloned()
                } else {
                    Some(table.clone())
                }
            })
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct SourceDbRowDigest {
    id: i64,
    digest: crate::protocol::Sha256Digest,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct SourceDbTableDigest {
    table: String,
    rows: i64,
    digest: crate::protocol::Sha256Digest,
}

/// What differs between a stored and a current checkpoint, and the sessions
/// it affects: every drive and charging process whose own row changed,
/// appeared or went, and every parent of a row in a changed range, before or
/// after. Empty means the source the published history was projected from is
/// unchanged.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct SourceDbRefreshChanges {
    pub(crate) position_ranges: usize,
    pub(crate) charge_ranges: usize,
    /// The smaller tables whose digest differs, by name.
    pub(crate) tables: Vec<String>,
    pub(crate) drives: Vec<i64>,
    pub(crate) charging_processes: Vec<i64>,
    /// The first ID of every changed position range: a session whose start,
    /// end or charging position lies in one is affected even when the row
    /// belongs to no drive.
    pub(crate) position_windows: Vec<i32>,
    /// Referenced addresses added, changed or removed.
    pub(crate) addresses: Vec<i64>,
    /// The stored position ranges whose rows now digest differently, with
    /// what they held: [`read_drives_with_changed_positions`] tells rows
    /// appended above them from an edit of them.
    pub(crate) replaced_position_ranges: Vec<SourceDbReplacedRange>,
    /// Drives with positions in a range that appeared or went: rows of them
    /// were added or removed.
    pub(crate) drives_in_new_or_removed_ranges: Vec<i64>,
    /// A stored position range went, with or without drives in it.
    pub(crate) removed_position_ranges: bool,
}

/// A stored position range whose rows now digest differently: its stored
/// row count and digest, and the drives with rows in it before or now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SourceDbReplacedRange {
    pub(crate) first_id: i32,
    pub(crate) prior_count: u16,
    pub(crate) prior_digest: crate::protocol::Sha256Digest,
    pub(crate) parents: Vec<i64>,
}

impl SourceDbRefreshChanges {
    pub(crate) fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Whether the changed ranges are few enough for the incremental path.
    pub(crate) fn within_incremental_bounds(&self) -> bool {
        self.position_ranges <= MAX_VIEW_POSITION_RANGES && self.charge_ranges <= MAX_CHANGED_POSITION_RANGES
    }

    /// Whether stored positions may have been edited or removed, judged from
    /// the checkpoints alone: a replaced range may only have gained rows.
    pub(crate) fn may_rewrite_positions(&self) -> bool {
        self.removed_position_ranges || !self.replaced_position_ranges.is_empty()
    }

    /// Whether a position ID lies in a changed position range.
    pub(crate) fn touches_position(&self, id: Option<i64>) -> bool {
        id.and_then(|id| i32::try_from(id).ok()).is_some_and(|id| {
            let first = id - id.rem_euclid(POSITION_CHECKPOINT_WIDTH);
            self.position_windows.binary_search(&first).is_ok()
        })
    }
}

fn find_range(ranges: &[SourceDbPositionRange], first_id: i32) -> Option<&SourceDbPositionRange> {
    ranges
        .binary_search_by_key(&first_id, |range| range.first_id)
        .ok()
        .map(|index| &ranges[index])
}

/// Ranges added, replaced or removed between two sorted range lists (their
/// first IDs, ascending), and the parents of their rows on either side.
fn changed_ranges(
    current: &[SourceDbPositionRange],
    prior: &[SourceDbPositionRange],
    append: Option<&VerifiedRouteAppend>,
) -> (Vec<i32>, Vec<i64>) {
    let mut windows = Vec::new();
    let mut parents: Vec<i32> = Vec::new();
    for range in current {
        let before = find_range(prior, range.first_id);
        if before.is_some_and(|before| before.same_rows(range)) {
            continue;
        }
        windows.push(range.first_id);
        if let Some(proof) = append
            && before == Some(&proof.before)
            && range == &proof.after
        {
            parents.extend(&proof.appended);
        } else {
            parents.extend(range.parents.iter().chain(before.into_iter().flat_map(|before| &before.parents)));
        }
    }
    for range in prior {
        if find_range(current, range.first_id).is_none() {
            windows.push(range.first_id);
            parents.extend(&range.parents);
        }
    }
    windows.sort_unstable();
    (windows, parents.into_iter().map(i64::from).collect())
}

/// Rows added, changed or removed between two ID-ordered digest lists.
fn changed_rows(current: &[SourceDbRowDigest], prior: &[SourceDbRowDigest]) -> Vec<i64> {
    let find = |rows: &[SourceDbRowDigest], id| rows.binary_search_by_key(&id, |row: &SourceDbRowDigest| row.id);
    current
        .iter()
        .filter(|row| find(prior, row.id).map_or(true, |index| prior[index].digest != row.digest))
        .chain(prior.iter().filter(|row| find(current, row.id).is_err()))
        .map(|row| row.id)
        .collect()
}

fn sorted_ids(mut ids: Vec<i64>) -> Vec<i64> {
    ids.sort_unstable();
    ids.dedup();
    ids
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct SourceDbPositionRange {
    first_id: i32,
    count: u16,
    digest: crate::protocol::Sha256Digest,
    /// The distinct parents of the range's rows, ascending: drives of
    /// positions, charging processes of charge samples. They name what a
    /// changed range affects; they are not part of the range's identity.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    parents: Vec<i32>,
}

impl SourceDbPositionRange {
    fn contains_position(&self, id: i64, row: &SourceDbPositionPhysicalV2_2, car: i16) -> bool {
        let first = i64::from(self.first_id);
        id == i64::from(row.id)
            && id > 0
            && row.car_id == car
            && (first..first + i64::from(POSITION_CHECKPOINT_WIDTH)).contains(&id)
    }

    fn same_rows(&self, other: &Self) -> bool {
        self.first_id == other.first_id && self.count == other.count && self.digest == other.digest
    }
}

/// The verified raw archive for the exact predecessor named by the census.
pub(crate) struct HistoryPositionReuse {
    pub(crate) checkpoint: SourceDbPositionCheckpoint,
    pub(crate) stage: crate::source_db_stage::OwnedSourceDbStage,
}

impl HistoryPositionReuse {
    /// The store binds the decoded, authenticated archive to this exact
    /// checkpoint, run, vehicle and published generation. Only a complete
    /// match against the fresh snapshot can replace the entire capture.
    /// Range reuse alone says nothing about settings, sessions or charges.
    fn matches_capture(
        &self,
        current: &SourceDbPositionCheckpoint,
        selected_car_id: i16,
        limits: SourceDbStageLimits,
    ) -> Result<bool, SourceDbReaderError> {
        if current != &self.checkpoint
            || current.reusable_change_count(&self.checkpoint) != Some(0)
            || current.basis.as_ref().is_none_or(|basis| {
                basis.tables.len() != REFRESH_BASIS_TABLES.len()
                    || basis.tables_by_value().is_none()
            })
        {
            return Ok(false);
        }
        let stage = self.stage.stage();
        if stage.stats()?.limits != limits
            || stage.format()? != crate::source_db_stage::SourceDbStageFormat::PhysicalV3
        {
            return Ok(false);
        }
        stage.verify_integrity()?;
        let cars = stage.page::<SourceDbCarPhysicalV2_2>(SourceDbStageTable::Cars, 0, 1)?;
        if cars.next_after_id.is_some()
            || !cars.rows.first().is_some_and(|row| {
                row.source_id == i64::from(selected_car_id) && row.value.id == selected_car_id
            })
        {
            return Err(SourceDbReaderError::NonProgressingPage { table: "cars" });
        }

        // Keep the per-row checks of the range-copy path. Walking one
        // continuous cursor also rejects surplus positions between ranges.
        let invalid = || SourceDbReaderError::NonProgressingPage { table: "positions" };
        let mut after = 0;
        if current.ranges.is_empty()
            && !stage
                .page::<SourceDbPositionPhysicalV2_2>(SourceDbStageTable::Positions, 0, 1)?
                .rows
                .is_empty()
        {
            return Err(invalid());
        }
        for (index, range) in current.ranges.iter().enumerate() {
            crate::platform::build_stop::HandbackBuildStop::check()
                .map_err(SourceDbStageError::Durability)?;
            let page = stage.page::<SourceDbPositionPhysicalV2_2>(
                SourceDbStageTable::Positions,
                after,
                u32::from(range.count),
            )?;
            if page.rows.len() != usize::from(range.count)
                || page.next_after_id.is_some() != (index + 1 < current.ranges.len())
                || page
                    .rows
                    .iter()
                    .any(|row| !range.contains_position(row.source_id, &row.value, selected_car_id))
            {
                return Err(invalid());
            }
            after = page.rows.last().ok_or_else(invalid)?.source_id;
        }
        Ok(true)
    }
}

/// Candidate predecessor metadata. Verify source admission before decoding the archive.
pub(crate) struct HistoryPositionArchive {
    pub(crate) checkpoint: SourceDbPositionCheckpoint,
    pub(crate) open: Box<dyn FnOnce(SourceDbPositionCheckpoint) -> Option<HistoryPositionReuse> + Send>,
}

impl SourceDbPositionCheckpoint {
    fn has_range(&self, wanted: &SourceDbPositionRange) -> bool {
        find_range(&self.ranges, wanted.first_id).is_some_and(|range| range.same_rows(wanted))
    }

    /// `self`, a stored checkpoint, with the table digests of `current`, a
    /// fresh read that finds the source unchanged since it, when `self` lacks
    /// the value digests (an earlier build stored it) or holds legacy digests
    /// the same rows no longer have (a restore gave the enums new OIDs).
    /// Recorded, it lets a restore right after an upgrade compare by value,
    /// and keeps `tables` what an earlier build would read now. `None` when
    /// there is nothing to record or the source changed.
    pub(crate) fn with_table_digests_of(&self, current: &Self) -> Option<Self> {
        let (Some(stored), Some(fresh)) = (&self.basis, &current.basis) else {
            return None;
        };
        if fresh.value_tables.is_empty()
            || (stored.tables == fresh.tables && stored.value_tables == fresh.value_tables)
            || current.refresh_changes(self).is_none_or(|changes| !changes.is_empty())
        {
            return None;
        }
        let mut refreshed = self.clone();
        let basis = refreshed.basis.as_mut().expect("stored basis");
        basis.tables.clone_from(&fresh.tables);
        basis.value_tables.clone_from(&fresh.value_tables);
        Some(refreshed)
    }

    /// The changes since `stored`, or `None` when the two cannot be
    /// compared: either side lacks a basis, or the checkpoint, basis,
    /// projector or schema revision differs (a full pass is then needed).
    /// The small tables are compared by value when both bases carry value
    /// digests, else in the legacy encoding both always carry: upgrading
    /// over a basis an earlier build stored reports no change by itself.
    pub(crate) fn refresh_changes(&self, stored: &Self) -> Option<SourceDbRefreshChanges> {
        let (Some(current), Some(prior)) = (&self.basis, &stored.basis) else {
            return None;
        };
        if self.version != POSITION_CHECKPOINT_VERSION
            || stored.version != self.version
            || current.version != REFRESH_BASIS_VERSION
            || prior.version != current.version
            || current.projector != prior.projector
            || current.schema != prior.schema
        {
            return None;
        }
        let (current_tables, prior_tables) = match (current.tables_by_value(), prior.tables_by_value()) {
            (Some(current), Some(prior)) => (current, prior),
            _ => (current.tables.clone(), prior.tables.clone()),
        };
        let mut tables: Vec<String> = current_tables
            .iter()
            .filter(|table| !prior_tables.contains(table))
            .chain(
                prior_tables
                    .iter()
                    .filter(|table| !current_tables.iter().any(|current| current.table == table.table)),
            )
            .map(|table| table.table.clone())
            .collect();
        tables.sort_unstable();
        tables.dedup();
        let (position_windows, mut drives) = changed_ranges(&self.ranges, &stored.ranges, None);
        let mut replaced_position_ranges = Vec::new();
        let mut drives_in_new_or_removed_ranges = Vec::new();
        for range in &self.ranges {
            match find_range(&stored.ranges, range.first_id) {
                Some(before) if before.same_rows(range) => {}
                Some(before) => replaced_position_ranges.push(SourceDbReplacedRange {
                    first_id: range.first_id,
                    prior_count: before.count,
                    prior_digest: before.digest,
                    parents: sorted_ids(range.parents.iter().chain(&before.parents).map(|id| i64::from(*id)).collect()),
                }),
                None => drives_in_new_or_removed_ranges.extend(range.parents.iter().map(|id| i64::from(*id))),
            }
        }
        let mut removed_position_ranges = false;
        for range in &stored.ranges {
            if find_range(&self.ranges, range.first_id).is_none() {
                removed_position_ranges = true;
                drives_in_new_or_removed_ranges.extend(range.parents.iter().map(|id| i64::from(*id)));
            }
        }
        let (charge_windows, mut charging_processes) =
            changed_ranges(&current.charge_ranges, &prior.charge_ranges, None);
        drives.extend(changed_rows(&current.drives, &prior.drives));
        charging_processes.extend(changed_rows(&current.charging_processes, &prior.charging_processes));
        Some(SourceDbRefreshChanges {
            position_ranges: position_windows.len(),
            charge_ranges: charge_windows.len(),
            tables,
            drives: sorted_ids(drives),
            charging_processes: sorted_ids(charging_processes),
            position_windows,
            addresses: sorted_ids(changed_rows(&current.addresses, &prior.addresses)),
            replaced_position_ranges,
            drives_in_new_or_removed_ranges: sorted_ids(drives_in_new_or_removed_ranges),
            removed_position_ranges,
        })
    }

    /// Whether the source had this drive when the checkpoint was read. A
    /// checkpoint without the session digests cannot say, and says it had.
    pub(crate) fn lists_drive(&self, id: i64) -> bool {
        self.basis.as_ref().is_none_or(|basis| basis.drives.iter().any(|row| row.id == id))
    }

    pub(crate) fn has_refresh_basis(&self) -> bool {
        self.basis.is_some()
    }

    #[cfg(test)]
    pub(crate) fn basis_projector(&self) -> Option<&str> {
        self.basis.as_ref().map(|basis| basis.projector.as_str())
    }

    /// Source rows of the history this checkpoint covers: positions, charge
    /// samples, drives and charging processes of the car.
    pub(crate) fn history_rows(&self) -> usize {
        let ranges = |ranges: &[SourceDbPositionRange]| ranges.iter().map(|range| usize::from(range.count)).sum::<usize>();
        ranges(&self.ranges)
            + self.basis.as_ref().map_or(0, |basis| {
                ranges(&basis.charge_ranges) + basis.drives.len() + basis.charging_processes.len()
            })
    }

    /// Source rows the checkpoint covers: the car's positions and charge
    /// samples, from the row counts of their ranges.
    pub(crate) fn source_rows(&self) -> u64 {
        let rows = |ranges: &[SourceDbPositionRange]| -> u64 {
            ranges.iter().map(|range| u64::from(range.count)).sum()
        };
        rows(&self.ranges) + self.basis.as_ref().map_or(0, |basis| rows(&basis.charge_ranges))
    }

    /// Rows the checkpoint read from the source: one per range and table.
    pub(crate) fn basis_rows(&self) -> usize {
        self.ranges.len()
            + self.basis.as_ref().map_or(0, |basis| {
                basis.charge_ranges.len()
                    + basis.tables.len()
                    + basis.drives.len()
                    + basis.charging_processes.len()
                    + basis.addresses.len()
            })
    }

    /// Whether rows decoded and staged under `prior` are what this build
    /// decodes from the same source rows: both checkpoints carry a basis of
    /// this layout naming the same projector revision and source schema. The
    /// raw range digests alone cannot tell, because a deliberate projection
    /// revision (a decoding fix, say) changes the decoded rows while the
    /// source rows and their digests stay the same.
    pub(crate) fn same_projection(&self, prior: &Self) -> bool {
        match (&self.basis, &prior.basis) {
            (Some(current), Some(prior)) => {
                current.version == REFRESH_BASIS_VERSION
                    && prior.version == current.version
                    && current.projector == prior.projector
                    && current.schema == prior.schema
            }
            _ => false,
        }
    }

    /// The changed position ranges when the archive staged under `prior` may
    /// supply the unchanged ones: the same projection (see
    /// [`Self::same_projection`]) and few enough changes. `None` means
    /// capture every position from the source.
    pub(crate) fn reusable_change_count(&self, prior: &Self) -> Option<usize> {
        if !self.same_projection(prior) {
            return None;
        }
        self.bounded_change_count(prior)
    }

    pub(crate) fn bounded_change_count(&self, prior: &Self) -> Option<usize> {
        if self.version != POSITION_CHECKPOINT_VERSION || prior.version != self.version {
            return None;
        }
        let changed = self.ranges.iter().filter(|range| !prior.has_range(range));
        let removed = prior.ranges.iter().filter(|range| {
            self.ranges
                .binary_search_by_key(&range.first_id, |current| current.first_id)
                .is_err()
        });
        let count = changed.chain(removed).take(MAX_CHANGED_POSITION_RANGES + 1).count();
        (count <= MAX_CHANGED_POSITION_RANGES).then_some(count)
    }
}

/// On an edit with the same range sizes, retain unchanged rows in the
/// authenticated working copy until all changed rows can be compared.
/// The row counts are a hint. The stage still checks each key and width.
struct CheckpointCapture<'a> {
    current: &'a SourceDbPositionCheckpoint,
    prior: &'a mut HistoryPositionReuse,
    deferred: u64,
}

impl SourceDbPositionCheckpoint {
    fn deferred_positions(&self, prior: &Self) -> u64 {
        if self.reusable_change_count(prior).is_none()
            || self.ranges.len() != prior.ranges.len()
            || self.ranges.iter().zip(&prior.ranges).any(|(a, b)| {
                a.first_id != b.first_id || a.count != b.count
            })
        {
            return 0;
        }
        self.ranges.iter().filter(|range| prior.has_range(range))
            .map(|range| u64::from(range.count)).sum()
    }
}

impl HistoryPositionReuse {
    fn archived_positions(
        &self,
        range: &SourceDbPositionRange,
    ) -> Result<Vec<(i64, SourceDbPositionPhysicalV2_2)>, SourceDbReaderError> {
        Ok(self.stage.stage()
            .page::<SourceDbPositionPhysicalV2_2>(
                SourceDbStageTable::Positions,
                (i64::from(range.first_id) - 1).max(0),
                u32::from(range.count),
            )?
            .rows.into_iter().map(|row| (row.source_id, row.value)).collect())
    }

    /// Finish an ordinary capture when the correction is ineligible. Only
    /// read the deferred ranges locally. The fresh rows and the row budget
    /// both belong to the original source snapshot.
    fn copy_deferred_positions(
        &self,
        current: &SourceDbPositionCheckpoint,
        selected_car_id: i16,
        page_size: usize,
        stage: &mut SourceDbStage,
    ) -> Result<(), SourceDbReaderError> {
        let mut pending = Vec::with_capacity(page_size);
        for range in current.ranges.iter().filter(|range| self.checkpoint.has_range(range)) {
            let rows = self.archived_positions(range)?;
            if rows.len() != usize::from(range.count)
                || rows.iter().any(|(id, row)| !range.contains_position(*id, row, selected_car_id))
            {
                return Err(SourceDbReaderError::NonProgressingPage { table: "positions" });
            }
            for row in rows {
                pending.push(row);
                if pending.len() == page_size {
                    stage.insert_page_parallel(SourceDbStageTable::Positions, pending.drain(..))?;
                }
            }
        }
        stage.insert_page_parallel(SourceDbStageTable::Positions, pending)?;
        Ok(())
    }
}

async fn capture_checkpoint_positions(
    client: &Client,
    selected_car_id: i16,
    limits: SourceDbReadLimits,
    retained_rows: &mut usize,
    stage: &mut SourceDbStage,
    history: CheckpointCapture<'_>,
) -> Result<(), SourceDbReaderError> {
    let CheckpointCapture { current, prior, deferred } = history;
    let Some(changed_ranges) = current.reusable_change_count(&prior.checkpoint) else {
        return capture_physical_position_pages(client, selected_car_id, limits, retained_rows, stage).await;
    };
    let page_size = usize::try_from(limits.page_size).expect("validated source page size");
    let mut pending = Vec::with_capacity(page_size);
    let mut raw_rows = 0;
    for range in &current.ranges {
        let last_id = range.first_id + (POSITION_CHECKPOINT_WIDTH - 1);
        let unchanged = prior.checkpoint.has_range(range);
        let positions = if unchanged {
            prior.archived_positions(range)?
        } else {
            let limit = i64::from(range.count) + 1;
            let rows = query_bounded(
                client,
                POSITIONS_V2_2_RANGE_SQL,
                &[&range.first_id, &last_id, &selected_car_id, &limit],
                "positions",
                SourceReadBudget::new(usize::from(range.count), limits.page_byte_budget())
                    .with_reply_deadline(source_reply_deadline(limits)),
            )
            .await?;
            raw_rows += rows.len();
            rows.iter()
                .map(|row| {
                    let value = decode_position_v2_2(row)?;
                    Ok((i64::from(value.id), value))
                })
                .collect::<Result<Vec<_>, SourceDbReaderError>>()?
        };
        if positions.len() != usize::from(range.count)
            || positions
                .iter()
                .any(|(id, row)| !range.contains_position(*id, row, selected_car_id))
        {
            return Err(SourceDbReaderError::NonProgressingPage { table: "positions" });
        }
        for position in positions {
            retain_row(retained_rows, limits.maximum_rows)?;
            if unchanged && deferred != 0 {
                continue;
            }
            pending.push(position);
            if pending.len() == page_size {
                stage.insert_page_parallel(SourceDbStageTable::Positions, pending.drain(..))?;
            }
        }
    }
    stage.insert_page_parallel(SourceDbStageTable::Positions, pending)?;
    tracing::info!(changed_ranges, raw_rows, "completed bounded source positions transfer");
    Ok(())
}

fn source_db_position_checkpoint_sql() -> String {
    let row = digest_row_sql(SourceTable::Positions, "position", LEGACY_DIGEST_ENCODING);
    format!(
        "SELECT position.id / {POSITION_CHECKPOINT_WIDTH} * {POSITION_CHECKPOINT_WIDTH} AS first_id,
                count(*)::integer AS row_count,
                min(position.id) AS minimum_id,
                pg_catalog.sha256(pg_catalog.convert_to(pg_catalog.string_agg(
                    pg_catalog.encode(pg_catalog.sha256(
                        {row}
                    ), 'hex'), '' ORDER BY position.id
                ), 'UTF8')) AS digest,
                pg_catalog.array_agg(DISTINCT position.drive_id ORDER BY position.drive_id)
                    FILTER (WHERE position.drive_id IS NOT NULL) AS parent_ids
           FROM public.positions AS position
          WHERE position.car_id = $1
            AND position.id BETWEEN $2 AND $3
          GROUP BY 1
          ORDER BY 1
          LIMIT $4"
    )
}

fn source_db_charge_checkpoint_sql() -> String {
    let row = digest_row_sql(SourceTable::Charges, "charge", LEGACY_DIGEST_ENCODING);
    format!(
        "SELECT charge.id / {POSITION_CHECKPOINT_WIDTH} * {POSITION_CHECKPOINT_WIDTH} AS first_id,
                count(*)::integer AS row_count,
                min(charge.id) AS minimum_id,
                pg_catalog.sha256(pg_catalog.convert_to(pg_catalog.string_agg(
                    pg_catalog.encode(pg_catalog.sha256(
                        {row}
                    ), 'hex'), '' ORDER BY charge.id
                ), 'UTF8')) AS digest,
                pg_catalog.array_agg(DISTINCT charge.charging_process_id ORDER BY charge.charging_process_id)
                    AS parent_ids
           FROM public.charges AS charge
           JOIN public.charging_processes AS process ON process.id = charge.charging_process_id
          WHERE process.car_id = $1
            AND charge.id BETWEEN $2 AND $3
          GROUP BY 1
          ORDER BY 1
          LIMIT $4"
    )
}

const CHARGE_CHECKPOINT_NEXT_ID_SQL: &str = "SELECT min(charge.id) AS next_id
       FROM public.charges AS charge
       JOIN public.charging_processes AS process ON process.id = charge.charging_process_id
      WHERE process.car_id = $1 AND charge.id >= $2";

/// The smaller relations a history projection reads, each with the rows of
/// the selected car (`$1`) it reads. Positions and charge samples are
/// digested in ranges instead.
const REFRESH_BASIS_TABLES: [(SourceTable, &str); 7] = [
    (SourceTable::Cars, "t.id = $1"),
    (
        SourceTable::CarSettings,
        "t.id IN (SELECT car.settings_id FROM public.cars AS car WHERE car.id = $1)",
    ),
    (SourceTable::Settings, "true"),
    (SourceTable::States, "t.car_id = $1"),
    (SourceTable::Updates, "t.car_id = $1"),
    (SourceTable::Addresses, "true"),
    (SourceTable::Geofences, "true"),
];

// The sessions of the car, one digest per row. They are read in ID pages of
// at most this many rows from the one snapshot, so the history's size does not
// decide whether the basis can be read.
const REFRESH_BASIS_SESSION_TABLES: [SourceTable; 2] = [SourceTable::Drives, SourceTable::ChargingProcesses];
const REFRESH_BASIS_SESSION_PAGE_ROWS: usize = 32_768;
// Every address a drive (start, end) or charging process of the car refers to.
const REFRESH_BASIS_ADDRESS_PAGE_ROWS: usize = 3 * REFRESH_BASIS_SESSION_PAGE_ROWS;
const REFRESH_BASIS_REFERENCED_ADDRESSES: &str = "t.id IN (
            SELECT drive.start_address_id FROM public.drives AS drive WHERE drive.car_id = $1
            UNION SELECT drive.end_address_id FROM public.drives AS drive WHERE drive.car_id = $1
            UNION SELECT process.address_id FROM public.charging_processes AS process
                   WHERE process.car_id = $1)";

fn source_db_refresh_basis_rows_sql(table: SourceTable) -> String {
    let row = digest_row_sql(table, "t", LEGACY_DIGEST_ENCODING);
    let filter = match table {
        SourceTable::Addresses => REFRESH_BASIS_REFERENCED_ADDRESSES,
        _ => "t.car_id = $1",
    };
    format!(
        "SELECT t.id::bigint AS id,
                pg_catalog.sha256({row}) AS digest
           FROM public.\"{name}\" AS t
          WHERE {filter} AND t.id > $2::bigint
          ORDER BY t.id
          LIMIT $3::bigint",
        name = table.name(),
    )
}

/// One statement: per table the row count and the digest of its pinned
/// columns in primary-key order, encoded as the range digests are (the legacy
/// encoding, the statement every earlier build ran), and for a table with
/// recorder enum columns its value-encoding digest too.
fn source_db_refresh_basis_tables_sql() -> String {
    let digest = |row: &str| {
        format!(
            "pg_catalog.sha256(pg_catalog.convert_to(COALESCE(pg_catalog.string_agg(
                            pg_catalog.encode(pg_catalog.sha256(
                                {row}
                            ), 'hex'), '' ORDER BY t.id
                        ), ''), 'UTF8'))"
        )
    };
    REFRESH_BASIS_TABLES
        .iter()
        .map(|(table, filter)| {
            let name = table.name();
            let legacy = digest(&digest_row_sql(*table, "t", LEGACY_DIGEST_ENCODING));
            let by_value = if has_recorder_types(*table) {
                digest(&digest_row_sql(*table, "t", REFRESH_DIGEST_ENCODING))
            } else {
                "NULL::pg_catalog.bytea".to_owned()
            };
            format!(
                "SELECT '{name}'::text AS table_name,
                        count(*)::bigint AS row_count,
                        {legacy} AS digest,
                        {by_value} AS value_digest
                   FROM public.\"{name}\" AS t
                  WHERE {filter}"
            )
        })
        .collect::<Vec<_>>()
        .join("\n UNION ALL\n")
}

/// Every row digest of one table, read as ID pages of at most `page_rows`
/// rows. `fetch(after)` returns the next page of rows with an ID above
/// `after`, the first from below every possible ID (`i64::MIN`); a short page
/// ends the table. IDs must be positive and strictly increasing across pages:
/// a page that does not advance is refused instead of repeating forever, and
/// so is a row with an ID of zero or less (the sequence starts at 1), which the
/// basis could not otherwise tell from one that is absent.
async fn collect_row_digest_pages<F, Fut>(
    table: &'static str,
    page_rows: usize,
    mut fetch: F,
) -> Result<Vec<SourceDbRowDigest>, SourceDbReaderError>
where
    F: FnMut(i64) -> Fut,
    Fut: std::future::Future<Output = Result<Vec<SourceDbRowDigest>, SourceDbReaderError>>,
{
    let mut digests: Vec<SourceDbRowDigest> = Vec::new();
    let mut after = i64::MIN;
    loop {
        let page = fetch(after).await?;
        if page.len() > page_rows {
            return Err(SourceDbReaderError::NonProgressingPage { table });
        }
        for row in &page {
            if row.id <= 0 || row.id <= after {
                return Err(SourceDbReaderError::NonProgressingPage { table });
            }
            after = row.id;
        }
        let full = page.len() == page_rows;
        digests.extend(page);
        if !full {
            return Ok(digests);
        }
    }
}

#[cfg(test)]
async fn read_refresh_basis(
    client: &Client,
    selected_car_id: i16,
    limits: SourceDbReadLimits,
    schema_fingerprint: &str,
) -> Result<SourceDbRefreshBasis, SourceDbReaderError> {
    read_refresh_basis_with(client, selected_car_id, limits, schema_fingerprint, None).await
}

/// `stored_charge_ranges`: the charge ranges of the basis being appended to,
/// and how many of its last ranges to digest again. The older ones are kept
/// as they are, so an append-only change costs the tail, not the history.
/// Every other part of the basis is read afresh.
async fn read_refresh_basis_with(
    client: &Client,
    selected_car_id: i16,
    limits: SourceDbReadLimits,
    schema_fingerprint: &str,
    stored_charge_ranges: Option<(&[SourceDbPositionRange], i32)>,
) -> Result<SourceDbRefreshBasis, SourceDbReaderError> {
    const TABLE: &str = "refresh_basis";
    let (start_id, mut charge_ranges) = match stored_charge_ranges {
        Some((stored, window_ranges)) if !stored.is_empty() => {
            let start_id = tail_start_id(stored, window_ranges);
            (start_id, splice_tail_ranges(stored, Vec::new(), start_id))
        }
        _ => (1, Vec::new()),
    };
    let charges = RangeDigestQueries {
        table: "charge_checkpoint",
        next_id_sql: CHARGE_CHECKPOINT_NEXT_ID_SQL.to_owned(),
        window_sql: source_db_charge_checkpoint_sql(),
        ids: start_id..=i32::MAX,
    };
    charge_ranges.extend(
        read_range_digests_in_windows(
            client, selected_car_id, limits, POSITION_CHECKPOINT_WINDOW_RANGES, &charges,
        )
        .await?,
    );
    let reply_deadline = checkpoint_reply_deadline(limits);
    let rows = query_bounded(
        client,
        &source_db_refresh_basis_tables_sql(),
        &[&selected_car_id],
        TABLE,
        SourceReadBudget::new(REFRESH_BASIS_TABLES.len(), MIN_SOURCE_PAGE_BYTES)
            .with_reply_deadline(reply_deadline),
    )
    .await?;
    if rows.len() != REFRESH_BASIS_TABLES.len() {
        return Err(SourceDbReaderError::NonProgressingPage { table: TABLE });
    }
    let mut tables = Vec::with_capacity(rows.len());
    let mut value_tables = Vec::new();
    for (row, (expected, _)) in rows.iter().zip(REFRESH_BASIS_TABLES) {
        let table: String = row.try_get("table_name")?;
        let count = required_i64(row, TABLE, "row_count")?;
        let digest: &[u8] = row.try_get("digest")?;
        let by_value: Option<&[u8]> = row.try_get("value_digest")?;
        if table != expected.name()
            || count < 0
            || digest.len() != 32
            || by_value.is_some() != has_recorder_types(expected)
            || by_value.is_some_and(|by_value| by_value.len() != 32)
        {
            return Err(SourceDbReaderError::NonProgressingPage { table: TABLE });
        }
        let sha256 = |digest: &[u8]| {
            crate::protocol::Sha256Digest::from_bytes(digest.try_into().expect("validated SHA-256 length"))
        };
        if let Some(by_value) = by_value {
            value_tables.push(SourceDbTableDigest { table: table.clone(), rows: count, digest: sha256(by_value) });
        }
        tables.push(SourceDbTableDigest { table, rows: count, digest: sha256(digest) });
    }
    let mut sessions = Vec::with_capacity(REFRESH_BASIS_SESSION_TABLES.len() + 1);
    for table in REFRESH_BASIS_SESSION_TABLES.into_iter().chain([SourceTable::Addresses]) {
        let (page_rows, page_bytes) = if table == SourceTable::Addresses {
            (REFRESH_BASIS_ADDRESS_PAGE_ROWS, 12 * MIN_SOURCE_PAGE_BYTES)
        } else {
            (REFRESH_BASIS_SESSION_PAGE_ROWS, 4 * MIN_SOURCE_PAGE_BYTES)
        };
        let sql = source_db_refresh_basis_rows_sql(table);
        let digests = collect_row_digest_pages(table.name(), page_rows, |after| {
            let sql = &sql;
            async move {
                let limit = i64::try_from(page_rows).expect("page rows fit i64");
                let rows = query_bounded(
                    client,
                    sql,
                    &[&selected_car_id, &after, &limit],
                    table.name(),
                    SourceReadBudget::new(page_rows, page_bytes).with_reply_deadline(reply_deadline),
                )
                .await?;
                let mut page = Vec::with_capacity(rows.len());
                for row in rows {
                    let id = required_i64(&row, table.name(), "id")?;
                    let digest: &[u8] = row.try_get("digest")?;
                    if digest.len() != 32 {
                        return Err(SourceDbReaderError::NonProgressingPage { table: table.name() });
                    }
                    page.push(SourceDbRowDigest {
                        id,
                        digest: crate::protocol::Sha256Digest::from_bytes(
                            digest.try_into().expect("validated SHA-256 length"),
                        ),
                    });
                }
                Ok(page)
            }
        })
        .await?;
        sessions.push(digests);
    }
    let addresses = sessions.pop().expect("address digests");
    let charging_processes = sessions.pop().expect("charging process digests");
    let drives = sessions.pop().expect("drive digests");
    Ok(SourceDbRefreshBasis {
        version: REFRESH_BASIS_VERSION,
        projector: projector_revision(),
        schema: schema_fingerprint.to_owned(),
        charge_ranges,
        tables,
        drives,
        charging_processes,
        addresses,
        value_tables,
    })
}

// The primary-key index finds the next selected-car position, so a gap in the
// shared ID sequence costs one short statement instead of empty windows.
const POSITION_CHECKPOINT_NEXT_ID_SQL: &str = "SELECT min(position.id) AS next_id
       FROM public.positions AS position
      WHERE position.car_id = $1 AND position.id >= $2";

/// The inclusive ID window of the checkpoint statement that starts at the
/// next selected-car position. Windows are aligned to whole ranges, so one
/// range never spans two statements and the digests equal a single pass.
fn position_checkpoint_window(next_id: i32, window_ranges: i32) -> (i32, i32) {
    let first = next_id - next_id.rem_euclid(POSITION_CHECKPOINT_WIDTH);
    let last = first.saturating_add(POSITION_CHECKPOINT_WIDTH * window_ranges - 1);
    (first, last)
}

fn position_checkpoint_statement_timeout_sql(timeout: Duration) -> String {
    format!("SET LOCAL statement_timeout = '{}ms'", timeout.as_millis().max(1))
}

pub(crate) async fn read_source_db_position_checkpoint(
    lease: &ExportedSnapshotLease,
    source: &ReadOnlySource,
    password: &SourceDbPassword,
    selected_car_id: i16,
    limits: SourceDbReadLimits,
    schema_fingerprint: &str,
) -> Result<SourceDbPositionCheckpoint, SourceDbReaderError> {
    // A capped optional probe must not abort the owner's exported transaction.
    let lane = open_snapshot_capture_lane(source, password, lease.snapshot_id(), limits).await?;
    let result = async {
        limit_checkpoint_statements(lane.client(), limits).await?;
        read_position_ranges(lane.client(), selected_car_id, limits).await
    }
    .await;
    let closed = lane.finish().await;
    let mut checkpoint = match (result, closed) {
        (Ok(checkpoint), Ok(())) => checkpoint,
        (Err(error), _) | (_, Err(error)) => return Err(error),
    };
    // The basis is optional and has its own lane on the same snapshot: a
    // failure leaves this checkpoint for position reuse, and the next
    // refresh takes the full path.
    match read_source_db_refresh_basis(lease, source, password, selected_car_id, limits, schema_fingerprint).await {
        Ok(basis) => checkpoint.basis = Some(basis),
        Err(error) => {
            tracing::warn!(%error, "refresh basis unavailable; the next refresh reads the whole history");
        }
    }
    Ok(checkpoint)
}

/// The client-side deadline for one reply to a checkpoint statement.
fn checkpoint_reply_deadline(limits: SourceDbReadLimits) -> Duration {
    limits
        .checkpoint_statement_timeout
        .saturating_add(SOURCE_REPLY_GRACE)
        .min(source_reply_deadline(limits))
}

/// Give the lane its per-statement limit, under the reply deadline of the
/// checkpoint reads that follow it.
async fn limit_checkpoint_statements(
    client: &Client,
    limits: SourceDbReadLimits,
) -> Result<(), SourceDbReaderError> {
    within_source_reply_deadline(
        checkpoint_reply_deadline(limits),
        client.batch_execute(&position_checkpoint_statement_timeout_sql(
            limits.checkpoint_statement_timeout,
        )),
    )
    .await
}

async fn read_source_db_refresh_basis(
    lease: &ExportedSnapshotLease,
    source: &ReadOnlySource,
    password: &SourceDbPassword,
    selected_car_id: i16,
    limits: SourceDbReadLimits,
    schema_fingerprint: &str,
) -> Result<SourceDbRefreshBasis, SourceDbReaderError> {
    read_source_db_refresh_basis_with(lease, source, password, selected_car_id, limits, schema_fingerprint, None)
        .await
}

#[allow(clippy::too_many_arguments)]
async fn read_source_db_refresh_basis_with(
    lease: &ExportedSnapshotLease,
    source: &ReadOnlySource,
    password: &SourceDbPassword,
    selected_car_id: i16,
    limits: SourceDbReadLimits,
    schema_fingerprint: &str,
    stored_charge_ranges: Option<(&[SourceDbPositionRange], i32)>,
) -> Result<SourceDbRefreshBasis, SourceDbReaderError> {
    let lane = open_snapshot_capture_lane(source, password, lease.snapshot_id(), limits).await?;
    let result = async {
        limit_checkpoint_statements(lane.client(), limits).await?;
        read_refresh_basis_with(lane.client(), selected_car_id, limits, schema_fingerprint, stored_charge_ranges)
            .await
    }
    .await;
    let closed = lane.finish().await;
    match (result, closed) {
        (Ok(basis), Ok(())) => Ok(basis),
        (Err(error), _) | (_, Err(error)) => Err(error),
    }
}

async fn read_position_ranges(
    client: &Client,
    selected_car_id: i16,
    limits: SourceDbReadLimits,
) -> Result<SourceDbPositionCheckpoint, SourceDbReaderError> {
    read_position_ranges_in_windows(client, selected_car_id, limits, POSITION_CHECKPOINT_WINDOW_RANGES)
        .await
}

async fn read_position_ranges_in_windows(
    client: &Client,
    selected_car_id: i16,
    limits: SourceDbReadLimits,
    window: i32,
) -> Result<SourceDbPositionCheckpoint, SourceDbReaderError> {
    read_position_ranges_from(client, selected_car_id, limits, window, 1..=i32::MAX).await
}

/// Read a whole checkpoint, its tail, or one earlier aligned position range.
async fn read_position_ranges_from(
    client: &Client,
    selected_car_id: i16,
    limits: SourceDbReadLimits,
    window: i32,
    ids: std::ops::RangeInclusive<i32>,
) -> Result<SourceDbPositionCheckpoint, SourceDbReaderError> {
    let queries = RangeDigestQueries {
        table: "position_checkpoint",
        next_id_sql: POSITION_CHECKPOINT_NEXT_ID_SQL.to_owned(),
        window_sql: source_db_position_checkpoint_sql(),
        ids,
    };
    let ranges = read_range_digests_in_windows(client, selected_car_id, limits, window, &queries).await?;
    Ok(SourceDbPositionCheckpoint {
        version: POSITION_CHECKPOINT_VERSION,
        ranges,
        basis: None,
    })
}

/// The two statements of one windowed range digest: the next ID of the car
/// at or after `$2`, and the ranges of one aligned window `$2..=$3`.
struct RangeDigestQueries {
    table: &'static str,
    next_id_sql: String,
    window_sql: String,
    /// Whole ranges only. A finite end is the last ID of an aligned range.
    ids: std::ops::RangeInclusive<i32>,
}

async fn read_range_digests_in_windows(
    client: &Client,
    selected_car_id: i16,
    limits: SourceDbReadLimits,
    window: i32,
    queries: &RangeDigestQueries,
) -> Result<Vec<SourceDbPositionRange>, SourceDbReaderError> {
    let table = queries.table;
    debug_assert!((1..=i32::MAX / POSITION_CHECKPOINT_WIDTH).contains(&window));
    let max_ranges = MAX_POSITION_CHECKPOINT_RANGES.min(limits.maximum_rows);
    let window_ranges = usize::try_from(window).expect("positive window");
    let lookahead = i64::from(window) + 1;
    // Each statement ends within the configured per-statement limit on the
    // source; the reply deadline outlasts it so the server reports first.
    let reply_deadline = checkpoint_reply_deadline(limits);
    let window_sql = &queries.window_sql;
    let started = std::time::Instant::now();
    let mut statements = 0_u64;
    let mut ranges = Vec::new();
    let mut previous = None;
    let mut from_id = (*queries.ids.start()).max(1);
    let end_id = *queries.ids.end();
    debug_assert_eq!(
        end_id.rem_euclid(POSITION_CHECKPOINT_WIDTH),
        POSITION_CHECKPOINT_WIDTH - 1
    );
    while from_id <= end_id {
        let next = query_bounded(
            client,
            &queries.next_id_sql,
            &[&selected_car_id, &from_id],
            table,
            SourceReadBudget::new(1, MIN_SOURCE_PAGE_BYTES).with_reply_deadline(reply_deadline),
        )
        .await?;
        statements += 1;
        let next_id: Option<i32> = match next.as_slice() {
            [row] => row.try_get("next_id")?,
            _ => return Err(SourceDbReaderError::NonProgressingPage { table }),
        };
        let Some(next_id) = next_id else {
            break;
        };
        if next_id < from_id {
            return Err(SourceDbReaderError::NonProgressingPage { table });
        }
        if next_id > end_id {
            break;
        }
        let (window_first, window_last) = position_checkpoint_window(next_id, window);
        let window_last = window_last.min(end_id);
        let rows = query_bounded(
            client,
            window_sql,
            &[&selected_car_id, &window_first, &window_last, &lookahead],
            table,
            SourceReadBudget::new(window_ranges, MAX_POSITION_CHECKPOINT_BYTES)
                .with_reply_deadline(reply_deadline),
        )
        .await?;
        statements += 1;
        if rows.is_empty() {
            return Err(SourceDbReaderError::NonProgressingPage { table });
        }
        for row in rows {
            let first_id = required_i32(&row, table, "first_id")?;
            let minimum_id = required_i32(&row, table, "minimum_id")?;
            let count = required_i32(&row, table, "row_count")?;
            let digest: &[u8] = row.try_get("digest")?;
            let parents = row.try_get::<_, Option<Vec<i32>>>("parent_ids")?.unwrap_or_default();
            if parents.len() > usize::try_from(count).unwrap_or(0)
                || parents.iter().any(|parent| *parent <= 0)
                || parents.windows(2).any(|pair| pair[0] >= pair[1])
            {
                return Err(SourceDbReaderError::NonProgressingPage { table });
            }
            if minimum_id <= 0
                || first_id < 0
                || first_id % POSITION_CHECKPOINT_WIDTH != 0
                || !(window_first..=window_last).contains(&first_id)
                || previous.is_some_and(|previous| first_id <= previous)
                || !(1..=POSITION_CHECKPOINT_WIDTH).contains(&count)
                || digest.len() != 32
            {
                return Err(SourceDbReaderError::NonProgressingPage { table });
            }
            if ranges.len() == max_ranges {
                return Err(SourceDbReaderError::SourceReadBudgetExceeded {
                    table,
                    limit: SourceBudgetLimit::Rows,
                    maximum: max_ranges,
                });
            }
            previous = Some(first_id);
            ranges.push(SourceDbPositionRange {
                first_id,
                count: u16::try_from(count).expect("validated range width"),
                digest: crate::protocol::Sha256Digest::from_bytes(
                    digest.try_into().expect("validated SHA-256 length"),
                ),
                parents,
            });
        }
        let Some(after) = window_last.checked_add(1) else {
            break;
        };
        from_id = after;
    }
    tracing::info!(
        table,
        ranges = ranges.len(),
        statements,
        duration_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
        "read the source range checkpoint"
    );
    Ok(ranges)
}

/// Over one stored range (`$2..=$3`) of the car (`$1`): the digest and count
/// of its first `$4` rows by ID, as [`source_db_position_checkpoint_sql`]
/// digests a range, and the drives of the rows after them.
fn source_db_position_prefix_sql() -> String {
    let row = digest_row_sql(SourceTable::Positions, "position", LEGACY_DIGEST_ENCODING);
    format!(
        "WITH stored_window AS (
             SELECT position.*, pg_catalog.row_number() OVER (ORDER BY position.id) AS ordinal
               FROM public.positions AS position
              WHERE position.car_id = $1
                AND position.id BETWEEN $2 AND $3)
         SELECT (SELECT pg_catalog.sha256(pg_catalog.convert_to(pg_catalog.string_agg(
                         pg_catalog.encode(pg_catalog.sha256(
                             {row}
                         ), 'hex'), '' ORDER BY position.id
                     ), 'UTF8'))
                   FROM stored_window AS position
                  WHERE position.ordinal <= $4) AS digest,
                (SELECT count(*)::integer FROM stored_window AS position WHERE position.ordinal <= $4) AS prefix_count,
                (SELECT pg_catalog.array_agg(DISTINCT position.drive_id ORDER BY position.drive_id)
                            FILTER (WHERE position.drive_id IS NOT NULL)
                   FROM stored_window AS position
                  WHERE position.ordinal > $4) AS appended_parents"
    )
}

/// A single changed range can cover the end of an old drive and the
/// start of another. Narrow route invalidation only when the saved prefix
/// still matches, and only for exactly the two ranges checked. A later
/// capture, a different view or a restart may invalidate this evidence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct VerifiedRouteAppend {
    before: SourceDbPositionRange,
    after: SourceDbPositionRange,
    appended: Vec<i32>,
}

impl SourceDbPositionCheckpoint {
    /// The common full-path append needs at most one extra 256-row
    /// statement. Failure or a more complex change keeps the broad check.
    pub(crate) async fn verify_route_append(
        &self,
        stored: &Self,
        changes: &SourceDbRefreshChanges,
        client: &Client,
        selected_car_id: i16,
        limits: SourceDbReadLimits,
    ) -> Result<Option<VerifiedRouteAppend>, SourceDbReaderError> {
        let [range] = changes.replaced_position_ranges.as_slice() else { return Ok(None) };
        let (Some(before), Some(after)) = (
            find_range(&stored.ranges, range.first_id),
            find_range(&self.ranges, range.first_id),
        ) else { return Ok(None) };
        if before.parents.is_empty() || after.count <= before.count {
            return Ok(None);
        }
        let appended = appended_parents(client, selected_car_id, limits, &source_db_position_prefix_sql(), range).await?;
        Ok(appended.map(|appended| VerifiedRouteAppend { before: before.clone(), after: after.clone(), appended }))
    }

    /// Session edits still invalidate their own routes even when every
    /// previously recorded position in a shared range stayed the same.
    pub(crate) fn changed_routes(
        &self,
        stored: &Self,
        append: Option<&VerifiedRouteAppend>,
    ) -> Option<Vec<i64>> {
        if self.version != POSITION_CHECKPOINT_VERSION || stored.version != self.version || !self.same_projection(stored) {
            return None;
        }
        let (_, mut drives) = changed_ranges(&self.ranges, &stored.ranges, append);
        drives.extend(changed_rows(&self.basis.as_ref()?.drives, &stored.basis.as_ref()?.drives));
        Some(sorted_ids(drives))
    }
}

async fn appended_parents(
    client: &Client,
    selected_car_id: i16,
    limits: SourceDbReadLimits,
    sql: &str,
    range: &SourceDbReplacedRange,
) -> Result<Option<Vec<i32>>, SourceDbReaderError> {
    let table = "position_prefix";
    let reply_deadline = checkpoint_reply_deadline(limits);
    let last_id = range.first_id.saturating_add(POSITION_CHECKPOINT_WIDTH - 1);
    let prior_count = i64::from(range.prior_count);
    let rows = query_bounded(
        client,
        sql,
        &[&selected_car_id, &range.first_id, &last_id, &prior_count],
        table,
        SourceReadBudget::new(1, MIN_SOURCE_PAGE_BYTES).with_reply_deadline(reply_deadline),
    )
    .await?;
    let [row] = rows.as_slice() else {
        return Err(SourceDbReaderError::NonProgressingPage { table });
    };
    let prefix_count: i32 = row.try_get("prefix_count")?;
    let digest: Option<&[u8]> = row.try_get("digest")?;
    let appended = row.try_get::<_, Option<Vec<i32>>>("appended_parents")?.unwrap_or_default();
    let kept = i64::from(prefix_count) == prior_count && digest == Some(range.prior_digest.as_bytes().as_slice());
    Ok(kept.then_some(appended))
}

/// The drives whose own positions a change added, edited or removed, as
/// opposed to drives that only share a changed range with such rows. A
/// replaced range whose first stored-count rows still digest as stored kept
/// every row it held: only the drives of the rows above them changed. Any
/// other replaced range names every drive it held or holds (an edit inside
/// it cannot be placed more exactly). Drives of a range that appeared or went
/// are named too. Each replaced range costs one statement over at most 256
/// rows, on the snapshot the checkpoint was read from. The flag says whether
/// a stored position was edited or removed, whether or not a drive held it.
pub(crate) async fn read_drives_with_changed_positions(
    client: &Client,
    selected_car_id: i16,
    limits: SourceDbReadLimits,
    changes: &SourceDbRefreshChanges,
) -> Result<(Vec<i64>, bool), SourceDbReaderError> {
    let sql = source_db_position_prefix_sql();
    let mut appended = Vec::with_capacity(changes.replaced_position_ranges.len());
    for range in &changes.replaced_position_ranges {
        appended.push(appended_parents(client, selected_car_id, limits, &sql, range).await?);
    }
    Ok(position_changes(changes, appended))
}

/// `appended` holds the prefix check of each replaced range, in order: the
/// drives of the rows above the stored ones, or `None` when those changed.
fn position_changes(changes: &SourceDbRefreshChanges, appended: Vec<Option<Vec<i32>>>) -> (Vec<i64>, bool) {
    let mut drives = changes.drives_in_new_or_removed_ranges.clone();
    let mut rewritten = changes.removed_position_ranges;
    for (range, appended) in changes.replaced_position_ranges.iter().zip(appended) {
        match appended {
            Some(appended) => drives.extend(appended.into_iter().map(i64::from)),
            None => {
                drives.extend(&range.parents);
                rewritten = true;
            }
        }
    }
    (sorted_ids(drives), rewritten)
}

#[cfg(test)]
#[test]
fn only_an_edited_or_removed_stored_position_is_a_rewrite() {
    let range = |first_id, parents| SourceDbReplacedRange {
        first_id,
        prior_count: 3,
        prior_digest: crate::protocol::Sha256Digest::from_bytes([1; 32]),
        parents,
    };
    let changes = SourceDbRefreshChanges {
        replaced_position_ranges: vec![range(0, vec![]), range(256, vec![1001])],
        ..Default::default()
    };
    // Parked points and a new drive appended above the stored rows.
    assert_eq!(position_changes(&changes, vec![Some(vec![]), Some(vec![1002])]), (vec![1002], false));
    // An old parked row edited, beside the rows of a newer drive.
    assert_eq!(position_changes(&changes, vec![None, Some(vec![1002])]), (vec![1002], true));
    // A stored row of a drive edited, moved or removed.
    assert_eq!(position_changes(&changes, vec![Some(vec![]), None]), (vec![1001], true));
    let removed = SourceDbRefreshChanges { removed_position_ranges: true, ..Default::default() };
    assert_eq!(position_changes(&removed, vec![]), (vec![], true));
}

/// Use the physical capture as the compatibility input with the same
/// decimal and millisecond rules as the direct binary reader.
pub(crate) fn compatibility_position_from_stage(
    row: SourceDbPositionPhysicalV2_2,
) -> Result<SourceDbPosition, SourceDbReaderError> {
    const TABLE: &str = "positions";
    const PG_EPOCH_UNIX_US: i128 = 946_684_800_000_000;
    let unix_ns = (i128::from(row.date_pg_us) + PG_EPOCH_UNIX_US) * 1_000;
    let date = time::OffsetDateTime::from_unix_timestamp_nanos(unix_ns)
        .map_err(|_| SourceDbReaderError::TimestampOutOfRange { table: TABLE, column: "date" })?;
    let date_ms = timestamp_ms(PrimitiveDateTime::new(date.date(), date.time()), TABLE, "date")?;
    let decimal = |value, scale, column| {
        match value {
            ProjectionFixedNumericV2_2::Finite(value) => Decimal::new(value, scale).to_f64(),
            ProjectionFixedNumericV2_2::NaN => None,
        }
        .ok_or(SourceDbReaderError::DecimalOutOfRange { table: TABLE, column })
    };
    let optional = |value: Option<ProjectionFixedNumericV2_2>, scale, column| {
        value.map(|value| decimal(value, scale, column)).transpose()
    };
    Ok(SourceDbPosition {
        id: i64::from(row.id),
        car_id: i64::from(row.car_id),
        drive_id: row.drive_id.map(i64::from),
        date_ms,
        latitude: decimal(row.latitude_e6, 6, "latitude")?,
        longitude: decimal(row.longitude_e6, 6, "longitude")?,
        elevation: row.elevation.map(i64::from),
        speed: row.speed.map(i64::from),
        power: row.power.map(f64::from),
        odometer: row.odometer.map(|value| f64::from_bits(value.0)),
        ideal_battery_range_km: optional(row.ideal_battery_range_km_e2, 2, "ideal_battery_range_km")?,
        est_battery_range_km: optional(row.est_battery_range_km_e2, 2, "est_battery_range_km")?,
        rated_battery_range_km: optional(row.rated_battery_range_km_e2, 2, "rated_battery_range_km")?,
        battery_level: row.battery_level.map(i64::from),
        usable_battery_level: row.usable_battery_level.map(i64::from),
        fan_status: row.fan_status.map(i64::from),
        driver_temp_setting: optional(row.driver_temp_setting_e1, 1, "driver_temp_setting")?,
        passenger_temp_setting: optional(row.passenger_temp_setting_e1, 1, "passenger_temp_setting")?,
        is_climate_on: row.is_climate_on,
        is_rear_defroster_on: row.is_rear_defroster_on,
        is_front_defroster_on: row.is_front_defroster_on,
        outside_temp: optional(row.outside_temp_e1, 1, "outside_temp")?,
        inside_temp: optional(row.inside_temp_e1, 1, "inside_temp")?,
        battery_heater: row.battery_heater,
        battery_heater_on: row.battery_heater_on,
        battery_heater_no_power: row.battery_heater_no_power,
        tpms_pressure_fl: optional(row.tpms_pressure_fl_e1, 1, "tpms_pressure_fl")?,
        tpms_pressure_fr: optional(row.tpms_pressure_fr_e1, 1, "tpms_pressure_fr")?,
        tpms_pressure_rl: optional(row.tpms_pressure_rl_e1, 1, "tpms_pressure_rl")?,
        tpms_pressure_rr: optional(row.tpms_pressure_rr_e1, 1, "tpms_pressure_rr")?,
    })
}

#[cfg(test)]
#[test]
fn position_checkpoint_budget_counts_removed_and_replaced_ranges_once() {
    fn checkpoint(count: usize) -> SourceDbPositionCheckpoint {
        SourceDbPositionCheckpoint {
            version: POSITION_CHECKPOINT_VERSION,
            ranges: (0..count)
                .map(|index| SourceDbPositionRange {
                    first_id: i32::try_from(index).unwrap() * POSITION_CHECKPOINT_WIDTH,
                    count: 1,
                    digest: crate::protocol::Sha256Digest::from_bytes([0; 32]),
                    parents: Vec::new(),
                })
                .collect(),
            basis: None,
        }
    }
    let prior = checkpoint(MAX_CHANGED_POSITION_RANGES + 1);
    assert_eq!(checkpoint(0).bounded_change_count(&prior), None);
    let mut one_replacement = prior.clone();
    one_replacement.ranges[10].digest = crate::protocol::Sha256Digest::from_bytes([1; 32]);
    assert_eq!(one_replacement.bounded_change_count(&prior), Some(1));
    assert_eq!(checkpoint(1).bounded_change_count(&prior), Some(MAX_CHANGED_POSITION_RANGES));
    assert_eq!(prior.bounded_change_count(&prior), Some(0));
}

#[cfg(test)]
fn refresh_basis_checkpoint(ranges: usize, charge_ranges: usize) -> SourceDbPositionCheckpoint {
    // Range i holds rows of drive (or process) 1000 + i; sessions 1000.. exist.
    let range = |index: usize, digest: u8| SourceDbPositionRange {
        first_id: i32::try_from(index).unwrap() * POSITION_CHECKPOINT_WIDTH,
        count: 3,
        digest: crate::protocol::Sha256Digest::from_bytes([digest; 32]),
        parents: vec![1000 + i32::try_from(index).unwrap()],
    };
    let sessions = |count: usize| {
        (0..count)
            .map(|index| SourceDbRowDigest {
                id: 1000 + i64::try_from(index).unwrap(),
                digest: crate::protocol::Sha256Digest::from_bytes([5; 32]),
            })
            .collect()
    };
    SourceDbPositionCheckpoint {
        version: POSITION_CHECKPOINT_VERSION,
        ranges: (0..ranges).map(|index| range(index, 1)).collect(),
        basis: Some(SourceDbRefreshBasis {
            version: REFRESH_BASIS_VERSION,
            projector: projector_revision(),
            schema: "schema-fingerprint".to_owned(),
            charge_ranges: (0..charge_ranges).map(|index| range(index, 2)).collect(),
            tables: REFRESH_BASIS_TABLES
                .iter()
                .map(|(table, _)| SourceDbTableDigest {
                    table: table.name().to_owned(),
                    rows: 4,
                    digest: crate::protocol::Sha256Digest::from_bytes([3; 32]),
                })
                .collect(),
            drives: sessions(ranges),
            charging_processes: sessions(charge_ranges),
            addresses: (1..=3)
                .map(|id| SourceDbRowDigest { id, digest: crate::protocol::Sha256Digest::from_bytes([4; 32]) })
                .collect(),
            value_tables: REFRESH_BASIS_TABLES
                .iter()
                .filter(|(table, _)| has_recorder_types(*table))
                .map(|(table, _)| SourceDbTableDigest {
                    table: table.name().to_owned(),
                    rows: 4,
                    digest: crate::protocol::Sha256Digest::from_bytes([7; 32]),
                })
                .collect(),
        }),
    }
}

/// What a build before the value digests stored for (or reads from) the
/// same rows as `current`: the same `tables`, whose statement is unchanged,
/// and no `value_tables`.
#[cfg(test)]
fn stored_by_a_previous_build(current: &SourceDbPositionCheckpoint) -> SourceDbPositionCheckpoint {
    let mut value = serde_json::to_value(current).unwrap();
    assert!(value["basis"].as_object_mut().unwrap().remove("value_tables").is_some());
    let stored: SourceDbPositionCheckpoint = serde_json::from_value(value).unwrap();
    assert!(stored.basis.as_ref().unwrap().value_tables.is_empty());
    stored
}

/// The basis as the build before the value digests deserialised it: its
/// fields, no `deny_unknown_fields`, and its own copy of `tables`.
#[cfg(test)]
#[derive(serde::Deserialize)]
struct PreviousBuildCheckpoint {
    version: u16,
    ranges: Vec<SourceDbPositionRange>,
    basis: PreviousBuildBasis,
}

#[cfg(test)]
#[derive(serde::Deserialize)]
struct PreviousBuildBasis {
    version: u16,
    projector: String,
    schema: String,
    charge_ranges: Vec<SourceDbPositionRange>,
    tables: Vec<SourceDbTableDigest>,
    drives: Vec<SourceDbRowDigest>,
    charging_processes: Vec<SourceDbRowDigest>,
    #[serde(default)]
    addresses: Vec<SourceDbRowDigest>,
}

/// The tables the previous build names as changed when it reads `current`
/// from the source and compares it with a `stored` basis this build wrote
/// (its comparison: the same header, then `tables` as stored). `None` where
/// it would not compare them at all.
#[cfg(test)]
fn previous_build_changed_tables(
    current: &SourceDbPositionCheckpoint,
    stored: &SourceDbPositionCheckpoint,
) -> Option<Vec<String>> {
    let read = |checkpoint: &SourceDbPositionCheckpoint| -> PreviousBuildCheckpoint {
        serde_json::from_str(&serde_json::to_string(checkpoint).unwrap()).expect("the previous build reads it")
    };
    let (current, stored) = (read(&stored_by_a_previous_build(current)), read(stored));
    let (now, prior) = (&current.basis, &stored.basis);
    if current.version != stored.version
        || now.version != prior.version
        || now.projector != prior.projector
        || now.schema != prior.schema
    {
        return None;
    }
    assert!(
        current.ranges == stored.ranges
            && now.charge_ranges == prior.charge_ranges
            && now.drives == prior.drives
            && now.charging_processes == prior.charging_processes
            && now.addresses == prior.addresses,
        "only the tables differ in these cases"
    );
    let mut tables: Vec<String> = now
        .tables
        .iter()
        .filter(|table| !prior.tables.contains(table))
        .chain(prior.tables.iter().filter(|table| !now.tables.iter().any(|now| now.table == table.table)))
        .map(|table| table.table.clone())
        .collect();
    tables.sort_unstable();
    tables.dedup();
    Some(tables)
}

/// `checkpoint` as read after a restore of the same rows: every enum table's
/// legacy digest moves with the new enum OIDs, its value digest does not.
#[cfg(test)]
fn restored_with_new_enum_oids(checkpoint: &SourceDbPositionCheckpoint, marker: u8) -> SourceDbPositionCheckpoint {
    let mut restored = checkpoint.clone();
    let basis = restored.basis.as_mut().unwrap();
    for table in &mut basis.tables {
        if basis.value_tables.iter().any(|value| value.table == table.table) {
            table.digest = crate::protocol::Sha256Digest::from_bytes([marker; 32]);
        }
    }
    restored
}

/// The digest encoding casts the recorder enums, and nothing else, to text;
/// its legacy form is the statement every earlier build ran.
#[cfg(test)]
#[test]
fn only_recorder_enum_columns_change_their_digest_encoding() {
    let all = [
        SourceTable::Cars,
        SourceTable::CarSettings,
        SourceTable::Settings,
        SourceTable::Drives,
        SourceTable::Positions,
        SourceTable::ChargingProcesses,
        SourceTable::Charges,
        SourceTable::Addresses,
        SourceTable::Geofences,
        SourceTable::States,
        SourceTable::Updates,
    ];
    for table in all {
        let names = crate::source_db_schema::pinned_source_columns(table)
            .map(|(column, _)| format!("t.\"{column}\""))
            .collect::<Vec<_>>()
            .join(", ");
        assert_eq!(
            digest_row_sql(table, "t", LEGACY_DIGEST_ENCODING),
            format!("pg_catalog.record_send(ROW({names}))"),
            "the legacy encoding is the original statement"
        );
        let current = digest_row_sql(table, "t", REFRESH_DIGEST_ENCODING);
        let casts = current.matches("::pg_catalog.text").count();
        let enums = crate::source_db_schema::pinned_source_columns(table)
            .filter(|(_, value_type)| value_type.is_recorder_type())
            .count();
        assert_eq!(casts, enums, "{current}");
        let in_tables = REFRESH_BASIS_TABLES.iter().any(|(basis, _)| *basis == table);
        // Ranges and per-row digests keep the bytes of the legacy encoding,
        // so a stored basis stays comparable for every part but the tables.
        assert!(enums == 0 || in_tables, "{} has enum columns outside the table digests", table.name());
    }
    assert!(digest_row_sql(SourceTable::Geofences, "t", REFRESH_DIGEST_ENCODING)
        .contains("t.\"billing_type\"::pg_catalog.text"));
    assert!(digest_row_sql(SourceTable::States, "t", REFRESH_DIGEST_ENCODING).contains("t.\"state\"::pg_catalog.text"));
    assert_eq!(
        digest_row_sql(SourceTable::Settings, "t", REFRESH_DIGEST_ENCODING).matches("::pg_catalog.text").count(),
        4
    );
    // `digest` keeps the legacy statement; the value digest is extra.
    let sql = source_db_refresh_basis_tables_sql();
    assert_eq!(sql.matches("AS value_digest").count(), REFRESH_BASIS_TABLES.len());
    assert_eq!(sql.matches("NULL::pg_catalog.bytea AS value_digest").count(), REFRESH_BASIS_TABLES.len() - 3);
    assert!(!sql.contains("NULL::bytea"), "{sql}");
    for (table, _) in REFRESH_BASIS_TABLES.iter() {
        let legacy = digest_row_sql(*table, "t", LEGACY_DIGEST_ENCODING);
        let digest_column = sql
            .split("UNION ALL")
            .find(|part| part.contains(&format!("'{}'::text", table.name())))
            .and_then(|part| part.split(" AS digest,").next().map(str::to_owned))
            .unwrap();
        assert!(digest_column.contains(&legacy), "{digest_column}");
    }
    for sql in [
        source_db_position_checkpoint_sql(),
        source_db_charge_checkpoint_sql(),
        source_db_position_prefix_sql(),
        source_db_refresh_basis_rows_sql(SourceTable::Drives),
        source_db_refresh_basis_rows_sql(SourceTable::ChargingProcesses),
        source_db_refresh_basis_rows_sql(SourceTable::Addresses),
    ] {
        assert!(!sql.contains("::pg_catalog.text"), "{sql}");
    }
}

/// A downgrade: the previous build reads a basis this build wrote, ignores
/// the value digests and compares `tables` as it always did. An unchanged
/// source is unchanged; an edit is still named.
#[cfg(test)]
#[test]
fn a_previous_build_reads_this_builds_basis_of_an_unchanged_source_as_unchanged() {
    let written = refresh_basis_checkpoint(5, 1);
    assert_eq!(previous_build_changed_tables(&written, &written), Some(Vec::new()));
    let geofences = SourceTable::Geofences.name();
    let mut edited = written.clone();
    for table in &mut edited.basis.as_mut().unwrap().tables {
        if table.table == geofences {
            table.digest = crate::protocol::Sha256Digest::from_bytes([8; 32]);
        }
    }
    assert_eq!(previous_build_changed_tables(&edited, &written), Some(vec![geofences.to_owned()]));
}

/// An upgrade over a basis the previous build stored compares `tables` (no
/// change), and the refresh records the value digests once, so a restore of
/// the same rows right after it compares by value and is no change either.
/// A real edit is still named, and is not recorded by this path.
#[cfg(test)]
#[test]
fn an_upgrade_records_the_value_digests_so_an_identical_restore_reads_no_change() {
    let upgraded = refresh_basis_checkpoint(5, 1);
    let stored = stored_by_a_previous_build(&upgraded);
    assert_eq!(upgraded.refresh_changes(&stored), Some(SourceDbRefreshChanges::default()));
    assert_eq!(upgraded.reusable_change_count(&stored), Some(0), "the archive stays reusable");
    let recorded = stored.with_table_digests_of(&upgraded).expect("value digests to record");
    assert_eq!(recorded, upgraded);
    assert_eq!(recorded.with_table_digests_of(&upgraded), None, "recorded once");

    let restored = restored_with_new_enum_oids(&upgraded, 9);
    assert_eq!(restored.refresh_changes(&recorded), Some(SourceDbRefreshChanges::default()));
    let tables = |changes: Option<SourceDbRefreshChanges>| changes.unwrap().tables;
    assert_eq!(tables(restored.refresh_changes(&stored)), ["geofences", "settings", "states"], "unrecorded");
    // The restore's legacy digests are recorded too: a downgrade after it
    // also reads no change.
    let after_restore = recorded.with_table_digests_of(&restored).expect("new legacy digests");
    assert_eq!(previous_build_changed_tables(&restored, &after_restore), Some(Vec::new()));
    assert_eq!(previous_build_changed_tables(&restored, &recorded).unwrap().len(), 3);

    // An enum value edit moves both digests and is named by value.
    let geofences = SourceTable::Geofences.name();
    let mut edited = restored.clone();
    let basis = edited.basis.as_mut().unwrap();
    for table in basis.tables.iter_mut().chain(basis.value_tables.iter_mut()) {
        if table.table == geofences {
            table.digest = crate::protocol::Sha256Digest::from_bytes([8; 32]);
        }
    }
    assert_eq!(tables(edited.refresh_changes(&after_restore)), [geofences]);
    assert_eq!(tables(edited.refresh_changes(&stored)), ["geofences", "settings", "states"]);
    assert_eq!(after_restore.with_table_digests_of(&edited), None, "a change is not recorded here");
    let mut cars = upgraded.clone();
    cars.basis.as_mut().unwrap().tables[0].digest = crate::protocol::Sha256Digest::from_bytes([8; 32]);
    assert_eq!(tables(cars.refresh_changes(&recorded)), [SourceTable::Cars.name()]);
    assert_eq!(tables(cars.refresh_changes(&stored)), [SourceTable::Cars.name()]);

    // A basis of this build round-trips with its value digests.
    let json = serde_json::to_string(&upgraded).unwrap();
    assert!(json.contains("\"value_tables\""));
    assert_eq!(serde_json::from_str::<SourceDbPositionCheckpoint>(&json).unwrap(), upgraded);
}

/// A large history with three drives appended across many 256-ID ranges.
#[cfg(test)]
pub(crate) fn handback_checkpoints(old: usize, added: usize) -> (SourceDbPositionCheckpoint, SourceDbPositionCheckpoint) {
    let mut current = refresh_basis_checkpoint(3, 0);
    current.ranges = (0..old + added).map(|index| SourceDbPositionRange {
        first_id: i32::try_from(index + 1).unwrap() * POSITION_CHECKPOINT_WIDTH,
        count: 256,
        digest: crate::protocol::Sha256Digest::from_bytes([1; 32]),
        parents: if index < old { vec![] } else { vec![1000 + i32::try_from((index - old) * 3 / added).unwrap()] },
    }).collect();
    let mut stored = current.clone();
    stored.ranges.truncate(old);
    let prior = stored.basis.as_mut().unwrap();
    prior.drives.clear();
    prior.addresses.pop();
    // A real edit moves a table's digest in both encodings.
    for table in prior.tables.iter_mut().chain(prior.value_tables.iter_mut()) {
        if [SourceTable::Addresses.name(), SourceTable::States.name()].contains(&table.table.as_str()) {
            table.digest = crate::protocol::Sha256Digest::from_bytes([0; 32]);
        }
    }
    (stored, current)
}

#[cfg(test)]
#[test]
fn handback_view_budget_handles_long_drives_but_bounds_large_changes() {
    for added in [65, 76, 99, 128, 129, 4096] {
        let (prior, current) = handback_checkpoints(55_220 - 13 - added, added);
        assert_eq!(current.basis_rows(), 55_220);
        assert!(current.history_rows() > 250_000);
        let changes = current.refresh_changes(&prior).unwrap();
        assert_eq!((changes.position_ranges, changes.charge_ranges, changes.tables.len()), (added, 0, 2));
        assert_eq!(changes.drives, [1000, 1001, 1002]);
        assert!(changes.charging_processes.is_empty());
        assert_eq!(changes.addresses, [3]);
        assert_eq!(changes.within_incremental_bounds(), added <= 128);
        assert_eq!(current.reusable_change_count(&prior), None, "archive reuse keeps its own cap");
    }
    let charges = SourceDbRefreshChanges { charge_ranges: 65, ..Default::default() };
    assert!(!charges.within_incremental_bounds());
}

#[cfg(test)]
#[test]
fn route_append_evidence_matches_both_snapshots_and_never_masks_other_edits() {
    let digest = |n| crate::protocol::Sha256Digest::from_bytes([n; 32]);
    let mut before = refresh_basis_checkpoint(2, 0);
    before.ranges[0].parents.push(1001);
    let mut after = before.clone();
    after.ranges[0].count += 1;
    after.ranges[0].digest = digest(6);
    let proof = VerifiedRouteAppend {
        before: before.ranges[0].clone(),
        after: after.ranges[0].clone(),
        appended: vec![1001],
    };
    let affected = |a: &SourceDbPositionCheckpoint, b: &SourceDbPositionCheckpoint| {
        b.changed_routes(a, Some(&proof)).unwrap()
    };
    assert_eq!(affected(&before, &after), [1001]);
    assert_eq!(after.changed_routes(&before, None).unwrap(), [1000, 1001]);
    assert_eq!(after.refresh_changes(&before).unwrap().drives, [1000, 1001]);

    let mut other = before.clone();
    other.ranges[0].digest = digest(9);
    assert_eq!(affected(&other, &after), [1000, 1001]);
    other = after.clone();
    other.ranges[0].digest = digest(9);
    assert_eq!(affected(&before, &other), [1000, 1001]);

    other = after.clone();
    other.basis.as_mut().unwrap().drives[0].digest = digest(8);
    assert_eq!(affected(&before, &other), [1000, 1001]);
    other = after.clone();
    other.ranges[1].parents.push(1000);
    other.ranges[1].digest = digest(8);
    assert_eq!(affected(&before, &other), [1000, 1001]);
    other.basis.as_mut().unwrap().schema.push_str("-other");
    assert!(other.changed_routes(&before, Some(&proof)).is_none());
}

#[cfg(test)]
#[test]
fn refresh_changes_name_the_sessions_each_change_affects() {
    let stored = refresh_basis_checkpoint(200, 10);
    assert!(refresh_basis_checkpoint(200, 10).refresh_changes(&stored).unwrap().is_empty());
    assert_eq!(stored.basis_rows(), 200 + 10 + REFRESH_BASIS_TABLES.len() + 200 + 10 + 3);

    // An edited old position range names only the drive its rows belong to.
    let mut edited = stored.clone();
    edited.ranges[3].digest = crate::protocol::Sha256Digest::from_bytes([9; 32]);
    assert_eq!(
        edited.refresh_changes(&stored),
        Some(SourceDbRefreshChanges {
            position_ranges: 1,
            drives: vec![1003],
            position_windows: vec![3 * POSITION_CHECKPOINT_WIDTH],
            replaced_position_ranges: vec![SourceDbReplacedRange {
                first_id: 3 * POSITION_CHECKPOINT_WIDTH,
                prior_count: 3,
                prior_digest: crate::protocol::Sha256Digest::from_bytes([1; 32]),
                parents: vec![1003],
            }],
            ..Default::default()
        }),
    );
    let changes = edited.refresh_changes(&stored).unwrap();
    assert!(changes.touches_position(Some(3 * 256 + 255)) && changes.touches_position(Some(3 * 256)));
    assert!(!changes.touches_position(Some(4 * 256)) && !changes.touches_position(None));

    // An appended drive and charge: the new drive and process rows, their new
    // ranges, and the previous last range that the new rows joined.
    let mut appended = stored.clone();
    appended.ranges[199].digest = crate::protocol::Sha256Digest::from_bytes([8; 32]);
    appended.ranges[199].parents.push(1200);
    appended.ranges.push(SourceDbPositionRange {
        first_id: 200 * POSITION_CHECKPOINT_WIDTH,
        count: 256,
        digest: crate::protocol::Sha256Digest::from_bytes([8; 32]),
        parents: vec![1200],
    });
    let basis = appended.basis.as_mut().unwrap();
    basis.drives.push(SourceDbRowDigest { id: 1200, digest: crate::protocol::Sha256Digest::from_bytes([5; 32]) });
    basis.charging_processes.push(SourceDbRowDigest {
        id: 1010,
        digest: crate::protocol::Sha256Digest::from_bytes([5; 32]),
    });
    basis.charge_ranges.push(SourceDbPositionRange {
        first_id: 10 * POSITION_CHECKPOINT_WIDTH,
        count: 2,
        digest: crate::protocol::Sha256Digest::from_bytes([8; 32]),
        parents: vec![1010],
    });
    basis.tables[3].rows += 1;
    let states = REFRESH_BASIS_TABLES[3].0.name();
    basis.value_tables.iter_mut().filter(|table| table.table == states).for_each(|table| table.rows += 1);
    assert_eq!(
        appended.refresh_changes(&stored),
        Some(SourceDbRefreshChanges {
            position_ranges: 2,
            charge_ranges: 1,
            tables: vec![REFRESH_BASIS_TABLES[3].0.name().to_owned()],
            drives: vec![1199, 1200],
            charging_processes: vec![1010],
            position_windows: vec![199 * POSITION_CHECKPOINT_WIDTH, 200 * POSITION_CHECKPOINT_WIDTH],
            addresses: Vec::new(),
            // The previous last range is checked for rows kept as stored;
            // the new range's drive gained positions.
            replaced_position_ranges: vec![SourceDbReplacedRange {
                first_id: 199 * POSITION_CHECKPOINT_WIDTH,
                prior_count: 3,
                prior_digest: crate::protocol::Sha256Digest::from_bytes([1; 32]),
                parents: vec![1199, 1200],
            }],
            drives_in_new_or_removed_ranges: vec![1200],
            removed_position_ranges: false,
        }),
    );

    // A deleted charging process and its samples: the stored parents name it.
    let mut deleted = stored.clone();
    let basis = deleted.basis.as_mut().unwrap();
    basis.charge_ranges.remove(4);
    basis.charging_processes.remove(4);
    assert_eq!(
        deleted.refresh_changes(&stored),
        Some(SourceDbRefreshChanges { charge_ranges: 1, charging_processes: vec![1004], ..Default::default() }),
    );
    // An edited drive row alone names that drive.
    let mut drive_row = stored.clone();
    drive_row.basis.as_mut().unwrap().drives[7].digest = crate::protocol::Sha256Digest::from_bytes([6; 32]);
    assert_eq!(drive_row.refresh_changes(&stored).unwrap().drives, [1007]);
    let mut gone = stored.clone();
    gone.ranges.clear();
    let gone = gone.refresh_changes(&stored).unwrap();
    assert_eq!(gone.position_ranges, 200);
    assert!(gone.may_rewrite_positions() && gone.removed_position_ranges);
    assert_eq!(gone.drives_in_new_or_removed_ranges.len(), 200, "the drives of removed ranges lost positions");
    // An edited, added or dropped referenced address is named by its ID.
    let mut addresses = stored.clone();
    let basis = addresses.basis.as_mut().unwrap();
    basis.addresses[0].digest = crate::protocol::Sha256Digest::from_bytes([6; 32]);
    basis.addresses.remove(2);
    basis.addresses.push(SourceDbRowDigest { id: 9, digest: crate::protocol::Sha256Digest::from_bytes([4; 32]) });
    assert_eq!(addresses.refresh_changes(&stored).unwrap().addresses, [1, 3, 9]);
}

/// I11 fix round: an archive staged under another projection revision, basis
/// layout or source schema is never reused, even when every raw range digest
/// matches: its decoded rows are what an earlier decoder produced, so a
/// deliberate revision would publish them again under the new revision.
#[cfg(test)]
#[test]
fn deferred_positions_require_the_same_shape_and_projection() {
    let prior = refresh_basis_checkpoint(3, 2);
    let mut current = prior.clone();
    current.ranges[1].digest = crate::protocol::Sha256Digest::of_bytes(b"corrected");
    let expected = u64::from(prior.ranges[0].count) + u64::from(prior.ranges[2].count);
    assert!(expected > 0);
    assert_eq!(current.deferred_positions(&prior), expected);
    current.ranges[1].count += 1;
    assert_eq!(current.deferred_positions(&prior), 0);
    current.ranges[1].count -= 1;
    current.basis.as_mut().unwrap().projector = "changed".to_owned();
    assert_eq!(current.deferred_positions(&prior), 0);
    current = prior.clone();
    current.ranges.pop();
    assert_eq!(current.deferred_positions(&prior), 0);
    assert_eq!(prior.deferred_positions(&current), 0);
}

#[cfg(test)]
#[test]
fn an_archive_of_another_projection_revision_is_never_reused() {
    let stored = refresh_basis_checkpoint(70, 2);
    let current = refresh_basis_checkpoint(70, 2);
    assert!(current.same_projection(&stored));
    assert_eq!(current.reusable_change_count(&stored), Some(0), "the same projection reuses the archive");
    let mut earlier = stored.clone();
    earlier.basis.as_mut().unwrap().projector = projector_revision_for(HISTORY_PROJECTION_REVISION - 1);
    assert_eq!(current.bounded_change_count(&earlier), Some(0), "the raw ranges alone still match");
    assert!(!current.same_projection(&earlier));
    assert_eq!(current.reusable_change_count(&earlier), None, "another projection revision captures afresh");
    let mut later = stored.clone();
    later.basis.as_mut().unwrap().projector = projector_revision_for(HISTORY_PROJECTION_REVISION + 1);
    assert_eq!(current.reusable_change_count(&later), None);
    let mut schema = stored.clone();
    schema.basis.as_mut().unwrap().schema = "another-schema".to_owned();
    assert_eq!(current.reusable_change_count(&schema), None, "another source schema captures afresh");
    let mut layout = stored.clone();
    layout.basis.as_mut().unwrap().version = REFRESH_BASIS_VERSION - 1;
    assert_eq!(current.reusable_change_count(&layout), None, "another basis layout captures afresh");
    let mut bare = stored.clone();
    bare.basis = None;
    assert_eq!(current.reusable_change_count(&bare), None, "an archive without a basis proves nothing");
    assert_eq!(bare.reusable_change_count(&stored), None);
}

#[cfg(test)]
fn repeat_capture_fixture(
    root: &Path,
    car: i16,
    ids: &[i32],
    checkpoint: SourceDbPositionCheckpoint,
) -> HistoryPositionReuse {
    let mut stage =
        SourceDbStage::create_physical_v3(root, SourceDbStageLimits::default()).unwrap();
    stage
        .insert(
            SourceDbStageTable::Cars,
            101,
            &serde_json::json!({
                "id": 101, "eid": 2, "vid": 1, "settings_id": 1, "display_priority": 1,
                "inserted_at_pg_us": 123, "updated_at_pg_us": 123
            }),
        )
        .unwrap();
    for id in ids {
        stage
            .insert(
                SourceDbStageTable::Positions,
                i64::from(*id),
                &serde_json::json!({
                    "id": id, "car_id": car, "date_pg_us": 123,
                    "latitude_e6": {"Finite": -38012345}, "longitude_e6": {"Finite": 15003001}
                }),
            )
            .unwrap();
    }
    stage.seal().unwrap();
    HistoryPositionReuse {
        checkpoint,
        stage: crate::source_db_stage::OwnedSourceDbStage::new(stage),
    }
}

#[cfg(test)]
#[test]
fn repeat_capture_requires_the_whole_current_basis_and_the_same_limits() {
    let root = crate::private_tempdir().unwrap();
    let current = refresh_basis_checkpoint(2, 1);
    let prior = repeat_capture_fixture(
        root.path(),
        101,
        &[1, 5, 17, 256, 350, 511],
        current.clone(),
    );
    let limits = SourceDbStageLimits::default();
    let matches = |snapshot: &SourceDbPositionCheckpoint| {
        prior.matches_capture(snapshot, 101, limits).unwrap()
    };
    assert!(matches(&current));
    for changed in [
        SourceDbStageLimits {
            max_rows: limits.max_rows - 1,
            ..limits
        },
        SourceDbStageLimits {
            max_stage_bytes: limits.max_stage_bytes / 2,
            ..limits
        },
        SourceDbStageLimits {
            minimum_free_bytes: limits.minimum_free_bytes + 1,
            ..limits
        },
    ] {
        assert!(!prior.matches_capture(&current, 101, changed).unwrap());
    }
    let changed = crate::protocol::Sha256Digest::from_bytes([42; 32]);
    for edit in [
        (|basis: &mut SourceDbRefreshBasis, digest| basis.charge_ranges[0].digest = digest)
            as fn(&mut SourceDbRefreshBasis, crate::protocol::Sha256Digest),
        |basis, digest| basis.drives[0].digest = digest,
        |basis, digest| basis.charging_processes[0].digest = digest,
        |basis, digest| basis.addresses[0].digest = digest,
        |basis, digest| basis.tables[0].digest = digest,
        |basis, _| basis.projector = "earlier".to_owned(),
        |basis, _| basis.schema = "other".to_owned(),
    ] {
        let mut snapshot = current.clone();
        edit(snapshot.basis.as_mut().unwrap(), changed);
        assert!(!matches(&snapshot));
    }
    let mut edited = current.clone();
    edited.ranges[0].digest = changed;
    assert!(!matches(&edited));
    let mut legacy = current;
    legacy.basis = None;
    let bare = repeat_capture_fixture(root.path(), 101, &[], legacy.clone());
    assert!(!bare.matches_capture(&legacy, 101, limits).unwrap());
}

#[cfg(test)]
#[test]
fn repeat_capture_rejects_wrong_cars_and_missing_misplaced_or_extra_positions() {
    let root = crate::private_tempdir().unwrap();
    let limits = SourceDbStageLimits::default();
    let check = |car, selected, ranges, ids: &[i32]| {
        let snapshot = refresh_basis_checkpoint(ranges, 0);
        let prior = repeat_capture_fixture(root.path(), car, ids, snapshot.clone());
        prior.matches_capture(&snapshot, selected, limits)
    };
    assert!(check(101, 101, 0, &[]).unwrap());
    assert!(check(101, 102, 0, &[]).is_err());
    assert!(check(101, 101, 0, &[1]).is_err());
    assert!(check(102, 101, 1, &[1, 2, 3]).is_err());
    assert!(check(101, 101, 1, &[1, 2]).is_err());
    assert!(check(101, 101, 1, &[1, 2, 256]).is_err());
    assert!(check(101, 101, 1, &[1, 2, 3, 4]).is_err());
    assert!(check(101, 101, 2, &[1, 2, 3, 4, 260, 261]).is_err());
}

#[cfg(test)]
#[test]
fn range_parents_do_not_change_a_ranges_identity_for_reuse() {
    let stored = refresh_basis_checkpoint(70, 0);
    let mut without_parents = stored.clone();
    for range in &mut without_parents.ranges {
        range.parents.clear();
    }
    assert_eq!(without_parents.bounded_change_count(&stored), Some(0));
    assert!(without_parents.ranges.iter().all(|range| stored.has_range(range)));
}

#[cfg(test)]
#[test]
fn refresh_changes_need_the_same_basis_revision_on_both_sides() {
    let stored = refresh_basis_checkpoint(5, 1);
    let mut without = stored.clone();
    without.basis = None;
    assert_eq!(without.refresh_changes(&stored), None);
    assert_eq!(stored.refresh_changes(&without), None);
    for change in [
        |basis: &mut SourceDbRefreshBasis| basis.projector.push('x'),
        |basis: &mut SourceDbRefreshBasis| basis.schema.push('x'),
        |basis: &mut SourceDbRefreshBasis| basis.version += 1,
    ] {
        let mut current = stored.clone();
        change(current.basis.as_mut().unwrap());
        assert_eq!(current.refresh_changes(&stored), None);
    }
    let mut other_version = stored.clone();
    other_version.version += 1;
    assert_eq!(other_version.refresh_changes(&stored), None);
}

/// R2-4: a car with more drives than one page reads back whole, in order.
#[cfg(test)]
#[tokio::test]
async fn row_digests_are_read_in_pages_beyond_one_pages_rows() {
    const PAGE: usize = REFRESH_BASIS_SESSION_PAGE_ROWS;
    let total = PAGE * 2 + 5;
    let calls = std::cell::RefCell::new(Vec::new());
    let digests = collect_row_digest_pages("drives", PAGE, |after| {
        calls.borrow_mut().push(after);
        // Sparse, increasing IDs: every third ID is a drive of the car.
        let page = (1..)
            .map(|index: i64| index * 3)
            .filter(|id| *id > after)
            .take(PAGE)
            .take_while(|id| (*id as usize) <= total * 3)
            .map(|id| SourceDbRowDigest {
                id,
                digest: crate::protocol::Sha256Digest::from_bytes([1; 32]),
            })
            .collect::<Vec<_>>();
        async move { Ok(page) }
    })
    .await
    .expect("more rows than one page");
    assert_eq!(digests.len(), total);
    assert!(digests.windows(2).all(|pair| pair[0].id < pair[1].id));
    assert_eq!(calls.borrow().len(), 3, "two full pages and a short one");
    assert_eq!(calls.borrow()[1], PAGE as i64 * 3, "the next page starts after the last ID");

    // An exact multiple of the page ends on one empty page, not a loop.
    let exact = collect_row_digest_pages("drives", 2, |after| {
        let page = rows_above(&[1, 2, 3, 4], after, 2);
        async move { Ok(page) }
    })
    .await
    .unwrap();
    assert_eq!(exact.len(), 4);
}

/// What the SQL does: the rows of `ids` above `after`, in order, at most `limit`.
#[cfg(test)]
fn rows_above(ids: &[i64], after: i64, limit: usize) -> Vec<SourceDbRowDigest> {
    ids.iter()
        .filter(|id| **id > after)
        .take(limit)
        .map(|id| SourceDbRowDigest {
            id: *id,
            digest: crate::protocol::Sha256Digest::from_bytes([1; 32]),
        })
        .collect()
}

/// R4-6: the first page starts below every ID, so a row with an ID of zero or
/// less comes back and is refused, not left out of the basis unseen.
#[cfg(test)]
#[tokio::test]
async fn a_row_with_a_non_positive_id_is_refused_not_skipped() {
    let first_after = std::cell::Cell::new(None);
    let refused = collect_row_digest_pages("drives", 2, |after| {
        first_after.set(first_after.get().or(Some(after)));
        let page = rows_above(&[0, 1, 2], after, 2);
        async move { Ok(page) }
    })
    .await;
    assert_eq!(first_after.get(), Some(i64::MIN));
    assert!(matches!(refused, Err(SourceDbReaderError::NonProgressingPage { table: "drives" })));
    let negative = collect_row_digest_pages("drives", 2, |after| {
        let page = rows_above(&[-5, 1], after, 2);
        async move { Ok(page) }
    })
    .await;
    assert!(matches!(negative, Err(SourceDbReaderError::NonProgressingPage { table: "drives" })));
    let fine = collect_row_digest_pages("drives", 2, |after| {
        let page = rows_above(&[1, 2, 3], after, 2);
        async move { Ok(page) }
    })
    .await
    .unwrap();
    assert_eq!(fine.iter().map(|row| row.id).collect::<Vec<_>>(), [1, 2, 3]);
}

#[cfg(test)]
#[tokio::test]
async fn a_page_that_does_not_advance_is_refused() {
    let stuck = collect_row_digest_pages("drives", 2, |_| async {
        Ok(vec![
            SourceDbRowDigest { id: 7, digest: crate::protocol::Sha256Digest::from_bytes([1; 32]) },
            SourceDbRowDigest { id: 8, digest: crate::protocol::Sha256Digest::from_bytes([1; 32]) },
        ])
    })
    .await;
    assert!(matches!(stuck, Err(SourceDbReaderError::NonProgressingPage { table: "drives" })));
    let zero = collect_row_digest_pages("drives", 2, |_| async {
        Ok(vec![SourceDbRowDigest { id: 0, digest: crate::protocol::Sha256Digest::from_bytes([1; 32]) }])
    })
    .await;
    assert!(matches!(zero, Err(SourceDbReaderError::NonProgressingPage { table: "drives" })));
}

#[cfg(test)]
#[test]
fn session_digest_statements_page_by_id() {
    for table in [SourceTable::Drives, SourceTable::ChargingProcesses, SourceTable::Addresses] {
        let sql = source_db_refresh_basis_rows_sql(table);
        assert!(sql.contains("t.id > $2::bigint") && sql.contains("LIMIT $3::bigint"), "{sql}");
        assert!(sql.find("ORDER BY t.id").unwrap() < sql.find("LIMIT").unwrap(), "{sql}");
    }
}

/// I11: a change of build alone keeps the checkpoint and the kept archive.
#[cfg(test)]
#[test]
fn the_projector_revision_follows_the_projection_revision_not_the_build() {
    assert!(!projector_revision().contains(env!("CARGO_PKG_VERSION")), "no version string");
    if let Some(commit) = crate::source_commit() {
        assert!(!projector_revision().contains(commit), "no source commit");
    }
    // Pin the earlier build's key independently of the current formatter.
    let mut checkpoint = serde_json::to_value(refresh_basis_checkpoint(5, 1)).unwrap();
    checkpoint["basis"]["projector"] = format!("projection-{HISTORY_PROJECTION_REVISION}/refresh-basis-2").into();
    let stored: SourceDbPositionCheckpoint = serde_json::from_value(checkpoint).unwrap();
    let upgraded = refresh_basis_checkpoint(5, 1);
    assert!(upgraded.refresh_changes(&stored).expect("comparable after an upgrade").is_empty());
    assert_eq!(upgraded.reusable_change_count(&stored), Some(0));

    // A start from revision 8 rebuilds; an immediate repeat does not.
    let mut revision_8 = stored.clone();
    revision_8.basis.as_mut().unwrap().projector = "projection-8/refresh-basis-2".to_owned();
    assert_eq!(upgraded.refresh_changes(&revision_8), None);
    assert_eq!(upgraded.reusable_change_count(&revision_8), None);
    assert_eq!(upgraded.basis.as_ref().unwrap().projector, "projection-9/refresh-basis-2");
    let committed: SourceDbPositionCheckpoint =
        serde_json::from_value(serde_json::to_value(&upgraded).unwrap()).unwrap();
    assert!(upgraded.refresh_changes(&committed).expect("comparable on a repeat").is_empty());
    assert_eq!(upgraded.reusable_change_count(&committed), Some(0));

    // A deliberate bump (either way) is no comparable basis: one full pass.
    for other in [HISTORY_PROJECTION_REVISION + 1, HISTORY_PROJECTION_REVISION - 1] {
        let mut bumped = stored.clone();
        bumped.basis.as_mut().unwrap().projector = projector_revision_for(other);
        assert_eq!(bumped.refresh_changes(&stored), None, "{other}");
        assert_eq!(stored.refresh_changes(&bumped), None, "{other}");
    }
    // A basis stored by a build before I11 named its version and commit: it
    // is no comparable basis either, so the first upgrade to this scheme
    // runs one full pass and every later upgrade keeps the basis.
    let mut before = stored.clone();
    before.basis.as_mut().unwrap().projector = format!("2026.36.2/{}/refresh-basis-2", "a".repeat(40));
    assert_eq!(stored.refresh_changes(&before), None);
    assert_eq!(stored.reusable_change_count(&before), None);
}

#[cfg(test)]
#[test]
fn a_checkpoint_written_before_the_basis_reads_back_in_its_earlier_shape() {
    // Intents and committed checkpoints are compared after a JSON round trip.
    let digest = serde_json::to_value(crate::protocol::Sha256Digest::from_bytes([7; 32])).unwrap();
    let earlier = serde_json::json!({
        "version": 1,
        "ranges": [{"first_id": 256, "count": 2, "digest": digest}],
    });
    let checkpoint: SourceDbPositionCheckpoint =
        serde_json::from_value(earlier.clone()).expect("earlier shape");
    assert!(!checkpoint.has_refresh_basis());
    assert_eq!(serde_json::to_value(&checkpoint).unwrap(), earlier);
    let current = refresh_basis_checkpoint(1, 1);
    let round_trip: SourceDbPositionCheckpoint =
        serde_json::from_str(&serde_json::to_string(&current).unwrap()).unwrap();
    assert_eq!(round_trip, current);
}

#[cfg(test)]
#[test]
fn refresh_basis_statements_digest_every_projection_input_in_key_order() {
    let tables = source_db_refresh_basis_tables_sql();
    for (table, filter) in REFRESH_BASIS_TABLES {
        assert!(tables.contains(&format!("FROM public.\"{}\" AS t", table.name())), "{tables}");
        assert!(tables.contains(filter), "{tables}");
    }
    // One ordered digest per table, and a legacy one per table with enums.
    let with_enums = REFRESH_BASIS_TABLES.iter().filter(|(table, _)| has_recorder_types(*table)).count();
    assert_eq!(with_enums, 3);
    assert_eq!(tables.matches("ORDER BY t.id").count(), REFRESH_BASIS_TABLES.len() + with_enums);
    assert_eq!(tables.matches("UNION ALL").count(), REFRESH_BASIS_TABLES.len() - 1);
    // Positions and charge samples are digested in ranges, never whole.
    assert!(!tables.contains("public.\"positions\"") && !tables.contains("public.\"charges\""));
    for table in REFRESH_BASIS_SESSION_TABLES {
        let rows = source_db_refresh_basis_rows_sql(table);
        assert!(rows.contains("WHERE t.car_id = $1") && rows.contains("ORDER BY t.id"), "{rows}");
        assert!(!tables.contains(&format!("public.\"{}\"", table.name())), "{tables}");
    }
    // Addresses: one digest per row a session of the car refers to.
    let addresses = source_db_refresh_basis_rows_sql(SourceTable::Addresses);
    assert!(addresses.contains("FROM public.\"addresses\" AS t"), "{addresses}");
    for reference in ["drive.start_address_id", "drive.end_address_id", "process.address_id"] {
        assert!(addresses.contains(reference), "{addresses}");
    }
    assert!(addresses.contains("ORDER BY t.id") && !addresses.contains("t.car_id"), "{addresses}");
    assert!(source_db_position_checkpoint_sql().contains("AS parent_ids"));
    let charges = source_db_charge_checkpoint_sql();
    assert!(charges.contains("AS parent_ids"), "{charges}");
    assert!(charges.contains("charge.id BETWEEN $2 AND $3"), "{charges}");
    assert!(charges.contains("process.car_id = $1"), "{charges}");
    assert!(charges.contains("LIMIT $4"), "{charges}");
    assert!(CHARGE_CHECKPOINT_NEXT_ID_SQL.contains("process.car_id = $1"));
}

#[cfg(test)]
#[test]
fn compatibility_position_from_stage_preserves_numeric_and_time_decoding() {
    let physical: SourceDbPositionPhysicalV2_2 = serde_json::from_value(serde_json::json!({
        "id": 1,
        "car_id": 101,
        "date_pg_us": -946_684_800_001_999_i64,
        "latitude_e6": {"Finite": -38012345},
        "longitude_e6": {"Finite": 15003001},
        "ideal_battery_range_km_e2": {"Finite": 27550},
        "outside_temp_e1": {"Finite": -17},
        "odometer": (-0.0_f64).to_bits()
    }))
    .expect("synthetic physical position");
    let row = compatibility_position_from_stage(physical.clone()).expect("compatibility position");
    assert_eq!(row.date_ms, -1);
    assert_eq!(row.latitude.to_bits(), (-38.012345_f64).to_bits());
    assert_eq!(row.longitude.to_bits(), 15.003001_f64.to_bits());
    assert_eq!(row.ideal_battery_range_km, Some(275.50));
    assert_eq!(row.outside_temp, Some(-1.7));
    assert_eq!(row.odometer.map(f64::to_bits), Some((-0.0_f64).to_bits()));
    assert_eq!(row.drive_id, None);

    let mut non_numeric = physical;
    non_numeric.latitude_e6 = ProjectionFixedNumericV2_2::NaN;
    assert!(matches!(
        compatibility_position_from_stage(non_numeric),
        Err(SourceDbReaderError::DecimalOutOfRange { column: "latitude", .. }),
    ));
}

#[cfg(test)]
#[test]
fn position_checkpoint_statements_cover_aligned_bounded_windows() {
    let sql = source_db_position_checkpoint_sql();
    assert!(sql.contains("position.id BETWEEN $2 AND $3"), "{sql}");
    assert!(sql.contains("LIMIT $4"), "{sql}");
    let window = POSITION_CHECKPOINT_WINDOW_RANGES;
    let ids = POSITION_CHECKPOINT_WIDTH * window;
    assert_eq!(position_checkpoint_window(1, window), (0, ids - 1));
    assert_eq!(position_checkpoint_window(511, window), (256, 256 + ids - 1));
    assert_eq!(position_checkpoint_window(121_200_120, window).0, 121_199_872);
    let (first, last) = position_checkpoint_window(i32::MAX, window);
    assert_eq!(first % POSITION_CHECKPOINT_WIDTH, 0);
    assert_eq!(last, i32::MAX);
    // One statement digests at most 262,144 primary keys of the car.
    assert!(ids <= 262_144);
    assert_eq!(
        position_checkpoint_statement_timeout_sql(Duration::from_millis(150)),
        "SET LOCAL statement_timeout = '150ms'"
    );
    assert_eq!(
        position_checkpoint_statement_timeout_sql(SourceDbReadLimits::default().checkpoint_statement_timeout),
        "SET LOCAL statement_timeout = '30000ms'"
    );
}

/// G4 repro. Point TESATLAS_HUB_W07_TEST_SOURCE at the disposable two-car
/// fixture with the scale history (`scripts/test-history-postgres.sh` makes
/// one) and set TESATLAS_HUB_CHECKPOINT_TEST_LIMIT_MS to a limit that one
/// whole-car statement exceeds on that host.
#[cfg(test)]
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture with the scale history"]
async fn position_checkpoint_windows_finish_under_a_limit_one_whole_car_statement_exceeds() {
    let url = std::env::var("TESATLAS_HUB_W07_TEST_SOURCE").expect("synthetic source URL");
    let limit_ms: u64 = std::env::var("TESATLAS_HUB_CHECKPOINT_TEST_LIMIT_MS")
        .map_or(150, |value| value.parse().expect("limit in milliseconds"));
    let mut config: tokio_postgres::Config = url.parse().expect("credential-free fixture URL");
    assert_eq!(config.get_user(), Some("fixture_reader"));
    config.password("fixture-password");
    let (client, connection) = config.connect(tokio_postgres::NoTls).await.expect("fixture reader");
    let connection = tokio::spawn(connection);
    let limits = SourceDbReadLimits {
        checkpoint_statement_timeout: Duration::from_millis(limit_ms),
        ..SourceDbReadLimits::default()
    };
    let begin = |limit: Option<Duration>| {
        let mut sql = "BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY;".to_owned();
        if let Some(limit) = limit {
            sql.push_str(&position_checkpoint_statement_timeout_sql(limit));
        }
        sql
    };

    // Control: the earlier single statement over the whole car is cancelled.
    client.batch_execute(&begin(Some(limits.checkpoint_statement_timeout))).await.unwrap();
    let whole_car = read_position_ranges_in_windows(
        &client, 101, limits, i32::MAX / POSITION_CHECKPOINT_WIDTH,
    )
    .await;
    match whole_car {
        Err(SourceDbReaderError::Postgres(error)) => assert_eq!(
            error.code(),
            Some(&tokio_postgres::error::SqlState::QUERY_CANCELED),
            "{error}"
        ),
        other => panic!("the whole-car statement finished within {limit_ms} ms: {:?}", other.map(|c| c.ranges.len())),
    }
    client.batch_execute("ROLLBACK").await.unwrap();

    // Windowed: every statement ends inside the same limit.
    client.batch_execute(&begin(Some(limits.checkpoint_statement_timeout))).await.unwrap();
    let windowed = read_position_ranges_in_windows(&client, 101, limits, 4)
        .await
        .expect("windowed checkpoint under the statement limit");
    client.batch_execute("ROLLBACK").await.unwrap();

    // Parity: the same ranges and digests as one unlimited pass.
    client.batch_execute(&begin(None)).await.unwrap();
    let single = read_position_ranges_in_windows(
        &client, 101, limits, i32::MAX / POSITION_CHECKPOINT_WIDTH,
    )
    .await
    .expect("unlimited single pass");
    let production = read_position_ranges(&client, 101, limits).await.expect("production windows");
    client.batch_execute("ROLLBACK").await.unwrap();
    assert!(windowed.ranges.len() > 64, "the scale history spans many ranges");
    assert_eq!(windowed, single);
    assert_eq!(production, single);
    assert_eq!(windowed.bounded_change_count(&single), Some(0));
    drop(client);
    let _ = connection.await;
}

/// H6: the refresh basis names what each change affects. Point
/// TESATLAS_HUB_W07_TEST_SOURCE and TESATLAS_HUB_W07_TEST_SOCKET at a fresh
/// disposable two-car fixture; the test edits it as the fixture owner.
#[cfg(test)]
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture"]
async fn refresh_basis_names_the_sessions_a_source_edit_affects() {
    let url = std::env::var("TESATLAS_HUB_W07_TEST_SOURCE").expect("synthetic source URL");
    let mut config: tokio_postgres::Config = url.parse().expect("credential-free fixture URL");
    assert_eq!(config.get_user(), Some("fixture_reader"));
    config.password("fixture-password");
    let (client, connection) = config.connect(tokio_postgres::NoTls).await.expect("fixture reader");
    let connection = tokio::spawn(connection);
    let port = config.get_ports().first().copied().expect("fixture port");
    let (owner, owner_connection) = tokio_postgres::Config::new()
        .host_path(std::env::var("TESATLAS_HUB_W07_TEST_SOCKET").expect("fixture owner socket"))
        .port(port)
        .dbname("source_fixture")
        .user("fixture_owner")
        .connect(tokio_postgres::NoTls)
        .await
        .expect("disposable fixture owner");
    let owner_connection = tokio::spawn(owner_connection);
    let limits = SourceDbReadLimits::default();
    let read = || async {
        client.batch_execute("BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY").await.unwrap();
        let mut checkpoint = read_position_ranges(&client, 101, limits).await.expect("position ranges");
        checkpoint.basis = Some(read_refresh_basis(&client, 101, limits, "fixture").await.expect("basis"));
        client.batch_execute("ROLLBACK").await.unwrap();
        checkpoint
    };
    let mut stored = read().await;
    assert!(read().await.refresh_changes(&stored).unwrap().is_empty());
    // Positions 1301..1304 share one 256-ID range, which holds drives 1101 and 1102.
    for (change, drives, processes) in [
        ("UPDATE public.positions SET latitude = latitude + 0.000001 WHERE id = 1301", vec![1101, 1102], vec![]),
        ("UPDATE public.drives SET distance = 15.5 WHERE id = 1101", vec![1101], vec![]),
        ("UPDATE public.charges SET battery_level = 43 WHERE id = 1401", vec![], vec![1201]),
        ("UPDATE public.charging_processes SET duration_min = 61 WHERE id = 1201", vec![], vec![1201]),
        ("DELETE FROM public.charges WHERE id = 1402", vec![], vec![1201]),
        // The other car's rows are outside the basis.
        ("UPDATE public.positions SET latitude = latitude + 0.000001 WHERE id = 2301", vec![], vec![]),
    ] {
        owner.batch_execute(change).await.unwrap_or_else(|error| panic!("{change}: {error}"));
        let current = read().await;
        let changes = current.refresh_changes(&stored).expect("comparable basis");
        assert_eq!((changes.drives, changes.charging_processes), (drives, processes), "{change}");
        stored = current;
    }
    drop(owner);
    drop(client);
    let _ = owner_connection.await;
    let _ = connection.await;
}

/// Recreates every pinned recorder enum with the same labels in the same
/// order, as a restore of a dump does: each type gets a new OID while every
/// row keeps its value. Run as the fixture owner.
#[cfg(test)]
pub(crate) const RECREATE_SOURCE_ENUMS_SQL: &str = "BEGIN;
ALTER TABLE public.settings
    ALTER COLUMN unit_of_length TYPE text,
    ALTER COLUMN unit_of_temperature TYPE text,
    ALTER COLUMN unit_of_pressure TYPE text,
    ALTER COLUMN preferred_range TYPE text;
ALTER TABLE public.geofences ALTER COLUMN billing_type TYPE text;
ALTER TABLE public.states ALTER COLUMN state TYPE text;
DROP TYPE public.billing_type, public.preferred_range, public.states_status,
    public.unit_of_length, public.unit_of_pressure, public.unit_of_temperature;
CREATE TYPE public.billing_type AS ENUM ('per_kwh', 'per_minute');
CREATE TYPE public.preferred_range AS ENUM ('ideal', 'rated');
CREATE TYPE public.states_status AS ENUM ('online', 'offline', 'asleep');
CREATE TYPE public.unit_of_length AS ENUM ('km', 'mi');
CREATE TYPE public.unit_of_pressure AS ENUM ('bar', 'psi');
CREATE TYPE public.unit_of_temperature AS ENUM ('C', 'F');
ALTER TABLE public.settings
    ALTER COLUMN unit_of_length TYPE public.unit_of_length USING unit_of_length::public.unit_of_length,
    ALTER COLUMN unit_of_temperature TYPE public.unit_of_temperature
        USING unit_of_temperature::public.unit_of_temperature,
    ALTER COLUMN unit_of_pressure TYPE public.unit_of_pressure USING unit_of_pressure::public.unit_of_pressure,
    ALTER COLUMN preferred_range TYPE public.preferred_range USING preferred_range::public.preferred_range;
ALTER TABLE public.geofences ALTER COLUMN billing_type TYPE public.billing_type
    USING billing_type::public.billing_type;
ALTER TABLE public.states ALTER COLUMN state TYPE public.states_status USING state::public.states_status;
COMMIT;";

/// The disposable two-car fixture of the tests below: a reader client as
/// the Hub connects, and an owner client that edits it. Point
/// TESATLAS_HUB_W07_TEST_SOURCE and TESATLAS_HUB_W07_TEST_SOCKET at a fresh
/// fixture for each test.
#[cfg(test)]
async fn connect_enum_fixture() -> (Client, Client, [tokio::task::JoinHandle<Result<(), tokio_postgres::Error>>; 2]) {
    let url = std::env::var("TESATLAS_HUB_W07_TEST_SOURCE").expect("synthetic source URL");
    let mut config: tokio_postgres::Config = url.parse().expect("credential-free fixture URL");
    assert_eq!(config.get_user(), Some("fixture_reader"));
    config.password("fixture-password");
    let (client, connection) = config.connect(tokio_postgres::NoTls).await.expect("fixture reader");
    let connection = tokio::spawn(connection);
    let port = config.get_ports().first().copied().expect("fixture port");
    let (owner, owner_connection) = tokio_postgres::Config::new()
        .host_path(std::env::var("TESATLAS_HUB_W07_TEST_SOCKET").expect("fixture owner socket"))
        .port(port)
        .dbname("source_fixture")
        .user("fixture_owner")
        .connect(tokio_postgres::NoTls)
        .await
        .expect("disposable fixture owner");
    let owner_connection = tokio::spawn(owner_connection);
    // Every enum-typed basis table holds rows of the selected car.
    owner
        .batch_execute(
            "INSERT INTO public.geofences (id, name, latitude, longitude, radius, billing_type, inserted_at, updated_at)
                  VALUES (9001, 'Synthetic depot', 51.500000, -0.100000, 50, 'per_kwh', now(), now());
             INSERT INTO public.states (id, state, start_date, end_date, car_id)
                  VALUES (9001, 'online', '2026-01-01 08:00', '2026-01-01 09:00', 101),
                         (9002, 'asleep', '2026-01-01 09:00', NULL, 101);",
        )
        .await
        .expect("enum-typed fixture rows");
    (client, owner, [connection, owner_connection])
}

/// A checkpoint of car 101 in one snapshot, as a refresh reads it.
#[cfg(test)]
async fn read_enum_fixture(client: &Client) -> SourceDbPositionCheckpoint {
    let limits = SourceDbReadLimits::default();
    client.batch_execute("BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY").await.unwrap();
    let mut checkpoint = read_position_ranges(client, 101, limits).await.expect("position ranges");
    checkpoint.basis = Some(read_refresh_basis(client, 101, limits, "fixture").await.expect("basis"));
    client.batch_execute("ROLLBACK").await.unwrap();
    checkpoint
}

#[cfg(test)]
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture"]
async fn recorder_46_checkpoint_tracks_schema_and_unpublished_setting() {
    let (client, owner, connections) = connect_enum_fixture().await;
    let limits = SourceDbReadLimits::default();

    // Each statement runs separately so a rejected value does not abort a transaction.
    for value in ["NULL", "73.50"] {
        let sql = format!("UPDATE public.car_settings SET usable_kwh_new = {value} WHERE id = 101");
        assert_eq!(owner.execute(&sql, &[]).await.unwrap(), 1);
    }
    for value in ["0", "-1"] {
        let sql = format!("UPDATE public.car_settings SET usable_kwh_new = {value} WHERE id = 101");
        let error = owner.execute(&sql, &[]).await.unwrap_err();
        assert_eq!(error.code(), Some(&tokio_postgres::error::SqlState::CHECK_VIOLATION));
    }
    assert_eq!(owner.execute(
        "UPDATE public.car_settings SET usable_kwh_new = NULL WHERE id = 101", &[],
    ).await.unwrap(), 1);

    // Recreate the fingerprint the previous release recorded from this same
    // catalogue, before its one new migration and column existed.
    let mut previous = Sha256::new();
    let migrations = client.query(MIGRATION_VERSIONS_SQL, &[]).await.unwrap();
    assert_eq!(migrations.len(), 109);
    let mut new_migration = 0;
    for row in migrations {
        let version: i64 = row.get("version");
        if version != 20261208120000 {
            previous.update(format!("{version:014}\n").as_bytes());
        } else {
            new_migration += 1;
        }
    }
    assert_eq!(new_migration, 1);
    let columns = client.query(SCHEMA_PROBE_SQL, &[]).await.unwrap();
    let mut excluded = 0;
    for row in columns {
        let table: String = row.get("table_name");
        let name: String = row.get("column_name");
        if table == "car_settings" && name == "usable_kwh_new" {
            excluded += 1;
            continue;
        }
        let kind: String = row.get("type_name");
        let format: String = row.get("format_type");
        let nullable: bool = row.get("is_nullable");
        previous.update(table.as_bytes());
        previous.update([0]);
        previous.update(name.as_bytes());
        previous.update([0]);
        previous.update(kind.as_bytes());
        previous.update([u8::from(nullable)]);
        previous.update(format.as_bytes());
    }
    assert_eq!(excluded, 1);
    for row in client.query(ENUM_PROBE_SQL, &[]).await.unwrap() {
        let kind: String = row.get("type_name");
        let label: String = row.get("label");
        previous.update(kind.as_bytes());
        previous.update([0]);
        previous.update(label.as_bytes());
    }
    let relationship = client.query_one(SETTINGS_RELATIONSHIP_SQL, &[]).await.unwrap();
    previous.update(relationship.get::<_, i64>("settings_count").to_le_bytes());
    previous.update(relationship.get::<_, i64>("cars_without_settings").to_le_bytes());
    let previous = hex::encode(previous.finalize());
    let current = validate_source_schema(&client, source_reply_deadline(limits)).await.unwrap().fingerprint;
    assert_ne!(previous, current);

    let read = || async {
        client.batch_execute("BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY").await.unwrap();
        let mut checkpoint = read_position_ranges(&client, 101, limits).await.unwrap();
        checkpoint.basis = Some(read_refresh_basis(&client, 101, limits, &current).await.unwrap());
        let rows = read_car_and_car_settings_v2_2(&client, 101, limits, &mut 0).await.unwrap();
        client.batch_execute("ROLLBACK").await.unwrap();
        (checkpoint, serde_json::to_value(rows).unwrap())
    };
    let (mut stored, rows) = read().await;
    stored.basis.as_mut().unwrap().schema = previous;
    let (fresh, _) = read().await;
    assert!(fresh.refresh_changes(&stored).is_none(), "an earlier schema requires a full pass");
    assert_eq!(fresh.reusable_change_count(&stored), None, "the old archive cannot be reused");
    assert!(read().await.0.refresh_changes(&fresh).unwrap().is_empty(), "unchanged current input can skip");

    assert_eq!(owner.execute(
        "UPDATE public.car_settings SET usable_kwh_new = CASE WHEN usable_kwh_new = 73.50 THEN 73.51 ELSE 73.50 END WHERE id = (SELECT settings_id FROM public.cars WHERE id = 101)",
        &[],
    ).await.unwrap(), 1);
    let (changed, after_rows) = read().await;
    let changes = changed.refresh_changes(&fresh).expect("same schema");
    assert_eq!(changes.tables, vec!["car_settings".to_owned()]);
    assert_eq!(rows, after_rows, "schema 2.2 rows exclude the new value");
    assert!(read().await.0.refresh_changes(&changed).unwrap().is_empty(), "the new digest can skip on retry");

    drop(owner);
    drop(client);
    for connection in connections { connection.await.unwrap().unwrap(); }
}

#[cfg(test)]
async fn billing_type_oid(owner: &Client) -> u32 {
    owner.query_one("SELECT 'public.billing_type'::regtype::oid", &[]).await.unwrap().get::<_, u32>(0)
}

/// A restore of the same recorder data gives every enum a new OID. The basis
/// must read the same rows as unchanged, and still name a real change of an
/// enum value.
#[cfg(test)]
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture"]
async fn a_restore_with_new_enum_oids_leaves_the_refresh_basis_unchanged() {
    let (client, owner, connections) = connect_enum_fixture().await;
    let stored = read_enum_fixture(&client).await;
    let before = billing_type_oid(&owner).await;
    owner.batch_execute(RECREATE_SOURCE_ENUMS_SQL).await.expect("recreate the enums");
    assert_ne!(billing_type_oid(&owner).await, before, "the restore gave the enum a new OID");
    let restored = read_enum_fixture(&client).await;
    // `tables` keeps the legacy encoding every earlier build hashed: under it
    // the very same rows digest differently once their enum OIDs change.
    let legacy = |checkpoint: &SourceDbPositionCheckpoint| {
        let basis = checkpoint.basis.as_ref().unwrap();
        basis
            .tables
            .iter()
            .filter(|table| basis.value_tables.iter().any(|value| value.table == table.table))
            .cloned()
            .collect::<Vec<_>>()
    };
    let (before, after) = (legacy(&stored), legacy(&restored));
    assert_eq!(before.len(), 3);
    assert!(
        before.iter().zip(&after).all(|(before, after)| before.rows == after.rows && before.digest != after.digest),
        "the legacy encoding changes with the enum OIDs: {before:?} {after:?}"
    );
    assert_eq!(
        restored.refresh_changes(&stored),
        Some(SourceDbRefreshChanges::default()),
        "the same rows under new enum OIDs are the same source"
    );
    let by_value = |checkpoint: &SourceDbPositionCheckpoint| {
        let basis = checkpoint.basis.as_ref().unwrap();
        (basis.tables_by_value(), basis.value_tables.clone(), checkpoint.ranges.clone(), basis.drives.clone())
    };
    assert_eq!(by_value(&restored), by_value(&stored), "every value digest is the same after the restore");

    // A real change of an enum value is still seen, per table.
    let mut stored = restored;
    for (change, table) in [
        ("UPDATE public.geofences SET billing_type = 'per_minute' WHERE id = 9001", "geofences"),
        ("UPDATE public.states SET state = 'offline' WHERE id = 9002", "states"),
        ("UPDATE public.settings SET unit_of_length = 'mi'", "settings"),
    ] {
        owner.batch_execute(change).await.unwrap_or_else(|error| panic!("{change}: {error}"));
        let current = read_enum_fixture(&client).await;
        let changes = current.refresh_changes(&stored).expect("comparable basis");
        assert_eq!(changes.tables, [table], "{change}");
        assert_eq!(previous_build_changed_tables(&current, &stored), Some(vec![table.to_owned()]), "{change}");
        stored = current;
    }
    drop((owner, client));
    for connection in connections {
        let _ = connection.await;
    }
}

/// An upgrade over a basis the previous build stored, then a restore of the
/// same data before any source change: the refresh records the value digests
/// on the upgrade, so the restore is no change; a downgrade over what this
/// build stored is no change either, before and after the restore. An enum
/// value edit is still named by both builds.
#[cfg(test)]
#[tokio::test]
#[ignore = "needs the disposable two-car PostgreSQL fixture"]
async fn an_upgrade_then_an_identical_restore_or_a_downgrade_reads_no_change() {
    let (client, owner, connections) = connect_enum_fixture().await;
    let stored = stored_by_a_previous_build(&read_enum_fixture(&client).await);
    let upgraded = read_enum_fixture(&client).await;
    assert_eq!(upgraded.refresh_changes(&stored), Some(SourceDbRefreshChanges::default()));
    let recorded = stored.with_table_digests_of(&upgraded).expect("the upgrade records the value digests");
    // A downgrade now: the previous build reads what this build stored.
    assert_eq!(previous_build_changed_tables(&read_enum_fixture(&client).await, &recorded), Some(Vec::new()));

    let before = billing_type_oid(&owner).await;
    owner.batch_execute(RECREATE_SOURCE_ENUMS_SQL).await.expect("recreate the enums");
    assert_ne!(billing_type_oid(&owner).await, before, "the restore gave the enum a new OID");
    let restored = read_enum_fixture(&client).await;
    assert_eq!(restored.refresh_changes(&recorded), Some(SourceDbRefreshChanges::default()));
    assert_eq!(
        restored.refresh_changes(&stored).unwrap().tables,
        ["geofences", "settings", "states"],
        "without the recorded value digests the restore looks changed"
    );
    let after_restore = recorded.with_table_digests_of(&restored).expect("the restore's legacy digests");
    assert_eq!(previous_build_changed_tables(&read_enum_fixture(&client).await, &after_restore), Some(Vec::new()));

    owner
        .batch_execute("UPDATE public.geofences SET billing_type = 'per_minute' WHERE id = 9001")
        .await
        .expect("edit the enum value");
    let edited = read_enum_fixture(&client).await;
    assert_eq!(edited.refresh_changes(&after_restore).unwrap().tables, ["geofences"]);
    assert_eq!(previous_build_changed_tables(&edited, &after_restore), Some(vec!["geofences".to_owned()]));
    assert_eq!(after_restore.with_table_digests_of(&edited), None, "a change is not recorded here");
    drop((owner, client));
    for connection in connections {
        let _ = connection.await;
    }
}
