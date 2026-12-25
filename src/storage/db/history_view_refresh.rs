// SPDX-License-Identifier: AGPL-3.0-only

// The incremental history view (H6 P2). A history refresh whose source
// changed by a bounded set of sessions re-projects only those and writes them
// into the public read model (car, drives, charges and charge samples) in one
// catalogue transaction, with the source checkpoint it brought the view up
// to. The V2 lineage, projection state and physical head stay at the last full
// import (the App's packs are bound to their snapshot, DEC-237); the next full
// import publishes everything and supersedes this record.

fn history_refresh_view_key(vehicle_key: &str) -> String {
    format!("history_refresh_view:{vehicle_key}")
}

/// What the incremental view path last brought the read model up to.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
struct HistoryRefreshView {
    binding: ProjectionBinding,
    /// The source checkpoint the view reflects; the next refresh compares a
    /// fresh checkpoint with it instead of the committed one.
    checkpoint: crate::source_db_reader::SourceDbPositionCheckpoint,
    /// Set when a full import reconciled the read model after this record:
    /// the committed checkpoint is the view's basis again.
    #[serde(default)]
    superseded: bool,
    /// Source drive and charge IDs this path wrote into the read model. The
    /// published projection state may not list them, so the import seam takes
    /// them as imported rows, never as sessions the Hub collected.
    drives: Vec<i64>,
    charges: Vec<i64>,
    /// The latest drive and charge end dates the view shows, which the
    /// history freshness reports while the view is ahead of the import.
    #[serde(default)]
    completed_dates: Option<CompletedHistoryDates>,
    /// The run of the full import revision this view was built on. Its basis,
    /// freshness and is-ahead count only while that is still the published
    /// revision: an import that published since (an older build's, which does
    /// not supersede the view) reconciled the read model itself. A record
    /// without it (a previous build's) counts for none of those. Its drive and
    /// charge IDs count either way: they are source IDs.
    #[serde(default)]
    revision: Option<Uuid>,
    /// What this path actually changed on this revision, for the live
    /// overlay: source drive and charge IDs whose rows it wrote (a root, a
    /// replaced route, a sample) and IDs it removed. A session re-read only
    /// because it shares a checkpoint range with a changed one, and written
    /// unchanged, is in neither. `None` on a record of an earlier build: every
    /// listed ID then counts as changed.
    #[serde(default)]
    changed: Option<HistoryViewChanged>,
    /// Only routes read on this view's own snapshot. A backfill can use a
    /// different snapshot, so the drive ID alone is insufficient evidence.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    checked_routes: Vec<(i64, Sha256Digest)>,
}

/// See [`HistoryRefreshView::changed`].
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct HistoryViewChanged {
    drives: Vec<i64>,
    charges: Vec<i64>,
    removed_drives: Vec<i64>,
    removed_charges: Vec<i64>,
}

impl HistoryViewChanged {
    fn extend(&mut self, other: HistoryViewChanged) {
        for (into, from) in [
            (&mut self.drives, other.drives),
            (&mut self.charges, other.charges),
            (&mut self.removed_drives, other.removed_drives),
            (&mut self.removed_charges, other.removed_charges),
        ] {
            into.extend(from);
            into.sort_unstable();
            into.dedup();
        }
    }
}

fn history_refresh_view_in(connection: &Connection, vehicle_key: &str) -> Result<Option<HistoryRefreshView>, StoreError> {
    Ok(metadata_value_in(connection, &history_refresh_view_key(vehicle_key))?
        .and_then(|value| serde_json::from_str(&value).ok()))
}

/// The view record, only while it was built on the vehicle's published import
/// revision (R3-5). Everything that reads the view as the read model's state
/// (basis, freshness, whether it is ahead) goes through this. The imported
/// IDs do not: they are source IDs whatever the revision.
fn current_history_refresh_view_in(
    connection: &Connection,
    vehicle_key: &str,
) -> Result<Option<HistoryRefreshView>, StoreError> {
    let Some(view) = history_refresh_view_in(connection, vehicle_key)? else {
        return Ok(None);
    };
    let Ok(vehicle_id) = Uuid::parse_str(vehicle_key) else {
        return Ok(None);
    };
    let published = physical_v3_import_revision_in(connection, vehicle_id)?.map(|revision| revision.run_id);
    Ok(view.revision.zip(published).filter(|(built_on, published)| built_on == published).map(|_| view))
}

/// Source IDs of one entity the incremental view wrote, which a full import
/// counts with the prior import's own (see [`HistoryRefreshView`]), whatever
/// revision the record names: a record from before the revision was stored
/// must not turn its IDs into Hub-owned rows (N1).
fn history_refresh_view_imported_ids_in(
    connection: &Connection,
    vehicle_key: &str,
    entity: SourceDbProjectionStateEntity,
) -> Result<Vec<i64>, StoreError> {
    let Some(view) = history_refresh_view_in(connection, vehicle_key)? else {
        return Ok(Vec::new());
    };
    Ok(match entity {
        SourceDbProjectionStateEntity::Drive => view.drives,
        SourceDbProjectionStateEntity::Charge => view.charges,
        _ => Vec::new(),
    })
}

/// A full import reconciled the read model: its committed checkpoint is the
/// basis of the next refresh again. The imported IDs stay listed.
fn supersede_history_refresh_view_in(connection: &Connection, vehicle_key: &str) -> Result<(), StoreError> {
    let Some(mut view) = history_refresh_view_in(connection, vehicle_key)? else {
        return Ok(());
    };
    if view.superseded {
        return Ok(());
    }
    view.superseded = true;
    let value = serde_json::to_string(&view).map_err(StoreError::SerializeLifecycleRow)?;
    put_metadata_in(connection, &history_refresh_view_key(vehicle_key), &value)
}

/// The latest completed dates the incremental view shows while it is ahead
/// of the committed import.
fn history_refresh_view_completed_dates_in(
    connection: &Connection,
    vehicle_id: Uuid,
) -> Result<Option<CompletedHistoryDates>, StoreError> {
    Ok(current_history_refresh_view_in(connection, &vehicle_id.to_string())?
        .filter(|view| !view.superseded)
        .and_then(|view| view.completed_dates))
}

/// The checkpoint a history refresh compares the source with: the view's
/// own when the incremental path brought it further than the committed
/// import, else the committed one. `None` while no committed checkpoint is
/// usable (none recorded, or a publication pending).
fn history_refresh_basis_in(
    connection: &Connection,
    vehicle_id: Uuid,
) -> Result<Option<(ProjectionBinding, crate::source_db_reader::SourceDbPositionCheckpoint)>, StoreError> {
    let Some((binding, committed)) = history_refresh_checkpoint_in(connection, vehicle_id)? else {
        return Ok(None);
    };
    Ok(Some(match current_history_refresh_view_in(connection, &vehicle_id.to_string())? {
        Some(view) if !view.superseded && view.binding == binding => (binding, view.checkpoint),
        _ => (binding, committed),
    }))
}

#[cfg(unix)]
fn history_rows_left_out_key(vehicle_id: Uuid) -> String {
    format!("history_rows_left_out:{vehicle_id}")
}

/// The Hub's own charge samples that lack a value the App's packs require. The
/// recorder's always have them, so only the Hub's ID range is read.
#[cfg(unix)]
fn history_samples_without_figures_in(connection: &Connection, vehicle_id: Uuid) -> Result<u64, StoreError> {
    let count: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM materialised_charge_samples
              WHERE vehicle_id = ?1 AND sample_id BETWEEN ?2 AND ?3
                AND (json_extract(sample_json, '$.charger_power_kw') IS NULL
                     OR json_extract(sample_json, '$.charge_energy_added_kwh') IS NULL
                     OR json_extract(sample_json, '$.ideal_range_km') IS NULL)",
            params![vehicle_id.to_string(), hub_ids::HUB_ID_BASE, hub_ids::HUB_ID_MAX],
            |row| row.get(0),
        )
        .map_err(StoreError::Query)?;
    Ok(u64::try_from(count).unwrap_or_default())
}

/// A repair layer reshapes the drives. Closed collection windows, on the
/// other hand, need only exclude changes that touch the import seam.
fn history_view_refresh_refusal_in(connection: &Connection, vehicle_id: Uuid) -> Result<Option<&'static str>, StoreError> {
    refuse_while_recording(connection)?;
    if drive_repair_layer_in(connection, vehicle_id)?.is_some() {
        return Ok(Some("drive_repair_layer"));
    }
    Ok(None)
}

