// SPDX-License-Identifier: AGPL-3.0-only

pub async fn read_selected_car(
    source: &ReadOnlySource,
    password: &SourceDbPassword,
    selected_car_id: i64,
    limits: SourceDbReadLimits,
) -> Result<SourceDbCar, SourceDbReaderError> {
    let (session, selected_car_id_i16) =
        open_snapshot_session(source, password, selected_car_id, limits).await?;
    let mut retained_rows = 0_usize;
    let result = read_cars(
        session.client(),
        selected_car_id_i16,
        limits,
        &mut retained_rows,
    )
    .await
    .and_then(|cars| {
        cars.into_iter()
            .next()
            .ok_or(SourceDbReaderError::SelectedCarMissing { selected_car_id })
    });
    let finish = session.finish().await;
    match (result, finish) {
        (Ok(car), Ok(())) => Ok(car),
        (Err(error), _) => Err(error),
        (Ok(_), Err(error)) => Err(error),
    }
}

/// Read active source database sessions and their attached rows from one validated,
/// read-only repeatable-read snapshot. Completed history is intentionally not
/// returned here.
pub async fn read_open_session(
    source: &ReadOnlySource,
    password: &SourceDbPassword,
    selected_car_id: i64,
    limits: SourceDbReadLimits,
) -> Result<SourceDbOpenSession, SourceDbReaderError> {
    Ok(
        read_import_session(source, password, selected_car_id, limits, None)
            .await?
            .session,
    )
}

/// The active session stays bounded. A larger detached history travels with
/// the direct capture until either the whole publication commits or it drops.
pub(crate) struct ImportSessionRead {
    pub(crate) session: SourceDbOpenSession,
    pub(crate) standalone: Option<crate::source_db_stage::OwnedSourceDbStage>,
}

pub(crate) async fn read_import_session(
    source: &ReadOnlySource,
    password: &SourceDbPassword,
    selected_car_id: i64,
    limits: SourceDbReadLimits,
    imports_dir: Option<&Path>,
) -> Result<ImportSessionRead, SourceDbReaderError> {
    let (session, selected_car_id_i16) =
        open_snapshot_session(source, password, selected_car_id, limits).await?;
    let result =
        read_open_session_in_client(session.client(), selected_car_id_i16, limits, imports_dir)
            .await;
    let finish = session.finish().await;
    match (result, finish) {
        (Err(error), _) => Err(error),
        (Ok(value), Ok(())) => Ok(value),
        (Ok(_), Err(error)) => Err(error),
    }
}

pub(crate) async fn read_open_session_in_client(
    client: &Client,
    selected_car_id: i16,
    limits: SourceDbReadLimits,
    imports_dir: Option<&Path>,
) -> Result<ImportSessionRead, SourceDbReaderError> {
    let mut retained_rows = 0_usize;
    let drives = read_open_drives(client, selected_car_id, limits, &mut retained_rows).await?;
    let processes =
        read_open_charging_processes(client, selected_car_id, limits, &mut retained_rows).await?;
    let states = read_open_states(client, selected_car_id, limits, &mut retained_rows).await?;
    let (watermarks, clock) =
        read_source_watermarks(client, selected_car_id, source_reply_deadline(limits)).await?;
    // Source database can leave stale open rows behind after interrupted sessions.
    // Keep those rows in the immutable history capture, but do not guess which
    // of several drives or charges is live, and do not take a single one for
    // live once the recorder went on without it. State rows are different: the
    // newest row is the current state, even if predecessors were not closed.
    let drive = unique_open_parent(drives).filter(|drive| {
        watermarks.drives.max_id == Some(drive.id) && clock.may_be_live(drive.start_date_ms)
    });
    let charge = unique_open_parent(processes).filter(|process| {
        watermarks.charging_processes.max_id == Some(process.id)
            && clock.may_be_live(process.start_date_ms)
    });
    let state = states.into_iter().max_by_key(|state| state.id);
    let mut active = 0;
    let drive_positions = if let Some(drive) = &drive {
        read_open_position_branch(
            client,
            selected_car_id,
            OpenPositionBranch::ActiveDrive(drive.id),
            limits,
            &mut retained_rows,
            &mut active,
        )
        .await?
    } else {
        Vec::new()
    };
    let (standalone_positions, standalone) = if let Some(dir) = imports_dir {
        read_standalone_history(
            client,
            selected_car_id,
            limits,
            &mut retained_rows,
            active,
            dir,
        )
        .await?
    } else {
        (
            read_open_position_branch(
                client,
                selected_car_id,
                OpenPositionBranch::Standalone,
                limits,
                &mut retained_rows,
                &mut active,
            )
            .await?,
            None,
        )
    };
    let charge_samples = if charge.is_some() {
        read_open_charges(client, selected_car_id, limits, &mut retained_rows).await?
    } else {
        Vec::new()
    };
    let result = SourceDbOpenSession {
        car_id: i64::from(selected_car_id),
        drive,
        drive_positions,
        charge,
        charge_samples,
        state,
        standalone_positions,
        watermarks,
    };
    result
        .validate()
        .map_err(SourceDbReaderError::OpenSessionProjection)?;
    Ok(ImportSessionRead {
        session: result,
        standalone,
    })
}

