// SPDX-License-Identifier: AGPL-3.0-only

use std::{
    fs,
    os::unix::fs::PermissionsExt as _,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use super::super::{
    HubConfig, LAN_TLS_VALIDITY_DAYS, lan_tls_certificate_params, setup_lan_tls,
    valid_lan_host,
};

const HOST: &str = "office-mac.local";

fn hub_fixture() -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf) {
    let root = tempfile::tempdir().expect("temporary Hub");
    fs::set_permissions(root.path(), fs::Permissions::from_mode(0o700)).expect("private root");
    let data = root.path().join("data");
    fs::create_dir(&data).expect("data folder");
    fs::set_permissions(&data, fs::Permissions::from_mode(0o700)).expect("private data");
    let config = root.path().join("config.toml");
    fs::write(
        &config,
        format!(
            "data_dir = {:?}\nbind = \"127.0.0.1:8080\"\n\n[collector]\ninterval_seconds = 60\n\n[geocoder]\nenabled = false\n",
            data.to_str().expect("UTF-8 path")
        ),
    )
    .expect("config");
    fs::set_permissions(&config, fs::Permissions::from_mode(0o600)).expect("private config");
    (root, config, data)
}

fn mode(path: &std::path::Path) -> u32 {
    fs::symlink_metadata(path).expect("metadata").permissions().mode() & 0o777
}

#[test]
fn lan_host_is_one_lowercase_bonjour_label() {
    for host in ["office-mac.local", "a.local", "mac2.local"] {
        assert!(valid_lan_host(host), "{host}");
    }
    for host in [
        "", ".local", "Office-Mac.local", "office mac.local", "office.mac.local",
        "-mac.local", "mac-.local", "office-mac", "office-mac.lan", "mac.local.",
        "192.168.1.10", "mac_1.local",
    ] {
        assert!(!valid_lan_host(host), "{host:?}");
    }
    assert!(!valid_lan_host(&format!("{}.local", "a".repeat(64))));
    assert!(valid_lan_host(&format!("{}.local", "a".repeat(63))));
}

#[test]
fn lan_identity_lives_397_days_for_the_named_host() {
    let now = UNIX_EPOCH + Duration::from_secs(1_800_000_000);
    let params = lan_tls_certificate_params(HOST, now).expect("parameters");
    assert_eq!(LAN_TLS_VALIDITY_DAYS, 397);
    assert_eq!(params.not_before.unix_timestamp(), 1_800_000_000);
    assert_eq!(
        params.not_after - params.not_before,
        time::Duration::days(397)
    );
    assert_eq!(params.subject_alt_names.len(), 1);
    assert!(matches!(params.is_ca, rcgen::IsCa::ExplicitNoCa));
}

fn identity_files(directory: &std::path::Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(directory)
        .expect("folder")
        .map(|entry| entry.expect("entry").file_name().into_string().expect("name"))
        .collect();
    names.sort();
    names
}

#[test]
fn lan_tls_creates_a_private_p256_identity_and_a_lan_listener() {
    let (_root, config_path, data) = hub_fixture();
    let report = setup_lan_tls(&config_path, HOST, SystemTime::now()).expect("set up");
    assert_eq!(report.status, "created");
    assert_eq!(report.public_url, "https://office-mac.local:8443/");
    assert_eq!(report.bind, "0.0.0.0:8443");
    assert!(report.certificate_expires_at_ms.is_some());
    let text = serde_json::to_string(&report).expect("report JSON");
    assert!(!text.contains("PRIVATE"));

    let directory = data.join("tls");
    assert_eq!(mode(&directory), 0o700);
    let config = HubConfig::load(&config_path).expect("new config loads");
    assert_eq!(config.bind.to_string(), "0.0.0.0:8443");
    let tls = config.tls.as_ref().expect("[tls]");
    let certificate = tls.certificate_path.clone();
    let private_key = tls.private_key_path.clone();
    assert_eq!(certificate.parent(), Some(directory.as_path()));
    assert_eq!(private_key.parent(), Some(directory.as_path()));
    // Exactly the run's two files remain: the pending marker is retired.
    let names = identity_files(&directory);
    assert_eq!(names.len(), 2, "{names:?}");
    assert!(names.iter().all(|name| name.starts_with("lan-tls-") && name.ends_with(".pem")));
    assert_eq!(mode(&certificate), 0o600);
    assert_eq!(mode(&private_key), 0o600);
    let key_pem = fs::read_to_string(&private_key).expect("key");
    let key = rcgen::KeyPair::from_pem(&key_pem).expect("PEM key");
    assert_eq!(key.algorithm(), &rcgen::PKCS_ECDSA_P256_SHA256);
    assert_eq!(tls.public_url, "https://office-mac.local:8443/");
    tesatlas_hub::server::validate_tls_identity(tls).expect("Serve admits the identity");
    assert_eq!(config.collector.interval_seconds, 60, "other settings are kept");
    assert_eq!(mode(&config_path), 0o600);

    // A second run finds [tls] and writes nothing.
    let before = fs::read(&config_path).expect("config bytes");
    let key_before = fs::read(&private_key).expect("key bytes");
    let again = setup_lan_tls(&config_path, HOST, SystemTime::now()).expect("existing");
    assert_eq!(again.status, "existing");
    assert_eq!(again.public_url, "https://office-mac.local:8443/");
    assert_eq!(fs::read(&config_path).expect("config bytes"), before);
    assert_eq!(fs::read(&private_key).expect("key bytes"), key_before);
}

