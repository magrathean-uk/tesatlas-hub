// SPDX-License-Identifier: AGPL-3.0-only

//! `GET /readyz`. The route needs no bearer, so everything it reads that costs
//! anything is read at most once a second and by one request at a time.

use super::*;
use crate::db::{ReadinessContext, ReadinessReasonCode};

/// Why the Hub is not ready.
#[derive(Clone, Copy)]
pub(super) enum ReadinessRefusal {
    /// The credential store of a collecting Hub cannot be read.
    CredentialStore,
    Service(ReadinessReasonCode),
}

impl ReadinessRefusal {
    const CATALOGUE: Self = Self::Service(ReadinessReasonCode::CatalogueUnavailable);

    fn code(self) -> &'static str {
        match self {
            Self::CredentialStore => "credential_store_error",
            Self::Service(reason) => reason.code(),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct CachedReadiness {
    checked_at: Instant,
    /// The epoch millisecond from which the answer must be read again although
    /// the cache is still fresh: a usable `sign_in_required` becomes terminal
    /// at its known usability bound with no row written.
    valid_until_ms: Option<i64>,
    result: Result<(), ReadinessRefusal>,
}

impl AppState {
    /// The evaluation time of a readiness read, epoch milliseconds.
    fn readiness_now_ms(&self) -> Result<i64, std::time::SystemTimeError> {
        #[cfg(test)]
        {
            let forced = self
                .readiness_test_now_ms
                .load(std::sync::atomic::Ordering::SeqCst);
            if forced != 0 {
                return Ok(forced);
            }
        }
        current_epoch_ms()
    }

    fn cached_readiness(&self) -> Option<Result<(), ReadinessRefusal>> {
        let cache = match self.readiness_cache.lock() {
            Ok(cache) => cache,
            Err(_) => return Some(Err(ReadinessRefusal::CATALOGUE)),
        };
        let cached = cache.as_ref()?;
        if cached.checked_at.elapsed() > READINESS_CACHE_TTL {
            return None;
        }
        if let Some(until) = cached.valid_until_ms {
            // Never serve an answer from the moment it can change by itself.
            let now_ms = self.readiness_now_ms().ok()?;
            if now_ms >= until {
                return None;
            }
        }
        Some(cached.result)
    }

    async fn readiness(&self) -> Result<(), ReadinessRefusal> {
        if let Some(result) = self.cached_readiness() {
            return result;
        }

        let permit = self
            .readiness_singleflight
            .clone()
            .acquire_owned()
            .await
            .map_err(|_| ReadinessRefusal::CATALOGUE)?;
        if let Some(result) = self.cached_readiness() {
            return result;
        }

        let state = self.clone();
        let now_ms = self.readiness_now_ms();
        tokio::task::spawn_blocking(move || {
            let (result, valid_until_ms) = state.read_readiness(now_ms.ok());
            if let Ok(mut slot) = state.readiness_cache.lock() {
                *slot = Some(CachedReadiness {
                    checked_at: Instant::now(),
                    valid_until_ms,
                    result,
                });
            }
            drop(permit);
            result
        })
        .await
        .unwrap_or(Err(ReadinessRefusal::CATALOGUE))
    }

    /// The credential store is read first: when it decides the answer, the
    /// service readiness, which reads the packs' metadata, is not read.
    /// Blocking; on macOS the credential check starts a process.
    fn read_readiness(&self, now_ms: Option<i64>) -> (Result<(), ReadinessRefusal>, Option<i64>) {
        if !self.history_only && !self.credential_store_is_healthy(now_ms) {
            return (Err(ReadinessRefusal::CredentialStore), None);
        }
        let Some(now_ms) = now_ms else {
            return (Err(ReadinessRefusal::CATALOGUE), None);
        };
        let view = self.store.collector_readiness_view(&ReadinessContext {
            collector_required: self.supervised_collector_required,
            now_ms,
            mode: self.readiness_mode,
            cadence: None,
        });
        (
            view.service.map_err(|failure| ReadinessRefusal::Service(failure.code)),
            view.service_valid_until_ms,
        )
    }

    fn credential_store_is_healthy(&self, now_ms: Option<i64>) -> bool {
        use crate::auth::credential_sign_in::{credential_status, credential_store_unhealthy};
        #[cfg(test)]
        self.credential_reads.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let (Some(data_dir), Some(now_ms)) = (self.store.database_path().parent(), now_ms) else {
            return false;
        };
        let fleet = self.readiness_mode == Some(crate::config::CollectorMode::FleetPolling);
        credential_status(&self.store, data_dir, now_ms).is_ok_and(|status| {
            !credential_store_unhealthy(
                &status,
                self.supervised_collector_required && !fleet,
                self.supervised_collector_required && fleet,
            )
        })
    }
}

pub(super) async fn ready(State(state): State<AppState>) -> impl IntoResponse {
    let (code, status, reason) = match state.readiness().await {
        Ok(()) => (StatusCode::OK, "ready", None),
        Err(refusal) => (StatusCode::SERVICE_UNAVAILABLE, "not_ready", Some(refusal.code())),
    };
    let mut response = (
        code,
        [(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))],
        Json(Ready { status, reason }),
    ).into_response();
    if state.history_only {
        // The readiness reason list is closed. Signal an empty history in the
        // existing header.
        let store = Arc::clone(&state.store);
        let published = tokio::task::spawn_blocking(move || {
            store.published_vehicles_in_scope(crate::db::VehicleScope::Unrestricted)
        })
        .await;
        if let Ok(Ok(vehicles)) = published {
            response.headers_mut().insert(
                header::HeaderName::from_static(HISTORY_HEADER),
                HeaderValue::from_static(if vehicles.is_empty() { "no_history" } else { "present" }),
            );
        }
    }
    response.headers_mut().insert(
        header::HeaderName::from_static("x-teslatlas-native-process-id"),
        HeaderValue::from_str(&std::process::id().to_string()).expect("process ID is decimal"),
    );
    if let Some(digest) = state.native_config_digest {
        response.headers_mut().insert(
            header::HeaderName::from_static(NATIVE_CONFIG_DIGEST_HEADER),
            HeaderValue::from_str(&digest.to_string()).expect("SHA-256 digest is an HTTP header"),
        );
    }
    response
}
