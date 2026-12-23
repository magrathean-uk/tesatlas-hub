// SPDX-License-Identifier: AGPL-3.0-only

// The owner's daily hand-back on the start path `serve` takes (Linux): an
// always-on night with the Hub's own login, a history-only day on the same
// store, then always-on again. Synthetic store and login; nothing is sent to
// Tesla and the history source is a closed loopback port.

use std::{fs, os::unix::fs::PermissionsExt as _, path::Path, sync::Arc, time::Duration};

use tesatlas_hub::{
    collection::window::{
        EgressGate, ManualClock, ManualProbe, MemoryAnchor, NoHighWater, Phase, WindowConfig,
        WindowController, WindowDeps,
    },
    config::HubConfig,
    db::HubStore,
    hub_pack::ProjectionCarSettings,
    hub_user_process::AdmittedUserHub,
    legacy_owner_credentials::load_or_create_cursor_key,
    platform::start_preflight::{admit_history_only_serve, preflight_history_only, start_preflight},
    runtime::{
        broken_drive_repair::MaintenanceExclusion,
        history_refresh::{HistoryRefreshOutcome, HistoryRefreshSource},
        operator::authority,
        shutdown::ShutdownBudget,
    },
    source_db_import::{SourceDbImportRequest, SourceDbImportScope, publish_history},
    source_db_projection::{SourceDbCar, SourceDbHistory},
};

const SOURCE_KEY: &str = "daily-hand-back";

fn private_dir(path: &Path) {
    fs::create_dir_all(path).expect("directory");
    fs::set_permissions(path, fs::Permissions::from_mode(0o700)).expect("private directory");
}

fn config(root: &Path, name: &str, data: &Path, rest: &str) -> HubConfig {
    let path = root.join(name);
    fs::write(
        &path,
        format!("data_dir = {data:?}\nbind = \"127.0.0.1:8080\"\n{rest}[geocoder]\nenabled = false\n\n[terrain]\nenabled = false\n"),
    )
    .expect("config");
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).expect("config mode");
    HubConfig::load(&path).expect("config loads")
}

/// One always-on service start with login claims, as the service builds it
/// (its own gate and a manual clock at `now_s`).
fn always_on(data: &Path, root: &Path, host: &str, now_s: i64) -> WindowController {
    let clock = Arc::new(ManualClock::new(now_s));
    WindowController::start_always_on_with_login_claims(
        WindowConfig {
            dir: data.join("window"),
            claim_path: root.join("claim/host-claim.lock"),
            host_id: host.to_owned(),
        },
        WindowDeps {
            clock: clock.clone(),
            anchor: Arc::new(MemoryAnchor::new()),
            probe: Arc::new(ManualProbe::new(0.0)),
            gate: EgressGate::new(clock),
            handback: Arc::new(NoHighWater),
        },
        Some(root.join("claims/home/.local/state/tesatlas-hub/logins")),
    )
}

fn recorder(data: &Path) -> Option<i64> {
    let connection = rusqlite::Connection::open(data.join("hub.sqlite")).expect("catalogue");
    tesatlas_hub::db::always_on_recorder_since(&connection).expect("recorder mark")
}

/// Everything a use of the stored login would change: the pair rows, the
/// refresh attempts and the key usage, and the keyring file.
fn login_snapshot(data: &Path) -> (String, Vec<u8>, Option<std::time::SystemTime>) {
    let connection = rusqlite::Connection::open(data.join("hub.sqlite")).expect("catalogue");
    let rows: String = connection
        .query_row(
            "SELECT coalesce((SELECT group_concat(quote(slot) || quote(origin) || quote(generation) ||
                     quote(access_envelope) || quote(refresh_envelope) || quote(expires_at) ||
                     quote(next_refresh_at) || quote(written_at_ms), ';') FROM credential_pairs), '')
                 || '|' || (SELECT count(*) FROM credential_refresh_attempts)
                 || '|' || (SELECT coalesce(sum(reserved_invocations), 0) FROM credential_key_usage)",
            [],
            |row| row.get(0),
        )
        .expect("login rows");
    let keyring = data.join("secrets").join("credential-keys");
    (rows, fs::read(&keyring).expect("keyring"), fs::metadata(&keyring).and_then(|m| m.modified()).ok())
}

