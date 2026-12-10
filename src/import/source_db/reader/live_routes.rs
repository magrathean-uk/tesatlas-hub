// SPDX-License-Identifier: AGPL-3.0-only

// The exact recorder rows of the sessions the live overlay publishes: each
// drive with every one of its positions, each charging process with its
// samples and the position it names, and the addresses and geofences they
// name. They are read with the full physical capture's own columns and
// decoders, so a live row is the row a full publication carries (real IDs,
// microsecond timestamps, every column). One short session and one read-only
// REPEATABLE READ transaction, so a session and its children come from one
// snapshot. The recorder is only read: SELECT statements, paged by source ID.

/// Why the rows of the named sessions could not be read.
#[derive(Debug, Error)]
pub enum LiveRouteError {
    #[error("the recorder could not be read: {0}")]
    Reader(#[from] SourceDbReaderError),
    #[error("a session ID is outside the recorder's ID range")]
    InvalidId,
}

/// The exact physical rows of the requested drives and charging processes.
/// A requested session the recorder no longer holds is simply absent.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LiveSessionRows {
    pub drives: Vec<SourceDbDrivePhysicalV2_2>,
    /// The positions of the drives, then those the charging processes name.
    /// Each ID once.
    pub positions: Vec<SourceDbPositionPhysicalV2_2>,
    pub charging_processes: Vec<SourceDbChargingProcessPhysicalV2_2>,
    pub charges: Vec<SourceDbChargePhysicalV2_2>,
    pub addresses: Vec<SourceDbAddressPhysicalV2_2>,
    pub geofences: Vec<SourceDbGeofencePhysicalV2_2>,
}

/// A capture query narrowed to the given IDs: `extra` follows its one car
/// predicate.
fn live_by_ids_sql(sql: &str, car_predicate: &str, extra: &str) -> String {
    assert_eq!(sql.matches(car_predicate).count(), 1, "one car predicate in the capture query");
    sql.replacen(car_predicate, &format!("{car_predicate}\n  {extra}"), 1)
}

/// The capture's columns of an address or geofence, for the given IDs
/// (`$3`): the sessions that name them are the selected car's, so the
/// capture's own car join is not needed.
fn live_context_by_ids_sql(sql: &str, table: &str) -> String {
    let from = format!("\nFROM public.{table} AS source");
    let (select, _) = sql.split_once(&from).expect("capture query selects from its table");
    format!(
        "{select}{from}\nWHERE ($1::integer IS NULL OR source.id > $1)\n  AND source.id = ANY($3::int4[])\nORDER BY source.id ASC\nLIMIT $2\n"
    )
}

/// Every row `sql` selects, paged by source ID (`$1` the last ID, `$2` the
/// page size, then `extra`).
async fn read_live_pages<T>(
    client: &Client,
    sql: &str,
    extra: &[&(dyn ToSql + Sync)],
    table: &'static str,
    limits: SourceDbReadLimits,
    retained_rows: &mut usize,
    decode: fn(&Row) -> Result<T, SourceDbReaderError>,
) -> Result<Vec<T>, SourceDbReaderError> {
    let page_size = i64::from(limits.page_size);
    let mut last_id = None::<i32>;
    let mut out = Vec::new();
    loop {
        let rows = {
            let mut params: Vec<&(dyn ToSql + Sync)> = vec![&last_id, &page_size];
            params.extend_from_slice(extra);
            query_bounded(client, sql, &params, table, limits.page_budget()).await?
        };
        let page_len = rows.len();
        for row in rows {
            let id = required_i32(&row, table, "id")?;
            last_id = advance_signed_v2_2_cursor(last_id, id, table)?;
            require_positive_physical_id(table, i64::from(id))?;
            retain_row(retained_rows, limits.maximum_rows)?;
            out.push(decode(&row)?);
        }
        if page_len < limits.page_size as usize {
            return Ok(out);
        }
    }
}

