// SPDX-License-Identifier: AGPL-3.0-only

//! Sends one test event and one check-in to the Sentry project in
//! `TESATLAS_HUB_SENTRY_DSN`, to prove an opt-in setup end to end.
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
    #[cfg(feature = "sentry")]
    sentry::capture_message(
        "tesatlas-hub test event from 192.0.2.7 lat=51.50735 token=abc123 Authorization: Bearer secretvalue",
        sentry::Level::Error,
    );
    telemetry::Job::start("hub-test-checkin", 5).finish(true);
}
