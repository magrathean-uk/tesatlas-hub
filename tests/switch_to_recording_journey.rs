// SPDX-License-Identifier: AGPL-3.0-only

//! The whole change from "the other recorder records, the Hub mirrors it" to
//! "the Hub records", and the way back, as
//! `docs/operations/switch-to-recording.md` orders it.
//!
//! **The real program** is the service binary: `lan-tls`, `migrate`, `serve`
//! and its API, `control pair`, `take-over-source-token`, `recording-check`,
//! `control sign-out`, the history refresh, the collector and the hand-back.
//! **The other recorder's database** is a real throwaway PostgreSQL server
//! with the synthetic data and the reader role of `fixtures/history-recorder`,
//! so both imports are real. The tools are the ones
//! `scripts/test-history-postgres.sh` finds, and they do not run as `root`.
//!
//! **Stand-ins**, compiled only into test builds (`journey-doubles`):
//! - Tesla: a loopback token endpoint, Owner API and stream; the refresh of the
//!   taken-over login goes to the same token endpoint;
//! - the login that the take-over reads from the recorder's database
//!   (`TESATLAS_HUB_SOURCE_TAKEOVER_DOUBLE`), so its check that no other client
//!   is connected does not run;
//! - a folder of the test's own for the service's claims and window anchor.
//!
//! **Also not the real thing:** the recorder program is this test writing to
//! PostgreSQL; the phone is an HTTPS client that pins the pairing link's
//! certificate; the Hub listens on loopback with the identity that
//! `lan-tls --listen-ip` makes for a private address; no systemd unit runs, so
//! "stop the Hub" is SIGTERM to `serve`. Every proxy variable points at a
//! counting endpoint that must stay untouched.
//!
//! **Commands taken from the pages** (not on a Mac): the renewal blocks of the
//! Debian guide in B3, with `ip`, `ss` and `systemctl` stood in for, and the
//! configuration step of "Go back". The listener then goes back to loopback,
//! with the renewed identity.
//!
//! **What runs where.** macOS refuses `mode = "always_on"`, so there the
//! switched Hub records inside a collection window, and `control sign-out` is
//! never run.
//!
//! | Test | macOS | Linux |
//! | --- | --- | --- |
//! | `journey_a_the_hub_mirrors_and_refuses_a_take_over` | yes | yes |
//! | `journey_b_the_switch_takes_the_login_over` | yes | yes |
//! | `journey_b_the_switched_hub_records_the_next_drive` | in a window | always-on |
//! | `journey_b_undo_before_recording_leaves_a_history_only_hub` | no | yes |
//! | `journey_c_the_way_back_loses_no_drive` | no | yes |
//! | `routes::journey_b_every_imported_drive_has_its_route_after_the_switch` | in a window | always-on |
//! | `routes::journey_b_a_take_over_is_refused_while_routes_wait` | in a window | always-on |
//! | `interrupted::journey_b_a_refused_take_over_loses_no_drive` | yes | yes |
//! | `interrupted::journey_b_a_drive_open_at_the_switch_goes_on` | in a window | always-on |
//! | `interrupted::journey_b_a_drive_open_at_the_switch_is_closed` | in a window | always-on |
//!
//! Each test starts from nothing and runs the earlier stages itself. A failure
//! names the step that broke in a line `JOURNEY FAILED IN STEP: ...`. They need
//! the PostgreSQL server tools, so a plain `cargo test` leaves them out. Run them
//! with `cargo test --locked --test switch_to_recording_journey -- --ignored`,
//! and one with its name at the end.
//! On Linux the way back refuses to run while a `tesatlas-hub.service` is
//! active on the machine, because `control sign-out` would act on it.
#![cfg(unix)]

#[path = "support/serve_child.rs"]
mod serve_child;
#[path = "support/switch_interrupted.rs"]
mod interrupted;
#[path = "support/switch_pages.rs"]
mod pages;
#[path = "support/switch_phone.rs"]
mod phone;
#[path = "support/switch_recorder.rs"]
mod recorder;
#[path = "support/switch_routes.rs"]
mod routes;
#[path = "support/switch_tesla.rs"]
mod tesla;

