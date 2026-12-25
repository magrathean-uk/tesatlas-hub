// SPDX-License-Identifier: AGPL-3.0-only

// `lan-tls --listen-ip` on a Hub that records: the identity follows the strict
// rules of the private listener in every collector mode, and a renewal never
// leaves the Hub without a usable identity. Synthetic Hubs in temporary folders.

use std::{
    fs,
    os::unix::fs::PermissionsExt as _,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use super::{
    ControlCommand, HistoryLanRequest, HistoryLanTlsReport, HubConfig, LAN_TLS_PORT,
    PairingRequest, pair_with_configured_tls, run_control, setup_history_lan_tls_observed,
};

fn recording_hub(mode: &str) -> (tempfile::TempDir, PathBuf, PathBuf) {
    let root = tempfile::tempdir().expect("temporary Hub");
    fs::set_permissions(root.path(), fs::Permissions::from_mode(0o700)).expect("private root");
    let data = root.path().join("data");
    fs::create_dir(&data).expect("data folder");
    fs::set_permissions(&data, fs::Permissions::from_mode(0o700)).expect("private data");
    let config = root.path().join("config.toml");
    fs::write(
        &config,
        format!(
            "data_dir = {:?}\nbind = \"127.0.0.1:8080\"\n[collector]\nmode = {mode:?}\n\
             interval_seconds = 300\n[geocoder]\nenabled = false\n",
            data.to_str().expect("UTF-8 path"),
        ),
    )
    .expect("config");
    fs::set_permissions(&config, fs::Permissions::from_mode(0o600)).expect("private config");
    (root, config, data)
}

fn request(ip: &str, renew: bool) -> HistoryLanRequest {
    HistoryLanRequest {
        ip: ip.parse().expect("IPv4"),
        port: LAN_TLS_PORT,
        renew,
        identity_only: false,
    }
}

/// The command as a Hub that is not a Mac runs it.
fn run(
    config: &Path,
    request: HistoryLanRequest,
) -> Result<HistoryLanTlsReport, Box<dyn std::error::Error>> {
    setup_history_lan_tls_observed(
        config, request, SystemTime::now(), &mut || {}, Duration::from_secs(1), false,
    )
}

fn assert_private_listener(config_path: &Path, report: &HistoryLanTlsReport, ip: &str) {
    let config = HubConfig::load(config_path).expect("published configuration loads");
    assert_eq!(config.bind.to_string(), format!("{ip}:8443"));
    let tls = config.tls.as_ref().expect("[tls]");
    assert_eq!(tls.public_url, format!("https://{ip}:8443/"));
    tesatlas_hub::server::validate_tls_identity(tls).expect("serve admits the identity");
    tesatlas_hub::platform::start_preflight::history_lan_certificate_names(tls, ip.parse().unwrap())
        .expect("the leaf names the address");
    assert_eq!(super::configured_leaf_pin(tls).expect("pin"), report.tls_pin);
}

#[tokio::test]
async fn a_recording_hub_gets_the_private_listener_and_pairs_a_phone() {
    let (_root, config_path, data) = recording_hub("windows");
    let report = run(&config_path, request("10.20.0.5", false)).expect("identity");
    assert_eq!(report.status, "created");
    assert!(report.config_updated);
    assert_private_listener(&config_path, &report, "10.20.0.5");
    // Only the listener changed, and nothing but the identity was written: no
    // catalogue, login or lease.
    let config = HubConfig::load(&config_path).expect("config");
    assert_eq!(config.collector.interval_seconds, 300);
    assert!(!config.is_history_only());
    let entries: Vec<_> = fs::read_dir(&data).expect("data").map(|e| e.expect("entry").file_name()).collect();
    assert_eq!(entries, ["tls"]);
    let again = run(&config_path, request("10.20.0.5", false)).expect("same address");
    assert_eq!(again.status, "existing");
    assert!(!again.config_updated);
    assert_eq!(again.tls_pin, report.tls_pin);

    let store = tesatlas_hub::db::HubStore::initialize(&data).expect("store");
    let mut output = Vec::new();
    pair_with_configured_tls(
        &store,
        config.tls.as_ref(),
        PairingRequest {
            label: "Recording test phone",
            expires_in_seconds: 900,
            format: crate::PairingFormat::Json,
            qr_columns: usize::MAX,
            scope: tesatlas_hub::db::PairingScope::AllVehicles,
        },
        &mut output,
    )
    .await
    .expect("pairing");
    let document: serde_json::Value = serde_json::from_slice(&output).expect("JSON");
    assert_eq!(document["tlsPin"], report.tls_pin.as_str());
    drop(store);
    // `control pair`, the command for a serving Hub, is not refused either.
    run_control(
        &config_path,
        None,
        &ControlCommand::Pair {
            label: "Recording test phone".to_owned(),
            expires_in_seconds: 900,
            json: true,
            qr: Default::default(),
            vehicles: Vec::new(),
            all_vehicles: true,
        },
    )
    .await
    .expect("control pair on a recording Hub");
}

#[test]
fn a_renewal_keeps_the_old_identity_until_the_new_configuration_is_in_place() {
    let (_root, config_path, _data) = recording_hub("windows");
    let created = run(&config_path, request("192.168.60.4", false)).expect("created");
    let published = fs::read(&config_path).expect("config");
    let old = [PathBuf::from(&created.certificate_path), PathBuf::from(&created.private_key_path)];

    let path = config_path.clone();
    setup_history_lan_tls_observed(
        &config_path,
        request("192.168.60.4", true),
        SystemTime::now(),
        &mut || {
            assert!(old.iter().all(|file| file.exists()), "old files before publication");
            let mut text = fs::read_to_string(&path).expect("config");
            text.push_str("# another writer\n");
            fs::write(&path, text).expect("concurrent edit");
        },
        Duration::from_secs(1),
        false,
    )
    .expect_err("a failed renewal");
    assert!(old.iter().all(|file| file.exists()));
    let config = HubConfig::load(&config_path).expect("old configuration");
    assert_eq!(super::configured_leaf_pin(config.tls.as_ref().unwrap()).unwrap(), created.tls_pin);
    fs::write(&config_path, published).expect("restore");

    let renewed = run(&config_path, request("192.168.60.4", true)).expect("renewed");
    assert_eq!(renewed.status, "renewed");
    assert_ne!(renewed.tls_pin, created.tls_pin);
    assert_private_listener(&config_path, &renewed, "192.168.60.4");
    assert!(old.iter().all(|file| !file.exists()));
}

#[test]
fn a_recording_hub_refuses_public_and_wildcard_addresses() {
    for ip in ["8.8.8.8", "0.0.0.0", "100.64.0.1", "127.0.0.1"] {
        let (_root, config_path, data) = recording_hub("windows");
        let before = fs::read(&config_path).expect("config");
        let error = run(&config_path, request(ip, true)).expect_err(ip);
        assert!(error.to_string().contains("private IPv4"), "{ip}: {error}");
        assert!(!error.to_string().contains("history-only"), "{ip}: {error}");
        assert_eq!(fs::read(&config_path).expect("config"), before);
        assert!(!data.join("tls").exists(), "{ip}");
    }
}

#[test]
fn a_mac_hub_that_collects_keeps_its_own_form() {
    let (_root, config_path, data) = recording_hub("windows");
    let before = fs::read(&config_path).expect("config");
    let error = setup_history_lan_tls_observed(
        &config_path,
        request("10.0.0.5", false),
        SystemTime::now(),
        &mut || {},
        Duration::from_secs(1),
        true,
    )
    .expect_err("a collecting Mac Hub uses --host");
    assert!(error.to_string().contains("--host"), "{error}");
    assert_eq!(fs::read(&config_path).expect("config"), before);
    assert!(!data.join("tls").exists());
}

#[cfg(not(target_os = "macos"))]
#[test]
fn an_always_on_hub_renews_its_certificate() {
    let (_root, config_path, _data) = recording_hub("always_on");
    let created = super::setup_history_lan_tls(&config_path, request("10.30.0.9", false), SystemTime::now())
        .expect("created");
    let renewed = super::setup_history_lan_tls(&config_path, request("10.30.0.9", true), SystemTime::now())
        .expect("renewed");
    assert_ne!(renewed.tls_pin, created.tls_pin);
    assert_private_listener(&config_path, &renewed, "10.30.0.9");
    let config = HubConfig::load(&config_path).expect("config");
    assert_eq!(config.collector.mode.code(), "always_on");
}
