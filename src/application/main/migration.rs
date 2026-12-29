// SPDX-License-Identifier: AGPL-3.0-only

#[cfg(unix)]
fn collector_can_start(
    store: &HubStore,
    config: &HubConfig,
) -> Result<bool, Box<dyn std::error::Error>> {
    let credentials = tesatlas_hub::auth::credential_sign_in::credential_status(store, &config.data_dir, current_epoch_ms()?)?;
    // Only a pair admitted at load (the Hub's own login) can start collection.
    let slot = match config.collector.provider {
        CollectorProvider::Legacy => &credentials.legacy_credentials,
        CollectorProvider::Fleet => &credentials.fleet_credentials,
    };
    let credentials_present = slot.present
        && !matches!(slot.store_state, "source_credential_disabled" | "unknown_origin");
    Ok(config.collector.interval_seconds > 0
        && !store.configured_tesla_vehicles()?.is_empty()
        && credentials_present)
}

fn default_config_path() -> PathBuf {
    #[cfg(target_os = "macos")]
    if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home)
            .join("Library")
            .join("Application Support")
            .join("Tesatlas Hub")
            .join("config.toml");
    }
    #[cfg(target_os = "linux")]
    return PathBuf::from("/etc/tesatlas-hub/config.toml");
    #[cfg(not(target_os = "linux"))]
    PathBuf::from("config.toml")
}

#[cfg(unix)]
struct MacMigrationInput<'a> {
    config_path: &'a Path,
    source_url: &'a str,
    car_id: i64,
    source_key: Option<&'a str>,
    new_import_source: bool,
    postgres_password_file: &'a Path,
    history_only: bool,
    encryption_key_file: Option<&'a Path>,
    access_token_file: Option<&'a Path>,
    refresh_token_file: Option<&'a Path>,
    online_snapshot: bool,
    preserve_existing_credentials: bool,
}

#[cfg(unix)]
fn validate_history_only_config(config: &HubConfig) -> Result<(), Box<dyn std::error::Error>> {
    if config.collector.interval_seconds != 0
        || config.collector.fleet_telemetry.is_some()
        || config.collector.legacy_auth.enabled
    {
        return Err(
            "history-only import requires every collector and Legacy auth path disabled".into(),
        );
    }
    Ok(())
}

#[cfg(unix)]
const MAX_MIGRATION_POSTGRES_PASSWORD_BYTES: usize = 4 * 1024;
#[cfg(unix)]
const MAX_MIGRATION_POSTGRES_PASSWORD_FILE_BYTES: usize = MAX_MIGRATION_POSTGRES_PASSWORD_BYTES + 2;
#[cfg(all(test, target_os = "macos"))]
const MAX_MIGRATION_TOKEN_BYTES: usize =
    tesatlas_hub::source_token_envelope::MAX_TOKEN_PLAINTEXT_BYTES;
#[cfg(all(test, target_os = "macos"))]
const MAX_MIGRATION_TOKEN_FILE_BYTES: usize = MAX_MIGRATION_TOKEN_BYTES + 2;
#[cfg(all(test, target_os = "macos"))]
const MAX_MIGRATION_ENCRYPTION_KEY_BYTES: usize = 16 * 1024;

#[cfg(unix)]
fn migration_stop_confirmed(answer: &str) -> bool {
    matches!(answer.trim(), "y" | "Y")
}

#[cfg(target_os = "macos")]
fn macos_migration_start_request() -> serde_json::Value {
    serde_json::json!({
        "serviceStartRequested": true,
        "next": "open Tesatlas Hub.app and choose Start Hub",
    })
}

#[cfg(unix)]
fn migration_start_requested(answer: &str) -> bool {
    matches!(answer.trim(), "y" | "Y")
}

#[cfg(unix)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MigrationSecretReadError {
    Read,
    UnsafeFile,
    IdentityChanged,
    TooLarge,
}

#[cfg(unix)]
impl std::fmt::Display for MigrationSecretReadError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::Read => "cannot read secret",
            Self::UnsafeFile => "secret file is unsafe",
            Self::IdentityChanged => "secret file changed while reading",
            Self::TooLarge => "secret exceeds the fixed size limit",
        })
    }
}

#[cfg(unix)]
impl std::error::Error for MigrationSecretReadError {}

#[cfg(all(unix, test))]
thread_local! {
    /// The source's rows and the volume's free bytes, in place of reading
    /// either; the source is then not contacted before the store.
    static INJECTED_MIGRATION_ROOM: std::cell::Cell<
        Option<(tesatlas_hub::runtime::history_rebuild::LiveSourceRows, u64)>,
    > = const { std::cell::Cell::new(None) };
}

/// Refuses an import that cannot fit, before a store or key is created. Only
/// the selected car's exact count may refuse: the catalogue estimate counts
/// every car, and a source that answers neither is reported by the import
/// itself. `Ok` carries the warning of an import that starts with less than
/// its full figure. Each step of the import still checks its own room.
#[cfg(unix)]
fn migration_room_refusal(
    rows: tesatlas_hub::runtime::history_rebuild::LiveSourceRows,
    history_only: bool,
    repeat: bool,
    minimum_free_bytes: u64,
    data_dir: &Path,
    probe: impl FnOnce(&Path) -> Option<u64>,
) -> Result<Option<String>, tesatlas_hub::runtime::operator::admission::OperatorRefusal> {
    use tesatlas_hub::runtime::{
        history_rebuild::{LiveSourceRows, check_start_room},
        history_refresh::HistoryRefreshReason,
        import_room::import_space_need,
    };
    let Some(count) = rows.rows() else {
        return Ok(None);
    };
    let need = import_space_need(count, history_only, repeat, minimum_free_bytes);
    let available = match check_start_room(probe, data_dir, need.refuse_below_bytes) {
        Ok(available) if available < need.full_bytes => {
            return Ok(Some(format!(
                "the import of {count} source rows starts with {available} bytes free: it needs at least {} and can need up to {} if the history changed; running short then publishes nothing and keeps the published history",
                need.refuse_below_bytes, need.full_bytes
            )));
        }
        Ok(_) => return Ok(None),
        Err(available) => available,
    };
    let required = need.refuse_below_bytes;
    if let LiveSourceRows::Estimated(_) = rows {
        return Ok(Some(format!(
            "the selected car's rows could not be counted; PostgreSQL's estimate of every car's rows ({count}) needs {required} bytes and {available} are available, so the import starts and checks its room again as it runs"
        )));
    }
    Err(tesatlas_hub::runtime::operator::admission::OperatorRefusal::new(
        HistoryRefreshReason::InsufficientFreeSpace.as_str(),
        format!(
            "the import of {count} source rows needs {required} bytes free in {} and {available} are available; no store or key was created and no history was changed. Make room and run it again",
            data_dir.display()
        ),
    ))
}

