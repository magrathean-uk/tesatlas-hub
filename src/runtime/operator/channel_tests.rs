// SPDX-License-Identifier: AGPL-3.0-only

use super::*;
use std::sync::mpsc;

const TIMEOUT: Duration = Duration::from_secs(10);

/// Short enough for a Unix socket path.
fn channel_root() -> tempfile::TempDir {
    let base = std::env::temp_dir();
    let base = if base.as_os_str().len() <= 50 { base } else { PathBuf::from("/tmp") };
    tempfile::TempDir::new_in(base).expect("temp dir")
}

/// Panics on `window close`, answers `window status` at once, and holds every
/// other request until the test lets it go.
struct Handler {
    entered: Mutex<mpsc::Sender<()>>,
    release: Mutex<mpsc::Receiver<()>>,
}

impl Handler {
    fn new() -> (Arc<Self>, mpsc::Receiver<()>, mpsc::Sender<()>) {
        let (entered, has_entered) = mpsc::channel();
        let (let_go, release) = mpsc::channel();
        (Arc::new(Self { entered: Mutex::new(entered), release: Mutex::new(release) }), has_entered, let_go)
    }
}

impl OperatorHandler for Handler {
    fn handle(&self, request: OperatorRequest) -> Result<serde_json::Value, OperatorRefusal> {
        match request {
            OperatorRequest::WindowClose => panic!("synthetic handler fault"),
            OperatorRequest::WindowStatus => Ok(serde_json::json!("closed")),
            _ => {
                self.entered.lock().expect("entered").send(()).expect("test waits");
                let _ = self.release.lock().expect("release").recv();
                Ok(serde_json::Value::Null)
            }
        }
    }
}

#[test]
fn a_handler_that_panics_answers_and_keeps_no_place() {
    let root = channel_root();
    let (handler, _entered, _let_go) = Handler::new();
    let _server = ChannelServer::bind(root.path(), handler).expect("channel");
    for _ in 0..=MAX_ACTIVE_REQUESTS {
        let refused = forward(root.path(), &OperatorRequest::WindowClose, TIMEOUT).unwrap_err();
        assert_eq!(refused.code, CHANNEL_FAILED);
        assert!(refused.message.contains("internal error"), "{}", refused.message);
    }
    assert_eq!(forward(root.path(), &OperatorRequest::WindowStatus, TIMEOUT).expect("still served"), "closed");
}

#[test]
fn a_new_connection_waits_for_the_next_free_place() {
    let active = Arc::new(Active::default());
    let (stream, _other_end) = UnixStream::pair().expect("pair");
    let taken: Vec<_> =
        (0..MAX_ACTIVE_REQUESTS).map(|_| active.enter(&stream, Duration::ZERO).expect("a free place")).collect();
    assert_eq!(active.enter(&stream, Duration::ZERO), None, "full");
    let leaving = {
        let active = active.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(50));
            active.leave(taken[0]);
        })
    };
    assert!(active.enter(&stream, Duration::from_secs(30)).is_some(), "the place that became free");
    leaving.join().expect("leaves");
}

#[test]
fn a_full_service_answers_busy_and_the_command_says_so() {
    let root = channel_root();
    let (handler, entered, let_go) = Handler::new();
    let _server = ChannelServer::bind(root.path(), handler).expect("channel");
    let held: Vec<_> = (0..MAX_ACTIVE_REQUESTS)
        .map(|_| {
            let data = root.path().to_owned();
            std::thread::spawn(move || forward(&data, &OperatorRequest::SettingsStatus, TIMEOUT))
        })
        .collect();
    for _ in &held {
        // One handler at a time waits for its release; the others wait for the
        // lock, so entering is what fills a place.
        entered.recv_timeout(TIMEOUT).expect("a held request");
    }
    // One refusal more than there are places. Each waits out the service's wait
    // for a place, so more of them only add time.
    for _ in 0..=MAX_ACTIVE_REQUESTS {
        let refused = forward(root.path(), &OperatorRequest::WindowStatus, TIMEOUT).unwrap_err();
        assert_eq!(refused.code, CHANNEL_BUSY, "{}", refused.message);
    }
    for _ in &held {
        let_go.send(()).expect("handler waits");
    }
    for request in held {
        request.join().expect("client").expect("held request answered");
    }
}

#[test]
fn an_answer_sent_before_the_request_was_read_is_not_lost() {
    let busy = |stream: &mut UnixStream| answer(stream, Err(OperatorRefusal::new(CHANNEL_BUSY, "try again")));

    // Closed before the command writes: its write fails.
    let (client, mut service) = UnixStream::pair().expect("pair");
    busy(&mut service);
    drop(service);
    let refused = exchange(client, &OperatorRequest::WindowStatus, TIMEOUT).unwrap_err();
    assert_eq!(refused.code, CHANNEL_BUSY, "{}", refused.message);

    // Closed with the request unread: Linux ends the command's read with a reset.
    let (client, mut service) = UnixStream::pair().expect("pair");
    let command = std::thread::spawn(move || exchange(client, &OperatorRequest::WindowStatus, TIMEOUT));
    let mut first = [0_u8; 1];
    service.read_exact(&mut first).expect("the request has arrived");
    busy(&mut service);
    drop(service);
    assert_eq!(command.join().expect("command").unwrap_err().code, CHANNEL_BUSY);

    // Closed without an answer stays a channel failure.
    let (client, service) = UnixStream::pair().expect("pair");
    drop(service);
    let refused = exchange(client, &OperatorRequest::WindowStatus, TIMEOUT).unwrap_err();
    assert_eq!(refused.code, CHANNEL_FAILED);
}

#[test]
fn a_program_that_calls_itself_the_hub_is_not_taken_for_it() {
    use std::os::unix::process::CommandExt as _;
    let ours = std::env::current_exe().expect("this program");
    assert!(same_executable(&ours, &process_executable(std::process::id() as i32).expect("this process")));

    let mut impostor = std::process::Command::new("/bin/sh")
        .arg0(&ours)
        .args(["-c", "echo running; read line"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("impostor");
    // Until the child runs its own program the kernel may still name this one.
    // Only that program prints the line.
    let mut running = String::new();
    std::io::BufRead::read_line(
        &mut std::io::BufReader::new(impostor.stdout.take().expect("its output")),
        &mut running,
    )
    .expect("impostor is running");
    assert_eq!(running, "running\n");
    let theirs = process_executable(impostor.id() as i32);
    drop(impostor.stdin.take());
    let _ = impostor.wait();
    assert!(!same_executable(&ours, &theirs.expect("the kernel names its program")));
}
