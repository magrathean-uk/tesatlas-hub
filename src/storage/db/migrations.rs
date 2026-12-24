// SPDX-License-Identifier: AGPL-3.0-only

fn migrate(connection: &Connection) -> Result<(), StoreError> {
    admit_writable_catalogue(connection)?;
    let credential_fresh = schema_version(connection)? == 0;
    // A floor or credential-format store (v78 or v79) passes the v80 guard
    // before the credential rung changes it, its v79 column repair included,
    // so a store v80 refuses is left exactly as it was (M03-T18). The guard
    // inside the v80 transaction stays.
    if (MIN_STORE_VERSION..=CREDENTIAL_FORMAT_SCHEMA_VERSION).contains(&schema_version(connection)?) {
        refuse_pre_seam_collected_rows(connection)?;
    }
    if schema_version(connection)? == 0 {
        let transaction = Transaction::new_unchecked(connection, TransactionBehavior::Immediate)
            .map_err(StoreError::Migrate)?;
        admit_writable_catalogue(&transaction)?;
        if schema_version(&transaction)? == 0 {
            transaction
                .execute_batch(
                    include_str!("schema_floor.sql")
                        .split_once("-- C10 credential schema")
                        .expect("C10 marker separates the retained floor from its suffix")
                        .0,
                )
                .map_err(StoreError::Migrate)?;
            transaction
                .pragma_update(None, "application_id", APPLICATION_ID)
                .map_err(StoreError::Migrate)?;
            transaction
                .pragma_update(None, "user_version", MIN_STORE_VERSION)
                .map_err(StoreError::Migrate)?;
        }
        transaction.commit().map_err(StoreError::Migrate)?;
    }
    credential_schema_rung(connection, credential_fresh)?;
    seam_schema_rung(connection)?;
    import_state_compaction_rung(connection)?;
    collector_retry_schema_rung(connection)?;
    drive_repair_schema_rung(connection)?;
    charge_continuity_schema_rung(connection)?;
    owner_charge_cost_schema_rung(connection)?;
    let version = schema_version(connection)?;
    if version == SCHEMA_VERSION {
        backup_pack_pins_table(connection)?;
        drive_elevation_coverage_table(connection)?;
        drive_route_positions_table(connection)?;
        device_pack_offers_table(connection)?;
        physical_v3_stable_chunks_table(connection)?;
        physical_v3_head_commitments_table(connection)?;
        narrow_empty_mutation_queue(connection)
    } else {
        Err(StoreError::UnsupportedSchema(version))
    }
}

// The queue is read in revision order with published = 0. Published rows
// still belong to the journal and its compaction index. Leaving them out of
// the queue index needs no row changes and works with previous readers.
//
// Never rebuild a populated journal on open. On a large store the replacement
// could require a full scan and a second index's worth of free space in WAL.
// Only replace the known floor index on an empty journal, under the writer lock.
// Both index definitions are valid on v85. Keep the pinned floor unchanged.
const FULL_QUEUE_INDEX: &str = "CREATE INDEX sync_mutations_pending ON sync_mutations(vehicle_id, published, revision, claimed_until_ms)";
const EMPTY_QUEUE_INDEX: &str = "CREATE INDEX main.sync_mutations_pending
                ON sync_mutations(vehicle_id, published, revision, claimed_until_ms)
                WHERE published = 0;";

fn narrow_empty_mutation_queue(connection: &Connection) -> Result<(), StoreError> {
    fn eligible(connection: &Connection) -> Result<bool, StoreError> {
        let sql: Option<String> = connection
            .query_row(
                "SELECT sql FROM main.sqlite_schema
                 WHERE type = 'index' AND name = 'sync_mutations_pending'
                   AND tbl_name = 'sync_mutations'",
                [],
                |row| row.get(0),
            )
            .optional()
            .map_err(StoreError::Migrate)?;
        let Some(sql) = sql else {
            return Ok(false);
        };
        if !sql
            .split_whitespace()
            .eq(FULL_QUEUE_INDEX.split_whitespace())
        {
            return Ok(false);
        }
        connection
            .query_row(
                "SELECT NOT EXISTS(SELECT 1 FROM main.sync_mutations)",
                [],
                |row| row.get(0),
            )
            .map_err(StoreError::Migrate)
    }

    if !eligible(connection)? {
        return Ok(());
    }
    let tx = Transaction::new_unchecked(connection, TransactionBehavior::Immediate)
        .map_err(StoreError::Migrate)?;
    admit_writable_catalogue(&tx)?;
    if schema_version(&tx)? == SCHEMA_VERSION && eligible(&tx)? {
        tx.execute_batch("DROP INDEX main.sync_mutations_pending;")
            .and_then(|()| tx.execute_batch(EMPTY_QUEUE_INDEX))
            .map_err(StoreError::Migrate)?;
    }
    tx.commit().map_err(StoreError::Migrate)
}

const IMPORT_CHARGE_BACKFILL_KEY: &str = "import_charge_history_backfill_v1";

/// Set for a vehicle whose part is done while another vehicle is still owed.
fn import_charge_backfill_vehicle_key(vehicle_key: &str) -> String {
    format!("{IMPORT_CHARGE_BACKFILL_KEY}:{vehicle_key}")
}

