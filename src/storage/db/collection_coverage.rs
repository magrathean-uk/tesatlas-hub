// SPDX-License-Identifier: AGPL-3.0-only

/// Schema v80: the collection windows this store covers, written beside the
/// window ledger so the import cutoff travels with `hub.sqlite` through backup,
/// restore and a new host. `gaps_json` holds the window's collection gaps at
/// handback; `vehicle_ends_json` holds each vehicle's end of the window (the
/// close for a vehicle with collection evidence at handback, the vehicle's last
/// Hub row after a restore seal) and `sealed` records how the window closed.
const COLLECTION_COVERAGE_SCHEMA: &str = "CREATE TABLE IF NOT EXISTS collection_coverage (
    seq INTEGER PRIMARY KEY,
    grant_digest TEXT NOT NULL,
    opened_at_ms INTEGER NOT NULL,
    closed_at_ms INTEGER CHECK(closed_at_ms IS NULL OR closed_at_ms >= opened_at_ms),
    gaps_json TEXT NOT NULL CHECK(json_valid(gaps_json)),
    vehicle_ends_json TEXT CHECK(vehicle_ends_json IS NULL OR json_valid(vehicle_ends_json)),
    sealed TEXT NOT NULL
) STRICT;";

/// `sealed` of a window that is open in the store.
pub const COVERAGE_SEALED_OPEN: &str = "open";
/// `sealed` of a window handed back on the host that ran it.
pub const COVERAGE_SEALED_HANDBACK: &str = "handback";
/// `sealed` of a window found open in a restored store with no open window on
/// this host: closed per vehicle at that vehicle's last Hub-range row.
pub const COVERAGE_SEALED_RESTORE: &str = "restore";

/// A coverage record could not be read or written.
#[derive(Debug, Error)]
pub enum CoverageError {
    #[error("the collection coverage could not be read or written: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("a collection coverage record is malformed: {0}")]
    Malformed(String),
    /// A window of the same sequence but another grant is already recorded.
    #[error("collection coverage already records another window as sequence {seq}")]
    Conflict { seq: i64 },
    /// A window is still open in the store: the cutoff is not recorded.
    #[error("collection window {seq} is open in the store")]
    WindowOpen { seq: i64 },
    /// The sessions still open at a handback could not be closed.
    #[error("the open sessions could not be closed at the handback: {0}")]
    Lifecycle(String),
}

/// An interval of one window in which the collector was not running.
/// `vehicle_id` is absent for a gap of the whole window.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, serde::Deserialize)]
pub struct CoverageGap {
    pub vehicle_id: Option<String>,
    pub start_ms: i64,
    pub end_ms: i64,
}

/// A window handed back: what the store records beside the ledger line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowCoverage {
    pub seq: i64,
    pub grant_digest: String,
    pub opened_at_ms: i64,
    pub closed_at_ms: i64,
    /// The gaps of the handback (whole-window, `vehicle_id` absent).
    pub gaps: Vec<CoverageGap>,
}

/// Opens `<data_dir>/hub.sqlite` for a coverage write. `None` when the data
/// directory holds no store (a window can run before the store exists, and
/// then there is no import to protect).
pub fn open_coverage_store(data_dir: &Path) -> Result<Option<Connection>, CoverageError> {
    let database = data_dir.join("hub.sqlite");
    if !database.is_file() {
        return Ok(None);
    }
    let connection = Connection::open_with_flags(
        &database,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    connection.busy_timeout(Duration::from_secs(5))?;
    Ok(Some(connection))
}

fn coverage_table_present(connection: &Connection) -> Result<bool, CoverageError> {
    Ok(connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type = 'table' AND name = 'collection_coverage')",
        [],
        |row| row.get(0),
    )?)
}

fn named_table_present(connection: &Connection, table: &str) -> Result<bool, CoverageError> {
    Ok(connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type = 'table' AND name = ?1)",
        [table],
        |row| row.get(0),
    )?)
}

fn seconds_to_ms(seconds: i64) -> Result<i64, CoverageError> {
    seconds
        .checked_mul(1000)
        .ok_or_else(|| CoverageError::Malformed("a time is out of range".to_owned()))
}

/// Gaps of the whole window, in seconds as the ledger holds them, as store
/// gaps in milliseconds.
pub fn coverage_gaps_from_seconds(
    gaps: impl IntoIterator<Item = (i64, i64)>,
) -> Result<Vec<CoverageGap>, CoverageError> {
    gaps.into_iter()
        .map(|(start, end)| {
            Ok(CoverageGap {
                vehicle_id: None,
                start_ms: seconds_to_ms(start)?,
                end_ms: seconds_to_ms(end)?,
            })
        })
        .collect()
}

/// Records that a window opened: one row, open, written before the ledger's
/// opened line so a window never runs without it. Returns `false` when the
/// store has no coverage table yet (a store older than schema v80).
pub fn record_coverage_open(
    connection: &Connection,
    seq: i64,
    grant_digest: &str,
    opened_at_ms: i64,
) -> Result<bool, CoverageError> {
    if !coverage_table_present(connection)? {
        return Ok(false);
    }
    let existing: Option<String> = connection
        .query_row(
            "SELECT grant_digest FROM collection_coverage WHERE seq = ?1",
            [seq],
            |row| row.get(0),
        )
        .optional()?;
    match existing {
        Some(digest) if digest == grant_digest => Ok(true),
        Some(_) => Err(CoverageError::Conflict { seq }),
        None => {
            connection.execute(
                "INSERT INTO collection_coverage
                     (seq, grant_digest, opened_at_ms, closed_at_ms, gaps_json, vehicle_ends_json, sealed)
                 VALUES (?1, ?2, ?3, NULL, '[]', NULL, ?4)",
                params![seq, grant_digest, opened_at_ms, COVERAGE_SEALED_OPEN],
            )?;
            Ok(true)
        }
    }
}

/// The collection gaps the store recorded inside `[opened_ms, closed_ms]`,
/// clamped to it. An open gap runs to the close.
/// When restoring, exclude the backup's account stop, open or since closed by a
/// resumed window's first start: sealing the lease
/// gives it an earlier start than its creation and it can overlap stored rows.
fn store_gaps_within(
    connection: &Connection,
    opened_ms: i64,
    closed_ms: i64,
    include_backup_stop: bool,
) -> Result<Vec<CoverageGap>, CoverageError> {
    if !named_table_present(connection, "collection_gaps")? {
        return Ok(Vec::new());
    }
    let mut statement = connection.prepare(
        "SELECT vehicle_id, started_at_ms, ended_at_ms FROM collection_gaps
         WHERE started_at_ms < ?2 AND (ended_at_ms IS NULL OR ended_at_ms > ?1)
           AND (?3 OR kind != 'hub_stopped' OR vehicle_id IS NOT NULL
                OR started_at_ms = created_at_ms)
         ORDER BY gap_id",
    )?;
    let rows = statement.query_map(params![opened_ms, closed_ms, include_backup_stop], |row| {
        Ok((
            row.get::<_, Option<String>>(0)?,
            row.get::<_, i64>(1)?,
            row.get::<_, Option<i64>>(2)?,
        ))
    })?;
    let mut gaps = Vec::new();
    for row in rows {
        let (vehicle_id, start, end) = row?;
        let start_ms = start.max(opened_ms);
        let end_ms = end.unwrap_or(closed_ms).min(closed_ms);
        if end_ms > start_ms {
            gaps.push(CoverageGap {
                vehicle_id,
                start_ms,
                end_ms,
            });
        }
    }
    Ok(gaps)
}

