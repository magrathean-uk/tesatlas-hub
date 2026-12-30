// SPDX-License-Identifier: AGPL-3.0-only

pub const MIN_STORE_VERSION: i32 = 78;
const _: () = assert!(MIN_STORE_VERSION <= SCHEMA_VERSION);

fn admit_store_version(version: i32, maximum: i32) -> Result<(), StoreError> {
    if version < MIN_STORE_VERSION || version > maximum {
        return Err(StoreError::UnsupportedSchema(version));
    }
    Ok(())
}

/// The last commit whose build migrates data of any older schema, up to
/// `MIN_STORE_VERSION`. The next one removed those steps, and no tagged release
/// has that schema, so the refusal names the commit.
const OLDER_SCHEMA_STEPPING_STONE_COMMIT: &str = "01f9490a";

fn unsupported_schema_message(version: i32) -> String {
    if version < MIN_STORE_VERSION {
        format!(
            "hub schema version {version} is below minimum {MIN_STORE_VERSION}; \
             re-import from the source into a new store, or migrate a copy first with a build \
             of source commit {OLDER_SCHEMA_STEPPING_STONE_COMMIT}, which brings older data to \
             schema {MIN_STORE_VERSION} (docs/releases/upgrade.md)"
        )
    } else if version <= SCHEMA_VERSION {
        format!(
            "hub schema version {version} is a step of an unfinished upgrade to schema \
             {SCHEMA_VERSION}: the data is complete, but it can be read only once the upgrade has \
             finished; start this build again (or run init with the service stopped) to finish it"
        )
    } else {
        format!(
            "unsupported hub schema version {version}: the data is newer than this build, \
             which supports schemas {MIN_STORE_VERSION} to {SCHEMA_VERSION}; start the newer \
             build that wrote it, or restore a pre-upgrade backup (docs/releases/upgrade.md)"
        )
    }
}

/// How often this process opened a catalogue's SQLite connection (M08-T32):
/// every open, and the opens made while no [`CatalogueHold`] was held for that
/// catalogue. Such an open is the only user of the catalogue's shared-memory
/// file, so SQLite truncates and rebuilds it as it opens and unmaps and closes
/// it as it closes (guest run P6j); an open under a hold reuses the mapping.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CatalogueOpenCounts {
    pub opens: u64,
    pub opens_without_hold: u64,
}

#[derive(Default)]
struct CatalogueOpenEntry {
    counts: CatalogueOpenCounts,
    holds: usize,
}

/// Per catalogue path, process-wide: one service process has one catalogue,
/// and tests in one process keep their roots apart.
fn catalogue_open_registry() -> &'static std::sync::Mutex<HashMap<PathBuf, CatalogueOpenEntry>> {
    static REGISTRY: std::sync::OnceLock<std::sync::Mutex<HashMap<PathBuf, CatalogueOpenEntry>>> =
        std::sync::OnceLock::new();
    REGISTRY.get_or_init(|| std::sync::Mutex::new(HashMap::new()))
}

fn note_catalogue_open(database_path: &Path, uses_shared_memory: bool) {
    let mut registry = catalogue_open_registry()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let entry = registry.entry(database_path.to_path_buf()).or_default();
    entry.counts.opens += 1;
    if uses_shared_memory && entry.holds == 0 {
        entry.counts.opens_without_hold += 1;
    }
}

/// The opens of the catalogue at `database_path` (a data folder's
/// `hub.sqlite`) in this process so far (M08-T32).
pub fn catalogue_open_counts_at(database_path: &Path) -> CatalogueOpenCounts {
    catalogue_open_registry()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get(database_path)
        .map(|entry| entry.counts)
        .unwrap_or_default()
}

/// One idle read-only connection kept open for the start and the life of
/// Serve (M08-T32), so that every later open and close of the same catalogue
/// in this process reuses its shared-memory mapping instead of truncating and
/// rebuilding it. It holds no transaction: it blocks no writer and no
/// checkpoint.
pub struct CatalogueHold {
    database_path: PathBuf,
    _connection: Connection,
}

impl std::fmt::Debug for CatalogueHold {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("CatalogueHold")
            .field("database_path", &self.database_path)
            .finish_non_exhaustive()
    }
}

impl Drop for CatalogueHold {
    fn drop(&mut self) {
        let mut registry = catalogue_open_registry()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(entry) = registry.get_mut(&self.database_path) {
            entry.holds = entry.holds.saturating_sub(1);
        }
    }
}

/// What path admission found before a catalogue open.
enum CatalogueAdmission {
    Admitted,
    /// The data directory or the catalogue does not exist. An absent path is
    /// not an unsafe one: each opener answers it with the error it gave before
    /// admission ran first, and none of them creates anything for it.
    Absent(std::io::Error),
}

/// Resolve an immutable URI path without losing a held staging directory's
/// identity. On macOS, realpath cannot resolve children in the file-ID
/// namespace, although SQLite and the kernel can open them by that name.
pub(crate) fn immutable_catalogue_path(database_path: &Path) -> std::io::Result<PathBuf> {
    #[cfg(target_os = "macos")]
    if let Ok(relative) = database_path.strip_prefix("/.vol") {
        let mut components = relative.components();
        if let (Some(Component::Normal(device)), Some(Component::Normal(inode))) =
            (components.next(), components.next())
        {
            let root = Path::new("/.vol").join(device).join(inode);
            let suffix = components.as_path();
            if matches!(suffix.to_str(), Some("hub.sqlite" | "data/hub.sqlite"))
                && root.join(suffix).as_os_str() == database_path.as_os_str()
            {
                let metadata = fs::symlink_metadata(&root)?;
                let identity = format!("/.vol/{}/{}", metadata.dev(), metadata.ino());
                if root.as_os_str() == std::ffi::OsStr::new(&identity)
                    && validate_private_store_directory(&root).is_ok()
                    && database_path
                        .parent()
                        .is_some_and(|parent| validate_private_store_directory(parent).is_ok())
                    && fs::symlink_metadata(database_path)?.is_file()
                {
                    return Ok(database_path.to_path_buf());
                }
            }
        }
    }
    database_path.canonicalize()
}

