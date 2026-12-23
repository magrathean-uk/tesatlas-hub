// SPDX-License-Identifier: AGPL-3.0-only

// A recorder-only installation has no PostgreSQL car key. Keep the
// provider key in the immutable 2.1 binding and in the physical car's eid.
// Assign a small local key only for the physical projection, whose car and
// foreign keys are signed 16-bit values. Never change a published mapping.
const RECORDER_CAR_KEY: &str = "recorder_physical_car:";

// Never select an import which lost its kept stage or has a promotion
// in flight. The publication gate rechecks eligibility and the full plan
// before a candidate can replace a served head.
const RECORDER_VEHICLES: &str = "FROM vehicles v
       JOIN sources s USING (source_id)
       JOIN materialised_cars c USING (vehicle_id)
       JOIN sync_bases b USING (vehicle_id)
      WHERE v.retired_at_ms IS NULL
        AND s.source_kind IN ('owner_api_compat','fleet_api_compat')
        AND NOT EXISTS (SELECT 1 FROM import_projection_heads WHERE vehicle_id=v.vehicle_id)
        AND NOT EXISTS (SELECT 1 FROM import_projection_state_heads WHERE vehicle_id=v.vehicle_id)
        AND NOT EXISTS (SELECT 1 FROM import_generations WHERE vehicle_id=v.vehicle_id)
        AND NOT EXISTS (SELECT 1 FROM hub_metadata WHERE key IN (
            'physical_v3_kept:' || v.vehicle_id,
            'physical_v3_import_revision:' || v.vehicle_id,
            'import_publication_intent:' || v.vehicle_id))";

// The recorder allocates a new, increasing state ID on each transition.
// Compare the last state actually packed, never the clock or a later read
// of a live table. The primary key supplies the last ID without a scan.
const RECORDER_STATE_KEY: &str = "recorder_physical_state:";

/// The least time between two heads that only a change of state asks for.
/// Every head is built from the whole history, and a car with a poor
/// connection can change between online and offline many times an hour. A
/// closed drive or charge publishes at once and takes the states with it.
const RECORDER_STATE_HEAD_INTERVAL_MS: i64 = 60 * 60 * 1_000;

/// Whether a recorder car has no published head yet, or has a newer state
/// than the last head and that head is old enough.
fn recorder_bootstrap_due_in(connection: &Connection) -> bool {
    let sql = format!(
        "SELECT (SELECT receipt_id FROM pending_physical_v3_admissions
                  WHERE vehicle_id = v.vehicle_id),
                (SELECT value FROM hub_metadata WHERE key = ?1 || v.vehicle_id),
                COALESCE((SELECT state_id FROM materialised_states
                           WHERE vehicle_id = v.vehicle_id
                           ORDER BY state_id DESC LIMIT 1), 0)
           {RECORDER_VEHICLES}"
    );
    let now_ms = recorder_clock_ms();
    let due = || -> rusqlite::Result<bool> {
        let mut query = connection.prepare(&sql)?;
        let mut rows = query.query(params![RECORDER_STATE_KEY])?;
        while let Some(row) = rows.next()? {
            let receipt: Option<String> = row.get(0)?;
            let published: Option<String> = row.get(1)?;
            if recorder_head_due(receipt.as_deref(), published.as_deref(), row.get(2)?, now_ms) {
                return Ok(true);
            }
        }
        Ok(false)
    };
    due().unwrap_or(false)
}

/// `published` is `receipt:state:time`; an earlier build wrote no time.
fn recorder_head_due(
    receipt: Option<&str>,
    published: Option<&str>,
    last_state_id: i64,
    now_ms: i64,
) -> bool {
    let Some(packed) = receipt.and_then(|receipt| {
        published?.strip_prefix(receipt)?.strip_prefix(':')
    }) else {
        return true;
    };
    let (state, at_ms) = match packed.split_once(':') {
        Some((state, at_ms)) => (state, at_ms.parse::<i64>().ok()),
        None => (packed, None),
    };
    // A clock set back must not hold the head for longer than the interval.
    state != last_state_id.to_string()
        && at_ms.is_none_or(|at_ms| {
            !(0..RECORDER_STATE_HEAD_INTERVAL_MS).contains(&now_ms.saturating_sub(at_ms))
        })
}