fn unique_open_parent<T>(mut rows: Vec<T>) -> Option<T> {
    if rows.len() == 1 { rows.pop() } else { None }
}

fn open_rows_sql(table: SourceTable, predicate: &str) -> String {
    let sql = projection(table).sql;
    sql.replacen(
        "WHERE \"source\".\"id\" > $1",
        &format!("WHERE {predicate} AND \"source\".\"id\" > $1"),
        1,
    )
}

async fn read_open_drives(
    client: &Client,
    selected_car_id: i16,
    limits: SourceDbReadLimits,
    retained_rows: &mut usize,
) -> Result<Vec<SourceDbDrive>, SourceDbReaderError> {
    read_open_rows(
        client,
        SourceTable::Drives,
        "\"source\".\"end_date\" IS NULL",
        selected_car_id,
        limits,
        retained_rows,
        decode_drive,
    )
    .await
}

/// A direct import already projects these rows into history. Stage large
/// sets for the local read model and settled cutover instead of treating
/// them as current activity. Small sessions retain the existing seed shape.
async fn read_standalone_history(
    client: &Client,
    selected_car_id: i16,
    limits: SourceDbReadLimits,
    retained_rows: &mut usize,
    active_positions: usize,
    imports_dir: &Path,
) -> Result<
    (
        Vec<SourceDbPosition>,
        Option<crate::source_db_stage::OwnedSourceDbStage>,
    ),
    SourceDbReaderError,