/// Admit paths before SQLite can open the catalogue or its coordination files.
/// Readers never repair modes, and retained handles must recheck the root.
fn admit_catalogue_paths(database_path: &Path) -> Result<CatalogueAdmission, StoreError> {
    let data_dir = database_path
        .parent()
        .ok_or_else(|| StoreError::UnsafeSharedSqlite(database_path.to_path_buf()))?;
    if let Err(error) = fs::symlink_metadata(data_dir)
        && error.kind() == std::io::ErrorKind::NotFound
    {
        return Ok(CatalogueAdmission::Absent(error));
    }
    validate_private_store_directory(data_dir)
        .map_err(|()| StoreError::UnsafeDataDir(data_dir.to_path_buf()))?;
    let metadata = match fs::symlink_metadata(database_path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(CatalogueAdmission::Absent(error));
        }
        Err(error) => return Err(StoreError::InspectSharedSqlite(error)),
    };
    admit_shared_sqlite_file(
        database_path,
        &metadata,
        shared_sqlite_group_id(database_path)?,
        false,
    )?;
    admit_shared_sqlite_sidecars(database_path, false)?;
    Ok(CatalogueAdmission::Admitted)
}

/// The most an in-memory replay catalogue's main database may grow to.
const REPLAY_MAX_DATABASE_BYTES: i64 = 512 * 1024 * 1024;

impl HubStore {
    /// A new, migrated catalogue held only in memory, for an offline replay. It
    /// has no store behind it: no files, vault, settings or credentials. SQLite's
    /// temporary data, the migration's `VACUUM` copy included, stays in memory.
    /// A write past [`REPLAY_MAX_DATABASE_BYTES`] fails as a full database.
    pub(crate) fn open_replay_in_memory() -> Result<Connection, StoreError> {
        let connection = Connection::open_in_memory().map_err(StoreError::Open)?;
        connection
            .execute_batch(
                "
                PRAGMA temp_store = MEMORY;
                PRAGMA foreign_keys = ON;
                PRAGMA trusted_schema = OFF;
                ",
            )
            .map_err(StoreError::Configure)?;
        let page_size: i64 = connection
            .query_row("PRAGMA page_size", [], |row| row.get(0))
            .map_err(StoreError::Configure)?;
        let maximum_pages = REPLAY_MAX_DATABASE_BYTES / page_size;
        let _: i64 = connection
            .query_row(&format!("PRAGMA max_page_count = {maximum_pages}"), [], |row| {
                row.get(0)
            })
            .map_err(StoreError::Configure)?;
        migrate(&connection)?;
        Ok(connection)
    }

    pub fn initialize(data_dir: impl AsRef<Path>) -> Result<Self, StoreError> {
        Self::initialize_with_phases(data_dir, &mut |_| {})
    }

