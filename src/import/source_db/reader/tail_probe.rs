// SPDX-License-Identifier: AGPL-3.0-only

// The tail probe (H1): one cheap statement on one long-lived reader session
// tells the history refresh whether the recorder changed, and how, so a closed
// drive or charge reaches the read model within a probe interval instead of
// the next full checkpoint. It reads only what PostgreSQL already exposes to
// the reader (table counters, two primary-key maxima, the newest session of
// the car), so the recorder is never written to, listened to or configured.

/// The tables whose `pg_stat_user_tables` counters the probe reads.
const TAIL_PROBE_TABLES: [&str; 11] = [
    "addresses",
    "car_settings",
    "cars",
    "charges",
    "charging_processes",
    "drives",
    "geofences",
    "positions",
    "settings",
    "states",
    "updates",
];
/// A probe statement ends within this on the source.
const TAIL_PROBE_STATEMENT_TIMEOUT_MS: u64 = 2_000;
/// The reply deadline outlasts the statement timeout so the server reports first.
const TAIL_PROBE_REPLY_DEADLINE: Duration = Duration::from_secs(5);
const TAIL_PROBE_TABLE: &str = "tail_probe";

/// The one statement of a probe. `$1` names the counted tables, `$2` is the
/// selected car. Counters come from the statistics views (cumulative since the
/// last reset, flushed by the writing backend about once a second); the two
/// maxima and the newest sessions are exact index reads.
const TAIL_PROBE_SQL: &str = "SELECT
        (SELECT pg_catalog.array_agg(s.relname ORDER BY s.relname)
           FROM pg_catalog.pg_stat_user_tables AS s
          WHERE s.schemaname = 'public' AND s.relname = ANY($1::text[])) AS relnames,
        (SELECT pg_catalog.array_agg(s.n_tup_ins ORDER BY s.relname)
           FROM pg_catalog.pg_stat_user_tables AS s
          WHERE s.schemaname = 'public' AND s.relname = ANY($1::text[])) AS inserted,
        (SELECT pg_catalog.array_agg(s.n_tup_upd ORDER BY s.relname)
           FROM pg_catalog.pg_stat_user_tables AS s
          WHERE s.schemaname = 'public' AND s.relname = ANY($1::text[])) AS updated,
        (SELECT pg_catalog.array_agg(s.n_tup_del ORDER BY s.relname)
           FROM pg_catalog.pg_stat_user_tables AS s
          WHERE s.schemaname = 'public' AND s.relname = ANY($1::text[])) AS deleted,
        (SELECT max(position.id)::bigint FROM public.positions AS position) AS max_position_id,
        (SELECT max(charge.id)::bigint FROM public.charges AS charge) AS max_charge_id,
        drive.id::bigint AS drive_id,
        drive.end_date IS NOT NULL AS drive_closed,
        process.id::bigint AS process_id,
        process.end_date IS NOT NULL AS process_closed
   FROM (SELECT 1) AS one
   LEFT JOIN LATERAL (SELECT d.id, d.end_date FROM public.drives AS d
                       WHERE d.car_id = $2 ORDER BY d.id DESC LIMIT 1) AS drive ON true
   LEFT JOIN LATERAL (SELECT c.id, c.end_date FROM public.charging_processes AS c
                       WHERE c.car_id = $2 ORDER BY c.id DESC LIMIT 1) AS process ON true";

// Limit each global primary-key tail before filtering for the selected car.
// A parked car must not make a probe walk every newer row of another car.
// A miss leaves the last observation and the import watermark in force.
const RECORDER_OBSERVATION_SQL: &str = "WITH
    positions_tail AS (
        SELECT id, car_id, date FROM public.positions ORDER BY id DESC LIMIT 128
    ),
    charges_tail AS (
        SELECT id, charging_process_id, date FROM public.charges ORDER BY id DESC LIMIT 128
    ),
    observed AS (
        SELECT (SELECT date FROM positions_tail WHERE car_id = $1 ORDER BY id DESC LIMIT 1) AS position_date,
               (SELECT date FROM charges_tail WHERE charging_process_id = $2 ORDER BY id DESC LIMIT 1) AS charge_date
    )
    SELECT (EXTRACT(EPOCH FROM GREATEST(position_date, charge_date) AT TIME ZONE 'UTC') * 1000)::bigint
    FROM observed";

/// Cumulative tuple counters of one table.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TailCounters {
    pub inserted: i64,
    pub updated: i64,
    pub deleted: i64,
}

