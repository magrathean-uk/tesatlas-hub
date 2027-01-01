// SPDX-License-Identifier: AGPL-3.0-only

//! The CLI halves of the readiness, cadence and Fleet reconnect rules (B2
//! clarification 3): the `status` document assembled by the production helper,
//! the `doctor` command, eligibility, and the managed Serve and bounded Observe
//! entries with an invalid cadence. Synthetic data in temporary Hubs; no network.
//! Fixtures use the library's public surface and plain SQL for the rows that only
//! the collector itself writes.

use std::{fs, os::unix::fs::PermissionsExt, path::Path, time::Duration};

use rusqlite::{Connection, params};
use tesatlas_hub::{
    config::HubConfig,
    db::{HubStore, },
    fleet_api::FleetRegion,
    fleet_credentials::FleetSetupCredentials,
    
    
};
use uuid::Uuid;

use crate::{Cli, Command, build_status_report, collector_can_start, run};

const SCOPED_ACCESS: &str = "e30.eyJzY3AiOlsib3BlbmlkIiwidmVoaWNsZV9kZXZpY2VfZGF0YSIsInZlaGljbGVfbG9jYXRpb24iLCJ2ZWhpY2xlX2NtZHMiLCJ2ZWhpY2xlX2NoYXJnaW5nX2NtZHMiXX0.sig";
const NOW_MS: i64 = 1_800_000_000_000;
// B2 apply, R3C-04: a back-off at the silence tolerance is clamped now, so the cadence
// fault these tests use is a request timeout above its range.
const FAULT: &str = "interval_seconds = 300\nrequest_timeout_seconds = 121";
const FAULT_MESSAGE: &str = "collector setting collector.request_timeout_seconds = 121 must be \
                              between 1 and 120 seconds inclusive";

fn real_now_ms() -> i64 {
    i64::try_from(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_millis(),
    )
    .expect("clock range")
}

fn private_hub() -> (tempfile::TempDir, HubStore) {
    let temporary = tempfile::tempdir().expect("temporary Hub");
    fs::set_permissions(temporary.path(), fs::Permissions::from_mode(0o700))
        .expect("private data directory");
    let store = HubStore::initialize(temporary.path()).expect("store");
    (temporary, store)
}

fn write_config(directory: &Path, name: &str, collector: &str) -> std::path::PathBuf {
    let path = directory.join(name);
    fs::write(
        &path,
        format!("data_dir = {directory:?}\nbind = '127.0.0.1:18443'\n\n[collector]\n{collector}\n"),
    )
    .expect("write config");
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).expect("private config");
    path
}

fn load(directory: &Path, name: &str, collector: &str) -> HubConfig {
    HubConfig::load(write_config(directory, name, collector)).expect("config")
}

fn sql(store: &HubStore) -> Connection {
    let connection = Connection::open(store.database_path()).expect("catalogue connection");
    connection
        .busy_timeout(Duration::from_secs(5))
        .expect("busy timeout");
    connection
}

/// A lease row with explicit timing and state.
fn lease(store: &HubStore, started: i64, heartbeat: i64, until: i64, state: &str) {
    let connection = sql(store);
    connection
        .execute("DELETE FROM supervised_collector_lease", [])
        .expect("clear lease");
    connection
        .execute(
            "INSERT INTO supervised_collector_lease(singleton_id, instance_id, state,
                 started_at_ms, heartbeat_at_ms, lease_until_ms)
             VALUES (1, ?1, ?2, ?3, ?4, ?5)",
            params![Uuid::new_v4().to_string(), state, started, heartbeat, until],
        )
        .expect("lease row");
}

fn account(store: &HubStore, mode: &str, state: &str) {
    sql(store)
        .execute(
            "INSERT INTO collector_account_state(singleton_id, mode, config_fingerprint,
                 state, reason_code, since_ms, rate_limited_until_ms, next_probe_ms,
                 updated_at_ms)
             VALUES (1, ?1, ?2, ?3, ?3, ?4, NULL, NULL, ?4)
             ON CONFLICT(singleton_id) DO UPDATE SET mode = ?1, state = ?3,
                 reason_code = ?3",
            params![mode, "a".repeat(64), state, NOW_MS],
        )
        .expect("account row");
}

fn auth_row(
    store: &HubStore,
    state: &str,
    reason: Option<&str>,
    collecting: bool,
    generation: Option<Uuid>,
    mode: Option<&str>,
    skew: bool,
) {
    sql(store)
        .execute(
            "INSERT INTO collector_auth_state(singleton_id, state, reason, collecting,
                 retry_at, stopped_generation, stopped_mode, fuse_consecutive,
                 fuse_generation, fuse_last_rejection_at, fuse_pause_until, clock_skew,
                 updated_at_ms)
             VALUES (1, ?1, ?2, ?3, NULL, ?4, ?5, 0, NULL, NULL, NULL, ?6, ?7)
             ON CONFLICT(singleton_id) DO UPDATE SET state = ?1, reason = ?2,
                 collecting = ?3, stopped_generation = ?4, stopped_mode = ?5,
                 clock_skew = ?6, updated_at_ms = ?7",
            params![
                state,
                reason,
                i64::from(collecting),
                generation.map(|value| value.to_string()),
                mode,
                i64::from(skew),
                NOW_MS
            ],
        )
        .expect("auth row");
}

/// The started refresh receipt, input fence and binding of an unresolved token
/// refresh, as `begin_*_refresh` writes them.
fn unresolved_refresh(store: &HubStore, transport: &str, generation: Uuid) {
    tesatlas_hub::auth::credential_sign_in::begin_refresh_for_test(store.database_path().parent().expect("data directory"), transport != "legacy_auth", generation).expect("real fenced attempt");
}

fn refresh_image(store: &HubStore) -> [u8; 32] {
    use sha2::Digest;
    let connection = sql(store);
    let mut digest = sha2::Sha256::new();
    for query in ["SELECT * FROM credential_refresh_attempts", "SELECT * FROM outbound_request_receipts"] {
        let mut statement = connection.prepare(query).expect("receipt snapshot");
        let columns = statement.column_count();
        let mut rows = statement.query([]).expect("receipt rows");
        while let Some(row) = rows.next().expect("receipt row") {
            for column in 0..columns {
                use rusqlite::types::ValueRef;
                match row.get_ref(column).expect("clear metadata") {
                    ValueRef::Null => digest.update([0]),
                    ValueRef::Integer(value) => { digest.update([1]); digest.update(value.to_be_bytes()); }
                    ValueRef::Real(value) => { digest.update([2]); digest.update(value.to_bits().to_be_bytes()); }
                    ValueRef::Text(value) => { digest.update([3]); digest.update((value.len() as u64).to_be_bytes()); digest.update(value); }
                    ValueRef::Blob(value) => { digest.update([4]); digest.update((value.len() as u64).to_be_bytes()); digest.update(value); }
                }
            }
        }
    }
    digest.finalize().into()
}

fn gap(store: &HubStore, kind: &str, started: i64, ended: Option<i64>, alert: bool) {
    sql(store)
        .execute(
            "INSERT INTO collection_gaps(vehicle_id, kind, started_at_ms, ended_at_ms,
                 alert, notified_at_ms, created_at_ms)
             VALUES (NULL, ?1, ?2, ?3, ?4, NULL, ?2)",
            params![kind, started, ended, i64::from(alert)],
        )
        .expect("gap row");
}

/// A real encrypted Legacy pair; returns its generation.
fn legacy_pair(
    directory: &Path,
    store: &HubStore,
    access: &str,
    refresh: &str,
    schedule: Option<(i64, i64)>,
) -> Uuid {
    assert!(store.database_path().parent() == Some(directory), "fixture store path");
    let generation = tesatlas_hub::auth::credential_sign_in::seed_owner_pair_for_test(directory, access, refresh, schedule).expect("real entry");
    assert!(tesatlas_hub::auth::credential_sign_in::record_provider_admission_for_test(directory).expect("C5 integrity record"));
    generation
}

