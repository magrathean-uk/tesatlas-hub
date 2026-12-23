// SPDX-License-Identifier: AGPL-3.0-only

// `lan-tls --listen-ip` and the history-only private LAN listener (Linux-first
// gap 1): the identity names the address, the configuration names the identity,
// a rerun keeps the pin, renewal replaces it, and the pairing link carries the
// canonical endpoint with the leaf pin. Synthetic Hubs in temporary folders.

use std::{
    fs,
    os::unix::fs::PermissionsExt as _,
    time::{Duration, SystemTime},
};

use super::{
    Cli, Command, HistoryLanRequest, lan_tls_form, HubConfig, LAN_TLS_PORT, pair_with_configured_tls, PairingRequest,
    setup_history_lan_tls, setup_history_lan_tls_for_host, setup_history_lan_tls_observed,
};

fn history_hub(bind: &str) -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf) {
    let root = tempfile::tempdir().expect("temporary Hub");
    fs::set_permissions(root.path(), fs::Permissions::from_mode(0o700)).expect("private root");
    let data = root.path().join("data");
    fs::create_dir(&data).expect("data folder");
    fs::set_permissions(&data, fs::Permissions::from_mode(0o700)).expect("private data");
    let config = root.path().join("config.toml");
    fs::write(
        &config,
        format!(
            "data_dir = {:?}\nbind = {bind:?}\n[collector]\ninterval_seconds = 0\n\
             [collector.legacy_auth]\nenabled = false\n[geocoder]\nenabled = false\n\
             [import_source]\nmode = \"history-only\"\n",
            data.to_str().expect("UTF-8 path"),
        ),
    )
    .expect("config");
    fs::set_permissions(&config, fs::Permissions::from_mode(0o600)).expect("private config");
    (root, config, data)
}

fn request(ip: &str) -> HistoryLanRequest {
    HistoryLanRequest {
        ip: ip.parse().expect("IPv4"),
        port: LAN_TLS_PORT,
        renew: false,
        identity_only: false,
    }
}

fn mode(path: &std::path::Path) -> u32 {
    fs::symlink_metadata(path).expect("metadata").permissions().mode() & 0o777
}

fn tls_files(data: &std::path::Path) -> Vec<String> {
    let mut names: Vec<String> = match fs::read_dir(data.join("tls")) {
        Ok(entries) => entries
            .map(|entry| entry.expect("entry").file_name().into_string().expect("UTF-8"))
            .collect(),
        Err(_) => Vec::new(),
    };
    names.sort();
    names
}

#[test]
fn listen_ip_identity_names_the_address_and_publishes_the_listener() {
    let (_root, config_path, data) = history_hub("127.0.0.1:8080");
    let report = setup_history_lan_tls(&config_path, request("10.77.0.2"), SystemTime::now())
        .expect("private identity");
    assert_eq!(report.status, "created");
    assert!(report.config_updated);
    assert_eq!(report.bind, "10.77.0.2:8443");
    assert_eq!(report.public_url, "https://10.77.0.2:8443/");
    assert_eq!(report.tls_pin.len(), 64);
    assert!(report.tls_pin.bytes().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)));
    let config = HubConfig::load(&config_path).expect("published configuration loads");
    assert_eq!(config.bind.to_string(), "10.77.0.2:8443");
    let tls = config.tls.as_ref().expect("[tls]");
    assert_eq!(tls.public_url, "https://10.77.0.2:8443/");
    assert_eq!(tls.certificate_path.to_str(), Some(report.certificate_path.as_str()));
    assert_eq!(mode(&data.join("tls")), 0o700);
    assert_eq!(mode(&tls.private_key_path), 0o600);
    assert_eq!(mode(&tls.certificate_path), 0o600);
    let receipt = super::history_receipt_path(&data.join("tls"), &tls.certificate_path, &tls.private_key_path).unwrap();
    assert_eq!(mode(&receipt), 0o600);
    assert_eq!(tls_files(&data).len(), 3, "identity and receipt, no pending marker: {:?}", tls_files(&data));
    assert_eq!(super::configured_leaf_pin(tls).expect("pin"), report.tls_pin);
    tesatlas_hub::platform::start_preflight::history_lan_certificate_names(tls, "10.77.0.2".parse().unwrap())
        .expect("leaf names the address");
    assert!(
        tesatlas_hub::platform::start_preflight::history_lan_certificate_names(tls, "10.77.0.3".parse().unwrap())
            .is_err()
    );
    assert_eq!(
        tesatlas_hub::platform::start_preflight::preflight_history_only(&config).expect("start admits it"),
        0
    );
    // The private key is never printed.
    let printed = serde_json::to_string(&report).expect("report");
    assert!(!printed.contains("PRIVATE KEY"));
    assert!(printed.contains("\"tlsPin\""));
}