/// The newest session of the car: its ID and whether it has ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TailSession {
    pub id: i64,
    pub closed: bool,
}

/// What one probe saw. Counters are in `TAIL_PROBE_TABLES` order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TailSnapshot {
    counters: [TailCounters; TAIL_PROBE_TABLES.len()],
    max_position_id: Option<i64>,
    max_charge_id: Option<i64>,
    newest_drive: Option<TailSession>,
    newest_charging_process: Option<TailSession>,
}

/// What the refresh should do about the change between two probes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TailVerdict {
    /// Nothing a published history shows has changed (a position or charge
    /// sample of a session that is still open is not published yet).
    Unchanged,
    /// A session, state, update, address or other small table changed, and at
    /// most positions or charge samples were appended. Read the tail,
    /// check older drive ends for appends and read the small tables in full.
    Tail,
    /// A position or charge sample was edited or deleted (a v4.5 recorder
    /// back-fills the elevation of every ended drive's positions, so this
    /// follows most drives): the last few position and charge ranges are
    /// digested again. If nothing there explains the edit it was an older
    /// row, and the loop runs the full comparison.
    Recent,
    /// A counter went down (a statistics reset) or an ID maximum went down:
    /// the full checkpoint comparison, at once.
    Sweep,
}

impl TailSnapshot {
    fn counter(&self, table: &str) -> TailCounters {
        TAIL_PROBE_TABLES
            .iter()
            .position(|name| *name == table)
            .map_or_else(TailCounters::default, |index| self.counters[index])
    }

    /// The decision for the change from `previous` to this snapshot.
    pub fn verdict_since(&self, previous: &Self) -> TailVerdict {
        let went_down = |now: Option<i64>, before: Option<i64>| matches!((now, before), (Some(now), Some(before)) if now < before)
            || matches!((now, before), (None, Some(_)));
        let counter_reset = self.counters.iter().zip(&previous.counters).any(|(now, before)| {
            now.inserted < before.inserted || now.updated < before.updated || now.deleted < before.deleted
        });
        if counter_reset
            || went_down(self.max_position_id, previous.max_position_id)
            || went_down(self.max_charge_id, previous.max_charge_id)
            || went_down(self.newest_drive.map(|s| s.id), previous.newest_drive.map(|s| s.id))
            || went_down(self.newest_charging_process.map(|s| s.id), previous.newest_charging_process.map(|s| s.id))
        {
            return TailVerdict::Sweep;
        }
        let edited = ["positions", "charges"].into_iter().any(|table| {
            let (now, before) = (self.counter(table), previous.counter(table));
            now.updated != before.updated || now.deleted != before.deleted
        });
        let moved = |table: &str| self.counter(table) != previous.counter(table);
        if edited {
            return TailVerdict::Recent;
        }
        if ["drives", "charging_processes", "states", "updates", "cars", "car_settings", "settings", "addresses", "geofences"]
            .into_iter()
            .any(moved)
            || self.newest_drive != previous.newest_drive
            || self.newest_charging_process != previous.newest_charging_process
        {
            return TailVerdict::Tail;
        }
        TailVerdict::Unchanged
    }
}

/// One long-lived reader session for the probe: `jit = off`, a 2 s statement
/// timeout, autocommit (a transaction would freeze the statistics it reads).
pub struct TailProbe {
    session: SourceDbSnapshotSession,
    statement: tokio_postgres::Statement,
    car_id: i16,
}

impl TailProbe {
    pub async fn connect(
        source: &ReadOnlySource,
        password: &SourceDbPassword,
        selected_car_id: i64,
        limits: SourceDbReadLimits,
    ) -> Result<Self, SourceDbReaderError> {
        limits.validate()?;
        let car_id = selected_source_car_id(selected_car_id)?;
        let (client, connection_task) = connect_source(source, password, limits).await?;
        let session = SourceDbSnapshotSession::new(client, connection_task);
        let setup = format!(
            "SET jit = off; SET TIME ZONE 'UTC'; SET statement_timeout = '{TAIL_PROBE_STATEMENT_TIMEOUT_MS}ms'"
        );
        // The statement is planned once per session, so a probe is one round trip.
        let prepared = async {
            within_source_reply_deadline(limits.connect_timeout, session.client().batch_execute(source.session_sql()[0]))
                .await?;
            within_source_reply_deadline(limits.connect_timeout, session.client().batch_execute(&setup)).await?;
            within_source_reply_deadline(limits.connect_timeout, session.client().prepare(TAIL_PROBE_SQL)).await
        }
        .await;
        match prepared {
            Ok(statement) => Ok(Self { session, statement, car_id }),
            Err(error) => {
                let _ = session.finish().await;
                Err(error)
            }
        }
    }