    /// [`Self::initialize`], calling `phase` once the migrations (with the
    /// identity tidy and the legacy binding recovery) are done, as
    /// `"migrations"`, and once the recovery sweeps are done, as
    /// `"recovery_sweeps"`: Serve logs each one's duration (M08-T32).
    pub fn initialize_with_phases(
        data_dir: impl AsRef<Path>,
        phase: &mut dyn FnMut(&'static str),
    ) -> Result<Self, StoreError> {
        let data_dir = data_dir.as_ref();
        let data_dir_was_absent = !data_dir.exists();
        crate::platform::private_directory::create_directory_all_durably(data_dir).map_err(StoreError::CreateDataDir)?;
        // New roots receive the private one-user mode; existing roots must
        // already satisfy the same owner/mode contract or startup fails closed.
        if data_dir_was_absent {
            fs::set_permissions(
                data_dir,
                fs::Permissions::from_mode(SHARED_DATA_DIRECTORY_MODE),
            )
            .map_err(StoreError::ProtectDataDir)?;
        }
        validate_private_store_directory(data_dir)
            .map_err(|()| StoreError::UnsafeDataDir(data_dir.to_path_buf()))?;
        // On macOS an inherited access entry can let other users in although the
        // mode is 0700. Cleared here, once per start, before the catalogue is made.
        crate::platform::private_directory::clear_owned_directory_acl(data_dir)
            .map_err(|_| StoreError::UnsafeDataDir(data_dir.to_path_buf()))?;
        let packs_dir = data_dir.join("packs");
        if packs_dir.exists() {
            validate_private_store_directory(&packs_dir)
                .map_err(|()| StoreError::UnsafePacksDir(packs_dir.clone()))?;
        }

        let store = Self {
            credential_connection_taken: std::sync::Arc::default(),
            journal_prune_cursor: std::sync::Arc::default(),
            refresh_fence: RefreshFenceCapability::default(),
            #[cfg(test)]
            fixture_vault: Arc::default(),
            #[cfg(test)]
            test_retained_credential_connection: Arc::default(),
            #[cfg(test)]
            credential_blob_bytes_read: std::sync::Arc::default(),
            database_path: data_dir.join("hub.sqlite"),
            packs_dir: packs_dir.clone(),
            private_import_spool_dir: private_import_spool_root(data_dir),
            publication_lock_path: publication_lock_path(data_dir),
            immutable_snapshot: None,
            stream_audit_failed_cars: std::sync::Arc::default(),
            refresh_memory: std::sync::Arc::default(),
            oversized_routes: OversizedRoutes::default(),
            #[cfg(target_os = "linux")]
            recording_space: None,
            #[cfg(test)]
            stream_fault: Arc::new(Mutex::new(None)),
            #[cfg(test)]
            projection_state_detach_fault: Arc::new(Mutex::new(false)),
            #[cfg(test)]
            credential_write_hook: Arc::new(Mutex::new(None)),
            #[cfg(test)]
            sink_attempts: Arc::default(),
            #[cfg(test)]
            lineage_pack_hashes: Arc::new(Mutex::new(Vec::new())),
            #[cfg(test)]
            instrumentation: Arc::default(),
        };
        ensure_shared_sqlite_catalogue_file_with_repair(&store.database_path, false)?;
        let mut connection = store.open()?;
        let packs_dir_was_absent = !packs_dir.exists();
        crate::platform::private_directory::create_directory_all_durably(&packs_dir).map_err(StoreError::CreatePacksDir)?;
        if packs_dir_was_absent {
            fs::set_permissions(
                &packs_dir,
                fs::Permissions::from_mode(SHARED_DATA_DIRECTORY_MODE),
            )
            .map_err(StoreError::ProtectPacksDir)?;
        }
        validate_private_store_directory(&packs_dir)
            .map_err(|()| StoreError::UnsafePacksDir(packs_dir.clone()))?;
        crate::platform::private_directory::clear_owned_directory_acl(&packs_dir)
            .map_err(|_| StoreError::UnsafePacksDir(packs_dir.clone()))?;
        store.ensure_schema_22_noop_directory()?;
        migrate(&connection)?;
        // C6 R54, R57 (C6 section 7 item 11): the one-time identity tidy runs
        // here and nowhere else, on the read-write opening sequence that
        // migrates, after the last migration and before any collector, import,
        // publication, live-sync or HTTP work starts. A read-only open, a
        // diagnostic open and `open_existing` never reach it. Once its marker
        // row exists the call reads that row and nothing else.
        run_vehicle_identity_tidy(&mut connection, migration_clock_ms)?;
        ensure_installation_id(&connection)?;
        store.recover_legacy_v2_base_bindings(&mut connection)?;
        // Never discard a staged import while another process owns its
        // publication workflow. A busy gate makes startup retryable instead.
        let publication_gate = store.try_acquire_publication_gate()?;
        store.backfill_import_charge_history(&mut connection)?;
        phase("migrations");
        let reserved = handback_candidate_files_in(&connection)?;
        cleanup_pack_staging_with_reservations(store.packs_dir(), reserved.as_ref())?;
        store.recover_stale_import_projection_state_spools(&publication_gate, &connection)?;
        cleanup_abandoned_import_generations(&connection)?;
        phase("recovery_sweeps");
        Ok(store)
    }

    /// A catalogue connection for the commits that record that a refresh token was
    /// presented and what came back: the reservation (receipt, input fence and
    /// binding), the successor and the closing of an attempt, of Legacy and Fleet.
    /// Such a record is the only protection against presenting a consumed refresh
    /// token again, so on macOS, where a plain `fsync` does not flush the drive's
    /// cache, the connection asks SQLite for `F_FULLFSYNC` at commit and at
    /// checkpoint (`fullfsync`, `checkpoint_fullfsync`; B2 round 3, C5-R3-03). The
    /// cost is one cache flush per credential commit, which is rare (a refresh a few
    /// hours apart). Ordinary connections keep the cheaper default at commit, and
    /// every writable connection flushes at checkpoint (`configure`, B2 apply,
    /// R3C-02), so the frames of a credential commit that another connection's
    /// checkpoint copies into the database file reach the drive too.
    pub(crate) fn open_for_credential_commit(&self) -> Result<Connection, StoreError> {
        let connection = self.open()?;
        #[cfg(target_os = "macos")]
        configure_full_fsync(&connection)?;
        #[cfg(test)]
        record_credential_commit_pragmas(&connection)?;
        Ok(connection)
    }

    pub fn open(&self) -> Result<Connection, StoreError> {
        #[cfg(test)]
        StoreInstrumentation::bump(&self.instrumentation.writable_opens);
        note_catalogue_open(&self.database_path, true);
        if let CatalogueAdmission::Absent(error) = admit_catalogue_paths(&self.database_path)? {
            return Err(StoreError::InspectSharedSqlite(error));
        }
        let connection = Connection::open_with_flags(
            &self.database_path,
            OpenFlags::SQLITE_OPEN_READ_WRITE
                | OpenFlags::SQLITE_OPEN_URI
                | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .map_err(StoreError::Open)?;
        admit_writable_catalogue(&connection)?;
        ensure_shared_sqlite_catalogue_file(&self.database_path)?;
        admit_or_repair_shared_sqlite_sidecars(&self.database_path)?;
        configure(&connection)?;
        admit_or_repair_shared_sqlite_sidecars(&self.database_path)?;
        #[cfg(test)]
        let mut connection = connection;
        #[cfg(test)]
        self.watch_sink(&mut connection)?;
        Ok(connection)
    }

    /// Test only (B2 fix round, P3b fix 3, R-P3bF3-4): count what the connection
    /// attempts to mutate, at the SQLite boundary, whoever calls it and whether or not
    /// a guard was consulted: each statement that inserts, updates, deletes or changes
    /// the schema when it is prepared (the authorizer), and each row it changes (the
    /// update hook, which a cached statement reaches too). There is no commit hook, and
    /// a transaction's begin is not counted. The limit: a statement cached on a
    /// connection held across calls that changes no row would not be seen again; every
    /// `HubStore` call opens its own connection, so none is cached. The lease's own
    /// heartbeat is left out: the renewal and release semantics are fixed by the specs
    /// (C3 R8, R47; C5 R33a) and the renewal writes until it meets the fence.
    #[cfg(test)]
    fn watch_sink(&self, connection: &mut Connection) -> Result<(), StoreError> {
        use rusqlite::hooks::{AuthAction, Authorization};
        use std::sync::atomic::Ordering;
        const LEASE: &str = "supervised_collector_lease";
        if let Some(wait) = self.instrumentation.busy_timeout.get() { connection.busy_timeout(*wait).map_err(StoreError::Configure)?; }
        let attempts = Arc::clone(&self.sink_attempts);
        connection
            .authorizer(Some(move |context: rusqlite::hooks::AuthContext<'_>| {
                let counted = match context.action {
                    AuthAction::Select
                    | AuthAction::Read { .. }
                    | AuthAction::Function { .. }
                    | AuthAction::Recursive
                    | AuthAction::Pragma { .. }
                    | AuthAction::Transaction { .. }
                    | AuthAction::Savepoint { .. } => false,
                    AuthAction::Insert { table_name }
                    | AuthAction::Delete { table_name }
                    | AuthAction::Update { table_name, .. } => table_name != LEASE,
                    _ => true,
                };
                if counted {
                    attempts.fetch_add(1, Ordering::SeqCst);
                }
                Authorization::Allow
            }))
            .map_err(StoreError::Query)?;
        let attempts = Arc::clone(&self.sink_attempts);
        connection
            .update_hook(Some(move |_action, _database: &str, table: &str, _row| {
                if table != LEASE {
                    attempts.fetch_add(1, Ordering::SeqCst);
                }
            }))
            .map_err(StoreError::Query)?;
        Ok(())
    }

    /// Test only: how many mutations this store's connections have attempted so far.
    #[cfg(test)]
    pub(crate) fn sink_attempts(&self) -> usize {
        self.sink_attempts.load(std::sync::atomic::Ordering::SeqCst)
    }

    /// Schema 36 introduced immutable V2 projection bindings, but historical
    /// catalogues could already contain a V2 base when that table was created.
    /// Recover only from the stored base manifest and its content-addressed
    /// ordinal-zero car pack. Mutable source aliases, vehicle ownership and
    /// materialised lifecycle rows are deliberately outside this proof.
    fn recover_legacy_v2_base_bindings(
        &self,
        connection: &mut Connection,
    ) -> Result<(), StoreError> {
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(StoreError::Begin)?;
        let candidates = {
            let mut statement = transaction
                .prepare(
                    "SELECT base.vehicle_id, base.snapshot_id, base.base_sequence,
                            base.base_digest, base.packs_json,
                            manifest.vehicle_id, manifest.head_sequence, manifest.manifest_json,
                            head.base_snapshot_id, head.head_sequence,
                            head.head_digest, head.terminal_cursor
                       FROM sync_bases AS base
                       LEFT JOIN sync_manifests AS manifest
                         ON manifest.snapshot_id = base.snapshot_id
                       LEFT JOIN sync_heads AS head
                         ON head.vehicle_id = base.vehicle_id
                       LEFT JOIN v2_base_bindings AS binding
                         ON binding.vehicle_id = base.vehicle_id
                      WHERE binding.vehicle_id IS NULL
                      ORDER BY base.vehicle_id",
                )
                .map_err(StoreError::LineageCatalog)?;
            statement
                .query_map([], |row| {
                    Ok(LegacyV2BaseBindingCandidate {
                        vehicle_id: row.get(0)?,
                        snapshot_id: row.get(1)?,
                        base_sequence: row.get(2)?,
                        base_digest: row.get(3)?,
                        packs_json: row.get(4)?,
                        manifest_vehicle_id: row.get(5)?,
                        manifest_head_sequence: row.get(6)?,
                        manifest_json: row.get(7)?,
                        head_snapshot_id: row.get(8)?,
                        head_sequence: row.get(9)?,
                        head_digest: row.get(10)?,
                        terminal_cursor: row.get(11)?,
                    })
                })
                .map_err(StoreError::LineageCatalog)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(StoreError::LineageCatalog)?
        };

        let installation_id: String = transaction
            .query_row(
                "SELECT value FROM hub_metadata WHERE key = ?1",
                params![INSTALLATION_ID_KEY],
                |row| row.get(0),
            )
            .map_err(StoreError::InstallationIdentity)?;
        let installation_id = installation_id
            .parse::<Uuid>()
            .ok()
            .filter(|value| !value.is_nil())
            .ok_or(StoreError::InvalidStoredUuid("installation identity"))?;

        for candidate in candidates {
            let manifest_json = candidate
                .manifest_json
                .as_deref()
                .ok_or(StoreError::LineageCatalogConflict)?;
            let Some(base) = legacy_v2_base_description(manifest_json)? else {
                // Generic V1 lineage bases do not carry a projection binding.
                continue;
            };
            if base.installation_id != installation_id
                || candidate.vehicle_id != base.vehicle_id.to_string()
                || candidate.snapshot_id != base.snapshot_id.to_string()
                || candidate.manifest_vehicle_id.as_deref() != Some(candidate.vehicle_id.as_str())
                || u64::try_from(candidate.base_sequence).ok() != Some(base.base_sequence)
                || candidate.manifest_head_sequence != Some(candidate.base_sequence)
                || candidate.base_digest != base.base_digest.to_string()
            {
                return Err(StoreError::LineageCatalogConflict);
            }
            let stored_packs: Vec<TransportPack> = serde_json::from_slice(&candidate.packs_json)
                .map_err(StoreError::DeserializeManifest)?;
            if stored_packs != base.packs || stored_packs.is_empty() {
                return Err(StoreError::LineageCatalogConflict);
            }
            let head_sequence = candidate
                .head_sequence
                .and_then(|value| u64::try_from(value).ok())
                .ok_or(StoreError::LineageCatalogConflict)?;
            let head_digest = candidate
                .head_digest
                .as_deref()
                .ok_or(StoreError::LineageCatalogConflict)?
                .parse::<Sha256Digest>()
                .map_err(|_| StoreError::LineageCatalogConflict)?;
            let terminal_cursor = candidate
                .terminal_cursor
                .as_deref()
                .ok_or(StoreError::LineageCatalogConflict)?;
            let terminal_cursor: OpaqueCursor =
                serde_json::from_str(terminal_cursor).map_err(StoreError::DeserializeManifest)?;
            terminal_cursor
                .validate_shape()
                .map_err(StoreError::Manifest)?;
            if candidate.head_snapshot_id.as_deref() != Some(candidate.snapshot_id.as_str())
                || head_sequence < base.base_sequence
                || (head_sequence == base.base_sequence && head_digest != base.base_digest)
            {
                return Err(StoreError::LineageCatalogConflict);
            }
            for pack in &base.packs {
                let catalogued: Option<(String, i64, String, i64, i64)> = transaction
                    .query_row(
                        "SELECT snapshot_id, ordinal, relative_path,
                                compressed_bytes, uncompressed_bytes
                           FROM sync_packs WHERE sha256 = ?1",
                        params![pack.sha256.to_string()],
                        |row| {
                            Ok((
                                row.get(0)?,
                                row.get(1)?,
                                row.get(2)?,
                                row.get(3)?,
                                row.get(4)?,
                            ))
                        },
                    )
                    .optional()
                    .map_err(StoreError::LineageCatalog)?;
                let expected = (
                    pack.snapshot_id.to_string(),
                    i64::from(pack.ordinal),
                    pack.relative_path.clone(),
                    i64::try_from(pack.compressed_bytes)
                        .map_err(|_| StoreError::PackSizeTooLarge)?,
                    i64::try_from(pack.uncompressed_bytes)
                        .map_err(|_| StoreError::PackSizeTooLarge)?,
                );
                if catalogued.as_ref() != Some(&expected) {
                    return Err(StoreError::LineageCatalogConflict);
                }
            }

            let selected_car_id = self.inspect_legacy_v2_base_car_pack(
                base.packs
                    .first()
                    .ok_or(StoreError::LineageCatalogConflict)?,
                &base,
            )?;
            let binding = ProjectionBinding {
                installation_id: base.installation_id,
                account_id: base.account_id,
                vehicle_id: base.vehicle_id,
                generation: base.generation,
                selected_car_id,
            };
            record_immutable_v2_base_binding_values_in_transaction(
                &transaction,
                base.vehicle_id,
                base.snapshot_id,
                &binding,
            )?;
        }
        transaction.commit().map_err(StoreError::LineageCatalog)
    }

    /// Open an existing live Hub catalogue without creating directories,
    /// migrating schema, or issuing mutating SQL. SQLite may still create WAL
    /// coordination files while observing a concurrently active catalogue.
    pub fn open_read_only(data_dir: impl AsRef<Path>) -> Result<Self, StoreError> {
        Self::open_read_only_with_mode(data_dir.as_ref(), false, false)
    }

    /// Open an already-migrated live catalogue for a short local control
    /// transaction without taking the long-lived collector process lock.
    pub fn open_existing(data_dir: impl AsRef<Path>) -> Result<Self, StoreError> {
        Self::open_read_only_with_mode(data_dir.as_ref(), false, false)
    }

    /// Open a byte-stable immutable snapshot for operator diagnosis. This
    /// refuses a pending WAL and must be followed by
    /// [`Self::verify_immutable_snapshot_unchanged`] before reporting success.
    pub fn open_immutable_read_only(data_dir: impl AsRef<Path>) -> Result<Self, StoreError> {
        Self::open_read_only_with_mode(data_dir.as_ref(), true, false)
    }

    /// Admit a standalone catalogue within the supported schema range before
    /// startup. Consumers still require a fully migrated schema.
    #[cfg(any(test, target_os = "macos"))]
    pub(crate) fn preflight_standalone_schema_read_only(data_dir: &Path) -> Result<(), StoreError> {
        Self::open_read_only_with_mode(data_dir, false, true).map(|_| ())
    }

    /// Open the catalogue of a Hub that is about to start, before its
    /// migrations run, to read its installation id. Admits any schema from
    /// `MIN_STORE_VERSION` to the head (the migration candidates), and still
    /// refuses a wrong application id, a newer schema and an unreadable file.
    pub(crate) fn open_migration_candidate_read_only(data_dir: &Path) -> Result<Self, StoreError> {
        Self::open_read_only_with_mode(data_dir, false, true)
    }

    fn open_read_only_with_mode(
        data_dir: &Path,
        immutable: bool,
        standalone_migration_candidate: bool,
    ) -> Result<Self, StoreError> {
        let database_path = data_dir.join("hub.sqlite");
        // An absent path falls through: the immutable fingerprint and the
        // read-only open below refuse it with their own errors, creating nothing.
        let _ = admit_catalogue_paths(&database_path)?;
        let immutable_snapshot = if immutable {
            Some(immutable_catalogue_fingerprint(&database_path)?)
        } else {
            None
        };
        let store = Self {
            credential_connection_taken: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(
                true,
            )),
            journal_prune_cursor: std::sync::Arc::default(),
            refresh_fence: RefreshFenceCapability::default(),
            #[cfg(test)]
            fixture_vault: Arc::default(),
            #[cfg(test)]
            test_retained_credential_connection: Arc::default(),
            #[cfg(test)]
            credential_blob_bytes_read: std::sync::Arc::default(),
            database_path,
            packs_dir: data_dir.join("packs"),
            private_import_spool_dir: private_import_spool_root(data_dir),
            publication_lock_path: publication_lock_path(data_dir),
            immutable_snapshot,
            stream_audit_failed_cars: std::sync::Arc::default(),
            refresh_memory: std::sync::Arc::default(),
            oversized_routes: OversizedRoutes::default(),
            #[cfg(target_os = "linux")]
            recording_space: None,
            #[cfg(test)]
            stream_fault: Arc::new(Mutex::new(None)),
            #[cfg(test)]
            projection_state_detach_fault: Arc::new(Mutex::new(false)),
            #[cfg(test)]
            credential_write_hook: Arc::new(Mutex::new(None)),
            #[cfg(test)]
            sink_attempts: Arc::default(),
            #[cfg(test)]
            lineage_pack_hashes: Arc::new(Mutex::new(Vec::new())),
            #[cfg(test)]
            instrumentation: Arc::default(),
        };
        let connection = store.open_read_only_connection()?;
        let application_id: i32 = connection
            .query_row("PRAGMA application_id", [], |row| row.get(0))
            .map_err(StoreError::Query)?;
        if application_id != APPLICATION_ID {
            return Err(StoreError::InvalidApplicationId(application_id));
        }
        let version = schema_version(&connection)?;
        admit_store_version(version, SCHEMA_VERSION)?;
        // A newer head does not retire the supported floor on pre-rung opens.
        // A v79 store (credential format complete, before the import seam
        // rung) is what an updated Hub holds until its first writable open; it
        // lacks only the two empty seam tables, which no read-only route reads,
        // so status and diagnosis lanes open it rather than refuse it. A v80
        // store (before the import state compaction rung, M08-T30) differs
        // only in the state rows' entity text and index, which no reader uses.
        // A store below the head also lacks only the empty drive repair tables
        // (M03-T26), which only the repair APIs read. Versions 81 and 82 are
        // not in this set: the v82 rung adds the collector retry columns the
        // readiness and scheduler lanes read, absent at v81. Start's
        // `preflight` reads none of them and opens as a migration candidate.
        // A v83 store (the head before the charge continuity rung) lacks only
        // the charge row's nullable `continues_plug_in` column, which only the
        // writable charge close and cost fill read.
        // A v84 store also lacks the owner price marker used by import and
        // manual pricing writes.
        if version != SCHEMA_VERSION
            && version != MIN_STORE_VERSION
            && version != CREDENTIAL_FORMAT_SCHEMA_VERSION
            && version != SEAM_SCHEMA_VERSION
            && version != DRIVE_REPAIR_SCHEMA_VERSION
            && version != CHARGE_CONTINUITY_SCHEMA_VERSION
            && !standalone_migration_candidate
        {
            return Err(StoreError::UnsupportedSchema(version));
        }
        Ok(store)
    }

