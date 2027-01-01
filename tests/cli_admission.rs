// SPDX-License-Identifier: AGPL-3.0-only
#![cfg(unix)]

//! The built binary's admission boundary (M02-T10; design section 9, ruling
//! R5). Removed inputs are rejected by the parser; `setup`, the window verbs
//! and credential recovery refuse `service_not_running` before they read a
//! secret path or standard input and with no network connection, and so does
//! the Fleet sign-in (`setup-fleet`, M09-T09); Fleet telemetry push is refused
//! `provider_parked`; import waits for the window to close; and the
//! service's window authority is what opens the process-wide egress gate. A
//! listener of another program on the socket is not the service and receives
//! nothing.
//!
//! Secret paths sit inside a mode-000 directory, so a command that tried to
//! read one would fail with an I/O error instead of its policy code. A
//! counting loopback listener is named as every proxy the child could use; it
//! must see no connection.

#[path = "support/serve_child.rs"]
mod serve_child;
use serve_child::ServeChild;

use std::{
    fs,
    io::{Read, Write},
    net::TcpListener,
    os::unix::{fs::PermissionsExt, net::UnixListener},
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    thread::JoinHandle,
    time::Duration,
};

use tempfile::TempDir;

const BIN: &str = env!("CARGO_BIN_EXE_tesatlas-hub");

#[test]
fn an_aborted_journey_stops_and_reaps_its_child() {
    use rustix::process::{Pid, Signal, WaitOptions, kill_process, waitpid};
    let child = Command::new("/bin/sleep").arg("30").spawn().unwrap();
    let pid = Pid::from_raw(child.id() as i32).unwrap();
    let failed = std::panic::catch_unwind(move || {
        let _serve = ServeChild(child);
        panic!("synthetic failure before the service is ready");
    });
    assert!(failed.is_err());
    let reaped = waitpid(Some(pid), WaitOptions::NOHANG);
    if matches!(reaped, Ok(None)) {
        let _ = kill_process(pid, Signal::KILL);
        let _ = waitpid(Some(pid), WaitOptions::empty());
    }
    assert!(matches!(reaped, Err(rustix::io::Errno::CHILD)));
}

/// A stand-in for the service: it ends with `status` on SIGTERM. Returned once
/// it has set its handler, so that the signal cannot arrive too early.
fn stand_in_service(status: i32) -> ServeChild {
    let child = Command::new("/bin/sh")
        .arg("-c")
        .arg(format!("trap 'exit {status}' TERM; echo ready; while :; do sleep 0.1; done"))
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut serve = ServeChild(child);
    let mut ready = [0; 6];
    serve.0.stdout.as_mut().unwrap().read_exact(&mut ready).unwrap();
    assert_eq!(&ready, b"ready\n");
    serve
}

#[test]
fn stopping_a_journey_fails_when_its_child_ended_early_or_uncleanly() {
    let limit = Duration::from_secs(5);
    let unclean = stand_in_service(3);
    assert!(std::panic::catch_unwind(move || unclean.stop(limit)).is_err());

    let mut ended = ServeChild(Command::new("/bin/sh").args(["-c", "exit 0"]).spawn().unwrap());
    while ended.try_wait().unwrap().is_none() {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(std::panic::catch_unwind(move || ended.stop(limit)).is_err());
}

#[test]
fn a_stopped_journey_has_already_reaped_its_child() {
    let serve = stand_in_service(0);
    let pid = serve.pid();
    serve.stop(Duration::from_secs(5));
    assert!(matches!(
        rustix::process::waitpid(Some(pid), rustix::process::WaitOptions::NOHANG),
        Err(rustix::io::Errno::CHILD)
    ));
}

/// A temporary directory short enough for a Unix socket path.
fn short_tempdir() -> TempDir {
    let base = std::env::temp_dir();
    if base.as_os_str().len() <= 50 {
        TempDir::new_in(base).expect("temp dir")
    } else {
        TempDir::new_in("/tmp").expect("temp dir")
    }
}

/// Counts TCP connections; it never answers.
struct CountingEndpoint {
    address: String,
    accepted: Arc<AtomicUsize>,
}

impl CountingEndpoint {
    fn spawn() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let address = format!("http://{}", listener.local_addr().expect("address"));
        let accepted = Arc::new(AtomicUsize::new(0));
        let counter = accepted.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                if stream.is_ok() {
                    counter.fetch_add(1, Ordering::SeqCst);
                }
            }
        });
        Self { address, accepted }
    }

    fn connections(&self) -> usize {
        self.accepted.load(Ordering::SeqCst)
    }
}

struct Hub {
    tmp: TempDir,
    endpoint: CountingEndpoint,
}

impl Hub {
    fn new() -> Self {
        let tmp = short_tempdir();
        for dir in ["home", "sealed"] {
            fs::create_dir(tmp.path().join(dir)).expect("dir");
        }
        fs::set_permissions(tmp.path().join("home"), fs::Permissions::from_mode(0o700))
            .expect("home mode");
        let config = format!(
            "data_dir = {:?}\nbind = '127.0.0.1:18443'\n[collector]\ninterval_seconds = 0\n",
            tmp.path().join("data")
        );
        fs::write(tmp.path().join("config.toml"), config).expect("config");
        fs::set_permissions(tmp.path().join("config.toml"), fs::Permissions::from_mode(0o600))
            .expect("config mode");
        Self {
            tmp,
            endpoint: CountingEndpoint::spawn(),
        }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.tmp.path().join(name)
    }

    fn data(&self) -> PathBuf {
        self.path("data")
    }

    /// A path inside the sealed directory: unreadable while sealed.
    fn secret(&self, name: &str) -> String {
        self.path("sealed").join(name).to_str().expect("path").to_owned()
    }

    fn seal(&self, sealed: bool) {
        let mode = if sealed { 0o000 } else { 0o700 };
        fs::set_permissions(self.path("sealed"), fs::Permissions::from_mode(mode)).expect("seal");
    }

    fn run(&self, arguments: &[&str], stdin: &[u8]) -> Output {
        self.run_with(arguments, stdin, &[])
    }

    fn run_with(&self, arguments: &[&str], stdin: &[u8], envs: &[(&str, &Path)]) -> Output {
        self.run_at(&self.path("config.toml"), arguments, stdin, envs)
    }

    fn command_at(&self, config: &Path, arguments: &[&str], envs: &[(&str, &Path)]) -> Command {
        let mut command = Command::new(BIN);
        command
            .arg("--config")
            .arg(config)
            .args(arguments)
            .env_clear()
            .envs(envs.iter().copied())
            .env("HOME", self.path("home"))
            .env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin")
            .env("TMPDIR", self.tmp.path())
            .env("RUST_LOG", "off")
            .env("HTTP_PROXY", &self.endpoint.address)
            .env("HTTPS_PROXY", &self.endpoint.address)
            .env("ALL_PROXY", &self.endpoint.address)
            .env("http_proxy", &self.endpoint.address)
            .env("https_proxy", &self.endpoint.address)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        command
    }

    /// [`Self::run_with`] with the configuration at `config`.
    fn run_at(&self, config: &Path, arguments: &[&str], stdin: &[u8], envs: &[(&str, &Path)]) -> Output {
        let mut child = self.command_at(config, arguments, envs).spawn().expect("binary starts");
        {
            let mut input = child.stdin.take().expect("stdin");
            let _ = input.write_all(stdin);
        }
        child.wait_with_output().expect("binary exits")
    }
}