impl HubStore {
    /// Earlier direct imports published the charge history in compatibility
    /// packs without building its HTTP read model. Fold their local heads
    /// once, with the publication gate held, and keep any existing Hub rows.
    /// A vehicle whose packs cannot be folded (one is missing or damaged) never
    /// stops the start: the readiness check reports the pack, the Hub serves
    /// everything else, and the next writable open tries again. A vehicle is
    /// folded once: a history refresh removes rows that its packs still hold.
    fn backfill_import_charge_history(
        &self,
        connection: &mut Connection,
    ) -> Result<(), StoreError> {
        let done: bool = connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM hub_metadata WHERE key = ?1)",
                [IMPORT_CHARGE_BACKFILL_KEY],
                |row| row.get(0),
            )
            .map_err(StoreError::Migrate)?;
        if done {
            return Ok(());
        }
        let (mut failed, mut waiting) = (0_usize, 0_usize);
        for vehicle_key in published_import_vehicles(connection)? {
            if metadata_value_in(connection, &import_charge_backfill_vehicle_key(&vehicle_key))?.is_some() {
                continue;
            }
            // The error can name a pack path, so only the count is logged.
            match self.backfill_vehicle_charge_history(connection, &vehicle_key) {
                Ok(true) => {}
                Ok(false) => waiting += 1,
                Err(_) => failed += 1,
            }
        }
        if failed != 0 {
            tracing::warn!(
                vehicles = failed,
                "the charge history of an imported vehicle could not be completed from its stored packs; the next start tries again"
            );
        }
        if waiting != 0 {
            tracing::info!(
                vehicles = waiting,
                "the charge history of an imported vehicle is newer than its stored packs; the next full import completes it"
            );
        }
        if failed + waiting != 0 {
            return Ok(());
        }
        connection
            .execute(
                "INSERT INTO hub_metadata(key, value) VALUES(?1, 'done')",
                [IMPORT_CHARGE_BACKFILL_KEY],
            )
            .map_err(StoreError::Migrate)?;
        Ok(())
    }

    /// One vehicle's part of the backfill: all of its rows with its marker, or
    /// none. `false` while an incremental history refresh leads the packs: they
    /// can hold rows the recorder has deleted since. The next full import writes
    /// the whole charge history itself and brings the packs up to it.
    fn backfill_vehicle_charge_history(
        &self,
        connection: &mut Connection,
        vehicle_key: &str,
    ) -> Result<bool, StoreError> {
        use crate::db::hub_ids::HUB_ID_BASE;

        if current_history_refresh_view_in(connection, vehicle_key)?.is_some_and(|view| !view.superseded) {
            return Ok(false);
        }
        let vehicle_id = vehicle_key
            .parse()
            .map_err(|_| StoreError::LineageCatalogConflict)?;
        let (fold, selected_car_id) = self.fold_import_charge_lineage(connection, vehicle_id)?;
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(StoreError::Migrate)?;
        {
            let mut insert_charge = transaction.prepare(
                "INSERT INTO materialised_charges (vehicle_id, charge_id, car_id, charge_json)
                 VALUES (?1, ?2, ?3, ?4) ON CONFLICT (vehicle_id, charge_id) DO NOTHING",
            ).map_err(StoreError::Migrate)?;
            let mut insert_sample = transaction.prepare(
                "INSERT INTO materialised_charge_samples (vehicle_id, sample_id, charge_id, sample_json)
                 SELECT ?1, ?2, ?3, ?4 WHERE EXISTS (
                     SELECT 1 FROM materialised_charges WHERE vehicle_id = ?1 AND charge_id = ?3
                 ) ON CONFLICT (vehicle_id, sample_id) DO NOTHING",
            ).map_err(StoreError::Migrate)?;
            fold.for_each_source_charge::<StoreError>(
                HUB_ID_BASE,
                |charge| {
                    if charge.car_id != selected_car_id {
                        return Err(StoreError::LineageCatalogConflict);
                    }
                    let json = serde_json::to_string(&charge)
                        .map_err(StoreError::SerializeLifecycleRow)?;
                    insert_charge
                        .execute(params![vehicle_key, charge.id, charge.car_id, json])
                        .map_err(StoreError::Migrate)?;
                    Ok(())
                },
                |sample| {
                    let json = serde_json::to_string(&sample)
                        .map_err(StoreError::SerializeLifecycleRow)?;
                    insert_sample
                        .execute(params![
                            vehicle_key,
                            sample.id,
                            sample.charge_process_id,
                            json
                        ])
                        .map_err(StoreError::Migrate)?;
                    Ok(())
                },
            )?;
        }
        put_metadata_in(&transaction, &import_charge_backfill_vehicle_key(vehicle_key), "done")?;
        transaction.commit().map_err(StoreError::Migrate)?;
        Ok(true)
    }

    fn fold_import_charge_lineage(
        &self,
        connection: &Connection,
        vehicle_id: Uuid,
    ) -> Result<(crate::hub_pack::LineageFold, i64), StoreError> {
        use crate::hub_pack::LineageFold;

        let binding = Self::v2_projection_binding_in(connection, vehicle_id)?;
        let lineage = self
            .lineage_manifest_for_vehicle_with_verification(
                vehicle_id,
                LineagePackVerification::MetadataOnly,
            )?
            .ok_or(StoreError::LineageCatalogConflict)?;
        let selected_car_id = binding.selected_car_id;
        let fold = LineageFold::create_for_charges(self.packs_dir(), binding)?;
        let content_path = |pack: &TransportPack| {
            self.packs_dir()
                .join("sha256")
                .join(format!("{}.sqlite.zst", pack.sha256))
        };
        for pack in &lineage.base.packs {
            self.verify_lineage_pack_metadata(pack)?;
            fold.apply_base_pack(pack, &content_path(pack))?;
        }
        for delta in &lineage.deltas {
            let pack = &delta.pack;
            self.verify_lineage_pack_metadata(pack)?;
            fold.apply_delta_pack(pack, &content_path(pack))?;
        }
        Ok((fold, selected_car_id))
    }
}

