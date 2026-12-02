// SPDX-License-Identifier: AGPL-3.0-only

#[cfg(unix)]
fn start_history_service_refresh(
    config: &HubConfig,
    store: &HubStore,
    admission: &std::sync::Arc<AdmittedUserHub>,
    maintenance: &tesatlas_hub::runtime::broken_drive_repair::MaintenanceExclusion,
) -> Option<tesatlas_hub::runtime::history_refresh::HistoryRefresh> {
    use std::sync::Arc;
    use tesatlas_hub::{
        legacy_owner_credentials::load_existing_cursor_key,
        runtime::history_refresh::{HistoryRefresh, HistoryRefreshOutcome},
        source_db_import::refresh_selected_history,
    };

    let saved = match store.history_refresh_source() {
        Ok(Some(saved)) => Arc::new(saved),
        Ok(None) => return None,
        Err(_) => {
            tracing::warn!("could not read the saved history source");
            return None;
        }
    };
    let limits = config.import_source.read_limits().ok()?;
    let data_dir = config.data_dir.clone();
    let store = store.clone();
    let admission = Arc::clone(admission);
    Some(HistoryRefresh::start(maintenance.clone(), move |stop| {
        let data_dir = data_dir.clone();
        let store = store.clone();
        let admission = Arc::clone(&admission);
        let saved = Arc::clone(&saved);
        async move {
            let result = async {
                admission
                    .assert_sensitive_access()
                    .map_err(|_| HistoryRefreshOutcome::NeedsAttention)?;
                let source = saved
                    .source()
                    .map_err(|_| HistoryRefreshOutcome::NeedsAttention)?;
                let password = read_migration_postgres_password(&saved.password_file)
                    .map_err(|_| HistoryRefreshOutcome::NeedsAttention)?;
                let cursor_key = load_existing_cursor_key(&data_dir)
                    .map_err(|_| HistoryRefreshOutcome::NeedsAttention)?;
                let request = SourceDbImportRequest {
                    new_import_source: false,
                    source_key: saved.source_key.clone(),
                    scope: SourceDbImportScope::Selected(saved.car_id),
                    imported_at_ms: current_epoch_ms()
                        .map_err(|_| HistoryRefreshOutcome::NeedsAttention)?,
                };
                refresh_selected_history(
                    &store,
                    &source,
                    &password,
                    &cursor_key,
                    &request,
                    saved.vehicle_id,
                    limits,
                    stop.clone(),
                )
                .await
                .map(|_| HistoryRefreshOutcome::Current)
                .map_err(|error| history_refresh_refusal(&error))
            }
            .await;
            if stop.is_cancelled() && result.is_err() {
                return HistoryRefreshOutcome::NeedsAttention;
            }
            let outcome = result.unwrap_or_else(|outcome| outcome);
            if current_epoch_ms()
                .ok()
                .is_none_or(|now| store.record_history_refresh_result(outcome, now).is_err())
            {
                tracing::warn!("could not record the history refresh result");
            }
            tracing::info!(?outcome, "history refresh finished");
            outcome
        }
    }))
}

#[cfg(unix)]
fn history_refresh_refusal(
    error: &tesatlas_hub::source_db_import::SourceDbImportError,
) -> tesatlas_hub::runtime::history_refresh::HistoryRefreshOutcome {
    use tesatlas_hub::{
        runtime::history_refresh::HistoryRefreshOutcome, source_db_direct::SourceDbDirectError,
        source_db_import::SourceDbImportError,
    };
    let reader = match error {
        SourceDbImportError::Reader(reader)
        | SourceDbImportError::Direct(SourceDbDirectError::Reader(reader)) => reader,
        _ => return HistoryRefreshOutcome::NeedsAttention,
    };
    match reader {
        SourceDbReaderError::ConnectTimedOut | SourceDbReaderError::SourceReplyTimedOut => {
            HistoryRefreshOutcome::SourceUnavailable
        }
        SourceDbReaderError::SourceIo(error)
            if !matches!(
                error.kind(),
                std::io::ErrorKind::InvalidData | std::io::ErrorKind::InvalidInput
            ) =>
        {
            HistoryRefreshOutcome::SourceUnavailable
        }
        SourceDbReaderError::Postgres(error) if error.is_closed() || error.code().is_none() => {
            HistoryRefreshOutcome::SourceUnavailable
        }
        _ => HistoryRefreshOutcome::NeedsAttention,
    }
}

#[cfg(all(test, unix))]
mod history_refresh_source_error_tests {
    use super::history_refresh_refusal;
    use std::io;
    use tesatlas_hub::{
        runtime::history_refresh::HistoryRefreshOutcome, source_db_import::SourceDbImportError,
        source_db_reader::SourceDbReaderError,
    };

    fn outcome_for_source_io(kind: io::ErrorKind) -> HistoryRefreshOutcome {
        history_refresh_refusal(&SourceDbImportError::Reader(SourceDbReaderError::SourceIo(
            io::Error::new(kind, "fixture"),
        )))
    }

    #[test]
    fn transient_source_io_resumes_the_timed_offline_retry() {
        for kind in [
            io::ErrorKind::ConnectionRefused,
            io::ErrorKind::TimedOut,
            io::ErrorKind::NotFound,
            io::ErrorKind::Other,
        ] {
            assert_eq!(
                outcome_for_source_io(kind),
                HistoryRefreshOutcome::SourceUnavailable,
                "source I/O {kind:?} must resume scheduled retry"
            );
        }
    }

    #[test]
    fn malformed_or_invalid_source_io_needs_owner_attention() {
        for kind in [io::ErrorKind::InvalidData, io::ErrorKind::InvalidInput] {
            assert_eq!(
                outcome_for_source_io(kind),
                HistoryRefreshOutcome::NeedsAttention
            );
        }
    }
}