fn recorder_clock_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|elapsed| i64::try_from(elapsed.as_millis()).ok())
        .unwrap_or(0)
}

/// How many rows one page of a recorder car's history holds. Tests cross the
/// page boundary with a few rows.
const RECORDER_PAGE_ROWS: i64 = if cfg!(test) { 2 } else { 4_096 };

/// The history of a car that was never imported, read in pages from one read
/// transaction. Every read sees the commit that the opening read saw. Drop
/// it as soon as the rows are read: it holds the WAL back.
pub(crate) struct RecorderHistory {
    connection: Connection,
    vehicle: String,
    pub(crate) car: ProjectionCar,
    /// The newest state of the snapshot, zero without one.
    pub(crate) last_state_id: i64,
}

impl RecorderHistory {
    /// Each page of one table in id order. `sql` takes the vehicle, the last
    /// id read and the page size, and gives the id and the row's JSON.
    fn pages<T: DeserializeOwned, E: From<StoreError>>(
        &self,
        sql: &str,
        of_this_car: impl Fn(&T) -> bool,
        mut visit: impl FnMut(Vec<T>) -> Result<(), E>,
    ) -> Result<(), E> {
        let mut statement = self.connection.prepare(sql).map_err(StoreError::Query)?;
        let mut after = 0_i64;
        loop {
            let mut page = Vec::new();
            let mut rows = statement
                .query(params![self.vehicle, after, RECORDER_PAGE_ROWS])
                .map_err(StoreError::Query)?;
            while let Some(row) = rows.next().map_err(StoreError::Query)? {
                after = row.get(0).map_err(StoreError::Query)?;
                let json: String = row.get(1).map_err(StoreError::Query)?;
                let value: T =
                    serde_json::from_str(&json).map_err(StoreError::DeserializeLifecycleRow)?;
                if !of_this_car(&value) {
                    return Err(StoreError::LineageCatalogConflict.into());
                }
                page.push(value);
            }
            if page.is_empty() {
                return Ok(());
            }
            visit(page)?;
        }
    }

    /// Every drive. Sessions are few, and the plan needs them together.
    pub(crate) fn drives(&self) -> Result<Vec<ProjectionDrive>, StoreError> {
        let mut drives = Vec::new();
        self.pages(
            "SELECT drive_id, drive_json FROM materialised_drives
              WHERE vehicle_id = ?1 AND drive_id > ?2 ORDER BY drive_id LIMIT ?3",
            |drive: &ProjectionDrive| drive.car_id == self.car.id,
            |page| {
                drives.extend(page);
                Ok::<(), StoreError>(())
            },
        )?;
        Ok(drives)
    }

    /// Every charge, as [`Self::drives`].
    pub(crate) fn charges(&self) -> Result<Vec<crate::hub_pack::ProjectionCharge>, StoreError> {
        let mut charges = Vec::new();
        self.pages(
            "SELECT charge_id, charge_json FROM materialised_charges
              WHERE vehicle_id = ?1 AND charge_id > ?2 ORDER BY charge_id LIMIT ?3",
            |charge: &crate::hub_pack::ProjectionCharge| charge.car_id == self.car.id,
            |page| {
                charges.extend(page);
                Ok::<(), StoreError>(())
            },
        )?;
        Ok(charges)
    }

    pub(crate) fn position_pages<E: From<StoreError>>(
        &self,
        visit: impl FnMut(Vec<ProjectionPosition>) -> Result<(), E>,
    ) -> Result<(), E> {
        self.pages(
            "SELECT position_id, position_json FROM materialised_positions
              WHERE vehicle_id = ?1 AND position_id > ?2 ORDER BY position_id LIMIT ?3",
            |position: &ProjectionPosition| position.car_id == self.car.id,
            visit,
        )
    }

    pub(crate) fn charge_sample_pages<E: From<StoreError>>(
        &self,
        visit: impl FnMut(Vec<crate::hub_pack::ProjectionChargeSample>) -> Result<(), E>,
    ) -> Result<(), E> {
        // A sample names its charge, not its car.
        self.pages(
            "SELECT sample_id, sample_json FROM materialised_charge_samples
              WHERE vehicle_id = ?1 AND sample_id > ?2 ORDER BY sample_id LIMIT ?3",
            |_| true,
            visit,
        )
    }