fn published_import_vehicles(connection: &Connection) -> Result<Vec<String>, StoreError> {
    connection
        .prepare(
            "SELECT head.vehicle_id FROM sync_heads AS head
               JOIN v2_base_bindings AS binding
                 ON binding.vehicle_id = head.vehicle_id AND binding.snapshot_id = head.base_snapshot_id
               JOIN sources ON sources.source_id = binding.account_id
              WHERE sources.source_kind = ?1
              ORDER BY head.vehicle_id",
        )
        .and_then(|mut statement| {
            statement
                .query_map([IMPORT_SOURCE_KIND], |row| row.get(0))?
                .collect::<Result<Vec<_>, _>>()
        })
        .map_err(StoreError::Migrate)
}

/// The version whose rung adds the charge row's plug-in continuation flag.
const CHARGE_CONTINUITY_SCHEMA_VERSION: i32 = 84;
const _: () = assert!(CHARGE_CONTINUITY_SCHEMA_VERSION == DRIVE_REPAIR_SCHEMA_VERSION + 1);

/// Schema v84 (charge continuity, design section 2.5): the Hub charge row keeps
/// whether it continues the previous row's plug-in, fixed when its energy
/// baseline is fixed. `NULL` is a row written before this rung, or by an
/// import, and the fee rules then infer the continuation as before. The column
/// is added only where absent, in one transaction with the version, so a rung
/// that stops part way runs again on the next open; every row keeps its bytes.
fn charge_continuity_schema_rung(connection: &Connection) -> Result<(), StoreError> {
    if schema_version(connection)? != DRIVE_REPAIR_SCHEMA_VERSION {
        return Ok(());
    }
    let transaction = Transaction::new_unchecked(connection, TransactionBehavior::Immediate)
        .map_err(StoreError::Migrate)?;
    admit_writable_catalogue(&transaction)?;
    if schema_version(&transaction)? == DRIVE_REPAIR_SCHEMA_VERSION {
        let present: bool = transaction
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM pragma_table_info('materialised_charges')
                                WHERE name = 'continues_plug_in')",
                [],
                |row| row.get(0),
            )
            .map_err(StoreError::Migrate)?;
        if !present {
            transaction
                .execute_batch(
                    "ALTER TABLE materialised_charges ADD COLUMN continues_plug_in INTEGER
                     CHECK(continues_plug_in IS NULL OR continues_plug_in IN (0, 1))",
                )
                .map_err(StoreError::Migrate)?;
        }
        transaction
            .pragma_update(None, "user_version", CHARGE_CONTINUITY_SCHEMA_VERSION)
            .map_err(StoreError::Migrate)?;
    }
    transaction.commit().map_err(StoreError::Migrate)
}

const OWNER_CHARGE_COST_SCHEMA_VERSION: i32 = 85;
const _: () = assert!(
    OWNER_CHARGE_COST_SCHEMA_VERSION == CHARGE_CONTINUITY_SCHEMA_VERSION + 1
        && OWNER_CHARGE_COST_SCHEMA_VERSION == SCHEMA_VERSION
);

/// Schema v85 distinguishes unmarked (0), owner-priced (1), and pre-v85 rows (2).
/// The upgrade marks existing rows in the same transaction as the version.
/// Their price and tariff stay in the charge JSON.
fn owner_charge_cost_schema_rung(connection: &Connection) -> Result<(), StoreError> {
    if schema_version(connection)? != CHARGE_CONTINUITY_SCHEMA_VERSION {
        return Ok(());
    }
    let transaction = Transaction::new_unchecked(connection, TransactionBehavior::Immediate)
        .map_err(StoreError::Migrate)?;
    admit_writable_catalogue(&transaction)?;
    if schema_version(&transaction)? == CHARGE_CONTINUITY_SCHEMA_VERSION {
        let present: bool = transaction
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM pragma_table_info('materialised_charges')
                                WHERE name = 'owner_cost_set')",
                [],
                |row| row.get(0),
            )
            .map_err(StoreError::Migrate)?;
        if !present {
            transaction
                .execute_batch(
                    "ALTER TABLE materialised_charges ADD COLUMN owner_cost_set INTEGER
                     NOT NULL DEFAULT 0 CHECK(owner_cost_set IN (0, 1, 2))",
                )
                .map_err(StoreError::Migrate)?;
            transaction
                .execute(
                    "UPDATE materialised_charges SET owner_cost_set = 2 WHERE owner_cost_set = 0",
                    [],
                )
                .map_err(StoreError::Migrate)?;
        }
        transaction
            .pragma_update(None, "user_version", OWNER_CHARGE_COST_SCHEMA_VERSION)
            .map_err(StoreError::Migrate)?;
    }
    transaction.commit().map_err(StoreError::Migrate)
}

/// The version whose rung adds the import seam's tables and its guard.
const SEAM_SCHEMA_VERSION: i32 = 80;
const _: () = assert!(
    SEAM_SCHEMA_VERSION == CREDENTIAL_FORMAT_SCHEMA_VERSION + 1
        && SEAM_SCHEMA_VERSION <= SCHEMA_VERSION
);

/// The version whose rung keeps the collector's retry pacing in the account row.
const COLLECTOR_RETRY_SCHEMA_VERSION: i32 = 82;
const _: () = assert!(
    COLLECTOR_RETRY_SCHEMA_VERSION == IMPORT_STATE_COMPACT_SCHEMA_VERSION + 1
        && COLLECTOR_RETRY_SCHEMA_VERSION <= SCHEMA_VERSION
);