/// Records a window's handback: closes its row, or inserts the closed row when
/// the store lacks it (the mirror of a ledger handback). The gaps are the
/// handback's own plus the collection gaps the store holds inside the window.
/// A vehicle covers the whole window only when an observation of it arrived
/// inside the window; any other vehicle's end is the open, so it is not
/// covered (#102). The same transaction closes the drives and charges still open at their last
/// evidence (M03-T20, `close_open_sessions_at_handback`). Idempotent: a
/// window already sealed is left as it is and closes nothing again. Returns
/// `false` when the store has no coverage table yet.
pub fn record_coverage_handback(
    connection: &Connection,
    window: &WindowCoverage,
) -> Result<bool, CoverageError> {
    if !coverage_table_present(connection)? {
        return Ok(false);
    }
    if window.closed_at_ms < window.opened_at_ms {
        return Err(CoverageError::Malformed(
            "a window closed before it opened".to_owned(),
        ));
    }
    let transaction = connection.unchecked_transaction()?;
    let existing: Option<(String, String)> = transaction
        .query_row(
            "SELECT grant_digest, sealed FROM collection_coverage WHERE seq = ?1",
            [window.seq],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    if let Some((digest, sealed)) = &existing {
        if *digest != window.grant_digest {
            return Err(CoverageError::Conflict { seq: window.seq });
        }
        if sealed != COVERAGE_SEALED_OPEN {
            return Ok(true);
        }
    }
    let mut gaps = window.gaps.clone();
    for gap in store_gaps_within(&transaction, window.opened_at_ms, window.closed_at_ms, true)? {
        if !gaps.contains(&gap) {
            gaps.push(gap);
        }
    }
    let gaps_json = serde_json::to_string(&gaps)
        .map_err(|error| CoverageError::Malformed(error.to_string()))?;
    let ends_json =
        Value::Object(handback_vehicle_ends(&transaction, window.opened_at_ms, window.closed_at_ms)?)
            .to_string();
    if existing.is_some() {
        transaction.execute(
            "UPDATE collection_coverage
             SET opened_at_ms = ?2, closed_at_ms = ?3, gaps_json = ?4, sealed = ?5,
                 vehicle_ends_json = ?6
             WHERE seq = ?1",
            params![
                window.seq,
                window.opened_at_ms,
                window.closed_at_ms,
                gaps_json,
                COVERAGE_SEALED_HANDBACK,
                ends_json
            ],
        )?;
    } else {
        transaction.execute(
            "INSERT INTO collection_coverage
                 (seq, grant_digest, opened_at_ms, closed_at_ms, gaps_json, vehicle_ends_json, sealed)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                window.seq,
                window.grant_digest,
                window.opened_at_ms,
                window.closed_at_ms,
                gaps_json,
                ends_json,
                COVERAGE_SEALED_HANDBACK
            ],
        )?;
    }
    let mut charges = crate::lifecycle::ChargeLog::default();
    close_open_sessions_at_handback(
        &transaction,
        &|_| window.closed_at_ms,
        HandbackPolicy::Window,
        &mut charges,
    )?;
    transaction.commit()?;
    charges.committed();
    Ok(true)
}

/// The end of a handed-back window per registered vehicle (#102): the close
/// for a vehicle with an observation received inside `[opened_ms, closed_ms]`,
/// the open (no coverage) for one without. Raw rows are pruned once the
/// lifecycle has applied them, so the newest row per record type in
/// `current_observations` counts too, as does a Hub-range row dated inside
/// the window (it exists only because an observation of the vehicle was
/// collected). The Hub's own lifecycle events and the import source's current
/// position are not evidence of collection.
fn handback_vehicle_ends(
    connection: &Connection,
    opened_ms: i64,
    closed_ms: i64,
) -> Result<serde_json::Map<String, Value>, CoverageError> {
    let raw = named_table_present(connection, "raw_observations")?;
    let current = named_table_present(connection, "current_observations")?;
    let vehicles: Vec<String> = {
        let mut statement =
            connection.prepare("SELECT vehicle_id FROM vehicles ORDER BY vehicle_id")?;
        statement
            .query_map([], |row| row.get(0))?
            .collect::<Result<_, _>>()?
    };
    let mut ends = serde_json::Map::new();
    for vehicle in vehicles {
        let observed_in_raw = raw
            && connection.query_row(
                "SELECT EXISTS(SELECT 1 FROM raw_observations
                  WHERE vehicle_id = ?1 AND received_at_ms BETWEEN ?2 AND ?3
                    AND json_extract(payload_json, '$.record_type')
                        IS NOT 'hub_lifecycle_event_v1')",
                params![vehicle, opened_ms, closed_ms],
                |row| row.get::<_, bool>(0),
            )?;
        let observed = observed_in_raw
            || (current
                && connection.query_row(
                    "SELECT EXISTS(SELECT 1 FROM current_observations
                      WHERE vehicle_id = ?1 AND received_at_ms BETWEEN ?2 AND ?3
                        AND record_type IS NOT ?4)",
                    params![
                        vehicle,
                        opened_ms,
                        closed_ms,
                        crate::collection::source_db_current::SOURCE_DB_POSITION_RECORD_TYPE
                    ],
                    |row| row.get::<_, bool>(0),
                )?);
        let observed = observed
            || latest_hub_row_moment(connection, &vehicle, opened_ms, Some(closed_ms))?
                .is_some();
        let end = if observed { closed_ms } else { opened_ms };
        ends.insert(vehicle, Value::from(end));
    }
    Ok(ends)
}

