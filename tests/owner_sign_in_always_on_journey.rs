// SPDX-License-Identifier: AGPL-3.0-only

//! `setup begin` and `setup complete` on the real service binary running
//! always-on collection with no login: no window, no car and no network.
//!
//! macOS refuses `mode = "always_on"`, so these run elsewhere only. The
//! doubles are the compile-time ones of the fresh-install journey
//! (`journey-doubles`): a loopback owner token endpoint, Owner API and stream,
//! and a folder of the test's own for the service's claims, so that the tests
//! neither hold each other off nor touch the home of the account.
//! Every proxy variable points at a counting endpoint.
#![cfg(all(unix, not(target_os = "macos")))]

#[path = "support/serve_child.rs"]
mod serve_child;
use serve_child::ServeChild;

use std::{
    fs,
    io::Write,
    net::{SocketAddr, TcpListener},
    os::unix::fs::PermissionsExt,
    path::PathBuf,
    process::{Child, Command, Output, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, AtomicUsize, Ordering},
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use axum::{
    Router,
    extract::State,
    http::{StatusCode, Uri},
    routing::{get, post},
};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use tempfile::TempDir;

const BIN: &str = env!("CARGO_BIN_EXE_tesatlas-hub");
const LIMIT: Duration = Duration::from_secs(90);
const PRODUCT_ID: u64 = 1_234_500_000_000_001;
const CODE: &str = "journey-code-0001";

fn now_s() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).expect("clock").as_secs()
}

#[derive(Default)]
struct Tesla {
    requests: Mutex<Vec<String>>,
    /// How long the token double holds its answer.
    token_delay_ms: AtomicU64,
}

impl Tesla {
    fn record(&self, line: String) {
        self.requests.lock().expect("requests").push(line);
    }

    fn count(&self, part: &str) -> usize {
        self.requests.lock().expect("requests").iter().filter(|line| line.contains(part)).count()
    }

    fn total(&self) -> usize {
        self.requests.lock().expect("requests").len()
    }
}