/// Schema v82 (P04-F07, P04-F01): the account row keeps the end and the step of
/// the transport back-off and whether repeated list failures keep the inventory
/// from loading. The columns are added only where absent, in one transaction
/// with the version, so a rung that stops part way runs again on the next open.
fn collector_retry_schema_rung(connection: &Connection) -> Result<(), StoreError> {
    if schema_version(connection)? != IMPORT_STATE_COMPACT_SCHEMA_VERSION {
        return Ok(());
    }
    let transaction = Transaction::new_unchecked(connection, TransactionBehavior::Immediate)
        .map_err(StoreError::Migrate)?;
    admit_writable_catalogue(&transaction)?;
    if schema_version(&transaction)? == IMPORT_STATE_COMPACT_SCHEMA_VERSION {
        for (column, definition) in [
            (
                "unreachable_until_ms",
                "INTEGER CHECK(unreachable_until_ms IS NULL OR unreachable_until_ms >= 0)",
            ),
            (
                "consecutive_unreachable",
                "INTEGER NOT NULL DEFAULT 0 CHECK(consecutive_unreachable >= 0)",
            ),
            (
                "inventory_unavailable",
                "INTEGER NOT NULL DEFAULT 0 CHECK(inventory_unavailable IN (0, 1))",
            ),
        ] {
            let present: bool = transaction
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM pragma_table_info('collector_account_state')
                                    WHERE name = ?1)",
                    [column],
                    |row| row.get(0),
                )
                .map_err(StoreError::Migrate)?;
            if !present {
                transaction
                    .execute_batch(&format!(
                        "ALTER TABLE collector_account_state ADD COLUMN {column} {definition}"
                    ))
                    .map_err(StoreError::Migrate)?;
            }
        }
        transaction
            .pragma_update(None, "user_version", COLLECTOR_RETRY_SCHEMA_VERSION)
            .map_err(StoreError::Migrate)?;
    }
    transaction.commit().map_err(StoreError::Migrate)
}

/// The materialised tables whose ids the import seam owns, with each one's
/// entity name in the import catalogues and its id column.
const SEAM_MATERIALISED_TABLES: [(&str, &str, &str); 6] = [
    ("materialised_drives", "drive", "drive_id"),
    ("materialised_charges", "charge", "charge_id"),
    ("materialised_charge_samples", "charge_sample", "sample_id"),
    ("materialised_positions", "position", "position_id"),
    ("materialised_states", "state", "state_id"),
    ("materialised_updates", "update", "update_id"),
];

/// Schema v80 (M03-T11): the import seam's decision table, the stored
/// collection coverage and the guard commit in one transaction. A store that
/// fails the guard is refused and keeps its version and every row; a rung that
/// stops part way rolls back and runs again on the next open. The tables are
/// created only where absent, as a synthetic image rewound below v80 keeps them.
fn seam_schema_rung(connection: &Connection) -> Result<(), StoreError> {
    if schema_version(connection)? != CREDENTIAL_FORMAT_SCHEMA_VERSION {
        return Ok(());
    }
    let transaction = Transaction::new_unchecked(connection, TransactionBehavior::Immediate)
        .map_err(StoreError::Migrate)?;
    admit_writable_catalogue(&transaction)?;
    if schema_version(&transaction)? == CREDENTIAL_FORMAT_SCHEMA_VERSION {
        refuse_pre_seam_collected_rows(&transaction)?;
        transaction
            .execute_batch(IMPORT_SEAM_LINKS_SCHEMA)
            .map_err(StoreError::Migrate)?;
        transaction
            .execute_batch(COLLECTION_COVERAGE_SCHEMA)
            .map_err(StoreError::Migrate)?;
        transaction
            .pragma_update(None, "user_version", SEAM_SCHEMA_VERSION)
            .map_err(StoreError::Migrate)?;
    }
    transaction.commit().map_err(StoreError::Migrate)
}

/// The v80 guard. A materialised row with an id at or above `HUB_ID_BASE`
/// (such as a row an earlier build moved by 2^50) or one absent from both
/// import catalogues (a row the Hub collected before the seam) cannot be told
/// apart from the ids the range now gives the Hub, so the store is refused,
/// naming the first such table and its count. The count is streamed SQL over
/// each table's key and the catalogues' covering keys.
fn refuse_pre_seam_collected_rows(connection: &Connection) -> Result<(), StoreError> {
    for (table, entity, column) in SEAM_MATERIALISED_TABLES {
        let sql = format!(
            "SELECT COUNT(*) FROM {table} AS m
             WHERE m.{column} >= ?1
                OR (NOT EXISTS(SELECT 1 FROM {legacy} AS l
                               WHERE l.vehicle_id = m.vehicle_id AND l.entity = ?2
                                 AND l.entity_id = m.{column})
                    AND NOT EXISTS(SELECT 1 FROM {current} AS c
                                   WHERE c.vehicle_id = m.vehicle_id AND c.entity_ordinal = ?3
                                     AND c.entity_id = m.{column}))",
            legacy = crate::db::import_table_names::import_projection_rows_table!(),
            current = crate::db::import_table_names::import_projection_state_rows_table!(),
        );
        // The durable state is read by its ordinal key, which both the v80
        // shape and the v81 shape (M08-T30) hold.
        let ordinal = i64::from(
            entity
                .parse::<SourceDbProjectionStateEntity>()
                .expect("each seam table names a projection state entity")
                .ordinal(),
        );
        let count: i64 = connection
            .query_row(
                &sql,
                params![hub_ids::HUB_ID_BASE, entity, ordinal],
                |row| row.get(0),
            )
            .map_err(StoreError::Migrate)?;
        if count != 0 {
            return Err(StoreError::PreSeamCollectedRows {
                table,
                count: u64::try_from(count).map_err(|_| StoreError::InvalidStoredCount)?,
            });
        }
    }
    Ok(())
}

/// The version whose rung rebuilds the import's per-row state without its
/// entity text and redundant UNIQUE index (M08-T30; design M08-T20,
/// recommendation 2, option d).
const IMPORT_STATE_COMPACT_SCHEMA_VERSION: i32 = 81;
const _: () = assert!(
    IMPORT_STATE_COMPACT_SCHEMA_VERSION == SEAM_SCHEMA_VERSION + 1
        && IMPORT_STATE_COMPACT_SCHEMA_VERSION <= SCHEMA_VERSION
);