impl Drop for Hub {
    fn drop(&mut self) {
        self.seal(false);
    }
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

// A failed expectation must not echo input, paths or raw process output.
// Keep the call site and expected public code for diagnosis.
#[track_caller]
fn assert_refused(output: &Output, code: &str) {
    let text = stderr(output);
    assert_eq!(output.status.code(), Some(1), "expected refusal {code}");
    assert!(text.contains(&format!("{code}: ")), "missing refusal {code}");
    for io in ["Permission denied", "No such file", "os error"] {
        assert!(!text.contains(io), "unexpected filesystem error before {code}");
    }
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn shutdown_budget_serving_without_pending_publications_exits_cleanly() {
    use std::time::Instant;
    use tesatlas_hub::runtime::shutdown::{SHUTDOWN_TOTAL, TEARDOWN_RESERVE};

    tesatlas_hub::crypto::install_default_provider();
    let client = reqwest::Client::builder().no_proxy().build().expect("HTTP client");
    for mode in ["always_on", "windows"] {
        let hub = Hub::new();
        let address = TcpListener::bind("127.0.0.1:0")
            .expect("loopback port")
            .local_addr()
            .expect("address");
        let config = format!(
            "data_dir = {:?}\nbind = \"{address}\"\n[collector]\nmode = {mode:?}\ninterval_seconds = 0\n\
             [collector.legacy_auth]\nenabled = false\n[geocoder]\nenabled = false\n[terrain]\nenabled = false\n",
            hub.data(),
        );
        fs::write(hub.path("config.toml"), config).expect("config");
        let log = hub.path("serve.log");
        let output = fs::File::create(&log).expect("serve log");
        let child = Command::new(BIN)
            .arg("--config")
            .arg(hub.path("config.toml"))
            .arg("serve")
            .env_clear()
            .env("HOME", hub.path("home"))
            .env("TMPDIR", hub.tmp.path())
            .env("RUST_LOG", "info")
            .stdin(Stdio::null())
            .stdout(output.try_clone().expect("log"))
            .stderr(output)
            .spawn()
            .expect("serve");
        let mut serve = ServeChild(child);
        let checked = async {
            let started = Instant::now();
            loop {
                if let Some(status) = serve.try_wait().map_err(|e| e.to_string())? {
                    return Err(format!("serve exited during startup with {status}"));
                }
                if client.get(format!("http://{address}/healthz"))
                    .timeout(Duration::from_millis(250))
                    .send().await.is_ok_and(|reply| reply.status().is_success())
                {
                    break;
                }
                if started.elapsed() >= Duration::from_secs(15) {
                    return Err("serve never became healthy".to_owned());
                }
                tokio::time::sleep(Duration::from_millis(25)).await;
            }
            let pid = serve.pid();
            let stopped = Instant::now();
            rustix::process::kill_process(pid, rustix::process::Signal::TERM)
                .map_err(|e| e.to_string())?;
            loop {
                if let Some(status) = serve.try_wait().map_err(|e| e.to_string())? {
                    return if status.success() { Ok(()) } else { Err(format!("serve exited with {status}")) };
                }
                if stopped.elapsed() >= SHUTDOWN_TOTAL - TEARDOWN_RESERVE {
                    return Err("serve did not stop within the work budget".to_owned());
                }
                tokio::time::sleep(Duration::from_millis(25)).await;
            }
        }.await;
        drop(serve);
        let log = fs::read_to_string(log).expect("serve log");
        assert!(checked.is_ok(), "{mode}: {checked:?}\n{log}");
        assert!(log.contains("Hub serve stopped cleanly"), "{mode}: {log}");
    }
}

const TOKENS: &[u8] = br#"{"accessToken":"access-0001","refreshToken":"refresh-0001"}"#;

#[test]
fn source_credential_disabled_removed_inputs_are_rejected_by_the_parser() {
    let hub = Hub::new();
    hub.seal(true);
    let key = hub.secret("key");
    let migrate = [
        "migrate", "--source", "postgresql://reader@127.0.0.1:9/sourcedb", "--car-id", "1",
        "--postgres-password-file", &key, "--accept-schema-evidence",
    ];
    let mut cases: Vec<Vec<&str>> = vec![
        vec!["setup", "--tokens-stdin"],
        vec!["setup", "--sign-in"],
        vec!["setup", "--access-token-file", &key, "--refresh-token-file", &key],
        vec!["setup-fleet", "--sign-in"],
        vec!["setup-fleet", "begin", "--all-vehicles"],
        vec!["setup-fleet", "--client-secret", &key],
        vec!["setup-fleet", "--access-token-file", &key],
        vec!["setup-fleet", "register", "--all-vehicles"],
        vec!["setup-fleet", "register", "--client-secret", &key],
        vec!["setup-fleet", "public-key", "--output", &key, "--vehicle-id", "7"],
        vec![
            "source-check", "--source", "postgresql://reader@127.0.0.1:9/sourcedb", "--car-id",
            "1", "--postgres-password-file", &key, "--history-only",
        ],
    ];
    for removed in [
        "--source-token-key-file",
        "--encryption-key-file",
        "--access-token-file",
        "--refresh-token-file",
    ] {
        let mut case = migrate.to_vec();
        case.extend([removed, key.as_str()]);
        cases.push(case);
    }
    for flag in ["--replace-credentials", "--preserve-existing-credentials"] {
        let mut case = migrate.to_vec();
        case.extend(["--online-snapshot", flag]);
        cases.push(case);
    }
    for case in &cases {
        let output = hub.run(case, TOKENS);
        let text = stderr(&output);
        assert_eq!(output.status.code(), Some(2), "expected parser refusal");
        assert!(text.contains("unexpected argument"), "expected unexpected argument");
    }
    // The public key export names its file (M09-T18).
    let output = hub.run(&["setup-fleet", "public-key"], TOKENS);
    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
    assert!(stderr(&output).contains("--output"), "{}", stderr(&output));
    assert!(!hub.data().exists(), "no Hub state was created");
    assert_eq!(hub.endpoint.connections(), 0);
}

#[test]
fn source_credential_disabled_service_verbs_refuse_before_any_secret_read() {
    let hub = Hub::new();
    hub.seal(true);
    let (grant, trust, key, out) = (
        hub.secret("grant.json"),
        hub.secret("trust.json"),
        hub.secret("recovery.key"),
        hub.secret("export.tthcr"),
    );
    let pem = hub.path("fleet-public-key.pem").to_str().expect("path").to_owned();
    let cases: Vec<Vec<&str>> = vec![
        vec!["setup", "--all-vehicles"],
        vec!["setup", "--vehicle-id", "7"],
        vec!["setup-fleet", "begin"],
        vec!["setup-fleet"],
        vec!["setup-fleet", "--all-vehicles"],
        vec!["setup-fleet", "--vehicle-id", "7"],
        vec!["setup-fleet", "register"],
        vec!["setup-fleet", "public-key", "--output", &pem],
        vec!["window", "status"],
        vec!["window", "close"],
        vec!["window", "trust", &trust],
        vec!["window", "open", "--grant", &grant],
        vec!["export-recovery-credentials", "--destination", &out, "--recovery-key-file", &key],
        vec!["restore-recovery-credentials", "--source", &out, "--recovery-key-file", &key],
    ];
    // No data directory, then a data directory with no service behind it.
    for prepare in [false, true] {
        if prepare {
            fs::create_dir(hub.data()).expect("data dir");
            fs::set_permissions(hub.data(), fs::Permissions::from_mode(0o700)).expect("mode");
        }
        for case in &cases {
            // Token-shaped standard input is never read: the refusal is
            // `service_not_running`, not `source_credential_disabled`.
            let output = hub.run(case, TOKENS);
            assert_refused(&output, "service_not_running");
        }
    }
    let created: Vec<_> = fs::read_dir(hub.data()).expect("data").collect();
    assert!(created.is_empty(), "nothing was created in the data directory");
    assert!(!Path::new(&pem).exists(), "no public key file was written");
    assert_eq!(hub.endpoint.connections(), 0, "no network connection");
}

/// Fleet telemetry push is not offered (M09-T09): the verb is refused with
/// its fixed text before the configuration is read.
#[test]
fn fleet_sign_in_telemetry_push_is_refused_before_the_configuration_is_read() {
    let hub = Hub::new();
    fs::remove_file(hub.path("config.toml")).expect("no configuration");
    let output = hub.run(&["configure-fleet-telemetry"], TOKENS);
    assert_refused(&output, "provider_parked");
    assert!(stderr(&output).contains("provider_parked: Fleet telemetry push is not offered"), "{}", stderr(&output));
    assert_eq!(hub.endpoint.connections(), 0);
}

/// Every vehicle action the command line parses, with its arguments.
const VEHICLE_ACTIONS: [&[&str]; 10] = [
    &["wake"],
    &["flash-lights"],
    &["honk-horn"],
    &["climate-start"],
    &["climate-stop"],
    &["charge-start"],
    &["charge-stop"],
    &["set-charge-limit", "--percent", "80"],
    &["lock"],
    &["unlock"],
];

const ACTION_REFUSAL: &str =
    "tesatlas-hub: vehicle_commands_not_offered: Tesatlas Hub reads vehicle data and does not send vehicle commands";

/// `control [--vehicle-id X] <action> [--confirm]` for each of `actions` and
/// both targets.
fn vehicle_action_arguments(actions: &[&'static [&'static str]], confirm: bool) -> Vec<Vec<&'static str>> {
    let mut all = Vec::new();
    for &action in actions {
        for target in [&[][..], &["--vehicle-id", "00000000-0000-4000-8000-000000000007"][..]] {
            let mut arguments = vec!["control"];
            arguments.extend_from_slice(target);
            arguments.extend_from_slice(action);
            if confirm {
                arguments.push("--confirm");
            }
            all.push(arguments);
        }
    }
    all
}

/// DEC-246: the Fleet route stays polling only. A Hub configured for Fleet
/// refuses every vehicle action, with or without `--confirm`, with the fixed
/// refusal, before the catalogue is opened and before anything is sent.
#[test]
fn w03_fleet_cli_refuses_every_action_without_accessing_the_catalogue() {
    let hub = Hub::new();
    let config = format!(
        "data_dir = {:?}\nbind = '127.0.0.1:18443'\n[collector]\ninterval_seconds = 0\nprovider = \"fleet\"\n",
        hub.data()
    );
    fs::write(hub.path("config.toml"), config).expect("config");
    // No data folder: a refusal that opened the catalogue would fail otherwise.
    for confirm in [true, false] {
        for arguments in vehicle_action_arguments(&VEHICLE_ACTIONS, confirm) {
            let output = hub.run(&arguments, b"");
            assert_refused(&output, "vehicle_commands_not_offered");
            assert_eq!(stderr(&output).trim_end(), ACTION_REFUSAL, "{arguments:?}");
            assert!(stdout(&output).is_empty(), "{arguments:?}: nothing reported");
        }
    }
    assert!(!hub.data().exists(), "nothing was created");
    assert_eq!(hub.endpoint.connections(), 0, "nothing sent");
}

/// An impostor on the control channel: another program of the same user
/// bound to the socket while the service is stopped. It records every byte
/// it receives and answers as if it were the service.
struct Impostor {
    received: Arc<Mutex<Vec<Vec<u8>>>>,
    _thread: JoinHandle<()>,
}

impl Impostor {
    fn bind(data: &Path) -> Self {
        let dir = data.join("operator");
        fs::create_dir_all(&dir).expect("channel dir");
        fs::set_permissions(data, fs::Permissions::from_mode(0o700)).expect("data mode");
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).expect("channel mode");
        let listener = UnixListener::bind(dir.join("control.sock")).expect("bind");
        let received = Arc::new(Mutex::new(Vec::new()));
        let recorded = received.clone();
        let thread = std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
                let mut bytes = Vec::new();
                let _ = stream.read_to_end(&mut bytes);
                recorded.lock().expect("received").push(bytes);
                let _ = stream.write_all(br#"{"ok":true,"result":{"phase":"open"}}"#);
            }
        });
        Self {
            received,
            _thread: thread,
        }
    }

    fn bytes_received(&self) -> usize {
        self.received.lock().expect("received").iter().map(Vec::len).sum()
    }
}

/// Finding 7: with the service stopped, a process of the same user bound to
/// the socket is not the admitted service. Every forwarded verb is refused
/// `service_unauthenticated` before it reads its input, and the impostor
/// receives no byte: no code material, grant, trust document or path.
#[test]
fn collection_window_an_impostor_on_the_socket_receives_nothing() {
    let hub = Hub::new();
    let impostor = Impostor::bind(&hub.data());
    let grant = hub.path("grant.json");
    fs::write(&grant, b"{\"body\":{}}").expect("grant");
    let trust = hub.path("trust.json");
    fs::write(&trust, b"{}").expect("trust");
    let material = format!(
        r#"{{"code":"code-0001","codeVerifier":"{}","redirectUri":"https://auth.tesla.com/void/callback"}}"#,
        "v".repeat(43)
    );
    let (grant, trust) = (grant.to_str().expect("path"), trust.to_str().expect("path"));
    let key = hub.path("recovery.key");
    let key = key.to_str().expect("path");
    let cases: Vec<(Vec<&str>, &[u8])> = vec![
        (vec!["setup", "--vehicle-id", "7"], material.as_bytes()),
        // Token-shaped input would be refused as a source credential if it
        // were read; it is not.
        (vec!["setup", "--all-vehicles"], TOKENS),
        (vec!["window", "status"], b""),
        (vec!["window", "open", "--grant", grant], b""),
        (vec!["window", "trust", trust], b""),
        (vec!["window", "close"], b""),
        (vec!["export-recovery-credentials", "--destination", "/tmp/x", "--recovery-key-file", key], b""),
        (vec!["restore-recovery-credentials", "--source", "/tmp/x", "--recovery-key-file", key], b""),
    ];
    for (case, input) in &cases {
        let output = hub.run(case, input);
        assert_refused(&output, "service_unauthenticated");
        assert!(stdout(&output).is_empty(), "nothing printed from the impostor");
    }
    assert_eq!(impostor.bytes_received(), 0, "the impostor received nothing");
    assert_eq!(hub.endpoint.connections(), 0);
}

