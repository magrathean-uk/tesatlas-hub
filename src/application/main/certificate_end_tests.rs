// SPDX-License-Identifier: AGPL-3.0-only

// The owner is told in time that the pinned certificate ends: `status` shows the
// end and `doctor` warns from 30 days before, without failing. Synthetic Hubs
// with a generated identity in temporary folders.

use std::{
    fs,
    io::Write as _,
    os::unix::fs::{OpenOptionsExt as _, PermissionsExt as _},
    time::{Duration, SystemTime},
};

use super::{
    HistoryLanRequest, HistoryLanTlsReport, HubConfig, build_status_report, current_epoch_ms,
    setup_history_lan_tls_observed,
};

const DAY_MS: i64 = 24 * 60 * 60 * 1_000;

/// A Hub whose certificate ends `days` from now (negative: it has ended), and
/// that end in epoch milliseconds, to whole seconds as a certificate holds it.
fn hub_with_certificate_ending_in(days: i64) -> (tempfile::TempDir, HubConfig, i64) {
    let root = tempfile::tempdir().expect("temporary Hub");
    fs::set_permissions(root.path(), fs::Permissions::from_mode(0o700)).expect("private root");
    let data = root.path().join("data");
    drop(tesatlas_hub::db::HubStore::initialize(&data).expect("store"));
    let key = rcgen::KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256).expect("key");
    let mut params = rcgen::CertificateParams::new(vec!["127.0.0.1".to_owned()]).expect("params");
    let end = current_epoch_ms().expect("clock") / 1_000 + days * 24 * 60 * 60;
    params.not_before = time::OffsetDateTime::from_unix_timestamp(end - 397 * 24 * 60 * 60).unwrap();
    params.not_after = time::OffsetDateTime::from_unix_timestamp(end).unwrap();
    let certificate = params.self_signed(&key).expect("certificate");
    let write = |name: &str, contents: String| {
        let path = root.path().join(name);
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)
            .and_then(|mut file| file.write_all(contents.as_bytes()))
            .expect("identity file");
        path
    };
    let certificate_path = write("certificate.pem", certificate.pem());
    let key_path = write("key.pem", key.serialize_pem());
    let text = format!(
        "data_dir = {data:?}\nbind = '127.0.0.1:18443'\n[tls]\ncertificate_path = {certificate_path:?}\n\
         private_key_path = {key_path:?}\npublic_url = 'https://127.0.0.1:18443/'\n",
    );
    let (config, _) = HubConfig::from_exact_bytes(text.as_bytes()).expect("config");
    (root, config, end * 1_000)
}

fn status(config: &HubConfig) -> serde_json::Value {
    let store = tesatlas_hub::db::HubStore::open_read_only(&config.data_dir).expect("store");
    build_status_report(&store, config, current_epoch_ms().expect("clock")).expect("status")
}

fn tls_check(config: &HubConfig) -> tesatlas_hub::diagnostics::DoctorCheck {
    let store = tesatlas_hub::db::HubStore::open_read_only(&config.data_dir).expect("store");
    tesatlas_hub::diagnostics::inspect_hub(&store, config)
        .expect("doctor")
        .checks
        .into_iter()
        .find(|check| check.name == "tlsIdentity")
        .expect("tlsIdentity")
}

#[test]
fn status_shows_when_the_certificate_ends() {
    let (_root, config, end_ms) = hub_with_certificate_ending_in(200);
    assert_eq!(status(&config)["tlsCertificateExpiresAtMs"], end_ms);
    let mut without = config;
    without.tls = None;
    assert!(status(&without).get("tlsCertificateExpiresAtMs").is_none());
}

#[test]
fn the_doctor_warns_from_thirty_days_before_the_end_without_failing() {
    for (days, warning) in [(31, None), (29, Some("ends in 29 days")), (-1, Some("has ended"))] {
        let (_root, config, end_ms) = hub_with_certificate_ending_in(days);
        assert!(end_ms > current_epoch_ms().unwrap() - 2 * DAY_MS);
        let check = tls_check(&config);
        assert!(check.passed, "{days}: {}", check.detail);
        match warning {
            None => assert!(!check.detail.contains("certificateWarning"), "{days}: {}", check.detail),
            Some(words) => {
                assert!(check.detail.contains("certificateWarning"), "{days}: {}", check.detail);
                assert!(check.detail.contains(words), "{days}: {}", check.detail);
                // This Hub's certificate is not one `lan-tls` made.
                assert!(check.detail.contains("the way you made it"), "{days}: {}", check.detail);
                assert!(!check.detail.contains("--renew"), "{days}: {}", check.detail);
            }
        }
    }
}

/// On Linux the service holds the catalogue open, so the warning has to be in
/// the command that can still read it: `doctor` cannot.
#[test]
fn status_warns_while_a_service_holds_the_catalogue() {
    let (_root, config, _) = hub_with_certificate_ending_in(29);
    let holder = rusqlite::Connection::open(config.database_path()).expect("holder");
    holder
        .execute_batch(
            "PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0;
             INSERT INTO hub_metadata(key, value) VALUES ('certificate_test', 'held');",
        )
        .expect("committed write");
    assert!(tesatlas_hub::db::HubStore::open_immutable_read_only(&config.data_dir).is_err());
    let report = status(&config);
    let warning = report["tlsCertificateWarning"].as_str().expect("warning");
    assert!(warning.contains("ends in 29 days"), "{warning}");
    drop(holder);
    let (_root, distant, _) = hub_with_certificate_ending_in(200);
    assert!(status(&distant).get("tlsCertificateWarning").is_none());
}

