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

/// How long a change of state alone waits before it is published. Each publication
/// reads and packs the car's whole history, so a car that wakes and sleeps through
/// the day must not cause one per change. A closed drive or charge asks for its own
/// publication, which carries the states along.
const RECORDER_STATE_WAIT_MS: i64 = 6 * 60 * 60 * 1000;

/// Whether a recorder car has no published head yet, or has held an unpublished state
/// for [`RECORDER_STATE_WAIT_MS`]. A state that starts after `now_ms` was written
/// while the clock was wrong and does not wait.
fn recorder_bootstrap_due_in(connection: &Connection, now_ms: i64) -> bool {
    let sql = format!(
        "SELECT EXISTS(SELECT 1 {RECORDER_VEHICLES}
           AND NOT EXISTS (
               SELECT 1 FROM pending_physical_v3_admissions p
                 JOIN hub_metadata m ON m.key = ?1 || p.vehicle_id
                WHERE p.vehicle_id = v.vehicle_id
                  AND substr(m.value, 1, length(p.receipt_id) + 1) = p.receipt_id || ':'
                  AND COALESCE((
                      SELECT json_extract(state_json, '$.start_date_ms') FROM materialised_states
                       WHERE vehicle_id = p.vehicle_id
                         AND state_id > CAST(substr(m.value, length(p.receipt_id) + 2) AS INTEGER)
                       ORDER BY state_id LIMIT 1
                  ) BETWEEN ?2 AND ?3, 1)))"
    );
    connection
        .query_row(
            &sql,
            params![RECORDER_STATE_KEY, now_ms.saturating_sub(RECORDER_STATE_WAIT_MS) + 1, now_ms],
            |row| row.get(0),
        )
        .unwrap_or(false)
}

impl HubStore {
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
            &format!("{receipt}:{last_state_id}"),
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