/// The replacement table the v81 rung fills before its cut-over. It exists
/// only inside the rung's transaction.
macro_rules! import_state_rows_rebuild_table {
    () => {
        "import_projection_state_rows_rebuild"
    };
}

/// What a budget refusal tells the owner. Before the cut-over the rung has
/// written nothing; after it the cut-over is committed and kept, and only the
/// compaction is owed, which the next writable open retries.
const IMPORT_STATE_REFUSAL_BEFORE_CUT_OVER: &str = "nothing was changed";
const IMPORT_STATE_REFUSAL_AFTER_CUT_OVER: &str =
    "the cut-over is kept and the compaction resumes at the next start once there is room";

/// The `hub_metadata` key the cut-over writes and the compaction removes once
/// the catalogue is compacted. While it exists, every writable open owes the
/// compaction. Every store passing the rung, a new one included, is compacted
/// once, so a migrated catalogue lists its schema in the same order as a new
/// one (`VACUUM` rewrites `sqlite_schema` tables first, then indexes).
const IMPORT_STATE_COMPACTION_OWED_KEY: &str = "import_state_compaction_owed";

/// The v81 shape of the import's per-row state: every row digest with its
/// vehicle, entity ordinal, source id and selected car, keyed by the ordinal.
/// The entity text and the UNIQUE(vehicle_id, entity, entity_id) index of
/// the v78 floor are gone; the ordinal names the entity alone.
const IMPORT_STATE_ROWS_REBUILD_SCHEMA: &str = concat!(
    "CREATE TABLE ",
    import_state_rows_rebuild_table!(),
    " (
                    vehicle_id TEXT NOT NULL
                        REFERENCES \"",
    crate::db::import_table_names::import_projection_state_heads_table!(),
    "\"(vehicle_id) ON DELETE CASCADE,
                    entity_ordinal INTEGER NOT NULL CHECK(entity_ordinal BETWEEN 0 AND 6),
                    entity_id INTEGER NOT NULL CHECK(entity_id > 0),
                    car_id INTEGER NOT NULL CHECK(car_id > 0),
                    projection_sha256 BLOB NOT NULL CHECK(length(projection_sha256) = 32),
                    PRIMARY KEY(vehicle_id, entity_ordinal, entity_id)
                ) STRICT, WITHOUT ROWID;"
);

/// Bytes kept free beyond the stated need, so the store's other writes and
/// the file system's own headroom survive the migration.
const IMPORT_STATE_COMPACTION_MARGIN_BYTES: u64 = 64 * 1024 * 1024;

/// The points of the v81 rung a test can interrupt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ImportStateCompactionStep {
    /// Inside the rebuild transaction, after the replacement is filled.
    Copied,
    /// Inside the rebuild transaction, after the old table is dropped.
    Dropped,
    /// Inside the rebuild transaction, after the rename and the version.
    CutOver,
    /// After the cut-over committed, before the compaction.
    Committed,
    /// After the compaction, before its marker is removed.
    Compacted,
}

#[cfg(test)]
thread_local! {
    static IMPORT_STATE_COMPACTION_FAULT: std::cell::Cell<Option<ImportStateCompactionStep>> =
        const { std::cell::Cell::new(None) };
    static IMPORT_STATE_COMPACTION_AVAILABLE_BYTES: std::cell::Cell<Option<u64>> =
        const { std::cell::Cell::new(None) };
}

/// Interrupt the next v81 rung on this thread at `step`, once.
#[cfg(test)]
pub(crate) fn interrupt_import_state_compaction_at(step: ImportStateCompactionStep) {
    IMPORT_STATE_COMPACTION_FAULT.with(|fault| fault.set(Some(step)));
}

/// Report `bytes` as the free space of every file system the v81 rung
/// budgets on this thread, or the real figures again with `None`.
#[cfg(test)]
pub(crate) fn set_import_state_compaction_available_bytes(bytes: Option<u64>) {
    IMPORT_STATE_COMPACTION_AVAILABLE_BYTES.with(|available| available.set(bytes));
}

#[cfg_attr(not(test), allow(clippy::unnecessary_wraps))]
fn import_state_compaction_checkpoint(
    #[cfg_attr(not(test), allow(unused_variables))] step: ImportStateCompactionStep,
) -> Result<(), StoreError> {
    #[cfg(test)]
    if IMPORT_STATE_COMPACTION_FAULT.with(|fault| fault.get()) == Some(step) {
        IMPORT_STATE_COMPACTION_FAULT.with(|fault| fault.set(None));
        return Err(StoreError::Migrate(rusqlite::Error::SqliteFailure(
            rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_INTERRUPT),
            Some(format!("test interruption after {step:?}")),
        )));
    }
    Ok(())
}

/// Schema v81 (M08-T30): the import's per-row state loses its entity text and
/// its redundant UNIQUE index, and the catalogue is compacted. Two steps, each
/// resumable:
///
/// 1. One transaction fills a replacement table from the v80 table, proves
///    that every row, digest, source id and car binding is in it (equal
///    counts, no v80 row without its exact twin), drops the v80 table,
///    renames the replacement into place and sets the version. An
///    interruption anywhere rolls the whole step back: the store keeps its
///    v80 table and version, and the next writable open runs it again.
/// 2. The cut-over also leaves a marker in `hub_metadata`; while the marker
///    exists, the next writable open resumes compaction. Once VACUUM
///    succeeds the marker advances to the checkpoint stage. A reader
///    holding the journal open can only defer that last stage.
///
/// The old catalogue, the replacement and the journal stay on disk together
/// until the verified cut-over, so a store with rows to rebuild is refused
/// before anything is written when the free space cannot hold them. The
/// compaction needs further copies but only reclaims space: once the cut-over
/// is committed, a shortfall leaves it owed and the start goes on.
fn import_state_compaction_rung(connection: &Connection) -> Result<(), StoreError> {
    if schema_version(connection)? == SEAM_SCHEMA_VERSION {
        rebuild_import_state_rows(connection)?;
    }
    if schema_version(connection)? >= IMPORT_STATE_COMPACT_SCHEMA_VERSION
        && import_state_compaction_owed(connection)?
    {
        match compact_catalogue_after_import_state_rebuild(connection) {
            // A reader holding a snapshot only delays the WAL truncation.
            // The catalogue is already compact and the marker stays, so the
            // next open retries; never refuse to start for it.
            Err(StoreError::CatalogueCheckpointIncomplete) => tracing::warn!(
                "catalogue WAL checkpoint is busy after import-state compaction; retrying on the next open"
            ),
            Err(error) if compaction_lacks_space(&error) => tracing::warn!(
                "too little free space to compact the catalogue after the import-state upgrade; the data is complete and the next start tries again"
            ),
            other => other?,
        }
    }
    Ok(())
}