#[test]
fn recording_check_names_an_ending_certificate_and_keeps_its_answer() {
    for (days, word) in [(200, None), (29, Some("ends_soon")), (-1, Some("ended"))] {
        let (root, config, _) = hub_with_certificate_ending_in(days);
        let tls = config.tls.as_ref().unwrap();
        let path = root.path().join("config.toml");
        fs::write(
            &path,
            format!(
                "data_dir = {:?}\nbind = '127.0.0.1:18443'\n[tls]\ncertificate_path = {:?}\n\
                 private_key_path = {:?}\npublic_url = 'https://127.0.0.1:18443/'\n",
                config.data_dir, tls.certificate_path, tls.private_key_path,
            ),
        )
        .expect("config");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).expect("private config");
        let mut stdout = Vec::new();
        assert_eq!(crate::answer_recording_check(&path, &mut stdout), 1);
        let line: serde_json::Value = serde_json::from_slice(&stdout).expect("JSON");
        assert_eq!(line["recording"], "failed", "{line}");
        assert_eq!(line["reasons"], serde_json::json!(["not_always_on", "collection_disabled"]), "{line}");
        assert_eq!(line.get("certificateWarning").and_then(|v| v.as_str()), word, "{line}");
    }
}

/// The packaged path: a recording Hub renews with `--identity-only`, which
/// writes no configuration. A second run without `--renew` checks what the
/// owner then put there, and the warning reads a real identity of the command.
#[test]
fn identity_only_renews_and_checks_a_recording_hub() {
    let root = tempfile::tempdir().expect("temporary Hub");
    fs::set_permissions(root.path(), fs::Permissions::from_mode(0o700)).expect("private root");
    let data = root.path().join("data");
    fs::create_dir(&data).expect("data folder");
    fs::set_permissions(&data, fs::Permissions::from_mode(0o700)).expect("private data");
    let path = root.path().join("config.toml");
    let text = format!(
        "data_dir = {data:?}\nbind = \"127.0.0.1:8080\"\n[collector]\ninterval_seconds = 300\n",
    );
    let save = |contents: &str| {
        fs::write(&path, contents).expect("config");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).expect("private config");
    };
    save(&text);
    let made = SystemTime::now() - Duration::from_secs(380 * 24 * 60 * 60);
    let run = |renew, now| {
        let request = HistoryLanRequest {
            ip: "10.20.0.5".parse().unwrap(),
            port: 9443,
            renew,
            identity_only: true,
        };
        setup_history_lan_tls_observed(&path, request, now, &mut || {}, Duration::from_secs(1), false)
    };
    let with_identity = |report: &HistoryLanTlsReport| {
        format!(
            "{}[tls]\ncertificate_path = {:?}\nprivate_key_path = {:?}\npublic_url = {:?}\n",
            text.replace("127.0.0.1:8080", &report.bind),
            report.certificate_path,
            report.private_key_path,
            report.public_url,
        )
    };
    let old = run(false, made).expect("old identity");
    assert_eq!(fs::read_to_string(&path).unwrap(), text);
    save(&with_identity(&old));
    let config = HubConfig::load(&path).expect("config");
    let now_ms = current_epoch_ms().expect("clock");
    let warning = tesatlas_hub::diagnostics::certificate_warning(&config, now_ms).expect("warning");
    if cfg!(target_os = "macos") {
        assert!(warning.contains("no renewal command"), "{warning}");
    } else {
        assert!(warning.contains("--listen-ip 10.20.0.5 --port 9443 --renew`"), "{warning}");
    }

    let before = fs::read(&path).expect("config");
    let new = run(true, SystemTime::now()).expect("renewed identity");
    assert_eq!(new.status, "renewed");
    assert!(!new.config_updated);
    assert_ne!(new.tls_pin, old.tls_pin);
    assert_eq!(fs::read(&path).expect("config"), before);
    assert!(std::path::Path::new(&old.certificate_path).exists());
    save(&with_identity(&new));
    let checked = run(false, SystemTime::now()).expect("check");
    assert_eq!(checked.status, "existing");
    assert_eq!(checked.certificate_path, new.certificate_path);
}

/// What `configuration.md` says of the Mac's `--host` form: running it again
/// keeps the certificate, and only a configuration without `[tls]` gets another.
#[test]
fn a_host_identity_is_replaced_only_without_its_tls_table() {
    let root = tempfile::tempdir().expect("temporary Hub");
    fs::set_permissions(root.path(), fs::Permissions::from_mode(0o700)).expect("private root");
    let data = root.path().join("data");
    fs::create_dir(&data).expect("data folder");
    fs::set_permissions(&data, fs::Permissions::from_mode(0o700)).expect("private data");
    let path = root.path().join("config.toml");
    let text = format!("data_dir = {data:?}\nbind = \"127.0.0.1:8080\"\n");
    fs::write(&path, &text).expect("config");
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).expect("private config");
    let run = || crate::setup_lan_tls(&path, "office-mac.local", SystemTime::now()).expect("lan-tls");
    assert_eq!(run().status, "created");
    let first = HubConfig::load(&path).expect("config").tls.expect("[tls]");
    assert_eq!(run().status, "existing");
    let warning_config = HubConfig::load(&path).expect("config");
    let end = tesatlas_hub::diagnostics::certificate_end_ms(&warning_config).expect("end");
    let warning = tesatlas_hub::diagnostics::certificate_warning(&warning_config, end - DAY_MS)
        .expect("warning");
    assert!(warning.contains("no renewal command"), "{warning}");
    fs::write(&path, &text).expect("without [tls], on loopback again");
    assert_eq!(run().status, "created");
    let second = HubConfig::load(&path).expect("config").tls.expect("[tls]");
    assert_ne!(first.certificate_path, second.certificate_path);
}