    fn open_read_only_connection(&self) -> Result<Connection, StoreError> {
        #[cfg(test)]
        StoreInstrumentation::bump(&self.instrumentation.read_only_opens);
        // An immutable open reads no shared memory.
        note_catalogue_open(&self.database_path, self.immutable_snapshot.is_none());
        // An absent path falls through to SQLite's read-only open, which refuses
        // it without creating the catalogue or a coordination file.
        let _ = admit_catalogue_paths(&self.database_path)?;
        let mut connection = if self.immutable_snapshot.is_some() {
            let path = immutable_catalogue_path(&self.database_path)
                .map_err(StoreError::ResolveCataloguePath)?;
            let mut uri = url::Url::from_file_path(&path)
                .map_err(|()| StoreError::InvalidCataloguePath)?;
            uri.set_query(Some("immutable=1&mode=ro"));
            Connection::open_with_flags(
                uri.as_str(),
                OpenFlags::SQLITE_OPEN_READ_ONLY
                    | OpenFlags::SQLITE_OPEN_URI
                    | OpenFlags::SQLITE_OPEN_NO_MUTEX,
            )
            .map_err(StoreError::Open)?
        } else {
            Connection::open_with_flags(
                &self.database_path,
                OpenFlags::SQLITE_OPEN_READ_ONLY
                    | OpenFlags::SQLITE_OPEN_NO_MUTEX,
            )
            .map_err(StoreError::Open)?
        };
        configure_read_only(&connection)?;
        crate::platform::build_stop::HandbackBuildStop::watch_sql(&mut connection)
            .map_err(StoreError::Configure)?;
        Ok(connection)
    }