/// What a drive-route backfill may store while the vehicle has an import
/// seam: the drives an import owns outright, each with the positions the
/// packs publish for it.
struct SeamRoutes {
    coverage: crate::import::source_db::seam::HubCoverage,
    imported: HashSet<i64>,
    /// Source drives a seam decision merged into another, and those that
    /// stand for them. Another drive's positions may belong to them, so
    /// their own do not make their route.
    merged: HashSet<i64>,
}

impl SeamRoutes {
    fn admits(&self, drive_id: i64) -> bool {
        self.imported.contains(&drive_id) && !self.merged.contains(&drive_id)
    }

    /// The route without its positions inside the Hub's coverage: the Hub's
    /// own rows stand there.
    fn published(&self, (drive_id, positions): &DriveRoute) -> DriveRoute {
        let outside = positions.iter().filter(|position| !self.coverage.contains(position.date_ms));
        (*drive_id, outside.cloned().collect())
    }
}

/// Which drives a backfill of the vehicle may store a route for now.
enum RouteBackfill {
    /// None: a repair layer shapes the drives, or a window is still open.
    Held,
    /// Every source drive: the vehicle has no import seam.
    Every,
    BesideSeam(SeamRoutes),
}

fn drive_route_backfill_in(connection: &Connection, vehicle_id: Uuid) -> Result<RouteBackfill, StoreError> {
    use crate::import::source_db::seam::HubCoverage;

    if history_view_refresh_refusal_in(connection, vehicle_id)?.is_some() {
        return Ok(RouteBackfill::Held);
    }
    let key = vehicle_id.to_string();
    if !import_seam_present_in_connection(connection, &key)? {
        return Ok(RouteBackfill::Every);
    }
    let Ok(coverage) = HubCoverage::for_store(connection, &key) else {
        return Ok(RouteBackfill::Held);
    };
    Ok(RouteBackfill::BesideSeam(SeamRoutes {
        coverage,
        imported: durable_prior_imported_ids_in_connection(connection, &key, SourceDbProjectionStateEntity::Drive)?,
        merged: merged_source_drives(&seam_links_in_connection(connection, &key, "drive")?),
    }))
}

/// The source drives that lost to another drive, with every drive their
/// decisions lead to. A source drive that stands for Hub drives only is not
/// among them: what it gains are Hub positions, which are stored under it.
/// Nor is an inherited drive (a self-link), which stands for itself.
fn merged_source_drives(links: &std::collections::BTreeMap<i64, i64>) -> HashSet<i64> {
    let mut merged = HashSet::new();
    for (&loser, &winner) in links {
        if hub_ids::is_hub_id(loser) || loser == winner {
            continue;
        }
        let mut drive = Some(loser);
        while let Some(id) = drive.filter(|id| merged.insert(*id)) {
            drive = links.get(&id).copied();
        }
    }
    merged
}

/// Why a drive has no route yet ([`StoreError::DriveRoutePending`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DriveRouteWait {
    /// A refresh or an import from the source brings it.
    Source,
    /// The Hub records all the time and reads no source until a hand-back.
    Recording,
    /// The import seam merged the drive with another: no backfill can.
    Merged,
}

/// One incremental view refresh: the sessions it re-projected and the source
/// checkpoint they were read with.
pub(crate) struct HistoryViewCommit<'a> {
    pub(crate) vehicle_id: Uuid,
    /// The checkpoint the change set was computed against.
    pub(crate) compared: &'a crate::source_db_reader::SourceDbPositionCheckpoint,
    pub(crate) current: &'a crate::source_db_reader::SourceDbPositionCheckpoint,
    pub(crate) car: &'a ProjectionCar,
    pub(crate) drive_ids: &'a [i64],
    pub(crate) drives: &'a [ProjectionDrive],
    pub(crate) charge_ids: &'a [i64],
    pub(crate) charges: &'a [crate::hub_pack::ProjectionCharge],
    pub(crate) charge_samples: &'a [crate::hub_pack::ProjectionChargeSample],
    /// The affected charging processes still open in the source, and their
    /// samples, for a charge the lifecycle inherited.
    pub(crate) open_charges: &'a [crate::source_db_projection::SourceDbChargingProcess],
    pub(crate) open_charge_samples: &'a [crate::source_db_projection::SourceDbCharge],
    /// The whole route of each re-projected drive the change names: replaces
    /// the stored one.
    pub(crate) routes: &'a [DriveRoute],
    /// Named drives whose route is not read now: their stored one is dropped
    /// (the backfill reads them again), never left stale.
    pub(crate) unrouted: &'a [i64],
    /// Named drives whose own positions the source checkpoint says changed
    /// (not only rows appended next to them), ascending.
    pub(crate) positions_changed: &'a [i64],
}