#[cfg(unix)]
#[cfg(test)]
async fn run_macos_migration(
    admission: &std::sync::Arc<AdmittedUserHub>,
    input: MacMigrationInput<'_>,
) -> Result<bool, Box<dyn std::error::Error>> {
    run_macos_migration_prepared(admission, input, None, false).await
}

#[cfg(unix)]
async fn run_macos_migration_prepared(
    admission: &std::sync::Arc<AdmittedUserHub>,
    MacMigrationInput {
        config_path,
        source_url,
        car_id,
        source_key,
        new_import_source,
        postgres_password_file,
        history_only,
        encryption_key_file,
        access_token_file,
        refresh_token_file,
        online_snapshot,
        preserve_existing_credentials,
    }: MacMigrationInput<'_>,
    mut prepared_key: Option<zeroize::Zeroizing<Vec<u8>>>,
    replace_credentials: bool,
) -> Result<bool, Box<dyn std::error::Error>> {
    if car_id <= 0 {
        return Err("--car-id must be a positive source car id".into());
    }
    // Source credentials are disabled: a source key or token input is refused
    // before any path is opened, the configuration is read or the store is
    // touched. Migration imports history only and never changes the Hub's
    // own sign-in.
    if encryption_key_file.is_some()
        || access_token_file.is_some()
        || refresh_token_file.is_some()
        || prepared_key.take().is_some()
        || replace_credentials
    {
        return Err(tesatlas_hub::auth::credential_sign_in::source_credential_disabled().into());
    }
    if history_only && (!online_snapshot || preserve_existing_credentials) {
        return Err(
            "history-only import requires --online-snapshot and no Tesla credential flags".into(),
        );
    }

    let config = HubConfig::load(config_path)?;
    if config.is_history_only() {
        if !history_only {
            return Err(history_only_refusal().into());
        }
        tesatlas_hub::platform::start_preflight::preflight_history_only(&config)?;
    }
    let import_source_key =
        migration_source_key(source_key, config.import_source.source_key.as_deref());
    tesatlas_hub::config::validate_import_source_key(import_source_key)?;
    if history_only {
        validate_history_only_config(&config)?;
    }
    admission.assert_sensitive_access()?;
    admission.assert_store_path(&config.data_dir)?;
    HubStore::preflight_import_source_key(&config.data_dir, import_source_key, new_import_source)?;
    let source = ReadOnlySource::parse(source_url)?;
    if history_only && !config.is_history_only() && !source.is_loopback() {
        return Err("history-only import requires a numeric loopback PostgreSQL source".into());
    }
    let source = if config.is_history_only() {
        source.require_history_role()
    } else {
        source
    };
    let postgres_password = read_migration_postgres_password(postgres_password_file)?;
    let mut limits = config.import_source.read_limits()?;
    let profile = derive_effective_import_profile(
        limits.parallel_copy_lanes,
        &config.import_source.performance_profile,
        &config.data_dir,
    )?;
    limits.parallel_copy_lanes = profile.parallel_copy_lanes;
    #[cfg(test)]
    let injected = INJECTED_MIGRATION_ROOM.take();
    #[cfg(not(test))]
    let injected: Option<(tesatlas_hub::runtime::history_rebuild::LiveSourceRows, u64)> = None;
    // Admit the source and the selected car before any Hub target state
    // exists: a refused source leaves no store, credential vault or cursor
    // key behind. The capture admits the source again in its own snapshot.
    if injected.is_none() {
        let compatibility = check_source_history_compatibility(&source, &postgres_password, car_id, limits).await;
        if config.is_history_only() {
            compatibility.map_err(|error| format!("history source {import_source_key}: {error}"))?;
        } else {
            compatibility?;
        }
    }
    // The room for the whole import, also before any Hub target state.
    let repeat = config.is_history_only()
        && HubStore::has_committed_import_head(&config.data_dir, import_source_key, car_id)?;
    let rows = match injected {
        Some((rows, _)) => rows,
        None => {
            tesatlas_hub::runtime::history_rebuild::read_import_source_rows(&source, &postgres_password, car_id, limits)
                .await
        }
    };
    // What a killed import left goes before this one stages anything.
    let reclaimable = tesatlas_hub::source_db_import::interrupted_import_bytes(&config.data_dir);
    let probe = |path: &Path| {
        match injected {
            Some((_, available)) => Some(available),
            None => tesatlas_hub::runtime::history_rebuild::available_bytes(path),
        }
        .map(|available| available.saturating_add(reclaimable))
    };
    if let Some(warning) = migration_room_refusal(
        rows,
        config.is_history_only(),
        repeat,
        limits.minimum_free_bytes,
        &config.data_dir,
        probe,
    )? {
        tracing::warn!("{warning}");
    }
    if history_only {
        let store = HubStore::initialize(&config.data_dir)?;
        let _legacy_credential_entry = if config.is_history_only() {
            None
        } else {
            Some(tesatlas_hub::open_credential_vault_for_entry(
                store.clone(), std::sync::Arc::clone(admission), &config.data_dir,
            ).map_err(tesatlas_hub::auth::credential_sign_in::credential_entry_error)?)
        };
        let mut catalogue_checkpoint = CatalogueCheckpointGuard::new(store.clone());
        store.check_import_source_key(import_source_key, new_import_source)?;
        let cursor_key = load_or_create_cursor_key(&config.data_dir)?;
        let progress = migration_progress_reporter(true);
        let (report, summary) = import_direct_migration_snapshot(
            &store,
            &cursor_key,
            &source,
            &postgres_password,
            car_id,
            import_source_key,
            new_import_source,
            limits,
            MigrationCaptureScope::HistorySnapshot,
            progress.clone(),
        )
        .await?;
        catalogue_checkpoint.finish()?;
        if config.is_history_only() {
            let installation_id = store.installation_id()?;
            tesatlas_hub::storage::setup_marker::record(&config.data_dir, installation_id)
                .map_err(|error| migration_outcome_ambiguous("recording the history installation", error))?;
            let refresh_source = if postgres_password_file == Path::new("-") {
                None
            } else {
                Some(tesatlas_hub::runtime::history_refresh::HistoryRefreshSource {
                    source_url: tesatlas_hub::source_db_reader::source_url_to_keep(&source, source_url),
                    source_key: import_source_key.to_owned(),
                    vehicle_id: report.vehicle_id,
                    car_id,
                    password_file: absolute_path(postgres_password_file)?,
                })
            };
            store.record_history_refresh_source(refresh_source.as_ref(), current_epoch_ms()?)
                .map_err(|error| migration_outcome_ambiguous("recording the read-only history source", error))?;
        }
        progress.complete(SourceDbMigrationPhase::Complete);
        println!(
            "{}",
            serde_json::json!({
                "status": "imported",
                "captureMode": "online-snapshot",
                "credentialScope": "history-only",
                "applicationVersionStatus": "unknown",
                "schemaEvidence": "v4_5_compatible_schema",
                "selectedCarId": car_id,
                "projectedRows": report.projected_rows,
                "brokenDrives": report.projection.broken_drives,
                "skippedOpenDrives": report.projection.skipped_open_drives,
                "heldOpenSessionPositions": report.projection.held_open_session_positions,
                "detachedPositions": report.projection.detached_positions,
                "skippedUnlocatedPositions": report.projection.skipped_unlocated_positions,
                "clearedReadings": report.projection.cleared_readings,
                "snapshotId": report.snapshot_id,
                "sequence": report.sequence,
                "cutoverUnsettled": report.cutover_unsettled,
                "importSummary": summary.to_json(),
                "retryRecommended": report.cutover_unsettled,
                "sourceNeverMutated": true,
                "credentialsInspected": false,
                "credentialsImported": false,
                "profileVersion": profile.version,
                "parallelCopyLanes": profile.parallel_copy_lanes,
                "profileReason": profile.reason.as_str(),
            })
        );
        return Ok(false);
    }
    let store = HubStore::initialize(&config.data_dir)?;
    let _entry = tesatlas_hub::open_credential_vault_for_entry(store.clone(), std::sync::Arc::clone(admission), &config.data_dir)
        .map_err(tesatlas_hub::auth::credential_sign_in::credential_entry_error)?;
    let mut catalogue_checkpoint = CatalogueCheckpointGuard::new(store.clone());
    store.check_import_source_key(import_source_key, new_import_source)?;
    let cursor_key = load_or_create_cursor_key(&config.data_dir)?;
    if !online_snapshot {
        let initial_progress = migration_progress_reporter(online_snapshot);
        let initial_copy_started = Instant::now();
        let (initial_report, _) = import_direct_migration_snapshot(
            &store,
            &cursor_key,
            &source,
            &postgres_password,
            car_id,
            import_source_key,
            new_import_source,
            limits,
            MigrationCaptureScope::SettledWithoutCredentials,
            initial_progress,
        )
        .await?;
        tracing::info!(
            duration_ms = elapsed_migration_millis(initial_copy_started),
            "finished initial source database migration copy"
        );

        println!(
            "{}",
            serde_json::json!({
                "status": "initial-copy-complete",
                "captureMode": "direct",
                "selectedCarId": car_id,
                "projectedRows": initial_report.projected_rows,
                "brokenDrives": initial_report.projection.broken_drives,
                "heldOpenSessionPositions": initial_report.projection.held_open_session_positions,
                "skippedOpenDrives": initial_report.projection.skipped_open_drives,
                "detachedPositions": initial_report.projection.detached_positions,
                "skippedUnlocatedPositions": initial_report.projection.skipped_unlocated_positions,
                "clearedReadings": initial_report.projection.cleared_readings,
                "snapshotId": initial_report.snapshot_id,
                "sequence": initial_report.sequence,
                "profileVersion": profile.version,
                "parallelCopyLanes": profile.parallel_copy_lanes,
                "profileReason": profile.reason.as_str(),
            })
        );
        print!("stop the source application now. Confirm it is stopped before final copy [y/N] ");
        std::io::stdout().flush()?;
        let mut answer = String::new();
        std::io::stdin().read_line(&mut answer)?;
        if !migration_stop_confirmed(&answer) {
            return Err(
                "Source application stop was not confirmed; final migration capture was not started"
                    .into(),
            );
        }
    }

    // Cutover mode re-captures after the operator stops the source application.
    // Online mode captures while it remains live. Only history is captured.
    let progress = migration_progress_reporter(online_snapshot);
    let final_copy_started = Instant::now();
    let (report, summary) = import_direct_migration_snapshot(
        &store,
        &cursor_key,
        &source,
        &postgres_password,
        car_id,
        import_source_key,
        new_import_source,
        limits,
        final_migration_capture_scope(online_snapshot),
        progress.clone(),
    )
    .await?;
    tracing::info!(
        duration_ms = elapsed_migration_millis(final_copy_started),
        "finished final source database migration copy"
    );
    progress.advance_finalizing(1, 2);

    let fleet_still_present = tesatlas_hub::auth::credential_sign_in::credential_status(&store, &config.data_dir, current_epoch_ms()?)?.fleet_credentials.present;
    progress.advance_finalizing(3, 4);
    tracing::info!(
        selected_car_id = car_id,
        projected_rows = report.projected_rows,
        fleet_tokens_preserved = fleet_still_present,
        "Source database history imported; source PostgreSQL was not written; no credential was read or changed"
    );

    let checkpoint_started = Instant::now();
    catalogue_checkpoint
        .finish()
        .map_err(|error| migration_outcome_ambiguous("checkpointing imported catalogue", error))?;
    tracing::info!(
        duration_ms = elapsed_migration_millis(checkpoint_started),
        "checkpointed imported source database catalogue"
    );
    progress.complete(SourceDbMigrationPhase::Complete);

    println!(
        "{}",
        serde_json::json!({
            "status": "imported",
            "captureMode": if online_snapshot { "online-snapshot" } else { "direct" },
            "selectedCarId": car_id,
            "projectedRows": report.projected_rows,
                "brokenDrives": report.projection.broken_drives,
                "heldOpenSessionPositions": report.projection.held_open_session_positions,
                "skippedOpenDrives": report.projection.skipped_open_drives,
                "detachedPositions": report.projection.detached_positions,
                "skippedUnlocatedPositions": report.projection.skipped_unlocated_positions,
                "clearedReadings": report.projection.cleared_readings,
            "snapshotId": report.snapshot_id,
            "sequence": report.sequence,
            "cutoverUnsettled": report.cutover_unsettled,
            "importSummary": summary.to_json(),
            "retryRecommended": report.cutover_unsettled,
            "sourceNeverMutated": true,
            "fleetTokensPreserved": fleet_still_present,
            "existingCredentialsPreserved": true,
            "credentialsInspected": false,
            "credentialsImported": false,
            "profileVersion": profile.version,
            "parallelCopyLanes": profile.parallel_copy_lanes,
            "profileReason": profile.reason.as_str(),
        })
    );

    if online_snapshot {
        return Ok(false);
    }

    print!("Start Tesatlas Hub now? [y/N] ");
    std::io::stdout().flush()?;
    let mut answer = String::new();
    std::io::stdin().read_line(&mut answer)?;
    let start_hub = migration_start_requested(&answer);

    Ok(start_hub)
}