    /// Prove that the immutable catalogue diagnosed by `doctor` was not stale
    /// or raced by a writer while its checks were running.
    pub fn verify_immutable_snapshot_unchanged(&self) -> Result<(), StoreError> {
        let expected = self
            .immutable_snapshot
            .as_ref()
            .ok_or(StoreError::ImmutableSnapshotRequired)?;
        let actual = immutable_catalogue_fingerprint(&self.database_path)?;
        if &actual == expected {
            Ok(())
        } else {
            Err(StoreError::CatalogueChangedDuringImmutableCheck)
        }
    }

    pub fn database_path(&self) -> &Path {
        &self.database_path
    }

    /// This catalogue's opens in this process so far (M08-T32).
    pub fn catalogue_open_counts(&self) -> CatalogueOpenCounts {
        catalogue_open_counts_at(&self.database_path)
    }

    /// Keep one idle connection to this catalogue open until the hold is
    /// dropped (M08-T32). Its first read maps the shared memory, which the
    /// later opens of this process then reuse. Serve holds its writable
    /// store's catalogue; an immutable snapshot reads no shared memory.
    pub fn hold_catalogue(&self) -> Result<CatalogueHold, StoreError> {
        let connection = self.open_read_only_connection()?;
        let _: i64 = connection
            .query_row("SELECT COUNT(*) FROM sqlite_master", [], |row| row.get(0))
            .map_err(StoreError::Query)?;
        catalogue_open_registry()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .entry(self.database_path.clone())
            .or_default()
            .holds += 1;
        Ok(CatalogueHold {
            database_path: self.database_path.clone(),
            _connection: connection,
        })
    }