/// Only the full import may decide ownership. Check the expanded change
/// (including address references and removals) against the same catalogue
/// snapshot that will receive it. Never load the Hub's position history.
fn history_view_touches_seam(connection: &Connection, commit: &HistoryViewCommit<'_>) -> Result<bool, StoreError> {
    use crate::import::source_db::seam::HubCoverage;

    let key = commit.vehicle_id.to_string();
    if !import_seam_present_in_connection(connection, &key)? {
        return Ok(false);
    }
    let Ok(coverage) = HubCoverage::for_store(connection, &key) else {
        return Ok(true); // an open window or unreadable coverage
    };
    if !commit.unrouted.is_empty()
        || commit.routes.iter().flat_map(|(_, route)| route).any(|position| coverage.contains(position.date_ms))
        || commit.charge_samples.iter().any(|sample| coverage.contains(sample.timestamp_ms))
    {
        return Ok(true);
    }
    for (entity, ids) in [
        (SourceDbProjectionStateEntity::Drive, commit.drive_ids),
        (SourceDbProjectionStateEntity::Charge, commit.charge_ids),
    ] {
        if ids.is_empty() {
            continue;
        }
        let drive = entity == SourceDbProjectionStateEntity::Drive;
        let affected = |id: i64| ids.binary_search(&id).is_ok();
        let links = seam_links_in_connection(connection, &key, if drive { "drive" } else { "charge" })?;
        if links.iter().any(|(&loser, &winner)| affected(loser) || affected(winner)) {
            return Ok(true);
        }

        // Sweep old and new extents together. A changed session may join a
        // Hub session through another source session. Half-open intervals
        // allow an append starting exactly at the end of a seal.
        let mut spans: Vec<_> = coverage.intervals().iter().map(|&(a, b)| (a, b, true, false)).collect();
        let mut add = |id, start: i64, end: Option<i64>, protected| {
            spans.push((start, end.unwrap_or(start).max(start).saturating_add(1), protected, affected(id)));
        };
        let (sql, open) = if drive {
            for row in commit.drives {
                add(row.id, row.start_date_ms, Some(row.end_date_ms), false);
            }
            ("SELECT drive_id, json_extract(drive_json, '$.start_date_ms'), json_extract(drive_json, '$.end_date_ms'),
                     drive_id IN (SELECT drive_id FROM materialised_positions
                                   WHERE vehicle_id = ?1 AND position_id >= ?2 AND drive_id IS NOT NULL)
                FROM materialised_drives WHERE vehicle_id = ?1",
             import_seam_open_drive_in_connection(connection, &key)?.map(|open| open.session))
        } else {
            for row in commit.charges {
                add(row.id, row.start_date_ms, row.end_date_ms, false);
            }
            ("SELECT charge_id, json_extract(charge_json, '$.start_date_ms'), json_extract(charge_json, '$.end_date_ms'),
                     charge_id IN (SELECT charge_id FROM materialised_charge_samples
                                    WHERE vehicle_id = ?1 AND sample_id >= ?2)
                FROM materialised_charges WHERE vehicle_id = ?1",
             import_seam_owned_open_charge_in_connection(connection, &key)?.map(|open| open.session))
        };
        if let Some(open) = open {
            add(open.id, open.start_ms, open.end_ms, true);
        }
        let imported = durable_prior_imported_ids_in_connection(connection, &key, entity)?;
        let mut statement = connection.prepare_cached(sql).map_err(StoreError::Query)?;
        let mut rows = statement.query(params![key, hub_ids::HUB_ID_BASE]).map_err(StoreError::Query)?;
        while let Some(row) = rows.next().map_err(StoreError::Query)? {
            let id = row.get(0).map_err(StoreError::Query)?;
            let Some(start) = row.get(1).map_err(StoreError::Query)? else { return Ok(true); };
            let end = row.get(2).map_err(StoreError::Query)?;
            let hub_child: bool = row.get(3).map_err(StoreError::Query)?;
            let protected = hub_ids::is_hub_id(id) || !imported.contains(&id) || hub_child || links.contains_key(&id);
            add(id, start, end, protected);
        }
        spans.sort_unstable();
        let (mut until, mut hub, mut changed) = (i64::MIN, false, false);
        for (start, end, protected, touched) in spans {
            if start >= until {
                hub = false;
                changed = false;
            }
            until = until.max(end);
            hub |= protected;
            changed |= touched;
            if hub && changed {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// Read-model rows one incremental view refresh wrote or removed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct HistoryViewWrites {
    pub(crate) drives_written: u64,
    pub(crate) drives_removed: u64,
    pub(crate) charges_written: u64,
    pub(crate) charges_removed: u64,
    pub(crate) samples_written: u64,
    pub(crate) samples_removed: u64,
    /// Drive routes written (a changed route counts, an identical one does not).
    pub(crate) routes_written: u64,
    pub(crate) routes_removed: u64,
}

impl HistoryViewWrites {
    pub(crate) fn rows(&self) -> u64 {
        self.drives_written
            + self.routes_written
            + self.routes_removed
            + self.drives_removed
            + self.charges_written
            + self.charges_removed
            + self.samples_written
            + self.samples_removed
    }
}

/// Why an incremental view commit did not apply; the refresh then takes the
/// full path, which decides the history afresh.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HistoryViewRefused {
    /// The basis moved since the comparison (another publication committed).
    BasisMoved,
    Refused(&'static str),
}

fn sorted_unique(ids: &[i64]) -> bool {
    ids.windows(2).all(|pair| pair[0] < pair[1])
}

impl HubStore {
    /// See [`history_refresh_basis_in`].
    pub(crate) fn history_refresh_basis(
        &self,
        vehicle_id: Uuid,
    ) -> Result<Option<(ProjectionBinding, crate::source_db_reader::SourceDbPositionCheckpoint)>, StoreError> {
        let mut connection = self.open_read_only_connection()?;
        let transaction = connection.transaction().map_err(StoreError::Begin)?;
        history_refresh_basis_in(&transaction, vehicle_id)
    }

    /// Replace the refresh basis `compared` (the record [`history_refresh_basis_in`]
    /// read it from: the view's while it leads, else the committed one) with
    /// `refreshed`, the same source with fresh table digests, while it is
    /// still that basis. Nothing else changes: no view, lineage or published
    /// row. Returns whether it was written.
    pub(crate) fn record_history_refresh_table_digests(
        &self,
        _publication_gate: &PublicationGate,
        vehicle_id: Uuid,
        compared: &crate::source_db_reader::SourceDbPositionCheckpoint,
        refreshed: &crate::source_db_reader::SourceDbPositionCheckpoint,
    ) -> Result<bool, StoreError> {
        let mut connection = self.open()?;
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(StoreError::Begin)?;
        let Some((binding, basis)) = history_refresh_basis_in(&transaction, vehicle_id)? else {
            return Ok(false);
        };
        if &basis != compared {
            return Ok(false);
        }
        let vehicle_key = vehicle_id.to_string();
        let (key, value) = match current_history_refresh_view_in(&transaction, &vehicle_key)? {
            Some(mut view) if !view.superseded && view.binding == binding => {
                view.checkpoint = refreshed.clone();
                (history_refresh_view_key(&vehicle_key), serde_json::to_string(&view))
            }
            _ => {
                let key = history_position_checkpoint_key(vehicle_id);
                let Some(mut recorded) = metadata_value_in(&transaction, &key)?
                    .and_then(|value| serde_json::from_str::<CommittedHistoryPositionCheckpoint>(&value).ok())
                    .filter(|recorded| &recorded.checkpoint == compared)
                else {
                    return Ok(false);
                };
                recorded.checkpoint = refreshed.clone();
                (key, serde_json::to_string(&recorded))
            }
        };
        put_metadata_in(&transaction, &key, &value.map_err(StoreError::SerializeLifecycleRow)?)?;
        transaction.commit().map_err(StoreError::LifecycleWrite)?;
        Ok(true)
    }

    /// See [`history_samples_without_figures_in`].
    #[cfg(unix)]
    pub(crate) fn history_samples_without_figures(&self, vehicle_id: Uuid) -> Result<u64, StoreError> {
        history_samples_without_figures_in(&self.open_read_only_connection()?, vehicle_id)
    }

    /// Keeps, for `status`, what the last whole read of the source left out.
    #[cfg(unix)]
    pub(crate) fn record_history_rows_left_out(
        &self,
        vehicle_id: Uuid,
        left_out: crate::runtime::history_refresh::HistoryRowsLeftOut,
    ) -> Result<(), StoreError> {
        let value = serde_json::to_string(&left_out).map_err(StoreError::SerializeLifecycleRow)?;
        put_metadata_in(&self.open()?, &history_rows_left_out_key(vehicle_id), &value)
    }

    /// What the last whole read of the source left out of the history for a
    /// missing figure; `None` before the first one or when it does not read back.
    #[cfg(unix)]
    pub fn history_rows_left_out(
        &self,
        vehicle_id: Uuid,
    ) -> Result<Option<crate::runtime::history_refresh::HistoryRowsLeftOut>, StoreError> {
        let connection = self.open_read_only_connection()?;
        Ok(metadata_value_in(&connection, &history_rows_left_out_key(vehicle_id))?
            .and_then(|value| serde_json::from_str(&value).ok()))
    }

    /// See [`history_view_refresh_refusal_in`].
    pub(crate) fn history_view_refresh_refusal(&self, vehicle_id: Uuid) -> Result<Option<&'static str>, StoreError> {
        let connection = self.open_read_only_connection()?;
        history_view_refresh_refusal_in(&connection, vehicle_id)
    }

    pub(crate) fn can_backfill_drive_routes(&self, vehicle_id: Uuid) -> Result<bool, StoreError> {
        let connection = self.open_read_only_connection()?;
        Ok(!matches!(drive_route_backfill_in(&connection, vehicle_id)?, RouteBackfill::Held))
    }

    /// What a drive that answered [`StoreError::DriveRoutePending`] waits for.
    pub(crate) fn drive_route_wait(&self, vehicle_id: Uuid, drive_id: i64) -> Result<DriveRouteWait, StoreError> {
        let connection = self.open_read_only_connection()?;
        match drive_route_backfill_in(&connection, vehicle_id) {
            Ok(RouteBackfill::BesideSeam(seam)) if seam.merged.contains(&drive_id) => Ok(DriveRouteWait::Merged),
            Ok(_) => Ok(DriveRouteWait::Source),
            Err(StoreError::AlwaysOnRecorder { .. }) => Ok(DriveRouteWait::Recording),
            Err(error) => Err(error),
        }
    }

    /// Write one incremental view refresh in a single catalogue transaction:
    /// the car, every affected drive and charge (written, or removed when it no
    /// longer projects), the samples of every affected charge, and the new
    /// basis. Nothing is visible before the commit; a failure or interruption
    /// before it leaves the last view and basis, so the next refresh computes
    /// the same change again. Source rows only: Hub-range IDs are refused.
    pub(crate) fn commit_history_view_refresh(
        &self,
        _publication_gate: &PublicationGate,
        commit: HistoryViewCommit<'_>,
    ) -> Result<Result<HistoryViewWrites, HistoryViewRefused>, StoreError> {
        use crate::db::hub_ids::{HUB_ID_BASE, is_hub_id};

        let car_id = commit.car.id;
        let source_ids = |ids: &[i64]| sorted_unique(ids) && ids.iter().all(|id| *id > 0 && !is_hub_id(*id));
        if commit.vehicle_id.is_nil()
            || car_id <= 0
            || !source_ids(commit.drive_ids)
            || !source_ids(commit.charge_ids)
            || commit.drives.iter().any(|drive| drive.car_id != car_id || commit.drive_ids.binary_search(&drive.id).is_err())
            || !sorted_unique(&commit.drives.iter().map(|drive| drive.id).collect::<Vec<_>>())
            || commit.charges.iter().any(|charge| charge.car_id != car_id || commit.charge_ids.binary_search(&charge.id).is_err())
            || !sorted_unique(&commit.charges.iter().map(|charge| charge.id).collect::<Vec<_>>())
            || commit.charge_samples.iter().any(|sample| {
                sample.id <= 0 || is_hub_id(sample.id) || commit.charge_ids.binary_search(&sample.charge_process_id).is_err()
            })
        {
            return Err(StoreError::InvalidImportGeneration);
        }
        let vehicle_id = commit.vehicle_id;
        let vehicle_key = vehicle_id.to_string();
        let mut connection = self.open()?;
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(StoreError::Begin)?;
        let Some((binding, basis)) = history_refresh_basis_in(&transaction, vehicle_id)? else {
            return Ok(Err(HistoryViewRefused::BasisMoved));
        };
        if &basis != commit.compared || binding.selected_car_id != car_id {
            return Ok(Err(HistoryViewRefused::BasisMoved));
        }
        if let Some(reason) = history_view_refresh_refusal_in(&transaction, vehicle_id)? {
            return Ok(Err(HistoryViewRefused::Refused(reason)));
        }
        if coverage_unreconciled_in(&transaction, &self.database_path).unwrap_or(true)
            || history_view_touches_seam(&transaction, &commit)?
        {
            return Ok(Err(HistoryViewRefused::Refused("import_seam")));
        }
        let mut writes = HistoryViewWrites::default();
        let mut changed = HistoryViewChanged::default();

        let car_json = serde_json::to_string(commit.car).map_err(StoreError::SerializeLifecycleRow)?;
        transaction
            .execute(
                "INSERT INTO materialised_cars(vehicle_id, car_id, car_json)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT(vehicle_id) DO UPDATE SET
                    car_id = excluded.car_id,
                    car_json = excluded.car_json
                 WHERE materialised_cars.car_id IS NOT excluded.car_id
                    OR materialised_cars.car_json IS NOT excluded.car_json",
                params![vehicle_key.as_str(), car_id, car_json],
            )
            .map_err(StoreError::LifecycleWrite)?;

        // Drives: the full import's own row writer and its stale-row removal.
        for id in commit.drive_ids {
            match commit.drives.binary_search_by_key(id, |drive| drive.id) {
                Ok(index) => {
                    if copy_source_drive_in_transaction(
                        &transaction,
                        &vehicle_key,
                        &commit.drives[index],
                    )? {
                        writes.drives_written += 1;
                        changed.drives.push(*id);
                    }
                }
                Err(_) => {
                    let stored: Option<i64> = transaction
                        .query_row(
                            "SELECT car_id FROM materialised_drives WHERE vehicle_id = ?1 AND drive_id = ?2",
                            params![vehicle_key.as_str(), id],
                            |row| row.get(0),
                        )
                        .optional()
                        .map_err(StoreError::Query)?;
                    if stored.is_some() {
                        // Not journalled: the App layer stays at the last full
                        // import, and the next one publishes the removal with
                        // everything else (as a charge removal below).
                        transaction
                            .execute(
                                "DELETE FROM address_enrichment_jobs
                                  WHERE vehicle_id = ?1 AND target_type = 'drive' AND target_id = ?2",
                                params![vehicle_key.as_str(), id],
                            )
                            .map_err(StoreError::LifecycleWrite)?;
                        let removed = u64::try_from(
                            transaction
                                .execute(
                                    "DELETE FROM materialised_drives WHERE vehicle_id = ?1 AND drive_id = ?2",
                                    params![vehicle_key.as_str(), id],
                                )
                                .map_err(StoreError::LifecycleWrite)?,
                        )
                        .unwrap_or(0);
                        writes.drives_removed += removed;
                        if removed > 0 {
                            changed.removed_drives.push(*id);
                        }
                    }
                }
            }
        }

        // Routes of the named drives, with their drive rows, so a drive and
        // its positions are never visible apart. A removed drive's route goes
        // with it (the drive-delete trigger).
        for route in commit.routes {
            if commit.drive_ids.binary_search(&route.0).is_err() {
                return Err(StoreError::InvalidImportGeneration);
            }
        }
        let mut checked_routes = Vec::with_capacity(commit.routes.len());
        // A replaced route whose bytes differ is a change of the drive's
        // positions. A first route of a drive (none stored yet) is not by
        // itself: the side table is a cache of what the read model already
        // showed. A dropped route is one the refresh could not re-read, so its
        // positions may have changed. The source checkpoint decides for every
        // drive it names, stored route or not: its positions changed when rows
        // of it did, not when rows were only appended next to them. The stored
        // route cannot clear it: the backfill reads routes on a snapshot of
        // its own, between checkpoints, so it can already hold the edited
        // bytes the checkpoint has just found (review round 3).
        for id in commit.positions_changed {
            if commit.drive_ids.binary_search(id).is_err() {
                return Err(StoreError::InvalidImportGeneration);
            }
            changed.drives.push(*id);
        }
        for route in commit.routes {
            let stored: bool = transaction
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM drive_route_positions WHERE vehicle_id = ?1 AND drive_id = ?2)",
                    params![vehicle_key.as_str(), route.0],
                    |row| row.get(0),
                )
                .map_err(StoreError::Query)?;
            let written = put_drive_routes_in(&transaction, &vehicle_key, std::slice::from_ref(route), true)?;
            if let Some(digest) = stored_route_digest_in(&transaction, &vehicle_key, route.0)? {
                checked_routes.push((route.0, digest));
            }
            writes.routes_written += written;
            if written > 0 && stored {
                changed.drives.push(route.0);
            }
        }
        for id in commit.unrouted {
            let removed = delete_drive_routes_in(&transaction, &vehicle_key, std::slice::from_ref(id))?;
            writes.routes_removed += removed;
            if removed > 0 {
                changed.drives.push(*id);
            }
        }

        // Charges: as the full reconcile writes them, keeping an owner's or a
        // legacy price exactly as it does.
        for id in commit.charge_ids {
            match commit.charges.binary_search_by_key(id, |charge| charge.id) {
                Ok(index) => {
                    let mut planned = planned_import_charge(&commit.charges[index], None);
                    let stored: Option<(String, i64)> = transaction
                        .query_row(
                            "SELECT charge_json, owner_cost_set FROM materialised_charges
                             WHERE vehicle_id = ?1 AND charge_id = ?2 AND owner_cost_set IN (1, 2)",
                            params![vehicle_key.as_str(), planned.id],
                            |row| Ok((row.get(0)?, row.get(1)?)),
                        )
                        .optional()
                        .map_err(StoreError::Query)?;
                    let price_marker = match stored {
                        Some((json, marker)) => apply_import_charge_price(&mut planned, &json, marker)?,
                        None => 0,
                    };
                    let json = serde_json::to_string(&planned).map_err(StoreError::SerializeLifecycleRow)?;
                    let written = u64::try_from(
                        transaction
                            .execute(
                                "INSERT INTO materialised_charges(vehicle_id, charge_id, car_id, charge_json, owner_cost_set)
                                 VALUES (?1, ?2, ?3, ?4, ?5)
                                 ON CONFLICT(vehicle_id, charge_id) DO UPDATE SET
                                    car_id = excluded.car_id, charge_json = excluded.charge_json,
                                    owner_cost_set = excluded.owner_cost_set
                                 WHERE materialised_charges.car_id IS NOT excluded.car_id
                                    OR materialised_charges.charge_json IS NOT excluded.charge_json
                                    OR materialised_charges.owner_cost_set IS NOT excluded.owner_cost_set",
                                params![vehicle_key.as_str(), planned.id, planned.car_id, json, price_marker],
                            )
                            .map_err(StoreError::LifecycleWrite)?,
                    )
                    .unwrap_or(0);
                    writes.charges_written += written;
                    if written > 0 {
                        changed.charges.push(*id);
                    }
                }
                Err(_) => {
                    let removed = u64::try_from(
                        transaction
                            .execute(
                                "DELETE FROM materialised_charges
                                  WHERE vehicle_id = ?1 AND charge_id = ?2 AND charge_id < ?3",
                                params![vehicle_key.as_str(), id, HUB_ID_BASE],
                            )
                            .map_err(StoreError::LifecycleWrite)?,
                    )
                    .unwrap_or(0);
                    writes.charges_removed += removed;
                    if removed > 0 {
                        changed.removed_charges.push(*id);
                    }
                }
            }
        }

        // Samples: every sample of an affected charge is written, and every
        // stored source sample of one that the source no longer has goes.
        let mut stored_samples = std::collections::BTreeMap::new();
        {
            let mut statement = transaction
                .prepare_cached(
                    "SELECT sample_id FROM materialised_charge_samples
                      WHERE vehicle_id = ?1 AND charge_id = ?2 AND sample_id < ?3",
                )
                .map_err(StoreError::Query)?;
            for id in commit.charge_ids {
                let rows = statement
                    .query_map(params![vehicle_key.as_str(), id, HUB_ID_BASE], |row| row.get::<_, i64>(0))
                    .map_err(StoreError::Query)?;
                for row in rows {
                    stored_samples.insert(row.map_err(StoreError::Query)?, *id);
                }
            }
        }
        for sample in commit.charge_samples {
            stored_samples.remove(&sample.id);
            let json = serde_json::to_string(sample).map_err(StoreError::SerializeLifecycleRow)?;
            let written = u64::try_from(
                transaction
                    .execute(
                        "INSERT INTO materialised_charge_samples(vehicle_id, sample_id, charge_id, sample_json)
                         VALUES (?1, ?2, ?3, ?4)
                         ON CONFLICT(vehicle_id, sample_id) DO UPDATE SET
                            charge_id = excluded.charge_id, sample_json = excluded.sample_json
                         WHERE materialised_charge_samples.charge_id IS NOT excluded.charge_id
                            OR materialised_charge_samples.sample_json IS NOT excluded.sample_json",
                        params![vehicle_key.as_str(), sample.id, sample.charge_process_id, json],
                    )
                    .map_err(StoreError::LifecycleWrite)?,
            )
            .unwrap_or(0);
            writes.samples_written += written;
            if written > 0 {
                changed.charges.push(sample.charge_process_id);
            }
        }
        for (id, charge) in stored_samples {
            let removed = u64::try_from(
                transaction
                    .execute(
                        "DELETE FROM materialised_charge_samples WHERE vehicle_id = ?1 AND sample_id = ?2",
                        params![vehicle_key.as_str(), id],
                    )
                    .map_err(StoreError::LifecycleWrite)?,
            )
            .unwrap_or(0);
            writes.samples_removed += removed;
            if removed > 0 {
                changed.charges.push(charge);
            }
        }

        // The lifecycle may still hold one of these sessions as open.
        settle_inherited_sessions_in(
            &transaction,
            &vehicle_key,
            Some(&RefreshedSessions {
                source_id: binding.account_id,
                current: commit.current,
                drive_ids: commit.drive_ids,
                drives: commit.drives,
                charge_ids: commit.charge_ids,
                open_charges: commit.open_charges,
                charge_samples: commit.open_charge_samples,
            }),
        )?;

        // The IDs of an earlier record carry forward whatever its revision
        // (they are source IDs); its basis and dates do not.
        let prior = history_refresh_view_in(&transaction, &vehicle_key)?;
        let revision = physical_v3_import_revision_in(&transaction, vehicle_id)?.map(|revision| revision.run_id);
        // What changed carries forward only on the same revision: a full
        // import since published (or will publish) everything before it.
        let changed = {
            let mut new = HistoryViewChanged::default();
            new.extend(changed);
            match prior.as_ref() {
                Some(view) if !view.superseded && view.revision.is_some() && view.revision == revision => {
                    view.changed.clone().map(|mut carried| {
                        carried.extend(new);
                        carried
                    })
                }
                _ => Some(new),
            }
        };
        let mut drives = prior.as_ref().map(|view| view.drives.clone()).unwrap_or_default();
        let mut charges = prior.map(|view| view.charges).unwrap_or_default();
        drives.extend(commit.drives.iter().map(|drive| drive.id));
        charges.extend(commit.charges.iter().map(|charge| charge.id));
        drives.sort_unstable();
        drives.dedup();
        charges.sort_unstable();
        charges.dedup();
        // As an import computes them from its read model (source rows only).
        let completed_dates = transaction
            .query_row(
                "SELECT (SELECT MAX(CAST(json_extract(drive_json, '$.end_date_ms') AS INTEGER))
                           FROM materialised_drives WHERE vehicle_id = ?1 AND drive_id < ?2),
                        (SELECT MAX(CAST(json_extract(charge_json, '$.end_date_ms') AS INTEGER))
                           FROM materialised_charges WHERE vehicle_id = ?1 AND charge_id < ?2)",
                params![vehicle_key.as_str(), HUB_ID_BASE],
                |row| Ok(CompletedHistoryDates { drive_end_ms: row.get(0)?, charge_end_ms: row.get(1)? }),
            )
            .map_err(StoreError::Query)?;
        let view = HistoryRefreshView {
            binding,
            checkpoint: commit.current.clone(),
            superseded: false,
            drives,
            charges,
            completed_dates: Some(completed_dates),
            revision,
            changed,
            checked_routes,
        };
        let value = serde_json::to_string(&view).map_err(StoreError::SerializeLifecycleRow)?;
        put_metadata_in(&transaction, &history_refresh_view_key(&vehicle_key), &value)?;
        self.maybe_stream_fault(StreamFaultPoint::Commit)?;
        transaction.commit().map_err(StoreError::LifecycleWrite)?;
        Ok(Ok(writes))
    }
}