async fn read_live_session_rows(
    client: &Client,
    car_id: i16,
    drive_ids: &[i32],
    charge_ids: &[i32],
    limits: SourceDbReadLimits,
) -> Result<LiveSessionRows, SourceDbReaderError> {
    const CAR: &str = "AND source.car_id = $3";
    let mut retained = 0_usize;
    let mut rows = LiveSessionRows::default();
    if !drive_ids.is_empty() {
        let ids = drive_ids.to_vec();
        let drives = live_by_ids_sql(DRIVES_V2_2_SQL, CAR, "AND source.id = ANY($4::int4[])");
        rows.drives =
            read_live_pages(client, &drives, &[&car_id, &ids], "drives", limits, &mut retained, decode_drive_v2_2).await?;
        let found: Vec<i32> = rows.drives.iter().map(|drive| drive.id).collect();
        if !found.is_empty() {
            let positions = live_by_ids_sql(POSITIONS_V2_2_SQL, CAR, "AND source.drive_id = ANY($4::int4[])");
            rows.positions = read_live_pages(
                client, &positions, &[&car_id, &found], "positions", limits, &mut retained, decode_position_v2_2,
            )
            .await?;
        }
    }
    if !charge_ids.is_empty() {
        let ids = charge_ids.to_vec();
        let processes = live_by_ids_sql(CHARGING_PROCESSES_V2_2_SQL, CAR, "AND source.id = ANY($4::int4[])");
        rows.charging_processes = read_live_pages(
            client, &processes, &[&car_id, &ids], "charging_processes", limits, &mut retained, decode_charging_process_v2_2,
        )
        .await?;
        let found: Vec<i32> = rows.charging_processes.iter().map(|process| process.id).collect();
        rows.charges = read_physical_charges_of_processes(client, car_id, &found, limits, &mut retained).await?;
        let held: std::collections::BTreeSet<i32> = rows.positions.iter().map(|position| position.id).collect();
        let named: std::collections::BTreeSet<i32> =
            rows.charging_processes.iter().map(|process| process.position_id).filter(|id| !held.contains(id)).collect();
        if !named.is_empty() {
            let named: Vec<i32> = named.into_iter().collect();
            let positions = live_by_ids_sql(POSITIONS_V2_2_SQL, CAR, "AND source.id = ANY($4::int4[])");
            rows.positions.extend(
                read_live_pages(client, &positions, &[&car_id, &named], "positions", limits, &mut retained, decode_position_v2_2)
                    .await?,
            );
        }
    }
    let addresses: std::collections::BTreeSet<i32> = rows
        .drives
        .iter()
        .flat_map(|drive| [drive.start_address_id, drive.end_address_id])
        .chain(rows.charging_processes.iter().map(|process| process.address_id))
        .flatten()
        .collect();
    if !addresses.is_empty() {
        let ids: Vec<i32> = addresses.into_iter().collect();
        let sql = live_context_by_ids_sql(ADDRESSES_V2_2_SQL, "addresses");
        rows.addresses = read_live_pages(client, &sql, &[&ids], "addresses", limits, &mut retained, decode_address_v2_2).await?;
    }
    let geofences: std::collections::BTreeSet<i32> = rows
        .drives
        .iter()
        .flat_map(|drive| [drive.start_geofence_id, drive.end_geofence_id])
        .chain(rows.charging_processes.iter().map(|process| process.geofence_id))
        .flatten()
        .collect();
    if !geofences.is_empty() {
        let ids: Vec<i32> = geofences.into_iter().collect();
        let sql = live_context_by_ids_sql(GEOFENCES_V2_2_SQL, "geofences");
        rows.geofences = read_live_pages(client, &sql, &[&ids], "geofences", limits, &mut retained, decode_geofence_v2_2).await?;
    }
    Ok(rows)
}

