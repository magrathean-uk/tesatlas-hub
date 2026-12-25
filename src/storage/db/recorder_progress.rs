// SPDX-License-Identifier: AGPL-3.0-only

/// Local diagnostics for a continuous poller. None of these values changes
/// the service readiness contract or the authenticated wire representation.
#[derive(Clone, Copy)]
pub(crate) struct RecorderTiming {
    pub(crate) cadence: crate::config::CollectorCadence,
    pub(crate) owner_wire: bool,
}

impl RecorderTiming {
    pub(crate) fn for_config(config: &crate::config::HubConfig) -> Option<Self> {
        let collector = &config.collector;
        if config.is_history_only()
            || collector.interval_seconds == 0
            || collector.mode != crate::config::CollectionMode::AlwaysOn
            || collector.fleet_telemetry.is_some()
        {
            return None;
        }
        Some(Self {
            cadence: collector.cadence().ok()?,
            owner_wire: crate::config::collector_mode(collector).is_owner_wire(),
        })
    }

    fn limit_ms(self, phase: &str) -> i64 {
        let c = self.cadence;
        let interval = match (self.owner_wire, phase) {
            (true, "driving") => c.driving.max(c.driving_stream),
            (true, "charging") => c.charging,
            (true, "updating") => c.updating,
            (true, _) => c.online,
            (false, "driving") => c.fleet.driving,
            (false, "charging") => c.fleet.charging,
            (false, "updating") => c.fleet.updating,
            (false, _) => c.fleet.online,
        };
        // Two missed intervals, with scheduling slack and a lower bound
        // for fast streams. A slow consented cadence needs its own budget.
        i64::try_from(interval.as_millis())
            .unwrap_or(i64::MAX)
            .saturating_mul(2)
            .saturating_add(15_000)
            .max(60_000)
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecorderProgress {
    pub heartbeat_at_ms: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_local_recovery: Option<RecorderLocalRecovery>,
    pub lease_current: bool,
    pub account_state: Option<String>,
    pub consecutive_unreachable: u32,
    pub rate_limited_until_ms: Option<i64>,
    pub unreachable_until_ms: Option<i64>,
    pub available_bytes: Option<u64>,
    pub vehicles: Vec<RecorderVehicleProgress>,
}

/// The previous heartbeat bounds the interruption. It does not establish
/// when the other process exited or whether any observations were lost.
#[derive(Debug, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecorderLocalRecovery {
    pub count: u64,
    pub previous_heartbeat_at_ms: i64,
    pub replaced_at_ms: i64,
}

impl RecorderLocalRecovery {
    const KEY: &'static str = "collector_local_recovery_v1";

    fn read(connection: &Connection) -> Result<Option<Self>, StoreError> {
        // Invalid advisory metadata cannot authorise a lease transfer or
        // prevent the next verified replacement from being counted.
        Ok(metadata_value_in(connection, Self::KEY)?
            .and_then(|raw| serde_json::from_str::<Self>(&raw).ok())
            .filter(|item| item.count > 0 && item.previous_heartbeat_at_ms <= item.replaced_at_ms))
    }