    /// Whether the connection has gone: the next probe would fail.
    pub fn is_closed(&self) -> bool {
        self.session.client().is_closed()
    }

    /// One statement, one round trip.
    pub async fn read(&self) -> Result<TailSnapshot, SourceDbReaderError> {
        let tables: Vec<&str> = TAIL_PROBE_TABLES.to_vec();
        let row = within_source_reply_deadline(
            TAIL_PROBE_REPLY_DEADLINE,
            self.session.client().query_one(&self.statement, &[&tables, &self.car_id]),
        )
        .await?;
        let names: Option<Vec<String>> = row.try_get("relnames")?;
        let inserted: Option<Vec<i64>> = row.try_get("inserted")?;
        let updated: Option<Vec<i64>> = row.try_get("updated")?;
        let deleted: Option<Vec<i64>> = row.try_get("deleted")?;
        let (Some(names), Some(inserted), Some(updated), Some(deleted)) = (names, inserted, updated, deleted) else {
            return Err(SourceDbReaderError::NonProgressingPage { table: TAIL_PROBE_TABLE });
        };
        if names.len() != TAIL_PROBE_TABLES.len()
            || names.iter().map(String::as_str).ne(TAIL_PROBE_TABLES)
            || [inserted.len(), updated.len(), deleted.len()].iter().any(|len| *len != names.len())
        {
            return Err(SourceDbReaderError::NonProgressingPage { table: TAIL_PROBE_TABLE });
        }
        let mut counters = [TailCounters::default(); TAIL_PROBE_TABLES.len()];
        for (index, counter) in counters.iter_mut().enumerate() {
            *counter = TailCounters { inserted: inserted[index], updated: updated[index], deleted: deleted[index] };
        }
        let session = |id: &str, closed: &str| -> Result<Option<TailSession>, SourceDbReaderError> {
            let id: Option<i64> = row.try_get(id)?;
            let closed: Option<bool> = row.try_get(closed)?;
            Ok(id.map(|id| TailSession { id, closed: closed.unwrap_or(false) }))
        };
        Ok(TailSnapshot {
            counters,
            max_position_id: row.try_get("max_position_id")?,
            max_charge_id: row.try_get("max_charge_id")?,
            newest_drive: session("drive_id", "drive_closed")?,
            newest_charging_process: session("process_id", "process_closed")?,
        })
    }

    /// Best-effort status evidence on the same read-only session. Its result
    /// does not decide the history refresh verdict.
    pub(crate) async fn recorder_observation(&self, snapshot: &TailSnapshot) -> Option<i64> {
        let process = snapshot.newest_charging_process.and_then(|process| i32::try_from(process.id).ok());
        let row = within_source_reply_deadline(
            TAIL_PROBE_REPLY_DEADLINE,
            self.session.client().query_one(RECORDER_OBSERVATION_SQL, &[&self.car_id, &process]),
        ).await.ok()?;
        row.try_get(0).ok().flatten()
    }

    pub async fn finish(self) {
        let _ = self.session.finish().await;
    }
}