#[test]
fn rerun_keeps_the_identity_and_a_new_address_needs_renew() {
    let (_root, config_path, data) = history_hub("127.0.0.1:8080");
    let created = setup_history_lan_tls(&config_path, request("192.168.50.7"), SystemTime::now())
        .expect("created");
    let published = fs::read(&config_path).expect("config");
    let again = setup_history_lan_tls(&config_path, request("192.168.50.7"), SystemTime::now())
        .expect("restart reuse");
    assert_eq!(again.status, "existing");
    assert!(!again.config_updated);
    assert_eq!(again.tls_pin, created.tls_pin);
    assert_eq!(fs::read(&config_path).expect("config"), published);

    let moved = setup_history_lan_tls(&config_path, request("192.168.50.8"), SystemTime::now())
        .expect_err("a new address replaces the pin only on --renew");
    assert!(moved.to_string().contains("--renew"), "{moved}");
    let mut other_port = request("192.168.50.7");
    other_port.port = 9443;
    assert!(setup_history_lan_tls(&config_path, other_port, SystemTime::now()).is_err());
    assert_eq!(fs::read(&config_path).expect("config"), published);

    let mut renew = request("192.168.50.8");
    renew.renew = true;
    let renewed = setup_history_lan_tls(&config_path, renew, SystemTime::now()).expect("renewed");
    assert_eq!(renewed.status, "renewed");
    assert_ne!(renewed.tls_pin, created.tls_pin);
    assert_eq!(renewed.public_url, "https://192.168.50.8:8443/");
    let config = HubConfig::load(&config_path).expect("renewed configuration");
    assert_eq!(config.bind.to_string(), "192.168.50.8:8443");
    // The previous run's files are retired; only the new pair remains.
    assert!(!std::path::Path::new(&created.certificate_path).exists());
    assert!(!std::path::Path::new(&created.private_key_path).exists());
    assert_eq!(tls_files(&data).len(), 3);
}

/// The Mac app asks with `--host` whatever the Hub's mode is, so that form must
/// set up the only kind of Hub a fresh Mac offers.
#[test]
fn the_host_form_gives_a_first_run_history_hub_a_listener_a_phone_can_pair_with() {
    let (_root, config_path, data) = history_hub("127.0.0.1:8080");
    let addresses = |values: &[&str]| -> Vec<std::net::Ipv4Addr> {
        values.iter().map(|value| value.parse().expect("IPv4")).collect()
    };
    let set_up = |candidates: &[&str], held: &[&str]| {
        let config = HubConfig::load(&config_path).expect("config");
        let held = addresses(held);
        setup_history_lan_tls_for_host(&config_path, &config, &addresses(candidates), |ip| held.contains(&ip), SystemTime::now())
    };
    // No private address at all: nothing is written.
    let error = set_up(&["203.0.113.5", "127.0.0.1"], &["203.0.113.5", "127.0.0.1"]).expect_err("no private address");
    assert!(error.to_string().contains("no private network address"), "{error}");
    assert!(!data.join("tls").exists());

    // A public address and one that is not this computer's are passed over.
    let created = set_up(&["203.0.113.5", "192.168.50.9", "192.168.50.7"], &["203.0.113.5", "192.168.50.7"]).expect("created");
    assert_eq!((created.status, created.bind.as_str()), ("created", "192.168.50.7:8443"));
    let config = HubConfig::load(&config_path).expect("published configuration loads");
    assert_eq!(config.tls.as_ref().expect("[tls]").public_url, "https://192.168.50.7:8443/");
    tesatlas_hub::platform::start_preflight::preflight_history_only(&config).expect("start admits it");

    // Asked again, it keeps the address and the pin, whatever comes first now.
    let published = fs::read(&config_path).expect("config");
    let again = set_up(&["10.0.0.4", "192.168.50.7"], &["10.0.0.4", "192.168.50.7"]).expect("existing");
    assert_eq!((again.status, again.bind.as_str()), ("existing", "192.168.50.7:8443"));
    assert_eq!(fs::read(&config_path).expect("config"), published);

    // The network gave the computer another address: a new listener and identity.
    let moved = set_up(&["192.168.50.8"], &["192.168.50.8"]).expect("moved");
    assert_eq!((moved.status, moved.bind.as_str()), ("created", "192.168.50.8:8443"));
    assert_eq!(tls_files(&data).len(), 3, "the earlier identity is retired");
}

