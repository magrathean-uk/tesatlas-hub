// SPDX-License-Identifier: AGPL-3.0-only

//! Sends one test error event and one check-in to the Sentry project in
//! `TESATLAS_HUB_SENTRY_DSN`, to prove an opt-in setup end to end. The event
//! carries only its call site and the allow-listed `packs` count; the fake
//! values in its message and fields, the direct SDK message and the trace must
//! not arrive.
//!
//! `TESATLAS_HUB_SENTRY_DSN=... cargo run --example sentry_test_event --features sentry`

use tesatlas_hub::runtime::telemetry;

fn main() {
    tesatlas_hub::crypto::install_default_provider();
    let _guard = telemetry::init();
    if !telemetry::enabled() {
        eprintln!("reporting is off: set {} and build with --features sentry", telemetry::DSN_ENV);
        std::process::exit(2);
    }
    telemetry::install_logging(tracing_subscriber::EnvFilter::new("info"), tracing_subscriber::fmt::layer());
    #[cfg(feature = "sentry")]
    {
        let transaction = sentry::start_transaction(sentry::TransactionContext::new("test.request password: hunter2", "http.server"));
        transaction.finish();
        sentry::capture_message("tesatlas-hub test message: password: hunter2 | postgres://user:pw9@192.0.2.7:5432/db", sentry::Level::Error);
    }
    tracing::error!(
        packs = 3u64,
        host = "192.0.2.7",
        error = "token=abc123",
        "tesatlas-hub test event: password: hunter2 | lat=51.50735"
    );
    telemetry::Job::start("hub-test-checkin", 5).finish(true);
}