/// Digest the position and charge tails and read the session rows afresh.
/// A drive can close with a late position below the tail. Check its last
/// known range on the same snapshot so a subsequent full publication can
/// distinguish this append from an edit of a neighbouring drive.
pub(crate) async fn read_source_db_tail_checkpoint(
    lease: &ExportedSnapshotLease,
    source: &ReadOnlySource,
    password: &SourceDbPassword,
    selected_car_id: i16,
    limits: SourceDbReadLimits,
    schema_fingerprint: &str,
    stored: &SourceDbPositionCheckpoint,
    window_ranges: i32,
) -> Result<SourceDbPositionCheckpoint, SourceDbReaderError> {
    let started = std::time::Instant::now();
    let basis = read_source_db_refresh_basis_with(
        lease,
        source,
        password,
        selected_car_id,
        limits,
        schema_fingerprint,
        stored.basis.as_ref().map(|basis| (basis.charge_ranges.as_slice(), window_ranges)),
    )
    .await?;
    let lane = open_snapshot_capture_lane(source, password, lease.snapshot_id(), limits).await?;
    let result = async {
        limit_checkpoint_statements(lane.client(), limits).await?;
        let start_id = tail_start_id(&stored.ranges, window_ranges);
        let tail = read_position_ranges_from(
            lane.client(),
            selected_car_id,
            limits,
            POSITION_CHECKPOINT_WINDOW_RANGES,
            start_id..=i32::MAX,
        )
        .await?;
        let mut ranges = splice_tail_ranges(&stored.ranges, tail.ranges, start_id);
        if let Some(prior) = &stored.basis {
            let changed = changed_rows(&basis.drives, &prior.drives);
            for index in earlier_drive_ends(&stored.ranges, start_id, &changed)? {
                let range = ranges
                    .get_mut(index)
                    .filter(|range| range.first_id == stored.ranges[index].first_id)
                    .ok_or(SourceDbReaderError::NonProgressingPage {
                        table: "position_checkpoint",
                    })?;
                let (first, last) = position_checkpoint_window(range.first_id, 1);
                let fresh = read_position_ranges_from(
                    lane.client(),
                    selected_car_id,
                    limits,
                    1,
                    first..=last,
                )
                .await?;
                // Only additions belong to the append path. The edit
                // counters and full sweep still handle older corrections.
                if let Some(next) = fresh.ranges.into_iter().next()
                    && next.count > range.count
                {
                    *range = next;
                }
            }
        }
        Ok::<_, SourceDbReaderError>(ranges)
    }
    .await;
    let closed = lane.finish().await;
    let ranges = match (result, closed) {
        (Ok(ranges), Ok(())) => ranges,
        (Err(error), _) | (_, Err(error)) => return Err(error),
    };
    tracing::info!(
        position_ranges = ranges.len(),
        duration_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
        "read the source tail checkpoint"
    );
    Ok(SourceDbPositionCheckpoint { version: POSITION_CHECKPOINT_VERSION, ranges, basis: Some(basis) })
}

/// At most one extra 256-ID range per changed drive, shared by neighbours.
/// Consume the drive at its newest stored position even if that position
/// already falls in the tail. Never scan its earlier ranges on the source.
fn earlier_drive_ends(
    stored: &[SourceDbPositionRange],
    start_id: i32,
    changed: &[i64],
) -> Result<Vec<usize>, SourceDbReaderError> {
    let boundary = start_id - start_id.rem_euclid(POSITION_CHECKPOINT_WIDTH);
    let mut pending: std::collections::BTreeSet<_> = changed.iter().copied().collect();
    let mut indices = Vec::new();
    for (index, range) in stored.iter().enumerate().rev() {
        if pending.is_empty() {
            break;
        }
        let mut found = false;
        for parent in &range.parents {
            found |= pending.remove(&i64::from(*parent));
        }
        if found && range.first_id < boundary && i32::from(range.count) < POSITION_CHECKPOINT_WIDTH
        {
            if indices.len() == MAX_CHANGED_POSITION_RANGES {
                return Err(SourceDbReaderError::SourceReadBudgetExceeded {
                    table: "position_checkpoint",
                    limit: SourceBudgetLimit::Rows,
                    maximum: MAX_CHANGED_POSITION_RANGES,
                });
            }
            indices.push(index);
        }
    }
    Ok(indices)
}

/// The first ID digested again: the stored last range and the `window_ranges`
/// - 1 before it (1 is the append-only tail), or 1 when there is no stored range.
fn tail_start_id(stored: &[SourceDbPositionRange], window_ranges: i32) -> i32 {
    stored.last().map_or(1, |last| {
        last.first_id.saturating_sub(POSITION_CHECKPOINT_WIDTH * (window_ranges.max(1) - 1)).max(1)
    })
}

/// The stored ranges below `start_id`'s range, then the freshly read ones
/// (which start at it).
fn splice_tail_ranges(
    stored: &[SourceDbPositionRange],
    tail: Vec<SourceDbPositionRange>,
    start_id: i32,
) -> Vec<SourceDbPositionRange> {
    let boundary = start_id - start_id.rem_euclid(POSITION_CHECKPOINT_WIDTH);
    stored.iter().filter(|range| range.first_id < boundary).cloned().chain(tail).collect()
}

#[cfg(test)]
mod tail_probe_tests {
    use super::*;

    fn snapshot() -> TailSnapshot {
        TailSnapshot {
            counters: [TailCounters { inserted: 10, updated: 4, deleted: 1 }; TAIL_PROBE_TABLES.len()],
            max_position_id: Some(5_000),
            max_charge_id: Some(900),
            newest_drive: Some(TailSession { id: 40, closed: true }),
            newest_charging_process: Some(TailSession { id: 8, closed: true }),
        }
    }

