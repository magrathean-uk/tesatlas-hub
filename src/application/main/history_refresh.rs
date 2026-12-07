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
        runtime::history_refresh::{
            ATTENTION_RETRY, HistoryRefresh, HistoryRefreshOutcome, HistoryRefreshReason,
        },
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
                let attention = |reason| (HistoryRefreshOutcome::NeedsAttention, reason, None);
                admission
                    .assert_sensitive_access()
                    .map_err(|_| attention(HistoryRefreshReason::AccessRefused))?;
                let source = saved
                    .source()
                    .map_err(|_| attention(HistoryRefreshReason::SavedSourceInvalid))?;
                let password = read_migration_postgres_password(&saved.password_file)
                    .map_err(|_| attention(HistoryRefreshReason::PasswordUnreadable))?;
                let cursor_key = load_existing_cursor_key(&data_dir)
                    .map_err(|_| attention(HistoryRefreshReason::CursorKeyUnavailable))?;
                let request = SourceDbImportRequest {
                    new_import_source: false,
                    source_key: saved.source_key.clone(),
                    scope: SourceDbImportScope::Selected(saved.car_id),
                    imported_at_ms: current_epoch_ms()
                        .map_err(|_| attention(HistoryRefreshReason::ClockUnavailable))?,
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
                .map_err(|error| {
                    let (outcome, reason) = history_refresh_refusal(&error);
                    (outcome, reason, Some(error.to_string()))
                })
            }
            .await;
            if stop.is_cancelled() && result.is_err() {
                return HistoryRefreshOutcome::NeedsAttention;
            }
            let (outcome, reason) = match result {
                Ok(outcome) => (outcome, None),
                Err((outcome, reason, error)) => {
                    let error = error.as_deref().unwrap_or("none");
                    if outcome == HistoryRefreshOutcome::NeedsAttention {
                        tracing::warn!(
                            reason = reason.as_str(),
                            %error,
                            retry_in_s = ATTENTION_RETRY.as_secs(),
                            "history refresh needs attention; the published history is unchanged"
                        );
                    } else {
                        tracing::info!(%error, "history refresh could not reach the source");
                    }
                    (outcome, Some(reason))
                }
            };
            if current_epoch_ms().ok().is_none_or(|now| {
                store.record_history_refresh_result(outcome, reason, now).is_err()
            }) {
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
) -> (
    tesatlas_hub::runtime::history_refresh::HistoryRefreshOutcome,
    tesatlas_hub::runtime::history_refresh::HistoryRefreshReason,
) {
    use tesatlas_hub::{
        runtime::history_refresh::{HistoryRefreshOutcome, HistoryRefreshReason},
        source_db_direct::{HistoryRefreshLimit, SourceDbDirectError},
        source_db_import::SourceDbImportError,
    };
    let attention = |reason| (HistoryRefreshOutcome::NeedsAttention, reason);
    let reader = match error {
        SourceDbImportError::Reader(reader)
        | SourceDbImportError::Direct(SourceDbDirectError::Reader(reader)) => reader,
        SourceDbImportError::Direct(SourceDbDirectError::HistoryCheckpointRequired(limit)) => {
            return attention(match limit {
                HistoryRefreshLimit::DifferentHistory => HistoryRefreshReason::DifferentHistory,
                HistoryRefreshLimit::NoStoredCheckpoint => HistoryRefreshReason::NoStoredCheckpoint,
                HistoryRefreshLimit::CheckpointUnavailable => {
                    HistoryRefreshReason::CheckpointUnavailable
                }
                HistoryRefreshLimit::HistoryTooLarge => HistoryRefreshReason::HistoryTooLarge,
                HistoryRefreshLimit::TooManyChanges => HistoryRefreshReason::TooManyChanges,
            });
        }
        SourceDbImportError::HistoryRefreshTimedOut => {
            return attention(HistoryRefreshReason::RefreshTimedOut);
        }
        SourceDbImportError::Direct(SourceDbDirectError::Postgres(error)) => {
            return if error.is_closed() || error.code().is_none() {
                (HistoryRefreshOutcome::SourceUnavailable, HistoryRefreshReason::ImportFailed)
            } else {
                attention(HistoryRefreshReason::SourceRefused)
            };
        }
        _ => return attention(HistoryRefreshReason::ImportFailed),
    };
    let unavailable = (HistoryRefreshOutcome::SourceUnavailable, HistoryRefreshReason::ImportFailed);
    match reader {
        SourceDbReaderError::ConnectTimedOut | SourceDbReaderError::SourceReplyTimedOut => unavailable,
        SourceDbReaderError::SourceIo(error)
            if !matches!(
                error.kind(),
                std::io::ErrorKind::InvalidData | std::io::ErrorKind::InvalidInput
            ) =>
        {
            unavailable
        }
        SourceDbReaderError::Postgres(error) if error.is_closed() || error.code().is_none() => {
            unavailable
        }
        SourceDbReaderError::Postgres(_) => attention(HistoryRefreshReason::SourceRefused),
        _ => attention(HistoryRefreshReason::ImportFailed),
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
        .0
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

    #[test]
    fn every_bounded_refresh_refusal_names_its_reason() {
        use tesatlas_hub::{
            runtime::history_refresh::HistoryRefreshReason,
            source_db_direct::{HistoryRefreshLimit, SourceDbDirectError},
        };
        for (limit, reason) in [
            (HistoryRefreshLimit::DifferentHistory, HistoryRefreshReason::DifferentHistory),
            (HistoryRefreshLimit::NoStoredCheckpoint, HistoryRefreshReason::NoStoredCheckpoint),
            (HistoryRefreshLimit::CheckpointUnavailable, HistoryRefreshReason::CheckpointUnavailable),
            (HistoryRefreshLimit::HistoryTooLarge, HistoryRefreshReason::HistoryTooLarge),
            (HistoryRefreshLimit::TooManyChanges, HistoryRefreshReason::TooManyChanges),
        ] {
            assert_eq!(
                history_refresh_refusal(&SourceDbImportError::Direct(
                    SourceDbDirectError::HistoryCheckpointRequired(limit)
                )),
                (HistoryRefreshOutcome::NeedsAttention, reason)
            );
        }
        assert_eq!(
            history_refresh_refusal(&SourceDbImportError::HistoryRefreshTimedOut),
            (HistoryRefreshOutcome::NeedsAttention, HistoryRefreshReason::RefreshTimedOut)
        );
        assert_eq!(
            history_refresh_refusal(&SourceDbImportError::InvalidSelectedCarId),
            (HistoryRefreshOutcome::NeedsAttention, HistoryRefreshReason::ImportFailed)
        );
    }
}