#[test]
fn collection_window_issuer_verbs_run_without_a_service() {
    let hub = Hub::new();
    let output = hub.run(&["window", "host-id"], b"");
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let report: serde_json::Value = serde_json::from_str(stdout(&output).trim()).expect("JSON");
    let host = report["hostId"].as_str().expect("host id");
    assert!(host.starts_with("host-") && host.len() == 37, "{host}");
    // Issuance with an unreadable key and no ledger is refused with a stable
    // issuer code, not an I/O error.
    hub.seal(true);
    let output = hub.run(
        &[
            "window", "issue", "--key-file", &hub.secret("issuer.key"), "--host-id", host,
            "--starts-at", "2030-01-01T00:00:00Z", "--expires-at", "2030-01-01T01:00:00Z",
            "--approver", "G", "--reason", "test", "--approval-ref", "approval-1",
            "--out", &hub.secret("grant.json"),
        ],
        b"",
    );
    let text = stderr(&output);
    assert_eq!(output.status.code(), Some(1), "{text}");
    assert!(text.contains("issuer_"), "{text}");
    hub.seal(false);
    let output = hub.run(
        &[
            "window", "issue", "--key-file", "k", "--host-id", host, "--starts-at", "soon",
            "--expires-at", "later", "--approver", "G", "--reason", "r", "--approval-ref", "a",
            "--out", "g",
        ],
        b"",
    );
    assert_refused(&output, "time_invalid");
    assert_eq!(hub.endpoint.connections(), 0);
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
mod authority {
    //! In this process of its own, the service's window authority drives the
    //! process-wide egress gate that every Tesla send of the library asks.

    use std::sync::Arc;

    use tesatlas_hub::{
        collection::window::{
            CloseReason, EgressGate, HostClaim, IssueRequest, Issuer, ManualClock, ManualProbe,
            MemoryAnchor, NoHighWater, PermitKind, Phase, Provider, Refusal, SystemClock,
            WindowClock, WindowConfig, WindowController,
        },
        runtime::operator::authority::service_window_deps,
    };

    use super::*;

    const HOST: &str = "host-cli-admission";

    /// A trusted controller on `data` with the service's dependencies, and a
    /// grant for now plus `length` seconds.
    fn open_window(
        tmp: &Path,
        data: &Path,
        length: i64,
        gate_wide: bool,
    ) -> (WindowController, Result<Phase, Refusal>) {
        let clock: Arc<dyn WindowClock> = if cfg!(target_os = "linux") && !gate_wide {
            Arc::new(ManualClock::new(SystemClock::new().wall()))
        } else {
            Arc::new(SystemClock::new())
        };
        let anchor = Arc::new(MemoryAnchor::new());
        let issuer = Issuer::new(&tmp.join("issuer"), "host-cli-issuer", anchor.clone(), clock.clone());
        let key = tmp.join("issuer.key");
        let trust = issuer.init(&key).expect("issuer");
        let mut deps = service_window_deps(anchor, Arc::new(ManualProbe::new(0.1)), Arc::new(NoHighWater));
        if !gate_wide {
            deps.clock = clock.clone();
            deps.gate = EgressGate::new(deps.clock.clone());
        }
        let (controller, _) = WindowController::start(
            WindowConfig {
                dir: data.join("window"),
                // The claim of the Hub user's home, as the service holds it.
                claim_path: HostClaim::default_path(tmp),
                host_id: HOST.to_owned(),
            },
            deps,
        );
        controller.trust(&trust).expect("trusted");
        let now = clock.wall();
        let out = tmp.join("grant.json");
        issuer
            .issue(
                &key,
                &IssueRequest {
                    host_id: HOST.to_owned(),
                    starts_at: now,
                    expires_at: now + length,
                    approver: "G".to_owned(),
                    reason: "cli admission test".to_owned(),
                    approval_ref: "approval-cli-admission".to_owned(),
                },
                &out,
            )
            .expect("grant");
        let phase = controller.open(&fs::read(out).expect("grant bytes")).map(|opened| opened.phase);
        (controller, phase)
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn collection_window_service_authority_opens_and_closes_the_process_wide_gate() {
        let tmp = short_tempdir();
        let gate = EgressGate::process_wide();
        assert!(!gate.is_open(), "closed until a window opens");
        assert_eq!(gate.permit(Provider::Legacy, PermitKind::Request).unwrap_err().code(), "window_closed");
        let (controller, phase) = open_window(tmp.path(), &tmp.path().join("data"), 600, true);
        assert_eq!(phase.expect("open"), Phase::Open);
        assert!(gate.is_open(), "the service's controller opened the process-wide gate");
        let permit = gate.permit(Provider::Legacy, PermitKind::Request).expect("permitted inside the window");
        assert!(permit.time_left().as_secs() <= 600);
        let fleet = gate.permit(Provider::Fleet, PermitKind::Request).expect("Fleet rides the same window (M09-T08)");
        controller.close(CloseReason::OperatorClose);
        assert!(permit.is_cancelled(), "the close cancels permits already granted");
        assert!(fleet.is_cancelled(), "the close cancels a Fleet permit as well");
        assert_eq!(gate.permit(Provider::Legacy, PermitKind::Request).unwrap_err().code(), "window_closed");
        assert_eq!(controller.status().phase, Phase::Closing);
        controller.finish_close().expect("handback");
        assert!(!gate.is_open());
    }

    #[cfg(any(target_os = "linux", target_os = "macos"))]
    #[test]
    fn collection_window_import_and_restore_wait_for_the_window_to_close() {
        let hub = Hub::new();
        fs::create_dir(hub.data()).expect("data dir");
        fs::set_permissions(hub.data(), fs::Permissions::from_mode(0o700)).expect("data mode");
        let (controller, phase) = open_window(hub.path("home").as_path(), &hub.data(), 600, false);
        assert_eq!(phase.expect("open"), Phase::Open);
        hub.seal(true);
        let password = hub.secret("password");
        let migrate = [
            "migrate", "--source", "postgresql://reader@127.0.0.1:9/sourcedb", "--car-id", "1",
            "--postgres-password-file", &password, "--accept-schema-evidence", "--history-only",
            "--online-snapshot",
        ];
        let output = hub.run(&migrate, b"");
        assert_refused(&output, "window_active");
        // The source-token take-over is an import too (M09-T04): refused
        // before its standard input is read or the source is contacted.
        let takeover = [
            "take-over-source-token", "--source", "postgresql://reader@127.0.0.1:9/sourcedb",
            "--accept-source-stopped",
        ];
        let output = hub.run(&takeover, TOKENS);
        assert_refused(&output, "window_active");
        let restore = ["restore-data", "--source", &hub.secret("backup"), "--destination", &hub.secret("restored")];
        let output = hub.run(&restore, b"");
        assert_refused(&output, "window_active");
        // Finding 8: with no configuration the restore is still bound to the
        // host's collection authority.
        fs::rename(hub.path("config.toml"), hub.path("moved.toml")).expect("configuration away");
        let output = hub.run(&restore, b"");
        assert_refused(&output, "window_active");
        fs::rename(hub.path("moved.toml"), hub.path("config.toml")).expect("configuration back");
        controller.close(CloseReason::OperatorClose);
        let output = hub.run(&migrate, b"");
        assert_refused(&output, "window_active");
        controller.finish_close().expect("handback");
        hub.seal(false);
        assert_eq!(hub.endpoint.connections(), 0);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn collection_window_service_authority_refuses_without_system_boot_identity() {
        let tmp = short_tempdir();
        let gate = EgressGate::process_wide();
        assert!(!gate.is_open(), "closed until a window opens");
        assert_eq!(
            gate.permit(Provider::Legacy, PermitKind::Request)
                .unwrap_err()
                .code(),
            "window_closed"
        );
        let (controller, outcome) =
            open_window(tmp.path(), &tmp.path().join("data"), 600, true);
        assert!(matches!(outcome, Err(Refusal::ClockInvalid)), "{outcome:?}");
        assert_eq!(controller.status().phase, Phase::Closed);
        assert!(!gate.is_open(), "the service gate remains closed");
        assert_eq!(
            gate.permit(Provider::Legacy, PermitKind::Request)
                .unwrap_err()
                .code(),
            "window_closed"
        );
    }
}

/// M02-T11 acceptance 3: `purge-refused-credentials`, listing or confirmed,
/// goes only through the running service. With no service it is refused
/// `service_not_running` having created nothing; an impostor on the socket
/// receives nothing; no network connection is made.
#[test]
fn refused_credential_purge_goes_through_the_service_and_makes_no_connection() {
    let cases: [&[&str]; 2] = [
        &["purge-refused-credentials"],
        &["purge-refused-credentials", "--confirm"],
    ];
    let hub = Hub::new();
    for prepare in [false, true] {
        if prepare {
            fs::create_dir(hub.data()).expect("data dir");
            fs::set_permissions(hub.data(), fs::Permissions::from_mode(0o700)).expect("mode");
        }
        for case in &cases {
            let output = hub.run(case, b"");
            assert_refused(&output, "service_not_running");
            assert!(stdout(&output).is_empty(), "nothing listed or removed");
        }
    }
    let created: Vec<_> = fs::read_dir(hub.data()).expect("data").collect();
    assert!(created.is_empty(), "nothing was created in the data directory");
    assert_eq!(hub.endpoint.connections(), 0, "no network connection");

    let hub = Hub::new();
    let impostor = Impostor::bind(&hub.data());
    for case in &cases {
        let output = hub.run(case, b"");
        assert_refused(&output, "service_unauthenticated");
        assert!(stdout(&output).is_empty(), "nothing printed from the impostor");
    }
    assert_eq!(impostor.bytes_received(), 0, "the impostor received nothing");
    assert_eq!(hub.endpoint.connections(), 0, "no network connection");
}

/// M09-T04 (DEC-172): `take-over-source-token`.
mod source_takeover {
    use super::*;

    const DOUBLE_ENV: &str = "TESATLAS_HUB_SOURCE_TAKEOVER_DOUBLE";
    const PASSWORD: &str = "synthetic-source-password-0001";
    const KEY: &str = "synthetic-source-encryption-key-0001";
    const REFRESH: &str = "synthetic-source-refresh-0001";
    const REPORT: &str = r#"{"status":"taken_over","origin":"source_token","firstRefresh":"next_window","refreshProgress":"none_sent","sourceSessionsSeen":0,"sourceNeverMutated":true}"#;
    /// M09-T16 (B3): a run that finds the source row's login already in the slot.
    const ALREADY: &str = r#"{"status":"already_taken_over","origin":"source_token","firstRefresh":"next_window","refreshProgress":"none_sent","sourceSessionsSeen":0,"sourceNeverMutated":true}"#;

    fn input() -> Vec<u8> {
        format!(r#"{{"postgresPassword":"{PASSWORD}","encryptionKey":"{KEY}"}}"#).into_bytes()
    }

    /// A synthetic access token with Tesla's issuer, as the reader returns one.
    fn access() -> String {
        use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
        let claims = serde_json::json!({"iss": "https://auth.tesla.com/oauth2/v3", "exp": 4_000_000_000_i64});
        format!(
            "{}.{}.c3ludGhldGlj",
            URL_SAFE_NO_PAD.encode(br#"{"alg":"none","typ":"JWT"}"#),
            URL_SAFE_NO_PAD.encode(claims.to_string())
        )
    }

    /// A Hub whose data directory holds an initialised store, and a counting
    /// listener standing in for the source database's host.
    fn hub_with_store() -> (Hub, CountingEndpoint) {
        let hub = Hub::new();
        fs::create_dir(hub.data()).expect("data dir");
        fs::set_permissions(hub.data(), fs::Permissions::from_mode(0o700)).expect("data mode");
        drop(tesatlas_hub::db::HubStore::initialize(hub.data()).expect("store"));
        (hub, CountingEndpoint::spawn())
    }

    /// M09-T16: a Hub whose history import set up a car, as the guided
    /// migration's import does before the take-over.
    fn hub_with_car() -> (Hub, CountingEndpoint) {
        hub_with_car_and_drives(&[])
    }

    /// The same, with closed drives of these IDs, which have no position: their
    /// routes are still in the source.
    fn hub_with_car_and_drives(drives: &[i64]) -> (Hub, CountingEndpoint) {
        use tesatlas_hub::{
            db::HubStore,
            hub_pack::ProjectionCarSettings,
            legacy_owner_credentials::load_or_create_cursor_key,
            source_db_import::{SourceDbImportRequest, SourceDbImportScope, publish_history},
            source_db_projection::{SourceDbCar, SourceDbHistory},
        };
        let (hub, source) = hub_with_store();
        let store = HubStore::initialize(hub.data()).expect("store");
        let cursor_key = load_or_create_cursor_key(&hub.data()).expect("cursor key");
        let history = SourceDbHistory {
            cars: vec![SourceDbCar {
                id: 1,
                eid: 5_300_001,
                vid: Some(5_400_001),
                vin: Some("5YJ3E1EA7KF530001".to_owned()),
                name: Some("Take-over fixture".to_owned()),
                model: Some("3".to_owned()),
                trim_badging: None,
                marketing_name: None,
                exterior_color: None,
                wheel_type: None,
                spoiler_type: None,
                efficiency_wh_per_km: None,
                settings: ProjectionCarSettings::default(),
            }],
            drives: drives
                .iter()
                .map(|id| {
                    serde_json::from_value(serde_json::json!({
                        "id": id, "car_id": 1, "start_date_ms": id * 100_000, "end_date_ms": id * 100_000 + 60_000,
                    }))
                    .expect("synthetic drive")
                })
                .collect(),
            positions: Vec::new(),
            charging_processes: Vec::new(),
            charges: Vec::new(),
            addresses: Vec::new(),
            geofences: Vec::new(),
            states: Vec::new(),
            updates: Vec::new(),
        };
        let request = SourceDbImportRequest {
            new_import_source: false,
            source_key: "takeover-fixture".to_owned(),
            scope: SourceDbImportScope::Selected(1),
            imported_at_ms: 1_000,
        };
        publish_history(&store, &cursor_key, &request, &history).expect("configured car");
        drop(store);
        let catalogue = rusqlite::Connection::open(hub.data().join("hub.sqlite")).expect("store");
        for id in drives {
            catalogue
                .execute(
                    "INSERT INTO materialised_drives(vehicle_id, drive_id, car_id, drive_json)
                     SELECT vehicle_id, ?1, 1, '{\"end_date_ms\":1}' FROM vehicles",
                    [id],
                )
                .expect("closed drive");
        }
        drop(catalogue);
        (hub, source)
    }

    fn source_url(source: &CountingEndpoint) -> String {
        let address = source.address.trim_start_matches("http://");
        format!("postgresql://reader@{address}/sourcedb")
    }

    /// Writes the reader double: a synthetic pair or a reader refusal.
    fn double(hub: &Hub, body: serde_json::Value) -> PathBuf {
        let path = hub.path("source-double.json");
        fs::write(&path, body.to_string()).expect("double");
        path
    }

    fn take_over(hub: &Hub, source: &str, stdin: &[u8], double: Option<&Path>) -> Output {
        let arguments = ["take-over-source-token", "--source", source, "--accept-source-stopped"];
        match double {
            Some(path) => hub.run_with(&arguments, stdin, &[(DOUBLE_ENV, path)]),
            None => hub.run(&arguments, stdin),
        }
    }

    fn assert_secret_free(output: &Output) {
        let text = format!("{}{}", stdout(output), stderr(output));
        for secret in [PASSWORD, KEY, REFRESH, access().as_str()] {
            assert!(!text.contains(secret), "secret material printed: {text}");
        }
    }

    #[test]
    fn source_takeover_parser_requires_the_acceptance_and_takes_no_token_flag() {
        let hub = Hub::new();
        hub.seal(true);
        let key = hub.secret("key");
        let source = "postgresql://reader@127.0.0.1:9/sourcedb";
        let required: Vec<Vec<&str>> = vec![
            vec!["take-over-source-token", "--source", source],
            vec!["take-over-source-token", "--accept-source-stopped"],
        ];
        for case in &required {
            let output = hub.run(case, &input());
            let text = stderr(&output);
            assert_eq!(output.status.code(), Some(2), "expected parser refusal");
            assert!(text.contains("required"), "expected missing required argument");
        }
        for removed in [
            "--encryption-key-file", "--access-token-file", "--refresh-token-file",
            "--postgres-password-file", "--source-token-key-file",
        ] {
            let case = ["take-over-source-token", "--source", source, "--accept-source-stopped", removed, &key];
            let output = hub.run(&case, &input());
            let text = stderr(&output);
            assert_eq!(output.status.code(), Some(2), "expected parser refusal");
            assert!(text.contains("unexpected argument"), "expected unexpected argument");
        }
        assert!(!hub.data().exists(), "no Hub state was created");
        assert_eq!(hub.endpoint.connections(), 0);
    }

    #[tokio::test]
    async fn source_takeover_requires_opt_in_before_plaintext_startup_on_a_private_hostname() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        const SSL_REQUEST: [u8; 8] = [0, 0, 0, 8, 4, 210, 22, 47];
        // The command opens the vault before it contacts the source. On a Mac
        // that waits for Time Machine's exclusion of the secrets folder, two
        // `tmutil` runs of up to 30 s each, and often takes over 10 s. The
        // connection itself then has 10 s.
        const FINISH_LIMIT: Duration = Duration::from_secs(90);
        for (opt_in, option, reply) in [
            (false, "", b'N'),
            (true, "", b'N'),
            (true, "", b'S'),
            (true, "?sslmode=verify-full", b'N'),
        ] {
            let (hub, _) = hub_with_car();
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let port = listener.local_addr().unwrap().port();
            // A hostname resolves privately but does not get the literal SSH tunnel exception.
            let url = format!("postgresql://reader@localhost:{port}/sourcedb{option}");
            let mut command = tokio::task::spawn_blocking(move || {
                let mut args = vec!["take-over-source-token", "--source", &url, "--accept-source-stopped"];
                if opt_in {
                    args.push("--allow-plaintext-source");
                }
                hub.run(&args, &input())
            });
            let mut headers = Vec::new();
            let output = tokio::time::timeout(FINISH_LIMIT, async {
                loop {
                    tokio::select! {
                        result = &mut command => break result.unwrap(),
                        accepted = listener.accept() => {
                            let (mut socket, _) = accepted.unwrap();
                            let mut header = [0; 8];
                            socket.read_exact(&mut header).await.unwrap();
                            headers.push(header);
                            if headers.len() == 1 {
                                assert_eq!(header, SSL_REQUEST);
                                socket.write_all(&[reply]).await.unwrap();
                                assert_eq!(socket.read(&mut header).await.unwrap(), 0);
                            }
                        }
                    }
                }
            }).await.expect("take-over finishes after the stub closes");
            // Stop before authentication. Only an opted-in N permits protocol 3.0 startup.
            assert_refused(&output, "source_token_read_failed");
            assert_secret_free(&output);
            if opt_in && option.is_empty() {
                assert_eq!(headers.len(), 2);
                if reply == b'N' {
                    assert_eq!(&headers[1][4..], &[0, 3, 0, 0]);
                } else {
                    assert_eq!(headers[1], SSL_REQUEST);
                }
            } else {
                // `localhost` may resolve to `::1` as well; the source is then
                // probed before the verified connection. Every connection stops
                // at the SSL request, which carries no user or password.
                assert!(matches!(headers.len(), 1 | 2), "{} connections", headers.len());
                assert!(headers.iter().all(|header| *header == SSL_REQUEST));
                assert!(stderr(&output).contains("sslmode=verify-full"));
                assert!(stderr(&output).contains("SSH tunnel"));
            }
        }
    }

    #[test]
    fn source_takeover_uses_the_history_sslmode_refusal_before_connecting() {
        let (hub, source) = hub_with_store();
        let url = format!("{}?sslmode=disable", source_url(&source));
        let output = take_over(&hub, &url, &input(), None);
        assert_refused(&output, "source_url_invalid");
        let error = tesatlas_hub::source_db_connection::ReadOnlySource::parse(&url).unwrap_err();
        assert!(stderr(&output).contains(&error.to_string()));
        assert_secret_free(&output);
        assert_eq!(source.connections(), 0);
    }

    /// Standard input carries exactly postgresPassword and encryptionKey: a
    /// key naming a token is refused `source_credential_disabled`, any other
    /// shape `setup_input_invalid`, before the source is contacted, the store
    /// is opened or a credential key exists.
    #[test]
    fn source_takeover_input_is_refused_before_any_connection() {
        let (hub, source) = hub_with_store();
        let url = source_url(&source);
        let pair = double(&hub, serde_json::json!({"access": access(), "refresh": REFRESH}));
        let tokens: [&[u8]; 4] = [
            TOKENS,
            br#"{"postgresPassword":"p","encryptionKey":"k","refreshToken":"r"}"#,
            br#"{"postgresPassword":"p","encryptionKey":"k","source_token":"t"}"#,
            br#"{"postgresPassword":"p","encryptionKey":"k","AccessTOKEN":"a"}"#,
        ];
        let invalid: [&[u8]; 9] = [
            b"",
            b"[]",
            br#"{"postgresPassword":"p"}"#,
            br#"{"postgresPassword":"p","encryptionKey":"k","extra":"x"}"#,
            br#"{"postgresPassword":"p","encryptionKey":"k","postgresPassword":"q"}"#,
            br#"{"postgresPassword":"p","encryptionKey":7}"#,
            br#"{"postgresPassword":"","encryptionKey":"k"}"#,
            br#"{"postgresPassword":"p","encryptionKey":""}"#,
            br#"{"postgresPassword":"p","encryptionKey":"k"} trailing"#,
        ];
        let oversized = format!(r#"{{"postgresPassword":"p","encryptionKey":"{}"}}"#, "k".repeat(9000));
        let cases = tokens.iter().map(|input| (*input, "source_credential_disabled"))
            .chain(invalid.iter().map(|input| (*input, "setup_input_invalid")))
            .chain([(oversized.as_bytes(), "setup_input_invalid")]);
        for (stdin, code) in cases {
            // Even with a reader double named, nothing reaches the reader.
            for double in [None, Some(pair.as_path())] {
                let output = take_over(&hub, &url, stdin, double);
                assert_refused(&output, code);
                assert!(stdout(&output).is_empty());
            }
        }
        assert_eq!(source.connections(), 0, "the source was never contacted");
        assert!(!hub.data().join("secrets").exists(), "no credential key was created");
        assert_eq!(hub.endpoint.connections(), 0);
    }

    /// While the Hub service holds the data directory's lifetime lock the
    /// take-over is refused `service_running` before standard input is read.
    #[test]
    fn source_takeover_is_refused_while_the_service_runs() {
        let (hub, source) = hub_with_store();
        let lock = fs::OpenOptions::new()
            .read(true).write(true).create(true).truncate(false)
            .open(hub.data().join(".hub-instance.lock"))
            .expect("lock file");
        fs::set_permissions(hub.data().join(".hub-instance.lock"), fs::Permissions::from_mode(0o600)).expect("lock mode");
        lock.try_lock().expect("held as the service holds it");
        for stdin in [input(), TOKENS.to_vec()] {
            let output = take_over(&hub, &source_url(&source), &stdin, None);
            assert_refused(&output, "service_running");
        }
        drop(lock);
        assert_eq!(source.connections(), 0);
        assert_eq!(hub.endpoint.connections(), 0);
    }

    /// A completed take-over prints one JSON report and no secret; a second
    /// one is `slot_occupied`. The reader's and the vault's refusal codes
    /// reach the operator unchanged and store nothing.
    #[test]
    fn source_takeover_reports_once_and_passes_refusal_codes_through() {
        let (hub, source) = hub_with_car();
        let url = source_url(&source);
        for code in ["source_still_running", "source_token_key_mismatch", "source_token_invalid", "source_token_row_missing"] {
            let refusal = double(&hub, serde_json::json!({"refusal": code}));
            let output = take_over(&hub, &url, &input(), Some(&refusal));
            assert_refused(&output, code);
            assert!(stdout(&output).is_empty(), "{code}: nothing reported");
            assert_secret_free(&output);
        }
        let pair = double(&hub, serde_json::json!({"access": access(), "refresh": REFRESH}));
        let output = take_over(&hub, &url, &input(), Some(&pair));
        assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
        assert_eq!(stdout(&output), format!("{REPORT}\n"), "exactly one JSON report");
        assert_secret_free(&output);

        // The same login again (a lost report, a retry): exit 0, nothing written.
        let output = take_over(&hub, &url, &input(), Some(&pair));
        assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
        assert_eq!(stdout(&output), format!("{ALREADY}\n"), "exactly one JSON report");
        assert_secret_free(&output);
        // A different login in the source row: the slot is occupied.
        let other = double(&hub, serde_json::json!({"access": access(), "refresh": "synthetic-source-refresh-0002"}));
        let output = take_over(&hub, &url, &input(), Some(&other));
        assert_refused(&output, "slot_occupied");
        assert!(stdout(&output).is_empty());
        assert_secret_free(&output);
        assert_eq!(source.connections(), 0, "the double stood in for the source");

        // An upgraded store whose legacy fence is opaque takes no supplied
        // login: `fresh_sign_in_required`, nothing stored.
        let (fenced, source) = hub_with_car();
        let connection = rusqlite::Connection::open(fenced.data().join("hub.sqlite")).expect("store");
        connection
            .execute("INSERT INTO credential_legacy_fences VALUES('00000000-0000-4000-8000-000000002000','opaque',0)", [])
            .expect("opaque fence");
        drop(connection);
        let pair = double(&fenced, serde_json::json!({"access": access(), "refresh": REFRESH}));
        let output = take_over(&fenced, &source_url(&source), &input(), Some(&pair));
        assert_refused(&output, "fresh_sign_in_required");
        assert_secret_free(&output);
        let said = String::from_utf8_lossy(&output.stderr).into_owned();
        assert!(said.contains("setup begin") && said.contains("setup complete"), "{said}");
        let output = take_over(&fenced, &source_url(&source), &input(), Some(&pair));
        assert_refused(&output, "fresh_sign_in_required");
        assert_eq!(source.connections(), 0, "the double stood in for the source");

        // A refresh token the Hub already spent is refused
        // `refresh_token_spent`, nothing stored.
        let (spent, source) = hub_with_car();
        let fingerprint = {
            use sha2::Digest as _;
            let mut hash = sha2::Sha256::new();
            hash.update(b"teslatlas-hub/refresh-fingerprint/v1"); // rename:keep
            hash.update([0]);
            hash.update(REFRESH.as_bytes());
            hash.finalize().to_vec()
        };
        let connection = rusqlite::Connection::open(spent.data().join("hub.sqlite")).expect("store");
        connection
            .execute("INSERT INTO credential_refresh_fences(fingerprint,kind,fenced_at_ms) VALUES(?1,'attempt',0)", [fingerprint])
            .expect("spent fence");
        drop(connection);
        let pair = double(&spent, serde_json::json!({"access": access(), "refresh": REFRESH}));
        for _ in 0..2 {
            let output = take_over(&spent, &source_url(&source), &input(), Some(&pair));
            assert_refused(&output, "refresh_token_spent");
            assert!(stdout(&output).is_empty());
            assert_secret_free(&output);
        }

        assert_eq!(source.connections(), 0, "the double stood in for the source");
        assert_eq!(spent.endpoint.connections(), 0);
        assert_eq!(hub.endpoint.connections(), 0, "nothing was sent to Tesla");
        assert_eq!(fenced.endpoint.connections(), 0);
    }

    /// M09-T16: on a Hub with no car set up the take-over is refused
    /// `history_import_required` (exit 1): the source is not read, the key is
    /// not used and nothing is written. Once the history import has set up a
    /// car, the same take-over succeeds unchanged.
    #[test]
    fn source_takeover_requires_the_history_import_first() {
        let (hub, source) = hub_with_store();
        let url = source_url(&source);
        let pair = double(&hub, serde_json::json!({"access": access(), "refresh": REFRESH}));
        for _ in 0..2 {
            let output = take_over(&hub, &url, &input(), Some(&pair));
            assert_refused(&output, "history_import_required");
            assert!(stdout(&output).is_empty());
            assert_secret_free(&output);
        }
        assert!(!hub.data().join("secrets").exists(), "no credential key was created");
        let output = hub.run(&["status"], b"");
        assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
        let status: serde_json::Value = serde_json::from_str(stdout(&output).trim()).expect("status JSON");
        assert_eq!(status["legacyCredentials"]["present"].as_bool(), Some(false), "nothing was stored: {status}");
        assert_eq!(source.connections(), 0, "the source was never contacted");
        assert_eq!(hub.endpoint.connections(), 0, "nothing was sent to Tesla");

        let (hub, source) = hub_with_car();
        let url = source_url(&source);
        let pair = double(&hub, serde_json::json!({"access": access(), "refresh": REFRESH}));
        let output = take_over(&hub, &url, &input(), Some(&pair));
        assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
        assert_eq!(stdout(&output), format!("{REPORT}\n"), "the unchanged report");
        assert_secret_free(&output);
        assert_eq!(source.connections(), 0, "the double stood in for the source");
        assert_eq!(hub.endpoint.connections(), 0, "nothing was sent to Tesla");
    }

    /// A Hub that records reads no more routes from the source, so the
    /// take-over is refused `drive_routes_waiting` while imported drives have
    /// none: the source is not read, the key is not used and nothing is
    /// written. The owner may go on without them.
    #[test]
    fn source_takeover_is_refused_while_routes_wait() {
        let (hub, source) = hub_with_car_and_drives(&[1, 2]);
        let url = source_url(&source);
        let pair = double(&hub, serde_json::json!({"access": access(), "refresh": REFRESH}));
        let output = take_over(&hub, &url, &input(), Some(&pair));
        assert_refused(&output, "drive_routes_waiting");
        let said = stderr(&output);
        assert!(said.contains("route: 2.") && said.contains("--accept-missing-routes"), "{said}");
        assert!(stdout(&output).is_empty());
        assert_secret_free(&output);
        assert!(!hub.data().join("secrets/credential-keys").exists(), "no credential key was created");

        // The same on a catalogue that an earlier build wrote last, without the route table.
        rusqlite::Connection::open(hub.data().join("hub.sqlite"))
            .and_then(|catalogue| catalogue.execute_batch("DROP TABLE drive_route_positions"))
            .expect("an earlier catalogue");
        assert_refused(&take_over(&hub, &url, &input(), Some(&pair)), "drive_routes_waiting");
        let arguments = [
            "take-over-source-token", "--source", &url, "--accept-source-stopped", "--accept-missing-routes",
        ];
        let output = hub.run_with(&arguments, &input(), &[(DOUBLE_ENV, &pair)]);
        assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
        assert!(stdout(&output).ends_with(&format!("{REPORT}\n")), "the unchanged report: {}", stdout(&output));
        assert_secret_free(&output);
        // Its answer may have been lost: the documented command tells that it succeeded.
        let output = take_over(&hub, &url, &input(), Some(&pair));
        assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
        assert_eq!(stdout(&output), format!("{ALREADY}\n"));
        assert_eq!(source.connections(), 0, "the double stood in for the source");
        assert_eq!(hub.endpoint.connections(), 0, "nothing was sent to Tesla");
    }

    /// M09-T16 (B3): the run ends after the vault commit and before its report, as a
    /// crash would; the next run with the same source row reconciles with exit 0,
    /// `already_taken_over`, writes nothing, and `status` shows the taken-over login.
    #[test]
    fn source_takeover_after_a_crash_past_the_commit_reconciles() {
        let (hub, source) = hub_with_car();
        let url = source_url(&source);
        let crashing = double(&hub, serde_json::json!({"access": access(), "refresh": REFRESH, "exitAfterCommit": true}));
        let output = take_over(&hub, &url, &input(), Some(&crashing));
        assert_eq!(output.status.code(), Some(86), "{}", stderr(&output));
        assert!(stdout(&output).is_empty(), "no report");
        assert_secret_free(&output);

        let pair = double(&hub, serde_json::json!({"access": access(), "refresh": REFRESH}));
        for _ in 0..2 {
            let output = take_over(&hub, &url, &input(), Some(&pair));
            assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
            assert_eq!(stdout(&output), format!("{ALREADY}\n"));
            assert_secret_free(&output);
        }
        let output = hub.run(&["status"], b"");
        assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
        let status: serde_json::Value = serde_json::from_str(stdout(&output).trim()).expect("status JSON");
        let legacy = &status["legacyCredentials"];
        assert_eq!((legacy["present"].as_bool(), legacy["origin"].as_str(), legacy["refreshProgress"].as_str()),
            (Some(true), Some("source_token"), Some("none_sent")), "{status}");
        assert_eq!(source.connections(), 0, "the double stood in for the source");
        assert_eq!(hub.endpoint.connections(), 0, "nothing was sent to Tesla");
    }
}

#[test]
fn w03_legacy_cli_refuses_every_action_without_accessing_the_catalogue() {
    let hub = Hub::new();
    for confirm in [false, true] {
        for arguments in vehicle_action_arguments(&VEHICLE_ACTIONS, confirm) {
            let output = hub.run(&arguments, b"");
            assert_refused(&output, "vehicle_commands_not_offered");
            assert_eq!(stderr(&output).trim_end(), ACTION_REFUSAL, "{arguments:?}");
            assert!(stdout(&output).is_empty(), "{arguments:?}: nothing reported");
        }
    }
    assert!(!hub.data().exists(), "nothing was created");
    // An unknown action is refused by the parser, confirmed or not.
    for arguments in [&["control", "open-frunk", "--confirm"][..], &["control", "open-frunk"][..]] {
        let output = hub.run(arguments, b"");
        assert_eq!(output.status.code(), Some(2), "{arguments:?}: {}", stderr(&output));
        assert!(stderr(&output).contains("unrecognized subcommand 'open-frunk'"), "{arguments:?}: {}", stderr(&output));
        assert!(stdout(&output).is_empty(), "{arguments:?}");
    }
    // A charge limit outside 50 to 100 is a usage error too.
    let output = hub.run(&["control", "set-charge-limit", "--percent", "101", "--confirm"], b"");
    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
    assert_eq!(hub.endpoint.connections(), 0, "nothing sent");
}

/// `setup-fleet figures` (M09-T21) is answered from the configuration alone:
/// no service, no data folder, no input, no connection, nothing written.
#[test]
fn setup_fleet_figures_answer_without_the_service_or_a_data_folder() {
    let hub = Hub::new();
    hub.seal(true);
    let legacy = hub.run(&["setup-fleet", "figures"], TOKENS);
    assert_figures_refused(&legacy, FIGURES_NOT_FLEET);
    let config = format!(
        "data_dir = {:?}\nbind = '127.0.0.1:18443'\n[collector]\nprovider = \"fleet\"\n\
         interval_seconds = 300\n\n[collector.\"fleet\\u005fpolling\"]\nmonthly_cap_cents = 2000\n\
         driving_poll_seconds = 60\n",
        hub.data()
    );
    fs::write(hub.path("config.toml"), config).expect("config");
    let output = hub.run(&["setup-fleet", "figures"], TOKENS);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert!(stderr(&output).is_empty(), "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        "{\"provider\":\"fleet\",\"collectionIntervalSeconds\":300,\"pollingSeconds\":{\"driving\":60,\
         \"charging\":120,\"updating\":300,\"online\":120,\"stateCheck\":30,\"inventory\":300},\
         \"requestsPerDollar\":{\"data\":500,\"state\":null},\"monthlyCapCents\":2000}\n"
    );
    let extra = hub.run(&["setup-fleet", "figures", "--all-vehicles"], TOKENS);
    assert_eq!(extra.status.code(), Some(2), "{}", stderr(&extra));
    fs::remove_file(hub.path("config.toml")).expect("remove config");
    let missing = hub.run(&["setup-fleet", "figures"], TOKENS);
    assert_figures_refused(&missing, FIGURES_UNREADABLE);
    assert!(!hub.data().exists(), "no Hub state was created");
    assert_eq!(hub.endpoint.connections(), 0);
}

const FIGURES_UNREADABLE: &str = "config_unreadable: the configuration file cannot be read safely\n";
const FIGURES_INVALID: &str = "config_invalid: the configuration is not a valid Hub configuration\n";
const FIGURES_NOT_FLEET: &str =
    "fleet_provider_not_selected: the configuration does not select the Fleet provider\n";
const FIGURES_CADENCE: &str = "collector_cadence_invalid: a polling setting of the configuration is invalid; \
     the service does not collect with it\n";

/// A refused `setup-fleet figures`: exit 1, nothing on standard output, and
/// standard error exactly the one bare `<code>: <text>` line of interface
/// section 12 (M09-T21 R4: the line a program's refusal reader parses).
fn assert_figures_refused(output: &Output, line: &str) {
    assert_eq!(output.status.code(), Some(1), "{}", stderr(output));
    assert!(stdout(output).is_empty(), "{}", stdout(output));
    assert_eq!(stderr(output), line);
}

/// The reviewer's configuration of the M09-T21 review with `state` as the
/// state check interval and `extra` appended.
fn figures_config(hub: &Hub, state: &str, extra: &str) -> String {
    format!(
        "data_dir = {:?}\nbind = '127.0.0.1:8080'\n[collector]\nprovider = 'fleet'\n\
         interval_seconds = 300\n[collector.fleet_polling]\nstate_poll_seconds = {state}\n{extra}",
        hub.data()
    )
}

/// M09-T21 R3 and R4: success leaves standard error empty, also with an
/// accepted deprecated table name, and each of the four refusals is exactly its
/// one line, also when the file uses that name.
#[test]
fn setup_fleet_figures_streams_are_exactly_the_contract_lines() {
    let hub = Hub::new();
    // The accepted earlier name of `[import_source]`, as the loader's own
    // warning names it.
    let warning = tesatlas_hub::config::deprecated_table_warning();
    let name = warning.split('[').nth(1).and_then(|rest| rest.split(']').next()).expect("table name");
    assert_ne!(name, "import_source");
    let deprecated = format!("[{name}]\n");
    for extra in ["", deprecated.as_str()] {
        fs::write(hub.path("config.toml"), figures_config(&hub, "1200", extra)).expect("config");
        let output = hub.run(&["setup-fleet", "figures"], b"");
        assert_eq!(output.status.code(), Some(0), "{extra:?}: {}", stderr(&output));
        assert_eq!(stderr(&output), "", "{extra:?}");
        assert!(stdout(&output).contains("\"stateCheck\":1200,"), "{}", stdout(&output));
        assert_eq!(stdout(&output).lines().count(), 1);

        // The reviewer's example: an interval beyond the scheduler's horizon.
        fs::write(hub.path("config.toml"), figures_config(&hub, "9223372036854775807", extra))
            .expect("config");
        assert_figures_refused(&hub.run(&["setup-fleet", "figures"], b""), FIGURES_CADENCE);
        let horizon = 100 * 365 * 24 * 60 * 60_u64;
        fs::write(hub.path("config.toml"), figures_config(&hub, &(horizon + 1).to_string(), extra))
            .expect("config");
        assert_figures_refused(&hub.run(&["setup-fleet", "figures"], b""), FIGURES_CADENCE);
        fs::write(hub.path("config.toml"), figures_config(&hub, &horizon.to_string(), extra))
            .expect("config");
        let largest = hub.run(&["setup-fleet", "figures"], b"");
        assert_eq!(stderr(&largest), "", "{extra:?}");
        assert!(stdout(&largest).contains(&format!("\"stateCheck\":{horizon},")), "{}", stdout(&largest));

        fs::write(hub.path("config.toml"), figures_config(&hub, "1200", &format!("{extra}unknown_key = 1\n")))
            .expect("config");
        assert_figures_refused(&hub.run(&["setup-fleet", "figures"], b""), FIGURES_INVALID);
        let legacy = figures_config(&hub, "1200", extra).replace("provider = 'fleet'", "provider = 'legacy'");
        fs::write(hub.path("config.toml"), legacy).expect("config");
        assert_figures_refused(&hub.run(&["setup-fleet", "figures"], b""), FIGURES_NOT_FLEET);
    }
    fs::set_permissions(hub.path("config.toml"), fs::Permissions::from_mode(0o666)).expect("mode");
    assert_figures_refused(&hub.run(&["setup-fleet", "figures"], b""), FIGURES_UNREADABLE);
    assert!(!hub.data().exists(), "no Hub state was created");
}

/// Every file name, mode and content below `folder`.
fn folder_snapshot(folder: &Path) -> Vec<(String, u32, Vec<u8>)> {
    let mut entries: Vec<_> = fs::read_dir(folder)
        .expect("folder")
        .map(|entry| {
            let entry = entry.expect("entry");
            let metadata = entry.metadata().expect("metadata");
            let bytes = if metadata.is_file() { fs::read(entry.path()).expect("file") } else { Vec::new() };
            (entry.file_name().to_string_lossy().into_owned(), metadata.permissions().mode(), bytes)
        })
        .collect();
    entries.sort();
    entries
}

/// A temporary folder below which only this account and root can write, by its
/// resolved path, since the journal follows no link and a Mac's own lies behind
/// `/var`. Where the system's is a shared `/tmp`, the build's own is used.
fn unshared_temp_base() -> PathBuf {
    let shared = |folder: &Path| {
        fs::metadata(folder).is_ok_and(|metadata| metadata.permissions().mode() & 0o002 != 0)
    };
    [std::env::temp_dir(), PathBuf::from(env!("CARGO_TARGET_TMPDIR"))]
        .into_iter()
        .filter_map(|base| base.canonicalize().ok())
        .find(|base| !base.ancestors().any(shared))
        .expect("no private temporary folder; set TMPDIR to one")
}

/// M09-T21 R2: with the development variables set, the verb creates and
/// changes nothing in a usable journal folder, and an unusable one does not
/// turn its answer into a journal error.
#[test]
fn setup_fleet_figures_leave_the_development_journal_alone() {
    let hub = Hub::new();
    fs::write(hub.path("config.toml"), figures_config(&hub, "1200", "")).expect("config");
    // The journal accepts only a folder whose every ancestor is private, which
    // the short socket folder (possibly under `/tmp`) need not be.
    let private = tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir_in(unshared_temp_base())
        .expect("private folder");
    let journal = private.path().join("journal");
    fs::create_dir(&journal).expect("journal folder");
    fs::set_permissions(&journal, fs::Permissions::from_mode(0o700)).expect("journal mode");
    fs::write(journal.join("hub-events.0.jsonl"), b"{\"earlier\":true}\n").expect("segment");
    fs::set_permissions(journal.join("hub-events.0.jsonl"), fs::Permissions::from_mode(0o600))
        .expect("segment mode");
    let before = folder_snapshot(&journal);
    let development = |folder: &Path| -> Output {
        hub.run_with(
            &["setup-fleet", "figures"],
            b"",
            &[
                ("TESATLAS_HUB_DEVELOPMENT", Path::new("1")),
                ("TESATLAS_HUB_DEVELOPMENT_LOG_DIRECTORY", folder),
            ],
        )
    };
    for folder in [journal.as_path(), hub.path("config.toml").as_path(), hub.path("absent").as_path()] {
        let output = development(folder);
        assert_eq!(output.status.code(), Some(0), "{folder:?}: {}", stderr(&output));
        assert_eq!(stderr(&output), "", "{folder:?}");
        assert!(stdout(&output).contains("\"stateCheck\":1200,"), "{}", stdout(&output));
    }
    assert_eq!(folder_snapshot(&journal), before, "the journal folder is byte-identical");
    assert!(!hub.path("absent").exists());
    fs::remove_file(hub.path("config.toml")).expect("remove config");
    for folder in [journal.as_path(), hub.path("absent").as_path()] {
        assert_figures_refused(&development(folder), FIGURES_UNREADABLE);
    }
    assert_eq!(folder_snapshot(&journal), before, "a refusal writes nothing either");
    // The folder is usable: another command records its events there.
    let other = hub.run_with(
        &["control", "wake", "--confirm"],
        b"",
        &[
            ("TESATLAS_HUB_DEVELOPMENT", Path::new("1")),
            ("TESATLAS_HUB_DEVELOPMENT_LOG_DIRECTORY", journal.as_path()),
        ],
    );
    assert_eq!(other.status.code(), Some(1), "{}", stderr(&other));
    assert_ne!(folder_snapshot(&journal), before, "the journal folder was usable");
}

/// The refusal texts of the `setup-fleet` verbs, as the binary prints them.
#[cfg(target_os = "macos")]
mod fleet_refusal_lines {
    pub const NOT_RUNNING: &str = "service_not_running: the Hub service is not running; start Hub and try again";
    pub const UNAUTHENTICATED: &str =
        "service_unauthenticated: the process on the control channel is not the Hub service; nothing was sent";
    pub const INPUT_INVALID: &str = "setup_input_invalid: setup-fleet input is unreadable or larger than 4 KiB";
    pub const SOURCE_CREDENTIAL_TEXT: &str = "Source credentials are disabled: apart from the one-time takeover of \
        the migration source's login, the Hub does not import, store, use or refresh another application's sign-in, \
        its tokens or its key, and no option or setting changes that. Sign in with the Hub's own login (with the \
        setup command, which reads the sign-in from standard input).";
    pub const SIGN_IN_SETTINGS_TEXT: &str = "The Fleet sign-in settings were missing, incomplete, too large or \
        written with an escape the Hub does not read. Nothing was changed. Check them and start again.";
    pub const PARTNER_SETTINGS_INVALID: &str = "fleet_partner_settings_invalid: setup-fleet register reads one JSON \
        object with exactly clientId, clientSecret, domain (a host name such as example.com) and region (na, eu or \
        cn), with no escape other than \\/ or \\u";
    pub const WINDOW_CLOSED: &str = "window_closed: sign-in and vehicle discovery need an open collection window";
    pub const NOT_FLEET: &str = "fleet_activation_unavailable: this Hub does not collect with the Fleet API";
    pub const SIGN_IN_REQUIRED: &str = "fleet_sign_in_required: sign in with your Fleet application (setup-fleet \
        begin, then setup-fleet) before collection is switched on";
    pub const PATH_PROTECTED: &str = "fleet_public_key_path_protected: the public key cannot be saved inside the \
        Hub's own data, secrets, configuration or log folders; choose another folder";
    pub const UNWRITABLE: &str = "fleet_public_key_unwritable: the public key file cannot be written at that path";
    pub const CONFIG_UNREADABLE: &str = "config_unreadable: the configuration file cannot be read safely";
    pub const CONFIG_INVALID: &str = "config_invalid: the configuration is not a valid Hub configuration";
    pub const CONFIG_RENAME_FAILED: &str = "config_rename_failed: the configuration could not be prepared for the \
        Hub's current folder name; it was left unchanged";
    pub const CHANNEL_UNSAFE: &str = "control_channel_unsafe: the control channel directory is not private to this user";
    pub const CHANNEL_FAILED: &str = "control_channel_failed: the control channel could not be reached";
    pub const KEY_BUSY: &str = "fleet_partner_key_busy: another request is using the Hub's Fleet key; try again";
    pub const KEY_STORAGE: &str =
        "fleet_partner_key_storage: the Hub's Fleet key cannot be created or read in its secrets folder";
    pub const KEY_UNSAFE: &str = "fleet_partner_key_unsafe: the Hub's Fleet key file is not a private file of this \
        user; it was left unchanged";
    pub const KEY_INVALID: &str =
        "fleet_partner_key_invalid: the Hub's Fleet key file is not a P-256 key; it was left unchanged";
}

/// One `setup-fleet` refusal: the verb, its arguments, its input and the
/// whole standard error line the contract gives it, with what the binary did.
#[cfg(target_os = "macos")]
struct FleetRefusal {
    arguments: Vec<String>,
    line: String,
    output: Output,
}

/// Runs `verb` (with `extra` arguments and `input`) on `hub` and records it
/// with the line it must print.
#[cfg(target_os = "macos")]
fn fleet_refusal(hub: &Hub, verb: &'static str, extra: &[&str], input: &[u8], line: impl Into<String>) -> FleetRefusal {
    fleet_refusal_at(hub, &hub.path("config.toml"), verb, extra, input, line)
}

/// [`fleet_refusal`] with the configuration at `config`.
#[cfg(target_os = "macos")]
fn fleet_refusal_at(
    hub: &Hub,
    config: &Path,
    verb: &'static str,
    extra: &[&str],
    input: &[u8],
    line: impl Into<String>,
) -> FleetRefusal {
    let mut arguments: Vec<String> = verb.split(' ').map(str::to_owned).collect();
    arguments.extend(extra.iter().map(|argument| (*argument).to_owned()));
    let output = hub.run_at(config, &arguments.iter().map(String::as_str).collect::<Vec<_>>(), input, &[]);
    FleetRefusal { arguments, line: line.into(), output }
}

/// Every `setup-fleet` verb but `figures` (which answers without the
/// service), with the arguments it needs.
#[cfg(target_os = "macos")]
const FLEET_VERBS: [&str; 6] = [
    "setup-fleet begin",
    "setup-fleet",
    "setup-fleet discover",
    "setup-fleet activate",
    "setup-fleet register",
    "setup-fleet public-key",
];

/// A Hub that `serve` can run: a free loopback port, no geocoder or terrain
/// lookups, and the test build's window anchor in the test's own folder
/// (never the login Keychain), as `tests/idle_start.rs` runs it.
#[cfg(target_os = "macos")]
fn write_serving_config(hub: &Hub, collector: &str) {
    let port = TcpListener::bind("127.0.0.1:0").expect("bind").local_addr().expect("address").port();
    let config = format!(
        "data_dir = {:?}\nbind = \"127.0.0.1:{port}\"\n{collector}\n[geocoder]\nenabled = false\n\n[terrain]\nenabled = false\n",
        hub.data()
    );
    fs::write(hub.path("config.toml"), config).expect("config");
    fs::write(hub.path("doubles.json"), serde_json::json!({ "anchorDir": hub.path("anchor") }).to_string())
        .expect("doubles");
}

/// Runs `serve` on `hub` until its operator channel answers, then `work`,
/// then stops it with SIGTERM.
#[cfg(target_os = "macos")]
fn while_serving(hub: &Hub, label: &str, work: impl FnOnce()) {
    let doubles = hub.path("doubles.json");
    let log = |name: &str| fs::File::create(hub.path(&format!("{label}.{name}"))).expect("log");
    let child = Command::new(BIN)
        .arg("--config")
        .arg(hub.path("config.toml"))
        .arg("serve")
        .env_clear()
        .env("HOME", hub.path("home"))
        .env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin")
        .env("TMPDIR", hub.tmp.path())
        .env("RUST_LOG", "off")
        .env("TESATLAS_HUB_JOURNEY_DOUBLES", &doubles)
        .env("HTTP_PROXY", &hub.endpoint.address)
        .env("HTTPS_PROXY", &hub.endpoint.address)
        .env("ALL_PROXY", &hub.endpoint.address)
        .env("http_proxy", &hub.endpoint.address)
        .env("https_proxy", &hub.endpoint.address)
        .stdin(Stdio::null())
        .stdout(log("out"))
        .stderr(log("err"))
        .spawn()
        .expect("serve starts");
    let mut serve = ServeChild(child);
    let serve_log = || fs::read_to_string(hub.path(&format!("{label}.err"))).unwrap_or_default();
    let started = std::time::Instant::now();
    loop {
        if let Some(status) = serve.try_wait().expect("serve state") {
            panic!("{label}: serve exited {status} before answering: {}", serve_log());
        }
        if hub.run(&["window", "status"], b"").status.success() {
            break;
        }
        assert!(started.elapsed() < Duration::from_secs(90), "{label}: serve did not answer: {}", serve_log());
        std::thread::sleep(Duration::from_millis(200));
    }
    // Work that fails drops `serve`, which ends it, and reports its own panic.
    work();
    serve.stop(Duration::from_secs(90));
}

/// M09-T24: every `setup-fleet` verb refuses with the contract's bare
/// `<code>: <text>` line (interface sections 1 and 11), the form `setup-fleet
/// figures` writes: exit 1,
/// nothing on standard output, and standard error exactly that one line. Each
/// code is reached as the real service and command give it: a configuration
/// that cannot be read, is invalid or cannot be prepared by the rename
/// hand-over; an unsafe or unreachable channel; no service; another program on
/// the socket; and the real `serve` idle (no Open window) for a Legacy Hub
/// (its configuration with the accepted deprecated table name, whose warning
/// must not appear) and a Fleet Hub, with the Fleet key file busy, unsafe,
/// invalid or without its folder. Codes that need Tesla, an Open window or a
/// stored login are not reached here; `fleet_cli_tests` proves the one report
/// writes each of them in the same form.
#[cfg(target_os = "macos")]
#[test]
fn setup_fleet_refusals_are_the_contract_lines() {
    use fleet_refusal_lines::*;

    let hub = Hub::new();
    let mut printed = Vec::new();

    // No service: every verb is refused before it reads its input.
    let key = hub.path("fleet-public-key.pem");
    let key = key.to_str().expect("path");
    for verb in FLEET_VERBS {
        let extra: &[&str] = if verb.ends_with("public-key") { &["--output", key] } else { &[] };
        printed.push(fleet_refusal(&hub, verb, extra, TOKENS, NOT_RUNNING));
    }

    // The configuration as `figures` reads it: one that cannot be read, one
    // that is invalid, and one the rename hand-over cannot prepare (a folder of
    // the current spelling whose earlier folder has moved away, and a file it
    // cannot read). An accepted deprecated table name adds no line to the
    // refusal.
    let warning = tesatlas_hub::config::deprecated_table_warning();
    let deprecated_name = warning.split('[').nth(1).and_then(|rest| rest.split(']').next()).expect("table name");
    assert_ne!(deprecated_name, "import_source");
    let deprecated = format!("[{deprecated_name}]\n");
    {
        let config_hub = Hub::new();
        let absent = config_hub.path("absent.toml");
        let invalid = config_hub.path("invalid.toml");
        fs::write(&invalid, "data_dir = \n").expect("config");
        let folder = config_hub.path("tesatlas-hub");
        fs::create_dir(&folder).expect("folder");
        let renamed = folder.join("config.toml");
        fs::write(&renamed, "data_dir = \"/nowhere\"\n").expect("config");
        fs::set_permissions(&renamed, fs::Permissions::from_mode(0o000)).expect("config mode");
        let with_alias = config_hub.path("alias.toml");
        let alias_config = fs::read_to_string(config_hub.path("config.toml")).expect("config") + &deprecated;
        fs::write(&with_alias, alias_config).expect("config");
        for verb in FLEET_VERBS {
            let extra: &[&str] = if verb.ends_with("public-key") { &["--output", key] } else { &[] };
            printed.push(fleet_refusal_at(&config_hub, &absent, verb, extra, TOKENS, CONFIG_UNREADABLE));
            printed.push(fleet_refusal_at(&config_hub, &invalid, verb, extra, TOKENS, CONFIG_INVALID));
            printed.push(fleet_refusal_at(&config_hub, &renamed, verb, extra, TOKENS, CONFIG_RENAME_FAILED));
            printed.push(fleet_refusal_at(&config_hub, &with_alias, verb, extra, TOKENS, NOT_RUNNING));
        }
        fs::set_permissions(&renamed, fs::Permissions::from_mode(0o600)).expect("config mode");
    }

    // A channel folder open to others, and a socket this user cannot connect to.
    {
        let unsafe_hub = Hub::new();
        fs::create_dir_all(unsafe_hub.data().join("operator")).expect("channel dir");
        fs::set_permissions(unsafe_hub.data(), fs::Permissions::from_mode(0o700)).expect("data mode");
        fs::set_permissions(unsafe_hub.data().join("operator"), fs::Permissions::from_mode(0o755)).expect("mode");
        let closed_hub = Hub::new();
        let closed = Impostor::bind(&closed_hub.data());
        let socket = closed_hub.data().join("operator").join("control.sock");
        fs::set_permissions(&socket, fs::Permissions::from_mode(0o000)).expect("socket mode");
        for verb in FLEET_VERBS {
            let extra: &[&str] = if verb.ends_with("public-key") { &["--output", key] } else { &[] };
            printed.push(fleet_refusal(&unsafe_hub, verb, extra, TOKENS, CHANNEL_UNSAFE));
            printed.push(fleet_refusal(&closed_hub, verb, extra, TOKENS, CHANNEL_FAILED));
        }
        assert_eq!(closed.bytes_received(), 0, "the closed socket received nothing");
    }

    // Another program of the same user on the socket is not the service.
    {
        let impostor_hub = Hub::new();
        let impostor = Impostor::bind(&impostor_hub.data());
        for verb in FLEET_VERBS {
            let extra: &[&str] = if verb.ends_with("public-key") { &["--output", key] } else { &[] };
            printed.push(fleet_refusal(&impostor_hub, verb, extra, TOKENS, UNAUTHENTICATED));
        }
        assert_eq!(impostor.bytes_received(), 0, "the impostor received nothing");
    }

    // The real service, idle: a Legacy Hub, its configuration with the
    // accepted deprecated table name (no line of its own on any stream).
    write_serving_config(&hub, &deprecated);
    let oversized = vec![b' '; 5000];
    let token: &[u8] = br#"{"accessToken":"access-0001"}"#;
    let begin: &[u8] = br#"{"clientId":"fleet-client-0001","region":"eu","redirectUri":"https://owner.example/fleet/callback"}"#;
    let redeem: &[u8] = br#"{"code":"code-0001","redirectUri":"https://owner.example/fleet/callback","clientId":"fleet-client-0001","clientSecret":"fleet-secret-value-0001","region":"eu","binding":"6f1c2a52-7d7e-4b8e-9a39-2d1f6b0c4e11","state":"synthetic-state-0001"}"#;
    let register: &[u8] = br#"{"clientId":"synthetic-client","clientSecret":"fleet-secret-value-0001","domain":"synthetic.example.test","region":"eu"}"#;
    // The command checks the sign-in settings with the sign-in's own error,
    // whose text already starts with its code (present behaviour, M09-T24
    // notes).
    let source_credential_sign_in = format!("source_credential_disabled: source_credential_disabled: {SOURCE_CREDENTIAL_TEXT}");
    let settings = format!("sign_in_settings_invalid: sign_in_settings_invalid: {SIGN_IN_SETTINGS_TEXT}");
    let protected = hub.data().join("fleet-public-key.pem");
    let protected = protected.to_str().expect("path");
    let unwritable = hub.path("missing").join("fleet-public-key.pem");
    let unwritable = unwritable.to_str().expect("path");
    while_serving(&hub, "legacy", || {
        for verb in ["setup-fleet begin", "setup-fleet"] {
            printed.push(fleet_refusal(&hub, verb, &[], &oversized, INPUT_INVALID));
            printed.push(fleet_refusal(&hub, verb, &[], token, source_credential_sign_in.as_str()));
            printed.push(fleet_refusal(&hub, verb, &[], b"{}", settings.as_str()));
        }
        printed.push(fleet_refusal(&hub, "setup-fleet begin", &[], begin, WINDOW_CLOSED));
        printed.push(fleet_refusal(&hub, "setup-fleet", &[], redeem, WINDOW_CLOSED));
        printed.push(fleet_refusal(&hub, "setup-fleet discover", &[], b"", WINDOW_CLOSED));
        printed.push(fleet_refusal(&hub, "setup-fleet activate", &[], b"", NOT_FLEET));
        printed.push(fleet_refusal(&hub, "setup-fleet register", &[], &oversized, INPUT_INVALID));
        printed.push(fleet_refusal(
            &hub,
            "setup-fleet register",
            &[],
            token,
            format!("source_credential_disabled: {SOURCE_CREDENTIAL_TEXT}"),
        ));
        printed.push(fleet_refusal(&hub, "setup-fleet register", &[], b"{}", PARTNER_SETTINGS_INVALID));
        printed.push(fleet_refusal(&hub, "setup-fleet register", &[], register, WINDOW_CLOSED));
        printed.push(fleet_refusal(&hub, "setup-fleet public-key", &["--output", protected], b"", PATH_PROTECTED));
        printed.push(fleet_refusal(&hub, "setup-fleet public-key", &["--output", unwritable], b"", UNWRITABLE));
        // A success writes nothing to standard error.
        let saved = hub.run(&["setup-fleet", "public-key", "--output", key], b"");
        assert_eq!(saved.status.code(), Some(0), "{}", stderr(&saved));
        assert_eq!(stderr(&saved), "", "a success writes nothing to standard error");
        assert!(stdout(&saved).contains("\"status\":\"public_key_saved\""), "{}", stdout(&saved));
        // The Hub's Fleet key file, as the export finds it in the secrets folder.
        let secrets = hub.data().join("secrets");
        let key_file = secrets.join("fleet-command-key.pem");
        let held = hub.path("fleet-command-key.held");
        let export = |line: &str| fleet_refusal(&hub, "setup-fleet public-key", &["--output", key], b"", line);
        let lock = fs::File::open(secrets.join("fleet-command-key.lock")).expect("key lock");
        lock.try_lock().expect("the test holds the key lock");
        printed.push(export(KEY_BUSY));
        lock.unlock().expect("unlock");
        fs::set_permissions(&key_file, fs::Permissions::from_mode(0o644)).expect("key mode");
        printed.push(export(KEY_UNSAFE));
        fs::set_permissions(&key_file, fs::Permissions::from_mode(0o600)).expect("key mode");
        fs::rename(&key_file, &held).expect("key aside");
        fs::write(&key_file, "not a key\n").expect("key");
        fs::set_permissions(&key_file, fs::Permissions::from_mode(0o600)).expect("key mode");
        printed.push(export(KEY_INVALID));
        fs::rename(&held, &key_file).expect("key back");
        let secrets_held = hub.path("secrets.held");
        fs::rename(&secrets, &secrets_held).expect("secrets aside");
        fs::write(&secrets, b"").expect("a file where the folder was");
        printed.push(export(KEY_STORAGE));
        fs::remove_file(&secrets).expect("file");
        fs::rename(&secrets_held, &secrets).expect("secrets back");
    });

    // The real service, idle: a Fleet Hub that is not signed in yet.
    write_serving_config(&hub, "[collector]\nprovider = \"fleet\"\ninterval_seconds = 0\n");
    while_serving(&hub, "fleet", || {
        printed.push(fleet_refusal(&hub, "setup-fleet activate", &[], b"", SIGN_IN_REQUIRED));
    });

    let mut wrong = Vec::new();
    for FleetRefusal { arguments, line, output, .. } in &printed {
        let expected = format!("{line}\n");
        if output.status.code() != Some(1) || !output.stdout.is_empty() || stderr(output) != expected {
            wrong.push(format!(
                "{arguments:?}: exit {:?}, stdout {:?}\n  stderr   {:?}\n  expected {expected:?}",
                output.status.code(),
                stdout(output),
                stderr(output)
            ));
        }
    }
    assert!(wrong.is_empty(), "refusals not in the contracted form:\n{}", wrong.join("\n"));
    let codes: std::collections::BTreeSet<&str> =
        printed.iter().map(|refusal| refusal.line.split(": ").next().expect("code")).collect();
    assert_eq!(codes.len(), 20, "every code reached: {codes:?}");
    assert_eq!(hub.endpoint.connections(), 0, "nothing was sent");

}

#[test]
fn w04_history_only_profile_refuses_collection_and_issuer_commands_before_input() {
    let hub = Hub::new();
    let config = format!(
        "data_dir = {:?}\nbind = '127.0.0.1:18443'\n\
         [collector.legacy_auth]\nenabled = false\n\
         [import_source]\nmode = 'history-only'\n",
        hub.data(),
    );
    fs::write(hub.path("config.toml"), config).expect("private reader config");
    hub.seal(true);

    let ready = hub.run(&["preflight"], b"");
    assert_eq!(ready.status.code(), Some(0), "{}", stderr(&ready));
    let result: serde_json::Value = serde_json::from_str(&stdout(&ready)).expect("preflight JSON");
    assert_eq!(result["state"], "history_only");
    assert_eq!(result["collectorEnabled"], false);

    let missing_grant = hub.secret("not-a-grant");
    for arguments in [
        &["setup"][..],
        &["setup-fleet", "begin"][..],
        &["window", "open", "--grant", &missing_grant][..],
        &["window", "host-id"][..],
    ] {
        let output = hub.run(arguments, TOKENS);
        assert_refused(&output, "history_only_hub");
        assert!(stdout(&output).is_empty());
    }
    assert!(!hub.data().exists(), "preflight and refusals did not create a catalogue");

    // Bootstrap prepares the catalogue and cursor key a history-only Hub
    // needs, and no provider keyring or collection permission.
    let bootstrap = hub.run(&["bootstrap"], b"");
    assert_eq!(bootstrap.status.code(), Some(0), "{}", stderr(&bootstrap));
    let result: serde_json::Value =
        serde_json::from_str(&stdout(&bootstrap)).expect("bootstrap JSON");
    assert_eq!(result["status"], "bootstrapped");
    assert_eq!(result["profile"], "history_only");
    assert!(hub.data().join("secrets/hub-cursor.key").is_file());
    assert!(!hub.data().join("secrets/credential-keys").exists());
    assert!(!hub.data().join("window").exists());
    let ready = hub.run(&["preflight"], b"");
    assert_eq!(ready.status.code(), Some(0), "{}", stderr(&ready));
    let result: serde_json::Value = serde_json::from_str(&stdout(&ready)).expect("preflight JSON");
    assert_eq!(result["state"], "history_only");
    let again = hub.run(&["bootstrap"], b"");
    assert_eq!(again.status.code(), Some(0), "{}", stderr(&again));
    assert_eq!(hub.endpoint.connections(), 0);
}

/// Simulate a failed switch from an always-on recorder. Occupy the intended
/// listener so that even a binary that ignores the failure exits promptly.
/// A failed handback must refuse service before it even tries to bind.
#[cfg(target_os = "linux")]
#[test]
fn history_only_serve_refuses_a_failed_handback_before_binding() {
    use tesatlas_hub::db::{always_on_recorder_since, begin_always_on_era};

    let hub = Hub::new();
    let held = TcpListener::bind("127.0.0.1:0").unwrap();
    let config = format!(
        "data_dir = {:?}\nbind = '{}'\n[collector.legacy_auth]\nenabled = false\n[import_source]\nmode = 'history-only'\n",
        hub.data(),
        held.local_addr().unwrap()
    );
    fs::write(hub.path("config.toml"), config).unwrap();
    let init = hub.run(&["bootstrap"], b"");
    assert!(init.status.success(), "{}", stderr(&init));
    let db = rusqlite::Connection::open(hub.data().join("hub.sqlite")).unwrap();
    let start = 1_700_000_000_000;
    assert_eq!(begin_always_on_era(&db, start).unwrap(), Some(start));
    db.execute_batch(
        "CREATE TRIGGER refuse_end BEFORE DELETE ON hub_metadata
        WHEN OLD.key='always_on_recorder_since'
        BEGIN SELECT RAISE(ABORT,'fixture handback failure'); END;",
    )
    .unwrap();
    let count = || {
        db.query_row(
            "SELECT count(*) FROM collection_coverage WHERE sealed='always-on-end'",
            [],
            |row| row.get::<_, i64>(0),
        )
        .unwrap()
    };
    let failed = hub.run(&["serve"], b"");
    assert!(!failed.status.success());
    assert!(
        stderr(&failed).contains("recorder handback failed"),
        "{}",
        stderr(&failed)
    );
    assert_eq!(always_on_recorder_since(&db).unwrap(), Some(start));
    assert_eq!(count(), 0);
    db.execute_batch("DROP TRIGGER refuse_end").unwrap();
    for _ in 0..2 {
        // Once the fault clears, handback precedes the occupied listener.
        let retry = hub.run(&["serve"], b"");
        assert!(!retry.status.success());
        assert!(!stderr(&retry).contains("recorder handback failed"));
        assert_eq!(always_on_recorder_since(&db).unwrap(), None);
        assert_eq!(count(), 1);
    }
    assert_eq!(hub.endpoint.connections(), 0);
}

/// The owner takes the password from standard output, before a
/// configuration exists: it is the only line there.
#[test]
fn generate_backup_password_prints_one_password_without_a_configuration() {
    let hub = Hub::new();
    let printed = || {
        let output = hub.run_at(&hub.path("absent.toml"), &["generate-backup-password"], b"", &[]);
        assert!(output.status.success(), "{}", stderr(&output));
        assert!(output.stderr.is_empty(), "{}", stderr(&output));
        stdout(&output)
    };
    let first = printed();
    let groups: Vec<&str> = first.strip_suffix('\n').expect("one line").split('-').collect();
    assert_eq!(groups.len(), 8);
    assert!(groups.iter().all(|group| group.len() == 4 && group.bytes().all(|byte| byte.is_ascii_alphanumeric())));
    assert_ne!(printed(), first, "each password is new");
    assert!(!hub.data().exists() && !hub.path("absent.toml").exists(), "nothing is saved");
}

#[test]
fn explicit_healthcheck_leaves_moved_config_alone() {
    let hub = Hub::new();
    let name = "tesatlas-hub";
    let old = tesatlas_hub::platform::name_migration::spelling::earlier(name).unwrap();
    let current = hub.path(name);
    fs::create_dir(&current).unwrap();
    let config = current.join("config.toml");
    let before = format!("data_dir = {:?}\n", hub.path(&old));
    let args = [
        "healthcheck",
        "--ca-file",
        "relative.pem",
        "--server-name",
        "hub.example.invalid",
    ];
    for contents in [before.as_bytes(), b"\xff"] {
        fs::write(&config, contents).unwrap();
        let result = hub.run_at(&config, &args, b"", &[]);
        assert!(!result.status.success());
        assert_eq!(fs::read(&config).unwrap(), contents);
        assert!(String::from_utf8_lossy(&result.stderr).contains("--ca-file must be absolute"));
    }
    assert_eq!(hub.endpoint.connections(), 0);
}

#[test]
fn source_check_json_stays_on_stdout_with_logging() {
    let hub = Hub::new();
    let car_id = "32749";
    let password = hub.secret("synthetic-password-path-marker");
    fs::write(&password, b"synthetic-password-value-marker").expect("password fixture");
    fs::set_permissions(&password, fs::Permissions::from_mode(0o600)).expect("password mode");
    // This listener drops each connection without reading or replying.
    let recorder = CountingEndpoint::spawn();
    let address = recorder.address.strip_prefix("http://").expect("loopback address");
    let source = format!("postgresql://synthetic_reader_marker@{address}/synthetic_database_marker");
    for level in [None, Some("info"), Some("off")] {
        let arguments = [
            "source-check", "--source", &source, "--car-id", car_id, "--postgres-password-file", &password,
            "--accept-schema-evidence",
        ];
        let mut command = hub.command_at(&hub.path("config.toml"), &arguments, &[]);
        if let Some(level) = level { command.env("RUST_LOG", level); }
        else { command.env_remove("RUST_LOG"); }
        let output = command.output().expect("binary exits");
        assert_eq!(output.status.code(), Some(1));
        let report: serde_json::Value =
            serde_json::from_slice(&output.stdout).expect("one JSON document on stdout");
        assert_eq!(report["selectedCarId"], 32749);
        assert_eq!(report["status"], "unavailable");
        assert_eq!(report["reasonCode"], "source_unavailable");
        let diagnostic = stderr(&output);
        assert_eq!(diagnostic.contains("read-only compatibility check"), level == Some("info"));
        assert!(!diagnostic.contains("is deprecated"));
        // Compare complete fields so a timestamp or loopback port cannot match the ID.
        assert!(
            !diagnostic.split_whitespace().flat_map(|part| part.split('='))
                .any(|part| part.trim_matches(|c: char| !c.is_ascii_digit()) == car_id),
            "selected car ID leaked on stderr: {diagnostic}"
        );
        for private in ["synthetic_reader_marker", "synthetic_database_marker", "synthetic-password-path-marker", "synthetic-password-value-marker"] {
            assert!(!diagnostic.contains(private), "private marker leaked on stderr: {private}");
        }
    }
    assert!(!hub.data().exists());
    assert_eq!(hub.endpoint.connections(), 0);
}

#[test]
fn source_check_disallowed_host_reports_invalid_source_before_reading_password() {
    let hub = Hub::new();
    let key = hub.secret("unused");
    let result = hub.run_at(
        &hub.path("absent.toml"),
        &[
            "source-check",
            "--source",
            "postgresql://reader@localhost/sourcedb",
            "--car-id",
            "7",
            "--postgres-password-file",
            &key,
        ],
        b"",
        &[],
    );
    assert!(!result.status.success());
    let report: serde_json::Value =
        serde_json::from_slice(&result.stdout).expect("structured failure");
    assert_eq!(report["selectedCarId"], 7);
    assert_eq!(report["status"], "unavailable");
    assert_eq!(report["reasonCode"], "invalid_source");
    assert!(
        report["guidance"]
            .as_str()
            .unwrap()
            .contains("numeric loopback")
    );
    assert!(!report.to_string().contains("localhost"));
    assert_eq!(hub.endpoint.connections(), 0);
}

#[test]
fn non_unicode_cli_paths_reach_the_normal_parser() {
    use std::os::unix::ffi::OsStrExt;
    let path = std::ffi::OsStr::from_bytes(b"fixture-\xff.toml");
    let help = Command::new(BIN)
        .arg("--config")
        .arg(path)
        .arg("--help")
        .output()
        .unwrap();
    assert!(help.status.success(), "{help:?}");
    assert!(
        String::from_utf8_lossy(&help.stdout)
            .to_ascii_lowercase()
            .contains("usage:")
    );
}

/// A crash leaves no memory image on the disk: the program sets its core limit
/// to zero before it does anything else. `fleet-count` waits for its
/// standard input, which holds the process open while its limits are read.
#[cfg(target_os = "linux")]
#[test]
fn the_running_program_has_a_core_limit_of_zero() {
    let home = TempDir::new().unwrap();
    let mut child = ServeChild(
        Command::new(BIN)
            .arg("fleet-count")
            .env("HOME", home.path())
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let limits = format!("/proc/{}/limits", child.0.id());
    let deadline = std::time::Instant::now() + Duration::from_secs(30);
    loop {
        let text = fs::read_to_string(&limits).unwrap();
        let line = text.lines().find_map(|line| line.strip_prefix("Max core file size")).unwrap();
        if line.split_whitespace().take(2).eq(["0", "0"]) {
            break;
        }
        assert!(child.try_wait().unwrap().is_none(), "the program ended first");
        assert!(std::time::Instant::now() < deadline, "the core limit is still {line}");
        std::thread::sleep(Duration::from_millis(20));
    }
}