#[cfg(unix)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MigrationCaptureScope {
    HistorySnapshot,
    SettledWithoutCredentials,
}

/// The final copy of an online snapshot reads a source that is still
/// recording, so it accepts one coherent snapshot of an advancing source. Only
/// the stopped-source cutover requires a settled source.
#[cfg(unix)]
fn final_migration_capture_scope(online_snapshot: bool) -> MigrationCaptureScope {
    if online_snapshot {
        MigrationCaptureScope::HistorySnapshot
    } else {
        MigrationCaptureScope::SettledWithoutCredentials
    }
}

#[cfg(unix)]
#[derive(Debug, thiserror::Error)]
#[error("{}: make room on the Hub data volume and retry the import", tesatlas_hub::runtime::history_refresh::HistoryRefreshReason::InsufficientFreeSpace.as_str())]
struct MigrationImportSpaceError(#[source] tesatlas_hub::source_db_import::SourceDbImportError);

#[cfg(unix)]
fn migration_import_error(error: tesatlas_hub::source_db_import::SourceDbImportError) -> Box<dyn std::error::Error> {
    if import_short_of_room(&error) {
        Box::new(MigrationImportSpaceError(error))
    } else {
        Box::new(error)
    }
}

#[cfg(all(unix, test))]
mod migration_import_error_tests {
    use super::*;
    use tesatlas_hub::{
        db::StoreError,
        hub_pack::ProjectionPackError,
        import_projection_state::SourceDbProjectionStateError,
        physical_publication::SourceDbPhysicalPublicationError,
        source_db_direct::SourceDbDirectError,
        source_db_fragments::SourceDbFragmentError,
        source_db_import::SourceDbImportError,
        source_db_stage::SourceDbStageError,
    };

    fn diagnostic(error: Box<dyn std::error::Error>, fleet: bool) -> (u8, String) {
        let mut stderr = Vec::new();
        let status = if fleet { report_fleet_outcome(Err(error), &mut stderr) } else { report_outcome(Err(error), &mut stderr) };
        (status, String::from_utf8(stderr).expect("UTF-8 diagnostic"))
    }

    #[test]
    fn migration_late_space_refusals_keep_cause_and_name_reason() {
        fn pack() -> ProjectionPackError {
            ProjectionPackError::InsufficientFreeSpace { required: 1_451_661_760, available: 1_074_511_872 }
        }
        fn stage() -> SourceDbStageError {
            SourceDbStageError::InsufficientFreeSpace { required: 1_451_661_760, available: 1_074_511_872 }
        }
        fn state() -> SourceDbProjectionStateError {
            SourceDbProjectionStateError::InsufficientFreeSpace { required: 1_451_661_760, available: 1_074_511_872 }
        }
        let errors: [fn() -> SourceDbImportError; 14] = [
            || SourceDbImportError::Fragments(SourceDbFragmentError::Pack(pack())),
            || SourceDbImportError::Pack(pack()),
            || SourceDbImportError::ProjectionState(state()),
            || SourceDbImportError::Direct(SourceDbDirectError::Pack(pack())),
            || SourceDbImportError::Direct(SourceDbDirectError::ProjectionState(state())),
            || SourceDbImportError::PhysicalPublication(SourceDbPhysicalPublicationError::Pack(pack())),
            || SourceDbImportError::Store(StoreError::SourceDbProjectionState(state())),
            || SourceDbImportError::Direct(SourceDbDirectError::Store(StoreError::SourceDbProjectionState(state()))),
            || SourceDbImportError::PhysicalPublication(SourceDbPhysicalPublicationError::Store(
                StoreError::PhysicalV3Pack(pack()),
            )),
            || SourceDbImportError::Fragments(SourceDbFragmentError::Stage(stage())),
            || SourceDbImportError::Fragments(SourceDbFragmentError::ProjectionState(state())),
            || SourceDbImportError::Direct(SourceDbDirectError::Fragment(SourceDbFragmentError::Pack(pack()))),
            || SourceDbImportError::Direct(SourceDbDirectError::Fragment(SourceDbFragmentError::Stage(stage()))),
            || SourceDbImportError::Direct(SourceDbDirectError::Fragment(SourceDbFragmentError::ProjectionState(state()))),
        ];
        for make_error in errors {
            for fleet in [false, true] {
                let (old_status, old_text) = diagnostic(Box::new(make_error()), fleet);
                let (status, text) = diagnostic(migration_import_error(make_error()), fleet);
                assert_eq!(status, old_status);
                assert_eq!(status, 1);
                assert!(!old_text.contains("insufficient_free_space"), "{old_text}");
                assert!(old_text.contains("1451661760") && old_text.contains("1074511872"), "{old_text}");
                assert_eq!(
                    text,
                    format!(
                        "tesatlas-hub: insufficient_free_space: make room on the Hub data volume and retry the import\n{}",
                        old_text.replacen("tesatlas-hub: ", "caused by: ", 1),
                    ),
                );
            }
        }
    }

    #[test]
    fn migration_other_import_errors_keep_their_diagnostic() {
        let errors: [fn() -> SourceDbImportError; 5] = [
            || SourceDbImportError::Pack(ProjectionPackError::CapacityOverflow),
            || SourceDbImportError::Store(StoreError::WriteRefused("fixture")),
            || SourceDbImportError::Fragments(SourceDbFragmentError::Stage(SourceDbStageError::Durability(
                std::io::Error::other("fixture"),
            ))),
            || SourceDbImportError::Direct(SourceDbDirectError::Fragment(SourceDbFragmentError::ProjectionState(
                SourceDbProjectionStateError::StateCapacityOverflow,
            ))),
            || SourceDbImportError::Direct(SourceDbDirectError::Fragment(SourceDbFragmentError::Pack(
                ProjectionPackError::InstalledThenFailed {
                    path: "fixture".into(),
                    sha256: tesatlas_hub::protocol::Sha256Digest::from_bytes([0; 32]),
                    source: Box::new(ProjectionPackError::Durability(std::io::Error::other("fixture"))),
                },
            ))),
        ];
        for make_error in errors {
            for fleet in [false, true] {
                let old = diagnostic(Box::new(make_error()), fleet);
                let actual = diagnostic(migration_import_error(make_error()), fleet);
                assert_eq!(actual, old);
                assert_eq!(actual.0, 1);
                assert!(!actual.1.contains("insufficient_free_space"));
            }
        }
    }
}

#[cfg(unix)]
#[allow(clippy::too_many_arguments)]
async fn import_direct_migration_snapshot(
    store: &HubStore,
    cursor_key: &CursorKey,
    source: &ReadOnlySource,
    postgres_password: &SourceDbPassword,
    car_id: i64,
    source_key: &str,
    new_import_source: bool,
    limits: tesatlas_hub::source_db_reader::SourceDbReadLimits,
    scope: MigrationCaptureScope,
    progress: SourceDbMigrationProgressReporter,
) -> Result<(SourceDbImportReport, SourceDbImportSummary), Box<dyn std::error::Error>> {
    tracing::info!(
        host = source.host(),
        port = source.port(),
        database = source.database_name(),
        car_id,
        "starting source database read-only snapshot import"
    );
    let imported_at_ms = current_epoch_ms()?;
    let request = SourceDbImportRequest {
        new_import_source,
        source_key: source_key.to_owned(),
        scope: SourceDbImportScope::Selected(car_id),
        imported_at_ms,
    };
    let selected = match scope {
        MigrationCaptureScope::HistorySnapshot => {
            import_selected_history_snapshot_from_postgres_with_schema_22_and_progress(
                store,
                source,
                postgres_password,
                cursor_key,
                &request,
                limits,
                progress,
            )
            .await
        }
        MigrationCaptureScope::SettledWithoutCredentials => {
            import_selected_from_postgres_with_schema_22_and_progress(
                store,
                source,
                postgres_password,
                cursor_key,
                &request,
                limits,
                progress,
            )
            .await
        }
    }.map_err(migration_import_error)?;
    Ok((selected.import, selected.summary))
}

#[cfg(unix)]
fn should_emit_migration_progress(online_snapshot: bool) -> bool {
    online_snapshot
}

#[cfg(unix)]
fn migration_progress_reporter(online_snapshot: bool) -> SourceDbMigrationProgressReporter {
    if !should_emit_migration_progress(online_snapshot) {
        return SourceDbMigrationProgressReporter::default();
    }
    let phase = std::sync::Mutex::new(None);
    let started = Instant::now();
    SourceDbMigrationProgressReporter::new(move |event: SourceDbMigrationProgressEvent| {
        use tesatlas_hub::runtime::development_event_log as dev;
        let mut previous = phase
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if *previous != Some(event.phase) {
            *previous = Some(event.phase);
            let mut record = dev::Event::new(dev::Kind::Import, dev::Outcome::Progress);
            record.phase = Some(match event.phase {
                SourceDbMigrationPhase::Counting => dev::Phase::Counting,
                SourceDbMigrationPhase::Metadata => dev::Phase::Metadata,
                SourceDbMigrationPhase::RelatedPositions => dev::Phase::RelatedPositions,
                SourceDbMigrationPhase::Positions => dev::Phase::Positions,
                SourceDbMigrationPhase::Charges => dev::Phase::Charges,
                SourceDbMigrationPhase::Finalizing => dev::Phase::Finalizing,
                SourceDbMigrationPhase::Complete => dev::Phase::Complete,
            });
            record.rows = event.completed_rows;
            record.total_rows = event.total_rows;
            record.duration_ms = started.elapsed().as_millis().min(u64::MAX as u128) as u64;
            dev::record(record);
        }
        drop(previous);
        let stdout = std::io::stdout();
        let mut output = stdout.lock();
        if let Err(error) = write_migration_progress_event(&mut output, &event) {
            tracing::warn!(%error, "could not write source database migration progress");
        }
    })
}

#[cfg(unix)]
fn write_migration_progress_event(
    writer: &mut impl Write,
    event: &SourceDbMigrationProgressEvent,
) -> Result<(), Box<dyn std::error::Error>> {
    serde_json::to_writer(&mut *writer, event)?;
    writer.write_all(b"\n")?;
    writer.flush()?;
    Ok(())
}

#[cfg(unix)]
fn elapsed_migration_millis(started: Instant) -> u64 {
    u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX)
}