// ---------------------------------------------------------------------------
// Drive routes: the positions of a closed source drive, served by
// /drives/{id}/positions without waiting for a pack rebuild.
//
// They live in a side table, never in `materialised_positions`: that table is
// the Hub collector's own rows (the import seam, terrain enrichment, the
// coverage and high-water readers and the snapshot publisher all read it), and
// twelve million source positions do not belong in it. One row per drive holds
// the drive's whole route as a zstd-compressed JSON array of the same
// `ProjectionPosition` rows the packs carry, so a page is one primary-key
// lookup and a decode, and the table costs a few tens of bytes per position
// instead of several hundred. The rows follow the drive: deleting the drive
// deletes its route.
// ---------------------------------------------------------------------------

const DRIVE_ROUTE_POSITIONS_SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS drive_route_positions (
    vehicle_id TEXT NOT NULL,
    drive_id INTEGER NOT NULL CHECK (drive_id > 0),
    position_count INTEGER NOT NULL CHECK (position_count >= 0),
    json_bytes INTEGER NOT NULL CHECK (json_bytes >= 0),
    positions BLOB NOT NULL,
    PRIMARY KEY (vehicle_id, drive_id)
) STRICT;
CREATE TRIGGER IF NOT EXISTS drive_route_positions_follow_drive
AFTER DELETE ON materialised_drives
BEGIN
    DELETE FROM drive_route_positions
    WHERE vehicle_id = OLD.vehicle_id AND drive_id = OLD.drive_id;
