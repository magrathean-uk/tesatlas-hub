// SPDX-License-Identifier: AGPL-3.0-only

// The whole way back after `take-over-source-token`, through the commands:
// the history-only refusals, `control sign-out` under the collecting
// configuration and the history-only start. Synthetic store and login.

use std::{fs, os::unix::fs::PermissionsExt as _, path::Path};

use tesatlas_hub::{
    CredentialVaultEntry,
    config::HubConfig,
    credentials::OwnerTokens,
    db::HubStore,
    fleet_api::FleetRegion,
    fleet_credentials::FleetSetupCredentials,
    hub_user_process::AdmittedUserHub,
    platform::start_preflight::preflight_history_only,
};
use zeroize::Zeroizing;

fn private_dir(path: &Path) {
    fs::create_dir_all(path).expect("directory");
    fs::set_permissions(path, fs::Permissions::from_mode(0o700)).expect("private directory");
}

fn config(root: &Path, name: &str, data: &Path, rest: &str) -> std::path::PathBuf {
    let path = root.join(name);
    fs::write(
        &path,
        format!("data_dir = {data:?}\nbind = \"127.0.0.1:8080\"\n{rest}[geocoder]\nenabled = false\n\n[terrain]\nenabled = false\n"),
    )
    .expect("config");
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).expect("config mode");
    path
}

const HISTORY_ONLY: &str = "[collector]\ninterval_seconds = 0\n\n[collector.legacy_auth]\nenabled = false\n\n[import_source]\nmode = \"history-only\"\n\n";

fn take_over(data: &Path) {
    let store = HubStore::initialize(data).expect("store");
    let admission = AdmittedUserHub::admit(data).expect("admission");
    let entry = CredentialVaultEntry::open_for_test(store, admission, data, true)
        .map_err(|error| error.code())
        .expect("credential store");
    let tokens = OwnerTokens::from_file_bytes(
        Zeroizing::new(b"abort-access-0001".to_vec()),
        Zeroizing::new(b"abort-refresh-0001".to_vec()),
    )
    .expect("synthetic source login");
    entry.store_source_takeover(&tokens).map_err(|error| error.code()).expect("take-over");
}

fn sign_out(config: &HubConfig) -> serde_json::Value {
    super::super::run_credential_control_with(
        config,
        &super::super::ControlCommand::SignOut,
        || Ok(()),
        |store, admission, data| CredentialVaultEntry::open_for_test(store, admission, data, true),
    )
    .map_err(|error| error.to_string())
    .expect("sign-out")
}

#[tokio::test]
async fn every_step_back_from_a_take_over_names_the_next() {
    let root = tempfile::tempdir().expect("root");
    private_dir(root.path());
    let data = root.path().join("data");
    private_dir(&data);
    let collecting = config(root.path(), "collecting.toml", &data, "[collector]\ninterval_seconds = 30\n\n");
    let history_path = config(root.path(), "history.toml", &data, HISTORY_ONLY);
    let history = HubConfig::load(&history_path).expect("history-only config");
    take_over(&data);

    // Switched back first: the start names sign-out, and sign-out there names
    // the configuration it needs.
    let refused = preflight_history_only(&history).expect_err("a login is stored").to_string();
    assert!(refused.contains("control sign-out"), "{refused}");
    let refused = super::super::run_control(&history_path, None, &super::super::ControlCommand::SignOut)
        .await
        .expect_err("refused in history-only mode")
        .to_string();
    assert!(refused.contains("history_only_hub"), "{refused}");
    assert!(refused.contains("[import_source] mode is not \"history-only\""), "{refused}");

    let report = sign_out(&HubConfig::load(&collecting).expect("collecting config"));
    assert_eq!(report["status"], "signed_out");
    assert_eq!(report["sourceLogin"], "not_refreshed");
    assert!(report["next"].as_str().is_some_and(|next| next.contains("history-only")), "{report}");
    assert_eq!(preflight_history_only(&history).expect("history-only start is admitted"), 0);

    // A second sign-out has no taken-over login to report on.
    let report = sign_out(&HubConfig::load(&collecting).expect("collecting config"));
    assert_eq!(report.get("sourceLogin"), None, "{report}");
}

/// A damaged key file is moved away as the refusal says, with a login still
/// stored: the next refusal names sign-out, and sign-out works without it.
#[test]
fn a_login_whose_keyring_was_moved_away_can_still_be_signed_out() {
    let root = tempfile::tempdir().expect("root");
    private_dir(root.path());
    let data = root.path().join("data");
    private_dir(&data);
    let collecting = config(root.path(), "collecting.toml", &data, "[collector]\ninterval_seconds = 30\n\n");
    let history = HubConfig::load(config(root.path(), "history.toml", &data, HISTORY_ONLY)).expect("history-only config");
    take_over(&data);
    fs::rename(data.join("secrets/credential-keys"), root.path().join("kept-aside")).expect("moved away");
    let refused = preflight_history_only(&history).expect_err("a login is stored").to_string();
    assert!(refused.contains("control sign-out"), "{refused}");
    assert_eq!(sign_out(&HubConfig::load(&collecting).expect("collecting config"))["status"], "signed_out");
    assert_eq!(preflight_history_only(&history).expect("history-only start is admitted"), 0);
}