    fn record(
        transaction: &Transaction<'_>,
        previous_heartbeat_at_ms: i64,
        replaced_at_ms: i64,
    ) -> Result<(), StoreError> {
        let count = Self::read(transaction)?.map_or(1, |last| last.count.saturating_add(1));
        let record = Self {
            count,
            previous_heartbeat_at_ms,
            replaced_at_ms,
        };
        let value = serde_json::to_string(&record).map_err(StoreError::SerializeLifecycleRow)?;
        put_metadata_in(transaction, Self::KEY, &value)
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecorderVehicleProgress {
    pub vehicle_id: Uuid,
    pub phase: String,
    pub hold: String,
    /// The stored reason word of the hold, for the service log only.
    #[serde(skip)]
    pub hold_reason: String,
    pub capture_state: &'static str,
    pub stale_after_ms: i64,
    pub last_observed_at_ms: Option<i64>,
    pub last_received_at_ms: Option<i64>,
    /// The newest receipt of any of the Hub's own reads of this car, account
    /// list entries included. An unchanged car advances it at most every
    /// `DISCOVERY_PRESENCE_REFRESH_MS`, after a successful list and a commit.
    pub last_contact_ms: Option<i64>,
    pub last_durable_write_ms: Option<i64>,
    pub open_drive_since_ms: Option<i64>,
    pub open_charge_since_ms: Option<i64>,
    pub last_completed_drive_ms: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unaccounted_movement: Option<crate::lifecycle::UnaccountedMovement>,
    pub last_completed_charge_ms: Option<i64>,
    pub last_live_publication_ms: Option<i64>,
    pub reader_head_sequence: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pending_changes: Option<i64>,
    pub oldest_pending_revision: Option<i64>,
    pub next_probe_ms: Option<i64>,
}

impl RecorderVehicleProgress {
    fn assess(&self, now: i64, since: i64, quarantined: bool, resume: Option<i64>) -> &'static str {
        if quarantined {
            return "quarantined";
        }
        if self.hold != "none" {
            return "held";
        }
        if self.open_drive_since_ms.is_none() && self.open_charge_since_ms.is_none() {
            match self.phase.as_str() {
                "asleep" => return "asleep",
                "offline" => return "offline",
                "suspended" if resume.is_some_and(|until| until > now) => return "suspended",
                _ => {}
            }
        }
        // Repeated discovery and fresh data for another vehicle must never
        // extend this car's deadline. Receipt alone cannot refresh old data.
        let latest = self.last_observed_at_ms.zip(self.last_received_at_ms);
        if latest
            .is_some_and(|(observed, received)| observed.max(received) > now.saturating_add(60_000))
            || since > now.saturating_add(60_000)
        {
            return "clock_skew";
        }
        let progress = latest.map(|(observed, received)| observed.min(received));
        if progress.is_some_and(|at| now.saturating_sub(at) <= self.stale_after_ms) {
            return "current";
        }
        if now.saturating_sub(since) <= self.stale_after_ms {
            return "awaiting_data";
        }
        "stalled"
    }
}

// Store a write time inside the same transaction as the operation. An
// observer only sees the mark once the transaction has committed. This
// measures the write, not the later return from fsync.
fn recorder_write_mark(
    tx: &Transaction<'_>,
    vehicle_id: Uuid,
    operation: &str,
) -> Result<(), StoreError> {
    tx.execute(
        "INSERT INTO hub_metadata(key,value)
         VALUES (?1, CAST(CAST(unixepoch('subsec') * 1000 AS INTEGER) AS TEXT))
         ON CONFLICT(key) DO UPDATE SET value=excluded.value",
        [format!("recorder_{operation}_ms:{vehicle_id}")],
    )
    .map_err(StoreError::Query)?;
    Ok(())
}

impl HubStore {
    pub fn recorder_progress(
        &self,
        config: &crate::config::HubConfig,
        now_ms: i64,
    ) -> Result<Option<RecorderProgress>, StoreError> {
        RecorderTiming::for_config(config)
            .map(|timing| self.read_recorder_progress(timing, now_ms, true))
            .transpose()
    }