END;";

fn drive_route_positions_table(connection: &Connection) -> Result<(), StoreError> {
    let present = |connection: &Connection| -> Result<bool, StoreError> {
        connection
            .query_row(
                "SELECT (SELECT COUNT(*) FROM sqlite_schema
                 WHERE (type = 'table' AND name = 'drive_route_positions')
                    OR (type = 'trigger' AND name = 'drive_route_positions_follow_drive')) = 2",
                [],
                |row| row.get(0),
            )
            .map_err(StoreError::Migrate)
    };
    if present(connection)? {
        return Ok(());
    }
    let transaction = Transaction::new_unchecked(connection, TransactionBehavior::Immediate)
        .map_err(StoreError::Migrate)?;
    admit_writable_catalogue(&transaction)?;
    if schema_version(&transaction)? == SCHEMA_VERSION && !present(&transaction)? {
        transaction
            .execute_batch(DRIVE_ROUTE_POSITIONS_SCHEMA)
            .map_err(StoreError::Migrate)?;
    }
    transaction.commit().map_err(StoreError::Migrate)
}

/// One drive's route: the drive ID and every position of it.
pub(crate) type DriveRoute = (i64, Vec<crate::hub_pack::ProjectionPosition>);

const DRIVE_ROUTE_ZSTD_LEVEL: i32 = 6;
/// The most JSON bytes one stored route may decode to (a route of this size is
/// about a million positions); the stored size is checked before decoding.
const DRIVE_ROUTE_MAX_JSON_BYTES: i64 = 256 * 1024 * 1024;
/// The page-size ceiling of the positions route, as `drive_positions_window_page`.
const PUBLIC_POSITIONS_MAXIMUM_FETCH: u32 = 2049;
/// Drives one backfill pass looks up at a time.
pub(crate) const DRIVE_ROUTE_BACKFILL_DRIVES: u32 = 64;

fn invalid_route() -> StoreError {
    StoreError::InvalidPublicProjectionIdentity("drive route")
}

fn encode_drive_route(positions: &[crate::hub_pack::ProjectionPosition]) -> Result<(Vec<u8>, i64), StoreError> {
    let json = serde_json::to_vec(positions).map_err(StoreError::SerializeLifecycleRow)?;
    let size = i64::try_from(json.len()).map_err(|_| invalid_route())?;
    if size > DRIVE_ROUTE_MAX_JSON_BYTES {
        return Err(invalid_route());
    }
    let blob = zstd::bulk::compress(&json, DRIVE_ROUTE_ZSTD_LEVEL).map_err(|_| invalid_route())?;
    Ok((blob, size))
}