    fn bump(snapshot: &mut TailSnapshot, table: &str, f: impl FnOnce(&mut TailCounters)) {
        let index = TAIL_PROBE_TABLES.iter().position(|name| *name == table).unwrap();
        f(&mut snapshot.counters[index]);
    }

    #[test]
    fn recorder_observation_bounds_both_tails_before_filtering() {
        // Run the probe's actual row selection without PostgreSQL's epoch conversion.
        let (selection, _) = RECORDER_OBSERVATION_SQL.split_once("SELECT (EXTRACT").unwrap();
        let sql = format!("{selection}SELECT position_date, charge_date FROM observed");
        let db = rusqlite::Connection::open_in_memory().unwrap();
        db.execute_batch(
            "ATTACH ':memory:' AS public;
             CREATE TABLE public.positions (id INTEGER PRIMARY KEY, car_id INTEGER, date INTEGER);
             CREATE TABLE public.charges (id INTEGER PRIMARY KEY, charging_process_id INTEGER, date INTEGER);
             WITH RECURSIVE ids(i) AS (VALUES(1) UNION ALL SELECT i + 1 FROM ids WHERE i < 129)
             INSERT INTO public.positions SELECT i, min(i, 3), i FROM ids;
             INSERT INTO public.charges SELECT id, car_id + 10, date FROM public.positions;"
        ).unwrap();
        let read = |car: i16| -> (Option<i64>, Option<i64>) {
            db.query_row(&sql, [car, car + 10], |row| Ok((row.get(0)?, row.get(1)?))).unwrap()
        };
        assert_eq!(read(1), (None, None), "129th newest is outside the probe");
        assert_eq!(read(2), (Some(2), Some(2)), "128th newest is still visible");
        assert_eq!(read(3), (Some(129), Some(129)));
    }

    #[test]
    fn an_unchanged_recorder_is_unchanged() {
        assert_eq!(snapshot().verdict_since(&snapshot()), TailVerdict::Unchanged);
    }

    #[test]
    fn positions_and_charge_samples_of_an_open_session_are_not_a_change() {
        let mut now = snapshot();
        bump(&mut now, "positions", |c| c.inserted += 40);
        bump(&mut now, "charges", |c| c.inserted += 3);
        now.max_position_id = Some(5_040);
        now.max_charge_id = Some(903);
        now.newest_drive = Some(TailSession { id: 41, closed: false });
        // The new open drive itself is a change; its positions alone are not.
        assert_eq!(now.verdict_since(&snapshot()), TailVerdict::Tail);
        let mut positions_only = snapshot();
        bump(&mut positions_only, "positions", |c| c.inserted += 40);
        positions_only.max_position_id = Some(5_040);
        assert_eq!(positions_only.verdict_since(&snapshot()), TailVerdict::Unchanged);
    }

    #[test]
    fn a_closed_drive_or_charge_takes_the_tail_path_even_before_the_counters_flush() {
        let mut open = snapshot();
        open.newest_drive = Some(TailSession { id: 41, closed: false });
        let mut closed = open.clone();
        closed.newest_drive = Some(TailSession { id: 41, closed: true });
        // Counters lag by about a second: the exact newest-session read still shows it.
        assert_eq!(closed.verdict_since(&open), TailVerdict::Tail);
        let mut charge_closed = snapshot();
        charge_closed.newest_charging_process = Some(TailSession { id: 9, closed: true });
        assert_eq!(charge_closed.verdict_since(&snapshot()), TailVerdict::Tail);
    }

    #[test]
    fn edits_of_small_tables_and_sessions_take_the_tail_path() {
        for table in ["drives", "charging_processes", "states", "updates", "cars", "car_settings", "settings", "addresses", "geofences"] {
            for edit in [|c: &mut TailCounters| c.inserted += 1, |c: &mut TailCounters| c.updated += 1, |c: &mut TailCounters| c.deleted += 1] {
                let mut now = snapshot();
                bump(&mut now, table, edit);
                assert_eq!(now.verdict_since(&snapshot()), TailVerdict::Tail, "{table}");
            }
        }
    }