#[test]
fn lan_tls_refusals_leave_the_configuration_and_folder_unchanged() {
    let (_root, config_path, data) = hub_fixture();
    let before = fs::read(&config_path).expect("config bytes");

    let error = setup_lan_tls(&config_path, "Office-Mac.local", SystemTime::now())
        .expect_err("uppercase host refused");
    assert!(error.to_string().contains(".local"));
    assert_eq!(fs::read(&config_path).expect("config bytes"), before);
    assert!(!data.join("tls").exists());

    // A folder open to others is refused before anything is generated.
    let directory = data.join("tls");
    fs::create_dir(&directory).expect("tls folder");
    fs::set_permissions(&directory, fs::Permissions::from_mode(0o755)).expect("open folder");
    setup_lan_tls(&config_path, HOST, SystemTime::now()).expect_err("open folder refused");
    assert_eq!(fs::read(&config_path).expect("config bytes"), before);
    assert!(fs::read_dir(&directory).expect("folder").next().is_none());

    // A link in place of the configuration is not followed.
    fs::set_permissions(&directory, fs::Permissions::from_mode(0o700)).expect("private");
    let link = config_path.with_file_name("linked.toml");
    std::os::unix::fs::symlink(&config_path, &link).expect("link");
    setup_lan_tls(&link, HOST, SystemTime::now()).expect_err("linked config refused");
    assert!(fs::read_dir(&directory).expect("folder").next().is_none());
}

#[test]
fn lan_tls_refuses_a_configuration_serve_would_refuse() {
    let (_root, config_path, data) = hub_fixture();
    let before = fs::read(&config_path).expect("config bytes");
    // Group-writable: Serve refuses it, so lan-tls never rewrites it as 0600.
    fs::set_permissions(&config_path, fs::Permissions::from_mode(0o620)).expect("open config");
    let error = setup_lan_tls(&config_path, HOST, SystemTime::now())
        .expect_err("group-writable config refused");
    assert!(error.to_string().contains("private file"), "{error}");
    assert_eq!(fs::read(&config_path).expect("config bytes"), before);
    assert_eq!(mode(&config_path), 0o620);
    assert!(!data.join("tls").exists());

    // A FIFO at the configuration path is refused without blocking on open.
    let fifo = config_path.with_file_name("fifo.toml");
    let made = std::process::Command::new("/usr/bin/mkfifo")
        .arg("-m")
        .arg("600")
        .arg(&fifo)
        .status()
        .expect("mkfifo");
    assert!(made.success());
    setup_lan_tls(&fifo, HOST, SystemTime::now()).expect_err("FIFO refused");
    assert!(!data.join("tls").exists());
}

#[test]
fn lan_tls_never_overwrites_a_concurrent_configuration_change() {
    let (_root, config_path, data) = hub_fixture();
    let edited = format!(
        "{}\n[backup]\nenabled = false\n",
        fs::read_to_string(&config_path).expect("config")
    );
    let error = super::super::setup_lan_tls_observed(
        &config_path,
        HOST,
        SystemTime::now(),
        &mut || {
            // Another writer replaces the file while the identity is prepared.
            let other = config_path.with_file_name("other.toml");
            fs::write(&other, &edited).expect("other");
            fs::set_permissions(&other, fs::Permissions::from_mode(0o600)).expect("private");
            fs::rename(&other, &config_path).expect("replace");
        },
        Duration::from_secs(30),
    )
    .expect_err("conflict reported");
    assert!(error.to_string().contains("changed"), "{error}");
    assert_eq!(fs::read_to_string(&config_path).expect("config"), edited);
    // The run removed its own identity files and marker.
    assert!(identity_files(&data.join("tls")).is_empty());
    let folder = identity_files(config_path.parent().expect("folder"));
    assert!(folder.iter().all(|name| !name.ends_with(".tmp")), "{folder:?}");
}