#[cfg(unix)]
fn read_migration_secret(
    path: &Path,
    maximum: usize,
) -> Result<zeroize::Zeroizing<Vec<u8>>, Box<dyn std::error::Error>> {
    if path == Path::new("-") {
        return read_bounded_migration_secret(std::io::stdin(), maximum).map_err(Into::into);
    }
    read_migration_secret_file(path, maximum).map_err(Into::into)
}

#[cfg(unix)]
fn read_recovery_encryption_key(
    path: &Path,
) -> Result<zeroize::Zeroizing<[u8; RECOVERY_ENCRYPTION_KEY_BYTES]>, Box<dyn std::error::Error>> {
    let bytes = read_migration_secret(path, RECOVERY_ENCRYPTION_KEY_BYTES)?;
    if bytes.len() != RECOVERY_ENCRYPTION_KEY_BYTES {
        return Err(format!(
            "credential-recovery encryption key must be exactly {RECOVERY_ENCRYPTION_KEY_BYTES} bytes"
        )
        .into());
    }
    let mut key = zeroize::Zeroizing::new([0_u8; RECOVERY_ENCRYPTION_KEY_BYTES]);
    key.copy_from_slice(&bytes);
    Ok(key)
}

#[cfg(all(test, target_os = "macos"))]
fn read_migration_encryption_key(
    path: &Path,
) -> Result<zeroize::Zeroizing<Vec<u8>>, Box<dyn std::error::Error>> {
    let mut key = read_migration_secret(path, MAX_MIGRATION_ENCRYPTION_KEY_BYTES)?;
    if key.last() == Some(&b'\n') {
        key.pop();
        if key.last() == Some(&b'\r') {
            key.pop();
        }
    }
    Ok(key)
}

