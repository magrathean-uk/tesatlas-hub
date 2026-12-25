// SPDX-License-Identifier: AGPL-3.0-only

//! C7 part C test for the enrichment caller (spec section 7.5, C7 T72): the
//! pre-claim gate leaves a refused or paced job pending, untouched. A store
//! with one pending job, a geocoder turned on for the public host, a stored
//! refusal record, a limiter of the test's own and an injected `now_ms`;
//! nothing is sent.

use super::*;
use std::sync::{Arc, Mutex};

/// The job seeded the way the kept `disabled_geocoder_leaves_pending_jobs_untouched`
/// seeds its own (C7 T72).
const JOB_KEY: &str = "gate-closed-job";

fn store_with_pending_job() -> (tempfile::TempDir, HubStore) {
    let temp = crate::private_tempdir().expect("temporary store");
    let store = HubStore::initialize(temp.path()).expect("store");
    let source = store
        .register_source(&SourceDescriptor::new("test", "geocoder-gate"), 1_000)
        .expect("source");
    let vehicle = store
        .register_vehicle(&VehicleDescriptor::new(source.source_id, "vehicle"), 1_000)
        .expect("vehicle");
    store
        .open()
        .expect("database")
        .execute(
            "INSERT INTO address_enrichment_jobs(
                    job_key, vehicle_id, target_type, target_id, field,
                    latitude, longitude, status, attempts, next_attempt_ms,
                    lease_until_ms
                 ) VALUES (?1, ?2, 'drive', 1, 'start_address', 1.0, 2.0,
                           'pending', 0, 0, 0)",
            rusqlite::params![JOB_KEY, vehicle.vehicle_id.to_string()],
        )
        .expect("address job");
    (temp, store)
}

fn config_with_public_geocoder(directory: &std::path::Path) -> HubConfig {
    HubConfig {
        data_dir: directory.to_path_buf(),
        bind: "127.0.0.1:8080".parse().expect("bind"),
        tls: None,
        http: Default::default(),
        pairing: Default::default(),
        backup: Default::default(),
        history: Default::default(),
        collector: crate::config::CollectorConfig::default(),
        geocoder: crate::config::GeocoderConfig {
            enabled: true,
            endpoint: Some("https://nominatim.openstreetmap.org/".to_owned()),
            ..crate::config::GeocoderConfig::default()
        },
        import_source: crate::config::ImportSourceConfig::default(),
        terrain: TerrainConfig::default(),
    }
}