#[test]
fn lan_tls_overlapping_setups_end_with_a_valid_referenced_identity() {
    use std::sync::mpsc;
    let (_root, config_path, data) = hub_fixture();
    let (reached_tx, reached_rx) = mpsc::channel::<()>();
    let (release_tx, release_rx) = mpsc::channel::<()>();
    let setup = |host: &'static str, mut hold: Box<dyn FnMut() + Send>| {
        let path = config_path.clone();
        std::thread::spawn(move || {
            super::super::setup_lan_tls_observed(&path, host, SystemTime::now(), &mut *hold, Duration::from_secs(30))
                .map_err(|error| error.to_string())
        })
    };
    // The first setup is held after its identity and staged configuration are validated.
    let first = setup(HOST, Box::new(move || {
        reached_tx.send(()).expect("reached");
        release_rx.recv().expect("released");
    }));
    reached_rx.recv_timeout(Duration::from_secs(30)).expect("first setup held");
    let second = setup("other-mac.local", Box::new(|| {}));
    // The second neither reaps the held run's marker, key and certificate nor publishes.
    std::thread::sleep(Duration::from_millis(400));
    assert!(!second.is_finished(), "the second setup waits for the writer lock");
    assert_eq!(identity_files(&data.join("tls")).len(), 3);
    release_tx.send(()).expect("release");
    let first = first.join().expect("first thread").expect("first setup");
    let second = second.join().expect("second thread").expect("second setup");
    assert_eq!((first.status, second.status), ("created", "existing"));
    assert_eq!(second.public_url, first.public_url);
    let tls = HubConfig::load(&config_path).expect("config").tls.expect("tls");
    super::super::server::validate_tls_identity(&tls).expect("a valid referenced key and certificate pair");
    assert_eq!(identity_files(&data.join("tls")).len(), 2, "only the published key and certificate");

    // A setup that cannot take the lock in time changes nothing.
    let held = super::super::lock_config_writer(&config_path, Duration::ZERO).expect("lock");
    let before = fs::read(&config_path).expect("config");
    let error = super::super::setup_lan_tls_observed(&config_path, HOST, SystemTime::now(), &mut || {}, Duration::from_millis(200))
        .expect_err("refused while held");
    assert!(error.to_string().contains("still running"), "{error}");
    assert_eq!(fs::read(&config_path).expect("config"), before);
    drop(held);
}

#[test]
fn lan_tls_settles_an_interrupted_run_and_never_adopts_a_stray_file() {
    let (_root, config_path, data) = hub_fixture();
    let directory = data.join("tls");
    fs::create_dir(&directory).expect("tls folder");
    fs::set_permissions(&directory, fs::Permissions::from_mode(0o700)).expect("private");
    // A run lost before its configuration was published: marker, key, partial certificate.
    let lost = "0123456789abcdef0123456789abcdef";
    fs::write(directory.join(format!("lan-tls-{lost}.pending")), "").expect("marker");
    fs::write(directory.join(format!("lan-tls-{lost}-private-key.pem")), "lost key").expect("key");
    fs::write(directory.join(format!("lan-tls-{lost}-certificate.pem")), "par").expect("cert");
    // A file no run of ours claimed.
    fs::write(directory.join("private-key.pem"), "stray").expect("stray");

    let report = setup_lan_tls(&config_path, HOST, SystemTime::now()).expect("retry works");
    assert_eq!(report.status, "created");
    let names = identity_files(&directory);
    assert!(!names.iter().any(|name| name.contains(lost)), "{names:?}");
    assert!(!names.iter().any(|name| name.ends_with(".pending")), "{names:?}");
    assert_eq!(fs::read_to_string(directory.join("private-key.pem")).expect("stray"), "stray");
    let config = HubConfig::load(&config_path).expect("config");
    let tls = config.tls.expect("[tls]");
    assert_ne!(tls.private_key_path, directory.join("private-key.pem"));

    // A run lost after its configuration was published keeps its files; only the
    // marker goes.
    let published = tls
        .private_key_path
        .file_name()
        .and_then(|name| name.to_str())
        .and_then(|name| name.strip_prefix("lan-tls-"))
        .and_then(|name| name.strip_suffix("-private-key.pem"))
        .expect("run id")
        .to_owned();
    fs::write(directory.join(format!("lan-tls-{published}.pending")), "").expect("marker");
    let again = setup_lan_tls(&config_path, HOST, SystemTime::now()).expect("existing");
    assert_eq!(again.status, "existing");
    assert!(tls.private_key_path.exists());
    assert!(tls.certificate_path.exists());
    assert!(!directory.join(format!("lan-tls-{published}.pending")).exists());
}