    #[test]
    fn an_edited_or_deleted_position_or_charge_sample_digests_the_recent_ranges_again() {
        for table in ["positions", "charges"] {
            let mut updated = snapshot();
            bump(&mut updated, table, |c| c.updated += 1);
            assert_eq!(updated.verdict_since(&snapshot()), TailVerdict::Recent, "{table} update");
            let mut deleted = snapshot();
            bump(&mut deleted, table, |c| c.deleted += 1);
            assert_eq!(deleted.verdict_since(&snapshot()), TailVerdict::Recent, "{table} delete");
        }
    }

    #[test]
    fn a_counter_reset_or_a_falling_maximum_takes_the_full_comparison() {
        let mut reset = snapshot();
        bump(&mut reset, "drives", |c| *c = TailCounters::default());
        assert_eq!(reset.verdict_since(&snapshot()), TailVerdict::Sweep);
        for table in ["car_settings", "settings"] {
            let mut reset = snapshot();
            bump(&mut reset, table, |c| *c = TailCounters::default());
            assert_eq!(reset.verdict_since(&snapshot()), TailVerdict::Sweep, "{table}");
        }
        let mut lower = snapshot();
        lower.max_position_id = Some(4_000);
        assert_eq!(lower.verdict_since(&snapshot()), TailVerdict::Sweep);
        let mut gone = snapshot();
        gone.max_charge_id = None;
        assert_eq!(gone.verdict_since(&snapshot()), TailVerdict::Sweep);
        let mut older_drive = snapshot();
        older_drive.newest_drive = Some(TailSession { id: 39, closed: true });
        assert_eq!(older_drive.verdict_since(&snapshot()), TailVerdict::Sweep);
    }

    fn range(first_id: i32, byte: u8) -> SourceDbPositionRange {
        SourceDbPositionRange {
            first_id,
            count: 1,
            digest: crate::protocol::Sha256Digest::from_bytes([byte; 32]),
            parents: Vec::new(),
        }
    }

    #[test]
    fn older_appends_check_each_changed_drive_end_only_once() {
        let mut stored = vec![range(0, 1), range(256, 2), range(512, 3), range(768, 4)];
        stored[0].parents = vec![1, 2];
        stored[0].count = 2;
        stored[1].parents = vec![2, 3];
        stored[1].count = 2;
        stored[2].parents = vec![4];
        stored[3].parents = vec![4];
        let changed = [2, 3, 4, 5];
        assert_eq!(earlier_drive_ends(&stored, 768, &changed).unwrap(), [1]);
        assert!(
            earlier_drive_ends(&stored, 256, &changed)
                .unwrap()
                .is_empty()
        );
        stored[1].count = u16::try_from(POSITION_CHECKPOINT_WIDTH).unwrap();
        assert!(
            earlier_drive_ends(&stored, 768, &changed)
                .unwrap()
                .is_empty()
        );
        let many: Vec<_> = (0..=MAX_CHANGED_POSITION_RANGES)
            .map(|i| {
                let id = i32::try_from(i + 1).unwrap();
                let mut item = range(id * POSITION_CHECKPOINT_WIDTH, 1);
                item.parents = vec![id];
                item
            })
            .collect();
        let drives: Vec<_> = many.iter().map(|item| i64::from(item.parents[0])).collect();
        assert!(matches!(
            earlier_drive_ends(&many, i32::MAX, &drives),
            Err(SourceDbReaderError::SourceReadBudgetExceeded { .. })
        ));
    }

    #[test]
    fn the_tail_replaces_the_last_stored_range_and_what_follows() {
        let stored = vec![range(0, 1), range(256, 2), range(512, 3)];
        let tail = vec![range(512, 9), range(768, 4)];
        let start = tail_start_id(&stored, 1);
        assert_eq!(start, 512);
        let spliced = splice_tail_ranges(&stored, tail.clone(), start);
        assert_eq!(spliced, vec![range(0, 1), range(256, 2), range(512, 9), range(768, 4)]);
        assert_eq!(splice_tail_ranges(&[], tail.clone(), tail_start_id(&[], 1)), tail);
        // A wider window starts earlier and replaces more of the stored ranges.
        let start = tail_start_id(&stored, 2);
        assert_eq!(start, 256);
        let wide = vec![range(256, 7), range(512, 9)];
        assert_eq!(splice_tail_ranges(&stored, wide, start), vec![range(0, 1), range(256, 7), range(512, 9)]);
        // A window that reaches below the first ID replaces everything.
        assert_eq!(tail_start_id(&stored, 64), 1);
        assert_eq!(splice_tail_ranges(&stored, vec![range(0, 5)], 1), vec![range(0, 5)]);
    }
}