#[cfg(unix)]
fn read_migration_postgres_password(
    path: &Path,
) -> Result<SourceDbPassword, Box<dyn std::error::Error>> {
    let bytes = read_migration_secret(path, MAX_MIGRATION_POSTGRES_PASSWORD_FILE_BYTES)?;
    SourceDbPassword::from_bytes(&bytes).map_err(Into::into)
}

#[cfg(unix)]
fn read_bounded_migration_secret(
    reader: impl Read,
    maximum: usize,
) -> Result<zeroize::Zeroizing<Vec<u8>>, MigrationSecretReadError> {
    let mut bytes = zeroize::Zeroizing::new(Vec::with_capacity(maximum + 1));
    reader
        .take(u64::try_from(maximum + 1).expect("secret cap fits u64"))
        .read_to_end(&mut bytes)
        .map_err(|_| MigrationSecretReadError::Read)?;
    if bytes.len() > maximum {
        return Err(MigrationSecretReadError::TooLarge);
    }
    Ok(bytes)
}

#[cfg(unix)]
fn read_migration_secret_file(
    path: &Path,
    maximum: usize,
) -> Result<zeroize::Zeroizing<Vec<u8>>, MigrationSecretReadError> {
    read_migration_secret_file_with_hooks(path, maximum, || {}, || {})
}

