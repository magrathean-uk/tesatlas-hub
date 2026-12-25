// SPDX-License-Identifier: AGPL-3.0-only

//! M02-T21 round 3 (DEC-116): the fresh-install journey on the real service
//! binary and a fresh data folder.
//!
//! The binary starts idle with the configuration the Mac app writes, a window
//! is trusted and opened through its operator channel, the owner signs in
//! through `setup`, the setup itself sets the collection interval and reloads
//! the collector, one collection completes (the collector lease and a stored
//! vehicle-data observation, through a Tesla double), the window closes, and
//! the Hub stops and starts again still configured, with nothing sent to the
//! Tesla double outside the window. The test writes only the App's default
//! configuration: no import and no other configuration write.
//!
//! The doubles are compile-time only (`journey-doubles`, enabled by the
//! crate's own test build): a file-backed window anchor in place of the login
//! Keychain, a zero time offset in place of the time server, an accepted
//! issuer confirmation, and loopback Tesla doubles for the token exchange,
//! the Owner API and the stream. The window issuer runs here, with the
//! library's issuer and an in-memory anchor. Every proxy variable points at a
//! counting endpoint, so any other HTTP request the binary tries is counted;
//! the stream follows no proxy and has its own double, which counts too.
#![cfg(target_os = "macos")]

#[path = "support/serve_child.rs"]
mod serve_child;
use serve_child::ServeChild;