#[test]
fn serving_answer_names_only_this_process_and_configuration() {
    use super::super::{serving_answer, ServingAnswer};
    let digest = "a".repeat(64);
    let ready = br#"{"status":"ready"}"#;
    let idle = br#"{"status":"not_ready","reason":"collector_absent"}"#;
    assert_eq!(
        serving_answer(200, Some("42"), Some(&digest), ready, 42, &digest),
        Some(ServingAnswer::Serving("ready"))
    );
    // Between windows the Hub still serves.
    assert_eq!(
        serving_answer(503, Some("42"), Some(&digest), idle, 42, &digest),
        Some(ServingAnswer::Serving("between_windows"))
    );
    // Another process, another configuration or no headers is not this Hub serving.
    assert_eq!(serving_answer(200, Some("43"), Some(&digest), ready, 42, &digest), None);
    assert_eq!(serving_answer(200, Some("42"), Some(&"b".repeat(64)), ready, 42, &digest), None);
    assert_eq!(serving_answer(200, None, None, ready, 42, &digest), None);
    assert_eq!(serving_answer(500, Some("42"), Some(&digest), ready, 42, &digest), None);
    assert_eq!(serving_answer(200, Some("42"), Some(&digest), idle, 42, &digest), None);
    assert_eq!(serving_answer(200, Some("42"), Some(&digest), b"not json", 42, &digest), None);
}

#[test]
fn serving_answer_refuses_every_readiness_failure_but_a_closed_window() {
    use super::super::{serving_answer, ServingAnswer};
    let digest = "a".repeat(64);
    let answer = |status, body: &str| serving_answer(status, Some("42"), Some(&digest), body.as_bytes(), 42, &digest);
    for reason in ["credential_store_error", "catalogue_unavailable", "lifecycle_quarantined",
                   "published_content_unservable", "collector_stale", "collector_auth_terminal"] {
        let body = format!(r#"{{"status":"not_ready","reason":"{reason}"}}"#);
        assert_eq!(answer(503, &body), Some(ServingAnswer::Refused(reason.to_owned())), "{reason}");
    }
    // No reason, or one that is not a redacted code, is still a refusal.
    for body in [r#"{"status":"not_ready"}"#, r#"{"status":"not_ready","reason":"/private/path"}"#] {
        assert_eq!(answer(503, body), Some(ServingAnswer::Refused("unknown".to_owned())), "{body}");
    }
    assert_eq!(answer(200, r#"{"status":"ready","reason":"collector_absent"}"#), None);
}

#[test]
fn serving_check_waits_between_one_and_300_seconds() {
    let parse = |wait: &str| {
        super::super::Cli::try_parse_from(["tesatlas-hub", "serving-check", "--wait-seconds", wait])
    };
    for wait in ["1", "45", "300"] {
        let cli = parse(wait).expect("accepted wait");
        assert!(matches!(
            cli.command,
            super::super::Command::ServingCheck { wait_seconds } if wait_seconds.to_string() == wait
        ));
    }
    for wait in ["0", "301", "-1"] {
        assert!(parse(wait).is_err(), "{wait}");
    }
    let default = super::super::Cli::try_parse_from(["tesatlas-hub", "serving-check"]).expect("default");
    assert!(matches!(default.command, super::super::Command::ServingCheck { wait_seconds: 30 }));
}

#[test]
fn launchctl_pid_is_read_only_from_a_running_job() {
    use super::super::launchctl_running_pid;
    assert_eq!(launchctl_running_pid("\tstate = running\n\tpid = 812\n"), Some(812));
    assert_eq!(launchctl_running_pid("\tstate = waiting\n\tpid = 812\n"), None);
    assert_eq!(launchctl_running_pid("\tstate = running\n"), None);
    assert_eq!(launchctl_running_pid("\tstate = running\n\tpid = 0\n"), None);
}