/// Sign-out after always-on recording started: the switch hands the recording
/// back without the login.
#[cfg(not(target_os = "macos"))]
#[test]
fn sign_out_after_always_on_started_then_history_only_hands_back() {
    use std::sync::Arc;
    use tesatlas_hub::{
        collection::window::{
            EgressGate, ManualClock, ManualProbe, MemoryAnchor, NoHighWater, Phase, WindowConfig,
            WindowController, WindowDeps,
        },
        runtime::operator::authority,
    };

    let root = tempfile::tempdir().expect("root");
    private_dir(root.path());
    let data = root.path().join("data");
    private_dir(&data);
    let always_on = config(root.path(), "always-on.toml", &data, "[collector]\nmode = \"always_on\"\ninterval_seconds = 30\n\n");
    let history = HubConfig::load(config(root.path(), "history.toml", &data, HISTORY_ONLY)).expect("history-only config");
    take_over(&data);
    let recording_since = || {
        let connection = rusqlite::Connection::open(data.join("hub.sqlite")).expect("catalogue");
        tesatlas_hub::db::always_on_recorder_since(&connection).expect("recorder mark")
    };
    let now_s = i64::try_from(
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).expect("clock").as_secs(),
    )
    .expect("seconds");
    let clock = Arc::new(ManualClock::new(now_s));
    let hub = WindowController::start_always_on_with_login_claims(
        WindowConfig {
            dir: data.join("window"),
            claim_path: root.path().join("claim/host-claim.lock"),
            host_id: "take-over-abort".to_owned(),
        },
        WindowDeps {
            clock: clock.clone(),
            anchor: Arc::new(MemoryAnchor::new()),
            probe: Arc::new(ManualProbe::new(0.0)),
            gate: EgressGate::new(clock),
            handback: Arc::new(NoHighWater),
        },
        Some(root.path().join("claims/home/.local/state/tesatlas-hub/logins")),
    );
    assert_eq!(hub.tick(), Ok(Phase::Open));
    assert!(recording_since().is_some(), "always-on recording started");
    drop(hub);

    assert_eq!(sign_out(&HubConfig::load(&always_on).expect("always-on config"))["sourceLogin"], "not_refreshed");
    assert_eq!(preflight_history_only(&history).expect("history-only start is admitted"), 0);
    assert!(authority::hand_back_always_on_at_start(&history), "the start hands the recording back");
    assert_eq!(recording_since(), None);
}

/// Records a refresh of the stored Owner pair as the Hub does before it sends
/// one. Nothing is sent.
fn record_refresh(data: &Path) {
    let generation: String = rusqlite::Connection::open(data.join("hub.sqlite"))
        .expect("catalogue")
        .query_row("SELECT generation FROM credential_pairs WHERE slot = 'owner_api'", [], |row| row.get(0))
        .expect("stored pair");
    tesatlas_hub::auth::credential_sign_in::begin_refresh_for_test(data, false, generation.parse().expect("generation"))
        .expect("recorded refresh");
}

/// Sign-out with the clear committed and the command then failing: the pair is
/// gone and no later command can tell, so the error itself must warn.
fn failed_sign_out_after_a_refresh(
    arrange: impl FnOnce(&Path) -> Box<dyn std::any::Any>,
) -> String {
    let root = tempfile::tempdir().expect("root");
    private_dir(root.path());
    let data = root.path().join("data");
    private_dir(&data);
    let collecting = config(root.path(), "collecting.toml", &data, "[collector]\ninterval_seconds = 30\n\n");
    let collecting = HubConfig::load(&collecting).expect("collecting config");
    take_over(&data);
    record_refresh(&data);
    let mut held = None;
    let error = super::super::run_credential_control_with(
        &collecting,
        &super::super::ControlCommand::SignOut,
        || Ok(()),
        |store, admission, data| {
            let entry = CredentialVaultEntry::open_for_test(store, admission, data, true)?;
            held = Some(arrange(data));
            Ok(entry)
        },
    )
    .expect_err("sign-out reports the failure")
    .to_string();
    drop(held);
    let pairs: i64 = rusqlite::Connection::open(data.join("hub.sqlite"))
        .expect("catalogue")
        .query_row("SELECT count(*) FROM credential_pairs", [], |row| row.get(0))
        .expect("pairs");
    assert_eq!(pairs, 0, "the login was cleared");
    error
}