> {
    use crate::source_db_stage::OwnedSourceDbStage;
    let template = open_position_projection_template(OpenPositionBranch::Standalone);
    let page_size = limits.page_size.clamp(1, 4096) as usize;
    let mut after = 0_i32;
    let mut stage: Option<OwnedSourceDbStage> = None;
    let mut latest: Option<SourceDbPosition> = None;
    loop {
        let limit = page_size.min(
            limits
                .maximum_rows
                .saturating_sub(*retained_rows)
                .saturating_add(1),
        );
        let sql = render_projection_template(&template, after, &limit.to_string(), selected_car_id);
        let mut rows = open_bounded_copy(
            client,
            &format!("COPY ({sql}) TO STDOUT WITH (FORMAT BINARY)"),
            position_copy_types(),
            "positions",
            limits.page_budget(),
        )
        .await?;
        let mut page = SourceDbOpenSession {
            car_id: i64::from(selected_car_id),
            ..Default::default()
        };
        let mut count = 0_usize;
        while let Some(row) = rows.next_row().await? {
            retain_row(retained_rows, limits.maximum_rows)?;
            count += 1;
            let position = decode_binary_position(&row)?;
            let id = i32::try_from(position.id)
                .ok()
                .filter(|id| *id > after)
                .ok_or(SourceDbReaderError::NonProgressingPage { table: "positions" })?;
            after = id;
            if position.has_usable_coordinate() {
                page.standalone_positions.push(position);
            }
        }
        page.validate()
            .map_err(SourceDbReaderError::OpenSessionProjection)?;
        if stage.is_none()
            && count < limit
            && count <= MAX_MATERIALIZED_OPEN_POSITIONS.saturating_sub(active_positions)
        {
            return Ok((page.standalone_positions, None));
        }
        // The seed's last_observed_at_ms includes parked observations.
        // Keep that anchor by measurement time, even if a lower source ID
        // arrived later. A full active drive retains its entire allowance.
        let key = |row: &SourceDbPosition| (row.date_ms, row.id);
        if active_positions < MAX_MATERIALIZED_OPEN_POSITIONS
            && let Some(newest) = page.standalone_positions.iter().max_by_key(|row| key(row))
            && latest.as_ref().is_none_or(|old| key(newest) > key(old))
        {
            latest = Some(newest.clone());
        }
        let archive = match &mut stage {
            Some(archive) => archive,
            None => stage.insert(OwnedSourceDbStage::new(SourceDbStage::create(
                imports_dir,
                SourceDbStageLimits {
                    max_rows: limits.maximum_rows as u64,
                    max_stage_bytes: limits.maximum_stage_bytes,
                    minimum_free_bytes: limits.minimum_free_bytes,
                },
            )?)),
        };
        archive.stage_mut().insert_page(
            SourceDbStageTable::Positions,
            page.standalone_positions
                .into_iter()
                .map(|position| (position.id, position)),
        )?;
        if count < limit {
            archive.stage_mut().seal()?;
            return Ok((latest.into_iter().collect(), stage));
        }
    }
}

async fn read_open_position_branch(
    client: &Client,
    selected_car_id: i16,
    branch: OpenPositionBranch,
    limits: SourceDbReadLimits,
    retained_rows: &mut usize,
    materialized_positions: &mut usize,
) -> Result<Vec<SourceDbPosition>, SourceDbReaderError> {
    let remaining_open = MAX_MATERIALIZED_OPEN_POSITIONS.saturating_sub(*materialized_positions);
    let remaining_rows = limits.maximum_rows.saturating_sub(*retained_rows);
    let allowed = remaining_open.min(remaining_rows);
    let query_limit = i64::try_from(allowed.saturating_add(1)).unwrap_or(i64::MAX);
    let mut rows = open_bounded_copy(
        client,
        &open_position_branch_copy_sql(selected_car_id, branch, query_limit),
        position_copy_types(),
        "positions",
        limits.copy_budget(),
    )
    .await?;
    let mut positions = Vec::new();
    while let Some(row) = rows.next_row().await? {
        if *materialized_positions >= MAX_MATERIALIZED_OPEN_POSITIONS {
            return Err(SourceDbReaderError::MaterializedOpenPositionLimitExceeded {
                maximum: MAX_MATERIALIZED_OPEN_POSITIONS,
            });
        }
        retain_row(retained_rows, limits.maximum_rows)?;
        *materialized_positions += 1;
        let position = decode_binary_position(&row)?;
        if position.has_usable_coordinate() {
            positions.push(position);
        }
    }
    Ok(positions)
}

async fn read_open_charging_processes(
    client: &Client,
    selected_car_id: i16,
    limits: SourceDbReadLimits,
    retained_rows: &mut usize,
) -> Result<Vec<SourceDbChargingProcess>, SourceDbReaderError> {
    read_open_rows(
        client,
        SourceTable::ChargingProcesses,
        "\"source\".\"end_date\" IS NULL",
        selected_car_id,
        limits,
        retained_rows,
        decode_charging_process,
    )
    .await
}