fn history() -> SourceDbHistory {
    SourceDbHistory {
        cars: vec![SourceDbCar {
            id: 1,
            eid: 5_300_011,
            vid: Some(5_400_011),
            vin: Some("5YJ3E1EA7KF530011".to_owned()),
            name: Some("Daily hand-back".to_owned()),
            model: Some("3".to_owned()),
            trim_badging: None,
            marketing_name: None,
            exterior_color: None,
            wheel_type: None,
            spoiler_type: None,
            efficiency_wh_per_km: None,
            settings: ProjectionCarSettings { enabled: true, use_streaming_api: false, ..Default::default() },
        }],
        drives: Vec::new(),
        positions: Vec::new(),
        charging_processes: Vec::new(),
        charges: Vec::new(),
        addresses: Vec::new(),
        geofences: Vec::new(),
        states: Vec::new(),
        updates: Vec::new(),
    }
}

/// always_on -> history-only -> always_on on one store holding the Hub's own
/// Owner API login and keyring. The history-only start passes the start
/// preflight `serve` runs, hands the recording back and starts its history
/// refresh, whose first turn runs against the saved source; the login, its
/// keyring and its refresh state are untouched and the process-wide egress
/// gate stays closed. The next always-on start answers the start check as the
/// night's did and records again with the same login, with no new take-over.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn history_only_day_between_always_on_nights_keeps_the_login_and_refreshes() {
    assert!(!EgressGate::process_wide().is_open(), "no test opens the process gate");
    let root = tempfile::tempdir().expect("root");
    private_dir(root.path());
    let data = root.path().join("data");
    private_dir(&data);
    let always_on_config = config(root.path(), "always-on.toml", &data, "[collector]\nmode = \"always_on\"\ninterval_seconds = 30\n\n");
    let history_config = config(
        root.path(),
        "history.toml",
        &data,
        "[collector]\ninterval_seconds = 0\n\n[collector.legacy_auth]\nenabled = false\n\n[import_source]\nmode = \"history-only\"\n\n",
    );
    assert!(history_config.is_history_only());

    // The always-on Hub: an imported car and the Hub's own login.
    let store = HubStore::initialize(&data).expect("store");
    let now_s = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock")
        .as_secs();
    let now_s = i64::try_from(now_s).expect("seconds");
    let imported = publish_history(
        &store,
        &load_or_create_cursor_key(&data).expect("cursor key"),
        &SourceDbImportRequest {
            new_import_source: false,
            source_key: SOURCE_KEY.to_owned(),
            scope: SourceDbImportScope::Selected(1),
            imported_at_ms: (now_s - 3600) * 1000,
        },
        &history(),
    )
    .expect("imported car");
    tesatlas_hub::auth::credential_sign_in::seed_owner_pair_for_test(&data, "hand-back-access-0001", "hand-back-refresh-0001", None)
        .expect("the Hub's own login");
    assert!(tesatlas_hub::auth::credential_sign_in::record_provider_admission_for_test(&data).expect("provider admission"));
    let password = root.path().join("source-password");
    fs::write(&password, "synthetic-history-password\n").expect("password");
    fs::set_permissions(&password, fs::Permissions::from_mode(0o600)).expect("password mode");
    store
        .record_history_refresh_source(
            Some(&HistoryRefreshSource {
                // A closed loopback port: the refresh reaches no database.
                source_url: "postgresql://history_reader@127.0.0.1:1/history".to_owned(),
                source_key: SOURCE_KEY.to_owned(),
                vehicle_id: imported.vehicle_id,
                car_id: 1,
                password_file: password.clone(),
            }),
            now_s * 1000,
        )
        .expect("saved history source");

    // Night: always-on records; a closed window state is left behind.
    let night_check = start_preflight(&always_on_config).map_err(|error| error.to_string());
    let hub = always_on(&data, root.path(), "hand-back-night-1", now_s - 2 * 3600);
    assert_eq!(hub.tick(), Ok(Phase::Open));
    assert!(recorder(&data).is_some(), "with the login the store is the recorder");
    drop(hub);
    private_dir(&data.join("window"));
    fs::write(
        data.join("window/state.json"),
        serde_json::to_vec(&tesatlas_hub::collection::window::state::WindowState::closed()).expect("closed"),
    )
    .expect("closed window state");
    let login = login_snapshot(&data);
    drop(store);

    // Day: the history-only start, in `serve`'s order.
    assert_eq!(preflight_history_only(&history_config).expect("the history-only start is admitted"), 1);
    let store = HubStore::initialize(&data).expect("serve's store");
    let hold = store.hold_catalogue().expect("catalogue hold");
    assert!(authority::hand_back_always_on_at_start(&history_config), "the start hands the recording back");
    assert_eq!(recorder(&data), None, "handed back");
    assert!(!authority::credential_recovery_pending(&data));
    let admission = AdmittedUserHub::admit(&data).expect("service admission");
    // The state the saved source was recorded with; the refresh's first turn
    // replaces it.
    let saved_state = store.history_refresh_state().expect("refresh state");
    let mut refresh = super::super::start_history_service_refresh(
        &history_config,
        &store,
        &admission,
        &MaintenanceExclusion::default(),
    )
    .expect("the history refresh starts");
    let waited = std::time::Instant::now();
    let state = loop {
        if let Some(state) = store.history_refresh_state().expect("refresh state")
            && Some(&state) != saved_state.as_ref()
        {
            break state;
        }
        assert!(waited.elapsed() < Duration::from_secs(60), "the first refresh turn ran");
        tokio::time::sleep(Duration::from_millis(50)).await;
    };
    // A recording store refuses the import before the source is read
    // (needs attention); handed back, the refresh reads its saved source and
    // finds the closed port.
    assert_eq!(
        state.outcome,
        HistoryRefreshOutcome::SourceUnavailable,
        "the refresh read its saved source and reached for it: {state:?}"
    );
    let budget = ShutdownBudget::system();
    budget.begin();
    refresh.stop_within(&budget).await.expect("refresh stops");
    drop(admission);
    drop(hold);
    drop(store);
    assert_eq!(login_snapshot(&data), login, "the login and keyring are untouched");
    assert!(!EgressGate::process_wide().is_open(), "nothing opened the egress gate");

    // Next night: the same start check answer, and recording with the same
    // login.
    assert_eq!(start_preflight(&always_on_config).map_err(|error| error.to_string()), night_check);
    let hub = always_on(&data, root.path(), "hand-back-night-2", now_s);
    assert_eq!(hub.tick(), Ok(Phase::Open));
    assert!(recorder(&data).is_some(), "the store records again with the same login");
    drop(hub);
    assert_eq!(login_snapshot(&data), login, "no new take-over");
}