#[cfg(unix)]
fn read_migration_secret_file_with_hooks(
    path: &Path,
    maximum: usize,
    after_open: impl FnOnce(),
    after_read: impl FnOnce(),
) -> Result<zeroize::Zeroizing<Vec<u8>>, MigrationSecretReadError> {
    let descriptor = open(
        path,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK,
        Mode::empty(),
    )
    .map_err(|error| {
        if error == Errno::LOOP {
            MigrationSecretReadError::UnsafeFile
        } else {
            MigrationSecretReadError::Read
        }
    })?;
    let initial = fstat(&descriptor).map_err(|_| MigrationSecretReadError::Read)?;
    if !safe_migration_secret_stat(&initial) {
        return Err(MigrationSecretReadError::UnsafeFile);
    }
    let flags = fcntl_getfl(&descriptor).map_err(|_| MigrationSecretReadError::Read)?;
    fcntl_setfl(&descriptor, flags & !OFlags::NONBLOCK)
        .map_err(|_| MigrationSecretReadError::Read)?;
    after_open();

    let file: fs::File = descriptor.into();
    let bytes = read_bounded_migration_secret(&file, maximum)?;
    after_read();
    let final_descriptor = fstat(&file).map_err(|_| MigrationSecretReadError::Read)?;
    if !same_migration_secret_stat(&initial, &final_descriptor) {
        return Err(MigrationSecretReadError::IdentityChanged);
    }
    let current =
        fs::symlink_metadata(path).map_err(|_| MigrationSecretReadError::IdentityChanged)?;
    if current.file_type().is_symlink()
        || !current.file_type().is_file()
        || current.uid() != initial.st_uid
        || current.dev() != initial.st_dev as u64
        || current.ino() != initial.st_ino
        || current.mode() != initial.st_mode as u32
        || current.len() != initial.st_size as u64
        || current.mtime() != initial.st_mtime
        || current.mtime_nsec() != initial.st_mtime_nsec as i64
        || !safe_migration_secret_metadata(&current)
    {
        return Err(MigrationSecretReadError::IdentityChanged);
    }
    Ok(bytes)
}

