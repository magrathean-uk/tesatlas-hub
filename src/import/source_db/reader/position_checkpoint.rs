// SPDX-License-Identifier: AGPL-3.0-only

// Dense positions dominate the source transfer. A range contains no more
// than 256 primary keys, independent of the size of the selected history.
// Digests include older IDs and rows whose fields changed without a new ID.
const POSITION_CHECKPOINT_VERSION: u16 = 1;
const POSITION_CHECKPOINT_WIDTH: i32 = 256;
const MAX_POSITION_CHECKPOINT_RANGES: usize = 131_072;
const MAX_POSITION_CHECKPOINT_BYTES: usize = 16 * 1024 * 1024;
const MAX_CHANGED_POSITION_RANGES: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct SourceDbPositionCheckpoint {
    version: u16,
    ranges: Vec<SourceDbPositionRange>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct SourceDbPositionRange {
    first_id: i32,
    count: u16,
    digest: crate::protocol::Sha256Digest,
}

/// The verified raw archive for the exact predecessor named by the census.
pub(crate) struct HistoryPositionReuse {
    pub(crate) checkpoint: SourceDbPositionCheckpoint,
    pub(crate) stage: crate::source_db_stage::OwnedSourceDbStage,
    pub(crate) _scratch: tempfile::TempDir,
}

impl SourceDbPositionCheckpoint {
    fn has_range(&self, wanted: &SourceDbPositionRange) -> bool {
        self.ranges
            .binary_search_by_key(&wanted.first_id, |range| range.first_id)
            .is_ok_and(|index| &self.ranges[index] == wanted)
    }

    fn bounded_change_count(&self, prior: &Self) -> Option<usize> {
        if self.version != POSITION_CHECKPOINT_VERSION || prior.version != self.version {
            return None;
        }
        let mut changed = 0;
        for _ in self.ranges.iter().filter(|range| !prior.has_range(range)) {
            changed += 1;
            if changed > MAX_CHANGED_POSITION_RANGES {
                return None;
            }
        }
        Some(changed)
    }
}

async fn capture_checkpoint_positions(
    client: &Client,
    selected_car_id: i16,
    limits: SourceDbReadLimits,
    retained_rows: &mut usize,
    stage: &mut SourceDbStage,
    current: &SourceDbPositionCheckpoint,
    prior: &mut HistoryPositionReuse,
) -> Result<(), SourceDbReaderError> {
    let Some(changed_ranges) = current.bounded_change_count(&prior.checkpoint) else {
        return capture_physical_position_pages(client, selected_car_id, limits, retained_rows, stage).await;
    };
    let prior_stage = prior.stage.stage_mut();
    let mut raw_rows = 0;
    for range in &current.ranges {
        let last_id = range.first_id + POSITION_CHECKPOINT_WIDTH - 1;
        let positions = if prior.checkpoint.has_range(range) {
            prior_stage
                .page::<SourceDbPositionPhysicalV2_2>(
                    SourceDbStageTable::Positions,
                    (i64::from(range.first_id) - 1).max(0),
                    u32::from(range.count),
                )?
                .rows
                .into_iter()
                .map(|row| (row.source_id, row.value))
                .collect::<Vec<_>>()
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
            || positions.iter().any(|(id, row)| {
                *id != i64::from(row.id) || row.id <= 0 || row.car_id != selected_car_id
                    || !(range.first_id..=last_id).contains(&row.id)
            })
        {
            return Err(SourceDbReaderError::NonProgressingPage { table: "positions" });
        }
        for _ in &positions {
            retain_row(retained_rows, limits.maximum_rows)?;
        }
        stage.insert_page_parallel(SourceDbStageTable::Positions, positions)?;
    }
    tracing::info!(changed_ranges, raw_rows, "completed bounded source positions transfer");
    Ok(())
}

fn source_db_position_checkpoint_sql() -> String {
    let columns = crate::source_db_schema::pinned_source_column_names(SourceTable::Positions)
        .map(|column| format!("position.\"{column}\""))
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "SELECT position.id / {POSITION_CHECKPOINT_WIDTH} * {POSITION_CHECKPOINT_WIDTH} AS first_id,
                count(*)::integer AS row_count,
                min(position.id) AS minimum_id,
                pg_catalog.sha256(pg_catalog.convert_to(pg_catalog.string_agg(
                    pg_catalog.encode(pg_catalog.sha256(
                        pg_catalog.record_send(ROW({columns}))
                    ), 'hex'), '' ORDER BY position.id
                ), 'UTF8')) AS digest
           FROM public.positions AS position
          WHERE position.car_id = $1
          GROUP BY 1
          ORDER BY 1
          LIMIT $2"
    )
}

pub(crate) async fn read_source_db_position_checkpoint(
    lease: &ExportedSnapshotLease,
    source: &ReadOnlySource,
    password: &SourceDbPassword,
    selected_car_id: i16,
    limits: SourceDbReadLimits,
) -> Result<SourceDbPositionCheckpoint, SourceDbReaderError> {
    // A capped optional probe must not abort the owner's exported transaction.
    let lane = open_snapshot_capture_lane(source, password, lease.snapshot_id(), limits).await?;
    let result = async {
        lane.client().batch_execute("SET LOCAL statement_timeout = '30s'").await?;
        read_position_ranges(lane.client(), selected_car_id, limits).await
    }
    .await;
    let closed = lane.finish().await;
    match (result, closed) {
        (Ok(checkpoint), Ok(())) => Ok(checkpoint),
        (Err(error), _) | (_, Err(error)) => Err(error),
    }
}

async fn read_position_ranges(
    client: &Client,
    selected_car_id: i16,
    limits: SourceDbReadLimits,
) -> Result<SourceDbPositionCheckpoint, SourceDbReaderError> {
    const TABLE: &str = "position_checkpoint";
    let max_ranges = MAX_POSITION_CHECKPOINT_RANGES.min(limits.maximum_rows);
    let lookahead = i64::try_from(max_ranges + 1).expect("bounded range inventory");
    let rows = query_bounded(
        client,
        &source_db_position_checkpoint_sql(),
        &[&selected_car_id, &lookahead],
        TABLE,
        SourceReadBudget::new(max_ranges, MAX_POSITION_CHECKPOINT_BYTES)
            .with_reply_deadline(source_reply_deadline(limits).min(Duration::from_secs(30))),
    )
    .await?;

    let mut ranges = Vec::with_capacity(rows.len());
    let mut previous = None;
    for row in rows {
        let first_id = required_i32(&row, TABLE, "first_id")?;
        let minimum_id = required_i32(&row, TABLE, "minimum_id")?;
        let count = required_i32(&row, TABLE, "row_count")?;
        let digest: &[u8] = row.try_get("digest")?;
        if minimum_id <= 0
            || first_id < 0
            || first_id % POSITION_CHECKPOINT_WIDTH != 0
            || previous.is_some_and(|previous| first_id <= previous)
            || !(1..=POSITION_CHECKPOINT_WIDTH).contains(&count)
            || digest.len() != 32
        {
            return Err(SourceDbReaderError::NonProgressingPage { table: TABLE });
        }
        previous = Some(first_id);
        ranges.push(SourceDbPositionRange {
            first_id,
            count: u16::try_from(count).expect("validated range width"),
            digest: crate::protocol::Sha256Digest::from_bytes(
                digest.try_into().expect("validated SHA-256 length"),
            ),
        });
    }
    Ok(SourceDbPositionCheckpoint {
        version: POSITION_CHECKPOINT_VERSION,
        ranges,
    })
}