use std::{
    fs,
    io::Write,
    net::{SocketAddr, TcpListener},
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use axum::{
    Router,
    extract::State,
    http::{StatusCode, Uri},
    response::IntoResponse,
    routing::{any, get, post},
};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use tempfile::TempDir;
use tesatlas_hub::collection::window::{IssueRequest, Issuer, MemoryAnchor, SystemClock};

const BIN: &str = env!("CARGO_BIN_EXE_tesatlas-hub");
const SERVE_START_LIMIT: Duration = Duration::from_secs(90);
const COLLECTION_LIMIT: Duration = Duration::from_secs(90);
const QUIET_PERIOD: Duration = Duration::from_secs(4);
const PRODUCT_ID: u64 = 1_234_500_000_000_001;
const STREAM_VEHICLE_ID: u64 = 1_234_500_001;
const VIN: &str = "5YJ3E1EA7KF530003";
const SUPPORTED_INTERVAL_SECONDS: &str = "300";

fn now_s() -> i64 {
    i64::try_from(SystemTime::now().duration_since(UNIX_EPOCH).expect("clock").as_secs())
        .expect("seconds")
}

/// A temporary directory short enough for the operator socket path.
fn short_tempdir() -> TempDir {
    let base = std::env::temp_dir();
    if base.as_os_str().len() <= 50 {
        TempDir::new_in(base).expect("temp dir")
    } else {
        TempDir::new_in("/tmp").expect("temp dir")
    }
}

/// Counts every connection on loopback and never answers: every proxy
/// variable points here, so no HTTP request the binary tries leaves the Mac.
fn counting_endpoint() -> (String, Arc<AtomicUsize>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let address = format!("http://{}", listener.local_addr().expect("address"));
    let accepted = Arc::new(AtomicUsize::new(0));
    let counter = accepted.clone();
    std::thread::spawn(move || {
        let mut held = Vec::new();
        for stream in listener.incoming().flatten() {
            counter.fetch_add(1, Ordering::SeqCst);
            held.push(stream);
        }
    });
    (address, accepted)
}

#[derive(Default)]
struct TeslaState {
    requests: Mutex<Vec<String>>,
    unexpected: AtomicUsize,
    no_cars: AtomicBool,
    /// Every PKCE verifier the token double was sent.
    verifiers: Mutex<Vec<String>>,
}

/// The Tesla double: the owner token endpoint, the Owner API (products,
/// vehicle data, the vehicle probe) and a stream endpoint that accepts and
/// closes. It counts every request; anything else is unexpected.
struct TeslaDouble {
    state: Arc<TeslaState>,
    http: SocketAddr,
    stream: SocketAddr,
    stream_connections: Arc<AtomicUsize>,
    _runtime: tokio::runtime::Runtime,
}

fn record(state: &TeslaState, line: String) {
    state.requests.lock().expect("requests").push(line);
}

fn jwt_access_token() -> String {
    let header = URL_SAFE_NO_PAD.encode(br#"{"alg":"none","typ":"JWT"}"#);
    let payload = URL_SAFE_NO_PAD.encode(
        format!(
            r#"{{"iss":"https://auth.tesla.com/oauth2/v3","exp":{},"aud":"journey"}}"#,
            now_s() + 86_400
        )
        .as_bytes(),
    );
    format!("{header}.{payload}.c2lnbmF0dXJl")
}

async fn token(State(state): State<Arc<TeslaState>>, body: String) -> impl IntoResponse {
    record(&state, "POST /oauth2/v3/token".to_owned());
    let request: serde_json::Value = serde_json::from_str(&body).unwrap_or_default();
    if let Some(verifier) = request["code_verifier"].as_str() {
        state.verifiers.lock().expect("verifiers").push(verifier.to_owned());
    }
    if request["grant_type"] != "authorization_code" || request["code"] != "journey-code-0001" {
        state.unexpected.fetch_add(1, Ordering::SeqCst);
        return (StatusCode::BAD_REQUEST, r#"{"error":"invalid_grant"}"#.to_owned());
    }
    let answer = serde_json::json!({
        "access_token": jwt_access_token(),
        "refresh_token": "journey-refresh-0001",
        "expires_in": 28_800,
        "token_type": "Bearer",
    });
    (StatusCode::OK, answer.to_string())
}

async fn products(State(state): State<Arc<TeslaState>>) -> impl IntoResponse {
    record(&state, "GET /api/1/products".to_owned());
    if state.no_cars.load(Ordering::SeqCst) {
        return (StatusCode::OK, r#"{"response":[],"count":0}"#.to_owned());
    }
    let body = serde_json::json!({
        "response": [{
            "id": PRODUCT_ID,
            "vehicle_id": STREAM_VEHICLE_ID,
            "vin": VIN,
            "state": "online",
            "display_name": "Journey car",
        }],
        "count": 1,
    });
    (StatusCode::OK, body.to_string())
}

async fn vehicle(State(state): State<Arc<TeslaState>>, uri: Uri) -> impl IntoResponse {
    let path = uri.path().to_owned();
    record(&state, format!("GET {path}"));
    let prefix = format!("/api/1/vehicles/{PRODUCT_ID}");
    if path == format!("{prefix}/vehicle_data") {
        let now_ms = now_s() * 1000;
        let body = serde_json::json!({
            "response": {
                "state": "online",
                "drive_state": {
                    "timestamp": now_ms,
                    "latitude": 47.4979,
                    "longitude": 19.0402,
                    "shift_state": null,
                    "speed": null,
                },
            },
        });
        return (StatusCode::OK, body.to_string());
    }
    if path == prefix {
        let body = serde_json::json!({
            "response": {"id": PRODUCT_ID, "state": "online", "in_service": false},
        });
        return (StatusCode::OK, body.to_string());
    }
    state.unexpected.fetch_add(1, Ordering::SeqCst);
    (StatusCode::NOT_FOUND, "{}".to_owned())
}

async fn unexpected(State(state): State<Arc<TeslaState>>, uri: Uri) -> impl IntoResponse {
    record(&state, format!("UNEXPECTED {}", uri.path()));
    state.unexpected.fetch_add(1, Ordering::SeqCst);
    StatusCode::NOT_FOUND
}

impl TeslaDouble {
    fn spawn() -> Self {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("runtime");
        let state = Arc::new(TeslaState::default());
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        listener.set_nonblocking(true).expect("nonblocking");
        let http = listener.local_addr().expect("address");
        let router = Router::new()
            .route("/oauth2/v3/token", post(token))
            .route("/api/1/products", get(products))
            .route("/api/1/vehicles/{*rest}", get(vehicle))
            .fallback(any(unexpected))
            .with_state(state.clone());
        runtime.spawn(async move {
            let listener = tokio::net::TcpListener::from_std(listener).expect("listener");
            let _ = axum::serve(listener, router).await;
        });
        // The stream double accepts and closes: the collector's stream fails
        // and reconnects, and its connections are counted.
        let stream_listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let stream = stream_listener.local_addr().expect("address");
        let stream_connections = Arc::new(AtomicUsize::new(0));
        let counter = stream_connections.clone();
        std::thread::spawn(move || {
            for connection in stream_listener.incoming().flatten() {
                counter.fetch_add(1, Ordering::SeqCst);
                drop(connection);
            }
        });
        Self {
            state,
            http,
            stream,
            stream_connections,
            _runtime: runtime,
        }
    }

    fn requests(&self) -> Vec<String> {
        self.state.requests.lock().expect("requests").clone()
    }

    fn count(&self, line: &str) -> usize {
        self.requests().iter().filter(|request| request.as_str() == line).count()
    }

    /// Every request and stream connection so far.
    fn traffic(&self) -> (usize, usize) {
        (self.requests().len(), self.stream_connections.load(Ordering::SeqCst))
    }
}

struct Hub {
    tmp: TempDir,
    tesla: TeslaDouble,
    proxy: String,
    proxied: Arc<AtomicUsize>,
    port: u16,
}

impl Hub {
    fn new() -> Self {
        let tmp = short_tempdir();
        for dir in ["home", "data", "anchor"] {
            fs::create_dir(tmp.path().join(dir)).expect("dir");
            fs::set_permissions(tmp.path().join(dir), fs::Permissions::from_mode(0o700))
                .expect("private dir");
        }
        let port = {
            let listener = TcpListener::bind("127.0.0.1:0").expect("free port");
            listener.local_addr().expect("address").port()
        };
        let (proxy, proxied) = counting_endpoint();
        let hub = Self {
            tmp,
            tesla: TeslaDouble::spawn(),
            proxy,
            proxied,
            port,
        };
        let doubles = serde_json::json!({
            "anchorDir": hub.path("anchor"),
            "tokenEndpoint": format!("http://{}/oauth2/v3/token", hub.tesla.http),
            "ownerApiBase": format!("http://{}/", hub.tesla.http),
            "streamEndpoint": format!("wss://{}/streaming/", hub.tesla.stream),
        });
        fs::write(hub.path("doubles.json"), doubles.to_string()).expect("doubles");
        // The configuration `ensureConfig()` writes on a fresh Mac, with a
        // free loopback port: the only configuration this test writes.
        let content = format!(
            "data_dir = {:?}\nbind = \"127.0.0.1:{}\"\n\n[geocoder]\nenabled = false\n\n[terrain]\nenabled = false\n",
            hub.data(),
            hub.port
        );
        fs::write(hub.config_path(), content).expect("config");
        fs::set_permissions(hub.config_path(), fs::Permissions::from_mode(0o600)).expect("config mode");
        hub
    }

    fn path(&self, name: &str) -> PathBuf {
        self.tmp.path().join(name)
    }

    fn data(&self) -> PathBuf {
        self.path("data")
    }

    fn config_path(&self) -> PathBuf {
        self.path("config.toml")
    }

    fn config(&self) -> String {
        fs::read_to_string(self.config_path()).expect("config")
    }

    fn command(&self, arguments: &[&str]) -> Command {
        let mut command = Command::new(BIN);
        command
            .arg("--config")
            .arg(self.config_path())
            .args(arguments)
            .env_clear()
            .env("HOME", self.path("home"))
            .env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin")
            .env("TMPDIR", self.tmp.path())
            .env("RUST_LOG", "info")
            .env("TESATLAS_HUB_JOURNEY_DOUBLES", self.path("doubles.json"))
            .env("NO_PROXY", "127.0.0.1,localhost")
            .env("no_proxy", "127.0.0.1,localhost");
        for variable in ["HTTP_PROXY", "HTTPS_PROXY", "ALL_PROXY", "http_proxy", "https_proxy", "all_proxy"] {
            command.env(variable, &self.proxy);
        }
        command
    }

    fn run(&self, arguments: &[&str], stdin: &[u8]) -> Output {
        let mut child = self
            .command(arguments)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("binary starts");
        {
            let mut input = child.stdin.take().expect("stdin");
            let _ = input.write_all(stdin);
        }
        child.wait_with_output().expect("binary exits")
    }

    fn json(&self, arguments: &[&str], stdin: &[u8]) -> serde_json::Value {
        let output = self.run(arguments, stdin);
        assert!(
            output.status.success(),
            "{arguments:?}: {} {}",
            stdout(&output),
            stderr(&output)
        );
        serde_json::from_slice(&output.stdout).expect("JSON answer")
    }

    /// `serve` exactly as the LaunchAgent runs it: production admission.
    fn spawn_serve(&self, label: &str) -> ServeChild {
        let log = |name: &str| fs::File::create(self.path(&format!("{label}.{name}"))).expect("log");
        let child = self.command(&["serve"])
            .stdin(Stdio::null())
            .stdout(log("out"))
            .stderr(log("err"))
            .spawn()
            .expect("serve starts");
        ServeChild(child)
    }

    /// The service's log (it logs to standard output) and its standard error.
    fn serve_log(&self, label: &str) -> String {
        let read = |name: &str| fs::read_to_string(self.path(&format!("{label}.{name}"))).unwrap_or_default();
        let out = read("out");
        let tail: Vec<&str> = out.lines().rev().take(60).collect();
        format!(
            "{}\n{}",
            tail.into_iter().rev().collect::<Vec<_>>().join("\n"),
            read("err")
        )
    }

    /// What the collection probe sees, for a failure message.
    fn collection_probe(&self) -> String {
        let status = self.run(&["status"], b"");
        let watermark = self.run(&["observation-watermark", "--car-id", &PRODUCT_ID.to_string()], b"");
        let observations = rusqlite::Connection::open_with_flags(
            self.data().join("hub.sqlite"),
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        )
        .and_then(|connection| {
            let mut statement = connection.prepare(
                "SELECT 'raw', COUNT(*) FROM raw_observations UNION ALL SELECT 'current', COUNT(*) FROM current_observations",
            )?;
            let rows = statement
                .query_map([], |row| Ok(format!("{}={}", row.get::<_, String>(0)?, row.get::<_, i64>(1)?)))?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(rows.join(","))
        });
        format!(
            "status: {} {}\nwatermark: {} {}\nobservations: {observations:?}",
            stdout(&status),
            stderr(&status),
            stdout(&watermark),
            stderr(&watermark)
        )
    }

    fn await_window_status(&self, serve: &mut ServeChild, label: &str) -> serde_json::Value {
        let started = Instant::now();
        loop {
            if let Some(status) = serve.try_wait().expect("serve state") {
                panic!("{label}: serve exited {status} before answering: {}", self.serve_log(label));
            }
            let output = self.run(&["window", "status"], b"");
            if output.status.success() {
                return serde_json::from_slice(&output.stdout).expect("window status JSON");
            }
            assert!(started.elapsed() < SERVE_START_LIMIT, "{label}: no answer: {}", stderr(&output));
            std::thread::sleep(Duration::from_millis(200));
        }
    }

    /// Serve is refused by its own admission: it exits unsuccessfully.
    fn expect_serve_refused(&self, label: &str) -> String {
        let mut serve = self.spawn_serve(label);
        let started = Instant::now();
        let exited = loop {
            if let Some(status) = serve.try_wait().expect("serve state") {
                break status;
            }
            if started.elapsed() > SERVE_START_LIMIT {
                panic!("{label}: a Hub that must be refused kept serving");
            }
            std::thread::sleep(Duration::from_millis(100));
        };
        assert!(!exited.success(), "{label}: refused: {}", self.serve_log(label));
        self.serve_log(label)
    }

    /// Trusts the issuer and opens a one-hour window for this host, through
    /// the running service's operator channel.
    fn open_window(&self) {
        let host_id = tesatlas_hub::runtime::operator::host::this_host_id().expect("host id");
        let issuer = Issuer::new(
            &self.path("issuer"),
            &host_id,
            Arc::new(MemoryAnchor::new()),
            Arc::new(SystemClock::new()),
        );
        let key = self.path("issuer.key");
        if !key.exists() {
            let document = issuer.init(&key).expect("issuer");
            fs::write(self.path("trust.json"), document.to_bytes().expect("trust bytes")).expect("trust file");
            let trusted = self.json(&["window", "trust", self.path("trust.json").to_str().expect("path")], b"");
            assert_eq!(trusted["trusted"], true, "{trusted}");
        }
        let now = now_s();
        let grant = self.path("grant.json");
        let _ = fs::remove_file(&grant);
        issuer
            .issue(
                &key,
                &IssueRequest {
                    host_id,
                    starts_at: now - 1,
                    expires_at: now + 3_600,
                    approver: "G".to_owned(),
                    reason: "fresh install journey".to_owned(),
                    approval_ref: "M02-T21".to_owned(),
                },
                &grant,
            )
            .expect("grant");
        let opened = self.json(&["window", "open", "--grant", grant.to_str().expect("path")], b"");
        assert_eq!(opened["phase"], "open", "{opened}");
    }

    fn close_window(&self) {
        let closed = self.json(&["window", "close"], b"");
        assert_ne!(closed["phase"], "open", "{closed}");
    }

    /// The latest durable observation id of the discovered car, through the
    /// binary's read-only `observation-watermark` (0 when none is stored).
    fn observation_watermark(&self) -> i64 {
        let output = self.run(&["observation-watermark", "--car-id", &PRODUCT_ID.to_string()], b"");
        if !output.status.success() {
            return 0;
        }
        serde_json::from_slice::<serde_json::Value>(&output.stdout)
            .ok()
            .and_then(|answer| answer["watermark"].as_i64())
            .unwrap_or(0)
    }

    /// The collector lease the read-only `status` reports.
    fn collector_lease(&self) -> Option<serde_json::Value> {
        let output = self.run(&["status"], b"");
        collector_lease_from_status(&output).expect("read collector status")
    }
}

fn collector_lease_from_status(output: &Output) -> Result<Option<serde_json::Value>, String> {
    if !output.status.success() {
        return Err(format!("status exited with {}", output.status));
    }
    let status: serde_json::Value = serde_json::from_slice(&output.stdout)
        .map_err(|error| format!("invalid status JSON: {error}"))?;
    let lease = status.get("collector").ok_or("status omitted collector")?;
    if !lease.is_null() && !lease.is_object() {
        return Err("status collector must be null or an object".into());
    }
    Ok((!lease.is_null()).then(|| lease.clone()))
}

#[test]
fn collector_lease_status_contract() {
    use std::os::unix::process::ExitStatusExt;

    let output = |code, stdout: &[u8]| Output {
        status: std::process::ExitStatus::from_raw(code << 8),
        stdout: stdout.to_vec(),
        stderr: Vec::new(),
    };
    let no_lease = br#"{"collector":null}"#;
    assert!(collector_lease_from_status(&output(1, no_lease)).is_err());
    for malformed in [b"invalid".as_slice(), b"{}", br#"{"collector":false}"#] {
        assert!(collector_lease_from_status(&output(0, malformed)).is_err());
    }
    assert_eq!(collector_lease_from_status(&output(0, no_lease)).unwrap(), None);
    let present = br#"{"collector":{"epoch":1}}"#;
    assert_eq!(
        collector_lease_from_status(&output(0, present)).unwrap(),
        Some(serde_json::json!({"epoch": 1})),
    );
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// What the Mac app forwards after the Tesla page.
fn sign_in_material() -> Vec<u8> {
    format!(
        r#"{{"code":"journey-code-0001","codeVerifier":"{}","redirectUri":"tesla://auth/callback"}}"#,
        "v".repeat(64)
    )
    .into_bytes()
}

fn interval_line(config: &str) -> Option<String> {
    config
        .lines()
        .map(str::trim)
        .find(|line| line.starts_with("interval_seconds"))
        .map(str::to_owned)
}

#[test]
fn fresh_install_journey_sign_in_sets_the_interval_and_collects_only_inside_the_window() {
    let hub = Hub::new();
    let default_config = hub.config();

    // Start idle: the start check and the production serve admission.
    let check = hub.json(&["preflight"], b"");
    assert_eq!(check["state"], "idle", "{check}");
    let mut serve = hub.spawn_serve("idle");
    assert_eq!(hub.await_window_status(&mut serve, "idle")["phase"], "closed");
    std::thread::sleep(QUIET_PERIOD);
    assert_eq!(hub.tesla.traffic(), (0, 0), "idle sends nothing");

    // Open a window, then sign in: the setup stores the Hub's own login,
    // configures the car and sets the collection interval itself.
    hub.open_window();
    assert_eq!(hub.tesla.traffic(), (0, 0), "opening a window sends nothing");
    let report = hub.json(&["setup", "--all-vehicles"], &sign_in_material());
    assert_eq!(report["status"], "signed_in", "{report}");
    assert_eq!(report["vehicleDiscovery"], "configured", "{report}");
    assert_eq!(report["vehiclesConfigured"], 1, "{report}");
    assert_eq!(hub.tesla.count("POST /oauth2/v3/token"), 1, "{:?}", hub.tesla.requests());
    assert_eq!(
        interval_line(&hub.config()).as_deref(),
        Some(format!("interval_seconds = {SUPPORTED_INTERVAL_SECONDS}").as_str()),
        "the setup itself sets the collection interval (finding 1): {report}\n{}",
        hub.config()
    );
    assert_eq!(report["collectionIntervalSeconds"], 300, "{report}");

    // One collection inside the window: the lease and a stored observation
    // from the Tesla double, with no restart.
    let started = Instant::now();
    let lease = loop {
        let lease = hub.collector_lease();
        if let Some(lease) = lease.filter(|_| hub.observation_watermark() > 0) {
            break lease;
        }
        assert!(
            started.elapsed() < COLLECTION_LIMIT,
            "no collection inside the window: {:?}\n{}\n{}",
            hub.tesla.requests(),
            hub.collection_probe(),
            hub.serve_log("idle")
        );
        assert!(serve.try_wait().expect("serve state").is_none(), "{}", hub.serve_log("idle"));
        std::thread::sleep(Duration::from_millis(500));
    };
    assert!(lease["leaseUntilMs"].as_i64().is_some(), "{lease}");
    assert!(hub.tesla.count(&format!("GET /api/1/vehicles/{PRODUCT_ID}/vehicle_data")) >= 1);
    assert_eq!(hub.tesla.state.unexpected.load(Ordering::SeqCst), 0, "{:?}", hub.tesla.requests());

    // Closing the window stops collection: the lease is released and nothing
    // more reaches the Tesla double.
    hub.close_window();
    let started = Instant::now();
    while hub.collector_lease().is_some() {
        assert!(started.elapsed() < SERVE_START_LIMIT, "the collector kept its lease after the close");
        std::thread::sleep(Duration::from_millis(250));
    }
    let after_close = hub.tesla.traffic();
    std::thread::sleep(QUIET_PERIOD);
    assert_eq!(hub.tesla.traffic(), after_close, "nothing is collected outside a window");
    serve.stop(SERVE_START_LIMIT);

    // Stopped and started again (a reboot or KeepAlive): still configured,
    // through the full admission, and with no window nothing is sent.
    let check = hub.json(&["preflight"], b"");
    assert_eq!(check["status"], "ready", "{check}");
    assert!(check.get("state").is_none(), "configured is not idle: {check}");
    let mut serve = hub.spawn_serve("restart");
    assert_eq!(hub.await_window_status(&mut serve, "restart")["phase"], "closed");
    std::thread::sleep(QUIET_PERIOD);
    assert!(serve.try_wait().expect("serve state").is_none(), "{}", hub.serve_log("restart"));
    assert_eq!(hub.tesla.traffic(), after_close, "a restart with no window sends nothing");
    assert!(hub.collector_lease().is_none());
    serve.stop(SERVE_START_LIMIT);

    // Only the interval was added: no other configuration write.
    let mut expected: toml::Table = default_config.parse().expect("default configuration");
    expected.insert(
        "collector".to_owned(),
        toml::Value::Table(toml::Table::from_iter([(
            "interval_seconds".to_owned(),
            toml::Value::Integer(SUPPORTED_INTERVAL_SECONDS.parse().expect("interval")),
        )])),
    );
    let written = hub.config();
    assert!(written.starts_with(&default_config), "{written}");
    assert_eq!(written.parse::<toml::Table>().expect("written configuration"), expected, "{written}");
    assert_eq!(hub.proxied.load(Ordering::SeqCst), 0, "nothing left the Mac");
}

/// Finding 2: a Hub that was set up (the Hub's own login stored, collection
/// still off because the account listed no car) and then loses its catalogue
/// refuses to start; it never comes up as new or idle and creates nothing.
#[test]
fn fresh_install_journey_lost_catalogue_is_refused() {
    let hub = Hub::new();
    hub.tesla.state.no_cars.store(true, Ordering::SeqCst);
    let mut serve = hub.spawn_serve("idle");
    assert_eq!(hub.await_window_status(&mut serve, "idle")["phase"], "closed");
    hub.open_window();
    let report = hub.json(&["setup", "--all-vehicles"], &sign_in_material());
    assert_eq!(report["status"], "signed_in", "{report}");
    assert_eq!(report["vehicleDiscovery"], "failed", "{report}");
    assert!(interval_line(&hub.config()).is_none(), "collection stays off: {}", hub.config());
    hub.close_window();
    serve.stop(SERVE_START_LIMIT);
    let marker = fs::read(hub.data().join("hub-setup.json")).expect("the setup marker");

    let catalogue = hub.data().join("hub.sqlite");
    let remove_journal = || {
        for name in ["hub.sqlite-wal", "hub.sqlite-shm"] {
            let _ = fs::remove_file(hub.data().join(name));
        }
    };

    // Truncated to an empty database.
    remove_journal();
    fs::OpenOptions::new().write(true).open(&catalogue).expect("catalogue").set_len(0).expect("truncate");
    let check = hub.run(&["preflight"], b"");
    assert!(!check.status.success(), "start check passes: {}", stdout(&check));
    assert!(stderr(&check).contains("set up before"), "{}", stderr(&check));
    let log = hub.expect_serve_refused("truncated");
    assert!(log.contains("set up before"), "{log}");
    assert_eq!(fs::metadata(&catalogue).expect("catalogue").len(), 0, "nothing initialised");

    // Missing.
    fs::remove_file(&catalogue).expect("remove");
    remove_journal();
    let check = hub.run(&["preflight"], b"");
    assert!(!check.status.success(), "start check passes: {}", stdout(&check));
    assert!(stderr(&check).contains("set up before"), "{}", stderr(&check));
    hub.expect_serve_refused("missing");
    assert!(!catalogue.exists(), "nothing created");
    assert_eq!(fs::read(hub.data().join("hub-setup.json")).expect("marker"), marker, "identity kept");
    assert_eq!(hub.proxied.load(Ordering::SeqCst), 0, "nothing left the Mac");
}

/// DEC-120 (a): a Hub signed in before the marker existed (the Hub's own
/// login in its catalogue, its credential keyring beside it, collection still
/// off, no marker). Its catalogue removed, truncated to an empty database,
/// replaced by an empty catalogue or replaced by a SQLite file with nothing in
/// it (DEC-121: application_id 0, user_version 0, no schema, not zero-length)
/// is refused by the start check and by a direct serve, which create nothing
/// and leave the catalogue identity as it is. The same once the marker
/// written from its intact catalogue is lost with the catalogue: the
/// surviving keyring still tells it was set up.
#[test]
fn fresh_install_journey_pre_marker_catalogue_loss_is_refused() {
    use std::os::unix::fs::OpenOptionsExt as _;
    use tesatlas_hub::db::HubStore;
    let identity = |data: &Path| {
        HubStore::open_read_only(data)
            .and_then(|store| store.installation_id())
            .expect("catalogue identity")
    };
    let schema_empty = |catalogue: &Path| {
        let sqlite = rusqlite::Connection::open_with_flags(catalogue, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
            .expect("the SQLite replacement");
        let read = |sql: &str| sqlite.query_row(sql, [], |row| row.get::<_, i64>(0)).expect(sql);
        fs::metadata(catalogue).expect("the SQLite replacement").len() > 0
            && read("PRAGMA application_id") == 0
            && read("PRAGMA user_version") == 0
            && read("SELECT count(*) FROM sqlite_schema") == 0
    };
    for marker_lost in [false, true] {
        for loss in ["removed", "truncated", "replaced", "schema-empty"] {
            let label = format!("{loss}{}", if marker_lost { "-marker-lost" } else { "" });
            let hub = Hub::new();
            let data = hub.data();
            tesatlas_hub::auth::credential_sign_in::seed_owner_pair_for_test(
                &data,
                "pre-marker-access-0001",
                "pre-marker-refresh-0001",
                None,
            )
            .expect("the Hub's own login");
            let catalogue = data.join("hub.sqlite");
            let marker = data.join("hub-setup.json");
            assert!(data.join("secrets").join("credential-keys").exists(), "{label}: the keyring");
            assert!(!marker.exists(), "{label}: a Hub from before the marker");
            if marker_lost {
                // The intact catalogue gets its marker written from it.
                let installation = identity(&data);
                let check = hub.run(&["preflight"], b"");
                let recorded = fs::read(&marker).unwrap_or_else(|_| {
                    panic!("{label}: no marker from the intact catalogue: {} {}", stdout(&check), stderr(&check))
                });
                let recorded: serde_json::Value = serde_json::from_slice(&recorded).expect("marker JSON");
                assert_eq!(recorded["installationId"], installation.to_string(), "{label}");
                fs::remove_file(&marker).expect("the marker is lost");
            }
            for name in ["hub.sqlite-wal", "hub.sqlite-shm"] {
                let _ = fs::remove_file(data.join(name));
            }
            let replacement = match loss {
                "removed" => {
                    fs::remove_file(&catalogue).expect("remove");
                    None
                }
                "truncated" => {
                    fs::OpenOptions::new().write(true).open(&catalogue).expect("catalogue").set_len(0).expect("truncate");
                    None
                }
                "replaced" => {
                    fs::remove_file(&catalogue).expect("remove");
                    drop(HubStore::initialize(&data).expect("an empty catalogue"));
                    Some(identity(&data))
                }
                _ => {
                    // An owner-only SQLite file whose one table was dropped:
                    // a database with nothing in it, which initialisation
                    // would take as a new catalogue.
                    fs::remove_file(&catalogue).expect("remove");
                    drop(fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&catalogue).expect("file"));
                    let sqlite = rusqlite::Connection::open(&catalogue).expect("SQLite");
                    sqlite.execute_batch("CREATE TABLE emptied (x); DROP TABLE emptied;").expect("emptied");
                    drop(sqlite);
                    assert!(schema_empty(&catalogue), "{label}: a non-empty, schema-empty SQLite file");
                    None
                }
            };

            // Both entry points run before either is judged, so a direct
            // serve that is not refused shows even when the start check is.
            let check = hub.run(&["preflight"], b"");
            let log = hub.expect_serve_refused(&label);
            assert!(!check.status.success(), "{label}: start check passes: {}", stdout(&check));
            assert!(stderr(&check).contains("set up before"), "{label}: {}", stderr(&check));
            assert!(log.contains("set up before"), "{label}: {log}");
            match replacement {
                Some(replacement) => assert_eq!(identity(&data), replacement, "{label}: identity unchanged"),
                None if loss == "removed" => assert!(!catalogue.exists(), "{label}: nothing created"),
                None if loss == "schema-empty" => assert!(schema_empty(&catalogue), "{label}: nothing initialised"),
                None => assert_eq!(fs::metadata(&catalogue).expect("catalogue").len(), 0, "{label}: nothing initialised"),
            }
            assert!(!marker.exists(), "{label}: no marker for a lost catalogue");
            assert_eq!(hub.proxied.load(Ordering::SeqCst), 0, "{label}: nothing left the Mac");
        }
    }
}

/// NOW-FIX P1: a Hub signed in before the marker (its pair in the catalogue,
/// the keyring written after the catalogue was created, collection off),
/// whose `hub.sqlite` inode is overwritten while stopped by a clean,
/// checkpointed, freshly initialised catalogue. The overwrite keeps the
/// inode's birth time, so only evidence tied to the current catalogue tells
/// it from an interrupted first sign-in: the start check and a direct serve
/// refuse it, keep the keyring where it was and keep the replacement's
/// identity.
#[test]
fn fresh_install_journey_now_fix_p1_catalogue_replaced_in_place_is_refused() {
    use std::os::unix::fs::MetadataExt as _;
    use tesatlas_hub::db::HubStore;
    let checkpointed = |data: &Path| {
        let sqlite = rusqlite::Connection::open(data.join("hub.sqlite")).expect("catalogue");
        sqlite.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);").expect("checkpoint");
        drop(sqlite);
        fs::read(data.join("hub.sqlite")).expect("catalogue bytes")
    };
    let hub = Hub::new();
    let data = hub.data();
    tesatlas_hub::auth::credential_sign_in::seed_owner_pair_for_test(
        &data,
        "in-place-access-0001",
        "in-place-refresh-0001",
        None,
    )
    .expect("the Hub's own login");
    let keyring = data.join("secrets").join("credential-keys");
    let kept = fs::read(&keyring).expect("the keyring");
    let catalogue = data.join("hub.sqlite");
    let inode = fs::metadata(&catalogue).expect("catalogue").ino();

    let other = Hub::new();
    drop(HubStore::initialize(other.data()).expect("a fresh catalogue"));
    let replacement = checkpointed(&other.data());
    let identity = HubStore::open_read_only(other.data())
        .and_then(|store| store.installation_id())
        .expect("replacement identity");
    checkpointed(&data);
    for name in ["hub.sqlite-wal", "hub.sqlite-shm"] {
        let _ = fs::remove_file(data.join(name));
    }
    let mut file = fs::OpenOptions::new().write(true).truncate(true).open(&catalogue).expect("open in place");
    file.write_all(&replacement).expect("overwrite in place");
    file.sync_all().expect("sync");
    drop(file);
    assert_eq!(fs::metadata(&catalogue).expect("catalogue").ino(), inode, "the same inode");

    let check = hub.run(&["preflight"], b"");
    let log = hub.expect_serve_refused("replaced in place");
    assert!(!check.status.success(), "start check passes: {}", stdout(&check));
    assert!(stderr(&check).contains("set up before"), "{}", stderr(&check));
    assert!(log.contains("set up before"), "{log}");
    assert_eq!(fs::read(&keyring).expect("the keyring stays"), kept);
    let quarantined = fs::read_dir(data.join("secrets"))
        .expect("secrets")
        .filter_map(Result::ok)
        .any(|entry| entry.file_name().to_string_lossy().starts_with("credential-keys-quarantine-"));
    assert!(!quarantined, "nothing moved aside");
    assert_eq!(
        HubStore::open_read_only(&data).and_then(|store| store.installation_id()).expect("identity"),
        identity,
        "identity unchanged"
    );
    assert!(!data.join("hub-setup.json").exists(), "no marker for a replaced catalogue");
    assert_eq!(hub.proxied.load(Ordering::SeqCst), 0, "nothing left the Mac");
}

/// NOW-FIX P2: the start check that moves an orphan keyring aside still
/// answers with one JSON document on stdout; its log line goes to stderr.
#[test]
fn fresh_install_journey_now_fix_p2_orphan_recovery_keeps_preflight_stdout_one_json_document() {
    use std::os::unix::fs::OpenOptionsExt as _;
    use tesatlas_hub::db::HubStore;
    // A keyring a sign-in published, from a Hub of its own.
    let signed_in = Hub::new();
    tesatlas_hub::auth::credential_sign_in::seed_owner_pair_for_test(
        &signed_in.data(),
        "orphan-access-0001",
        "orphan-refresh-0001",
        None,
    )
    .expect("a sign-in");
    let keyring = fs::read(signed_in.data().join("secrets").join("credential-keys")).expect("keyring");
    let key_id = keyring[8..16].to_vec();

    // A never-configured catalogue that reserved the key, and the keyring
    // beside it: a sign-in that stopped before its pair was stored.
    let hub = Hub::new();
    let data = hub.data();
    drop(HubStore::initialize(&data).expect("catalogue"));
    let sqlite = rusqlite::Connection::open(data.join("hub.sqlite")).expect("catalogue");
    sqlite
        .execute(
            "INSERT INTO credential_key_usage(key_id, reserved_invocations, first_reserved_at_ms) VALUES (?1, 2, 1)",
            [key_id],
        )
        .expect("reservation");
    drop(sqlite);
    fs::create_dir(data.join("secrets")).expect("secrets");
    fs::set_permissions(data.join("secrets"), fs::Permissions::from_mode(0o700)).expect("secrets mode");
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(data.join("secrets").join("credential-keys"))
        .and_then(|mut file| file.write_all(&keyring))
        .expect("orphan keyring");

    let check = hub.run(&["preflight"], b"");
    assert!(check.status.success(), "{} {}", stdout(&check), stderr(&check));
    let answer: serde_json::Value = serde_json::from_slice(&check.stdout)
        .unwrap_or_else(|error| panic!("stdout is not one JSON document ({error}): {}", stdout(&check)));
    assert_eq!(answer["status"], "ready", "{answer}");
    assert!(stderr(&check).contains("moved the credential keyring"), "{}", stderr(&check));
    assert!(!data.join("secrets").join("credential-keys").exists(), "the keyring is moved aside");
}

/// Sign-in on a server without a screen: `setup begin` prints the address,
/// `setup complete` reads the address the browser landed on from standard
/// input, and the running service exchanges the code with the verifier it
/// kept. Neither the verifier nor the code reaches any output or log.
#[test]
fn fresh_install_journey_sign_in_without_a_screen_completes_a_begun_sign_in() {
    let hub = Hub::new();
    let mut serve = hub.spawn_serve("headless");
    assert_eq!(hub.await_window_status(&mut serve, "headless")["phase"], "closed");

    // No window: nothing is begun.
    let refused = hub.run(&["setup", "begin"], b"");
    assert!(!refused.status.success() && stderr(&refused).contains("window_closed"), "{}", stderr(&refused));
    hub.open_window();

    let begun = hub.run(&["setup", "begin"], b"");
    assert!(begun.status.success(), "{}", stderr(&begun));
    let answer: serde_json::Value = serde_json::from_slice(&begun.stdout).expect("JSON answer");
    assert_eq!(answer["status"], "sign_in_begun", "{answer}");
    let address = url::Url::parse(answer["authorizeUrl"].as_str().expect("address")).expect("URL");
    let query: std::collections::BTreeMap<String, String> = address.query_pairs().into_owned().collect();
    assert_eq!(address.host_str(), Some("auth.tesla.com"));
    assert_eq!(query["redirect_uri"], "tesla://auth/callback");
    assert_eq!(query["code_challenge_method"], "S256");
    assert_eq!(hub.tesla.traffic(), (0, 0), "a begin sends nothing");

    // Another sign-in's state: refused, nothing sent, the sign-in kept.
    let wrong = hub.run(&["setup", "complete"], b"tesla://auth/callback?code=journey-code-0001&state=another\n");
    assert!(!wrong.status.success() && stderr(&wrong).contains("sign_in_state_mismatch"), "{}", stderr(&wrong));
    assert!(!stderr(&wrong).contains("journey-code-0001"));
    assert_eq!(hub.tesla.traffic(), (0, 0));

    let returned = format!("tesla://auth/callback?code=journey-code-0001&state={}&issuer=x\n", query["state"]);
    let done = hub.run(&["setup", "complete", "--all-vehicles"], returned.as_bytes());
    assert!(done.status.success(), "{}", stderr(&done));
    let report: serde_json::Value = serde_json::from_slice(&done.stdout).expect("JSON answer");
    assert_eq!(report["status"], "signed_in", "{report}");
    assert_eq!(report["origin"], "hub_login", "{report}");
    assert_eq!(report["vehiclesConfigured"], 1, "{report}");
    assert_eq!(hub.tesla.count("POST /oauth2/v3/token"), 1);

    let again = hub.run(&["setup", "complete"], returned.as_bytes());
    assert!(!again.status.success() && stderr(&again).contains("sign_in_state_used"), "{}", stderr(&again));
    assert_eq!(hub.tesla.count("POST /oauth2/v3/token"), 1, "the code is never sent twice");

    let verifiers = hub.tesla.state.verifiers.lock().expect("verifiers").clone();
    let [verifier] = verifiers.as_slice() else { panic!("one exchange") };
    assert_eq!(
        URL_SAFE_NO_PAD.encode(<sha2::Sha256 as sha2::Digest>::digest(verifier.as_bytes())),
        query["code_challenge"],
        "the verifier sent is the one the address challenged"
    );
    hub.close_window();
    serve.stop(SERVE_START_LIMIT);
    let mut shown = hub.serve_log("headless");
    for name in ["headless.out", "headless.err"] {
        shown.push_str(&fs::read_to_string(hub.path(name)).expect("log"));
    }
    for output in [&refused, &begun, &wrong, &done, &again] {
        shown.push_str(&stdout(output));
        shown.push_str(&stderr(output));
    }
    for secret in [verifier.as_str(), "journey-code-0001", "journey-refresh-0001"] {
        assert!(!shown.contains(secret), "a secret reached an output or a log");
    }
    assert_eq!(hub.proxied.load(Ordering::SeqCst), 0, "nothing left the Mac");
}

/// DEC-116 condition 4: the build check. A plain `cargo build`, debug or
/// release (features do not vary by profile), resolves the Hub without the
/// test-only `journey-doubles` feature, which only the dev-dependency edge
/// (the crate's own test build) enables; a build without debug assertions
/// refuses the feature; and the configured Owner API base still accepts only
/// HTTPS, so the loopback double exists only as that feature's override.
#[test]
fn fresh_install_journey_release_configuration_has_no_doubles() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_owned());
    let features = |edges: &str| {
        let output = Command::new(&cargo)
            .current_dir(manifest)
            .args([
                "tree", "--offline", "--locked", "--package", "tesatlas-hub", "--edges", edges,
                "--target", "all", "--depth", "0", "--format", "{p} features=[{f}]",
            ])
            .output()
            .expect("cargo tree");
        assert!(output.status.success(), "cargo tree: {}", stderr(&output));
        stdout(&output)
    };
    let build = features("normal,build");
    assert!(build.contains("features=[default]"), "{build}");
    assert!(!build.contains("journey-doubles"), "a plain build has the doubles: {build}");
    let test_build = features("normal,build,dev");
    assert!(test_build.contains("journey-doubles"), "the test build lacks the doubles: {test_build}");

    let toml: toml::Table = fs::read_to_string(manifest.join("Cargo.toml"))
        .expect("manifest")
        .parse()
        .expect("manifest TOML");
    let default = toml["features"]["default"].as_array().expect("default features");
    assert!(default.is_empty(), "{default:?}");
    for table in ["dependencies", "build-dependencies"] {
        if let Some(dependencies) = toml.get(table).and_then(toml::Value::as_table) {
            assert!(!dependencies.contains_key("tesatlas-hub"), "{table} enables the doubles");
        }
    }
    let guard = fs::read_to_string(manifest.join("src/api/owner_api.rs")).expect("owner API source");
    assert!(guard.contains(
        "#[cfg(all(feature = \"journey-doubles\", not(debug_assertions)))]\ncompile_error!"
    ));
    let build_script = fs::read_to_string(manifest.join("build.rs")).expect("build script source");
    assert!(
        build_script.contains(
            "if std::env::var_os(\"CARGO_FEATURE_JOURNEY_DOUBLES\").is_some()\n        \
             && std::env::var(\"PROFILE\").as_deref() == Ok(\"release\")\n    {\n        panic!("
        ),
        "build.rs no longer refuses the doubles in a release-profile build"
    );

    use tesatlas_hub::owner_api::OwnerApiBase;
    for base in ["http://127.0.0.1:9/", "http://localhost:9/", "http://owner-api.example/"] {
        assert!(OwnerApiBase::parse(base).is_err(), "{base} is accepted as a configured base");
    }
    assert!(OwnerApiBase::parse("https://owner-api.teslamotors.com/").is_ok());
}
