// SPDX-License-Identifier: AGPL-3.0-only

//! Sends one test event, one trace and one check-in to the Sentry project in
//! `TESATLAS_HUB_SENTRY_DSN`, to prove an opt-in setup end to end. The strings
//! are fake values the scrubber must remove.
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
    {
        let transaction = sentry::start_transaction(sentry::TransactionContext::new("test.request password: hunter2", "http.server"));
        let child = transaction.start_child("http.client", "GET http://192.0.2.7:4000/api?token=abc123");
        child.set_data("password", "hunter2".into());
        child.set_data("addr", "192.0.2.7:443".into());
        child.finish();
        transaction.finish();
        sentry::capture_message(
            "tesatlas-hub test event: password: hunter2 | Credentials { token: \"abc123\", secret: \"s3cret\" } | {\"refresh_token\": \"short\"} | postgres://user:pw9@192.0.2.7:5432/db | https://192.0.2.7/x?key=qq1 | Authorization=Bearer bearer77 | addr=192.0.2.7:443 | lat=51.50735",
            sentry::Level::Error,
        );
    }
    telemetry::Job::start("hub-test-checkin", 5).finish(true);
}