    pub(crate) fn read_recorder_progress(
        &self,
        timing: RecorderTiming,
        now_ms: i64,
        include_history: bool,
    ) -> Result<RecorderProgress, StoreError> {
        let mut connection = self.open_read_only_connection()?;
        let tx = connection.transaction().map_err(StoreError::Begin)?;
        let (
            heartbeat_at_ms,
            lease_current,
            account_state,
            consecutive_unreachable,
            rate_limited_until_ms,
            unreachable_until_ms,
        ) = tx
            .query_row(
                "SELECT lease.heartbeat_at_ms,
                    coalesce(lease.state = 'active' AND lease.lease_until_ms > ?1, 0),
                    account.state, coalesce(account.consecutive_unreachable, 0),
                    account.rate_limited_until_ms, account.unreachable_until_ms
               FROM (SELECT 1 AS id) AS singleton
               LEFT JOIN supervised_collector_lease lease ON lease.singleton_id = singleton.id
               LEFT JOIN collector_account_state account ON account.singleton_id = singleton.id",
                [now_ms],
                |r| {
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get(4)?,
                        r.get(5)?,
                    ))
                },
            )
            .map_err(StoreError::Query)?;
        let mut statement = tx.prepare(
            "SELECT v.vehicle_id, coalesce(s.phase,'unknown'), coalesce(s.hold,'none'),
                    coalesce(s.phase_since_ms,v.created_at_ms), s.suspended_until_ms, s.next_probe_ms,
                    h.head_sequence, coalesce(s.reason_code,'')
               FROM vehicles v
               LEFT JOIN collector_vehicle_state s ON s.vehicle_id = v.vehicle_id
               LEFT JOIN sync_heads h ON h.vehicle_id = v.vehicle_id
              WHERE v.retired_at_ms IS NULL AND (s.vehicle_id IS NOT NULL OR EXISTS (
                  SELECT 1 FROM vehicle_identity_aliases a
                   WHERE a.vehicle_id = v.vehicle_id AND a.alias_kind = 'tesla_eid'))
              ORDER BY v.vehicle_id",
        ).map_err(StoreError::Query)?;
        let mut rows = statement.query([]).map_err(StoreError::Query)?;
        let mut vehicles = Vec::new();
        while let Some(row) = rows.next().map_err(StoreError::Query)? {
            let key: String = row.get(0).map_err(StoreError::Query)?;
            let vehicle_id =
                Uuid::parse_str(&key).map_err(|_| StoreError::InvalidLifecycleSession)?;
            let phase: String = row.get(1).map_err(StoreError::Query)?;
            let hold = row.get(2).map_err(StoreError::Query)?;
            let since = row.get(3).map_err(StoreError::Query)?;
            let resume = row.get(4).map_err(StoreError::Query)?;
            let next_probe_ms = row.get(5).map_err(StoreError::Query)?;
            let reader_head_sequence = row.get(6).map_err(StoreError::Query)?;
            let hold_reason = row.get(7).map_err(StoreError::Query)?;
            let (last_observed_at_ms, last_received_at_ms) = tx.query_row(
                "SELECT max(observed_at_ms), max(received_at_ms) FROM current_observations
                  WHERE vehicle_id = ?1 AND record_type IN
                    ('owner_api_vehicle_data_v1','fleet_api_vehicle_data_v1','tesla_stream_update_v1')",
                [&key], |r| Ok((r.get(0)?, r.get(1)?)),
            ).map_err(StoreError::Query)?;
            let last_contact_ms = tx
                .query_row(
                    concat!(
                        "SELECT max(o.received_at_ms) FROM current_observations o
                           JOIN sources s ON s.source_id = o.source_id
                          WHERE o.vehicle_id = ?1 AND s.source_kind <> ?2
                            AND o.record_type IN ",
                        hub_record_types_sql!()
                    ),
                    params![&key, IMPORT_SOURCE_KIND],
                    |r| r.get(0),
                )
                .map_err(StoreError::Query)?;
            let mark = |operation: &str| -> Result<Option<i64>, StoreError> {
                Ok(
                    metadata_value_in(&tx, &format!("recorder_{operation}_ms:{key}"))?
                        .and_then(|value| value.parse().ok()),
                )
            };
            let oldest_pending_revision: Option<i64> = tx
                .query_row(
                    "SELECT min(revision) FROM sync_mutations WHERE vehicle_id=?1 AND published=0",
                    [&key],
                    |r| r.get(0),
                )
                .map_err(StoreError::Query)?;
            let pending_changes =
                if oldest_pending_revision.is_none() {
                    Some(0)
                } else if include_history {
                    Some(tx.query_row(
                    "SELECT count(*) FROM sync_mutations WHERE vehicle_id=?1 AND published=0",
                    [&key],
                    |r| r.get(0),
                )
                .map_err(StoreError::Query)?)
                } else {
                    None
                };
            let state = load_lifecycle_state_in_transaction(&tx, vehicle_id)?;
            let open = state.as_ref().and_then(|s| {
                crate::lifecycle::OpenSessionState::decode(&s.open_session_json).ok()
            });
            let quarantined = state
                .as_ref()
                .is_some_and(|s| s.quarantined || open.is_none());
            let open_drive_since_ms = open
                .as_ref()
                .and_then(|s| s.open_drive.as_ref())
                .map(|d| d.start_date_ms);
            let open_charge_since_ms = open
                .as_ref()
                .and_then(|s| s.open_charge.as_ref())
                .map(|c| c.start_date_ms);
            // History aggregates are only for an explicit status command.
            // The periodic watchdog never scans historical rows.
            let (last_completed_drive_ms, last_completed_charge_ms) = if include_history {
                tx.query_row(
                    "SELECT (SELECT max(json_extract(drive_json,'$.end_date_ms')) FROM materialised_drives WHERE vehicle_id=?1),
                            (SELECT max(json_extract(charge_json,'$.end_date_ms')) FROM materialised_charges WHERE vehicle_id=?1)",
                    [&key], |r| Ok((r.get(0)?, r.get(1)?)),
                ).map_err(StoreError::Query)?
            } else {
                (None, None)
            };
            let mut item = RecorderVehicleProgress {
                vehicle_id,
                stale_after_ms: timing.limit_ms(&phase),
                phase,
                hold,
                hold_reason,
                capture_state: "unknown",
                last_observed_at_ms,
                last_received_at_ms,
                last_contact_ms,
                last_durable_write_ms: mark("write")?,
                open_drive_since_ms,
                open_charge_since_ms,
                last_completed_drive_ms,
                unaccounted_movement: open.as_ref().and_then(|s| s.unaccounted_movement),
                last_completed_charge_ms,
                last_live_publication_ms: mark("publish")?,
                reader_head_sequence,
                pending_changes,
                oldest_pending_revision,
                next_probe_ms,
            };
            item.capture_state = item.assess(now_ms, since, quarantined, resume);
            vehicles.push(item);
        }
        let available_bytes = rustix::fs::statvfs(self.database_path())
            .ok()
            .map(|stats| stats.f_bavail.saturating_mul(stats.f_frsize));
        let last_local_recovery = if include_history {
            RecorderLocalRecovery::read(&tx)?
        } else {
            None
        };
        Ok(RecorderProgress {
            heartbeat_at_ms,
            last_local_recovery,
            lease_current,
            account_state,
            consecutive_unreachable,
            rate_limited_until_ms,
            unreachable_until_ms,
            available_bytes,
            vehicles,
        })
    }
}