#[test]
fn listen_ip_refuses_non_private_addresses_and_collecting_hubs() {
    for ip in ["8.8.8.8", "100.64.0.1", "169.254.1.1", "172.32.0.1", "127.0.0.1", "0.0.0.0", "224.0.0.1"] {
        let (_root, config_path, data) = history_hub("127.0.0.1:8080");
        let before = fs::read(&config_path).expect("config");
        let error = setup_history_lan_tls(&config_path, request(ip), SystemTime::now())
            .expect_err(ip);
        assert!(error.to_string().contains("private IPv4"), "{ip}: {error}");
        assert_eq!(fs::read(&config_path).expect("config"), before);
        assert!(!data.join("tls").exists(), "{ip}");
    }
    let (_root, config_path, data) = history_hub("127.0.0.1:8080");
    fs::write(
        &config_path,
        format!(
            "data_dir = {:?}\nbind = \"127.0.0.1:8080\"\n[collector]\ninterval_seconds = 60\n",
            data.to_str().expect("UTF-8"),
        ),
    )
    .expect("collecting config");
    let before = fs::read(&config_path).expect("config");
    let error = setup_history_lan_tls(&config_path, request("10.0.0.5"), SystemTime::now())
        .expect_err("a collecting Hub uses --host");
    assert!(error.to_string().contains("history-only"), "{error}");
    assert_eq!(fs::read(&config_path).expect("config"), before);
    assert!(!data.join("tls").exists());
}

#[test]
fn identity_only_writes_no_configuration_and_its_values_load() {
    let (root, config_path, data) = history_hub("127.0.0.1:8080");
    let before = fs::read(&config_path).expect("config");
    let mut only = request("172.20.1.9");
    only.identity_only = true;
    let report = setup_history_lan_tls(&config_path, only, SystemTime::now()).expect("identity only");
    assert_eq!(report.status, "created");
    assert!(!report.config_updated);
    assert_eq!(fs::read(&config_path).expect("config"), before);
    // Nothing is created beside the configuration: no writer lock, no staged file.
    let mut beside: Vec<String> = fs::read_dir(root.path())
        .expect("root")
        .map(|entry| entry.expect("entry").file_name().into_string().expect("UTF-8"))
        .collect();
    beside.sort();
    assert_eq!(beside, ["config.toml", "data"]);
    assert_eq!(tls_files(&data).len(), 3);
    // The owner pastes the printed values; the result is admitted at start.
    let mut text = String::from_utf8(before).expect("UTF-8");
    text = text.replace("bind = \"127.0.0.1:8080\"", &format!("bind = {:?}", report.bind));
    text.push_str(&format!(
        "[tls]\ncertificate_path = {:?}\nprivate_key_path = {:?}\npublic_url = {:?}\n",
        report.certificate_path, report.private_key_path, report.public_url
    ));
    fs::write(&config_path, text).expect("owner edit");
    let config = HubConfig::load(&config_path).expect("pasted values load");
    tesatlas_hub::platform::start_preflight::preflight_history_only(&config).expect("start admits it");
    // A rerun now finds the configured identity.
    let again = setup_history_lan_tls(&config_path, only, SystemTime::now()).expect("existing");
    assert_eq!(again.status, "existing");
    assert_eq!(again.tls_pin, report.tls_pin);
}