#[cfg(test)]
thread_local! {
    /// Routes this thread decoded.
    static DRIVE_ROUTE_DECODES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

fn decode_drive_route(
    blob: &[u8],
    json_bytes: i64,
    position_count: i64,
    drive_id: i64,
) -> Result<Vec<crate::hub_pack::ProjectionPosition>, StoreError> {
    #[cfg(test)]
    DRIVE_ROUTE_DECODES.with(|decodes| decodes.set(decodes.get() + 1));
    if !(0..=DRIVE_ROUTE_MAX_JSON_BYTES).contains(&json_bytes) {
        return Err(invalid_route());
    }
    let capacity = usize::try_from(json_bytes).map_err(|_| invalid_route())?;
    let json = zstd::bulk::decompress(blob, capacity).map_err(|_| invalid_route())?;
    let positions: Vec<crate::hub_pack::ProjectionPosition> =
        serde_json::from_slice(&json).map_err(StoreError::DeserializeLifecycleRow)?;
    if i64::try_from(positions.len()).ok() != Some(position_count)
        || positions.iter().any(|position| position.drive_id != Some(drive_id))
    {
        return Err(invalid_route());
    }
    Ok(positions)
}

/// One stored route as its row holds it.
#[derive(PartialEq, Eq)]
struct StoredRoute {
    vehicle_id: Uuid,
    drive_id: i64,
    count: i64,
    json_bytes: i64,
    blob: Vec<u8>,
}

/// A decoded route in page order, with the row it was decoded from.
struct DecodedRoute {
    route: StoredRoute,
    positions: Vec<crate::hub_pack::ProjectionPosition>,
}

/// The routes that readers are part-way through, so a walk over the pages of
/// one drive decodes it once. An entry goes with the last page of its walk
/// and never answers for a row that changed. What stays is bounded by the
/// positions it holds, the least recently read leaving first; a longer route
/// is decoded for each page.
#[derive(Default)]
struct DecodedRoutes(std::collections::VecDeque<DecodedRoute>);

const DECODED_ROUTES: usize = 4;
const DECODED_ROUTE_POSITIONS: usize = 100_000;

impl DecodedRoutes {
    /// The entry decoded from exactly `route`, taken out. A second reader of
    /// the same drive meanwhile decodes it again.
    fn take(&mut self, route: &StoredRoute) -> Option<DecodedRoute> {
        let index = self.0.iter().position(|entry| entry.route == *route)?;
        self.0.remove(index)
    }

    fn keep(&mut self, decoded: DecodedRoute) {
        if decoded.positions.len() > DECODED_ROUTE_POSITIONS {
            return;
        }
        // An entry of the same drive is this one or an earlier row of it.
        self.0.retain(|entry| {
            (entry.route.vehicle_id, entry.route.drive_id) != (decoded.route.vehicle_id, decoded.route.drive_id)
        });
        self.0.push_back(decoded);
        while self.0.len() > DECODED_ROUTES
            || self.0.iter().map(|entry| entry.positions.len()).sum::<usize>() > DECODED_ROUTE_POSITIONS
        {
            self.0.pop_front();
        }
    }
}

static DECODED: std::sync::Mutex<DecodedRoutes> =
    std::sync::Mutex::new(DecodedRoutes(std::collections::VecDeque::new()));

fn lock_decoded_routes() -> std::sync::MutexGuard<'static, DecodedRoutes> {
    DECODED.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Whether the collector's table holds a position of the drive.
fn drive_has_positions_in(connection: &Connection, vehicle_id: Uuid, drive_id: i64) -> Result<bool, StoreError> {
    connection
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM materialised_positions INDEXED BY materialised_positions_drive
                            WHERE vehicle_id = ?1 AND drive_id = ?2)",
            params![vehicle_id.to_string(), drive_id],
            |row| row.get(0),
        )
        .map_err(StoreError::Query)
}

/// Stores the routes of source drives that have a row in the read model:
/// `replace` writes the route as given (a changed one is replaced, an
/// identical one is left), otherwise a drive that already has one keeps it.
/// Returns the routes written. Source rows only.
fn put_drive_routes_in(
    transaction: &Transaction<'_>,
    vehicle_key: &str,
    routes: &[DriveRoute],
    replace: bool,
) -> Result<u64, StoreError> {
    use crate::db::hub_ids::is_hub_id;

    let mut written = 0_u64;
    for (drive_id, positions) in routes {
        if *drive_id <= 0
            || is_hub_id(*drive_id)
            || positions.iter().any(|position| {
                position.drive_id != Some(*drive_id) || position.id <= 0 || is_hub_id(position.id)
            })
        {
            return Err(StoreError::InvalidImportGeneration);
        }
        let (blob, json_bytes) = encode_drive_route(positions)?;
        let count = i64::try_from(positions.len()).map_err(|_| invalid_route())?;
        let conflict = if replace {
            "DO UPDATE SET position_count = excluded.position_count, json_bytes = excluded.json_bytes,
                           positions = excluded.positions
             WHERE drive_route_positions.positions IS NOT excluded.positions"
        } else {
            "DO NOTHING"
        };
        written += u64::try_from(
            transaction
                .execute(
                    &format!(
                        "INSERT INTO drive_route_positions(vehicle_id, drive_id, position_count, json_bytes, positions)
                         SELECT ?1, ?2, ?3, ?4, ?5
                          WHERE EXISTS(SELECT 1 FROM materialised_drives WHERE vehicle_id = ?1 AND drive_id = ?2)
                         ON CONFLICT(vehicle_id, drive_id) {conflict}"
                    ),
                    params![vehicle_key, drive_id, count, json_bytes, blob],
                )
                .map_err(StoreError::LifecycleWrite)?,
        )
        .unwrap_or(0);
    }
    Ok(written)
}

fn delete_drive_routes_in(transaction: &Connection, vehicle_key: &str, drive_ids: &[i64]) -> Result<u64, StoreError> {
    let mut removed = 0_u64;
    for id in drive_ids {
        removed += u64::try_from(
            transaction
                .execute(
                    "DELETE FROM drive_route_positions WHERE vehicle_id = ?1 AND drive_id = ?2",
                    params![vehicle_key, id],
                )
                .map_err(StoreError::LifecycleWrite)?,
        )
        .unwrap_or(0);
    }
    Ok(removed)
}

fn stored_route_digest_in(
    connection: &Connection,
    vehicle: &str,
    drive: i64,
) -> Result<Option<Sha256Digest>, StoreError> {
    connection
        .prepare_cached(
            "SELECT position_count, json_bytes, positions FROM drive_route_positions
             WHERE vehicle_id = ?1 AND drive_id = ?2",
        )
        .map_err(StoreError::Query)?
        .query_row(params![vehicle, drive], |row| {
            let mut digest = Sha256::new();
            digest.update(row.get::<_, i64>(0)?.to_be_bytes());
            digest.update(row.get::<_, i64>(1)?.to_be_bytes());
            digest.update(row.get_ref(2)?.as_blob()?);
            Ok(Sha256Digest::from_bytes(digest.finalize().into()))
        })
        .optional()
        .map_err(StoreError::Query)
}

/// A full import publishes every drive's positions from the source again, and
/// records the checkpoint it read them at. A stored route read before a source
/// change would then disagree with the head for good: an equal checkpoint
/// after a restart starts no refresh, and the backfill only reads missing
/// routes. Run in the transaction that publishes the import, before its
/// checkpoint replaces the prior basis: the routes of the drives the source
/// changed between the basis they were read on (the prior import's
/// checkpoint, or the incremental view's on that import) and the new
/// checkpoint go, or every source route of the vehicle when the two cannot be
/// compared. The backfill reads them again. Returns the routes dropped.
fn invalidate_retained_drive_routes_in(
    connection: &Connection,
    vehicle_id: Uuid,
    new: Option<&crate::source_db_reader::SourceDbPositionCheckpoint>,
    append: Option<&crate::source_db_reader::VerifiedRouteAppend>,
) -> Result<u64, StoreError> {
    let present: bool = connection
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type = 'table' AND name = 'drive_route_positions')",
            [],
            |row| row.get(0),
        )
        .map_err(StoreError::Query)?;
    if !present {
        return Ok(0);
    }
    let vehicle_key = vehicle_id.to_string();
    let prior = metadata_value_in(connection, &history_position_checkpoint_key(vehicle_id))?
        .and_then(|value| serde_json::from_str::<CommittedHistoryPositionCheckpoint>(&value).ok())
        .filter(|recorded| recorded.binding.vehicle_id == vehicle_id);
    let mut changed = None;
    if let (Some(new), Some(prior)) = (new, prior)
        && let Some(ids) = new.changed_routes(&prior.checkpoint, append)
    {
        let mut drives: std::collections::BTreeSet<_> = ids.into_iter().collect();
        // Materialisation already marked the view superseded in this
        // transaction. Its revision still identifies the previous head.
        if let Some(view) = history_refresh_view_in(connection, &vehicle_key)?
            && view.revision == Some(prior.run_id)
        {
            if let Some(since_view) = new.changed_routes(&view.checkpoint, append) {
                // An incremental refresh may already have served the new
                // positions and their neighbours. Retain only those exact
                // rows. A later change always wins, including a reversion.
                if view.binding == prior.binding {
                    for (id, digest) in view.checked_routes {
                        if drives.contains(&id)
                            && stored_route_digest_in(connection, &vehicle_key, id)? == Some(digest)
                        {
                            drives.remove(&id);
                        }
                    }
                }
                drives.extend(since_view);
                changed = Some(drives);
            }
        } else {
            changed = Some(drives);
        }
    }
    match changed {
        Some(drives) => delete_drive_routes_in(connection, &vehicle_key, &drives.into_iter().collect::<Vec<_>>()),
        None => Ok(u64::try_from(
            connection
                .execute("DELETE FROM drive_route_positions WHERE vehicle_id = ?1", params![vehicle_key])
                .map_err(StoreError::LifecycleWrite)?,
        )
        .unwrap_or(0)),
    }
}