#[test]
fn a_failed_checkpoint_after_sign_out_keeps_the_spent_login_warning() {
    let error = failed_sign_out_after_a_refresh(|data| {
        let reader = rusqlite::Connection::open(data.join("hub.sqlite")).expect("reader");
        reader.execute_batch("BEGIN").expect("long read");
        reader
            .query_row("SELECT count(*) FROM credential_pairs", [], |row| row.get::<_, i64>(0))
            .expect("snapshot");
        Box::new(reader)
    });
    assert!(error.contains("may no longer work"));
}

#[test]
fn a_failed_barrier_after_sign_out_keeps_the_spent_login_warning() {
    let error = failed_sign_out_after_a_refresh(|_| {
        Box::new(CredentialVaultEntry::test_faults(false, Some(1), None, Box::new(|_| {})))
    });
    assert!(error.contains("owner_api"));
    assert!(error.contains("may no longer work"));
}

/// The Fleet clear fails after the taken-over pair is gone: no later sign-out
/// can tell what happened to it, so this error carries the state.
#[test]
fn a_fleet_failure_after_sign_out_keeps_the_state_of_the_cleared_login() {
    for state in ["not_refreshed", "may_be_spent"] {
        let root = tempfile::tempdir().expect("root");
        private_dir(root.path());
        let data = root.path().join("data");
        private_dir(&data);
        let collecting = config(root.path(), "collecting.toml", &data, "[collector]\ninterval_seconds = 30\n\n");
        let collecting = HubConfig::load(&collecting).expect("collecting config");
        take_over(&data);
        if state == "may_be_spent" {
            record_refresh(&data);
        }
        let fleet = FleetSetupCredentials::new(
            "abort-access-0002".into(),
            "abort-refresh-0002".into(),
            "client-0001".into(),
            FleetRegion::EuropeMiddleEastAndAfrica,
            3600,
        )
        .expect("Fleet fixture");
        tesatlas_hub::auth::credential_sign_in::seed_own_fleet_pair_for_test(&data, &fleet).expect("Fleet grant");
        rusqlite::Connection::open(data.join("hub.sqlite"))
            .expect("catalogue")
            .execute_batch(
                "CREATE TRIGGER fixture_fleet_clear_refusal BEFORE DELETE ON credential_pairs
                 WHEN OLD.slot = 'fleet_api' BEGIN SELECT RAISE(ABORT, 'fleet_clear_refused'); END;",
            )
            .expect("Fleet fault");
        let error = super::super::run_credential_control_with(
            &collecting,
            &super::super::ControlCommand::SignOut,
            || Ok(()),
            |store, admission, data| CredentialVaultEntry::open_for_test(store, admission, data, true),
        )
        .expect_err("the Fleet clear failed")
        .to_string();
        assert!(error.contains("fleet_api:"));
        assert!(error.contains(&format!("sourceLogin: {state}")));
        assert!(error.contains("[import_source] mode = \"history-only\""));
    }
}

/// Following the next step, from a configuration that records always-on, gives
/// one that the history-only start accepts.
#[test]
fn the_next_step_names_every_setting_that_a_history_only_start_requires() {
    let root = tempfile::tempdir().expect("root");
    private_dir(root.path());
    let data = root.path().join("data");
    private_dir(&data);
    let always_on = config(root.path(), "always-on.toml", &data, "[collector]\nmode = \"always_on\"\ninterval_seconds = 300\n\n");
    take_over(&data);
    // macOS refuses always_on, so there the sign-out runs under windows.
    #[cfg(not(target_os = "macos"))]
    let signing_out = HubConfig::load(&always_on).expect("always-on config");
    #[cfg(target_os = "macos")]
    let signing_out = HubConfig::load(config(root.path(), "windows.toml", &data, "[collector]\ninterval_seconds = 300\n\n"))
        .expect("collecting config");
    let report = sign_out(&signing_out);
    let next = report["next"].as_str().expect("next step");
    for setting in [
        "[import_source] mode = \"history-only\"",
        "[import_source.current]",
        "[collector] interval_seconds = 0",
        "mode and provider",
        "[collector.legacy_auth] enabled = false",
        "token_url",
        "[collector.fleet_telemetry]",
        "fleet_command_proxy_url",
        "fleet_command_proxy_root_certificate_path",
        "bind",
        "[tls]",
        "public_url",
    ] {
        assert!(next.contains(setting), "{setting}: {next}");
    }

    let mut described: toml::Table = fs::read_to_string(&always_on).expect("config").parse().expect("TOML");
    let collector = described["collector"].as_table_mut().expect("collector");
    collector.remove("mode");
    collector.insert("interval_seconds".into(), 0.into());
    collector.insert("legacy_auth".into(), toml::Table::from_iter([("enabled".to_owned(), false.into())]).into());
    described.insert(
        "import_source".into(),
        toml::Table::from_iter([("mode".to_owned(), "history-only".into())]).into(),
    );
    let history = config(root.path(), "described.toml", &data, "");
    fs::write(&history, described.to_string()).expect("described config");
    let history = HubConfig::load(history).expect("the described configuration loads");
    assert_eq!(preflight_history_only(&history).expect("history-only start is admitted"), 0);
}