#[test]
fn start_refuses_a_leaf_for_another_address() {
    let (_root, config_path, _data) = history_hub("127.0.0.1:8080");
    setup_history_lan_tls(&config_path, request("10.9.9.9"), SystemTime::now()).expect("identity");
    let text = fs::read_to_string(&config_path)
        .expect("config")
        .replace("10.9.9.9", "10.9.9.10");
    fs::write(&config_path, text).expect("hand edit");
    let config = HubConfig::load(&config_path).expect("listener rules hold");
    let error = tesatlas_hub::platform::start_preflight::preflight_history_only(&config)
        .expect_err("leaf does not name the bind");
    assert!(error.to_string().contains("does not name 10.9.9.10"), "{error}");
}

#[test]
fn concurrent_writer_leaves_configuration_and_tls_folder_untouched() {
    let (_root, config_path, data) = history_hub("127.0.0.1:8080");
    let path = config_path.clone();
    let error = setup_history_lan_tls_observed(
        &config_path,
        request("10.1.1.1"),
        SystemTime::now(),
        &mut || {
            let mut text = fs::read_to_string(&path).expect("config");
            text.push_str("# another writer\n");
            fs::write(&path, text).expect("concurrent edit");
        },
        Duration::from_secs(1),
    )
    .expect_err("changed configuration is never replaced");
    assert!(error.to_string().contains("changed"), "{error}");
    assert!(fs::read_to_string(&config_path).expect("config").ends_with("# another writer\n"));
    assert!(tls_files(&data).is_empty(), "{:?}", tls_files(&data));
}