    /// Finish a short-lived writer command with a byte-stable catalogue that
    /// immutable `doctor` and service preflight can inspect immediately.
    pub fn checkpoint_catalogue_for_immutable_read(&self) -> Result<(), StoreError> {
        let connection = self.open()?;
        Self::truncate_catalogue_wal(&connection)
    }

    fn truncate_catalogue_wal(connection: &Connection) -> Result<(), StoreError> {
        let (busy, log_frames, checkpointed): (i64, i64, i64) = connection
            .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?))
            })
            .map_err(StoreError::CatalogueCheckpoint)?;
        if busy != 0 || log_frames != checkpointed {
            return Err(StoreError::CatalogueCheckpointIncomplete);
        }
        Ok(())
    }
}

/// The staging cleaner sweeps the whole directory. Defer it when a handback
/// may still be writing there. The next handback clears dead reservations.
fn cleanup_pack_staging_with_reservations(
    packs_dir: &Path,
    reserved: Option<&HashSet<PathBuf>>,
) -> Result<(usize, u64), StoreError> {
    let Some(reserved) = reserved else {
        return Ok((0, 0));
    };
    if reserved.iter().any(|path| path.starts_with(".staging")) {
        return Ok((0, 0));
    }
    let (staged, bytes) =
        cleanup_stale_pack_staging(packs_dir).map_err(StoreError::PackStartupRepair)?;
    let (decoded, freed) = cleanup_lineage_inspections(packs_dir, reserved)?;
    Ok((staged + decoded, bytes.saturating_add(freed)))
}