use std::{
    collections::BTreeMap,
    fs,
    io::Write as _,
    net::TcpListener,
    os::unix::fs::PermissionsExt as _,
    path::PathBuf,
    process::{Command, Output, Stdio},
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

use serde_json::Value;
use serve_child::ServeChild;
use sha2::{Digest as _, Sha256};

use recorder::Recorder;
use tesla::{Tesla, now_ms};

const BIN: &str = env!("CARGO_BIN_EXE_tesatlas-hub");
const LIMIT: Duration = Duration::from_secs(90);
/// The private address of the identity; nothing connects to it.
const LAN_IP: &str = "10.77.0.2";
/// Synthetic: the take-over double stands in for the database that would read them.
const ENCRYPTION_KEY: &str = "switch-journey-encryption-key-0001";
const SOURCE_REFRESH: &str = "switch-source-refresh-0001";

/// Names the step under way, and says so when it panics.
struct Step(&'static str);

impl Step {
    fn begin(name: &'static str) -> Self {
        eprintln!("step {name}");
        Self(name)
    }
}

impl Drop for Step {
    fn drop(&mut self) {
        if std::thread::panicking() {
            eprintln!("JOURNEY FAILED IN STEP: {}", self.0);
        }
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// History-only: the Hub mirrors the other recorder.
    Mirror,
    /// The Hub records: always-on, or on a Mac inside a collection window.
    Records,
}

/// The car's history as the paired phone reads it, by session id.
#[derive(Debug, Clone, PartialEq)]
struct History {
    drives: BTreeMap<String, Value>,
    charges: BTreeMap<String, Value>,
}

impl History {
    fn counts(&self) -> (usize, usize) {
        (self.drives.len(), self.charges.len())
    }

    /// Every session of `earlier` is here as it was.
    fn keeps(&self, earlier: &Self) {
        for (kind, before, after) in [("drive", &earlier.drives, &self.drives), ("charge", &earlier.charges, &self.charges)] {
            for (id, session) in before {
                assert_eq!(after.get(id), Some(session), "{kind} {id} changed or is lost");
            }
        }
    }

    /// The one drive that `earlier` does not hold.
    fn new_drive(&self, earlier: &Self) -> (&str, &Value) {
        let mut new = self.drives.iter().filter(|(id, _)| !earlier.drives.contains_key(*id));
        let (id, drive) = new.next().expect("a new drive");
        assert!(new.next().is_none(), "one new drive");
        (id, drive)
    }
}

fn integer(value: &Value, names: &[&str]) -> i64 {
    names
        .iter()
        .find_map(|name| value[*name].as_i64())
        .unwrap_or_else(|| panic!("no {names:?} in {value}"))
}

fn string(value: &Value, names: &[&str]) -> String {
    names
        .iter()
        .find_map(|name| value[*name].as_str().map(str::to_owned).or_else(|| value[*name].as_i64().map(|n| n.to_string())))
        .unwrap_or_else(|| panic!("no {names:?} in {value}"))
}

/// The one array of an answer.
fn array(value: &Value) -> &Vec<Value> {
    value
        .as_object()
        .and_then(|object| object.values().find_map(Value::as_array))
        .unwrap_or_else(|| panic!("no list in {value}"))
}

struct Journey {
    tmp: tempfile::TempDir,
    recorder: Recorder,
    tesla: Tesla,
    proxy: String,
    proxied: Arc<AtomicUsize>,
    port: u16,
    /// What `lan-tls` made: certificate, key and pin.
    identity: Option<(String, String, String)>,
    /// The paired phone's bearer and the car it sees.
    paired: Option<(String, String)>,
    runtime: tokio::runtime::Runtime,
}

impl Journey {
    fn new() -> Self {
        let base = std::env::temp_dir();
        // Short enough for the operator socket path.
        let base = if base.as_os_str().len() <= 50 { base } else { "/tmp".into() };
        let tmp = tempfile::TempDir::new_in(base).expect("temp dir");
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
        let tesla = Tesla::spawn(&runtime);
        let port = TcpListener::bind("127.0.0.1:0").expect("free port").local_addr().expect("address").port();
        let journey = Self {
            tmp,
            recorder: Recorder::start(),
            tesla,
            proxy,
            proxied,
            port,
            identity: None,
            paired: None,
            runtime,
        };
        let doubles = serde_json::json!({
            "anchorDir": journey.path("anchor"),
            "claimHome": journey.path("claims"),
            "tokenEndpoint": format!("http://{}/oauth2/v3/token", journey.tesla.http),
            "ownerApiBase": format!("http://{}/", journey.tesla.http),
            "streamEndpoint": format!("wss://{}/streaming/", journey.tesla.stream),
        });
        journey.private_file("doubles.json", doubles.to_string().as_bytes());
        journey.private_file("source-password", format!("{}\n", journey.recorder.password()).as_bytes());
        let login = serde_json::json!({"access": tesla::access_token(), "refresh": SOURCE_REFRESH});
        journey.private_file("source-login.json", login.to_string().as_bytes());
        journey
    }

    fn path(&self, name: &str) -> PathBuf {
        self.tmp.path().join(name)
    }

    fn private_file(&self, name: &str, bytes: &[u8]) {
        fs::write(self.path(name), bytes).expect(name);
        fs::set_permissions(self.path(name), fs::Permissions::from_mode(0o600)).expect("private file");
    }

    /// Writes the configuration of `mode`. Only the collector and the import
    /// source differ: the address and the identity the phone pinned stay.
    fn configure(&self, mode: Mode) {
        let (certificate, key, _) = self.identity.as_ref().expect("identity");
        let port = self.port;
        let mut config = format!(
            "data_dir = {:?}\nbind = \"127.0.0.1:{port}\"\n\n\
             [tls]\ncertificate_path = {certificate:?}\nprivate_key_path = {key:?}\n\
             public_url = \"https://127.0.0.1:{port}/\"\n\n[geocoder]\nenabled = false\n\n[terrain]\nenabled = false\n\n",
            self.path("data"),
        );
        config.push_str(match mode {
            Mode::Mirror => {
                "[collector]\ninterval_seconds = 0\n\n[collector.legacy_auth]\nenabled = false\n\n\
                 [import_source]\nmode = \"history-only\"\n"
            }
            // The short polls are the test's; an owner sets the interval alone.
            Mode::Records => {
                "[collector]\ninterval_seconds = 30\ndriving_poll_milliseconds = 1000\n\
                 online_poll_seconds = 1\nsleeping_poll_seconds = 1\nsuspended_poll_seconds = 1\n"
            }
        });
        if mode == Mode::Records && cfg!(not(target_os = "macos")) {
            config.push_str("mode = \"always_on\"\n");
        }
        self.private_file("config.toml", config.as_bytes());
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

    fn run_with(&self, mut command: Command, stdin: &[u8]) -> Output {
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("binary starts");
        let _ = child.stdin.take().expect("stdin").write_all(stdin);
        child.wait_with_output().expect("binary exits")
    }

    fn run(&self, arguments: &[&str]) -> Output {
        self.run_with(self.command(arguments), b"")
    }

    /// The JSON answer of a successful command, after any log lines.
    fn answer(&self, output: &Output) -> Value {
        assert!(output.status.success(), "{}{}", text(&output.stdout), text(&output.stderr));
        let stdout = text(&output.stdout);
        let lines: Vec<&str> = stdout.lines().collect();
        (0..lines.len())
            .rev()
            .filter(|start| lines[*start].starts_with('{'))
            .find_map(|start| serde_json::from_str(&lines[start..].join("\n")).ok())
            .unwrap_or_else(|| panic!("no JSON answer: {stdout}"))
    }

    fn import(&self) -> Value {
        let output = self.run(&[
            "migrate",
            "--source",
            &self.recorder.url(),
            "--car-id",
            "101",
            "--postgres-password-file",
            self.path("source-password").to_str().expect("UTF-8"),
            "--online-snapshot",
            "--history-only",
            "--accept-schema-evidence",
        ]);
        let answer = self.answer(&output);
        assert_eq!(answer["status"], "imported", "{answer}");
        answer
    }

    fn take_over(&self) -> Output {
        self.take_over_with(&[])
    }

    fn take_over_with(&self, more: &[&str]) -> Output {
        let mut command = self.command(&[
            "take-over-source-token",
            "--source",
            &self.recorder.url(),
            "--accept-source-stopped",
        ]);
        command.args(more);
        command.env("TESATLAS_HUB_SOURCE_TAKEOVER_DOUBLE", self.path("source-login.json"));
        let input = serde_json::json!({"postgresPassword": self.recorder.password(), "encryptionKey": ENCRYPTION_KEY});
        self.run_with(command, input.to_string().as_bytes())
    }

    fn log(&self) -> String {
        fs::read_to_string(self.path("serve.log")).unwrap_or_default()
    }

    fn serve(&self) -> ServeChild {
        let log = fs::File::create(self.path("serve.log")).expect("log");
        let child = self
            .command(&["serve"])
            .stdin(Stdio::null())
            .stdout(log.try_clone().expect("log"))
            .stderr(log)
            .spawn()
            .expect("serve starts");
        let mut serve = ServeChild(child);
        let client = phone::client(&self.identity.as_ref().expect("identity").2);
        let url = format!("https://127.0.0.1:{}/healthz", self.port);
        wait_for(
            "healthy service",
            || {
                assert!(serve.try_wait().expect("serve state").is_none(), "serve exited:\n{}", self.log());
                self.runtime.block_on(async { client.get(&url).send().await.is_ok_and(|reply| reply.status().is_success()) })
            },
            || self.log(),
        );
        serve
    }

    fn get(&self, path: &str) -> Value {
        let (status, body) = self.fetch(path);
        assert!(status.is_success(), "{path}: {status} {}\n{}", text(&body), self.log());
        serde_json::from_slice(&body).expect("JSON body")
    }

    /// The paired phone's request, whatever it answers.
    fn fetch(&self, path: &str) -> (reqwest::StatusCode, Vec<u8>) {
        let (bearer, _) = self.paired.as_ref().expect("a paired phone");
        let client = phone::client(&self.identity.as_ref().expect("identity").2);
        let url = format!("https://127.0.0.1:{}{path}", self.port);
        self.runtime.block_on(async {
            let reply = client.get(&url).bearer_auth(bearer).send().await.expect("the phone's request");
            (reply.status(), reply.bytes().await.expect("body").to_vec())
        })
    }

    /// The paired phone sees one car.
    fn one_car(&self) -> String {
        let answer = self.get("/v1/vehicles");
        let cars = array(&answer);
        assert_eq!(cars.len(), 1, "one car: {answer}");
        string(&cars[0], &["vehicle_id", "id"])
    }

    fn history(&self) -> History {
        let car = self.one_car();
        assert_eq!(car, self.paired.as_ref().expect("a paired phone").1, "the same car as before");
        let list = |kind: &str| {
            let answer = self.get(&format!("/v1/vehicles/{car}/{kind}?limit=500"));
            array(&answer).iter().map(|item| (string(item, &["id", "drive_id", "charge_id"]), item.clone())).collect()
        };
        History { drives: list("drives"), charges: list("charges") }
    }

    fn await_history(&self, what: &str, drives: usize, charges: usize) -> History {
        let mut seen = self.history();
        wait_for(
            what,
            || {
                seen = self.history();
                seen.counts() == (drives, charges)
            },
            || format!("{:?}\n{}", self.history().counts(), self.log()),
        );
        seen
    }

    /// Pairs the phone with the serving Hub, as the app claims a link.
    fn pair(&mut self) {
        let invitation = self.answer(&self.run(&["control", "pair", "--json", "--label", "journey phone"]));
        assert_eq!(invitation["tlsPin"].as_str(), self.identity.as_ref().map(|identity| identity.2.as_str()));
        let query: BTreeMap<String, String> =
            url::Url::parse(invitation["pairingUri"].as_str().expect("link")).expect("URL").query_pairs().into_owned().collect();
        let client = phone::client(&query["tls_pin"]);
        let url = format!("{}v1/pairings/{}/claim", query["endpoint"], query["pairing_id"]);
        let body = serde_json::json!({"secret": query["secret"], "device_name": "journey phone"});
        let claim: Value = self.runtime.block_on(async {
            let reply = client.post(&url).json(&body).send().await.expect("claim");
            assert!(reply.status().is_success(), "claim: {}", reply.status());
            serde_json::from_slice(&reply.bytes().await.expect("body")).expect("JSON body")
        });
        self.paired = Some((claim["access_token"].as_str().expect("bearer").to_owned(), String::new()));
        let car = self.one_car();
        self.paired.as_mut().expect("a paired phone").1 = car;
    }

    fn nothing_left_the_machine(&self) {
        assert_eq!(self.proxied.load(Ordering::SeqCst), 0, "a request left the machine");
    }

    /// Stage A: a history-only Hub with the imported history, its private
    /// identity and a paired phone, following the recorder.
    fn mirror(&mut self) -> History {
        let (serve, first) = self.mirror_and_pair();
        let step = Step::begin("A4 the mirror follows the recorder");
        self.recorder.load("two-car-advance.sql");
        let mirrored = self.await_history("the recorder's new drive and charge", 2, 2);
        mirrored.keeps(&first);
        serve.stop(LIMIT);
        drop(step);
        assert_eq!(self.tesla.requests(), 0, "a mirror asks Tesla for nothing");
        mirrored
    }

    /// Stages A1 to A3: the serving mirror, with the recorder's second drive
    /// still open.
    fn mirror_and_pair(&mut self) -> (ServeChild, History) {
        let step = Step::begin("A1 lan-tls --listen-ip makes the identity of a history-only Hub");
        // A first configuration without TLS, for the command to read.
        self.private_file(
            "config.toml",
            format!(
                "data_dir = {:?}\nbind = \"127.0.0.1:{}\"\n[collector]\ninterval_seconds = 0\n\
                 [collector.legacy_auth]\nenabled = false\n[geocoder]\nenabled = false\n\
                 [terrain]\nenabled = false\n[import_source]\nmode = \"history-only\"\n",
                self.path("data"),
                self.port
            )
            .as_bytes(),
        );
        let made = self.answer(&self.run(&["lan-tls", "--listen-ip", LAN_IP, "--identity-only"]));
        let field = |name: &str| made[name].as_str().expect("lan-tls field").to_owned();
        self.identity = Some((field("certificatePath"), field("privateKeyPath"), field("tlsPin")));
        self.configure(Mode::Mirror);
        drop(step);

        let step = Step::begin("A2 import the recorder's history");
        self.import();
        drop(step);

        let step = Step::begin("A3 serve the imported history and pair a phone");
        let serve = self.serve();
        self.pair();
        // Car 101 has one finished drive and charge; its second drive is open.
        let first = self.history();
        assert_eq!(first.counts(), (1, 1), "{first:?}");
        drop(step);
        (serve, first)
    }

    /// Every file below the data folder with its digest.
    fn data_snapshot(&self) -> BTreeMap<PathBuf, Vec<u8>> {
        let mut files = BTreeMap::new();
        let mut folders = vec![self.path("data")];
        while let Some(folder) = folders.pop() {
            for entry in fs::read_dir(folder).expect("data folder") {
                let entry = entry.expect("entry");
                if entry.file_type().expect("type").is_dir() {
                    folders.push(entry.path());
                } else {
                    files.insert(entry.path(), Sha256::digest(fs::read(entry.path()).expect("file")).to_vec());
                }
            }
        }
        files
    }

    fn take_over_is_refused_while_history_only(&self) {
        let _step = Step::begin("A5 a take-over is refused while history-only and changes nothing");
        let before = self.data_snapshot();
        let refused = self.take_over();
        assert!(!refused.status.success(), "{}", text(&refused.stdout));
        assert!(text(&refused.stderr).contains("history_only_hub"), "{}", text(&refused.stderr));
        assert!(!text(&refused.stderr).contains(SOURCE_REFRESH));
        assert!(self.data_snapshot() == before, "a refused take-over changed the data folder");
        assert_eq!(self.tesla.requests(), 0);
    }

    /// Stage B up to the start: the last import, the routes of its drives, the
    /// new configuration and the take-over. The Hub is stopped before and after.
    fn switch(&mut self) {
        let step = Step::begin("B1 the last import, with the recorder and the Hub stopped");
        self.import();
        drop(step);

        let step = Step::begin("B1b fetch the routes of the last import, with the recorder still stopped");
        self.fetch_routes();
        drop(step);

        let step = Step::begin("B2 change the configuration and take the login over");
        // The copy of step 4, which "Go back" uses.
        self.private_file("config.history-only.toml", &fs::read(self.path("config.toml")).expect("configuration"));
        self.configure(Mode::Records);
        // The new configuration loads and records, before anything is taken over.
        let check: Value = serde_json::from_slice(&self.run(&["recording-check"]).stdout).expect("JSON answer");
        let reasons = check["reasons"].as_array().expect("reasons");
        for refused in ["config_unreadable", "collection_disabled"] {
            assert!(!reasons.iter().any(|reason| reason == refused), "{check}");
        }
        let answer = self.answer(&self.take_over());
        assert_eq!(answer["status"], "taken_over", "{answer}");
        let first_refresh = if cfg!(target_os = "macos") { "next_window" } else { "collector_start" };
        assert_eq!(answer["firstRefresh"], first_refresh, "{answer}");
        assert_eq!(answer["refreshProgress"], "none_sent", "{answer}");
        drop(step);

        let _step = Step::begin("B3 the phone certificate can still be renewed");
        if cfg!(target_os = "macos") {
            // A Mac Hub that records keeps `--host`.
            let renewed = self.run(&["lan-tls", "--listen-ip", LAN_IP, "--identity-only", "--renew"]);
            assert!(!renewed.status.success());
            assert!(text(&renewed.stderr).contains("--host"), "{}", text(&renewed.stderr));
        } else {
            self.renew_by_the_page();
        }
        assert_eq!(self.tesla.requests(), 0, "nothing is sent before the start");
    }

    /// On a Mac the switched Hub records inside a window only.
    fn open_window(&self) {
        if cfg!(not(target_os = "macos")) {
            return;
        }
        use tesatlas_hub::collection::window::{IssueRequest, Issuer, MemoryAnchor, SystemClock};
        let host_id = tesatlas_hub::runtime::operator::host::this_host_id().expect("host id");
        let issuer = Issuer::new(&self.path("issuer"), &host_id, Arc::new(MemoryAnchor::new()), Arc::new(SystemClock::new()));
        let key = self.path("issuer.key");
        let trust = self.path("trust.json");
        wait_for("operator channel", || self.run(&["window", "status"]).status.success(), || self.log());
        fs::write(&trust, issuer.init(&key).expect("issuer").to_bytes().expect("trust bytes")).expect("trust file");
        self.answer(&self.run(&["window", "trust", trust.to_str().expect("path")]));
        let now = now_ms() / 1000;
        let grant = self.path("grant.json");
        issuer
            .issue(
                &key,
                &IssueRequest {
                    host_id,
                    starts_at: now - 1,
                    expires_at: now + 3_600,
                    approver: "G".to_owned(),
                    reason: "switch journey".to_owned(),
                    approval_ref: "switch-journey".to_owned(),
                },
                &grant,
            )
            .expect("grant");
        let opened = self.answer(&self.run(&["window", "open", "--grant", grant.to_str().expect("path")]));
        assert_eq!(opened["phase"], "open", "{opened}");
    }

    /// Stage B's start: the switched Hub serves the same history to the same
    /// phone and reads the car.
    fn start_recording(&self, mirrored: &History) -> ServeChild {
        let _step = Step::begin("B4 start the recording Hub: same car, same history, same phone");
        let serve = self.serve();
        self.open_window();
        wait_for("vehicle read", || self.tesla.reads() > 0, || self.log());
        assert_eq!(self.tesla.count("/oauth2/v3/token"), 1, "the taken-over login is refreshed once");
        assert_eq!(&self.history(), mirrored, "the imported history is unchanged");
        let status = self.answer(&self.run(&["status"]));
        assert_eq!(status["legacyCredentials"]["refreshProgress"], "completed", "{status}");
        let mut check = Value::Null;
        wait_for(
            "recording-check verdict",
            || {
                let output = self.run(&["recording-check"]);
                check = serde_json::from_slice(&output.stdout).expect("JSON answer");
                cfg!(target_os = "macos") || check["recording"] == "ok"
            },
            || self.log(),
        );
        if cfg!(target_os = "macos") {
            assert_eq!(check["reasons"], serde_json::json!(["not_always_on"]), "{check}");
        }
        serve
    }

    /// Drives until the car was read `reads` more times.
    fn drive(&self, reads: usize) {
        self.tesla.forget_driven();
        self.tesla.drive(true);
        wait_for("reads of a drive", || self.tesla.driven().len() >= reads, || self.log());
    }

    /// Stage B's proof: a drive that the Hub records joins the imported car.
    fn record_a_drive(&self, mirrored: &History) -> History {
        let _step = Step::begin("B5 a new drive joins the imported car");
        self.drive(6);
        self.tesla.drive(false);
        let recorded = self.await_history("the new drive", mirrored.drives.len() + 1, mirrored.charges.len());
        recorded.keeps(mirrored);
        recorded
    }

    #[cfg(not(target_os = "macos"))]
    fn sign_out(&self) -> Value {
        let unit = Command::new("/bin/systemctl").args(["is-active", "tesatlas-hub.service"]).output();
        assert!(
            !unit.is_ok_and(|unit| ["active", "activating", "deactivating", "reloading"].contains(&text(&unit.stdout).trim())),
            "a tesatlas-hub.service runs on this machine; sign-out would act on it"
        );
        let answer = self.answer(&self.run(&["control", "sign-out"]));
        assert_eq!(answer["status"], "signed_out", "{answer}");
        answer
    }
}

#[test]
#[ignore = "needs the PostgreSQL server tools and an account other than root"]
fn journey_a_the_hub_mirrors_and_refuses_a_take_over() {
    let mut journey = Journey::new();
    journey.mirror();
    journey.take_over_is_refused_while_history_only();
    journey.nothing_left_the_machine();
}

#[test]
#[ignore = "needs the PostgreSQL server tools and an account other than root"]
fn journey_b_the_switch_takes_the_login_over() {
    let mut journey = Journey::new();
    journey.mirror();
    journey.switch();
    journey.nothing_left_the_machine();
}

#[test]
#[ignore = "needs the PostgreSQL server tools and an account other than root"]
fn journey_b_the_switched_hub_records_the_next_drive() {
    let mut journey = Journey::new();
    let mirrored = journey.mirror();
    journey.switch();
    let serve = journey.start_recording(&mirrored);
    journey.record_a_drive(&mirrored);
    serve.stop(LIMIT);
    journey.nothing_left_the_machine();
}

/// Step B undone before always-on recording started. Not on a Mac, which has no
/// always-on collection.
#[cfg(not(target_os = "macos"))]
#[test]
#[ignore = "needs the PostgreSQL server tools and an account other than root"]
fn journey_b_undo_before_recording_leaves_a_history_only_hub() {
    let mut journey = Journey::new();
    let mirrored = journey.mirror();
    journey.switch();

    let step = Step::begin("B-undo sign out before the first start: the login is unused");
    let answer = journey.sign_out();
    assert_eq!(answer["sourceLogin"], "not_refreshed", "{answer}");
    drop(step);

    let step = Step::begin("B-undo history-only again, serving the same history");
    journey.go_back_by_the_page();
    let serve = journey.serve();
    assert_eq!(journey.history(), mirrored);
    drop(step);

    let _step = Step::begin("B-undo the recorder starts again and the mirror follows it");
    journey.recorder.psql("recorder", interrupted::ANOTHER_DRIVE);
    journey.await_history("the recorder's next drive", mirrored.drives.len() + 1, mirrored.charges.len()).keeps(&mirrored);
    serve.stop(LIMIT);
    assert_eq!(journey.tesla.requests(), 0, "nothing was ever sent to Tesla");
    journey.nothing_left_the_machine();
}

/// Not on a Mac, for the same reasons.
#[cfg(not(target_os = "macos"))]
#[test]
#[ignore = "needs the PostgreSQL server tools and an account other than root"]
fn journey_c_the_way_back_loses_no_drive() {
    let mut journey = Journey::new();
    let mirrored = journey.mirror();
    journey.switch();
    let serve = journey.start_recording(&mirrored);
    let recorded = journey.record_a_drive(&mirrored);

    let step = Step::begin("C1 stop the Hub while a drive is open");
    journey.drive(6);
    assert_eq!(journey.history(), recorded, "an open drive is not listed");
    serve.stop(LIMIT);
    let samples = journey.tesla.driven();
    journey.tesla.drive(false);
    // So that the drive's end cannot be taken for the time of the hand-back.
    std::thread::sleep(Duration::from_secs(5));
    let stopped_at = now_ms();
    drop(step);

    let step = Step::begin("C2 sign out while the configuration still records");
    let answer = journey.sign_out();
    assert_eq!(answer["sourceLogin"], "may_be_spent", "{answer}");
    drop(step);

    let step = Step::begin("C3 one history-only start hands the recording back");
    journey.go_back_by_the_page();
    let requests = journey.tesla.requests();
    let serve = journey.serve();
    assert!(journey.log().contains("always-on recording handed back"), "{}", journey.log());
    let handed_back = journey.await_history("the closed drive", recorded.drives.len() + 1, recorded.charges.len());
    handed_back.keeps(&recorded);
    drop(step);

    let step = Step::begin("C4 the open drive is closed at its last sample and readable");
    let car = journey.one_car();
    let (id, drive) = handed_back.new_drive(&recorded);
    let ended = integer(drive, &["end_date_ms", "ended_at_ms"]);
    assert!(ended < stopped_at, "closed at {ended}, not at the last sample: {drive}");
    // The last read may have been cut off by the stop.
    assert!(samples.iter().rev().take(2).any(|at| *at == ended), "{ended} of {samples:?}");
    let positions = journey.get(&format!("/v1/vehicles/{car}/drives/{id}/positions?limit=2048"));
    let last = array(&positions).iter().map(|p| integer(p, &["date_ms", "recorded_at_ms", "timestamp_ms"])).max();
    assert_eq!(last, Some(ended), "{positions}");
    assert_eq!(journey.tesla.requests(), requests, "a history-only Hub asks Tesla for nothing");
    drop(step);

    let step = Step::begin("C5 the recorder starts again and the mirror follows it");
    journey.recorder.psql(
        "recorder",
        "INSERT INTO public.drives (id, car_id, start_date, start_km) VALUES (1103, 101, (now() AT TIME ZONE 'utc')::timestamp(0), 300.0);
         INSERT INTO public.positions (id, car_id, drive_id, date, latitude, longitude, odometer) VALUES
             (1305, 101, 1103, (now() AT TIME ZONE 'utc')::timestamp(0), -38.040000, -15.010000, 300.0),
             (1306, 101, 1103, (now() AT TIME ZONE 'utc')::timestamp(0) + INTERVAL '10 minutes', -38.050000, -15.012000, 308.0);
         UPDATE public.drives SET end_date = start_date + INTERVAL '10 minutes', start_position_id = 1305,
             end_position_id = 1306, end_km = 308.0, distance = 8.0, duration_min = 10 WHERE id = 1103;",
    );
    let resumed = journey.await_history("the recorder's next drive", handed_back.drives.len() + 1, handed_back.charges.len());
    resumed.keeps(&handed_back);
    serve.stop(LIMIT);
    drop(step);

    let _step = Step::begin("C6 an import by hand works again and loses no session");
    journey.import();
    let serve = journey.serve();
    let imported = journey.history();
    assert_eq!(imported.counts(), resumed.counts(), "{imported:?}");
    imported.keeps(&resumed);
    serve.stop(LIMIT);
    journey.nothing_left_the_machine();
}