async fn token(State(tesla): State<Arc<Tesla>>) -> String {
    tesla.record("POST /oauth2/v3/token".to_owned());
    tokio::time::sleep(Duration::from_millis(tesla.token_delay_ms.load(Ordering::SeqCst))).await;
    let header = URL_SAFE_NO_PAD.encode(br#"{"alg":"none","typ":"JWT"}"#);
    let payload = URL_SAFE_NO_PAD.encode(
        format!(r#"{{"iss":"https://auth.tesla.com/oauth2/v3","exp":{},"aud":"journey"}}"#, now_s() + 86_400),
    );
    serde_json::json!({
        "access_token": format!("{header}.{payload}.c2lnbmF0dXJl"),
        "refresh_token": "journey-refresh-0001",
        "expires_in": 28_800,
        "token_type": "Bearer",
    })
    .to_string()
}

async fn products(State(tesla): State<Arc<Tesla>>) -> String {
    tesla.record("GET /api/1/products".to_owned());
    serde_json::json!({
        "response": [{
            "id": PRODUCT_ID,
            "vehicle_id": 1_234_500_001_u64,
            "vin": "5YJ3E1EA7KF530003",
            "state": "online",
            "display_name": "Journey car",
        }],
        "count": 1,
    })
    .to_string()
}

async fn vehicle(State(tesla): State<Arc<Tesla>>, uri: Uri) -> (StatusCode, String) {
    tesla.record(format!("GET {}", uri.path()));
    let body = if uri.path().ends_with("/vehicle_data") {
        serde_json::json!({"response": {"state": "online", "drive_state": {
            "timestamp": now_s() * 1000, "latitude": 47.4979, "longitude": 19.0402,
            "shift_state": null, "speed": null}}})
    } else {
        serde_json::json!({"response": {"id": PRODUCT_ID, "state": "online", "in_service": false}})
    };
    (StatusCode::OK, body.to_string())
}

struct Hub {
    tmp: TempDir,
    tesla: Arc<Tesla>,
    proxy: String,
    proxied: Arc<AtomicUsize>,
    _runtime: tokio::runtime::Runtime,
}

impl Hub {
    fn new(interval_seconds: u64) -> Self {
        let base = std::env::temp_dir();
        // Short enough for the operator socket path.
        let base = if base.as_os_str().len() <= 50 { base } else { "/tmp".into() };
        let tmp = TempDir::new_in(base).expect("temp dir");
        for dir in ["home", "data", "anchor", "claims"] {
            fs::create_dir(tmp.path().join(dir)).expect("dir");
            fs::set_permissions(tmp.path().join(dir), fs::Permissions::from_mode(0o700)).expect("private dir");
        }

        let proxy_listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let proxy = format!("http://{}", proxy_listener.local_addr().expect("address"));
        let proxied = Arc::new(AtomicUsize::new(0));
        let counter = proxied.clone();
        std::thread::spawn(move || {
            let mut held = Vec::new();
            for stream in proxy_listener.incoming().flatten() {
                counter.fetch_add(1, Ordering::SeqCst);
                held.push(stream);
            }
        });

        let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().expect("runtime");
        let tesla = Arc::new(Tesla::default());
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        listener.set_nonblocking(true).expect("nonblocking");
        let http: SocketAddr = listener.local_addr().expect("address");
        let router = Router::new()
            .route("/oauth2/v3/token", post(token))
            .route("/api/1/products", get(products))
            .route("/api/1/vehicles/{*rest}", get(vehicle))
            .with_state(tesla.clone());
        runtime.spawn(async move {
            let listener = tokio::net::TcpListener::from_std(listener).expect("listener");
            let _ = axum::serve(listener, router).await;
        });
        let stream_listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let stream = stream_listener.local_addr().expect("address");
        std::thread::spawn(move || {
            for connection in stream_listener.incoming().flatten() {
                drop(connection);
            }
        });

        let port = TcpListener::bind("127.0.0.1:0").expect("free port").local_addr().expect("address").port();
        let hub = Self { tmp, tesla, proxy, proxied, _runtime: runtime };
        let doubles = serde_json::json!({
            "anchorDir": hub.path("anchor"),
            "claimHome": hub.path("claims"),
            "tokenEndpoint": format!("http://{http}/oauth2/v3/token"),
            "ownerApiBase": format!("http://{http}/"),
            "streamEndpoint": format!("wss://{stream}/streaming/"),
        });
        fs::write(hub.path("doubles.json"), doubles.to_string()).expect("doubles");
        let config = format!(
            "data_dir = {:?}\nbind = \"127.0.0.1:{port}\"\n\n[collector]\nmode = \"always_on\"\ninterval_seconds = {interval_seconds}\n\n[geocoder]\nenabled = false\n\n[terrain]\nenabled = false\n",
            hub.path("data"),
        );
        fs::write(hub.path("config.toml"), config).expect("config");
        fs::set_permissions(hub.path("config.toml"), fs::Permissions::from_mode(0o600)).expect("config mode");
        hub
    }

    fn path(&self, name: &str) -> PathBuf {
        self.tmp.path().join(name)
    }

    fn command(&self, arguments: &[&str]) -> Command {
        let mut command = Command::new(BIN);
        command
            .arg("--config")
            .arg(self.path("config.toml"))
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

    /// The command with `stdin` sent and its standard input closed.
    fn start(&self, arguments: &[&str], stdin: &[u8]) -> Child {
        let mut child = self
            .command(arguments)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("binary starts");
        let _ = child.stdin.take().expect("stdin").write_all(stdin);
        child
    }

    fn run(&self, arguments: &[&str], stdin: &[u8]) -> Output {
        self.start(arguments, stdin).wait_with_output().expect("binary exits")
    }

    fn log(&self) -> String {
        ["serve.out", "serve.err"].iter().map(|name| fs::read_to_string(self.path(name)).unwrap_or_default()).collect()
    }

    /// The phase the running service reports, once it answers.
    fn phase(&self) -> Option<String> {
        let status = self.run(&["window", "status"], b"");
        let status: serde_json::Value = serde_json::from_slice(&status.stdout).ok()?;
        status["phase"].as_str().map(str::to_owned)
    }

    /// An always-on service with no login, once it holds its claim.
    fn serve_signed_out(&self) -> ServeChild {
        let initialised = self.run(&["init"], b"");
        assert!(initialised.status.success(), "{}", text(&initialised.stderr));
        let log = |name: &str| fs::File::create(self.path(name)).expect("log");
        let child = self.command(&["serve"]).stdin(Stdio::null()).stdout(log("serve.out")).stderr(log("serve.err")).spawn();
        let serve = ServeChild(child.expect("serve starts"));
        wait_for("open always-on service", || self.phase().as_deref() == Some("open"), || self.log());
        serve
    }

    /// `setup begin`, answering the line the browser would land on.
    fn begin(&self) -> String {
        let begun = self.run(&["setup", "begin"], b"");
        assert!(begun.status.success(), "{}", text(&begun.stderr));
        let answer: serde_json::Value = serde_json::from_slice(&begun.stdout).expect("JSON answer");
        let address = url::Url::parse(answer["authorizeUrl"].as_str().expect("address")).expect("URL");
        let state = address.query_pairs().find(|(key, _)| key == "state").expect("state").1.into_owned();
        format!("tesla://auth/callback?code={CODE}&state={state}\n")
    }
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn wait_for(what: &str, mut done: impl FnMut() -> bool, context: impl Fn() -> String) {
    let deadline = Instant::now() + LIMIT;
    while !done() {
        assert!(Instant::now() < deadline, "no {what}:\n{}", context());
        std::thread::sleep(Duration::from_millis(200));
    }
}

fn report(output: &Output) -> serde_json::Value {
    assert!(output.status.success(), "{}", text(&output.stderr));
    serde_json::from_slice(&output.stdout).expect("JSON answer")
}

#[test]
fn owner_sign_in_on_a_signed_out_always_on_hub_starts_collection() {
    let hub = Hub::new(300);
    let serve = hub.serve_signed_out();
    assert_eq!(hub.tesla.total(), 0, "a signed-out Hub asks for nothing");
    let returned = hub.begin();
    assert_eq!(hub.tesla.total(), 0, "a begin sends nothing");

    let done = hub.run(&["setup", "complete"], returned.as_bytes());
    let answer = report(&done);
    assert_eq!(answer["status"], "signed_in", "{answer}");
    assert_eq!(answer["vehiclesConfigured"], 1, "{answer}");
    assert!(answer.get("collectionCode").is_none(), "{answer}");
    wait_for("vehicle read", || hub.tesla.count("/vehicle_data") > 0, || hub.log());
    assert_eq!(hub.tesla.count("/oauth2/v3/token"), 1);

    serve.stop(LIMIT);
    let shown = format!("{}{}{}", hub.log(), text(&done.stdout), text(&done.stderr));
    for secret in [CODE, "journey-refresh-0001"] {
        assert!(!shown.contains(secret), "a secret reached an output or a log");
    }
    assert_eq!(hub.proxied.load(Ordering::SeqCst), 0, "nothing left the machine");
}

#[test]
fn owner_sign_in_completed_twice_at_once_sends_the_code_once() {
    let hub = Hub::new(300);
    let serve = hub.serve_signed_out();
    let returned = hub.begin();
    // Long enough for the second command to arrive during the exchange.
    hub.tesla.token_delay_ms.store(3_000, Ordering::SeqCst);

    let first = hub.start(&["setup", "complete"], returned.as_bytes());
    let second = hub.start(&["setup", "complete"], returned.as_bytes());
    let outputs = [first, second].map(|child| child.wait_with_output().expect("binary exits"));

    let (won, lost): (Vec<&Output>, Vec<&Output>) = outputs.iter().partition(|output| output.status.success());
    assert_eq!((won.len(), lost.len()), (1, 1), "{} | {}", text(&outputs[0].stderr), text(&outputs[1].stderr));
    assert_eq!(report(won[0])["status"], "signed_in");
    let refusal = text(&lost[0].stderr);
    assert!(refusal.contains("sign_in_busy") || refusal.contains("sign_in_state_used"), "{refusal}");
    assert!(!refusal.contains(CODE));
    assert_eq!(hub.tesla.count("/oauth2/v3/token"), 1);
    serve.stop(LIMIT);
}

#[test]
fn owner_sign_in_with_the_interval_at_zero_says_collection_stays_off() {
    let hub = Hub::new(0);
    let serve = hub.serve_signed_out();
    let returned = hub.begin();
    let answer = report(&hub.run(&["setup", "complete"], returned.as_bytes()));
    assert_eq!(answer["status"], "signed_in", "{answer}");
    assert_eq!(answer["collectionCode"], "collection_interval_unavailable", "{answer}");
    assert!(answer.get("collectionIntervalSeconds").is_none(), "{answer}");
    serve.stop(LIMIT);
    assert_eq!(hub.tesla.count("/vehicle_data"), 0, "no collector started");
}