/// The job's `(status, attempts, last_error)`.
fn job_state(store: &HubStore) -> (String, i64, Option<String>) {
    store
        .open()
        .expect("database")
        .query_row(
            "SELECT status, attempts, last_error FROM address_enrichment_jobs WHERE job_key = ?1",
            [JOB_KEY],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .expect("job state")
}

#[tokio::test]
async fn c7_t72_jobs_pending() {
    let (temp, store) = store_with_pending_job();
    let config = config_with_public_geocoder(temp.path());
    assert!(config.geocoder.enabled);
    let limiter = crate::geocoder::isolate_global_limiter_for_test();
    let cursor_key = CursorKey::from_bytes([7; 32]);
    store
        .set_geocoder_provider_state(Some(
            r#"{"v":1,"endpoint":"https://nominatim.openstreetmap.org:443/","host":"nominatim.openstreetmap.org","status":429,"refusals":1,"since_ms":1000,"until_ms":3601000}"#,
        ))
        .expect("record");

    // While the pause is in force nothing is claimed: the job is untouched, not
    // retried with an error (without the gate it would be claimed and retried
    // with the test-build refusal of the public host).
    assert!(
        !run_address_enrichment_once(&store, &config, &cursor_key, &[], 1_000)
            .await
            .expect("a refused step")
    );
    assert_eq!(job_state(&store), ("pending".to_owned(), 0, None));

    // The same while the endpoint's next slot is not free, with no record.
    store.set_geocoder_provider_state(None).expect("no record");
    *limiter.lock().unwrap() = Some(std::time::Instant::now());
    assert!(
        !run_address_enrichment_once(&store, &config, &cursor_key, &[], 1_000)
            .await
            .expect("a paced step")
    );
    assert_eq!(job_state(&store), ("pending".to_owned(), 0, None));

    // Control: with the gate open the same step does claim the job, and this
    // build's refusal of the public host retries it with the kept error text.
    *limiter.lock().unwrap() = None;
    assert!(
        !run_address_enrichment_once(&store, &config, &cursor_key, &[], 1_000)
            .await
            .expect("an open step")
    );
    let (status, attempts, last_error) = job_state(&store);
    assert_eq!(status, "retry");
    assert_eq!(attempts, 1);
    assert_eq!(last_error.as_deref(), Some("geocoder endpoint is invalid"));
}

/// Every line at INFO and above that this thread logs while the value lives.
struct Lines(Arc<Mutex<Vec<u8>>>, #[allow(dead_code)] tracing::subscriber::DefaultGuard);

struct LineWriter(Arc<Mutex<Vec<u8>>>);

impl std::io::Write for LineWriter {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().expect("log buffer").extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Lines {
    fn capture() -> Self {
        let buffer = Arc::new(Mutex::new(Vec::new()));
        let writer = Arc::clone(&buffer);
        let subscriber = tracing_subscriber::fmt()
            .with_ansi(false)
            // A time such as 10:25:31.012345Z holds "1.0".
            .without_time()
            .with_max_level(tracing::Level::INFO)
            .with_writer(move || LineWriter(Arc::clone(&writer)))
            .finish();
        Self(buffer, tracing::subscriber::set_default(subscriber))
    }

    fn text(&self) -> String {
        String::from_utf8_lossy(&self.0.lock().expect("log buffer")).into_owned()
    }
}

/// One more pending job, at a point of its own.
fn add_job(store: &HubStore, target_id: i64, latitude: f64) {
    store
        .open()
        .expect("database")
        .execute(
            "INSERT INTO address_enrichment_jobs(
                    job_key, vehicle_id, target_type, target_id, field,
                    latitude, longitude, status, attempts, next_attempt_ms,
                    lease_until_ms
                 ) SELECT 'job-' || ?1, vehicle_id, 'drive', ?1, 'start_address', ?2, 2.0,
                          'pending', 0, 0, 0
                 FROM address_enrichment_jobs WHERE job_key = ?3",
            rusqlite::params![target_id, latitude, JOB_KEY],
        )
        .expect("address job");
}

#[tokio::test]
async fn lookup_failure_and_recovery_are_logged_once() {
    let (temp, store) = store_with_pending_job();
    let mut config = config_with_public_geocoder(temp.path());
    config.geocoder.endpoint = Some("https://geo.example.test/".to_owned());
    let limiter = crate::geocoder::isolate_global_limiter_for_test();
    crate::geocoder::isolate_lookup_health_for_test();
    let cursor_key = CursorKey::from_bytes([7; 32]);
    let lines = Lines::capture();
    let step = async |body: &'static str, now_ms: i64| {
        *limiter.lock().unwrap() = None;
        crate::geocoder::script_body_for_test(body);
        run_address_enrichment_once(&store, &config, &cursor_key, &[], now_ms)
            .await
            .expect("a step");
    };
    let failing = || lines.text().matches("address_lookup_failing").count();
    let working = || lines.text().matches("address_lookup_working").count();
    const ANSWER: &str = r#"{"osm_type":"node","osm_id":7,"display_name":"Synthetic Place"}"#;

    step("[]", 1_000_000).await;
    assert_eq!((failing(), working()), (1, 0), "{}", lines.text());
    assert!(lines.text().contains("responseRead"), "{}", lines.text());
    step("[]", 2_000_000).await;
    assert_eq!((failing(), working()), (1, 0), "a repeat is silent");

    step(ANSWER, 3_000_000).await;
    assert_eq!(job_state(&store).0, "complete");
    assert_eq!((failing(), working()), (1, 1), "{}", lines.text());

    // Within the hour a new failure stays quiet, and so does the recovery from it.
    add_job(&store, 2, 3.0);
    step("[]", 4_000_000).await;
    step(ANSWER, 5_000_000).await;
    assert_eq!((failing(), working()), (1, 1), "{}", lines.text());

    let text = lines.text();
    for private in ["Synthetic", "geo.example", "latitude", "1.0", JOB_KEY] {
        assert!(!text.contains(private), "{private}: {text}");
    }
}

#[tokio::test]
async fn a_cached_answer_does_not_say_that_the_lookup_works_again() {
    let (temp, store) = store_with_pending_job();
    let mut config = config_with_public_geocoder(temp.path());
    config.geocoder.endpoint = Some("https://geo.example.test/".to_owned());
    let limiter = crate::geocoder::isolate_global_limiter_for_test();
    let cursor_key = CursorKey::from_bytes([7; 32]);
    let step = async |body: Option<&'static str>, now_ms: i64| {
        *limiter.lock().unwrap() = None;
        if let Some(body) = body {
            crate::geocoder::script_body_for_test(body);
        }
        run_address_enrichment_once(&store, &config, &cursor_key, &[], now_ms)
            .await
            .expect("a step");
    };
    // Fill the cache for the first job's point, before anything fails.
    crate::geocoder::isolate_lookup_health_for_test();
    step(Some(r#"{"osm_type":"node","osm_id":7,"display_name":"Synthetic Place"}"#), 1_000_000).await;
    let lines = Lines::capture();
    add_job(&store, 2, 3.0);
    step(Some("[]"), 2_000_000).await;
    add_job(&store, 3, 1.0);
    step(None, 2_000_001).await;
    assert_eq!(lines.text().matches("address_lookup_failing").count(), 1, "{}", lines.text());
    assert_eq!(lines.text().matches("address_lookup_working").count(), 0, "{}", lines.text());
}