#[derive(Debug, Error)]
enum HandbackCloseError {
    #[error("{0}")]
    Decode(crate::lifecycle::LifecycleError),
    #[error("{0}")]
    Lifecycle(#[from] crate::lifecycle::LifecycleError),
    #[error("{1}")]
    Store(&'static str, StoreError),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum HandbackPolicy {
    Window,
    AlwaysOn,
}

/// Window and restore hand-backs require the whole close to succeed. An
/// always-on hand-back must release the recorder even if one vehicle cannot
/// replay its observations. Return those vehicles so their seals defer too.
fn close_open_sessions_at_handback(
    transaction: &Transaction<'_>,
    at_ms: &dyn Fn(&str) -> i64,
    policy: HandbackPolicy,
    charges: &mut crate::lifecycle::ChargeLog,
) -> Result<HashSet<String>, CoverageError> {
    let vehicles: Vec<(String, String)> = {
        let mut statement = transaction.prepare(
            "SELECT state.vehicle_id, vehicles.source_id
               FROM vehicle_lifecycle_state AS state
               JOIN vehicles ON vehicles.vehicle_id = state.vehicle_id
              ORDER BY state.vehicle_id",
        )?;
        statement
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<Result<_, _>>()?
    };
    let mut deferred = HashSet::new();
    for (vehicle, source) in vehicles {
        let (Ok(vehicle_id), Ok(source_id)) = (vehicle.parse::<Uuid>(), source.parse::<Uuid>())
        else {
            continue;
        };
        if policy == HandbackPolicy::Window {
            let at = at_ms(&vehicle);
            match close_vehicle_at_handback(transaction, vehicle_id, source_id, at, charges) {
                // As before, a window leaves an undecodable session alone.
                Ok(()) | Err(HandbackCloseError::Decode(_)) => continue,
                Err(error) => return Err(CoverageError::Lifecycle(error.to_string())),
            }
        }

        // Roll back the synthetic event and any partial materialisation together.
        // A savepoint failure still aborts the outer coverage transaction.
        transaction.execute_batch("SAVEPOINT handback_vehicle")?;
        let at = at_ms(&vehicle);
        if let Err(error) =
            close_vehicle_at_handback(transaction, vehicle_id, source_id, at, charges)
        {
            transaction.execute_batch("ROLLBACK TO handback_vehicle")?;
            let kind = match error {
                HandbackCloseError::Decode(error) | HandbackCloseError::Lifecycle(error) => {
                    format!("{error:?}")
                }
                HandbackCloseError::Store(operation, _) => operation.to_owned(),
            };
            tracing::warn!(
                %vehicle_id,
                error_kind = %kind,
                "always-on hand-back deferred the vehicle's open session and seal"
            );
            deferred.insert(vehicle);
        }
        transaction.execute_batch("RELEASE handback_vehicle")?;
    }
    Ok(deferred)
}

/// Store and apply a replayable handback event only for an open drive or
/// charge. The drive ends at its last fold and the charge at its newest
/// sample, never at the handback itself (M03-T20).
fn close_vehicle_at_handback(
    transaction: &Transaction<'_>,
    vehicle_id: Uuid,
    source_id: Uuid,
    at: i64,
    charges: &mut crate::lifecycle::ChargeLog,
) -> Result<(), HandbackCloseError> {
    let Some(record) = load_lifecycle_state_in_transaction(transaction, vehicle_id)
        .map_err(|error| HandbackCloseError::Store("LoadLifecycleState", error))?
    else {
        return Ok(());
    };
    let mut state = crate::lifecycle::OpenSessionState::decode(&record.open_session_json)
        .map_err(HandbackCloseError::Decode)?;
    if state.open_drive.is_none() && state.open_charge.is_none() {
        return Ok(());
    }
    append_observation_in_transaction(
        transaction,
        &ObservationInput {
            source_id,
            vehicle_id,
            observed_at_ms: at,
            payload: serde_json::json!({
                "record_type": "hub_lifecycle_event_v1",
                "event": crate::lifecycle::HUB_EVENT_HANDBACK,
            }),
        },
        at,
    )
    .map_err(|error| HandbackCloseError::Store("AppendObservation", error))?;
    // The ordinary intake: every stored observation after the cursor.
    let observations = observations_after_id_in_transaction(
        transaction,
        vehicle_id,
        state.last_observation_id,
        MAX_OBSERVATION_QUERY_LIMIT,
    )
    .map_err(|error| HandbackCloseError::Store("ReadObservations", error))?;
    let mut delta = crate::lifecycle::LifecycleDelta::default();
    let mut quarantined = record.quarantined;
    for observation in observations {
        let sample = crate::lifecycle::LifecycleSample {
            observation_id: observation.observation_id,
            observed_at_ms: observation.observed_at_ms,
            vehicle_state: observation_vehicle_state(&observation.payload),
            payload: observation.payload,
        };
        let step = crate::lifecycle::apply_sample_with_offline_drive_timeout(
            state,
            record.car_id,
            &sample,
            crate::lifecycle::DEFAULT_OFFLINE_DRIVE_TIMEOUT,
        )?;
        state = step.state;
        quarantined |= step.quarantined;
        crate::lifecycle::merge_step_delta(&mut delta, step.delta);
    }
    if let Some(open) = state.open_drive.as_mut() {
        open.positions.clear();
    }
    if let Some(open) = state.open_charge.as_mut() {
        open.samples.clear();
    }
    let encoded = state.encode()?;
    HubStore::commit_lifecycle_delta_in_transaction(
        transaction,
        &LifecycleCommit {
            vehicle_id,
            car_id: record.car_id,
            open_session_json: &encoded,
            last_observation_id: state.last_observation_id,
            quarantined,
            updated_at_ms: at.max(record.updated_at_ms),
            delta: &delta,
        },
        charges,
    )
    .map_err(|error| HandbackCloseError::Store("CommitLifecycleDelta", error))?;
    Ok(())
}

/// The end of a restored window for `vehicle`: the instant after the latest
/// moment, from `opened_ms` on, of its Hub-range drives, charges, charge
/// samples (an inherited charge keeps its source-range id, #187) and
/// positions, and of the Hub-range positions and charge samples of sessions
/// still open in the lifecycle (M03-T18), so the half-open coverage holds that
/// last row too; `opened_ms` when it has none.
fn last_hub_row_ms(
    connection: &Connection,
    vehicle: &str,
    opened_ms: i64,
) -> Result<i64, CoverageError> {
    let latest = latest_hub_row_moment(connection, vehicle, opened_ms, None)?;
    Ok(latest
        .map_or(opened_ms, |latest| latest.saturating_add(1))
        .max(opened_ms))
}

/// The latest moment of `vehicle`'s Hub-range rows (as `last_hub_row_ms`
/// reads them) from `from_ms` on, and up to `to_ms` when given.
fn latest_hub_row_moment(
    connection: &Connection,
    vehicle: &str,
    from_ms: i64,
    to_ms: Option<i64>,
) -> Result<Option<i64>, CoverageError> {
    Ok(connection.query_row(
        "SELECT MAX(moment) FROM (
             SELECT CAST(COALESCE(json_extract(drive_json, '$.end_date_ms'),
                                  json_extract(drive_json, '$.start_date_ms')) AS INTEGER) AS moment
               FROM materialised_drives
              WHERE vehicle_id = ?1 AND drive_id BETWEEN ?2 AND ?3
             UNION ALL
             SELECT CAST(COALESCE(json_extract(charge_json, '$.end_date_ms'),
                                  json_extract(charge_json, '$.start_date_ms')) AS INTEGER)
               FROM materialised_charges
              WHERE vehicle_id = ?1 AND charge_id BETWEEN ?2 AND ?3
             UNION ALL
             SELECT CAST(json_extract(sample_json, '$.timestamp_ms') AS INTEGER)
               FROM materialised_charge_samples
              WHERE vehicle_id = ?1 AND sample_id BETWEEN ?2 AND ?3
             UNION ALL
             SELECT CAST(json_extract(position_json, '$.date_ms') AS INTEGER)
               FROM materialised_positions
              WHERE vehicle_id = ?1 AND position_id BETWEEN ?2 AND ?3
             UNION ALL
             SELECT CAST(COALESCE(json_extract(row_json, '$.date_ms'),
                                  json_extract(row_json, '$.timestamp_ms')) AS INTEGER)
               FROM lifecycle_open_rows
              WHERE vehicle_id = ?1 AND domain IN ('position', 'charge_sample')
                AND source_row_id BETWEEN ?2 AND ?3
         ) WHERE moment >= ?4 AND (?5 IS NULL OR moment <= ?5)",
        params![
            vehicle,
            hub_ids::HUB_ID_BASE,
            hub_ids::HUB_ID_MAX,
            from_ms,
            to_ms
        ],
        |row| row.get(0),
    )?)
}

/// Seals every window that is open in the store, except `running` (the grant
/// sequence and digest of a window open on this host). Such a window is the
/// mark of a restore of a backup taken inside a window: no window is open on
/// this host, so the window is closed per vehicle just after that vehicle's
/// last Hub-range row (`sealed = 'restore'`, `vehicle_ends_json`, the end
/// excluded), and the Hub's rows inside it, the last one included, stand, as
/// in a closed window. When it seals one and no window runs here, the drives
/// and charges still open close at their last evidence, the event dated at
/// that vehicle's end (M03-T20); a window running here owns them and closes
/// them by its own evidence. Returns how many were sealed.
pub fn seal_restored_open_windows(
    connection: &Connection,
    running: Option<(i64, &str)>,
) -> Result<usize, CoverageError> {
    seal_open_windows(connection, running, running.is_none())
}

/// As [`seal_restored_open_windows`], before the window `pending` of this host
/// starts: its row, which a stop during its opening can leave open, is kept,
/// and the drives and charges still open close all the same. That window has
/// collected nothing, so none of them is its own.
pub fn seal_restored_windows_before_start(
    connection: &Connection,
    pending: Option<(i64, &str)>,
) -> Result<usize, CoverageError> {
    seal_open_windows(connection, pending, true)
}

/// Seals every open window but `kept`; `close_sessions` says whether the
/// drives and charges still open close when it seals one.
fn seal_open_windows(
    connection: &Connection,
    kept: Option<(i64, &str)>,
    close_sessions: bool,
) -> Result<usize, CoverageError> {
    if !coverage_table_present(connection)? {
        return Ok(0);
    }
    let transaction = connection.unchecked_transaction()?;
    let open: Vec<(i64, String, i64)> = {
        let mut statement = transaction.prepare(
            "SELECT seq, grant_digest, opened_at_ms FROM collection_coverage
             WHERE closed_at_ms IS NULL ORDER BY seq",
        )?;
        statement
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
            .collect::<Result<_, _>>()?
    };
    let vehicles: Vec<String> = {
        let mut statement = transaction.prepare("SELECT vehicle_id FROM vehicles ORDER BY vehicle_id")?;
        statement
            .query_map([], |row| row.get(0))?
            .collect::<Result<_, _>>()?
    };
    let mut sealed = 0;
    let mut last_ends: Option<(serde_json::Map<String, Value>, i64)> = None;
    for (seq, digest, opened_ms) in open {
        if kept.is_some_and(|(kept_seq, kept_digest)| kept_seq == seq && kept_digest == digest) {
            continue;
        }
        let mut ends = serde_json::Map::new();
        let mut closed_ms = opened_ms;
        for vehicle in &vehicles {
            let end = last_hub_row_ms(&transaction, vehicle, opened_ms)?;
            closed_ms = closed_ms.max(end);
            ends.insert(vehicle.clone(), Value::from(end));
        }
        let gaps = store_gaps_within(&transaction, opened_ms, closed_ms, false)?;
        let gaps_json = serde_json::to_string(&gaps)
            .map_err(|error| CoverageError::Malformed(error.to_string()))?;
        transaction.execute(
            "UPDATE collection_coverage
             SET closed_at_ms = ?2, vehicle_ends_json = ?3, sealed = ?4, gaps_json = ?5
             WHERE seq = ?1 AND closed_at_ms IS NULL",
            params![
                seq,
                closed_ms,
                Value::Object(ends.clone()).to_string(),
                COVERAGE_SEALED_RESTORE,
                gaps_json,
            ],
        )?;
        sealed += 1;
        last_ends = Some((ends, closed_ms));
    }
    let mut charges = crate::lifecycle::ChargeLog::default();
    if close_sessions
        && let Some((ends, closed_ms)) = last_ends
    {
        close_open_sessions_at_handback(
            &transaction,
            &|vehicle| ends.get(vehicle).and_then(Value::as_i64).unwrap_or(closed_ms),
            HandbackPolicy::Window,
            &mut charges,
        )?;
    }
    transaction.commit()?;
    charges.committed();
    Ok(sealed)
}

/// `grant_digest` of the coverage that always-on collection records
/// (`[collector] mode = "always_on"`): it runs no window and holds no grant.
pub const COVERAGE_ALWAYS_ON_DIGEST: &str = "always-on";

/// `sealed` of the zero-length row that marks where always-on collection
/// began in this store (its era start): it covers nothing.
pub const COVERAGE_SEALED_ALWAYS_ON_START: &str = "always-on-start";

/// `sealed` of the zero-length row the owner's hand-back writes at its
/// instant: the always-on era ends there. No seal of that era reaches past
/// it, and the next always-on start begins a new era from its own start, so
/// the rows imported while the Hub did not record are never covered.
pub const COVERAGE_SEALED_ALWAYS_ON_END: &str = "always-on-end";

/// The `hub_metadata` key that makes this store the recorder of its car(s):
/// its value is where always-on collection began (ms). It is written the
/// first time an always-on Hub holds its collection claim with a login in the
/// store, and removed only when the owner hands back by starting the Hub in
/// windows mode. While it is present the source database is history up to the
/// take-over: no import, promotion or refresh from it runs, and the seam
/// never removes or replaces a row the Hub collected.
pub const ALWAYS_ON_RECORDER_KEY: &str = "always_on_recorder_since";

/// Always-on coverage rows take sequences from here up, far above any window
/// grant's sequence, so the two never collide in `collection_coverage`.
pub const ALWAYS_ON_COVERAGE_SEQ_BASE: i64 = 1 << 62;

/// One vehicle's always-on seal: `[since_ms, until_ms]` is recorded as its closed
/// coverage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlwaysOnVehicleSeal {
    pub vehicle_id: String,
    pub since_ms: i64,
    pub until_ms: i64,
}