    pub(crate) fn state_pages<E: From<StoreError>>(
        &self,
        visit: impl FnMut(Vec<crate::hub_pack::ProjectionState>) -> Result<(), E>,
    ) -> Result<(), E> {
        self.pages(
            "SELECT state_id, state_json FROM materialised_states
              WHERE vehicle_id = ?1 AND state_id > ?2 ORDER BY state_id LIMIT ?3",
            |state: &crate::hub_pack::ProjectionState| state.car_id == self.car.id,
            visit,
        )
    }

    pub(crate) fn update_pages<E: From<StoreError>>(
        &self,
        visit: impl FnMut(Vec<crate::hub_pack::ProjectionUpdate>) -> Result<(), E>,
    ) -> Result<(), E> {
        self.pages(
            "SELECT update_id, update_json FROM materialised_updates
              WHERE vehicle_id = ?1 AND update_id > ?2 ORDER BY update_id LIMIT ?3",
            |update: &crate::hub_pack::ProjectionUpdate| update.car_id == self.car.id,
            visit,
        )
    }
}

impl HubStore {
    /// Opens the read snapshot a recorder car's head is built from.
    pub(crate) fn open_recorder_history(
        &self,
        vehicle_id: Uuid,
    ) -> Result<RecorderHistory, StoreError> {
        let connection = self.open_read_only_connection()?;
        connection.execute_batch("BEGIN").map_err(StoreError::Begin)?;
        let vehicle = vehicle_id.to_string();
        let car = connection
            .query_row(
                "SELECT car_json FROM materialised_cars WHERE vehicle_id = ?1",
                params![vehicle],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .map_err(StoreError::Query)?
            .ok_or(StoreError::LineageCatalogConflict)?;
        let car = serde_json::from_str(&car).map_err(StoreError::DeserializeLifecycleRow)?;
        let last_state_id = connection
            .query_row(
                "SELECT COALESCE(MAX(state_id), 0) FROM materialised_states WHERE vehicle_id = ?1",
                params![vehicle],
                |row| row.get(0),
            )
            .map_err(StoreError::Query)?;
        Ok(RecorderHistory {
            connection,
            vehicle,
            car,
            last_state_id,
        })
    }

    /// Only acknowledge a recorder state after the corresponding signed
    /// head is visible. A crash before this write leaves the refresh due.
    pub(crate) fn record_published_recorder_state(
        &self,
        _gate: &PublicationGate,
        vehicle_id: Uuid,
        receipt: &str,
        last_state_id: i64,
    ) -> Result<(), StoreError> {
        let connection = self.open()?;
        put_metadata_in(
            &connection,
            &format!("{RECORDER_STATE_KEY}{vehicle_id}"),
            &format!("{receipt}:{last_state_id}:{}", recorder_clock_ms()),
        )
    }

    pub(crate) fn recorder_physical_vehicles(&self) -> Result<Vec<Uuid>, StoreError> {
        let connection = self.open_read_only_connection()?;
        let mut query = connection
            .prepare(&format!(
                "SELECT v.vehicle_id {RECORDER_VEHICLES} ORDER BY v.vehicle_id"
            ))
            .map_err(StoreError::Query)?;
        let rows = query
            .query_map([], |row| row.get::<_, String>(0))
            .map_err(StoreError::Query)?;
        rows.map(|row| {
            row.map_err(StoreError::Query)?
                .parse()
                .map_err(|_| StoreError::LineageCatalogConflict)
        })
        .collect()
    }

    pub(crate) fn recorder_car_created(&self, vehicle_id: Uuid) -> Result<Option<i64>, StoreError> {
        self.open_read_only_connection()?
            .query_row(
                &format!("SELECT v.created_at_ms {RECORDER_VEHICLES} AND v.vehicle_id=?1"),
                params![vehicle_id.to_string()],
                |row| row.get(0),
            )
            .optional()
            .map_err(StoreError::Query)
    }

    fn physical_projection_binding_in(
        connection: &Connection,
        vehicle_id: Uuid,
    ) -> Result<ProjectionBinding, StoreError> {
        let mut binding = Self::v2_projection_binding_in(connection, vehicle_id)?;
        if binding.selected_car_id > i64::from(i16::MAX) {
            let key = format!("{RECORDER_CAR_KEY}{vehicle_id}");
            if let Some(value) = connection
                .query_row(
                    "SELECT value FROM hub_metadata WHERE key=?1",
                    params![key],
                    |row| row.get::<_, String>(0),
                )
                .optional()
                .map_err(StoreError::Query)?
            {
                let id = value
                    .parse::<i16>()
                    .ok()
                    .filter(|&id| id > 0)
                    .ok_or(StoreError::LineageCatalogConflict)?;
                binding.selected_car_id = i64::from(id);
            }
        }
        Ok(binding)
    }

    fn physical_projection_binding(
        &self,
        vehicle_id: Uuid,
    ) -> Result<ProjectionBinding, StoreError> {
        let mut connection = self.open_read_only_connection()?;
        let tx = connection
            .transaction_with_behavior(TransactionBehavior::Deferred)
            .map_err(StoreError::Begin)?;
        Self::physical_projection_binding_in(&tx, vehicle_id)
    }

    pub(crate) fn assign_recorder_car_id(
        &self,
        _gate: &PublicationGate,
        vehicle_id: Uuid,
    ) -> Result<(), StoreError> {
        let mut connection = self.open()?;
        let tx = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(StoreError::Begin)?;
        if Self::physical_projection_binding_in(&tx, vehicle_id)?.selected_car_id
            <= i64::from(i16::MAX)
        {
            return Ok(());
        }
        let used = {
            let mut query = tx
                .prepare(
                    "SELECT selected_car_id FROM v2_base_bindings WHERE selected_car_id<=32767
                  UNION SELECT CAST(value AS INTEGER) FROM hub_metadata WHERE key GLOB ?1",
                )
                .map_err(StoreError::Query)?;
            query
                .query_map(params![format!("{RECORDER_CAR_KEY}*")], |row| {
                    row.get::<_, i16>(0)
                })
                .map_err(StoreError::Query)?
                .collect::<Result<std::collections::BTreeSet<_>, _>>()
                .map_err(StoreError::Query)?
        };
        let id = (1..=i16::MAX)
            .rev()
            .find(|id| !used.contains(id))
            .ok_or(StoreError::LineageCatalogConflict)?;
        tx.execute(
            "INSERT INTO hub_metadata(key,value) VALUES(?1,?2)",
            params![format!("{RECORDER_CAR_KEY}{vehicle_id}"), id.to_string()],
        )
        .map_err(StoreError::Query)?;
        tx.commit().map_err(StoreError::LifecycleWrite)
    }
}

#[cfg(test)]
mod recorder_head_due_tests {
    use super::{RECORDER_STATE_HEAD_INTERVAL_MS, recorder_head_due};