impl HubStore {
    /// A bounded route pass may leave work even when no recorder rows
    /// change. Only request another pass if the read model permits one.
    pub fn drive_route_backfill_pending(&self, vehicle_id: Uuid) -> Result<bool, StoreError> {
        Ok(self.can_backfill_drive_routes(vehicle_id)?
            && !self.drive_ids_missing_route(vehicle_id, 1)?.is_empty())
    }

    /// Source drives of the vehicle that have no stored route yet and may get
    /// one, newest first (the drives an App needs first), at most `limit`.
    pub(crate) fn drive_ids_missing_route(&self, vehicle_id: Uuid, limit: u32) -> Result<Vec<i64>, StoreError> {
        use crate::db::hub_ids::HUB_ID_BASE;

        if vehicle_id.is_nil() {
            return Err(StoreError::NilVehicleId);
        }
        let connection = self.open_read_only_connection()?;
        let seam = match drive_route_backfill_in(&connection, vehicle_id)? {
            RouteBackfill::Held => return Ok(Vec::new()),
            RouteBackfill::Every => None,
            RouteBackfill::BesideSeam(seam) => Some(seam),
        };
        let mut statement = connection
            .prepare_cached(
                "SELECT d.drive_id FROM materialised_drives d
                  WHERE d.vehicle_id = ?1 AND d.drive_id < ?2
                    AND CAST(json_extract(d.drive_json, '$.end_date_ms') AS INTEGER) > 0
                    AND NOT EXISTS (SELECT 1 FROM drive_route_positions r
                                     WHERE r.vehicle_id = d.vehicle_id AND r.drive_id = d.drive_id)
                    AND NOT EXISTS (SELECT 1 FROM materialised_positions p INDEXED BY materialised_positions_drive
                                     WHERE p.vehicle_id = d.vehicle_id AND p.drive_id = d.drive_id)
                  ORDER BY d.drive_id DESC",
            )
            .map_err(StoreError::Query)?;
        let rows = statement
            .query_map(params![vehicle_id.to_string(), HUB_ID_BASE], |row| row.get::<_, i64>(0))
            .map_err(StoreError::Query)?;
        // The rows are read one by one, so the limit ends the scan too.
        rows.filter(|id| match (id, &seam) {
            (Ok(id), Some(seam)) => seam.admits(*id),
            _ => true,
        })
        .take(usize::try_from(limit).unwrap_or(usize::MAX))
        .collect::<Result<_, _>>()
        .map_err(StoreError::Query)
    }

    /// Stores routes read after the drives were published (the backfill):
    /// only for drives that still have none, and not while a repair layer
    /// shapes the vehicle's drives. Beside the Hub's own rows only the drives
    /// the seam did not merge are stored, in the form the packs publish.
    /// Returns the routes written.
    pub(crate) fn commit_drive_routes(
        &self,
        _publication_gate: &PublicationGate,
        vehicle_id: Uuid,
        routes: &[DriveRoute],
    ) -> Result<u64, StoreError> {
        if vehicle_id.is_nil() {
            return Err(StoreError::NilVehicleId);
        }
        let vehicle_key = vehicle_id.to_string();
        let mut connection = self.open()?;
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(StoreError::Begin)?;
        let written = match drive_route_backfill_in(&transaction, vehicle_id)? {
            RouteBackfill::Held => return Ok(0),
            RouteBackfill::Every => put_drive_routes_in(&transaction, &vehicle_key, routes, false)?,
            RouteBackfill::BesideSeam(seam) => {
                let mut kept = Vec::with_capacity(routes.len());
                for route in routes {
                    if seam.admits(route.0) && !drive_has_positions_in(&transaction, vehicle_id, route.0)? {
                        kept.push(seam.published(route));
                    }
                }
                put_drive_routes_in(&transaction, &vehicle_key, &kept, false)?
            }
        };
        transaction.commit().map_err(StoreError::LifecycleWrite)?;
        Ok(written)
    }

    /// Drops the stored routes of drives whose positions the source changed
    /// and the refresh could not re-read in step; the backfill reads them
    /// again. Never leaves a stale route.
    pub(crate) fn discard_drive_routes(
        &self,
        _publication_gate: &PublicationGate,
        vehicle_id: Uuid,
        drive_ids: &[i64],
    ) -> Result<u64, StoreError> {
        if vehicle_id.is_nil() {
            return Err(StoreError::NilVehicleId);
        }
        let vehicle_key = vehicle_id.to_string();
        let mut connection = self.open()?;
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(StoreError::Begin)?;
        let removed = delete_drive_routes_in(&transaction, &vehicle_key, drive_ids)?;
        transaction.commit().map_err(StoreError::LifecycleWrite)?;
        Ok(removed)
    }