/// The exact rows of `drive_ids` and `charge_ids` (sessions of the selected
/// car) and of everything they name, read on one session of its own.
/// `maximum_rows` bounds the total.
pub async fn read_live_sessions(
    source: &ReadOnlySource,
    password: &SourceDbPassword,
    selected_car_id: i64,
    drive_ids: &[i64],
    charge_ids: &[i64],
    mut limits: SourceDbReadLimits,
    maximum_rows: usize,
) -> Result<LiveSessionRows, LiveRouteError> {
    limits.validate()?;
    let car_id = selected_source_car_id(selected_car_id)?;
    if drive_ids.is_empty() && charge_ids.is_empty() {
        return Ok(LiveSessionRows::default());
    }
    let ids = |values: &[i64]| {
        values
            .iter()
            .map(|id| i32::try_from(*id).map_err(|_| LiveRouteError::InvalidId))
            .collect::<Result<Vec<i32>, _>>()
    };
    let (drive_ids, charge_ids) = (ids(drive_ids)?, ids(charge_ids)?);
    limits.maximum_rows = limits.maximum_rows.min(maximum_rows);
    let (client, connection_task) = connect_source(source, password, limits).await?;
    let session = SourceDbSnapshotSession::new(client, connection_task);
    let result = async {
        within_source_reply_deadline(limits.connect_timeout, session.client().batch_execute(source.session_sql()[0])).await?;
        within_source_reply_deadline(
            limits.connect_timeout,
            session.client().batch_execute(
                "SET jit = off; SET TIME ZONE 'UTC'; SET statement_timeout = '30s'; \
                 BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY",
            ),
        )
        .await?;
        let rows = read_live_session_rows(session.client(), car_id, &drive_ids, &charge_ids, limits).await?;
        within_source_reply_deadline(limits.connect_timeout, session.client().batch_execute("COMMIT")).await?;
        Ok::<_, LiveRouteError>(rows)
    }
    .await;
    let _ = session.finish().await;
    result
}

#[cfg(test)]
#[test]
fn live_session_reads_narrow_the_capture_queries_to_the_requested_ids() {
    const CAR: &str = "AND source.car_id = $3";
    let drives = live_by_ids_sql(DRIVES_V2_2_SQL, CAR, "AND source.id = ANY($4::int4[])");
    assert!(drives.contains("AND source.car_id = $3\n  AND source.id = ANY($4::int4[])"), "{drives}");
    assert!(drives.find("ANY($4").unwrap() < drives.find("ORDER BY source.id ASC").unwrap(), "{drives}");
    let positions = live_by_ids_sql(POSITIONS_V2_2_SQL, CAR, "AND source.drive_id = ANY($4::int4[])");
    assert!(positions.contains("source.drive_id = ANY($4::int4[])") && positions.contains("source.odometer"), "{positions}");
    let processes = live_by_ids_sql(CHARGING_PROCESSES_V2_2_SQL, CAR, "AND source.id = ANY($4::int4[])");
    assert!(processes.contains("source.position_id") && processes.contains("ANY($4::int4[])"), "{processes}");
    for (sql, table) in [(ADDRESSES_V2_2_SQL, "addresses"), (GEOFENCES_V2_2_SQL, "geofences")] {
        let narrowed = live_context_by_ids_sql(sql, table);
        assert!(narrowed.contains(&format!("FROM public.{table} AS source\nWHERE")), "{narrowed}");
        assert!(!narrowed.contains("INNER JOIN") && !narrowed.contains("$4"), "{narrowed}");
        assert!(narrowed.contains("source.id = ANY($3::int4[])") && narrowed.contains("LIMIT $2"), "{narrowed}");
        assert!(narrowed.trim_start().starts_with("SELECT"), "{narrowed}");
        // Only SELECT: nothing the recorder could be changed by.
        for word in ["INSERT", "UPDATE", "DELETE", "CREATE", "NOTIFY", "LISTEN"] {
            assert!(!narrowed.contains(word), "{narrowed}");
        }
    }
}