#[cfg(unix)]
fn safe_migration_secret_stat(stat: &rustix::fs::Stat) -> bool {
    FileType::from_raw_mode(stat.st_mode).is_file()
        && stat.st_uid == getuid().as_raw()
        && (stat.st_mode & 0o077) == 0
        && (stat.st_mode & 0o400) != 0
}

#[cfg(unix)]
fn same_migration_secret_stat(left: &rustix::fs::Stat, right: &rustix::fs::Stat) -> bool {
    left.st_dev == right.st_dev
        && left.st_ino == right.st_ino
        && left.st_uid == right.st_uid
        && left.st_mode == right.st_mode
        && left.st_size == right.st_size
        && left.st_mtime == right.st_mtime
        && left.st_mtime_nsec == right.st_mtime_nsec
}

#[cfg(unix)]
fn safe_migration_secret_metadata(metadata: &fs::Metadata) -> bool {
    metadata.uid() == getuid().as_raw()
        && (metadata.mode() & 0o077) == 0
        && (metadata.mode() & 0o400) != 0
}

#[cfg(unix)]
fn migration_source_key<'a>(explicit: Option<&'a str>, configured: Option<&'a str>) -> &'a str {
    explicit
        .or(configured)
        .unwrap_or(tesatlas_hub::db::DEFAULT_IMPORT_SOURCE_KEY)
}

#[cfg(all(unix, test))]
mod final_capture_scope_tests {
    use super::*;

    #[test]
    fn online_snapshot_final_copy_accepts_an_advancing_source() {
        assert_eq!(
            final_migration_capture_scope(true),
            MigrationCaptureScope::HistorySnapshot
        );
    }

    #[test]
    fn stopped_source_final_copy_still_requires_a_settled_source() {
        assert_eq!(
            final_migration_capture_scope(false),
            MigrationCaptureScope::SettledWithoutCredentials
        );
    }
}

#[cfg(all(unix, test))]
mod source_admission_order_tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn listing(directory: &Path) -> Vec<std::ffi::OsString> {
        let mut names: Vec<_> = fs::read_dir(directory)
            .expect("listing")
            .map(|entry| entry.expect("entry").file_name())
            .collect();
        names.sort();
        names
    }

    /// A source that refuses the connection (nothing listens on the loopback
    /// discard port) is reported before the store, the credential vault or
    /// the cursor key of a fresh target is created.
    #[tokio::test]
    async fn refused_source_creates_no_hub_target_state() {
        for history_only in [true, false] {
            let temporary = tempfile::tempdir().expect("temporary directory");
            let data_dir = temporary.path().join("data");
            fs::create_dir(&data_dir).expect("data directory");
            fs::set_permissions(&data_dir, fs::Permissions::from_mode(0o700))
                .expect("private data directory");
            let config_path = temporary.path().join("config.toml");
            fs::write(
                &config_path,
                format!(
                    "data_dir = {data_dir:?}\nbind = '127.0.0.1:18443'\n[collector]\ninterval_seconds = 0\n[collector.legacy_auth]\nenabled = false\n"
                ),
            )
            .expect("configuration");
            let password_path = temporary.path().join("password");
            fs::write(&password_path, "synthetic-password").expect("password");
            fs::set_permissions(&password_path, fs::Permissions::from_mode(0o600))
                .expect("private password");
            let admission = AdmittedUserHub::admit(&data_dir).expect("admission");
            let before = listing(&data_dir);
            run_macos_migration(
                &admission,
                MacMigrationInput {
                    config_path: &config_path,
                    source_url: "postgresql://reader@127.0.0.1:9/sourcedb",
                    car_id: 42,
                    source_key: None,
                    new_import_source: true,
                    postgres_password_file: &password_path,
                    history_only,
                    encryption_key_file: None,
                    access_token_file: None,
                    refresh_token_file: None,
                    online_snapshot: true,
                    preserve_existing_credentials: false,
                },
            )
            .await
            .expect_err("the source refuses the connection");
            assert_eq!(listing(&data_dir), before, "history_only = {history_only}");
            assert!(!data_dir.join("hub.sqlite").exists());
            assert!(!tesatlas_hub::legacy_owner_credentials::cursor_key_path(&data_dir).exists());
        }
    }

    /// A volume that passes the old start check but not the import's peak:
    /// refused by name before the store exists.
    #[tokio::test]
    async fn migrate_short_of_its_peak_creates_no_hub_state() {
        const AVAILABLE: u64 = 4_500_000_000;
        for history_only in [true, false] {
            let temporary = tempfile::tempdir().expect("temporary directory");
            let data_dir = temporary.path().join("data");
            fs::create_dir(&data_dir).expect("data directory");
            fs::set_permissions(&data_dir, fs::Permissions::from_mode(0o700))
                .expect("private data directory");
            let config_path = temporary.path().join("config.toml");
            fs::write(
                &config_path,
                format!(
                    "data_dir = {data_dir:?}\nbind = '127.0.0.1:18443'\n[collector]\ninterval_seconds = 0\n[collector.legacy_auth]\nenabled = false\n"
                ),
            )
            .expect("configuration");
            let password_path = temporary.path().join("password");
            fs::write(&password_path, "synthetic-password").expect("password");
            fs::set_permissions(&password_path, fs::Permissions::from_mode(0o600))
                .expect("private password");
            let admission = AdmittedUserHub::admit(&data_dir).expect("admission");
            let before = listing(&data_dir);
            INJECTED_MIGRATION_ROOM.set(Some((
                tesatlas_hub::runtime::history_rebuild::LiveSourceRows::Counted(12_490_000),
                AVAILABLE,
            )));
            let error = run_macos_migration(
                &admission,
                MacMigrationInput {
                    config_path: &config_path,
                    source_url: "postgresql://reader@127.0.0.1:9/sourcedb",
                    car_id: 42,
                    source_key: None,
                    new_import_source: true,
                    postgres_password_file: &password_path,
                    history_only,
                    encryption_key_file: None,
                    access_token_file: None,
                    refresh_token_file: None,
                    online_snapshot: true,
                    preserve_existing_credentials: false,
                },
            )
            .await
            .expect_err("the volume is short of the import's peak");
            let text = error.to_string();
            assert!(text.starts_with("insufficient_free_space: "), "{text}");
            for named in ["35446221824", "4500000000", "no store or key was created", data_dir.to_str().expect("path")] {
                assert!(text.contains(named), "{named}: {text}");
            }
            assert_eq!(listing(&data_dir), before, "history_only = {history_only}");
        }
    }
}

