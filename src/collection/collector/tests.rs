// SPDX-License-Identifier: AGPL-3.0-only

use std::{
    fs,
    os::unix::fs::PermissionsExt,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};

use axum::{
    Router,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
    routing::{get, post},
};
use futures_util::{SinkExt, StreamExt};
use serde_json::json;
use tokio::net::TcpListener;
use tokio_tungstenite::{accept_async, tungstenite::Message};

use super::*;
use crate::{
    credentials::{LegacyAuthManager, OwnerTokens},
    db::{SourceDescriptor, StoreReadFault, SyncMutation, SyncMutationClaim, VehicleDescriptor},
    lifecycle::OpenSessionState,
    owner_api::{ProviderSecrets, Vehicle, VehicleData},
};

// Cache ownership counts are process-wide, so real adapter fixtures share this lock.
static TERRAIN_CACHE_TEST_SERIAL: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// Independent test observation of ciphertext immutability after admission loss.
/// It never supplies credentials or a generation to a running manager.
fn collector_pair_snapshot(store: &HubStore, fleet: bool) -> Option<(Vec<u8>,Vec<u8>,Option<Uuid>,i64,i64)> {
    use rusqlite::OptionalExtension;
    store.open().expect("snapshot observer").query_row("SELECT access_envelope,refresh_envelope,generation,expires_at,next_refresh_at FROM credential_pairs WHERE account_id=1 AND slot=?1",[if fleet { "fleet_api" } else { "owner_api" }],|r| {
        let generation: String = r.get(2)?;
        Ok((r.get(0)?,r.get(1)?,Uuid::parse_str(&generation).ok(),r.get(3)?,r.get(4)?))
    }).optional().expect("snapshot")
}
fn collector_unresolved(store: &HubStore, fleet: bool) -> Result<bool,crate::db::StoreError> {
    store.open()?.query_row("SELECT EXISTS(SELECT 1 FROM credential_refresh_attempts a JOIN outbound_request_receipts r ON r.id=a.receipt_id WHERE a.slot=?1 AND r.outcome='started')",[if fleet { "fleet_api" } else { "owner_api" }],|r| r.get(0)).map_err(crate::db::StoreError::Query)
}

/// A private data directory with a new, empty store, its catalogue copied from one this
/// process migrated once: a test with many cases does not run every schema step for each.
fn migrated_store() -> (tempfile::TempDir, HubStore) {
    static CATALOGUE: std::sync::OnceLock<(Vec<u8>, fs::Permissions)> = std::sync::OnceLock::new();
    let (catalogue, permissions) = CATALOGUE.get_or_init(|| {
        let directory = crate::private_tempdir().expect("template directory");
        let store = HubStore::initialize(directory.path()).expect("template store");
        // The file alone is copied, so nothing may be left in the write-ahead log.
        let busy: i64 = store
            .open()
            .expect("template catalogue")
            .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |row| row.get(0))
            .expect("checkpoint");
        assert_eq!(busy, 0, "the whole log is in the catalogue");
        (
            fs::read(store.database_path()).expect("template bytes"),
            fs::metadata(store.database_path()).expect("template mode").permissions(),
        )
    });
    let directory = crate::private_tempdir().expect("temporary store");
    let database = directory.path().join("hub.sqlite");
    fs::write(&database, catalogue).expect("copy the catalogue");
    fs::set_permissions(&database, permissions.clone()).expect("catalogue mode");
    let store = HubStore::initialize(directory.path()).expect("store");
    (directory, store)
}

/// Shorten the busy timeout of `store`, for a test that holds the write lock itself and
/// would otherwise sit through the production wait at each refused `BEGIN`.
fn shorten_busy_timeout(store: &HubStore) {
    let production: i64 = store
        .open()
        .expect("catalogue")
        .query_row("PRAGMA busy_timeout", [], |row| row.get(0))
        .expect("busy timeout");
    assert_eq!(production, 5_000, "the production wait for another writer");
    // `HubStore::open` hands it to every writable connection of this store and its clones.
    store
        .instrumentation()
        .busy_timeout
        .set(Duration::from_millis(100))
        .expect("shortened once");
}

// Opt-in step measurements keep ordinary test output quiet.
macro_rules! terrain_test_timing {
    ($($arg:tt)*) => {
        if std::env::var_os("TESATLAS_TEST_TIMING").is_some() {
            eprintln!($($arg)*);
        }
    };
}

include!("tests/runtime_and_setup.rs");
include!("tests/legacy_auth.rs");
include!("tests/projection_and_outbox.rs");
include!("tests/close_count.rs");
include!("tests/supervised_restart.rs");
include!("tests/cadence_wait.rs");
include!("tests/scheduler.rs");
include!("tests/scheduler_core.rs");
include!("tests/durable_state.rs");
include!("tests/retry_pacing.rs");
include!("tests/error_policy.rs");
include!("tests/holds_and_actions.rs");
include!("tests/refusals.rs");
include!("tests/request_counter.rs");
include!("tests/request_counter_month.rs");
include!("tests/request_counter_b2.rs");
include!("tests/free_state_checks.rs");
include!("tests/sleep_policy.rs");
include!("tests/stream_evidence.rs");
include!("tests/stream_evidence_b2.rs");
include!("tests/no_wake_journey.rs");
include!("tests/terrain.rs");
#[path = "tests/geocoder_gate.rs"]
mod geocoder_gate;
// C9 Part W worker scheduling and diagnostics.
#[path = "tests/terrain_acquisition.rs"]
mod terrain_acquisition;
#[path = "tests/terrain_passes.rs"]
mod terrain_passes;
#[path = "tests/terrain_samples.rs"]
mod terrain_samples;
#[path = "tests/terrain_worker.rs"]
pub(super) mod terrain_worker;
// M04-T01: restart, network loss, expiry and the window; the refused state.
#[path = "tests/collector_resilience.rs"]
mod collector_resilience;
#[path = "tests/owner_api_refused.rs"]
mod owner_api_refused;
// M03-T12: the collector's seed of the Hub id range.
#[path = "tests/import_seam_hub_ids.rs"]
mod import_seam_hub_ids;
// M04-T06: a failed publication removes the unretained pack it wrote.
#[path = "tests/orphan_pack.rs"]
mod orphan_pack;
include!("tests/provider_secret_scrub.rs");
include!("tests/loop_waiting.rs");
include!("tests/loop_drain.rs");
include!("tests/credential_integration.rs");
include!("tests/credential_stop_and_retry.rs");
include!("tests/stream_drain_and_leases.rs");
include!("tests/publication_failure_log.rs");
include!("tests/drain_delivery.rs");
include!("tests/quiet_stream_sleep.rs");
include!("tests/supervised_fix2.rs");
include!("tests/late_denial.rs");
include!("tests/write_guard.rs");
include!("tests/write_guard_f3.rs");
include!("tests/optional_work_faults.rs");
include!("tests/billing_probe_and_downtime.rs");
include!("tests/refusal_probe.rs");
include!("tests/unlisted_evidence.rs");
include!("tests/refusal_probe_loop.rs");
include!("tests/refusal_start_and_retry.rs");
include!("tests/owner_settings_kept.rs");