/// What [`seal_always_on_coverage`] did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AlwaysOnSealReport {
    /// The vehicles sealed by this call.
    pub sealed: Vec<AlwaysOnVehicleSeal>,
    /// Each vehicle's sessions mark whose drives and charges are now all
    /// inside its coverage; a vehicle absent here is checked again.
    pub settled: std::collections::BTreeMap<String, String>,
}

/// Where always-on collection began in this store: the earliest era start
/// it recorded; `None` when it never ran here (or the store is older than the
/// coverage table). The import seam treats every Hub-range row from here on
/// that lies outside closed coverage as collection still to be sealed, never
/// as a row to remove.
pub fn always_on_era_start(connection: &Connection) -> Result<Option<i64>, CoverageError> {
    if !coverage_table_present(connection)? {
        return Ok(None);
    }
    Ok(connection.query_row(
        "SELECT MIN(opened_at_ms) FROM collection_coverage WHERE grant_digest = ?1",
        [COVERAGE_ALWAYS_ON_DIGEST],
        |row| row.get(0),
    )?)
}

/// Where always-on recording began when this store is the recorder (see
/// [`ALWAYS_ON_RECORDER_KEY`]); `None` when it is not (never recorded, or
/// handed back).
pub fn always_on_recorder_since(connection: &Connection) -> Result<Option<i64>, CoverageError> {
    let present: bool = connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type = 'table' AND name = 'hub_metadata')",
        [],
        |row| row.get(0),
    )?;
    if !present {
        return Ok(None);
    }
    let value: Option<String> = connection
        .query_row(
            "SELECT value FROM hub_metadata WHERE key = ?1",
            [ALWAYS_ON_RECORDER_KEY],
            |row| row.get(0),
        )
        .optional()?;
    value
        .map(|value| {
            value
                .parse::<i64>()
                .map_err(|_| CoverageError::Malformed(format!("{ALWAYS_ON_RECORDER_KEY} = {value:?}")))
        })
        .transpose()
}

/// Whether the store holds a collection login: an Owner API pair (taken over
/// from the source or signed in here) or a Fleet API pair.
pub fn store_holds_login(connection: &Connection) -> Result<bool, CoverageError> {
    let present: bool = connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type = 'table' AND name = 'credential_pairs')",
        [],
        |row| row.get(0),
    )?;
    if !present {
        return Ok(false);
    }
    Ok(connection.query_row("SELECT EXISTS(SELECT 1 FROM credential_pairs)", [], |row| row.get(0))?)
}

/// The owner's hand-back at `now_ms`: a Hub started on a configuration that
/// does not collect always-on is no longer the recorder, so imports from the
/// source run again under the window rules. It closes the always-on era at
/// that instant: open drives and charges close at their last evidence, as
/// at a window's handback. If a vehicle's lifecycle cannot close, its session
/// and seal are deferred without blocking the hand-back. For the other
/// vehicles the final seal extends coverage
/// to just past its newest materialised row (the Hub did not record
/// between its stop and this start). A zero-length
/// [`COVERAGE_SEALED_ALWAYS_ON_END`] row at the hand-back (never
/// before a recorded close) moves every vehicle's frontier there. The era's
/// coverage and start marks stay, so the seam still never removes a row the
/// Hub collected. `None` when the store was not the recorder; else what the
/// closing seal sealed.
pub fn end_always_on_recording(
    connection: &Connection,
    now_ms: i64,
) -> Result<Option<AlwaysOnSealReport>, CoverageError> {
    if always_on_recorder_since(connection)?.is_none() {
        return Ok(None);
    }
    let transaction = Transaction::new_unchecked(connection, TransactionBehavior::Immediate)?;
    if always_on_recorder_since(&transaction)?.is_none() {
        return Ok(None);
    }
    let mut report = AlwaysOnSealReport::default();
    let mut charges = crate::lifecycle::ChargeLog::default();
    if always_on_sealing_ready(&transaction)? {
        let deferred = close_open_sessions_at_handback(
            &transaction,
            &|_| now_ms,
            HandbackPolicy::AlwaysOn,
            &mut charges,
        )?;
        for (vehicle, mark) in always_on_vehicle_marks(&transaction)? {
            if deferred.contains(&vehicle) {
                continue;
            }
            match plan_vehicle_seal(&transaction, &vehicle)? {
                VehicleSealPlan::Nothing => {
                    report.settled.insert(vehicle, mark);
                }
                VehicleSealPlan::Deferred => {}
                VehicleSealPlan::Seal { since, until, complete } => {
                    let seal = write_always_on_seal(&transaction, &vehicle, since, until)?;
                    report.sealed.push(seal);
                    if complete {
                        report.settled.insert(vehicle, mark);
                    }
                }
            }
        }
    }
    if coverage_table_present(&transaction)? {
        let newest_close: Option<i64> = transaction.query_row(
            "SELECT MAX(closed_at_ms) FROM collection_coverage",
            [],
            |row| row.get(0),
        )?;
        let at_ms = newest_close.map_or(now_ms, |closed| closed.max(now_ms));
        let seq = next_always_on_seq(&transaction)?;
        transaction.execute(
            "INSERT INTO collection_coverage
                 (seq, grant_digest, opened_at_ms, closed_at_ms, gaps_json, vehicle_ends_json, sealed)
             VALUES (?1, ?2, ?3, ?3, '[]', NULL, ?4)",
            params![seq, COVERAGE_ALWAYS_ON_DIGEST, at_ms, COVERAGE_SEALED_ALWAYS_ON_END],
        )?;
    }
    transaction.execute("DELETE FROM hub_metadata WHERE key = ?1", [ALWAYS_ON_RECORDER_KEY])?;
    transaction.commit()?;
    charges.committed();
    Ok(Some(report))
}

fn next_always_on_seq(connection: &Connection) -> Result<i64, CoverageError> {
    Ok(connection
        .query_row(
            "SELECT MAX(seq) FROM collection_coverage WHERE seq >= ?1",
            [ALWAYS_ON_COVERAGE_SEQ_BASE],
            |row| row.get::<_, Option<i64>>(0),
        )?
        .map_or(ALWAYS_ON_COVERAGE_SEQ_BASE, |seq| seq.saturating_add(1)))
}