async fn read_open_charges(
    client: &Client,
    selected_car_id: i16,
    limits: SourceDbReadLimits,
    retained_rows: &mut usize,
) -> Result<Vec<SourceDbCharge>, SourceDbReaderError> {
    read_open_rows(
        client,
        SourceTable::Charges,
        "\"process\".\"end_date\" IS NULL",
        selected_car_id,
        limits,
        retained_rows,
        decode_charge,
    )
    .await
}

async fn read_open_states(
    client: &Client,
    selected_car_id: i16,
    limits: SourceDbReadLimits,
    retained_rows: &mut usize,
) -> Result<Vec<SourceDbState>, SourceDbReaderError> {
    read_open_rows(
        client,
        SourceTable::States,
        "\"source\".\"end_date\" IS NULL",
        selected_car_id,
        limits,
        retained_rows,
        decode_state,
    )
    .await
}

async fn read_open_rows<T, F>(
    client: &Client,
    table: SourceTable,
    predicate: &str,
    selected_car_id: i16,
    limits: SourceDbReadLimits,
    retained_rows: &mut usize,
    decode: F,
) -> Result<Vec<T>, SourceDbReaderError>
where
    F: Fn(&Row) -> Result<T, SourceDbReaderError>,
{
    let sql = open_rows_sql(table, predicate);
    let page_size = i64::from(limits.page_size);
    let mut last_id = 0_i32;
    let mut result = Vec::new();
    loop {
        let page = query_bounded(
            client,
            &sql,
            &[&last_id, &page_size, &selected_car_id],
            table.name(),
            limits.page_budget(),
        )
        .await?;
        let page_len = page.len();
        for row in page {
            let id = required_i32(&row, table.name(), "id")?;
            if id <= last_id {
                return Err(SourceDbReaderError::NonProgressingPage {
                    table: table.name(),
                });
            }
            last_id = id;
            retain_row(retained_rows, limits.maximum_rows)?;
            result.push(decode(&row)?);
        }
        if page_len < limits.page_size as usize {
            return Ok(result);
        }
    }
}

async fn read_source_watermarks(
    client: &Client,
    selected_car_id: i16,
    reply_deadline: Duration,
) -> Result<(SourceDbWatermarks, SourceClock), SourceDbReaderError> {
    let mut clock = SourceClock::default();
    let watermarks = SourceDbWatermarks {
        drives: read_session_watermark(
            &mut clock,
            client,
            "drives",
            "SELECT MAX(\"id\") AS \"max_id\", MAX(\"start_date\") AS \"max_start\", MAX(\"end_date\") AS \"max_end\" FROM \"public\".\"drives\" WHERE \"car_id\" = $1",
            selected_car_id,
            reply_deadline,
        )
        .await?,
        positions: read_date_watermark(
            client,
            "positions",
            "SELECT MAX(\"id\") AS \"max_id\", MAX(\"date\") AS \"max_timestamp\" FROM \"public\".\"positions\" WHERE \"car_id\" = $1",
            selected_car_id,
            reply_deadline,
        )
        .await?,
        charging_processes: read_session_watermark(
            &mut clock,
            client,
            "charging_processes",
            "SELECT MAX(\"id\") AS \"max_id\", MAX(\"start_date\") AS \"max_start\", MAX(\"end_date\") AS \"max_end\" FROM \"public\".\"charging_processes\" WHERE \"car_id\" = $1",
            selected_car_id,
            reply_deadline,
        )
        .await?,
        charges: read_date_watermark(
            client,
            "charges",
            "SELECT MAX(\"charge\".\"id\") AS \"max_id\", MAX(\"charge\".\"date\") AS \"max_timestamp\" FROM \"public\".\"charges\" AS \"charge\" JOIN \"public\".\"charging_processes\" AS \"process\" ON \"process\".\"id\" = \"charge\".\"charging_process_id\" WHERE \"process\".\"car_id\" = $1",
            selected_car_id,
            reply_deadline,
        )
        .await?,
        states: read_interval_watermark(
            client,
            "states",
            "SELECT MAX(\"id\") AS \"max_id\", MAX(\"start_date\") AS \"max_start\", MAX(\"end_date\") AS \"max_end\" FROM \"public\".\"states\" WHERE \"car_id\" = $1",
            selected_car_id,
            reply_deadline,
        )
        .await?
        .0,
        updates: read_interval_watermark(
            client,
            "updates",
            "SELECT MAX(\"id\") AS \"max_id\", MAX(\"start_date\") AS \"max_start\", MAX(\"end_date\") AS \"max_end\" FROM \"public\".\"updates\" WHERE \"car_id\" = $1",
            selected_car_id,
            reply_deadline,
        )
        .await?
        .0,
    };
    for newest in [&watermarks.states, &watermarks.updates] {
        if let Some(at_ms) = newest.max_timestamp_ms {
            clock.observe_span(at_ms, None);
        }
    }
    Ok((watermarks, clock))
}

