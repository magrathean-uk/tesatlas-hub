// SPDX-License-Identifier: AGPL-3.0-only

// The advice with the certificate warning follows the Hub's own configuration.
// Synthetic identities in temporary folders; no store.

use std::{
    fs,
    os::unix::fs::PermissionsExt as _,
    path::{Path, PathBuf},
};

use sha2::{Digest as _, Sha256};

use super::{certificate_end_ms, warning_for};
use crate::config::{HubConfig, TlsListenerConfig};

const DAY_S: i64 = 24 * 60 * 60;
const NOW_S: i64 = 1_800_000_000;
const NOW_MS: i64 = NOW_S * 1_000;
const LAN_NAME: &str = "lan-tls-0123456789abcdef0123456789abcdef-certificate.pem";

fn pem(from_days: i64, to_days: i64) -> String {
    let key = rcgen::KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256).expect("key");
    let mut params = rcgen::CertificateParams::new(vec!["127.0.0.1".to_owned()]).expect("params");
    params.not_before = time::OffsetDateTime::from_unix_timestamp(NOW_S + from_days * DAY_S).unwrap();
    params.not_after = time::OffsetDateTime::from_unix_timestamp(NOW_S + to_days * DAY_S).unwrap();
    params.self_signed(&key).expect("certificate").pem()
}

fn write(path: &Path, contents: &str) {
    fs::create_dir_all(path.parent().unwrap()).expect("folder");
    fs::write(path, contents).expect("certificate");
    fs::set_permissions(path, fs::Permissions::from_mode(0o600)).expect("private");
}

/// A recording Hub whose certificate is `<data_dir>/<name>`.
fn hub(bind: &str, url: &str, name: &str, contents: &str) -> (tempfile::TempDir, HubConfig) {
    let root = tempfile::tempdir().expect("temporary Hub");
    let data = root.path().join("data");
    let certificate = data.join(name);
    write(&certificate, contents);
    let (mut config, _) = HubConfig::from_exact_bytes(
        format!("data_dir = {data:?}\nbind = '127.0.0.1:8080'\n[collector]\ninterval_seconds = 300\n")
            .as_bytes(),
    )
    .expect("config");
    config.bind = bind.parse().expect("bind");
    config.tls = Some(TlsListenerConfig {
        private_key_path: data.join("key.pem"),
        certificate_path: certificate,
        public_url: url.to_owned(),
    });
    (root, config)
}

fn ending(bind: &str, url: &str, name: &str) -> (tempfile::TempDir, HubConfig) {
    hub(bind, url, name, &pem(-380, 17))
}

fn lan_name() -> String {
    format!("tls/{LAN_NAME}")
}

/// The receipt `lan-tls --listen-ip` leaves for the configured files.
fn receipt(config: &HubConfig) {
    let tls = config.tls.as_ref().unwrap();
    let digest = hex::encode(Sha256::digest(fs::read(&tls.certificate_path).expect("certificate")));
    write(
        &config.data_dir.join("tls/lan-tls-0123456789abcdef0123456789abcdef.receipt.json"),
        &serde_json::json!({
            "certificate_path": tls.certificate_path,
            "certificate_sha256": digest,
            "private_key_path": tls.private_key_path,
            "private_key_sha256": "unused here",
        })
        .to_string(),
    );
}

#[test]
fn a_listen_ip_identity_gets_the_command_with_its_address_and_port() {
    let (_root, config) = ending("10.20.0.5:9443", "https://10.20.0.5:9443/", &lan_name());
    receipt(&config);
    let words = warning_for(&config, NOW_MS, false).expect("warning");
    assert!(words.contains("ends in 17 days"), "{words}");
    assert!(words.contains("`lan-tls --listen-ip 10.20.0.5 --port 9443 --renew`"), "{words}");
    assert!(!words.contains("--identity-only"), "{words}");
    // A history-only Mac Hub may run it; a recording Mac Hub is refused it.
    let mac = warning_for(&config, NOW_MS, true).expect("warning");
    assert!(mac.contains("no renewal command"), "{mac}");
    assert!(!mac.contains("--renew") && !mac.contains("--listen-ip"), "{mac}");
    let mut history = config;
    history.import_source.mode = crate::config::ImportSourceMode::HistoryOnly;
    let mac = warning_for(&history, NOW_MS, true).expect("warning");
    assert!(mac.contains("--listen-ip 10.20.0.5 --port 9443 --renew"), "{mac}");
}

