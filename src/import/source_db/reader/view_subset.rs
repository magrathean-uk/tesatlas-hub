// SPDX-License-Identifier: AGPL-3.0-only

// The incremental history view (H6 P2) reads only the charge samples of the
// charging processes a source change affects, in both forms a full import
// reads them: the binary compatibility row whose session facts the charge
// projection folds, and the physical row the public read model stores.

fn process_id_list(process_ids: &[i32]) -> String {
    process_ids.iter().map(ToString::to_string).collect::<Vec<_>>().join(",")
}

/// A binary `COPY` of the canonical charges projection restricted to the
/// given validated `int4` charging process IDs, in source ID order.
pub(crate) fn charges_of_processes_binary_copy_sql(selected_car_id: i16, process_ids: &[i32]) -> String {
    debug_assert!(!process_ids.is_empty());
    let charges = render_streaming_projection_query(SourceTable::Charges, selected_car_id);
    const ORDERING: &str = "ORDER BY \"source\".\"id\" ASC";
    let (before_ordering, after_ordering) = charges
        .split_once(ORDERING)
        .expect("reviewed charges projection must retain its fixed ordering");
    assert!(
        !after_ordering.contains(ORDERING),
        "reviewed charges projection must contain one fixed ordering"
    );
    let query = format!(
        "{before_ordering}  AND \"source\".\"charging_process_id\" = ANY(ARRAY[{ids}]::int4[])\n\
         {ORDERING}{after_ordering}",
        ids = process_id_list(process_ids),
    );
    format!("COPY ({query}) TO STDOUT WITH (FORMAT BINARY)")
}

fn physical_charges_of_processes_sql() -> String {
    const CAR: &str = "AND process.car_id = $3";
    assert_eq!(CHARGES_V2_2_SQL.matches(CAR).count(), 1, "one car predicate in the physical charges query");
    CHARGES_V2_2_SQL.replacen(CAR, "AND process.car_id = $3\n  AND source.charging_process_id = ANY($4::int4[])", 1)
}

/// The compatibility rows of every charge sample of the given processes.
pub(crate) async fn read_charges_of_processes(
    client: &Client,
    selected_car_id: i16,
    process_ids: &[i32],
    limits: SourceDbReadLimits,
    retained_rows: &mut usize,
) -> Result<Vec<SourceDbCharge>, SourceDbReaderError> {
    if process_ids.is_empty() {
        return Ok(Vec::new());
    }
    let mut rows = open_bounded_copy(
        client,
        &charges_of_processes_binary_copy_sql(selected_car_id, process_ids),
        charge_copy_types(),
        "charges",
        limits.copy_budget(),
    )
    .await?;
    let mut samples = Vec::new();
    while let Some(row) = rows.next_row().await? {
        retain_row(retained_rows, limits.maximum_rows)?;
        samples.push(decode_binary_charge(&row)?);
    }
    Ok(samples)
}

/// The physical rows of every charge sample of the given processes, paged
/// by source ID.
pub(crate) async fn read_physical_charges_of_processes(
    client: &Client,
    selected_car_id: i16,
    process_ids: &[i32],
    limits: SourceDbReadLimits,
    retained_rows: &mut usize,
) -> Result<Vec<SourceDbChargePhysicalV2_2>, SourceDbReaderError> {
    if process_ids.is_empty() {
        return Ok(Vec::new());
    }
    let sql = physical_charges_of_processes_sql();
    let page_size = i64::from(limits.page_size);
    let ids = process_ids.to_vec();
    let mut last_id = None::<i32>;
    let mut samples = Vec::new();
    loop {
        let rows = query_bounded(
            client,
            &sql,
            &[&last_id, &page_size, &selected_car_id, &ids],
            "charges",
            limits.page_budget(),
        )
        .await?;
        let page_len = rows.len();
        for row in rows {
            let id = required_i32(&row, "charges", "id")?;
            last_id = advance_signed_v2_2_cursor(last_id, id, "charges")?;
            require_positive_physical_id("charges", i64::from(id))?;
            retain_row(retained_rows, limits.maximum_rows)?;
            samples.push(decode_charge_v2_2(&row)?);
        }
        if page_len < limits.page_size as usize {
            return Ok(samples);
        }
    }
}

#[cfg(test)]
#[test]
fn charge_sample_reads_of_processes_keep_the_reviewed_projection_and_filter_by_process() {
    let copy = charges_of_processes_binary_copy_sql(101, &[1201, 1202]);
    assert!(copy.starts_with("COPY (") && copy.ends_with("TO STDOUT WITH (FORMAT BINARY)"), "{copy}");
    assert!(copy.contains("\"process\".\"car_id\" = 101"), "{copy}");
    assert!(copy.contains("\"source\".\"charging_process_id\" = ANY(ARRAY[1201,1202]::int4[])"), "{copy}");
    assert!(copy.find("ANY(ARRAY").unwrap() < copy.find("ORDER BY").unwrap(), "{copy}");
    let physical = physical_charges_of_processes_sql();
    assert!(physical.contains("AND source.charging_process_id = ANY($4::int4[])"), "{physical}");
    assert!(physical.contains("AND process.car_id = $3"), "{physical}");
    assert!(physical.contains("ORDER BY source.id ASC"), "{physical}");
}