/// Whether the compaction stopped because the disk is full: refused by its
/// budget, or part way, which SQLite rolls back.
fn compaction_lacks_space(error: &StoreError) -> bool {
    matches!(
        error,
        StoreError::Migrate(source) | StoreError::CatalogueCheckpoint(source)
            if source.sqlite_error_code() == Some(rusqlite::ErrorCode::DiskFull)
    )
}

fn rebuild_import_state_rows(connection: &Connection) -> Result<(), StoreError> {
    let state_rows: i64 = connection
        .query_row(
            concat!(
                "SELECT EXISTS(SELECT 1 FROM ",
                crate::db::import_table_names::import_projection_state_rows_table!(),
                ")"
            ),
            [],
            |row| row.get(0),
        )
        .map_err(StoreError::Migrate)?;
    if state_rows != 0 {
        // Replacement and journal each up to one catalogue beside the old
        // one, then the compaction's copy in the temporary directory.
        admit_import_state_compaction_budget(connection, CompactionStepBudget::Rebuild)?;
    }
    let transaction = Transaction::new_unchecked(connection, TransactionBehavior::Immediate)
        .map_err(StoreError::Migrate)?;
    admit_writable_catalogue(&transaction)?;
    if schema_version(&transaction)? == SEAM_SCHEMA_VERSION {
        transaction
            .execute_batch(concat!(
                "DROP TABLE IF EXISTS ",
                import_state_rows_rebuild_table!(),
                ";"
            ))
            .map_err(StoreError::Migrate)?;
        transaction
            .execute_batch(IMPORT_STATE_ROWS_REBUILD_SCHEMA)
            .map_err(StoreError::Migrate)?;
        let copied = transaction
            .execute(
                concat!(
                    "INSERT INTO ",
                    import_state_rows_rebuild_table!(),
                    "(vehicle_id, entity_ordinal, entity_id, car_id, projection_sha256)
                     SELECT vehicle_id, entity_ordinal, entity_id, car_id, projection_sha256
                       FROM ",
                    crate::db::import_table_names::import_projection_state_rows_table!(),
                    "
                      ORDER BY vehicle_id ASC, entity_ordinal ASC, entity_id ASC"
                ),
                [],
            )
            .map_err(StoreError::Migrate)?;
        import_state_compaction_checkpoint(ImportStateCompactionStep::Copied)?;
        // The v80 table's CHECK already binds each entity text to its
        // ordinal, so the ordinal loses nothing. The proof: as many rows on
        // each side, and no v80 row without its exact twin by primary key.
        let (old_rows, unmatched): (i64, i64) = transaction
            .query_row(
                concat!(
                    "SELECT COUNT(*),
                            COALESCE(SUM(NOT EXISTS(
                                SELECT 1 FROM ",
                    import_state_rows_rebuild_table!(),
                    " AS r
                                 WHERE r.vehicle_id = o.vehicle_id
                                   AND r.entity_ordinal = o.entity_ordinal
                                   AND r.entity_id = o.entity_id
                                   AND r.car_id = o.car_id
                                   AND r.projection_sha256 = o.projection_sha256)), 0)
                       FROM ",
                    crate::db::import_table_names::import_projection_state_rows_table!(),
                    " AS o"
                ),
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .map_err(StoreError::Migrate)?;
        let rebuilt_rows: i64 = transaction
            .query_row(
                concat!("SELECT COUNT(*) FROM ", import_state_rows_rebuild_table!()),
                [],
                |row| row.get(0),
            )
            .map_err(StoreError::Migrate)?;
        if unmatched != 0
            || old_rows != rebuilt_rows
            || usize::try_from(old_rows).ok() != Some(copied)
        {
            return Err(StoreError::LineageCatalogConflict);
        }
        transaction
            .execute_batch(concat!(
                "DROP TABLE \"",
                crate::db::import_table_names::import_projection_state_rows_table!(),
                "\";"
            ))
            .map_err(StoreError::Migrate)?;
        import_state_compaction_checkpoint(ImportStateCompactionStep::Dropped)?;
        transaction
            .execute_batch(concat!(
                "ALTER TABLE ",
                import_state_rows_rebuild_table!(),
                " RENAME TO \"",
                crate::db::import_table_names::import_projection_state_rows_table!(),
                "\";"
            ))
            .map_err(StoreError::Migrate)?;
        transaction
            .execute(
                "INSERT INTO hub_metadata(key, value) VALUES(?1, 'v81')
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![IMPORT_STATE_COMPACTION_OWED_KEY],
            )
            .map_err(StoreError::Migrate)?;
        transaction
            .pragma_update(None, "user_version", IMPORT_STATE_COMPACT_SCHEMA_VERSION)
            .map_err(StoreError::Migrate)?;
        import_state_compaction_checkpoint(ImportStateCompactionStep::CutOver)?;
    }
    transaction.commit().map_err(StoreError::Migrate)?;
    import_state_compaction_checkpoint(ImportStateCompactionStep::Committed)
}

fn import_state_compaction_owed(connection: &Connection) -> Result<bool, StoreError> {
    connection
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM hub_metadata WHERE key = ?1)",
            params![IMPORT_STATE_COMPACTION_OWED_KEY],
            |row| row.get(0),
        )
        .map_err(StoreError::Migrate)
}

