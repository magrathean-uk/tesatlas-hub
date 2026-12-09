// SPDX-License-Identifier: AGPL-3.0-only

// The positions of closed drives, for the live overlay. A drive the overlay
// publishes carries every one of its positions in the same changed set, read
// here by drive ID on one short session, projected as the full capture
// projects them. The recorder is only read: one SELECT-only COPY per batch of
// drives.

/// Drives read in one `COPY`.
const LIVE_ROUTE_DRIVES_PER_QUERY: usize = 16;

/// Why the positions of the named drives could not be read.
#[derive(Debug, Error)]
pub enum LiveRouteError {
    #[error("the recorder could not be read: {0}")]
    Reader(#[from] SourceDbReaderError),
    #[error("a position did not project: {0}")]
    Projection(#[from] SourceDbProjectionError),
    #[error("a drive ID is outside the recorder's ID range")]
    InvalidDriveId,
    #[error("the drives hold more than {0} positions")]
    TooLarge(usize),
}

fn live_drive_positions_binary_copy_sql(selected_car_id: i16, drive_ids: &[i32]) -> String {
    debug_assert!(!drive_ids.is_empty());
    let ids = drive_ids.iter().map(ToString::to_string).collect::<Vec<_>>().join(",");
    let positions = render_streaming_projection_query(SourceTable::Positions, selected_car_id);
    const ORDERING: &str = "ORDER BY \"source\".\"id\" ASC";
    let (before_ordering, after_ordering) = positions
        .split_once(ORDERING)
        .expect("reviewed positions projection must retain its fixed ordering");
    format!(
        "COPY ({before_ordering}  AND \"source\".\"drive_id\" = ANY(ARRAY[{ids}]::int4[])\n\
         {ORDERING}{after_ordering}) TO STDOUT WITH (FORMAT BINARY)"
    )
}

/// Every position of each of `drive_ids` (closed drives of the selected car),
/// projected, one entry per drive (empty when it has none). Read on one
/// session of its own; `maximum_positions` bounds the total.
pub async fn read_live_drive_routes(
    source: &ReadOnlySource,
    password: &SourceDbPassword,
    selected_car_id: i64,
    drive_ids: &[i64],
    limits: SourceDbReadLimits,
    maximum_positions: usize,
) -> Result<std::collections::BTreeMap<i64, Vec<crate::hub_pack::ProjectionPosition>>, LiveRouteError> {
    limits.validate()?;
    let car_id = selected_source_car_id(selected_car_id)?;
    let mut routes: std::collections::BTreeMap<i64, Vec<crate::hub_pack::ProjectionPosition>> =
        drive_ids.iter().map(|id| (*id, Vec::new())).collect();
    if drive_ids.is_empty() {
        return Ok(routes);
    }
    let ids = drive_ids
        .iter()
        .map(|id| i32::try_from(*id).map_err(|_| LiveRouteError::InvalidDriveId))
        .collect::<Result<Vec<_>, _>>()?;
    let (client, connection_task) = connect_source(source, password, limits).await?;
    let session = SourceDbSnapshotSession::new(client, connection_task);
    let result = async {
        let deadline = source_reply_deadline(limits);
        within_source_reply_deadline(limits.connect_timeout, session.client().batch_execute(source.session_sql()[0])).await?;
        within_source_reply_deadline(
            limits.connect_timeout,
            session.client().batch_execute("SET jit = off; SET TIME ZONE 'UTC'; SET statement_timeout = '30s'"),
        )
        .await?;
        let mut total = 0_usize;
        for batch in ids.chunks(LIVE_ROUTE_DRIVES_PER_QUERY) {
            let sql = live_drive_positions_binary_copy_sql(car_id, batch);
            let mut rows = within_source_reply_deadline(
                deadline,
                open_bounded_copy(
                    session.client(),
                    &sql,
                    position_copy_types(),
                    "positions",
                    SourceReadBudget::new(usize::MAX, usize::MAX),
                ),
            )
            .await?;
            while let Some(row) = within_source_reply_deadline(deadline, rows.next_row()).await? {
                let position = decode_binary_position(&row)?;
                total += 1;
                if total > maximum_positions {
                    return Err(LiveRouteError::TooLarge(maximum_positions));
                }
                let Some(drive_id) = position.drive_id else { continue };
                let Some(route) = routes.get_mut(&drive_id) else { continue };
                if let Some(projected) = crate::source_db_projection::project_position(&position, selected_car_id, true)? {
                    route.push(projected);
                }
            }
        }
        Ok(())
    }
    .await;
    let _ = session.finish().await;
    result.map(|()| routes)
}
