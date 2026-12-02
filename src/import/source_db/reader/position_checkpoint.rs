// SPDX-License-Identifier: AGPL-3.0-only

// Dense positions dominate the source transfer. A range contains no more
// than 256 primary keys, independent of the size of the selected history.
// Digests include older IDs and rows whose fields changed without a new ID.
const POSITION_CHECKPOINT_VERSION: u16 = 1;
const POSITION_CHECKPOINT_WIDTH: i32 = 256;
const MAX_POSITION_CHECKPOINT_RANGES: usize = 131_072;
const MAX_POSITION_CHECKPOINT_BYTES: usize = 16 * 1024 * 1024;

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
    selected_car_id: i16,
    limits: SourceDbReadLimits,
) -> Result<SourceDbPositionCheckpoint, SourceDbReaderError> {
    const TABLE: &str = "position_checkpoint";
    let max_ranges = MAX_POSITION_CHECKPOINT_RANGES.min(limits.maximum_rows);
    let lookahead = i64::try_from(max_ranges + 1).expect("bounded range inventory");
    let rows = query_bounded(
        lease.client(),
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