/// Preserve a checkpoint-only retry in the existing compaction marker.
/// A reader can block TRUNCATE after VACUUM has already committed.
fn compact_catalogue_after_import_state_rebuild(connection: &Connection) -> Result<(), StoreError> {
    const CHECKPOINT: &str = "v81-checkpoint";
    let Some(checkpoint_only) = connection
        .query_row(
            "SELECT value = ?2 FROM hub_metadata WHERE key = ?1",
            params![IMPORT_STATE_COMPACTION_OWED_KEY, CHECKPOINT],
            |row| row.get::<_, bool>(0),
        )
        .optional()
        .map_err(StoreError::Migrate)?
    else {
        return Ok(());
    };
    if !checkpoint_only {
        admit_import_state_compaction_budget(connection, CompactionStepBudget::Vacuum)?;
        connection
            .execute_batch("VACUUM;")
            .map_err(StoreError::Migrate)?;
        connection
            .execute(
                "UPDATE hub_metadata SET value = ?2 WHERE key = ?1",
                params![IMPORT_STATE_COMPACTION_OWED_KEY, CHECKPOINT],
            )
            .map_err(StoreError::Migrate)?;
        import_state_compaction_checkpoint(ImportStateCompactionStep::Compacted)?;
    }
    HubStore::truncate_catalogue_wal(connection)?;
    connection
        .execute(
            "DELETE FROM hub_metadata WHERE key = ?1",
            params![IMPORT_STATE_COMPACTION_OWED_KEY],
        )
        .map_err(StoreError::Migrate)?;
    // The marker deletion itself writes a final frame. A new reader might
    // have acquired a snapshot after the first successful checkpoint.
    if let Err(error) = HubStore::truncate_catalogue_wal(connection) {
        connection
            .execute(
                "INSERT INTO hub_metadata(key,value) VALUES(?1,?2) ON CONFLICT(key) DO NOTHING",
                params![IMPORT_STATE_COMPACTION_OWED_KEY, CHECKPOINT],
            )
            .map_err(StoreError::Migrate)?;
        return Err(error);
    }
    Ok(())
}

/// SQLite's bundled Unix VFS chooses the first writable, searchable
/// directory. In particular, SQLITE_TMPDIR takes priority over TMPDIR.
/// Do not change these process-wide settings or create a probe file.
fn compaction_scratch_directory(connection: &Connection) -> Result<PathBuf, StoreError> {
    use rustix::fs::{Access, access};
    let configured = connection
        .query_row("PRAGMA temp_store_directory", [], |row| {
            row.get::<_, String>(0)
        })
        .optional()
        .map_err(StoreError::Migrate)?;
    let candidates = [
        configured.map(PathBuf::from),
        std::env::var_os("SQLITE_TMPDIR").map(PathBuf::from),
        std::env::var_os("TMPDIR").map(PathBuf::from),
        Some(PathBuf::from("/var/tmp")),
        Some(PathBuf::from("/usr/tmp")),
        Some(PathBuf::from("/tmp")),
        Some(PathBuf::from(".")),
    ];
    candidates
        .into_iter()
        .flatten()
        .find(|path| path.is_dir() && access(path, Access::WRITE_OK | Access::EXEC_OK).is_ok())
        .ok_or_else(|| {
            StoreError::Migrate(rusqlite::Error::SqliteFailure(
                rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_CANTOPEN),
                Some("no usable SQLite scratch directory for import compaction".into()),
            ))
        })
}

fn compaction_device(path: &Path) -> Result<u64, StoreError> {
    fs::metadata(path).map(|m| m.dev()).map_err(|error| {
        StoreError::Migrate(rusqlite::Error::SqliteFailure(
            rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_CANTOPEN),
            Some(format!(
                "cannot determine the filesystem of {}: {error}",
                path.display()
            )),
        ))
    })
}

/// Rebuilding the table and compacting it are sequential. During VACUUM
/// the scratch copy and the copy-back journal may both be fully allocated.
#[derive(Clone, Copy)]
enum CompactionStepBudget {
    Rebuild,
    Vacuum,
}

impl CompactionStepBudget {
    fn copies(self, shared: bool) -> (u64, u64, &'static str) {
        match self {
            Self::Rebuild => (2, 1, IMPORT_STATE_REFUSAL_BEFORE_CUT_OVER),
            Self::Vacuum if shared => (2, 0, IMPORT_STATE_REFUSAL_AFTER_CUT_OVER),
            Self::Vacuum => (1, 1, IMPORT_STATE_REFUSAL_AFTER_CUT_OVER),
        }
    }
}

