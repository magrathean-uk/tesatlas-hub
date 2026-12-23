// SPDX-License-Identifier: AGPL-3.0-only

//! Catalogue work of a request, off the async runtime. SQLite calls block, and
//! one that writes can wait for another writer for seconds: on a runtime
//! thread that wait would stop every other request, held wait and collector
//! task the thread serves.

use super::*;

impl AppState {
    /// Runs `work` on the blocking pool, holding one permit of `slots`. The
    /// worker owns the permit, so the bound holds even when its HTTP caller
    /// times out or goes away. `None` when the work could not be run.
    pub(super) async fn run_blocking<T: Send + 'static>(
        &self,
        slots: &Arc<tokio::sync::Semaphore>,
        work: impl FnOnce(AppState) -> T + Send + 'static,
    ) -> Option<T> {
        let permit = Arc::clone(slots).acquire_owned().await.ok()?;
        self.run_admitted(permit, work).await
    }

    /// [`Self::run_blocking`] for a caller that already holds its permit.
    pub(super) async fn run_admitted<T: Send + 'static>(
        &self,
        permit: tokio::sync::OwnedSemaphorePermit,
        work: impl FnOnce(AppState) -> T + Send + 'static,
    ) -> Option<T> {
        let state = self.clone();
        tokio::task::spawn_blocking(move || {
            let _permit = permit;
            work(state)
        })
        .await
        .ok()
    }

    /// A control response that verifies stored lineage packs, one at a time.
    pub(super) async fn sync_control_response(
        &self,
        work: impl FnOnce(AppState) -> Response + Send + 'static,
    ) -> Response {
        self.run_blocking(&self.sync_control_slots, work)
            .await
            .unwrap_or_else(|| StatusCode::SERVICE_UNAVAILABLE.into_response())
    }

    /// A control response that reads the catalogue and may record leases. It
    /// never waits behind the pack verification of
    /// [`Self::sync_control_response`].
    pub(super) async fn store_response(
        &self,
        work: impl FnOnce(AppState) -> Response + Send + 'static,
    ) -> Response {
        self.run_blocking(&self.store_slots, work)
            .await
            .unwrap_or_else(|| StatusCode::SERVICE_UNAVAILABLE.into_response())
    }
}
