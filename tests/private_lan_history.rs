// SPDX-License-Identifier: AGPL-3.0-only

//! Linux: the history-only Hub serves its JSON read API and pairing on one
//! exact private LAN address (Linux-first gap 1). The real binary provisions its
//! IP-named TLS identity (`lan-tls --listen-ip`), serves inside an unprivileged
//! network namespace whose dummy interface holds the address, and a client that
//! pins the leaf as the phone does claims an invitation made by `control pair`.
//! The refusals run the same binary against each listener it must refuse.
//!
//! The namespace test re-executes itself under `unshare -Urn`. Where
//! unprivileged user namespaces are unavailable it fails: the test harness
//! counts an early return as a pass and hides its output. Setting
//! `TESATLAS_HUB_ALLOW_SKIPPED_TESTS` accepts a run without it.

#![cfg(target_os = "linux")]

use std::{
    fs,
    os::unix::fs::PermissionsExt as _,
    path::{Path, PathBuf},
    process::{Child, Command, Output, Stdio},
    sync::Arc,
    time::Duration,
};

use rustls::{
    DigitallySignedStruct, SignatureScheme,
    client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
    crypto::CryptoProvider,
    pki_types::{CertificateDer, ServerName, UnixTime},
};
use sha2::{Digest, Sha256};

/// A `[tls]` table for a test configuration: certificate, key, public URL.
type TlsTable<'a> = Option<(&'a Path, &'a Path, &'a str)>;

const INNER: &str = "TESATLAS_HUB_PRIVATE_LAN_INNER";
const ALLOW_SKIPPED: &str = "TESATLAS_HUB_ALLOW_SKIPPED_TESTS";
const LAN_IP: &str = "10.77.0.2";
const LAN_PORT: u16 = 8443;

/// True inside the namespace (run the body). Outside, re-runs this one test
/// under `unshare -Urn` and returns false.
fn inside_namespace(test: &str) -> bool {
    if std::env::var_os(INNER).is_some() {
        return true;
    }
    let usable = Command::new("unshare")
        .args(["-Urn", "true"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success());
    if !usable {
        assert!(
            std::env::var_os(ALLOW_SKIPPED).is_some(),
            "{test} needs unprivileged network namespaces; allow them, or set {ALLOW_SKIPPED} to go without it"
        );
        eprintln!("skipped {test}: unprivileged network namespaces are unavailable");
        return false;
    }
    let status = Command::new("unshare")
        .arg("-Urn")
        .arg(std::env::current_exe().expect("test executable"))
        .args([test, "--exact", "--nocapture", "--test-threads=1"])
        .env(INNER, "1")
        .status()
        .expect("unshare");
    assert!(status.success(), "{test} failed inside its network namespace: {status}");
    false
}

fn run(program: &str, args: &[&str]) {
    let output = Command::new(program).args(args).output().unwrap_or_else(|error| panic!("{program}: {error}"));
    assert!(output.status.success(), "{program} {args:?}: {}", String::from_utf8_lossy(&output.stderr));
}

/// Loopback up and `LAN_IP/24` on a dummy interface (on loopback when the
/// dummy driver is unavailable).
fn network_up() {
    run("ip", &["link", "set", "lo", "up"]);
    let dummy = Command::new("ip")
        .args(["link", "add", "lan0", "type", "dummy"])
        .status()
        .is_ok_and(|status| status.success());
    let device = if dummy { "lan0" } else { "lo" };
    run("ip", &["addr", "add", &format!("{LAN_IP}/24"), "dev", device]);
    run("ip", &["link", "set", device, "up"]);
}

/// The listening TCP sockets, as `ss -ltnH` names their local addresses.
fn listening_sockets() -> Vec<String> {
    let output = Command::new("ss").args(["-ltnH"]).output().expect("ss");
    assert!(output.status.success());
    let mut sockets: Vec<String> = String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| line.split_whitespace().nth(3).map(str::to_owned))
        .collect();
    sockets.sort();
    sockets
}