fn fleet_pair(directory: &Path, store: &HubStore) -> Uuid {
    tesatlas_hub::legacy_owner_credentials::load_or_create_cursor_key(directory)
        .expect("cursor key");
    let credentials = FleetSetupCredentials::new(
        SCOPED_ACCESS.to_owned(),
        "fleet-refresh".to_owned(),
        "fleet-client".to_owned(),
        FleetRegion::EuropeMiddleEastAndAfrica,
        28_800,
    )
    .expect("fleet credentials");
    assert!(store.database_path().parent() == Some(directory), "fixture store path");
    tesatlas_hub::auth::credential_sign_in::seed_own_fleet_pair_for_test(directory, &credentials).expect("own Fleet grant")
}

fn jwt(exp: i64) -> String {
    use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
    format!(
        "{}.{}.signature",
        URL_SAFE_NO_PAD.encode(br#"{"alg":"none"}"#),
        URL_SAFE_NO_PAD.encode(format!(r#"{{"exp":{exp}}}"#))
    )
}

/// An imported, enabled car so a collector can start.
fn seed_car(store: &HubStore) {
    seed_car_with_drives(store, &[]);
}

/// The same, with closed drives of these IDs, which have no position.
fn seed_car_with_drives(store: &HubStore, drives: &[i64]) {
    use tesatlas_hub::{
        hub_pack::ProjectionCarSettings,
        protocol::CursorKey,
        source_db_import::{SourceDbImportRequest, SourceDbImportScope, publish_history},
        source_db_projection::{SourceDbCar, SourceDbHistory},
    };
    let history = SourceDbHistory {
        cars: vec![SourceDbCar {
            id: 1,
            eid: 5_100_001,
            vid: Some(5_200_001),
            vin: Some("5YJ3E1EA7KF510001".to_owned()),
            name: Some("CLI fixture".to_owned()),
            model: Some("3".to_owned()),
            trim_badging: None,
            marketing_name: None,
            exterior_color: None,
            wheel_type: None,
            spoiler_type: None,
            efficiency_wh_per_km: None,
            settings: ProjectionCarSettings {
                enabled: true,
                use_streaming_api: true,
                ..Default::default()
            },
        }],
        drives: drives
            .iter()
            .map(|id| {
                serde_json::from_value(serde_json::json!({
                    "id": id, "car_id": 1, "start_date_ms": id * 100_000, "end_date_ms": id * 100_000 + 60_000,
                }))
                .expect("synthetic drive")
            })
            .collect(),
        positions: Vec::new(),
        charging_processes: Vec::new(),
        charges: Vec::new(),
        addresses: Vec::new(),
        geofences: Vec::new(),
        states: Vec::new(),
        updates: Vec::new(),
    };
    publish_history(
        store,
        &CursorKey::from_bytes([0xD3; 32]),
        &SourceDbImportRequest {
            new_import_source: false,
            source_key: "cli-readiness-fixture".to_owned(),
            scope: SourceDbImportScope::Selected(1),
            imported_at_ms: real_now_ms() - 60_000,
        },
        &history,
    )
    .expect("seed car");
    for id in drives {
        sql(store)
            .execute(
                "INSERT INTO materialised_drives(vehicle_id, drive_id, car_id, drive_json)
                 SELECT vehicle_id, ?1, 1, '{\"end_date_ms\":1}' FROM vehicles",
                [id],
            )
            .expect("closed drive");
    }
}

fn status(directory: &Path, config: &HubConfig, now_ms: i64) -> serde_json::Value {
    let store = HubStore::open_read_only(directory).expect("read-only store");
    build_status_report(&store, config, now_ms).expect("status report")
}

#[test]
fn status_reports_recorder_freshness_alongside_history_refresh() {
    use tesatlas_hub::{
        config::ImportSourceMode,
        db::{IMPORT_SOURCE_KIND, SourceDescriptor, VehicleDescriptor},
        runtime::recorder_freshness::RECORDER_STALE_AFTER_MS,
        source_db_projection::{SourceDbOpenSession, SourceDbWatermark, SourceDbWatermarks},
    };
    let (temporary, store) = private_hub();
    let mut config = load(temporary.path(), "history.toml", "interval_seconds = 0");
    config.import_source.mode = ImportSourceMode::HistoryOnly;
    let source = store.register_source(&SourceDescriptor::new(IMPORT_SOURCE_KIND, "test-recorder"), NOW_MS)
        .expect("source");
    let vehicle = store.register_vehicle(&VehicleDescriptor::new(source.source_id, "1"), NOW_MS)
        .expect("vehicle");
    let old = NOW_MS - RECORDER_STALE_AFTER_MS - 1;
    store.seed_imported_open_session(source.source_id, vehicle.vehicle_id, 1, &SourceDbOpenSession {
        car_id: 1,
        watermarks: SourceDbWatermarks {
            positions: SourceDbWatermark { max_id: Some(1), max_timestamp_ms: Some(old) },
            ..Default::default()
        },
        ..Default::default()
    }, NOW_MS).expect("source watermark");
    store.record_history_refresh_source(None, NOW_MS).expect("successful refresh");

    let report = status(temporary.path(), &config, NOW_MS);
    assert_eq!(report["ready"], true);
    assert_eq!(report["historyFreshness"]["stale"], false);
    assert_eq!(report["recorderFreshness"], serde_json::json!({
        "recorderLastWroteMs": old,
        "recorderStale": true,
        "recorderStatusReason": "no_new_data",
    }));
}

/// A continuous recorder with a live lease and one car asleep, last heard
/// `minutes_ago`. The mode is set after loading, so this runs on a Mac too.
#[cfg(unix)]
fn recording_hub(minutes_ago: i64) -> (tempfile::TempDir, HubStore, HubConfig, Uuid) {
    let (temporary, store) = private_hub();
    seed_car(&store);
    let mut config = load(temporary.path(), "on.toml", "interval_seconds = 300");
    config.collector.mode = tesatlas_hub::config::CollectionMode::AlwaysOn;
    let now = real_now_ms();
    lease(&store, now - 10_000, now - 1_000, now + 29_000, "active");
    let vehicle = store.published_vehicles().expect("vehicles")[0].vehicle_id;
    asleep_car(&store, vehicle, "none", now - minutes_ago * 60_000);
    (temporary, store, config, vehicle)
}

/// The car's collector row and one stored discovery from the Hub's own source.
#[cfg(unix)]
fn asleep_car(store: &HubStore, vehicle: Uuid, hold: &str, received: i64) {
    use tesatlas_hub::db::SourceDescriptor;
    let source = store
        .register_source(&SourceDescriptor::new("owner_api", "synthetic-account"), received)
        .expect("source");
    let connection = sql(store);
    connection
        .execute(
            "INSERT INTO collector_vehicle_state(vehicle_id, phase, hold, reason_code,
                 phase_since_ms, updated_at_ms)
             VALUES (?1, 'asleep', ?2, 'synthetic', ?3, ?3)",
            params![vehicle.to_string(), hold, received],
        )
        .expect("vehicle state");
    connection
        .execute(
            "INSERT INTO current_observations(vehicle_id, record_type, observation_id,
                 source_id, observed_at_ms, received_at_ms, payload_sha256, payload_json)
             VALUES (?1, 'owner_api_discovery_v1', 900001, ?2, ?3, ?3, ?4, '{}')",
            params![vehicle.to_string(), source.source_id.to_string(), received, [7_u8; 32]],
        )
        .expect("observation");
}

#[cfg(unix)]
fn recording(store: &HubStore, config: &HubConfig) -> tesatlas_hub::runtime::recording_check::Report {
    tesatlas_hub::runtime::recording_check::read(store, config, real_now_ms()).expect("report")
}

#[cfg(unix)]
#[test]
fn recording_check_tells_an_asleep_car_from_a_stopped_recorder() {
    let (_temporary, store, config, vehicle) = recording_hub(10);
    let report = recording(&store, &config);
    assert_eq!(report.reasons, Vec::<&str>::new());
    let line = serde_json::to_string(&report).expect("line");
    assert!(line.starts_with(r#"{"recording":"ok","reasons":[],"oldestContactAgeSeconds":6"#), "{line}");

    let (temporary, store, config, _) = recording_hub(36);
    assert_eq!(recording(&store, &config).reasons, ["contact_stale"]);
    // What `/readyz` asks of the same store still says ready.
    let now = real_now_ms();
    assert_eq!(status(temporary.path(), &config, now)["ready"], true);
    let line = serde_json::to_string(&recording(&store, &config)).expect("line");
    for private in [vehicle.to_string(), "CLI fixture".to_owned(), "5YJ3".to_owned(), temporary.path().display().to_string()] {
        assert!(!line.contains(&private), "{line}");
    }
}

#[cfg(unix)]
#[test]
fn recording_check_fails_on_an_account_refusal() {
    let (_temporary, store, config, _) = recording_hub(1);
    account(&store, "legacy", "owner_api_refused");
    assert_eq!(recording(&store, &config).reasons, ["collector_api_refused"]);
}

#[cfg(unix)]
#[test]
fn recording_check_names_a_missing_login() {
    let (temporary, store) = private_hub();
    let mut config = load(temporary.path(), "on.toml", "interval_seconds = 300");
    config.collector.mode = tesatlas_hub::config::CollectionMode::AlwaysOn;
    assert_eq!(recording(&store, &config).reasons, ["no_stored_login", "no_car_recorded"]);
    seed_car(&store);
    let vehicle = store.published_vehicles().expect("vehicles")[0].vehicle_id;
    asleep_car(&store, vehicle, "none", real_now_ms() - 60_000);
    assert_eq!(recording(&store, &config).reasons, ["no_stored_login"]);
    // With a login, a missing collector is what it says.
    legacy_pair(temporary.path(), &store, "access", "refresh", None);
    assert_eq!(recording(&store, &config).reasons, ["collector_absent"]);
}

/// A second source's rows are history, not the Hub's own contact.
#[cfg(unix)]
#[test]
fn recording_check_ignores_rows_from_a_source_database() {
    let (_temporary, store, config, _) = recording_hub(36);
    sql(&store)
        .execute(
            "UPDATE sources SET source_kind = 'source_db' WHERE source_id IN
                (SELECT source_id FROM current_observations)",
            [],
        )
        .expect("imported rows");
    assert_eq!(recording(&store, &config).reasons, ["contact_missing"]);
}

#[cfg(unix)]
#[test]
fn recording_check_answers_from_the_configuration_without_a_store() {
    let (temporary, _store) = private_hub();
    let path = write_config(temporary.path(), "windows.toml", "interval_seconds = 300");
    let report = tesatlas_hub::runtime::recording_check::check(&path);
    assert_eq!(report.reasons, ["not_always_on"]);
    let mut stdout = Vec::new();
    assert_eq!(crate::answer_recording_check(&path, &mut stdout), 1);
    assert_eq!(
        String::from_utf8(stdout).expect("line"),
        "{\"recording\":\"failed\",\"reasons\":[\"not_always_on\"],\"oldestContactAgeSeconds\":null,\"delivery\":\"unknown\",\"deliveryReasons\":[]}\n",
    );
    let missing = tesatlas_hub::runtime::recording_check::check(&temporary.path().join("none.toml"));
    assert_eq!(
        serde_json::to_string(&missing).expect("line"),
        r#"{"recording":"unknown","reasons":["config_unreadable"],"oldestContactAgeSeconds":null,"delivery":"unknown","deliveryReasons":[]}"#,
    );
}

/// A healthy recorder that also schedules a daily backup.
#[cfg(unix)]
fn recording_hub_with_backups() -> (tempfile::TempDir, HubStore, HubConfig) {
    let (temporary, store, mut config, _) = recording_hub(1);
    config.backup.enabled = true;
    (temporary, store, config)
}

/// The schedule's record as the service writes it.
#[cfg(unix)]
fn backup_record(config: &HubConfig, success_hours_ago: i64, scheduled_failures: u32) {
    use tesatlas_hub::runtime::backup_schedule::state;
    let recorded = state::ScheduleState {
        last_success_ms: Some(real_now_ms() - success_hours_ago * 60 * 60 * 1_000),
        consecutive_scheduled_failures: scheduled_failures,
        ..Default::default()
    };
    state::store(&config.data_dir.join(state::STATE_FILE), &recorded).expect("schedule state");
}

/// The recording half, the backup word and the exit status of one check.
#[cfg(unix)]
fn checked(config: &HubConfig) -> (Vec<&'static str>, Option<&'static str>, u8) {
    let report = tesatlas_hub::runtime::recording_check::check_config(config);
    let line = serde_json::to_value(&report).expect("line");
    let backup = ["ok", "waiting", "failed", "overdue", "unknown"]
        .into_iter()
        .find(|word| line["backup"] == *word);
    assert_eq!(line["recording"] == "ok", report.reasons.is_empty(), "{line}");
    let status = report.exit_status();
    (report.reasons, backup, status)
}

/// A bad backup alone fails the check and leaves `recording` as it is.
#[cfg(unix)]
#[test]
fn recording_check_fails_on_a_backup_that_failed_is_overdue_or_was_not_taken_up() {
    let (_temporary, _store, config) = recording_hub_with_backups();
    // The Hub was not restarted since the schedule was set: there is no record.
    assert_eq!(checked(&config), (vec![], Some("unknown"), 1));
    backup_record(&config, 1, 0);
    assert_eq!(checked(&config), (vec![], Some("ok"), 0));
    backup_record(&config, 1, 1);
    assert_eq!(checked(&config), (vec![], Some("failed"), 1));
    // A day and the six hours of allowance are past.
    backup_record(&config, 31, 0);
    assert_eq!(checked(&config), (vec![], Some("overdue"), 1));
}

#[cfg(unix)]
#[test]
fn recording_check_fails_on_a_stopped_collector_or_a_lost_login_beside_a_good_backup() {
    let (temporary, store, config) = recording_hub_with_backups();
    legacy_pair(temporary.path(), &store, "access", "refresh", None);
    backup_record(&config, 1, 0);
    let now = real_now_ms();
    lease(&store, now - 40_000, now - 30_000, now - 1, "active");
    assert_eq!(checked(&config), (vec!["collector_stale"], Some("ok"), 1));
    lease(&store, now - 10_000, now - 1_000, now + 29_000, "auth_terminal");
    assert_eq!(checked(&config), (vec!["collector_auth_terminal"], Some("ok"), 1));
}

#[cfg(unix)]
#[test]
fn recording_check_says_nothing_about_backups_that_are_not_scheduled() {
    let (_temporary, _store, mut config) = recording_hub_with_backups();
    // A failure left from a schedule that has since been turned off.
    backup_record(&config, 31, 1);
    config.backup.enabled = false;
    let report = tesatlas_hub::runtime::recording_check::check_config(&config);
    assert_eq!(report.exit_status(), 0);
    let age = report.oldest_contact_age_seconds.expect("age");
    assert_eq!(
        serde_json::to_string(&report).expect("line"),
        format!(r#"{{"recording":"ok","reasons":[],"oldestContactAgeSeconds":{age},"delivery":"no_paired_device","deliveryReasons":[]}}"#),
    );
    // A configuration that does not record still answers for its backups.
    config.backup.enabled = true;
    config.collector.mode = tesatlas_hub::config::CollectionMode::Windows;
    assert_eq!(checked(&config), (vec!["not_always_on"], Some("failed"), 1));
}

/// A full 1.x lineage, as the service leaves it: changes queued, a fresh base
/// asked for and the wait marked.
#[cfg(unix)]
#[test]
fn status_and_recording_check_report_a_car_that_cannot_be_fetched() {
    let (temporary, store, config, vehicle) = recording_hub(1);
    let fetchable = serde_json::json!({ "fetchable": true, "reason": null, "notSinceMs": null });
    assert_eq!(status(temporary.path(), &config, real_now_ms())["vehicles"][0]["delivery"], fetchable);
    store.create_pairing("synthetic", 0, i64::MAX).and_then(|invitation| {
        store.claim_pairing(invitation.pairing_id, invitation.secret(), "synthetic phone", real_now_ms())
    }).expect("paired");

    let since = real_now_ms() - 3 * 60 * 60 * 1_000;
    let digest = store.v2_head(vehicle).expect("head").expect("base").2.to_string();
    let connection = sql(&store);
    connection.execute(
        "INSERT INTO sync_mutations(vehicle_id, revision, entity, entity_id, car_id,
             operation, payload_json, published, claimed_until_ms)
         VALUES (?1, 900001, 'drive', 1, 1, 'upsert', '{}', 0, 0)",
        params![vehicle.to_string()],
    ).expect("queued change");
    for (key, value) in [
        (format!("v2_lineage_rebase:{vehicle}"), format!(
            r#"{{"format":1,"head_digest":"{digest}","state":"requested","reason":"synthetic","next_attempt_ms":0}}"#
        )),
        (format!("delivery_waiting:1.x:{vehicle}"), format!(
            r#"{{"head":"1.x:{digest}","reason":"lineage_full","sinceMs":{since},"seenMs":{since}}}"#
        )),
    ] {
        connection.execute("INSERT INTO hub_metadata(key, value) VALUES (?1, ?2)", params![key, value])
            .expect("metadata");
    }
    let report = status(temporary.path(), &config, real_now_ms());
    assert_eq!(report["vehicles"][0]["delivery"], serde_json::json!({
        "fetchable": false, "reason": "lineage_full", "notSinceMs": since,
    }));

    let read_only = HubStore::open_read_only(temporary.path()).expect("read-only store");
    let report = recording(&read_only, &config);
    assert_eq!(report.reasons, Vec::<&str>::new());
    assert_eq!(report.delivery_reasons, ["delivery_stalled"]);
    assert_eq!(report.exit_status(), 1);
}

/// An imported car that never got a 1.x base is in no published list and has
/// no collector state.
#[cfg(unix)]
#[test]
fn a_car_that_was_never_published_is_judged_too() {
    use tesatlas_hub::db::{IMPORT_SOURCE_KIND, SourceDescriptor, VehicleDescriptor};
    let (temporary, store, config, _vehicle) = recording_hub(1);
    store.create_pairing("synthetic", 0, i64::MAX).and_then(|invitation| {
        store.claim_pairing(invitation.pairing_id, invitation.secret(), "synthetic phone", real_now_ms())
    }).expect("paired");
    let source = store.register_source(&SourceDescriptor::new(IMPORT_SOURCE_KIND, "second"), real_now_ms())
        .expect("source");
    let second = store.register_vehicle(&VehicleDescriptor::new(source.source_id, "2"), real_now_ms())
        .expect("vehicle").vehicle_id;
    assert_eq!(recording(&store, &config).delivery, tesatlas_hub::runtime::recording_check::Delivery::Ok,
        "nothing closed yet");
    sql(&store).execute(
        "INSERT INTO materialised_drives(vehicle_id, drive_id, car_id, drive_json)
         VALUES (?1, 1, 1, '{\"end_date_ms\":1}')",
        params![second.to_string()],
    ).expect("closed drive");
    let report = recording(&store, &config);
    assert_eq!(report.delivery, tesatlas_hub::runtime::recording_check::Delivery::Waiting);

    let since = real_now_ms() - 3 * 60 * 60 * 1_000;
    sql(&store).execute(
        "INSERT INTO hub_metadata(key, value) VALUES (?1, ?2)",
        params![format!("delivery_waiting:1.x:{second}"),
            format!(r#"{{"head":"1.x:unpublished","reason":"not_published","sinceMs":{since},"seenMs":{since}}}"#)],
    ).expect("mark");
    let report = recording(&store, &config);
    assert_eq!(report.delivery_reasons, ["delivery_stalled"]);
    let report = status(temporary.path(), &config, real_now_ms());
    assert_eq!(report["vehicles"].as_array().expect("vehicles").len(), 1);
    assert_eq!(report["unpublishedCars"], serde_json::json!([{
        "vehicleId": second,
        "delivery": { "fetchable": false, "reason": "not_published", "notSinceMs": since },
    }]));
}

/// The counts of imported drives without a route, for a configuration of any
/// kind, zeros included.
#[test]
fn status_counts_the_imported_drives_without_a_route() {
    let (temporary, store) = private_hub();
    seed_car(&store);
    let config = load(temporary.path(), "off.toml", "interval_seconds = 0");
    let routes = || status(temporary.path(), &config, NOW_MS)["vehicles"][0]["importedDriveRoutes"].clone();
    assert_eq!(routes(), serde_json::json!({ "waiting": 0, "tooLarge": 0, "merged": 0 }));

    let (temporary, store) = private_hub();
    seed_car_with_drives(&store, &[1, 2, 3]);
    let config = load(temporary.path(), "off.toml", "interval_seconds = 0");
    let routes = || status(temporary.path(), &config, NOW_MS)["vehicles"][0]["importedDriveRoutes"].clone();
    assert_eq!(routes(), serde_json::json!({ "waiting": 3, "tooLarge": 0, "merged": 0 }));
    let vehicle = store.published_vehicles().expect("vehicles")[0].vehicle_id;
    sql(&store)
        .execute(
            "INSERT INTO hub_metadata(key, value) VALUES (?1, '[2]')",
            params![format!("oversized_drive_routes:{vehicle}")],
        )
        .expect("stored list");
    assert_eq!(routes(), serde_json::json!({ "waiting": 2, "tooLarge": 1, "merged": 0 }));

    // A catalogue that an earlier build wrote last can lack the route table.
    sql(&store).execute_batch("DROP TABLE drive_route_positions").expect("an earlier catalogue");
    assert_eq!(routes(), serde_json::json!({ "waiting": 2, "tooLarge": 1, "merged": 0 }));
}

#[test]
fn status_counts_the_rows_a_history_refresh_left_out() {
    use tesatlas_hub::config::ImportSourceMode;
    let (temporary, store) = private_hub();
    seed_car(&store);
    let mut config = load(temporary.path(), "history.toml", "interval_seconds = 0");
    config.import_source.mode = ImportSourceMode::HistoryOnly;
    let freshness = |now_ms| status(temporary.path(), &config, now_ms)["historyFreshness"].clone();
    assert!(freshness(NOW_MS).get("rowsLeftOut").is_none(), "nothing was counted yet");

    let vehicle = store.published_vehicles().expect("vehicles")[0].vehicle_id;
    sql(&store)
        .execute(
            "INSERT INTO hub_metadata(key, value) VALUES (?1, ?2)",
            params![
                format!("history_rows_left_out:{vehicle}"),
                r#"{"positions":2,"updates":1,"chargeSamples":0}"#,
            ],
        )
        .expect("stored counts");
    assert_eq!(
        freshness(NOW_MS)["rowsLeftOut"],
        serde_json::json!({ "positions": 2, "updates": 1, "chargeSamples": 0 }),
    );
}

/// A downgrade to an earlier build of the same schema keeps its data, and its
/// `status` must still read what a later build stored: a field it does not know
/// in the refresh row, an outcome or reason it does not know, and a rebuild
/// record that grew a field.
#[test]
fn status_reads_stored_rows_written_by_a_later_build() {
    use tesatlas_hub::config::ImportSourceMode;
    let (temporary, store) = private_hub();
    let mut config = load(temporary.path(), "history.toml", "interval_seconds = 0");
    config.import_source.mode = ImportSourceMode::HistoryOnly;
    let write = |key: &str, value: &str| {
        Connection::open(store.database_path())
            .expect("raw connection")
            .execute(
                "INSERT INTO hub_metadata(key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![key, value],
            )
            .expect("stored row");
    };
    write(
        "history_refresh_state",
        r#"{"outcome":"needs_attention","lastSuccessMs":7,"reason":"some_future_reason","laterField":{"a":1}}"#,
    );
    write(
        "history_rebuild_state",
        r#"{"nextAttemptMs":1,"laterField":true}"#,
    );
    let report = status(temporary.path(), &config, NOW_MS);
    assert_eq!(report["historyFreshness"]["outcome"], "needs_attention");
    assert_eq!(report["historyFreshness"]["reason"], "unknown");
    assert_eq!(report["historyFreshness"]["lastSuccessMs"], 7);

    write(
        "history_refresh_state",
        r#"{"outcome":"some_future_outcome","lastSuccessMs":7}"#,
    );
    let report = status(temporary.path(), &config, NOW_MS);
    // Readers of the report match this exact word.
    assert_eq!(report["historyFreshness"]["outcome"], "unknown");
    assert_eq!(report["historyFreshness"]["lastSuccessMs"], 7);
    assert_eq!(report["historyFreshness"]["stale"], true);
}

#[test]
fn status_readiness_snapshot_preserves_attention_and_lease_timing() {
    let (temporary, store) = private_hub();
    let config = load(temporary.path(), "on.toml", "interval_seconds = 300");
    account(&store, "legacy", "cap_reached");
    gap(
        &store,
        "hub_down",
        NOW_MS - 100_000,
        Some(NOW_MS - 10_000),
        true,
    );
    let at = |ms: i64| status(temporary.path(), &config, ms);
    let timing = |report: &serde_json::Value| report["collector"].clone();
    let expected_timing = serde_json::json!({
        "instanceId": serde_json::Value::Null,
        "startedAtMs": NOW_MS - 10_000,
        "heartbeatAtMs": NOW_MS - 1_000,
        "leaseUntilMs": NOW_MS + 29_000,
    });

    // No lease: absent, attention and detail beside it, nothing running.
    let absent = at(NOW_MS);
    assert_eq!(absent["ready"], false);
    assert_eq!(absent["readinessReason"], "collector_absent");
    assert_eq!(absent["collectionAttention"], "collector_cap_reached");
    assert_eq!(
        absent["readinessDetail"],
        serde_json::json!(["collector_gap_unnotified"])
    );
    assert_eq!(absent["collectorRunning"], false);
    assert_eq!(absent["collector"], serde_json::Value::Null);
    assert!(absent.get("collectorCadenceError").is_none());

    // Fresh: ready, running, the cap stop is attention only, timing retained.
    lease(
        &store,
        NOW_MS - 10_000,
        NOW_MS - 1_000,
        NOW_MS + 29_000,
        "active",
    );
    let fresh = at(NOW_MS);
    assert_eq!(fresh["ready"], true);
    assert_eq!(fresh["readinessReason"], serde_json::Value::Null);
    assert_eq!(fresh["collectionAttention"], "collector_cap_reached");
    assert_eq!(fresh["collectorRunning"], true);
    let mut lease_timing = timing(&fresh);
    lease_timing["instanceId"] = serde_json::Value::Null;
    assert_eq!(lease_timing, expected_timing);
    // The lease witness has exactly the four redacted members: no invented stop.
    assert_eq!(timing(&fresh).as_object().expect("object").len(), 4);

    // Terminal: not ready, still witnessing a running process.
    lease(
        &store,
        NOW_MS - 10_000,
        NOW_MS - 1_000,
        NOW_MS + 29_000,
        "auth_terminal",
    );
    let terminal = at(NOW_MS);
    assert_eq!(terminal["ready"], false);
    assert_eq!(terminal["readinessReason"], "collector_auth_terminal");
    assert_eq!(terminal["collectorRunning"], true);
    assert_eq!(terminal["collectionAttention"], "collector_cap_reached");

    // Expired at equality: stale, not running, the timing retained as stored.
    lease(&store, NOW_MS - 40_000, NOW_MS - 30_000, NOW_MS, "active");
    let expired = at(NOW_MS);
    assert_eq!(expired["ready"], false);
    assert_eq!(expired["readinessReason"], "collector_stale");
    assert_eq!(expired["collectorRunning"], false);
    assert_eq!(expired["collector"]["leaseUntilMs"], NOW_MS);
    assert_eq!(expired["collector"]["heartbeatAtMs"], NOW_MS - 30_000);
    assert_eq!(at(NOW_MS - 1)["readinessReason"], serde_json::Value::Null);

    // Interval zero: collection is not required, so no lease is demanded and no
    // attention, detail or running witness is reported.
    let off = load(temporary.path(), "off.toml", "interval_seconds = 0");
    let disabled = status(temporary.path(), &off, NOW_MS);
    assert_eq!(disabled["ready"], true);
    assert_eq!(disabled["collectionAttention"], serde_json::Value::Null);
    assert_eq!(disabled["readinessDetail"], serde_json::json!([]));
    assert_eq!(disabled["collectorRunning"], false);
}

#[test]
fn status_readiness_read_errors_are_reported_in_json() {
    let (temporary, store) = private_hub();
    let config = load(temporary.path(), "on.toml", "interval_seconds = 300");
    account(&store, "legacy", "cap_reached");
    // An added reader fails: the synthetic gap table is gone. The command still
    // answers, and says the catalogue is unavailable with no attention or detail,
    // whatever the lease says: a catalogue fault is never hidden behind an absent,
    // expired or terminal lease.
    sql(&store)
        .execute("DROP TABLE collection_gaps", [])
        .expect("drop gaps");
    type LeaseRow = (i64, i64, i64, &'static str);
    let cases: [(&str, Option<LeaseRow>); 4] = [
        ("absent", None),
        (
            "expired",
            Some((NOW_MS - 40_000, NOW_MS - 30_000, NOW_MS, "active")),
        ),
        (
            "terminal",
            Some((
                NOW_MS - 10_000,
                NOW_MS - 1_000,
                NOW_MS + 29_000,
                "auth_terminal",
            )),
        ),
        (
            "fresh",
            Some((NOW_MS - 10_000, NOW_MS - 1_000, NOW_MS + 29_000, "active")),
        ),
    ];
    for (label, row) in cases {
        match row {
            Some((started, heartbeat, until, state)) => {
                lease(&store, started, heartbeat, until, state);
            }
            None => {
                sql(&store)
                    .execute("DELETE FROM supervised_collector_lease", [])
                    .expect("no lease");
            }
        }
        let report = status(temporary.path(), &config, NOW_MS);
        assert_eq!(report["status"], "ok", "{label}");
        assert_eq!(report["ready"], false, "{label}");
        assert_eq!(
            report["readinessReason"], "catalogue_unavailable",
            "{label}"
        );
        assert_eq!(
            report["collectionAttention"],
            serde_json::Value::Null,
            "{label}"
        );
        assert_eq!(report["readinessDetail"], serde_json::json!([]), "{label}");
    }
}

#[tokio::test]
async fn doctor_cli_attention_succeeds_but_unresolved_refresh_fails() {
    let (temporary, store) = private_hub();
    seed_car(&store);
    let generation = legacy_pair(temporary.path(), &store, "access", "refresh", None);
    let config_path = write_config(temporary.path(), "config.toml", "interval_seconds = 300");
    lease(
        &store,
        real_now_ms() - 1_000,
        real_now_ms(),
        real_now_ms() + 29_000,
        "active",
    );
    account(&store, "legacy", "owner_api_refused");
    store
        .checkpoint_catalogue_for_immutable_read()
        .expect("checkpoint");
    let doctor = |config: std::path::PathBuf| async move {
        run(Cli {
            config: Some(config),
            command: Command::Doctor,
        })
        .await
    };
    // An Owner refusal is attention: the actual dispatch succeeds.
    doctor(config_path.clone())
        .await
        .expect("attention alone passes doctor");
    // A sign-in required with usable access is attention too.
    auth_row(
        &store,
        "sign_in_required",
        Some("refresh_token_rejected"),
        true,
        Some(generation),
        None,
        false,
    );
    store
        .checkpoint_catalogue_for_immutable_read()
        .expect("checkpoint");
    doctor(config_path.clone())
        .await
        .expect("a usable sign-in passes doctor");
    // An unresolved Legacy refresh fails the dispatch and is not settled. The
    // refresh begins only under its own collector lease (M02-T04), so the
    // synthetic lease steps aside for the begin and is restored after it.
    sql(&store)
        .execute("DELETE FROM supervised_collector_lease", [])
        .expect("lease steps aside");
    unresolved_refresh(&store, "legacy_auth", generation);
    lease(
        &store,
        real_now_ms() - 1_000,
        real_now_ms(),
        real_now_ms() + 29_000,
        "active",
    );
    let before = refresh_image(&store);
    store
        .checkpoint_catalogue_for_immutable_read()
        .expect("checkpoint");
    let failure = doctor(config_path)
        .await
        .expect_err("an unresolved refresh fails doctor");
    assert!(
        failure.to_string().contains("doctor found failures"),
        "{failure}"
    );
    assert!(refresh_image(&store) == before, "read-only doctor preserves every attempt and receipt field");
}

#[tokio::test]
async fn fleet_unresolved_refresh_is_attention_not_service_failure() {
    let (temporary, store) = private_hub();
    seed_car(&store);
    let generation = fleet_pair(temporary.path(), &store);
    let collector = "provider = 'fleet'\ninterval_seconds = 300";
    let config_path = write_config(temporary.path(), "config.toml", collector);
    let config = HubConfig::load(&config_path).expect("config");
    // The fixture begins the refresh under its own collector lease, as the
    // collector does, so it runs before the witnessed lease is written.
    unresolved_refresh(&store, "fleet_api", generation);
    lease(
        &store,
        real_now_ms() - 1_000,
        real_now_ms(),
        real_now_ms() + 29_000,
        "active",
    );
    account(&store, "fleet_polling", "collecting");
    let before = refresh_image(&store);
    store
        .checkpoint_catalogue_for_immutable_read()
        .expect("checkpoint");
    // Status: ready, the unknown refresh is attention, nothing duplicated in the
    // healthy detail, the lease witnesses a running collector.
    let report = status(temporary.path(), &config, real_now_ms());
    assert_eq!(report["ready"], true);
    assert_eq!(report["readinessReason"], serde_json::Value::Null);
    assert_eq!(
        report["collectionAttention"],
        "collector_fleet_refresh_outcome_unknown"
    );
    assert_eq!(report["readinessDetail"], serde_json::json!([]));
    assert_eq!(report["collectorRunning"], true);
    // Doctor passes the actual dispatch; operational validity stays with the
    // fenced input (the doctor's own tests pin the flags).
    run(Cli {
        config: Some(config_path),
        command: Command::Doctor,
    })
    .await
    .expect("an identified unresolved Fleet refresh is attention for doctor");
    assert!(refresh_image(&store) == before, "doctor settles nothing");
}

#[test]
fn readiness_context_uses_loaded_mode_with_stale_or_missing_account_rows() {
    let (temporary, store) = private_hub();
    let now_secs = NOW_MS / 1_000;
    let usable_until = now_secs + 100;
    let generation = legacy_pair(
        temporary.path(),
        &store,
        &jwt(usable_until + 300),
        "refresh",
        // R68's transition is the stored expiry, independent of JWT claims.
        Some((usable_until, usable_until - 500)),
    );
    lease(
        &store,
        NOW_MS - 10_000,
        NOW_MS - 1_000,
        NOW_MS + 29_000,
        "active",
    );
    auth_row(
        &store,
        "sign_in_required",
        Some("refresh_token_rejected"),
        true,
        Some(generation),
        None,
        false,
    );
    let legacy = load(temporary.path(), "legacy.toml", "interval_seconds = 300");
    let fleet = load(
        temporary.path(),
        "fleet.toml",
        "provider = 'fleet'\ninterval_seconds = 300",
    );
    // The account row says Legacy, says Fleet, or is missing: the loaded
    // configuration decides which credential status applies.
    for stored in [Some("legacy"), Some("fleet_polling"), None] {
        match stored {
            Some(mode) => account(&store, mode, "collecting"),
            None => {
                sql(&store)
                    .execute("DELETE FROM collector_account_state", [])
                    .expect("delete the account row");
                let rows: i64 = sql(&store)
                    .query_row("SELECT COUNT(*) FROM collector_account_state", [], |row| {
                        row.get(0)
                    })
                    .expect("count");
                assert_eq!(rows, 0, "the missing-row pass has no account row");
            }
        }
        let legacy_view = status(temporary.path(), &legacy, NOW_MS);
        assert_eq!(
            legacy_view["collectionAttention"], "collector_auth_sign_in_required",
            "Legacy over {stored:?}"
        );
        let fleet_view = status(temporary.path(), &fleet, NOW_MS);
        assert_eq!(
            fleet_view["collectionAttention"],
            serde_json::Value::Null,
            "Fleet over {stored:?}"
        );
    }
    // The authentication time is the evaluation time: the same retained status is
    // signed out once the usable bound has passed, with no write between.
    let later = status(temporary.path(), &legacy, usable_until * 1_000 + 1);
    assert_eq!(later["readinessReason"], "collector_stale");
    lease(
        &store,
        usable_until * 1_000 - 5_000,
        usable_until * 1_000,
        usable_until * 1_000 + 30_000,
        "active",
    );
    let before = status(temporary.path(), &legacy, usable_until * 1_000 - 1);
    assert_eq!(before["ready"], true);
    let at_bound = status(temporary.path(), &legacy, usable_until * 1_000);
    assert_eq!(at_bound["readinessReason"], "collector_auth_terminal");
    // A corrected local configuration and a Serve that kept its faulty snapshot
    // answer from their own loaded cadence and the same dynamic status.
    let faulty = load(temporary.path(), "faulty.toml", FAULT);
    let corrected = load(temporary.path(), "corrected.toml", "interval_seconds = 300");
    let faulty_view = status(temporary.path(), &faulty, usable_until * 1_000 - 1);
    let corrected_view = status(temporary.path(), &corrected, usable_until * 1_000 - 1);
    assert_eq!(
        faulty_view["collectionAttention"],
        "collector_cadence_invalid"
    );
    assert_eq!(
        corrected_view["collectionAttention"],
        "collector_auth_sign_in_required"
    );
    assert_eq!(faulty_view["ready"], corrected_view["ready"]);
}

#[test]
fn cadence_status_json_matches_the_shared_readiness_view() {
    let (temporary, store) = private_hub();
    let faulty = load(temporary.path(), "faulty.toml", FAULT);
    let corrected = load(temporary.path(), "corrected.toml", "interval_seconds = 300");
    let expected_error = serde_json::json!({
        "key": "collector.request_timeout_seconds",
        "value": 121,
        "rule": "seconds_range",
        "message": FAULT_MESSAGE,
    });
    // The lease matrix, with the expiry boundary: the faulty local view carries
    // the cadence diagnostic and attention beside each service reason, and the
    // corrected one carries neither.
    type LeaseRow = (i64, i64, i64, &'static str);
    type LeaseCase = (&'static str, Option<LeaseRow>, Option<&'static str>, bool);
    let cases: [LeaseCase; 5] = [
        ("absent", None, Some("collector_absent"), false),
        (
            "fresh",
            Some((NOW_MS - 10_000, NOW_MS - 1_000, NOW_MS + 29_000, "active")),
            None,
            true,
        ),
        (
            "terminal",
            Some((
                NOW_MS - 10_000,
                NOW_MS - 1_000,
                NOW_MS + 29_000,
                "auth_terminal",
            )),
            Some("collector_auth_terminal"),
            true,
        ),
        (
            "expiring",
            Some((NOW_MS - 40_000, NOW_MS - 30_000, NOW_MS, "active")),
            Some("collector_stale"),
            false,
        ),
        (
            "just fresh",
            Some((NOW_MS - 40_000, NOW_MS - 30_000, NOW_MS + 1, "active")),
            None,
            true,
        ),
    ];
    for (label, row, reason, running) in cases {
        if let Some((started, heartbeat, until, state)) = row {
            lease(&store, started, heartbeat, until, state);
        }
        let local = status(temporary.path(), &faulty, NOW_MS);
        assert_eq!(
            local["collectionAttention"], "collector_cadence_invalid",
            "{label}"
        );
        assert_eq!(local["collectorCadenceError"], expected_error, "{label}");
        assert_eq!(
            local["readinessReason"],
            serde_json::json!(reason),
            "{label}"
        );
        assert_eq!(local["ready"], reason.is_none(), "{label}");
        assert_eq!(local["collectorRunning"], running, "{label}");
        let fixed = status(temporary.path(), &corrected, NOW_MS);
        assert!(fixed.get("collectorCadenceError").is_none(), "{label}");
        assert_eq!(
            fixed["collectionAttention"],
            serde_json::Value::Null,
            "{label}"
        );
        assert_eq!(
            fixed["readinessReason"],
            serde_json::json!(reason),
            "{label}"
        );
    }
    // Disabled collection omits the diagnostic although the setting is faulty.
    let disabled = load(
        temporary.path(),
        "disabled.toml",
        "interval_seconds = 0\nrequest_timeout_seconds = 121",
    );
    let report = status(temporary.path(), &disabled, NOW_MS);
    assert!(report.get("collectorCadenceError").is_none());
    assert_eq!(report["collectionAttention"], serde_json::Value::Null);
}

#[test]
fn cadence_invalid_keeps_otherwise_eligible_serve_supervised() {
    for fleet in [false, true] {
        let (temporary, store) = private_hub();
        seed_car(&store);
        if fleet {
            fleet_pair(temporary.path(), &store);
        } else {
            legacy_pair(temporary.path(), &store, "access", "refresh", None);
        }
        let provider = if fleet { "provider = 'fleet'\n" } else { "" };
        let faulty = load(
            temporary.path(),
            "faulty.toml",
            &format!("{provider}{FAULT}"),
        );
        let corrected = load(
            temporary.path(),
            "corrected.toml",
            &format!("{provider}interval_seconds = 300"),
        );
        assert!(faulty.collector.cadence_violation().is_some());
        // Eligibility ignores the cadence, so both start a supervised
        // collector, Fleet (the Hub's own grant) as well as Legacy.
        assert!(collector_can_start(&store, &faulty).expect("eligibility"), "fleet {fleet}");
        assert!(collector_can_start(&store, &corrected).expect("eligibility"), "fleet {fleet}");
        // Collection off, no car, and no credentials stay ineligible.
        let off = load(
            temporary.path(),
            "off.toml",
            &format!("{provider}interval_seconds = 0"),
        );
        assert!(!collector_can_start(&store, &off).expect("eligibility"));
        let (empty_dir, empty) = private_hub();
        let no_car = load(
            empty_dir.path(),
            "faulty.toml",
            &format!("{provider}{FAULT}"),
        );
        assert!(!collector_can_start(&empty, &no_car).expect("eligibility"));
        // The same store without tokens: a car but no credentials.
        let (bare_dir, bare) = private_hub();
        seed_car(&bare);
        let no_tokens = load(
            bare_dir.path(),
            "faulty.toml",
            &format!("{provider}{FAULT}"),
        );
        assert!(!collector_can_start(&bare, &no_tokens).expect("eligibility"));
    }
}

#[cfg(target_os = "macos")]
#[tokio::test]
async fn cadence_serve_wait_hands_over_cursor_before_server_start() {
    use tesatlas_hub::{
        hub_user_process::AdmittedUserHub,
        legacy_owner_credentials::load_or_create_cursor_key,
        protocol::{CursorClaims, HUB_PROJECTION_SCHEMA_V3, OpaqueCursor, PROTOCOL_V1},
    };
    let (temporary, store) = private_hub();
    seed_car(&store);
    legacy_pair(temporary.path(), &store, "access", "refresh", None);
    let mut config = load(temporary.path(), "faulty.toml", FAULT);
    assert!(config.collector.cadence_violation().is_some());
    // This runs the public entry, with its production client factories: its data,
    // token and stream endpoints are a provider's unroutable local ones, so a
    // regression that sent a request from the wait could never reach a Tesla host.
    config.collector.owner_api_base_url = Some("https://127.0.0.1:9/".to_owned());
    config.collector.legacy_auth.token_url = Some("https://127.0.0.1:9/oauth2/v3/token".to_owned());
    config.collector.stream_endpoint_override = Some("wss://127.0.0.1:9/streaming/".to_owned());
    let admission = AdmittedUserHub::admit(temporary.path()).expect("admission");
    // M04-T01: no collector run, the configuration wait included, starts outside
    // an Open collection window; the service starts this run only inside one.
    // The binary links the library without `cfg(test)`, so the run asks the
    // process-wide gate: a trusted window on it is opened here, as the service's
    // authority opens it, and closed when the test ends.
    let window_scratch = tempfile::tempdir().expect("window scratch");
    let window = open_process_wide_window(window_scratch.path(), 600);
    let (cursor_tx, cursor_rx) = tokio::sync::oneshot::channel();
    let (stop_tx, stop_rx) = tokio::sync::oneshot::channel();
    let collector_store = store.clone();
    let collector_config = config.clone();
    let supervisor = tokio::spawn(crate::run_serve_supervisor(
        true,
        move |ready, shutdown| async move {
            tesatlas_hub::collector::run_supervised_for_admitted_user(
                &collector_store,
                &collector_config,
                admission,
                ready,
                async move {
                    let _ = shutdown.await;
                },
            )
            .await
            .map_err(std::io::Error::other)
        },
        move |cursor_key, shutdown| async move {
            // The listener is built only now: the collector has handed over its
            // exact cursor key.
            let _ = cursor_tx.send(cursor_key);
            let _ = shutdown.await;
            Ok(())
        },
        async move {
            let _ = stop_rx.await;
            crate::ServeControl::Shutdown
        },
    ));
    let handed = tokio::time::timeout(Duration::from_secs(20), cursor_rx)
        .await
        .expect("the wait hands over before the deadline")
        .expect("the server factory ran")
        .expect("a non-null cursor key");
    // The key is the data directory's own: both issue the same opaque cursor.
    let claims = || CursorClaims {
        protocol: PROTOCOL_V1,
        schema: HUB_PROJECTION_SCHEMA_V3,
        installation_id: Uuid::from_u128(0x11111111_1111_4111_8111_111111111111),
        account_id: Uuid::from_u128(0x22222222_2222_4222_8222_222222222222),
        vehicle_id: Uuid::from_u128(0x33333333_3333_4333_8333_333333333333),
        generation: 7,
        sequence: 11,
    };
    let own = load_or_create_cursor_key(temporary.path()).expect("cursor key");
    assert_eq!(
        OpaqueCursor::issue(&handed, claims())
            .expect("handed cursor")
            .as_str(),
        OpaqueCursor::issue(&own, claims())
            .expect("own cursor")
            .as_str()
    );
    // The supervisor lives until shutdown, with the wait's lease and its open
    // stop gap in place.
    assert!(!supervisor.is_finished());
    let held = store
        .supervised_collector_lease_status()
        .expect("lease")
        .expect("the wait holds the lease");
    assert!(held.lease_until_ms > held.heartbeat_at_ms);
    let stops: i64 = sql(&store)
        .query_row(
            "SELECT COUNT(*) FROM collection_gaps WHERE kind = 'hub_stopped' AND ended_at_ms IS NULL",
            [],
            |row| row.get(0),
        )
        .expect("stop gaps");
    assert_eq!(stops, 1);
    let requests: i64 = sql(&store)
        .query_row(
            "SELECT COUNT(*) FROM outbound_request_receipts",
            [],
            |row| row.get(0),
        )
        .expect("receipts");
    assert_eq!(requests, 0, "the wait sends nothing");
    stop_tx.send(()).expect("shutdown");
    tokio::time::timeout(Duration::from_secs(20), supervisor)
        .await
        .expect("the supervisor stops")
        .expect("join")
        .expect("an orderly shutdown");
    assert!(
        store
            .supervised_collector_lease_status()
            .expect("lease")
            .is_none()
    );
    // The stop stays open for the next ordinary start to close.
    let stops: i64 = sql(&store)
        .query_row(
            "SELECT COUNT(*) FROM collection_gaps WHERE kind = 'hub_stopped' AND ended_at_ms IS NULL",
            [],
            |row| row.get(0),
        )
        .expect("stop gaps");
    assert_eq!(stops, 1);
    window.close(tesatlas_hub::collection::window::CloseReason::OperatorClose);
    window.finish_close().expect("the window closes");
}

/// A trusted window controller on the process-wide egress gate, with the
/// service's dependencies, holding an Open grant for now plus `length` seconds.
#[cfg(target_os = "macos")]
fn open_process_wide_window(
    scratch: &Path,
    length: i64,
) -> tesatlas_hub::collection::window::WindowController {
    use std::sync::Arc;
    use tesatlas_hub::{
        collection::window::{
            IssueRequest, Issuer, ManualProbe, MemoryAnchor, NoHighWater, Phase, SystemClock,
            WindowClock, WindowConfig, WindowController,
        },
        runtime::operator::authority::service_window_deps,
    };
    const HOST: &str = "host-readiness-binary";
    let clock = Arc::new(SystemClock::new());
    let anchor = Arc::new(MemoryAnchor::new());
    let issuer = Issuer::new(
        &scratch.join("issuer"),
        "host-readiness-issuer",
        anchor.clone(),
        clock.clone(),
    );
    let key = scratch.join("issuer.key");
    let trust = issuer.init(&key).expect("issuer init");
    let deps = service_window_deps(
        anchor,
        Arc::new(ManualProbe::new(0.1)),
        Arc::new(NoHighWater),
    );
    let (controller, _) = WindowController::start(
        WindowConfig {
            dir: scratch.join("window"),
            claim_path: scratch.join("claim/host-claim.lock"),
            host_id: HOST.to_owned(),
        },
        deps,
    );
    controller.trust(&trust).expect("trusted");
    let now = clock.wall();
    let out = scratch.join("grant.json");
    issuer
        .issue(
            &key,
            &IssueRequest {
                host_id: HOST.to_owned(),
                starts_at: now,
                expires_at: now + length,
                approver: "G".to_owned(),
                reason: "readiness binary test".to_owned(),
                approval_ref: "approval-readiness-binary".to_owned(),
            },
            &out,
        )
        .expect("grant issued");
    let opened = controller
        .open(&fs::read(out).expect("grant bytes"))
        .expect("window opens");
    assert_eq!(opened.phase, Phase::Open);
    controller
}

#[tokio::test]
async fn cadence_observe_refuses_before_handoff_and_cannot_finish_as_a_wait() {
    use tesatlas_hub::hub_user_process::AdmittedUserHub;
    let (temporary, store) = private_hub();
    seed_car(&store);
    legacy_pair(temporary.path(), &store, "access", "refresh", None);
    // An unused loopback port: after the refusal nothing may listen on it.
    let port = {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("probe port");
        listener.local_addr().expect("address").port()
    };
    let path = temporary.path().join("faulty.toml");
    fs::write(
        &path,
        format!(
            "data_dir = {:?}\nbind = '127.0.0.1:{port}'\n\n[collector]\n{FAULT}\n",
            temporary.path()
        ),
    )
    .expect("config");
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).expect("mode");
    let config = HubConfig::load(&path).expect("config");
    let admission = AdmittedUserHub::admit(temporary.path()).expect("admission");
    // A control deadline far beyond the test: a refusal must not wait for it.
    let started = tokio::time::Instant::now();
    let outcome = tokio::time::timeout(
        Duration::from_secs(20),
        crate::run_observe_orchestration(
            store.clone(),
            config,
            tesatlas_hub::protocol::Sha256Digest::of_bytes(b"observe digest"),
            admission,
            async {
                tokio::time::sleep(Duration::from_secs(600)).await;
                crate::ServeControl::Shutdown
            },
        ),
    )
    .await
    .expect("the refusal arrives before the control deadline");
    assert!(started.elapsed() < Duration::from_secs(20));
    let error = outcome.expect_err("Observe cannot finish as a wait");
    assert_eq!(error.to_string(), FAULT_MESSAGE);
    // No handoff, no listener, no lease and no gap.
    assert!(
        std::net::TcpStream::connect(("127.0.0.1", port)).is_err(),
        "nothing listens"
    );
    assert!(
        store
            .supervised_collector_lease_status()
            .expect("lease")
            .is_none()
    );
    let gaps: i64 = sql(&store)
        .query_row("SELECT COUNT(*) FROM collection_gaps", [], |row| row.get(0))
        .expect("gaps");
    assert_eq!(gaps, 0);
}

/// Always-on collection (non-macOS builds): `status` names the mode, reports
/// `collector_absent` only while no collector holds its lease (never a
/// window state), and is ready once the collector runs. `doctor` names the
/// mode too.
#[cfg(not(target_os = "macos"))]
#[test]
fn always_on_status_and_doctor_name_the_mode_and_ready_follows_the_collector() {
    let (temporary, store) = private_hub();
    let config = load(temporary.path(), "always-on.toml", "mode = \"always_on\"\ninterval_seconds = 300");
    assert_eq!(config.collector.mode, tesatlas_hub::config::CollectionMode::AlwaysOn);
    let absent = status(temporary.path(), &config, NOW_MS);
    assert_eq!(absent["collectionMode"], "always_on");
    assert_eq!(absent["ready"], false);
    assert_eq!(absent["readinessReason"], "collector_absent");
    assert_eq!(absent["collectorRunning"], false);
    lease(&store, NOW_MS - 10_000, NOW_MS - 1_000, NOW_MS + 29_000, "active");
    let running = status(temporary.path(), &config, NOW_MS);
    assert_eq!(running["collectionMode"], "always_on");
    assert_eq!(running["ready"], true);
    assert_eq!(running["readinessReason"], serde_json::Value::Null);
    assert_eq!(running["collectorRunning"], true);
    let report = tesatlas_hub::diagnostics::inspect_hub(&store, &config).expect("doctor report");
    assert_eq!(report.collector.collection_mode, tesatlas_hub::config::CollectionMode::AlwaysOn);
    let printed = serde_json::to_value(&report).expect("doctor JSON");
    assert_eq!(printed["collector"]["collectionMode"], "always_on");
    let detail = report
        .checks
        .iter()
        .find(|check| check.name == "collectorReadiness")
        .map(|check| check.detail.clone())
        .expect("collector readiness check");
    assert!(detail.starts_with("mode=always_on "), "{detail}");
    // The default stays the window model.
    let windows = load(temporary.path(), "windows.toml", "interval_seconds = 300");
    assert_eq!(status(temporary.path(), &windows, NOW_MS)["collectionMode"], "windows");
}

#[test]
#[cfg(not(target_os = "macos"))]
fn continuous_progress_reports_active_lease_and_only_for_enabled_continuous_collection() {
    let (temporary, store) = private_hub();
    let config = load(
        temporary.path(),
        "on.toml",
        "interval_seconds = 300\nmode = 'always_on'",
    );
    lease(
        &store,
        NOW_MS - 10_000,
        NOW_MS - 1_000,
        NOW_MS + 29_000,
        "active",
    );
    let active = status(temporary.path(), &config, NOW_MS);
    let progress = &active["recorderProgress"];
    assert_eq!(progress["leaseCurrent"], true);
    assert_eq!(progress["heartbeatAtMs"], NOW_MS - 1_000);
    assert_eq!(progress["vehicles"], serde_json::json!([]));
    assert!(progress["availableBytes"].as_u64().is_some());
    assert_eq!(progress["consecutiveUnreachable"], 0);
    let expired = status(temporary.path(), &config, NOW_MS + 29_000);
    assert_eq!(expired["recorderProgress"]["leaseCurrent"], false);
    assert_eq!(expired["collectorRunning"], false);
    for collector in ["interval_seconds = 300", "interval_seconds = 0"] {
        let other = load(temporary.path(), "off.toml", collector);
        assert!(
            status(temporary.path(), &other, NOW_MS)
                .get("recorderProgress")
                .is_none()
        );
    }
}