/// Records that always-on collection runs from here on (H1 of the second
/// always-on review), unless the store's newest coverage is already
/// always-on's and the store is still its recorder (a restart carries on from
/// its last seal). After a hand-back ([`end_always_on_recording`]) a new era
/// begins, never before the hand-back, so the coverage of this era never
/// reaches back over the rows imported in between. The mark is a
/// zero-length closed row, so no vehicle's coverage or head digest moves. It
/// starts at the earliest Hub-range row newer than every closed coverage row
/// when that is before `now_ms` (an always-on build that recorded no start
/// collected those), else at `now_ms`. In the same transaction the store
/// becomes the recorder ([`ALWAYS_ON_RECORDER_KEY`], from the current era's
/// start) unless it already is. Returns the start written, if any; a store
/// with no coverage table records nothing.
pub fn begin_always_on_era(connection: &Connection, now_ms: i64) -> Result<Option<i64>, CoverageError> {
    if !coverage_table_present(connection)? {
        return Ok(None);
    }
    let transaction = Transaction::new_unchecked(connection, TransactionBehavior::Immediate)?;
    let newest: Option<(String, String, i64)> = transaction
        .query_row(
            "SELECT grant_digest, sealed, closed_at_ms FROM collection_coverage
              WHERE closed_at_ms IS NOT NULL ORDER BY closed_at_ms DESC, seq DESC LIMIT 1",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?;
    // A store with the metadata table and no recorder key was handed back
    // (an earlier build wrote no end mark): its era is over too.
    let handed_back = hub_metadata_present(&transaction)? && always_on_recorder_since(&transaction)?.is_none();
    if !handed_back
        && newest.as_ref().is_some_and(|(digest, sealed, _)| {
            digest == COVERAGE_ALWAYS_ON_DIGEST && sealed != COVERAGE_SEALED_ALWAYS_ON_END
        })
    {
        // A restart: the era goes on; the store is the recorder from its start.
        let era: Option<i64> = transaction.query_row(
            "SELECT MAX(opened_at_ms) FROM collection_coverage WHERE grant_digest = ?1 AND sealed = ?2",
            params![COVERAGE_ALWAYS_ON_DIGEST, COVERAGE_SEALED_ALWAYS_ON_START],
            |row| row.get(0),
        )?;
        if let Some(era) = era {
            mark_recorder(&transaction, era)?;
        }
        retire_finished_inherited_sessions_in(&transaction)?;
        transaction.commit()?;
        return Ok(None);
    }
    let newest_close = newest.map(|(_, _, closed)| closed);
    let earliest = earliest_hub_row_moment(&transaction, newest_close)?;
    let start = earliest.map_or(now_ms, |earliest| earliest.min(now_ms));
    let start = newest_close.map_or(start, |closed| start.max(closed));
    let seq = next_always_on_seq(&transaction)?;
    transaction.execute(
        "INSERT INTO collection_coverage
             (seq, grant_digest, opened_at_ms, closed_at_ms, gaps_json, vehicle_ends_json, sealed)
         VALUES (?1, ?2, ?3, ?3, '[]', NULL, ?4)",
        params![seq, COVERAGE_ALWAYS_ON_DIGEST, start, COVERAGE_SEALED_ALWAYS_ON_START],
    )?;
    mark_recorder(&transaction, start)?;
    retire_finished_inherited_sessions_in(&transaction)?;
    transaction.commit()?;
    Ok(Some(start))
}

fn hub_metadata_present(connection: &Connection) -> Result<bool, CoverageError> {
    named_table_present(connection, "hub_metadata")
}

/// Makes the store the recorder from `since_ms` unless it already is.
fn mark_recorder(connection: &Connection, since_ms: i64) -> Result<(), CoverageError> {
    if hub_metadata_present(connection)? {
        connection.execute(
            "INSERT OR IGNORE INTO hub_metadata(key, value) VALUES (?1, ?2)",
            params![ALWAYS_ON_RECORDER_KEY, since_ms.to_string()],
        )?;
    }
    Ok(())
}

/// The earliest moment of any vehicle's Hub-range rows (as `last_hub_row_ms`
/// reads them) from `from_ms` on, or of all of them with no `from_ms`.
fn earliest_hub_row_moment(
    connection: &Connection,
    from_ms: Option<i64>,
) -> Result<Option<i64>, CoverageError> {
    Ok(connection.query_row(
        "SELECT MIN(moment) FROM (
             SELECT CAST(json_extract(drive_json, '$.start_date_ms') AS INTEGER) AS moment
               FROM materialised_drives WHERE drive_id BETWEEN ?1 AND ?2
             UNION ALL
             SELECT CAST(json_extract(charge_json, '$.start_date_ms') AS INTEGER)
               FROM materialised_charges WHERE charge_id BETWEEN ?1 AND ?2
             UNION ALL
             SELECT CAST(json_extract(sample_json, '$.timestamp_ms') AS INTEGER)
               FROM materialised_charge_samples WHERE sample_id BETWEEN ?1 AND ?2
             UNION ALL
             SELECT CAST(json_extract(position_json, '$.date_ms') AS INTEGER)
               FROM materialised_positions WHERE position_id BETWEEN ?1 AND ?2
             UNION ALL
             SELECT CAST(COALESCE(json_extract(row_json, '$.date_ms'),
                                  json_extract(row_json, '$.timestamp_ms')) AS INTEGER)
               FROM lifecycle_open_rows
              WHERE domain IN ('position', 'charge_sample') AND source_row_id BETWEEN ?1 AND ?2
         ) WHERE moment IS NOT NULL AND (?3 IS NULL OR moment >= ?3)",
        params![hub_ids::HUB_ID_BASE, hub_ids::HUB_ID_MAX, from_ms],
        |row| row.get(0),
    )?)
}

/// Each vehicle's sessions mark: its newest Hub-range drive and charge ids
/// and their counts, and the newest drive and charge revisions of its sync
/// journal. Hub ids only grow, so a drive or charge the collector closes
/// changes it; the journal part also moves when the collector closes a
/// session inherited at the take-over, which keeps its source id (A of the
/// third always-on review). Index reads only, cheap enough for every check.
pub fn always_on_vehicle_marks(
    connection: &Connection,
) -> Result<std::collections::BTreeMap<String, String>, CoverageError> {
    let vehicles: Vec<String> = {
        let mut statement =
            connection.prepare("SELECT vehicle_id FROM vehicles ORDER BY vehicle_id")?;
        statement
            .query_map([], |row| row.get(0))?
            .collect::<Result<_, _>>()?
    };
    let mut marks = std::collections::BTreeMap::new();
    for vehicle in vehicles {
        let (drive, drives): (Option<i64>, i64) = connection.query_row(
            "SELECT MAX(drive_id), COUNT(*) FROM materialised_drives
              WHERE vehicle_id = ?1 AND drive_id BETWEEN ?2 AND ?3",
            params![vehicle, hub_ids::HUB_ID_BASE, hub_ids::HUB_ID_MAX],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        let (charge, charges): (Option<i64>, i64) = connection.query_row(
            "SELECT MAX(charge_id), COUNT(*) FROM materialised_charges
              WHERE vehicle_id = ?1 AND charge_id BETWEEN ?2 AND ?3",
            params![vehicle, hub_ids::HUB_ID_BASE, hub_ids::HUB_ID_MAX],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        let mut journal = [0_i64; 2];
        for (slot, entity) in journal.iter_mut().zip(["drive", "charge"]) {
            *slot = connection
                .query_row(
                    "SELECT MAX(revision) FROM sync_mutations WHERE vehicle_id = ?1 AND entity = ?2",
                    params![vehicle, entity],
                    |row| row.get::<_, Option<i64>>(0),
                )?
                .unwrap_or(0);
        }
        marks.insert(
            vehicle,
            format!(
                "{} {drives} {} {charges} {} {}",
                drive.unwrap_or(0),
                charge.unwrap_or(0),
                journal[0],
                journal[1]
            ),
        );
    }
    Ok(marks)
}

/// The end of `vehicle`'s closed coverage, where its next always-on seal
/// starts: the newest end among the closed rows that concern it. A window's
/// row and the era mark count by their close (the period a window ran is
/// never sealed again); another always-on row counts by the end it records
/// for this vehicle, and one that records none is another vehicle's.
fn vehicle_coverage_frontier(connection: &Connection, vehicle: &str) -> Result<Option<i64>, CoverageError> {
    let mut statement = connection.prepare(
        "SELECT grant_digest, opened_at_ms, closed_at_ms, vehicle_ends_json
           FROM collection_coverage WHERE closed_at_ms IS NOT NULL",
    )?;
    let rows = statement.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, i64>(1)?,
            row.get::<_, i64>(2)?,
            row.get::<_, Option<String>>(3)?,
        ))
    })?;
    let mut frontier: Option<i64> = None;
    for row in rows {
        let (digest, opened_ms, closed_ms, ends_json) = row?;
        let end = match ends_json {
            Some(text) if digest == COVERAGE_ALWAYS_ON_DIGEST => {
                let ends: serde_json::Map<String, Value> = serde_json::from_str(&text)
                    .map_err(|error| CoverageError::Malformed(error.to_string()))?;
                match ends.get(vehicle).and_then(Value::as_i64) {
                    Some(end) => end.clamp(opened_ms, closed_ms),
                    None => continue,
                }
            }
            _ => closed_ms,
        };
        frontier = Some(frontier.map_or(end, |known| known.max(end)));
    }
    Ok(frontier)
}