#[tokio::test]
async fn pairing_link_carries_the_ip_endpoint_and_leaf_pin() {
    let (_root, config_path, data) = history_hub("127.0.0.1:8080");
    let report = setup_history_lan_tls(&config_path, request("192.168.1.20"), SystemTime::now())
        .expect("identity");
    let config = HubConfig::load(&config_path).expect("config");
    let store = tesatlas_hub::db::HubStore::initialize(&data).expect("store");
    let mut output = Vec::new();
    pair_with_configured_tls(
        &store,
        config.tls.as_ref(),
        PairingRequest {
            label: "Linux test phone",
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
    assert_eq!(document["endpoint"], "https://192.168.1.20:8443/");
    assert_eq!(document["tlsPin"], report.tls_pin.as_str());
    let uri = document["pairingUri"].as_str().expect("uri");
    let parsed = url::Url::parse(uri).expect("pairing URI");
    assert_eq!(parsed.scheme(), "teslatlas-hub");
    assert_eq!(parsed.host_str(), Some("pair"));
    let pairs: Vec<(String, String)> = parsed.query_pairs().into_owned().collect();
    let names: Vec<&str> = pairs.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["endpoint", "pairing_id", "secret", "tls_pin"]);
    assert_eq!(pairs[0].1, "https://192.168.1.20:8443/");
    assert_eq!(pairs[3].1, report.tls_pin);
    assert!(uri.starts_with("teslatlas-hub://pair?endpoint=https%3A%2F%2F192.168.1.20%3A8443%2F&pairing_id="));
}

#[test]
fn lan_tls_flags_pick_exactly_one_form() {
    let form = |args: &[&str]| -> Result<String, String> {
        let cli = Cli::try_parse_from(
            std::iter::once("tesatlas-hub").chain(std::iter::once("lan-tls")).chain(args.iter().copied()),
        )
        .map_err(|error| error.to_string())?;
        let Command::LanTls { host, listen_ip, port, renew, identity_only } = cli.command else {
            return Err("not lan-tls".to_owned());
        };
        lan_tls_form(host.as_deref(), listen_ip, port, renew, identity_only)
            .map(|form| format!("{form:?}"))
            .map_err(str::to_owned)
    };
    assert_eq!(form(&["--host", "office-mac.local"]).expect("Mac form"), "Host(\"office-mac.local\")");
    let history = form(&["--listen-ip", "192.168.1.20"]).expect("history form");
    assert!(history.contains("port: 8443") && history.contains("renew: false"), "{history}");
    let history = form(&["--listen-ip", "192.168.1.20", "--port", "9443", "--renew", "--identity-only"])
        .expect("history options");
    assert!(history.contains("port: 9443") && history.contains("identity_only: true"), "{history}");
    for args in [
        &[][..],
        &["--host", "office-mac.local", "--listen-ip", "192.168.1.20"][..],
        &["--host", "office-mac.local", "--renew"][..],
        &["--host", "office-mac.local", "--port", "9443"][..],
        &["--host", "office-mac.local", "--identity-only"][..],
        &["--listen-ip", "fd00::1"][..],
        &["--listen-ip", "192.168.1.20", "--port", "0"][..],
    ] {
        assert!(form(args).is_err(), "{args:?}");
    }
}

#[test]
fn renewal_keeps_manually_installed_identity_with_generated_looking_names() {
    let (_root, config_path, data) = history_hub("127.0.0.1:8080");
    let created = setup_history_lan_tls(&config_path, request("10.1.2.3"), SystemTime::now()).unwrap();
    let cert = data.join("tls/lan-tls-custom-certificate.pem");
    let key = data.join("tls/lan-tls-custom-private-key.pem");
    fs::copy(&created.certificate_path, &cert).unwrap();
    fs::copy(&created.private_key_path, &key).unwrap();
    let text = fs::read_to_string(&config_path).unwrap()
        .replace(&created.certificate_path, cert.to_str().unwrap())
        .replace(&created.private_key_path, key.to_str().unwrap());
    fs::write(&config_path, text).unwrap();
    let mut renew = request("10.1.2.3");
    renew.renew = true;
    setup_history_lan_tls(&config_path, renew, SystemTime::now()).unwrap();
    assert!(cert.exists());
    assert!(key.exists());
}

#[test]
fn tampered_receipt_cannot_delete_outside_tls() {
    let (root, config_path, data) = history_hub("127.0.0.1:8080");
    let created = setup_history_lan_tls(&config_path, request("10.1.2.3"), SystemTime::now()).unwrap();
    let outside = root.path().join("owner.pem");
    fs::write(&outside, b"owner data").unwrap();
    let receipt = super::history_receipt_path(&data.join("tls"), created.certificate_path.as_ref(), created.private_key_path.as_ref()).unwrap();
    let mut document: serde_json::Value = serde_json::from_slice(&fs::read(&receipt).unwrap()).unwrap();
    document["certificate_path"] = outside.to_str().unwrap().into();
    fs::write(receipt, serde_json::to_vec(&document).unwrap()).unwrap();
    let mut renew = request("10.1.2.3");
    renew.renew = true;
    setup_history_lan_tls(&config_path, renew, SystemTime::now()).unwrap();
    assert_eq!(fs::read(outside).unwrap(), b"owner data");
    assert!(std::path::Path::new(&created.certificate_path).exists());
    assert!(std::path::Path::new(&created.private_key_path).exists());
}

#[test]
fn renewal_preserves_modified_generated_file() {
    let (_root, config_path, _data) = history_hub("127.0.0.1:8080");
    let created = setup_history_lan_tls(&config_path, request("10.1.2.3"), SystemTime::now()).unwrap();
    fs::write(&created.certificate_path, b"owner replacement").unwrap();
    let mut renew = request("10.1.2.3");
    renew.renew = true;
    setup_history_lan_tls(&config_path, renew, SystemTime::now()).unwrap();
    assert_eq!(fs::read(created.certificate_path).unwrap(), b"owner replacement");
    assert!(!std::path::Path::new(&created.private_key_path).exists());
}

#[cfg(target_os = "linux")]
#[test]
fn unprivileged_port_threshold_uses_kernel_value_or_fallback() {
    use super::unprivileged_port_start;
    assert_eq!(unprivileged_port_start(Ok("0\n".into())), 0);
    assert_eq!(unprivileged_port_start(Ok("1024\n".into())), 1024);
    assert_eq!(unprivileged_port_start(Ok("bad".into())), 1024);
    assert_eq!(unprivileged_port_start(Err(std::io::ErrorKind::NotFound.into())), 1024);
}
