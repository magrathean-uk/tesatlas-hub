// SPDX-License-Identifier: AGPL-3.0-only

use super::*;
use std::io::Write;
use std::sync::{Arc, Mutex};
use tower::ServiceExt;
use tracing::instrument::WithSubscriber;

#[derive(Clone)]
struct CapturedCurrentLog(Arc<Mutex<Vec<u8>>>);
struct CurrentLogWriter(CapturedCurrentLog);
impl Write for CurrentLogWriter {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for CapturedCurrentLog {
    type Writer = CurrentLogWriter;
    fn make_writer(&'a self) -> Self::Writer {
        CurrentLogWriter(self.clone())
    }
}

#[tokio::test]
async fn mt4_5_unknown_current_key_stops_the_worker_and_keeps_serving() {
    let temporary = crate::private_tempdir().unwrap();
    let store = HubStore::initialize(temporary.path()).unwrap();
    store
        .register_import_source("stored-private-source-key", 1000, false)
        .unwrap();
    let vehicle_id = Uuid::parse_str("12345678-abcd-4abc-8abc-123456789abc").unwrap();
    let password_file = temporary.path().join("intentionally-absent-password");
    let config = ImportSourceCurrentConfig {
        source_url: "postgresql://fixture-reader@source.example/sourcedb".into(),
        source_key: "unmatched-private-key".into(),
        vehicle_id,
        car_id: 987654321,
        password_file: password_file.clone(),
    };
    let admission = crate::hub_user_process::AdmittedUserHub::for_test(temporary.path()).unwrap();
    let captured = CapturedCurrentLog(Arc::new(Mutex::new(Vec::new())));
    let subscriber = tracing_subscriber::fmt()
        .with_ansi(false)
        .without_time()
        .with_writer(captured.clone())
        .finish();
    tokio::time::timeout(
        Duration::from_millis(300),
        run(
            store.clone(),
            config,
            admission,
            std::future::pending::<()>(),
        )
        .with_subscriber(subscriber),
    )
    .await
    .expect("unmatched worker must stop before remote polling");
    let log = String::from_utf8(captured.0.lock().unwrap().clone()).unwrap();
    assert_eq!(log.lines().count(), 1, "one error event");
    assert!(log.contains("ERROR"), "an error was logged");
    assert_eq!(log.matches("unmatched_import_source").count(), 1, "one fixed code");
    assert!(log.contains("current position worker stopped"), "stop event");
    for private in [
        "unmatched-private-key",
        "stored-private-source-key",
        "fixture-reader",
        "source.example",
        "postgresql://fixture-reader@source.example/sourcedb",
        "intentionally-absent-password",
        "987654321",
        "12345678-abcd-4abc-8abc-123456789abc",
    ] {
        assert!(!log.contains(private), "private value in log");
    }
    assert!(!log.contains(password_file.to_string_lossy().as_ref()), "private path in log");
    let response = crate::api::server::router(store)
        .oneshot(
            axum::http::Request::builder()
                .uri("/healthz")
                .body(axum::body::Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(
        response.status(),
        axum::http::StatusCode::OK,
        "the actual health router still serves after worker refusal"
    );
}

#[tokio::test(start_paused = true)]
async fn a_failing_current_source_is_logged_once_with_a_fixed_code() {
    let temporary = crate::private_tempdir().unwrap();
    let store = HubStore::initialize(temporary.path()).unwrap();
    store
        .register_import_source("home-source", 1000, false)
        .unwrap();
    let config = ImportSourceCurrentConfig {
        source_url: "postgresql://fixture-reader@source.example/sourcedb".into(),
        source_key: "home-source".into(),
        vehicle_id: Uuid::new_v4(),
        car_id: 42,
        password_file: temporary.path().join("intentionally-absent-password"),
    };
    let admission = crate::hub_user_process::AdmittedUserHub::for_test(temporary.path()).unwrap();
    let captured = CapturedCurrentLog(Arc::new(Mutex::new(Vec::new())));
    let subscriber = tracing_subscriber::fmt()
        .with_ansi(false)
        .without_time()
        .with_writer(captured.clone())
        .finish();
    // Long enough for several retries at the longest delay.
    tokio::time::timeout(
        Duration::from_secs(3600),
        run(store, config, admission, std::future::pending::<()>()).with_subscriber(subscriber),
    )
    .await
    .expect_err("the worker keeps retrying");
    let log = String::from_utf8(captured.0.lock().unwrap().clone()).unwrap();
    assert_eq!(log.matches("password_file_unusable").count(), 1, "one line per cause: {log}");
    for private in ["fixture-reader", "source.example", "intentionally-absent-password"] {
        assert!(!log.contains(private), "{log}");
    }
}

#[test]
fn a_reader_failure_is_named_by_what_the_owner_can_check() {
    for (error, code) in [
        (SourceDbReaderError::ConnectTimedOut, "connection_failed"),
        (
            SourceDbReaderError::SourceIo(std::io::Error::other("source.example")),
            "connection_failed",
        ),
        (SourceDbReaderError::NativeTrustStoreUnavailable, "trust_store_unavailable"),
        (SourceDbReaderError::SourceRoleWritable, "role_privileges_refused"),
        (SourceDbReaderError::SourceReplyTimedOut, "query_failed"),
    ] {
        assert_eq!(PollError::from_reader(&error).code(), code);
    }
}
