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

/// Candidate predecessor metadata. Verify source admission before decoding the archive.
pub(crate) struct HistoryPositionArchive {
    pub(crate) checkpoint: SourceDbPositionCheckpoint,
    pub(crate) open: Box<dyn FnOnce(SourceDbPositionCheckpoint) -> Option<HistoryPositionReuse> + Send>,
}

impl SourceDbPositionCheckpoint {
    fn has_range(&self, wanted: &SourceDbPositionRange) -> bool {
        self.ranges
            .binary_search_by_key(&wanted.first_id, |range| range.first_id)
            .is_ok_and(|index| &self.ranges[index] == wanted)
    }

    pub(crate) fn bounded_change_count(&self, prior: &Self) -> Option<usize> {
        if self.version != POSITION_CHECKPOINT_VERSION || prior.version != self.version {
            return None;
        }
        let changed = self.ranges.iter().filter(|range| !prior.has_range(range));
        let removed = prior.ranges.iter().filter(|range| {
            self.ranges
                .binary_search_by_key(&range.first_id, |current| current.first_id)
                .is_err()
        });
        let count = changed.chain(removed).take(MAX_CHANGED_POSITION_RANGES + 1).count();
        (count <= MAX_CHANGED_POSITION_RANGES).then_some(count)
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
    let page_size = usize::try_from(limits.page_size).expect("validated source page size");
    let mut pending = Vec::with_capacity(page_size);
    let mut raw_rows = 0;
    for range in &current.ranges {
        let last_id = range.first_id + (POSITION_CHECKPOINT_WIDTH - 1);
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
        for position in positions {
            retain_row(retained_rows, limits.maximum_rows)?;
            pending.push(position);
            if pending.len() == page_size {
                stage.insert_page_parallel(SourceDbStageTable::Positions, pending.drain(..))?;
            }
        }
    }
    stage.insert_page_parallel(SourceDbStageTable::Positions, pending)?;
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

/// Use the physical capture as the compatibility input with the same
/// decimal and millisecond rules as the direct binary reader.
pub(crate) fn compatibility_position_from_stage(
    row: SourceDbPositionPhysicalV2_2,
) -> Result<SourceDbPosition, SourceDbReaderError> {
    const TABLE: &str = "positions";
    const PG_EPOCH_UNIX_US: i128 = 946_684_800_000_000;
    let unix_ns = (i128::from(row.date_pg_us) + PG_EPOCH_UNIX_US) * 1_000;
    let date = time::OffsetDateTime::from_unix_timestamp_nanos(unix_ns)
        .map_err(|_| SourceDbReaderError::TimestampOutOfRange { table: TABLE, column: "date" })?;
    let date_ms = timestamp_ms(PrimitiveDateTime::new(date.date(), date.time()), TABLE, "date")?;
    let decimal = |value, scale, column| {
        match value {
            ProjectionFixedNumericV2_2::Finite(value) => Decimal::new(value, scale).to_f64(),
            ProjectionFixedNumericV2_2::NaN => None,
        }
        .ok_or(SourceDbReaderError::DecimalOutOfRange { table: TABLE, column })
    };
    let optional = |value: Option<ProjectionFixedNumericV2_2>, scale, column| {
        value.map(|value| decimal(value, scale, column)).transpose()
    };
    Ok(SourceDbPosition {
        id: i64::from(row.id),
        car_id: i64::from(row.car_id),
        drive_id: row.drive_id.map(i64::from),
        date_ms,
        latitude: decimal(row.latitude_e6, 6, "latitude")?,
        longitude: decimal(row.longitude_e6, 6, "longitude")?,
        elevation: row.elevation.map(i64::from),
        speed: row.speed.map(i64::from),
        power: row.power.map(f64::from),
        odometer: row.odometer.map(|value| f64::from_bits(value.0)),
        ideal_battery_range_km: optional(row.ideal_battery_range_km_e2, 2, "ideal_battery_range_km")?,
        est_battery_range_km: optional(row.est_battery_range_km_e2, 2, "est_battery_range_km")?,
        rated_battery_range_km: optional(row.rated_battery_range_km_e2, 2, "rated_battery_range_km")?,
        battery_level: row.battery_level.map(i64::from),
        usable_battery_level: row.usable_battery_level.map(i64::from),
        fan_status: row.fan_status.map(i64::from),
        driver_temp_setting: optional(row.driver_temp_setting_e1, 1, "driver_temp_setting")?,
        passenger_temp_setting: optional(row.passenger_temp_setting_e1, 1, "passenger_temp_setting")?,
        is_climate_on: row.is_climate_on,
        is_rear_defroster_on: row.is_rear_defroster_on,
        is_front_defroster_on: row.is_front_defroster_on,
        outside_temp: optional(row.outside_temp_e1, 1, "outside_temp")?,
        inside_temp: optional(row.inside_temp_e1, 1, "inside_temp")?,
        battery_heater: row.battery_heater,
        battery_heater_on: row.battery_heater_on,
        battery_heater_no_power: row.battery_heater_no_power,
        tpms_pressure_fl: optional(row.tpms_pressure_fl_e1, 1, "tpms_pressure_fl")?,
        tpms_pressure_fr: optional(row.tpms_pressure_fr_e1, 1, "tpms_pressure_fr")?,
        tpms_pressure_rl: optional(row.tpms_pressure_rl_e1, 1, "tpms_pressure_rl")?,
        tpms_pressure_rr: optional(row.tpms_pressure_rr_e1, 1, "tpms_pressure_rr")?,
    })
}

#[cfg(test)]
#[test]
fn position_checkpoint_budget_counts_removed_and_replaced_ranges_once() {
    fn checkpoint(count: usize) -> SourceDbPositionCheckpoint {
        SourceDbPositionCheckpoint {
            version: POSITION_CHECKPOINT_VERSION,
            ranges: (0..count)
                .map(|index| SourceDbPositionRange {
                    first_id: i32::try_from(index).unwrap() * POSITION_CHECKPOINT_WIDTH,
                    count: 1,
                    digest: crate::protocol::Sha256Digest::from_bytes([0; 32]),
                })
                .collect(),
        }
    }
    let prior = checkpoint(MAX_CHANGED_POSITION_RANGES + 1);
    assert_eq!(checkpoint(0).bounded_change_count(&prior), None);
    let mut one_replacement = prior.clone();
    one_replacement.ranges[10].digest = crate::protocol::Sha256Digest::from_bytes([1; 32]);
    assert_eq!(one_replacement.bounded_change_count(&prior), Some(1));
    assert_eq!(checkpoint(1).bounded_change_count(&prior), Some(MAX_CHANGED_POSITION_RANGES));
    assert_eq!(prior.bounded_change_count(&prior), Some(0));
}

#[cfg(test)]
#[test]
fn compatibility_position_from_stage_preserves_numeric_and_time_decoding() {
    let physical: SourceDbPositionPhysicalV2_2 = serde_json::from_value(serde_json::json!({
        "id": 1,
        "car_id": 101,
        "date_pg_us": -946_684_800_001_999_i64,
        "latitude_e6": {"Finite": -38012345},
        "longitude_e6": {"Finite": 15003001},
        "ideal_battery_range_km_e2": {"Finite": 27550},
        "outside_temp_e1": {"Finite": -17},
        "odometer": (-0.0_f64).to_bits()
    }))
    .expect("synthetic physical position");
    let row = compatibility_position_from_stage(physical.clone()).expect("compatibility position");
    assert_eq!(row.date_ms, -1);
    assert_eq!(row.latitude.to_bits(), (-38.012345_f64).to_bits());
    assert_eq!(row.longitude.to_bits(), 15.003001_f64.to_bits());
    assert_eq!(row.ideal_battery_range_km, Some(275.50));
    assert_eq!(row.outside_temp, Some(-1.7));
    assert_eq!(row.odometer.map(f64::to_bits), Some((-0.0_f64).to_bits()));
    assert_eq!(row.drive_id, None);

    let mut non_numeric = physical;
    non_numeric.latitude_e6 = ProjectionFixedNumericV2_2::NaN;
    assert!(matches!(
        compatibility_position_from_stage(non_numeric),
        Err(SourceDbReaderError::DecimalOutOfRange { column: "latitude", .. }),
    ));
}