/// A short private root, so the operator socket stays under the Unix path limit.
fn hub_root() -> tempfile::TempDir {
    let base = std::env::temp_dir();
    let base = if base.as_os_str().len() + 40 <= 100 { base } else { PathBuf::from("/tmp") };
    let root = tempfile::tempdir_in(base).expect("root");
    fs::set_permissions(root.path(), fs::Permissions::from_mode(0o700)).expect("private root");
    root
}

struct Hub {
    root: tempfile::TempDir,
    config: PathBuf,
}

impl Hub {
    fn new(bind: &str, tls: TlsTable<'_>) -> Self {
        let root = hub_root();
        let data = root.path().join("hub");
        fs::create_dir(&data).expect("data");
        fs::set_permissions(&data, fs::Permissions::from_mode(0o700)).expect("private data");
        let config = root.path().join("config.toml");
        let hub = Self { root, config };
        hub.write_config(bind, tls);
        hub
    }

    fn write_config(&self, bind: &str, tls: TlsTable<'_>) {
        let mut text = format!(
            "data_dir = {:?}\nbind = {bind:?}\n\
             [collector]\ninterval_seconds = 0\n[collector.legacy_auth]\nenabled = false\n\
             [terrain]\nenabled = false\n[geocoder]\nenabled = false\n\
             [import_source]\nmode = \"history-only\"\n",
            self.root.path().join("hub").to_str().expect("UTF-8"),
        );
        if let Some((certificate, key, url)) = tls {
            text.push_str(&format!(
                "[tls]\ncertificate_path = {:?}\nprivate_key_path = {:?}\npublic_url = {url:?}\n",
                certificate.to_str().expect("UTF-8"),
                key.to_str().expect("UTF-8"),
            ));
        }
        fs::write(&self.config, text).expect("config");
        fs::set_permissions(&self.config, fs::Permissions::from_mode(0o600)).expect("private config");
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_tesatlas-hub"));
        command
            .env_clear()
            .env("HOME", self.root.path())
            .env("TMPDIR", self.root.path())
            .arg("--config")
            .arg(&self.config)
            .args(args)
            .stdin(Stdio::null());
        command
    }

    fn output(&self, args: &[&str]) -> Output {
        self.command(args).output().expect("hub command")
    }

    fn json(&self, args: &[&str]) -> serde_json::Value {
        let output = self.output(args);
        assert!(
            output.status.success(),
            "{args:?}: {}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice(&output.stdout).unwrap_or_else(|error| {
            panic!("{args:?}: {error}: {}", String::from_utf8_lossy(&output.stdout))
        })
    }

    fn serve(&self) -> Served {
        let log_path = self.root.path().join("serve.log");
        let log = fs::File::create(&log_path).expect("log");
        let child = self
            .command(&["serve"])
            .stdout(Stdio::from(log.try_clone().expect("log")))
            .stderr(Stdio::from(log))
            .spawn()
            .expect("serve");
        Served { child, log_path }
    }
}

#[test]
fn history_only_migration_refuses_an_active_always_on_era() {
    use tesatlas_hub::db::{HubStore, always_on_era_start, always_on_recorder_since, begin_always_on_era};

    let hub = Hub::new("127.0.0.1:8080", None);
    let data = hub.root.path().join("hub");
    HubStore::initialize(&data).expect("catalogue");
    let catalogue = rusqlite::Connection::open(data.join("hub.sqlite")).expect("catalogue");
    let since = 1_800_000_000_000;
    assert_eq!(begin_always_on_era(&catalogue, since).expect("start era"), Some(since));
    let password = hub.root.path().join("missing-password");

    let output = hub.output(&[
        "migrate",
        "--history-only",
        "--online-snapshot",
        "--accept-schema-evidence",
        "--source",
        "postgresql://reader@127.0.0.1:1/history",
        "--car-id",
        "1",
        "--postgres-password-file",
        password.to_str().expect("UTF-8"),
    ]);
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("this Hub records the car itself"), "{stderr}");
    assert!(stderr.contains("hand back first"), "{stderr}");
    assert_eq!(always_on_recorder_since(&catalogue).expect("recorder"), Some(since));
    assert_eq!(always_on_era_start(&catalogue).expect("era start"), Some(since));
    assert!(!data.join("imports").exists(), "migration did not stage anything");
}