    /// Drives with a stored route and the positions they hold, for the status
    /// readers and the tests.
    pub fn drive_route_totals(&self, vehicle_id: Uuid) -> Result<(u64, u64), StoreError> {
        let connection = self.open_read_only_connection()?;
        let (drives, positions): (i64, Option<i64>) = connection
            .query_row(
                "SELECT COUNT(*), SUM(position_count) FROM drive_route_positions WHERE vehicle_id = ?1",
                params![vehicle_id.to_string()],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .map_err(StoreError::Query)?;
        Ok((u64::try_from(drives).unwrap_or(0), u64::try_from(positions.unwrap_or(0)).unwrap_or(0)))
    }

    /// One bounded page of a drive's positions for the public read API, in
    /// `(date_ms, id)` order inside the half-open window `[from_ms, to_ms)`,
    /// after the keyset `after`, with the arguments and limits of
    /// `drive_positions_window_page`. A drive with a stored route is served
    /// from it. A collected drive uses its own positions. An imported
    /// drive awaiting its first route is unavailable until the backfill
    /// records the result, including a genuinely empty route. That holds for
    /// one no backfill can serve too: its positions exist, so an empty page
    /// would be false. [`Self::drive_route_wait`] tells the cases apart. The
    /// caller looks the parent drive up first.
    pub fn public_drive_positions_page(
        &self,
        vehicle_id: Uuid,
        drive_id: i64,
        from_ms: i64,
        to_ms: i64,
        after: Option<(i64, i64)>,
        limit: u32,
    ) -> Result<Vec<PublicPositionRow>, StoreError> {
        if vehicle_id.is_nil() {
            return Err(StoreError::NilVehicleId);
        }
        if drive_id <= 0 {
            return Err(StoreError::InvalidDriveId);
        }
        let (after_date_ms, after_id) =
            validate_public_page_arguments(from_ms, to_ms, after, limit, PUBLIC_POSITIONS_MAXIMUM_FETCH, (-1, 0))?;
        let mut connection = self.open_read_only_connection()?;
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Deferred)
            .map_err(StoreError::Begin)?;
        let stored: Option<(i64, i64, Vec<u8>)> = transaction
            .query_row(
                "SELECT position_count, json_bytes, positions FROM drive_route_positions
                  WHERE vehicle_id = ?1 AND drive_id = ?2",
                params![vehicle_id.to_string(), drive_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()
            .map_err(StoreError::Query)?;
        let Some((count, json_bytes, blob)) = stored else {
            let page = Self::collected_position_page_in(
                &transaction,
                vehicle_id,
                drive_id,
                from_ms,
                to_ms,
                (after_date_ms, after_id),
                limit,
            )?;
            // Decide on the same snapshot as both reads. A filtered empty
            // page is valid if the collector has positions outside the window.
            if page.is_empty()
                && !hub_ids::is_hub_id(drive_id)
                && transaction.query_row(
                    "SELECT EXISTS(SELECT 1 FROM hub_metadata WHERE key = ?1)",
                    params![history_position_checkpoint_key(vehicle_id)],
                    |row| row.get::<_, bool>(0),
                ).map_err(StoreError::Query)?
                && !drive_has_positions_in(&transaction, vehicle_id, drive_id)?
            {
                return Err(StoreError::DriveRoutePending);
            }
            return Ok(page);
        };
        drop(transaction);
        let route = StoredRoute { vehicle_id, drive_id, count, json_bytes, blob };
        let kept = lock_decoded_routes().take(&route);
        let decoded = match kept {
            Some(decoded) => decoded,
            None => {
                let mut positions = decode_drive_route(&route.blob, json_bytes, count, drive_id)?;
                positions.sort_unstable_by_key(|position| (position.date_ms, position.id));
                DecodedRoute { route, positions }
            }
        };
        let positions = &decoded.positions;
        let start = positions.partition_point(|position| {
            position.date_ms < from_ms || (position.date_ms, position.id) <= (after_date_ms, after_id)
        });
        let inside = positions[start..].partition_point(|position| position.date_ms < to_ms);
        let end = start + inside.min(usize::try_from(limit).unwrap_or(usize::MAX));
        let page = positions[start..end]
            .iter()
            .map(|position| PublicPositionRow { position: position.clone(), terrain: None })
            .collect();
        // More of the window is left: the next page asks for the same route.
        if end < start + inside {
            lock_decoded_routes().keep(decoded);
        }
        Ok(page)
    }
}

#[cfg(test)]
mod view_revision_tests {
    use super::*;

    fn run(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    fn put_view(connection: &Connection, vehicle: Uuid, revision: Option<Uuid>) {
        let view = serde_json::json!({
            "binding": {
                "installation_id": run(1), "account_id": run(2), "vehicle_id": vehicle,
                "generation": 1, "selected_car_id": 101
            },
            "checkpoint": { "version": 1, "ranges": [] },
            "superseded": false,
            "drives": [7],
            "charges": [8],
            "completed_dates": { "drive_end_ms": 5, "charge_end_ms": 6 },
            "revision": revision,
        });
        put_metadata_in(connection, &history_refresh_view_key(&vehicle.to_string()), &view.to_string()).unwrap();
    }

    fn publish(connection: &Connection, vehicle: Uuid, run_id: Uuid) {
        let revision = PhysicalV3ImportRevision { run_id, kept: None, head: None, completed_dates: None };
        put_physical_v3_import_revision_in(connection, vehicle, &revision).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn only_the_hubs_samples_without_a_required_figure_are_counted() {
        let connection = Connection::open_in_memory().unwrap();
        connection
            .execute_batch(
                "CREATE TABLE materialised_charge_samples (
                     vehicle_id TEXT NOT NULL, sample_id INTEGER NOT NULL,
                     charge_id INTEGER NOT NULL, sample_json TEXT NOT NULL,
                     PRIMARY KEY (vehicle_id, sample_id))",
            )
            .unwrap();
        let whole = r#"{"charger_power_kw":7.0,"charge_energy_added_kwh":1.0,"ideal_range_km":300.0}"#;
        let without_power = r#"{"charger_power_kw":null,"charge_energy_added_kwh":1.0,"ideal_range_km":300.0}"#;
        let without_range = r#"{"charger_power_kw":7.0,"charge_energy_added_kwh":1.0}"#;
        for (vehicle, sample, json) in [
            (run(5), hub_ids::HUB_ID_BASE, whole),
            (run(5), hub_ids::HUB_ID_BASE + 1, without_power),
            (run(5), hub_ids::HUB_ID_BASE + 2, without_range),
            (run(5), 7, without_power),
            (run(6), hub_ids::HUB_ID_BASE, without_power),
        ] {
            connection
                .execute(
                    "INSERT INTO materialised_charge_samples VALUES (?1, ?2, 1, ?3)",
                    params![vehicle.to_string(), sample, json],
                )
                .unwrap();
        }
        assert_eq!(history_samples_without_figures_in(&connection, run(5)).unwrap(), 2);
    }

    /// R3-5: a full import that published after the view (an older build's, which
    /// does not supersede it) leaves the view counting for nothing.
    #[test]
    fn a_view_counts_only_while_its_import_revision_is_the_published_one() {
        let connection = Connection::open_in_memory().unwrap();
        connection
            .execute("CREATE TABLE hub_metadata(key TEXT PRIMARY KEY, value TEXT NOT NULL)", [])
            .unwrap();
        let vehicle = run(3);
        let key = vehicle.to_string();
        let ids = |connection: &Connection| {
            history_refresh_view_imported_ids_in(connection, &key, SourceDbProjectionStateEntity::Drive).unwrap()
        };

        publish(&connection, vehicle, run(10));
        put_view(&connection, vehicle, Some(run(10)));
        assert!(current_history_refresh_view_in(&connection, &key).unwrap().is_some());
        assert_eq!(ids(&connection), [7]);
        assert!(history_refresh_view_completed_dates_in(&connection, vehicle).unwrap().is_some());

        // Another import publishes without superseding it.
        publish(&connection, vehicle, run(11));
        assert!(current_history_refresh_view_in(&connection, &key).unwrap().is_none());
        assert_eq!(history_refresh_view_completed_dates_in(&connection, vehicle).unwrap(), None);
        assert_eq!(ids(&connection), [7], "its IDs are source IDs whatever the revision (N1)");

        // A record that names no revision (a previous build's) gives no basis
        // or dates either, but its IDs still count.
        put_view(&connection, vehicle, None);
        assert!(current_history_refresh_view_in(&connection, &key).unwrap().is_none());
        assert_eq!(ids(&connection), [7]);
        // Nor does one when no revision is published.
        connection.execute("DELETE FROM hub_metadata WHERE key LIKE 'physical_v3_import_revision:%'", []).unwrap();
        put_view(&connection, vehicle, Some(run(10)));
        assert!(current_history_refresh_view_in(&connection, &key).unwrap().is_none());
        assert_eq!(ids(&connection), [7]);
    }

    /// N1: after an upgrade the view record has no revision and the next full
    /// import follows a refusal straight away. The view's drives are still
    /// source-owned for the seam: not Hub-side, and one the source deleted
    /// goes as stale instead of surviving as a Hub row.
    #[test]
    fn a_record_without_a_revision_keeps_its_drives_source_owned_in_a_full_import_plan() {
        use crate::import::source_db::seam::HubCoverage;
        let directory = crate::private_tempdir().expect("tempdir");
        let store = HubStore::initialize(directory.path()).expect("store");
        let source = store
            .register_source(&SourceDescriptor::new(crate::db::IMPORT_SOURCE_KIND, "n1"), 1_000)
            .expect("source");
        let vehicle = store
            .register_vehicle(&VehicleDescriptor::new(source.source_id, "n1"), 1_001)
            .expect("vehicle")
            .vehicle_id;
        let key = vehicle.to_string();
        let connection = store.open().expect("connection");
        for id in [41_000_i64, 41_001] {
            connection
                .execute(
                    "INSERT INTO materialised_drives(vehicle_id, drive_id, car_id, drive_json)
                     VALUES (?1, ?2, 1, '{\"start_date_ms\": 1000, \"end_date_ms\": 2000}')",
                    params![key.as_str(), id],
                )
                .expect("stored drive");
        }
        // The previous build's record: no revision, both drives in it.
        let view = serde_json::json!({
            "binding": {
                "installation_id": run(1), "account_id": run(2), "vehicle_id": vehicle,
                "generation": 1, "selected_car_id": 101
            },
            "checkpoint": { "version": 1, "ranges": [] },
            "superseded": false,
            "drives": [41_000, 41_001],
            "charges": [],
        });
        put_metadata_in(&connection, &history_refresh_view_key(&key), &view.to_string()).unwrap();
        assert!(history_refresh_view_in(&connection, &key).unwrap().is_some_and(|view| view.revision.is_none()));

        let prior = durable_prior_imported_drive_ids_in_transaction(&connection, &key).unwrap();
        assert_eq!(prior, HashSet::from([41_000, 41_001]));
        let coverage = HubCoverage::for_store(&connection, &key).unwrap();
        let hub = import_seam_hub_drives_in_connection(&connection, &key, &coverage, &prior).unwrap();
        assert!(hub.hub_side.is_empty(), "no Hub-owned planning: {:?}", hub.hub_side);
        assert_eq!(hub.rows.imported_drives, [41_000, 41_001]);
        // The source no longer has either: both go, neither is kept as the Hub's.
        let (_, plan) = import_seam_plan_in_transaction(&connection, vehicle, &[], &[], &prior).unwrap();
        assert_eq!(plan.drives.stale, [41_000, 41_001]);
        assert!(plan.drives.hub_kept.is_empty() && plan.drives.superseded.is_empty(), "{plan:?}");
    }
}