/// The newest moment of `vehicle`'s materialised (closed) drives and charges
/// reaching `from_ms` or later, whatever their id (a session inherited at the
/// take-over keeps its source id when the collector closes it: A of the third
/// always-on review), and of their positions and samples (and of Hub-range
/// positions outside a drive). Rows of a session still open live in the
/// lifecycle, not here.
fn newest_closed_hub_moment(
    connection: &Connection,
    vehicle: &str,
    from_ms: i64,
) -> Result<Option<i64>, CoverageError> {
    Ok(connection.query_row(
        "WITH drives AS (
             SELECT drive_id,
                    CAST(COALESCE(json_extract(drive_json, '$.end_date_ms'),
                                  json_extract(drive_json, '$.start_date_ms')) AS INTEGER) AS moment
               FROM materialised_drives
              WHERE vehicle_id = ?1
         ), charges AS (
             SELECT charge_id,
                    CAST(COALESCE(json_extract(charge_json, '$.end_date_ms'),
                                  json_extract(charge_json, '$.start_date_ms')) AS INTEGER) AS moment
               FROM materialised_charges
              WHERE vehicle_id = ?1
         )
         SELECT MAX(moment) FROM (
             SELECT moment FROM drives
             UNION ALL
             SELECT moment FROM charges
             UNION ALL
             SELECT CAST(json_extract(position_json, '$.date_ms') AS INTEGER)
               FROM materialised_positions
              WHERE vehicle_id = ?1
                AND drive_id IN (SELECT drive_id FROM drives WHERE moment >= ?4)
             UNION ALL
             SELECT CAST(json_extract(position_json, '$.date_ms') AS INTEGER)
               FROM materialised_positions
              WHERE vehicle_id = ?1 AND drive_id IS NULL AND position_id BETWEEN ?2 AND ?3
             UNION ALL
             SELECT CAST(json_extract(sample_json, '$.timestamp_ms') AS INTEGER)
               FROM materialised_charge_samples
              WHERE vehicle_id = ?1
                AND charge_id IN (SELECT charge_id FROM charges WHERE moment >= ?4)
         ) WHERE moment >= ?4",
        params![vehicle, hub_ids::HUB_ID_BASE, hub_ids::HUB_ID_MAX, from_ms],
        |row| row.get(0),
    )?)
}

/// The earliest moment of a drive or charge `vehicle`'s lifecycle still holds
/// open or pending; `None` when nothing is. A state that does not decode holds
/// the seal at its last update (nothing past it is sealed).
fn vehicle_open_session_ms(
    transaction: &Transaction<'_>,
    vehicle: &str,
) -> Result<Option<i64>, CoverageError> {
    let lifecycle = |error: &dyn std::fmt::Display| CoverageError::Lifecycle(error.to_string());
    let Ok(vehicle_id) = vehicle.parse::<Uuid>() else {
        return Ok(None);
    };
    let Some(record) = load_lifecycle_state_in_transaction(transaction, vehicle_id)
        .map_err(|error| lifecycle(&error))?
    else {
        return Ok(None);
    };
    match crate::lifecycle::OpenSessionState::decode(&record.open_session_json) {
        Ok(state) => Ok(state.earliest_open_session_ms()),
        Err(_) => Ok(Some(record.updated_at_ms)),
    }
}

/// What one vehicle's seal would be, read without the write lock.
enum VehicleSealPlan {
    /// Every closed session of the vehicle is inside its coverage.
    Nothing,
    /// A session still open began before the rows to seal: retried later.
    Deferred,
    /// `[since, until]` is to be sealed; `complete` when it then holds every
    /// materialised Hub-range row of the vehicle.
    Seal { since: i64, until: i64, complete: bool },
}

/// The seal ends just past the vehicle's newest row, never at the clock: an
/// end written while the clock is ahead would hide every session that closes
/// before the clock reaches it again.
fn plan_vehicle_seal(
    transaction: &Transaction<'_>,
    vehicle: &str,
) -> Result<VehicleSealPlan, CoverageError> {
    let Some(since) = vehicle_coverage_frontier(transaction, vehicle)? else {
        return Ok(VehicleSealPlan::Nothing);
    };
    let Some(newest) = newest_closed_hub_moment(transaction, vehicle, since)? else {
        return Ok(VehicleSealPlan::Nothing);
    };
    let target = newest.saturating_add(1);
    let until = vehicle_open_session_ms(transaction, vehicle)?.map_or(target, |open| open.min(target));
    if until <= since {
        return Ok(VehicleSealPlan::Deferred);
    }
    Ok(VehicleSealPlan::Seal {
        since,
        until,
        complete: until > newest,
    })
}

/// Always-on collection's handback (H1 and H3 of the always-on reviews):
/// for each vehicle whose closed drives or charges reached the store since
/// its coverage ends, records `[frontier, until]` as that vehicle's closed
/// coverage, so its planned 1.4 head is refused and the handback publication
/// plans the next one with the new sessions in it.
///
/// It closes no session and seals only clean instants: `until` is just past the
/// vehicle's newest materialised Hub-range row (so no closed session's last
/// child is left outside) and never later than the
/// start of a session the vehicle still holds open or pending, so every
/// materialised row below the seal belongs to a closed session and an open
/// one reaches a later seal whole. Each vehicle has its own row (its
/// `vehicle_ends_json` names it alone) and its own frontier, so one vehicle's
/// open charge never holds back another vehicle's drives. A vehicle whose
/// mark is in `settled` is not read again. Nothing is sealed before the era
/// start is recorded ([`begin_always_on_era`]) or while a window is open in the
/// store. The reads run without the write lock; one IMMEDIATE transaction
/// then writes the seals whose vehicle's mark, frontier and open session
/// still agree with them.
pub fn seal_always_on_coverage(
    connection: &Connection,
    now_ms: i64,
    settled: &std::collections::BTreeMap<String, String>,
) -> Result<AlwaysOnSealReport, CoverageError> {
    let mut report = AlwaysOnSealReport::default();
    if !always_on_sealing_ready(connection)? {
        return Ok(report);
    }
    let marks = always_on_vehicle_marks(connection)?;
    let mut planned = Vec::new();
    {
        let snapshot = connection.unchecked_transaction()?;
        for (vehicle, mark) in &marks {
            if settled.get(vehicle) == Some(mark) {
                report.settled.insert(vehicle.clone(), mark.clone());
                continue;
            }
            match plan_vehicle_seal(&snapshot, vehicle)? {
                VehicleSealPlan::Nothing => {
                    if vehicle_coverage_frontier(&snapshot, vehicle)?.is_some_and(|end| end > now_ms) {
                        tracing::warn!(
                            "always-on collection: the sealed coverage ends ahead of the clock; \
                             sessions that close before that end wait for a later one"
                        );
                    }
                    report.settled.insert(vehicle.clone(), mark.clone());
                }
                VehicleSealPlan::Deferred => {}
                VehicleSealPlan::Seal { since, until, complete } => {
                    planned.push((vehicle.clone(), mark.clone(), since, until, complete));
                }
            }
        }
    }
    if planned.is_empty() {
        return Ok(report);
    }
    // Immediate: the collector writes beside this; the checks and the rows
    // are read and written against one state.
    let transaction = Transaction::new_unchecked(connection, TransactionBehavior::Immediate)?;
    let marks_now = always_on_vehicle_marks(&transaction)?;
    for (vehicle, mark, since, until, complete) in planned {
        if marks_now.get(&vehicle) != Some(&mark)
            || vehicle_coverage_frontier(&transaction, &vehicle)? != Some(since)
        {
            continue;
        }
        let open = vehicle_open_session_ms(&transaction, &vehicle)?;
        let until_ms = open.map_or(until, |open| open.min(until));
        if until_ms <= since {
            continue;
        }
        report.sealed.push(write_always_on_seal(&transaction, &vehicle, since, until_ms)?);
        if complete && until_ms == until {
            report.settled.insert(vehicle.clone(), mark);
        }
    }
    transaction.commit()?;
    Ok(report)
}