fn admit_import_state_compaction_budget(
    connection: &Connection,
    step: CompactionStepBudget,
) -> Result<(), StoreError> {
    let Some(path) = connection.path().filter(|path| !path.is_empty()) else {
        // An in-memory catalogue has no file system to budget.
        return Ok(());
    };
    let catalogue_bytes: u64 = connection
        .query_row(
            "SELECT page_count * page_size FROM pragma_page_count(), pragma_page_size()",
            [],
            |row| row.get::<_, i64>(0),
        )
        .map_err(StoreError::Migrate)
        .and_then(|bytes| u64::try_from(bytes).map_err(|_| StoreError::InvalidStoredCount))?;
    let directory = Path::new(path)
        .parent()
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf);
    let scratch = compaction_scratch_directory(connection)?;
    let shared = compaction_device(&directory)? == compaction_device(&scratch)?;
    let (beside, temporary, outcome) = step.copies(shared);
    for (location, catalogues) in [(directory, beside), (scratch, temporary)] {
        if catalogues == 0 {
            continue;
        }
        let needed = catalogue_bytes
            .saturating_mul(catalogues)
            .saturating_add(IMPORT_STATE_COMPACTION_MARGIN_BYTES);
        let available = import_state_compaction_available_bytes(&location)?;
        if available < needed {
            return Err(StoreError::Migrate(rusqlite::Error::SqliteFailure(
                rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_FULL),
                Some(format!(
                    "the import state compaction needs {needed} bytes free in {}, \
                     {available} available; {outcome}",
                    location.display()
                )),
            )));
        }
    }
    Ok(())
}

fn import_state_compaction_available_bytes(location: &Path) -> Result<u64, StoreError> {
    #[cfg(test)]
    if let Some(bytes) = IMPORT_STATE_COMPACTION_AVAILABLE_BYTES.with(std::cell::Cell::get) {
        return Ok(bytes);
    }
    let stat = rustix::fs::statvfs(location).map_err(|errno| {
        StoreError::Migrate(rusqlite::Error::SqliteFailure(
            rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_CANTOPEN),
            Some(format!(
                "cannot read the free space of {}: {errno}",
                location.display()
            )),
        ))
    })?;
    Ok(stat.f_bavail.saturating_mul(stat.f_frsize))
}

/// M06-T07: the pin rows of running encrypted backups
/// (`data_recovery::encrypted_backup`) are part of the schema, and so are the
/// recorded runs of M06-T02's retention (`backup_runs`). Every current store
/// gains the tables here, in place and once; a store whose first encrypted
/// backup created them on first use keeps them unchanged. The tables hold
/// live-host state only: every sealed copy and restored catalogue keeps the
/// tables and drops their rows.
const BACKUP_PACK_PINS_SCHEMA: &str = "CREATE TABLE IF NOT EXISTS backup_pack_pins (
    pin_id TEXT NOT NULL CHECK(length(pin_id) = 36),
    sha256 TEXT NOT NULL CHECK(length(sha256) = 64),
    expires_at_ms INTEGER NOT NULL CHECK(expires_at_ms > 0),
    PRIMARY KEY(pin_id, sha256)
) STRICT, WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS backup_runs (
    generation TEXT PRIMARY KEY CHECK(length(generation) = 36),
    destination BLOB NOT NULL,
    file_device TEXT NOT NULL,
    file_inode TEXT NOT NULL,
    started_at_ms INTEGER NOT NULL
) STRICT, WITHOUT ROWID;";

fn backup_pack_pins_table(connection: &Connection) -> Result<(), StoreError> {
    let present = |connection: &Connection| -> Result<bool, StoreError> {
        connection
            .query_row(
                "SELECT (SELECT COUNT(*) FROM sqlite_schema
                 WHERE type = 'table' AND name IN ('backup_pack_pins', 'backup_runs')) = 2",
                [],
                |row| row.get(0),
            )
            .map_err(StoreError::Migrate)
    };
    if present(connection)? {
        return Ok(());
    }
    let transaction = Transaction::new_unchecked(connection, TransactionBehavior::Immediate)
        .map_err(StoreError::Migrate)?;
    admit_writable_catalogue(&transaction)?;
    if schema_version(&transaction)? == SCHEMA_VERSION && !present(&transaction)? {
        transaction
            .execute_batch(BACKUP_PACK_PINS_SCHEMA)
            .map_err(StoreError::Migrate)?;
    }
    transaction.commit().map_err(StoreError::Migrate)
}

/// Side metadata of issue #32: the elevation coverage of a Hub-derived drive's
/// ascent and descent, beside `materialised_drives` and never inside its
/// `drive_json`, so the sync payloads and pack rows keep their shape. No row is
/// unknown; deleting the drive deletes its coverage.
const DRIVE_ELEVATION_COVERAGE_SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS drive_elevation_coverage (
    vehicle_id TEXT NOT NULL,
    drive_id INTEGER NOT NULL,
    coverage TEXT NOT NULL CHECK (coverage IN ('complete', 'partial')),
    PRIMARY KEY (vehicle_id, drive_id)
) STRICT, WITHOUT ROWID;
CREATE TRIGGER IF NOT EXISTS drive_elevation_coverage_follows_drive
AFTER DELETE ON materialised_drives
BEGIN
    DELETE FROM drive_elevation_coverage
    WHERE vehicle_id = OLD.vehicle_id AND drive_id = OLD.drive_id;
END;";

fn drive_elevation_coverage_table(connection: &Connection) -> Result<(), StoreError> {
    let present = |connection: &Connection| -> Result<bool, StoreError> {
        connection
            .query_row(
                "SELECT (SELECT COUNT(*) FROM sqlite_schema
                 WHERE (type = 'table' AND name = 'drive_elevation_coverage')
                    OR (type = 'trigger' AND name = 'drive_elevation_coverage_follows_drive')) = 2",
                [],
                |row| row.get(0),
            )
            .map_err(StoreError::Migrate)
    };
    if present(connection)? {
        return Ok(());
    }
    let transaction = Transaction::new_unchecked(connection, TransactionBehavior::Immediate)
        .map_err(StoreError::Migrate)?;
    admit_writable_catalogue(&transaction)?;
    if schema_version(&transaction)? == SCHEMA_VERSION && !present(&transaction)? {
        transaction
            .execute_batch(DRIVE_ELEVATION_COVERAGE_SCHEMA)
            .map_err(StoreError::Migrate)?;
    }
    transaction.commit().map_err(StoreError::Migrate)
}