#[tokio::test]
async fn history_only_serve_hands_back_before_the_first_refresh() {
    use tesatlas_hub::{
        db::{HubStore, always_on_era_start, always_on_recorder_since, begin_always_on_era},
        legacy_owner_credentials::load_or_create_cursor_key,
        runtime::history_refresh::{HistoryRefreshOutcome, HistoryRefreshSource},
    };

    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("reserve port");
    let address = listener.local_addr().expect("address");
    let hub = Hub::new(&address.to_string(), None);
    let data = hub.root.path().join("hub");
    let store = HubStore::initialize(&data).expect("catalogue");
    load_or_create_cursor_key(&data).expect("cursor key");
    let password = hub.root.path().join("password");
    fs::write(&password, "synthetic-password\n").expect("password");
    fs::set_permissions(&password, fs::Permissions::from_mode(0o600)).expect("private password");
    store
        .record_history_refresh_source(
            Some(&HistoryRefreshSource {
                source_url: "postgresql://reader@127.0.0.1:1/history".to_owned(),
                source_key: "history".to_owned(),
                vehicle_id: uuid::Uuid::new_v4(),
                car_id: 1,
                password_file: password,
            }),
            1,
        )
        .expect("saved source");
    let catalogue = rusqlite::Connection::open(data.join("hub.sqlite")).expect("catalogue");
    let since = 1_700_000_000_000;
    assert_eq!(begin_always_on_era(&catalogue, since).expect("start era"), Some(since));
    assert_eq!(always_on_recorder_since(&catalogue).expect("recorder"), Some(since));

    drop(listener);
    let mut served = hub.serve();
    tesatlas_hub::crypto::install_default_provider();
    let client = reqwest::Client::builder().no_proxy().build().expect("client");
    served.wait_healthy(&client, &format!("http://{address}")).await;
    let outcome = tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let state = store.history_refresh_state().expect("refresh state").expect("saved state");
            if state.outcome != HistoryRefreshOutcome::Current {
                break state.outcome;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("first refresh did not run: {}", served.log()));
    // The closed source port is reached only after the recorder guard clears.
    assert_eq!(outcome, HistoryRefreshOutcome::SourceUnavailable, "{}", served.log());
    served.stop().await;
    assert_eq!(always_on_recorder_since(&catalogue).expect("recorder"), None);
    assert_eq!(always_on_era_start(&catalogue).expect("era start"), Some(since));
    assert!(!data.join("window").exists(), "history-only starts no window authority");
}

struct Served {
    child: Child,
    log_path: PathBuf,
}

impl Served {
    fn log(&self) -> String {
        fs::read_to_string(&self.log_path).unwrap_or_default()
    }