fn always_on_sealing_ready(connection: &Connection) -> Result<bool, CoverageError> {
    if always_on_era_start(connection)?.is_none() {
        return Ok(false);
    }
    Ok(connection.query_row(
        "SELECT NOT EXISTS(SELECT 1 FROM collection_coverage WHERE closed_at_ms IS NULL)",
        [],
        |row| row.get(0),
    )?)
}

fn write_always_on_seal(
    transaction: &Transaction<'_>,
    vehicle: &str,
    since_ms: i64,
    until_ms: i64,
) -> Result<AlwaysOnVehicleSeal, CoverageError> {
    let gaps: Vec<CoverageGap> = store_gaps_within(transaction, since_ms, until_ms, true)?
        .into_iter()
        .filter(|gap| gap.vehicle_id.as_deref().is_none_or(|id| id == vehicle))
        .collect();
    let gaps_json = serde_json::to_string(&gaps)
        .map_err(|error| CoverageError::Malformed(error.to_string()))?;
    let ends_json = serde_json::json!({ vehicle: until_ms }).to_string();
    let seq = next_always_on_seq(transaction)?;
    transaction.execute(
        "INSERT INTO collection_coverage
             (seq, grant_digest, opened_at_ms, closed_at_ms, gaps_json, vehicle_ends_json, sealed)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            seq,
            COVERAGE_ALWAYS_ON_DIGEST,
            since_ms,
            until_ms,
            gaps_json,
            ends_json,
            COVERAGE_SEALED_HANDBACK
        ],
    )?;
    Ok(AlwaysOnVehicleSeal {
        vehicle_id: vehicle.to_owned(),
        since_ms,
        until_ms,
    })
}

/// Merges `pieces` into sorted, disjoint, half-open intervals.
fn merge_coverage_pieces(mut pieces: Vec<(i64, i64)>) -> Vec<(i64, i64)> {
    pieces.retain(|(start, end)| end > start);
    pieces.sort_unstable();
    let mut merged: Vec<(i64, i64)> = Vec::with_capacity(pieces.len());
    for (start, end) in pieces {
        match merged.last_mut() {
            Some(last) if start <= last.1 => last.1 = last.1.max(end),
            _ => merged.push((start, end)),
        }
    }
    merged
}

/// The intervals, in milliseconds, in which the Hub collected `vehicle`
/// itself: the union of the recorded windows minus the gaps whose vehicle is
/// absent or is this one. A window sealed by a restore ends at that
/// vehicle's own end. A store with no coverage table covers nothing; a window
/// still open in the store refuses, as its cutoff is not recorded.
pub fn coverage_intervals_for_vehicle(
    connection: &Connection,
    vehicle: &str,
) -> Result<Vec<(i64, i64)>, CoverageError> {
    coverage_intervals_in(connection, vehicle, false)
}

/// The digest of a vehicle's coverage intervals (M03-T22): what a planned
/// physical head is bound to, so it is served only while the coverage it was
/// planned with is the vehicle's coverage.
pub fn coverage_digest(intervals: &[(i64, i64)]) -> String {
    use sha2::{Digest, Sha256};
    let mut hash = Sha256::new();
    hash.update(b"teslatlas-hub collection coverage v1\n"); // rename:keep
    for (start, end) in intervals {
        hash.update(format!("{start} {end}\n"));
    }
    crate::protocol::Sha256Digest::from_bytes(hash.finalize().into()).to_string()
}

/// The digest of the vehicle's coverage from its closed windows (M03-T22): a
/// window still open adds nothing until it is handed back, so a head planned
/// before it is served while the window runs.
pub fn closed_coverage_digest_for_vehicle(
    connection: &Connection,
    vehicle: &str,
) -> Result<String, CoverageError> {
    Ok(coverage_digest(&coverage_intervals_in(connection, vehicle, true)?))
}

/// The windows the window ledger has handed back whose coverage write failed
/// in this process, per store (M03-T22). While a store has one its coverage
/// lacks a handback, so none of its planned physical heads is served (a head
/// planned before the window would be stale) and none is planned from it,
/// until a write of that handback (the supervisor's retry, the next start or
/// import admission) closes the window's row. In memory only: a start
/// reconciles the ledger with the store before anything is served.
static UNRECONCILED_COVERAGE: std::sync::Mutex<UnreconciledCoverage> =
    std::sync::Mutex::new(std::collections::BTreeMap::new());

type UnreconciledCoverage = std::collections::BTreeMap<PathBuf, std::collections::BTreeSet<i64>>;

fn unreconciled_coverage() -> std::sync::MutexGuard<'static, UnreconciledCoverage> {
    UNRECONCILED_COVERAGE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn unreconciled_coverage_key(database: &Path) -> PathBuf {
    std::fs::canonicalize(database).unwrap_or_else(|_| database.to_path_buf())
}

/// Order the last seam admission check and lease commit with a failed
/// handback. The caller already owns the immediate SQLite transaction,
/// which pins persisted coverage. Take this lock only for the commit,
/// after resolving any older marks, and never wait for a writer under it.
fn coverage_offer_guard(
    database: &Path,
) -> Option<std::sync::MutexGuard<'static, UnreconciledCoverage>> {
    let key = unreconciled_coverage_key(database);
    let registry = unreconciled_coverage();
    if registry
        .get(&key)
        .is_some_and(|pending| !pending.is_empty())
    {
        return None;
    }
    Some(registry)
}

/// Records that the handback of window `seq` did not reach the coverage of
/// the store in `data_dir` (M03-T22).
pub fn mark_coverage_unreconciled(data_dir: &Path, seq: i64) {
    let key = unreconciled_coverage_key(&data_dir.join("hub.sqlite"));
    unreconciled_coverage().entry(key).or_default().insert(seq);
}

/// Whether this process holds a handback of the store in `data_dir` that its
/// coverage may still lack (M03-T22); it reads no store.
pub fn coverage_unreconciled_pending(data_dir: &Path) -> bool {
    let registry = unreconciled_coverage();
    !registry.is_empty()
        && registry
            .get(&unreconciled_coverage_key(&data_dir.join("hub.sqlite")))
            .is_some_and(|seqs| !seqs.is_empty())
}

/// Whether the coverage of the store at `database` still lacks a handback
/// this process failed to write (M03-T22). A window whose row the store now
/// holds closed is forgotten.
pub fn coverage_unreconciled_in(
    connection: &Connection,
    database: &Path,
) -> Result<bool, CoverageError> {
    let key = {
        let registry = unreconciled_coverage();
        if registry.is_empty() {
            return Ok(false);
        }
        let key = unreconciled_coverage_key(database);
        if registry.get(&key).is_none_or(|seqs| seqs.is_empty()) {
            return Ok(false);
        }
        key
    };
    let seqs = unreconciled_coverage().get(&key).cloned().unwrap_or_default();
    let mut closed = Vec::new();
    if coverage_table_present(connection)? {
        for seq in &seqs {
            let closed_at: Option<Option<i64>> = connection
                .query_row(
                    "SELECT closed_at_ms FROM collection_coverage WHERE seq = ?1",
                    [seq],
                    |row| row.get(0),
                )
                .optional()?;
            if matches!(closed_at, Some(Some(_))) {
                closed.push(*seq);
            }
        }
    }
    let mut registry = unreconciled_coverage();
    let Some(pending) = registry.get_mut(&key) else {
        return Ok(false);
    };
    for seq in closed {
        pending.remove(&seq);
    }
    let unreconciled = !pending.is_empty();
    if !unreconciled {
        registry.remove(&key);
    }
    Ok(unreconciled)
}