/// Startup and repair already own the publication gate. Never wait for a
/// verifier while holding it. A busy directory is retried on the next pass.
fn cleanup_lineage_inspections(
    packs: &Path,
    reserved: &HashSet<PathBuf>,
) -> Result<(usize, u64), StoreError> {
    let Some(root) = open_pack_tree_directory(None, "", packs)? else {
        return Ok((0, 0));
    };
    let inspect = |source: Errno| StoreError::InspectCatalogPack {
        path: packs.to_path_buf(),
        source: source.into(),
    };
    match flock(&*root, FlockOperation::NonBlockingLockExclusive) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => return Ok((0, 0)),
        Err(error) => return Err(inspect(error)),
    }
    let mut count = 0;
    let mut freed = 0_u64;
    for entry in Dir::read_from(&*root).map_err(inspect)? {
        let entry = entry.map_err(inspect)?;
        let Ok(name) = entry.file_name().to_str() else {
            continue;
        };
        if !LineagePackInspection::owns_name(name) || reserved.contains(Path::new(name)) {
            continue;
        }
        let stat = match statat(&*root, name, AtFlags::SYMLINK_NOFOLLOW) {
            Ok(stat) => stat,
            Err(Errno::NOENT) => continue,
            Err(error) => return Err(inspect(error)),
        };
        if !FileType::from_raw_mode(stat.st_mode).is_file()
            || stat.st_uid != rustix::process::geteuid().as_raw()
            || stat.st_nlink != 1
            || stat.st_mode & 0o7777 != 0o600
        {
            continue;
        }
        let path = packs.join(name);
        crate::platform::file_attempts::note(&path);
        match unlinkat(&*root, name, AtFlags::empty()) {
            Ok(()) => {
                count += 1;
                freed = freed.saturating_add(u64::try_from(stat.st_size).unwrap_or(0));
            }
            Err(Errno::NOENT) => continue,
            Err(source) => {
                return Err(StoreError::CleanupUnpublishedPack {
                    path,
                    source: source.into(),
                });
            }
        }
    }
    if count != 0 {
        crate::platform::file_attempts::note(packs);
        rustix::fs::fsync(&*root).map_err(inspect)?;
    }
    Ok((count, freed))
}