#[test]
fn a_packaged_hub_is_pointed_to_the_identity_only_steps() {
    let (_root, mut config) = ending("192.168.1.20:8443", "https://192.168.1.20:8443/", &lan_name());
    // The packaged data folder cannot be made here, so only the advice is read.
    config.data_dir = PathBuf::from("/var/lib/tesatlas-hub");
    config.tls.as_mut().unwrap().certificate_path = config.data_dir.join(lan_name());
    let words = super::advice(&config, config.tls.as_ref().unwrap(), false, true);
    assert!(words.contains("--listen-ip 192.168.1.20 --port 8443 --renew --identity-only`"), "{words}");
    assert!(words.contains("docs/guides/install-debian.md"), "{words}");
}

#[test]
fn a_host_identity_is_not_offered_a_command_that_is_refused() {
    let (_root, config) = ending("0.0.0.0:8443", "https://office-mac.local:8443/", &lan_name());
    for mac_hub in [true, false] {
        let words = warning_for(&config, NOW_MS, mac_hub).expect("warning");
        assert!(words.contains("no renewal command"), "{words}");
        assert!(!words.contains("--renew") && !words.contains("--listen-ip"), "{words}");
    }
}

#[test]
fn any_other_certificate_is_renewed_the_way_it_was_made() {
    for (bind, url, name) in [
        // Behind a proxy, with a certificate the owner manages.
        ("127.0.0.1:8443", "https://hub.example.test/", "owner.pem".to_owned()),
        ("192.168.1.20:8443", "https://192.168.1.20:8443/", "owner.pem".to_owned()),
        // A file that only looks like one of ours.
        ("192.168.1.20:8443", "https://192.168.1.20:8443/", LAN_NAME.to_owned()),
        // Ours, but no longer serving the address it was made for.
        ("127.0.0.1:8443", "https://hub.example.test/", lan_name()),
        ("192.168.1.20:8443", "https://hub.example.test/", lan_name()),
    ] {
        let (_root, config) = ending(bind, url, &name);
        // With a receipt, so that the listener alone decides these.
        if name == lan_name() {
            receipt(&config);
        }
        let words = warning_for(&config, NOW_MS, false).expect("warning");
        assert!(words.contains("the way you made it"), "{bind} {url} {name}: {words}");
        assert!(!words.contains("lan-tls"), "{words}");
        assert!(!words.contains("--renew"), "{words}");
    }
}

#[test]
fn an_owner_certificate_under_the_command_s_file_name_is_not_offered_renew() {
    let (_root, config) = ending("192.168.1.20:8443", "https://192.168.1.20:8443/", &lan_name());
    let owner_advice = || {
        for mac_hub in [true, false] {
            let words = warning_for(&config, NOW_MS, mac_hub).expect("warning");
            assert!(words.contains("the way you made it"), "{words}");
            assert!(!words.contains("--renew"), "{words}");
        }
    };
    // Installed by hand: no receipt.
    owner_advice();
    // Installed over the command's own files: the receipt is of another one.
    receipt(&config);
    write(&config.tls.as_ref().unwrap().certificate_path, &pem(-381, 16));
    owner_advice();
}

#[test]
fn ended_not_yet_valid_and_distant_certificates() {
    for (from, to, words) in [
        (-400, -3, Some("has ended")),
        (2, 399, Some("is not valid yet")),
        (-1, 396, None),
    ] {
        let (_root, config) = hub("127.0.0.1:8443", "https://hub.example.test/", "owner.pem", &pem(from, to));
        let warning = warning_for(&config, NOW_MS, false);
        match words {
            Some(words) => assert!(warning.as_deref().is_some_and(|w| w.contains(words)), "{warning:?}"),
            None => assert_eq!(warning, None),
        }
    }
}

#[test]
fn an_unreadable_certificate_gives_no_end_and_no_warning() {
    let (_root, config) = hub("127.0.0.1:8443", "https://hub.example.test/", "owner.pem", "not a certificate\n");
    assert_eq!(certificate_end_ms(&config), None);
    assert_eq!(warning_for(&config, NOW_MS, false), None);
    fs::remove_file(&config.tls.as_ref().unwrap().certificate_path).unwrap();
    assert_eq!(certificate_end_ms(&config), None);
    assert_eq!(warning_for(&config, NOW_MS, false), None);
}

#[test]
fn a_chain_is_judged_by_its_first_certificate() {
    let chain = format!("{}{}", pem(-380, 17), pem(-10, 3_000));
    let (_root, config) = hub("127.0.0.1:8443", "https://hub.example.test/", "owner.pem", &chain);
    assert_eq!(certificate_end_ms(&config), Some((NOW_S + 17 * DAY_S) * 1_000));
    assert!(warning_for(&config, NOW_MS, false).is_some_and(|w| w.contains("ends in 17 days")));
}