    async fn wait_healthy(&mut self, client: &reqwest::Client, base: &str) {
        for _ in 0..200 {
            if let Some(status) = self.child.try_wait().expect("status") {
                panic!("serve exited {status}: {}", self.log());
            }
            if client
                .get(format!("{base}/healthz"))
                .timeout(Duration::from_millis(250))
                .send()
                .await
                .is_ok_and(|reply| reply.status().is_success())
            {
                return;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("serve never became healthy: {}", self.log());
    }

    async fn stop(mut self) {
        let pid = rustix::process::Pid::from_raw(self.child.id() as i32).expect("pid");
        rustix::process::kill_process(pid, rustix::process::Signal::TERM).expect("SIGTERM");
        for _ in 0..200 {
            if let Some(status) = self.child.try_wait().expect("status") {
                assert!(status.success(), "serve stopped with {status}: {}", self.log());
                return;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("serve did not stop: {}", self.log());
    }
}

impl Drop for Served {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// The phone's check: the leaf's SHA-256 must equal the pin from the pairing
/// link, and the leaf must name the address connected to.
#[derive(Debug)]
struct LeafPin {
    pin: String,
    provider: Arc<CryptoProvider>,
}

impl ServerCertVerifier for LeafPin {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        if hex::encode(Sha256::digest(end_entity.as_ref())) != self.pin {
            return Err(rustls::Error::General("leaf pin mismatch".to_owned()));
        }
        let parsed = rustls::server::ParsedCertificate::try_from(end_entity)?;
        rustls::client::verify_server_name(&parsed, server_name)?;
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(message, cert, dss, &self.provider.signature_verification_algorithms)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(message, cert, dss, &self.provider.signature_verification_algorithms)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider.signature_verification_algorithms.supported_schemes()
    }
}

fn pinned_client(pin: &str) -> reqwest::Client {
    tesatlas_hub::crypto::install_default_provider();
    let provider = CryptoProvider::get_default().expect("provider").clone();
    let config = rustls::ClientConfig::builder_with_provider(Arc::clone(&provider))
        .with_safe_default_protocol_versions()
        .expect("protocol versions")
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(LeafPin { pin: pin.to_owned(), provider }))
        .with_no_client_auth();
    reqwest::Client::builder()
        .no_proxy()
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(10))
        .tls_backend_preconfigured(config)
        .build()
        .expect("client")
}

async fn json(response: reqwest::Response) -> serde_json::Value {
    let bytes = response.bytes().await.expect("body");
    serde_json::from_slice(&bytes).unwrap_or_else(|error| panic!("{error}: {}", String::from_utf8_lossy(&bytes)))
}

#[test]
fn private_lan_listener_pairs_and_serves_only_its_address() {
    if !inside_namespace("private_lan_listener_pairs_and_serves_only_its_address") {
        return;
    }
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime")
        .block_on(private_lan_journey());
}

async fn private_lan_journey() {
    network_up();
    let hub = Hub::new("127.0.0.1:8080", None);

    // Provision the identity for the one address; a rerun reuses it.
    let created = hub.json(&["lan-tls", "--listen-ip", LAN_IP]);
    assert_eq!(created["status"], "created", "{created}");
    assert_eq!(created["bind"], format!("{LAN_IP}:{LAN_PORT}"));
    let endpoint = format!("https://{LAN_IP}:{LAN_PORT}/");
    assert_eq!(created["publicUrl"], endpoint.as_str());
    let pin = created["tlsPin"].as_str().expect("pin").to_owned();
    assert_eq!(pin.len(), 64);
    let again = hub.json(&["lan-tls", "--listen-ip", LAN_IP]);
    assert_eq!(again["status"], "existing");
    assert_eq!(again["tlsPin"], pin.as_str());
    let key_path = PathBuf::from(created["privateKeyPath"].as_str().expect("key path"));
    assert_eq!(fs::metadata(&key_path).expect("key").permissions().mode() & 0o777, 0o600);
    assert_eq!(fs::metadata(key_path.parent().expect("tls")).expect("tls").permissions().mode() & 0o777, 0o700);

    let base = format!("https://{LAN_IP}:{LAN_PORT}");
    let client = pinned_client(&pin);
    let mut served = hub.serve();
    served.wait_healthy(&client, &base).await;
    eprintln!("receipt: ss -ltnH -> {:?}", listening_sockets());
    assert_eq!(listening_sockets(), [format!("{LAN_IP}:{LAN_PORT}")], "{}", served.log());
    for loopback in ["127.0.0.1:8080", "127.0.0.1:8443"] {
        assert!(std::net::TcpStream::connect(loopback).is_err(), "{loopback} answers");
    }

    // Public endpoints answer over the pinned TLS; history needs a bearer.
    let ready = client.get(format!("{base}/readyz")).send().await.expect("readyz");
    assert_eq!(ready.status(), reqwest::StatusCode::OK);
    let discovery = json(client.get(format!("{base}/.well-known/teslatlas-hub")).send().await.expect("discovery")).await;
    assert_eq!(discovery["profile"], "hub-http-v1@1.3.0");
    let anonymous = client.get(format!("{base}/v1/vehicles")).send().await.expect("anonymous");
    assert_eq!(anonymous.status(), reqwest::StatusCode::UNAUTHORIZED);
    // Plain HTTP to the listener is never served.
    let plain = reqwest::Client::builder().no_proxy().timeout(Duration::from_secs(5)).build().expect("plain");
    let plain_reply = plain.get(format!("http://{LAN_IP}:{LAN_PORT}/v1/vehicles")).send().await;
    assert!(plain_reply.is_err() || !plain_reply.expect("reply").status().is_success());

    // Invitation while serving, as the owner makes it.
    let invitation = hub.json(&["control", "pair", "--json", "--label", "netns phone"]);
    assert_eq!(invitation["endpoint"], endpoint.as_str());
    assert_eq!(invitation["tlsPin"], pin.as_str());
    let uri = invitation["pairingUri"].as_str().expect("uri");
    assert!(uri.starts_with("teslatlas-hub://pair?endpoint=https%3A%2F%2F10.77.0.2%3A8443%2F&pairing_id="), "{uri}");
    let query: std::collections::HashMap<String, String> =
        url::Url::parse(uri).expect("uri").query_pairs().into_owned().collect();
    assert_eq!(query["tls_pin"], pin);
    let claim_url = format!("{}v1/pairings/{}/claim", query["endpoint"], query["pairing_id"]);
    let body = serde_json::json!({ "secret": query["secret"], "device_name": "netns phone" });

    // A wrong pin never reaches the claim.
    let mut wrong = pin.clone().into_bytes();
    wrong[0] = if wrong[0] == b'0' { b'1' } else { b'0' };
    let wrong_client = pinned_client(std::str::from_utf8(&wrong).expect("hex"));
    assert!(wrong_client.post(&claim_url).json(&body).send().await.is_err(), "wrong pin was accepted");
    assert!(wrong_client.get(format!("{base}/healthz")).send().await.is_err());

    let claim = client.post(&claim_url).json(&body).send().await.expect("claim");
    assert_eq!(claim.status(), reqwest::StatusCode::OK);
    let claim = json(claim).await;
    let token = claim["access_token"].as_str().expect("bearer").to_owned();
    let device_id = claim["device_id"].as_str().expect("device").to_owned();
    // Single use: the same secret is refused the second time.
    let replay = client.post(&claim_url).json(&body).send().await.expect("replay");
    assert!(!replay.status().is_success());

    let vehicles = client.get(format!("{base}/v1/vehicles")).bearer_auth(&token).send().await.expect("vehicles");
    assert_eq!(vehicles.status(), reqwest::StatusCode::OK);
    let vehicles = json(vehicles).await;
    eprintln!("receipt: GET /v1/vehicles with bearer -> 200 {vehicles}");
    let forged = client.get(format!("{base}/v1/vehicles")).bearer_auth("0".repeat(64)).send().await.expect("forged");
    assert_eq!(forged.status(), reqwest::StatusCode::UNAUTHORIZED);

    // Revoke through the owner's verb: the bearer stops working at once.
    let devices = hub.output(&["control", "paired-devices"]);
    assert!(devices.status.success());
    assert!(String::from_utf8_lossy(&devices.stdout).contains(&device_id));
    let revoked = hub.json(&["control", "revoke-device", &device_id]);
    assert_eq!(revoked["status"], "revoked");
    let after = client.get(format!("{base}/v1/vehicles")).bearer_auth(&token).send().await.expect("after revoke");
    assert_eq!(after.status(), reqwest::StatusCode::UNAUTHORIZED);
    served.stop().await;

    // A restart serves the same identity: the pinned client still connects.
    let mut restarted = hub.serve();
    restarted.wait_healthy(&client, &base).await;
    assert_eq!(listening_sockets(), [format!("{LAN_IP}:{LAN_PORT}")]);
    restarted.stop().await;
    assert!(listening_sockets().is_empty());
}

/// Each listener a history-only Hub must refuse, refused by `serve` with its
/// named reason before any socket opens.
#[test]
fn history_only_serve_refuses_every_other_listener() {
    let identity = Hub::new("127.0.0.1:8080", None);
    let made = identity.json(&["lan-tls", "--listen-ip", "10.77.0.3", "--identity-only"]);
    let certificate = PathBuf::from(made["certificatePath"].as_str().expect("certificate"));
    let key = PathBuf::from(made["privateKeyPath"].as_str().expect("key"));
    let tls = |url: &'static str| Some((certificate.as_path(), key.as_path(), url));

    let cases: Vec<(&str, TlsTable<'_>, &str)> = vec![
        ("0.0.0.0:8443", tls("https://10.77.0.3:8443/"), "wildcard"),
        ("[::]:8443", tls("https://10.77.0.3:8443/"), "wildcard"),
        ("[fd00::3]:8443", tls("https://[fd00::3]:8443/"), "IPv6 on loopback only"),
        ("8.8.8.8:8443", tls("https://8.8.8.8:8443/"), "private IPv4"),
        ("100.64.0.3:8443", tls("https://100.64.0.3:8443/"), "private IPv4"),
        ("169.254.0.3:8443", tls("https://169.254.0.3:8443/"), "private IPv4"),
        ("10.77.0.3:8443", None, "requires configured TLS"),
        ("10.77.0.3:8443", tls("http://10.77.0.3:8443/"), "public_url"),
        ("10.77.0.3:8443", tls("https://10.77.0.4:8443/"), "public_url"),
        ("10.77.0.3:8443", tls("https://10.77.0.3:9443/"), "public_url"),
        // Valid listener rules, but the leaf names 10.77.0.3, not this address.
        ("10.77.0.4:8443", tls("https://10.77.0.4:8443/"), "does not name 10.77.0.4"),
    ];
    for (bind, tls, reason) in cases {
        identity.write_config(bind, tls);
        let output = identity.output(&["serve"]);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(!output.status.success(), "{bind} {tls:?} was served");
        assert!(stderr.contains(reason), "{bind} {tls:?}: {stderr}");
        eprintln!("receipt: serve with bind {bind} refused: {}", stderr.trim());
    }
    // The provisioning verb refuses the same addresses.
    identity.write_config("127.0.0.1:8080", None);
    for ip in ["8.8.8.8", "100.64.0.3", "169.254.0.3", "0.0.0.0"] {
        let output = identity.output(&["lan-tls", "--listen-ip", ip]);
        assert!(!output.status.success(), "{ip}");
        assert!(String::from_utf8_lossy(&output.stderr).contains("private IPv4"), "{ip}");
    }
    // Loopback stays the default and is served.
    let output = identity.output(&["preflight"]);
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
}

#[test]
fn history_only_loopback_tls_requires_the_bind_ip_and_port_at_config_load() {
    use tesatlas_hub::config::{ConfigError, HubConfig};

    let hub = Hub::new("127.0.0.1:8443", None);
    let certificate = hub.root.path().join("cert.pem");
    let key = hub.root.path().join("key.pem");
    for url in ["https://127.0.0.2:8443/", "https://127.0.0.1:8444/"] {
        hub.write_config("127.0.0.1:8443", Some((&certificate, &key, url)));
        let error = HubConfig::load(&hub.config).expect_err("mismatched TLS URL");
        assert!(matches!(error, ConfigError::HistoryLoopbackUrlMismatch), "{url}: {error}");
    }
    hub.write_config(
        "127.0.0.1:8443",
        Some((&certificate, &key, "https://127.0.0.1:8443/")),
    );
    HubConfig::load(&hub.config).expect("matching TLS URL loads before certificate files are opened");
}
