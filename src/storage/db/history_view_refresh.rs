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

/// Why the vehicle's read model may not take an incremental view refresh:
/// the Hub's own collection is part of it (the import seam decides those
/// rows), or a drive repair layer reshapes its drives.
fn history_view_refresh_refusal_in(connection: &Connection, vehicle_id: Uuid) -> Result<Option<&'static str>, StoreError> {
    let vehicle_key = vehicle_id.to_string();
    if import_seam_present_in_connection(connection, &vehicle_key)? {
        return Ok(Some("import_seam"));
    }
    if drive_repair_layer_in(connection, vehicle_id)?.is_some() {
        return Ok(Some("drive_repair_layer"));
    }
    Ok(None)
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
}

impl HistoryViewWrites {
    pub(crate) fn rows(&self) -> u64 {
        self.drives_written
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

    /// See [`history_view_refresh_refusal_in`].
    pub(crate) fn history_view_refresh_refusal(&self, vehicle_id: Uuid) -> Result<Option<&'static str>, StoreError> {
        let connection = self.open_read_only_connection()?;
        history_view_refresh_refusal_in(&connection, vehicle_id)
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
        let mut writes = HistoryViewWrites::default();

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
                    if upsert_imported_drive_in_transaction(&transaction, &vehicle_key, &commit.drives[index])? {
                        writes.drives_written += 1;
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
                        writes.drives_removed += u64::try_from(
                            transaction
                                .execute(
                                    "DELETE FROM materialised_drives WHERE vehicle_id = ?1 AND drive_id = ?2",
                                    params![vehicle_key.as_str(), id],
                                )
                                .map_err(StoreError::LifecycleWrite)?,
                        )
                        .unwrap_or(0);
                    }
                }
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
                    writes.charges_written += u64::try_from(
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
                }
                Err(_) => {
                    writes.charges_removed += u64::try_from(
                        transaction
                            .execute(
                                "DELETE FROM materialised_charges
                                  WHERE vehicle_id = ?1 AND charge_id = ?2 AND charge_id < ?3",
                                params![vehicle_key.as_str(), id, HUB_ID_BASE],
                            )
                            .map_err(StoreError::LifecycleWrite)?,
                    )
                    .unwrap_or(0);
                }
            }
        }

        // Samples: every sample of an affected charge is written, and every
        // stored source sample of one that the source no longer has goes.
        let mut stored_samples = std::collections::BTreeSet::new();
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
                    stored_samples.insert(row.map_err(StoreError::Query)?);
                }
            }
        }
        for sample in commit.charge_samples {
            stored_samples.remove(&sample.id);
            let json = serde_json::to_string(sample).map_err(StoreError::SerializeLifecycleRow)?;
            writes.samples_written += u64::try_from(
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
        }
        for id in stored_samples {
            writes.samples_removed += u64::try_from(
                transaction
                    .execute(
                        "DELETE FROM materialised_charge_samples WHERE vehicle_id = ?1 AND sample_id = ?2",
                        params![vehicle_key.as_str(), id],
                    )
                    .map_err(StoreError::LifecycleWrite)?,
            )
            .unwrap_or(0);
        }

        // The IDs of an earlier record carry forward whatever its revision
        // (they are source IDs); its basis and dates do not.
        let prior = history_refresh_view_in(&transaction, &vehicle_key)?;
        let revision = physical_v3_import_revision_in(&transaction, vehicle_id)?.map(|revision| revision.run_id);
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
        };
        let value = serde_json::to_string(&view).map_err(StoreError::SerializeLifecycleRow)?;
        put_metadata_in(&transaction, &history_refresh_view_key(&vehicle_key), &value)?;
        self.maybe_stream_fault(StreamFaultPoint::Commit)?;
        transaction.commit().map_err(StoreError::LifecycleWrite)?;
        Ok(Ok(writes))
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