/// The watermark of drives or charging processes, whose latest start and end
/// also say whether an open session can still be running.
async fn read_session_watermark(
    clock: &mut SourceClock,
    client: &Client,
    table: &'static str,
    sql: &'static str,
    selected_car_id: i16,
    reply_deadline: Duration,
) -> Result<SourceDbWatermark, SourceDbReaderError> {
    let (watermark, latest_start_ms) =
        read_interval_watermark(client, table, sql, selected_car_id, reply_deadline).await?;
    if let Some(start_ms) = latest_start_ms {
        clock.observe_session(start_ms, watermark.max_timestamp_ms);
    }
    Ok(watermark)
}

/// The watermark of one interval table and its latest start.
async fn read_interval_watermark(
    client: &Client,
    table: &'static str,
    sql: &'static str,
    selected_car_id: i16,
    reply_deadline: Duration,
) -> Result<(SourceDbWatermark, Option<i64>), SourceDbReaderError> {
    let row =
        within_source_reply_deadline(reply_deadline, client.query_one(sql, &[&selected_car_id]))
            .await?;
    let max_id = row
        .try_get::<_, Option<i32>>("max_id")
        .map_err(|source| cell(table, "id", source))?
        .map(i64::from);
    let start = row
        .try_get::<_, Option<PrimitiveDateTime>>("max_start")
        .map_err(|source| cell(table, "start_date", source))?
        .map(|value| timestamp_ms(value, table, "start_date"))
        .transpose()?;
    let end = row
        .try_get::<_, Option<PrimitiveDateTime>>("max_end")
        .map_err(|source| cell(table, "end_date", source))?
        .map(|value| timestamp_ms(value, table, "end_date"))
        .transpose()?;
    let watermark = SourceDbWatermark {
        max_id,
        max_timestamp_ms: match (start, end) {
            (Some(start), Some(end)) => Some(start.max(end)),
            (Some(start), None) => Some(start),
            (None, Some(end)) => Some(end),
            (None, None) => None,
        },
    };
    Ok((watermark, start))
}

async fn read_date_watermark(
    client: &Client,
    table: &'static str,
    sql: &'static str,
    selected_car_id: i16,
    reply_deadline: Duration,
) -> Result<SourceDbWatermark, SourceDbReaderError> {
    let row =
        within_source_reply_deadline(reply_deadline, client.query_one(sql, &[&selected_car_id]))
            .await?;
    let max_id = row
        .try_get::<_, Option<i32>>("max_id")
        .map_err(|source| cell(table, "id", source))?
        .map(i64::from);
    let timestamp = row
        .try_get::<_, Option<PrimitiveDateTime>>("max_timestamp")
        .map_err(|source| cell(table, "date", source))?
        .map(|value| timestamp_ms(value, table, "date"))
        .transpose()?;
    Ok(SourceDbWatermark {
        max_id,
        max_timestamp_ms: timestamp,
    })
}