fn coverage_intervals_in(
    connection: &Connection,
    vehicle: &str,
    skip_open: bool,
) -> Result<Vec<(i64, i64)>, CoverageError> {
    if !coverage_table_present(connection)? {
        return Ok(Vec::new());
    }
    let mut statement = connection.prepare(
        "SELECT seq, opened_at_ms, closed_at_ms, gaps_json, vehicle_ends_json
         FROM collection_coverage ORDER BY seq",
    )?;
    let rows = statement.query_map([], |row| {
        Ok((
            row.get::<_, i64>(0)?,
            row.get::<_, i64>(1)?,
            row.get::<_, Option<i64>>(2)?,
            row.get::<_, String>(3)?,
            row.get::<_, Option<String>>(4)?,
        ))
    })?;
    let mut pieces = Vec::new();
    for row in rows {
        let (seq, opened_ms, closed_ms, gaps_json, ends_json) = row?;
        let Some(closed_ms) = closed_ms else {
            if skip_open {
                continue;
            }
            return Err(CoverageError::WindowOpen { seq });
        };
        let end_ms = match ends_json {
            Some(text) => {
                let ends: serde_json::Map<String, Value> = serde_json::from_str(&text)
                    .map_err(|error| CoverageError::Malformed(error.to_string()))?;
                ends.get(vehicle)
                    .and_then(Value::as_i64)
                    .map_or(opened_ms, |end| end.clamp(opened_ms, closed_ms))
            }
            None => closed_ms,
        };
        let gaps: Vec<CoverageGap> = serde_json::from_str(&gaps_json)
            .map_err(|error| CoverageError::Malformed(error.to_string()))?;
        let mut gaps: Vec<(i64, i64)> = gaps
            .into_iter()
            .filter(|gap| gap.vehicle_id.as_deref().is_none_or(|id| id == vehicle))
            .map(|gap| (gap.start_ms.max(opened_ms), gap.end_ms.min(end_ms)))
            .filter(|(start, end)| end > start)
            .collect();
        gaps.sort_unstable();
        let mut cursor = opened_ms;
        for (start, end) in gaps {
            if start > cursor {
                pieces.push((cursor, start));
            }
            cursor = cursor.max(end);
        }
        if end_ms > cursor {
            pieces.push((cursor, end_ms));
        }
    }
    Ok(merge_coverage_pieces(pieces))
}

#[cfg(test)]
mod always_on_recorder_tests {
    //! Third always-on review: a recording store refuses every import entry
    //! and every seam plan that would remove or supersede a Hub-collected
    //! row, by provenance (its Hub-range id), not by its time.
    use super::*;
    use crate::import::source_db::seam::{SeamLink, SeamPlan};

    const ERA: i64 = 1_760_000_000_000;

    fn recording_store() -> (tempfile::TempDir, HubStore, Uuid, Uuid) {
        let dir = crate::private_tempdir().expect("store directory");
        let store = HubStore::initialize(dir.path()).expect("store");
        let source = store
            .register_source(&SourceDescriptor::new(IMPORT_SOURCE_KIND, "recorder"), ERA - 1)
            .expect("source")
            .source_id;
        let vehicle = store
            .register_vehicle(&VehicleDescriptor::new(source, "recorder-car"), ERA - 1)
            .expect("vehicle")
            .vehicle_id;
        // A Hub-range position an earlier build stored before the era mark,
        // outside any coverage (the reviewer's first H1 path).
        store
            .open()
            .unwrap()
            .execute(
                "INSERT INTO materialised_positions(vehicle_id, position_id, drive_id, car_id, position_json)
                 VALUES (?1, ?2, NULL, 1, ?3)",
                params![vehicle.to_string(), hub_ids::HUB_ID_BASE + 1, format!("{{\"date_ms\": {}}}", ERA - 60_000)],
            )
            .unwrap();
        assert_eq!(begin_always_on_era(&store.open().unwrap(), ERA).unwrap(), Some(ERA - 60_000));
        (dir, store, source, vehicle)
    }

    #[test]
    fn a_recording_store_refuses_any_plan_removing_a_hub_row() {
        let (_dir, store, _source, vehicle) = recording_store();
        let connection = store.open().unwrap();
        assert_eq!(always_on_recorder_since(&connection).unwrap(), Some(ERA - 60_000));
        let key = vehicle.to_string();
        let mut removes_position = SeamPlan::default();
        removes_position.positions.hub_removed.push(hub_ids::HUB_ID_BASE + 1);
        let mut supersedes_drive = SeamPlan::default();
        supersedes_drive.drives.superseded.push(SeamLink {
            loser_id: hub_ids::HUB_ID_BASE + 2,
            winner_id: 10,
        });
        let mut removes_sample = SeamPlan::default();
        removes_sample.charge_samples.hub_removed.push(hub_ids::HUB_ID_BASE + 3);
        for plan in [&removes_position, &supersedes_drive, &removes_sample] {
            assert!(
                matches!(
                    refuse_always_on_removals_in_transaction(&connection, &key, plan),
                    Err(StoreError::ImportGenerationConflict)
                ),
                "{plan:?}"
            );
        }
        // A source row the seam skips is no Hub row: still planned.
        let mut skips_source = SeamPlan::default();
        skips_source.drives.skipped.push(SeamLink { loser_id: 10, winner_id: hub_ids::HUB_ID_BASE + 2 });
        refuse_always_on_removals_in_transaction(&connection, &key, &skips_source).expect("source side");

        // Handed back: the window rules apply again, with the era cut by time
        // (a row from before the era start may be removed, one from it on not).
        connection
            .execute(
                "UPDATE collection_coverage SET opened_at_ms = ?1, closed_at_ms = ?1 WHERE sealed = ?2",
                params![ERA, COVERAGE_SEALED_ALWAYS_ON_START],
            )
            .unwrap();
        assert!(end_always_on_recording(&connection, ERA).unwrap().is_some());
        refuse_always_on_removals_in_transaction(&connection, &key, &removes_position)
            .expect("before the era, a handed-back store follows the window rules");
    }

    /// The first seal is written while the clock is five hours ahead. Once it
    /// is corrected, the next closed drive is sealed without waiting for it.
    #[test]
    fn a_seal_made_with_the_clock_ahead_does_not_hide_the_next_drive() {
        const MINUTE: i64 = 60_000;
        let (_dir, store, _source, vehicle) = recording_store();
        let connection = store.open().unwrap();
        let drive = |offset: i64, start_ms: i64, end_ms: i64| {
            connection
                .execute(
                    "INSERT INTO materialised_drives(vehicle_id, drive_id, car_id, drive_json)
                     VALUES (?1, ?2, 1, ?3)",
                    params![
                        vehicle.to_string(),
                        hub_ids::HUB_ID_BASE + offset,
                        format!("{{\"start_date_ms\": {start_ms}, \"end_date_ms\": {end_ms}}}")
                    ],
                )
                .unwrap();
        };
        let ends = |report: &AlwaysOnSealReport| {
            report.sealed.iter().map(|seal| seal.until_ms).collect::<Vec<_>>()
        };

        drive(10, ERA + 10 * MINUTE, ERA + 20 * MINUTE);
        let first =
            seal_always_on_coverage(&connection, ERA + 300 * MINUTE, &Default::default()).unwrap();
        assert_eq!(ends(&first), vec![ERA + 20 * MINUTE + 1]);

        drive(11, ERA + 30 * MINUTE, ERA + 40 * MINUTE);
        let second =
            seal_always_on_coverage(&connection, ERA + 45 * MINUTE, &first.settled).unwrap();
        assert_eq!(ends(&second), vec![ERA + 40 * MINUTE + 1]);
    }

    #[test]
    fn a_recording_store_refuses_every_import_entry() {
        let (dir, store, source, vehicle) = recording_store();
        let recording = |result: Result<(), StoreError>| {
            matches!(result, Err(StoreError::AlwaysOnRecorder { since_ms }) if since_ms == ERA - 60_000)
        };
        assert!(recording(store.begin_import_generation(source, vehicle, 1, ERA).map(|_| ())));
        assert!(recording(HubStore::preflight_import_source_key(dir.path(), "default", false)));
        let session = SourceDbOpenSession { car_id: 1, ..Default::default() };
        assert!(recording(store.seed_imported_open_session(source, vehicle, 1, &session, ERA).map(|_| ())));
        let mut connection = store.open().unwrap();
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .unwrap();
        assert!(recording(
            promote_imported_open_session_in_transaction(&transaction, source, vehicle, 1, &session, ERA, None)
                .map(|_| ())
        ));
        drop(transaction);
        // Nothing started: no generation, the Hub's row is still there.
        let connection = store.open().unwrap();
        let generations: i64 = connection
            .query_row("SELECT COUNT(*) FROM import_generations", [], |row| row.get(0))
            .unwrap();
        assert_eq!(generations, 0);
        let kept: bool = connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM materialised_positions WHERE position_id = ?1)",
                [hub_ids::HUB_ID_BASE + 1],
                |row| row.get(0),
            )
            .unwrap();
        assert!(kept);
    }
}