    #[test]
    fn a_change_of_state_alone_waits_for_the_interval() {
        const AT: i64 = 1_800_000_000_000;
        let published = format!("receipt:4:{AT}");
        let due = |receipt, published, state, now_ms| {
            recorder_head_due(Some(receipt), Some(published), state, now_ms)
        };
        assert!(!due("receipt", &published, 5, AT));
        assert!(!due("receipt", &published, 5, AT + RECORDER_STATE_HEAD_INTERVAL_MS - 1));
        assert!(due("receipt", &published, 5, AT + RECORDER_STATE_HEAD_INTERVAL_MS));
        // The state the head holds never asks for another.
        assert!(!due("receipt", &published, 4, AT + 10 * RECORDER_STATE_HEAD_INTERVAL_MS));
        // A clock that was set back does not hold the head.
        assert!(due("receipt", &published, 5, AT - 1));
        // Without a head, or with a record of another head, nothing waits.
        assert!(recorder_head_due(None, Some(&published), 5, AT));
        assert!(recorder_head_due(Some("receipt"), None, 5, AT));
        assert!(due("another", &published, 4, AT));
        // The record of an earlier build has no time.
        assert!(!due("receipt", "receipt:4", 4, AT));
        assert!(due("receipt", "receipt:4", 5, AT));
    }
}