#[cfg(all(unix, test))]
mod migration_leftover_tests {
    use super::*;
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
    use tesatlas_hub::runtime::{
        history_rebuild::LiveSourceRows, import_room::import_space_need,
    };

    /// What a killed import left is cleared by the next one, so it counts as
    /// free: the retry is not refused for the room its own leftovers hold.
    /// The check itself removes nothing.
    #[tokio::test]
    async fn a_killed_imports_capture_does_not_block_its_retry() {
        const ROWS: u64 = 12_490_000;
        let temporary = tempfile::tempdir().expect("temporary directory");
        let data_dir = temporary.path().join("data");
        fs::create_dir(&data_dir).expect("data directory");
        fs::set_permissions(&data_dir, fs::Permissions::from_mode(0o700))
            .expect("private data directory");
        drop(HubStore::initialize(&data_dir).expect("the killed import's store"));
        let captures = data_dir.join("packs").join("import-publication");
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&captures)
            .expect("capture directory");
        let leftover = captures.join(
            "11111111-1111-4111-8111-111111111111.22222222-2222-4222-8222-222222222222.stage",
        );
        fs::write(&leftover, vec![7_u8; 1 << 20]).expect("leftover capture file");
        let config_path = temporary.path().join("config.toml");
        fs::write(
            &config_path,
            format!(
                "data_dir = {data_dir:?}\nbind = '127.0.0.1:18443'\n[collector]\ninterval_seconds = 0\n[collector.legacy_auth]\nenabled = false\n"
            ),
        )
        .expect("configuration");
        let password_path = temporary.path().join("password");
        fs::write(&password_path, "synthetic-password").expect("password");
        fs::set_permissions(&password_path, fs::Permissions::from_mode(0o600))
            .expect("private password");
        let admission = AdmittedUserHub::admit(&data_dir).expect("admission");
        let required = import_space_need(ROWS, false, false, 512 << 20).refuse_below_bytes;
        // Short by less than the leftover, then by more.
        for (short, refused) in [(4_096, false), (2 << 20, true)] {
            INJECTED_MIGRATION_ROOM.set(Some((LiveSourceRows::Counted(ROWS), required - short)));
            let error = run_macos_migration(
                &admission,
                MacMigrationInput {
                    config_path: &config_path,
                    source_url: "postgresql://reader@127.0.0.1:9/sourcedb",
                    car_id: 42,
                    source_key: None,
                    new_import_source: true,
                    postgres_password_file: &password_path,
                    history_only: true,
                    encryption_key_file: None,
                    access_token_file: None,
                    refresh_token_file: None,
                    online_snapshot: true,
                    preserve_existing_credentials: false,
                },
            )
            .await
            .expect_err("nothing listens on the source port")
            .to_string();
            assert_eq!(error.starts_with("insufficient_free_space: "), refused, "{error}");
            if refused {
                assert!(leftover.exists(), "a refusal removes nothing");
            }
            fs::write(&leftover, vec![7_u8; 1 << 20]).expect("leftover capture file");
        }
    }
}

#[cfg(all(unix, test))]
mod migration_room_tests {
    use super::*;
    use tesatlas_hub::runtime::history_rebuild::LiveSourceRows;

    const FLOOR: u64 = 512 << 20;

    fn decide(
        rows: LiveSourceRows,
        history_only: bool,
        repeat: bool,
        available: u64,
    ) -> Result<Option<String>, String> {
        migration_room_refusal(rows, history_only, repeat, FLOOR, Path::new("/synthetic"), |_| {
            Some(available)
        })
        .map_err(|refusal| refusal.to_string())
    }

    /// Only the selected car's exact count may refuse: the catalogue
    /// estimate counts every car.
    #[test]
    fn migration_refuses_on_the_exact_count_only() {
        assert!(decide(LiveSourceRows::Counted(1_000), false, false, 1).is_err());
        assert!(decide(LiveSourceRows::Estimated(12_490_000), false, false, 1).is_ok());
        assert_eq!(decide(LiveSourceRows::Unknown, false, false, 1), Ok(None));
    }

    /// A history-only repeat builds its head before it commits, so between
    /// the two figures it warns and starts. A repeat into a Hub that collects
    /// commits first and keeps the full figure.
    #[test]
    fn only_a_history_only_repeat_starts_below_the_full_figure() {
        let rows = LiveSourceRows::Counted(12_490_000);
        // What a first import that started with 18 GB free leaves.
        let between = 15_300_000_000;
        let warning = decide(rows, true, true, between).expect("starts").expect("warns");
        for named in ["13026870912", "35446221824", "15300000000"] {
            assert!(warning.contains(named), "{named}: {warning}");
        }
        assert!(decide(rows, true, true, 13_026_870_911).is_err());
        assert!(decide(rows, false, true, between).is_err());
        assert!(decide(rows, false, false, between).is_err());
        assert!(decide(rows, true, false, between).is_err());
        assert_eq!(decide(rows, true, true, 35_446_221_824), Ok(None));
    }
}