#[cfg(test)]
thread_local! {
    /// `(fullfsync, checkpoint_fullfsync)` as each credential-commit connection of
    /// this thread had them when it was handed out (test observation only).
    pub(crate) static CREDENTIAL_COMMIT_PRAGMAS: std::cell::RefCell<Vec<(i64, i64)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

#[cfg(test)]
fn record_credential_commit_pragmas(connection: &Connection) -> Result<(), StoreError> {
    let read = |name: &str| -> Result<i64, StoreError> {
        connection
            .query_row(&format!("PRAGMA {name}"), [], |row| row.get(0))
            .map_err(StoreError::Query)
    };
    let seen = (read("fullfsync")?, read("checkpoint_fullfsync")?);
    CREDENTIAL_COMMIT_PRAGMAS.with(|cell| cell.borrow_mut().push(seen));
    Ok(())
}

#[cfg(test)]
mod maintenance_tests {
    use super::*;
    use crate::import::source_db::importer::HandbackRunFile;

    fn reserve(
        store: &HubStore,
        run: &crate::import::source_db::importer::HandbackRunGuard<'_>,
        gate: &PublicationGate,
        files: Vec<PathBuf>,
    ) {
        store
            .record_handback_candidate(
                run,
                gate,
                Uuid::new_v4(),
                &HandbackCandidate {
                    run_id: Uuid::new_v4(),
                    started_at_ms: 1,
                    files,
                },
            )
            .expect("reserve candidate names");
    }

    fn write_pack(store: &HubStore, directory: &str, bytes: &[u8]) -> (Sha256Digest, PathBuf) {
        let digest = Sha256Digest::of_bytes(bytes);
        let relative = Path::new(directory).join(format!("{digest}.sqlite.zst"));
        let path = store.packs_dir().join(&relative);
        fs::create_dir_all(path.parent().expect("pack directory")).expect("create pack directory");
        fs::write(&path, bytes).expect("write synthetic pack");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).expect("pack mode");
        (digest, relative)
    }

    fn write_scratch(store: &HubStore, relative: &Path) {
        let path = store.packs_dir().join(relative);
        fs::DirBuilder::new()
            .mode(0o700)
            .recursive(true)
            .create(path.parent().expect("staging directory"))
            .expect("create staging directory");
        fs::write(&path, b"scratch").expect("write scratch data");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).expect("scratch mode");
    }

    #[test]
    fn pg3_repair_preserves_live_candidate_pack_paths() {
        let home = crate::private_tempdir().expect("private test store");
        let store = HubStore::initialize(home.path()).expect("initialise");
        let lock = HandbackRunFile::open(home.path()).expect("run lock");
        let run = lock.try_acquire().expect("try lock").expect("run held");
        let gate = store.try_acquire_publication_gate().expect("gate");
        let (_, legacy) = write_pack(&store, "", b"legacy candidate");
        let (_, object) = write_pack(&store, "sha256", b"object candidate");
        let (_, orphan) = write_pack(&store, "", b"object candidate");
        let scratch = PathBuf::from(format!(".staging/{}.physical-scan.sqlite.tmp", Uuid::new_v4()));
        reserve(
            &store,
            &run,
            &gate,
            vec![legacy.clone(), object.clone(), scratch.clone()],
        );
        drop(gate);
        write_scratch(&store, &scratch);

        let report = store.repair().expect("repair");
        assert_eq!(report.orphaned_packs_removed, 1);
        assert_eq!(report.freed_bytes, 16);
        assert_eq!(
            fs::read(store.packs_dir().join(legacy)).expect("reserved legacy path"),
            b"legacy candidate",
        );
        assert_eq!(
            fs::read(store.packs_dir().join(object)).expect("reserved object path"),
            b"object candidate",
        );
        assert!(!store.packs_dir().join(orphan).exists());
        assert_eq!(
            fs::read(store.packs_dir().join(scratch)).expect("reserved scratch path"),
            b"scratch",
        );
    }

    #[test]
    fn pg3_startup_staging_cleanup_resumes_after_the_candidate_is_swept() {
        let home = crate::private_tempdir().expect("private test store");
        let store = HubStore::initialize(home.path()).expect("initialise");
        let lock = HandbackRunFile::open(home.path()).expect("run lock");
        let run = lock.try_acquire().expect("try lock").expect("run held");
        let gate = store.try_acquire_publication_gate().expect("gate");
        let held = PathBuf::from(format!(".staging/{}.projection.sqlite.tmp", Uuid::new_v4()));
        let orphan = PathBuf::from(format!(".staging/{}.projection.zst.tmp", Uuid::new_v4()));
        let unrelated = Path::new(".staging/unrelated.txt");
        reserve(&store, &run, &gate, vec![held.clone()]);
        drop(gate);
        for path in [held.as_path(), orphan.as_path(), unrelated] {
            write_scratch(&store, path);
        }

        let restarted = HubStore::initialize(home.path()).expect("open during a live candidate");
        assert_eq!(
            fs::read(restarted.packs_dir().join(&held)).expect("reserved scratch"),
            b"scratch",
        );
        assert!(restarted.packs_dir().join(&orphan).exists());

        drop(run);
        crate::runtime::operator::authority::publish_window_after_handback(home.path());
        assert!(!restarted.has_handback_candidates().expect("candidate marker"));
        assert!(!restarted.packs_dir().join(held).exists());
        assert!(restarted.packs_dir().join(&orphan).exists());
        let restarted = HubStore::initialize(home.path()).expect("open after candidate sweep");
        assert!(!restarted.packs_dir().join(orphan).exists());
        assert_eq!(
            fs::read(restarted.packs_dir().join(unrelated)).expect("unrelated staging file"),
            b"scratch",
        );
    }

    #[test]
    fn pg3_existing_store_recovers_an_incompatible_handback_marker() {
        let home = crate::private_tempdir().expect("private test store");
        let store = HubStore::initialize(home.path()).expect("initialise");
        let (digest, relative) = write_pack(&store, "sha256", b"unowned pack");
        let pack = store.packs_dir().join(relative);
        let scratch =
            PathBuf::from(format!(".staging/{}.projection.sqlite.tmp", Uuid::new_v4()));
        write_scratch(&store, &scratch);
        {
            let _gate = store.try_acquire_publication_gate().expect("gate");
            let key = format!("{HANDBACK_CANDIDATE_PREFIX}{}", Uuid::new_v4());
            let value = serde_json::json!({
                "run_id": Uuid::new_v4(),
                "started_at_ms": 1,
                "files": ["future-staging/working.sqlite"]
            });
            store
                .open()
                .expect("catalogue")
                .execute("INSERT INTO hub_metadata (key, value) VALUES (?1, ?2)", params![key, value.to_string()])
                .expect("marker from a newer build");
        }
        drop(store);

        let store = HubStore::initialize(home.path()).expect("startup with incompatible marker");
        assert!(store.packs_dir().join(&scratch).exists());
        assert!(store.has_handback_candidates().expect("marker retained"));
        assert_eq!(store.repair().expect("repair").orphaned_packs_removed, 0);
        assert_eq!(store.storage_census().expect("census").total.reclaimable_files, 0);
        assert_eq!(store.reclaim_storage().expect("reclaim").reclaimed_files, 0);
        {
            let gate = store.try_acquire_publication_gate().expect("gate");
            assert_eq!(
                store.remove_unretained_pack(&gate, digest, &pack).expect("safe pack cleanup"),
                PackCleanupOutcome::Retained,
            );
        }
        assert!(pack.exists());
        assert!(store.packs_dir().join(&scratch).exists());

        crate::runtime::operator::authority::publish_window_after_handback(home.path());
        assert!(!store.has_handback_candidates().expect("dead marker cleared"));
        assert!(pack.exists());
        assert!(store.packs_dir().join(&scratch).exists());
        let store = HubStore::initialize(home.path()).expect("startup after sweep");
        assert!(!store.packs_dir().join(&scratch).exists());
        assert_eq!(store.reclaim_storage().expect("ordinary reclaim").reclaimed_files, 1);
        assert!(!pack.exists());
    }

    #[test]
    fn pg3_unretained_pack_cleanup_respects_live_candidate_paths() {
        let home = crate::private_tempdir().expect("private test store");
        let store = HubStore::initialize(home.path()).expect("initialise");
        let lock = HandbackRunFile::open(home.path()).expect("run lock");
        let run = lock.try_acquire().expect("try lock").expect("run held");
        let gate = store.try_acquire_publication_gate().expect("gate");
        let (held_digest, held) = write_pack(&store, "sha256", b"reserved");
        let (orphan_digest, orphan) = write_pack(&store, "sha256", b"orphan");
        let (_, legacy) = write_pack(&store, "", b"orphan");
        reserve(&store, &run, &gate, vec![held.clone(), legacy.clone()]);

        let held = store.packs_dir().join(held);
        let orphan = store.packs_dir().join(orphan);
        assert_eq!(
            store
                .remove_unretained_pack(&gate, held_digest, &held)
                .expect("held pack cleanup"),
            PackCleanupOutcome::Retained,
        );
        assert_eq!(fs::read(held).expect("reserved object bytes"), b"reserved");
        assert_eq!(
            store
                .remove_unretained_pack(&gate, orphan_digest, &orphan)
                .expect("orphan cleanup"),
            PackCleanupOutcome::Removed,
        );
        assert!(!orphan.exists());
        assert_eq!(
            fs::read(store.packs_dir().join(legacy)).expect("reserved legacy path"),
            b"orphan",
        );
    }
}