/// `restore-data` brings back the catalogue but not the set-up marker. The
/// first history-only start records it, so that a catalogue lost later is
/// refused with the advice to restore and never replaced by an empty one.
#[test]
fn a_restored_history_only_hub_refuses_to_start_once_its_catalogue_is_lost() {
    let root = tempfile::tempdir().expect("root");
    private_dir(root.path());
    let data = root.path().join("data");
    private_dir(&data);
    let history_config = config(
        root.path(),
        "history.toml",
        &data,
        "[collector]\ninterval_seconds = 0\n\n[collector.legacy_auth]\nenabled = false\n\n[import_source]\nmode = \"history-only\"\n\n",
    );
    let marker = data.join(tesatlas_hub::storage::setup_marker::SETUP_MARKER_FILE);
    let admission = AdmittedUserHub::admit(&data).expect("service admission");

    // An empty history-only Hub is not set up yet.
    let store = HubStore::initialize(&data).expect("store");
    assert_eq!(admit_history_only_serve(&history_config, &admission).expect("the empty Hub starts"), 0);
    assert!(!marker.exists(), "nothing to guard yet");

    publish_history(
        &store,
        &load_or_create_cursor_key(&data).expect("cursor key"),
        &SourceDbImportRequest {
            new_import_source: false,
            source_key: SOURCE_KEY.to_owned(),
            scope: SourceDbImportScope::Selected(1),
            imported_at_ms: 1_800_000_000_000,
        },
        &history(),
    )
    .expect("imported car");
    drop(store);
    assert!(!marker.exists(), "as after restore-data");
    assert_eq!(admit_history_only_serve(&history_config, &admission).expect("the restored Hub starts"), 1);
    assert!(marker.is_file(), "the start records that this Hub was set up");

    for name in ["hub.sqlite", "hub.sqlite-wal", "hub.sqlite-shm"] {
        let _ = fs::remove_file(data.join(name));
    }
    let refused = admit_history_only_serve(&history_config, &admission)
        .expect_err("the catalogue is lost")
        .to_string();
    assert!(refused.contains("restore the data folder from a backup"), "{refused}");
    assert!(!data.join("hub.sqlite").exists(), "nothing was created");
}
