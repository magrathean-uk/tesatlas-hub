// SPDX-License-Identifier: AGPL-3.0-only

use super::*;

const DEADLINE: Duration = Duration::from_millis(500);

/// Synthetic input that arrives only after the service's request deadline.
struct Typed(&'static [u8]);

impl Read for Typed {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        std::thread::sleep(DEADLINE * 3 / 2);
        self.0.read(buffer)
    }
}

struct Answers;

impl operator::channel::OperatorHandler for Answers {
    fn handle(&self, _: OperatorRequest) -> Result<serde_json::Value, OperatorRefusal> {
        Ok(serde_json::json!({"answered": true}))
    }
}

#[test]
fn input_typed_past_the_request_deadline_still_reaches_the_service() {
    // Short enough for the channel's socket path, also with a long `TMPDIR`.
    let base = std::env::temp_dir();
    let base = if base.as_os_str().len() <= 50 { base } else { "/tmp".into() };
    let root = tempfile::tempdir_in(base).expect("synthetic Hub");
    let _service = operator::channel::ChannelServer::bind_with_deadline(
        root.path(), std::sync::Arc::new(Answers), DEADLINE,
    ).expect("channel bound");
    let proof = operator::channel::connect(root.path()).expect("the service runs");
    let (bytes, stream) = read_sign_in_input(proof, root.path(), Typed(b"typed"), "setup")
        .expect("input and a fresh connection");
    assert_eq!(bytes.as_slice(), b"typed");
    let answer = operator::channel::exchange(stream, &OperatorRequest::WindowStatus, FORWARD_TIMEOUT)
        .expect("the service answers");
    assert_eq!(answer["answered"], true);
}

fn channel() -> (tempfile::TempDir, operator::channel::ChannelServer) {
    let base = std::env::temp_dir();
    let base = if base.as_os_str().len() <= 50 { base } else { "/tmp".into() };
    let root = tempfile::tempdir_in(base).expect("synthetic Hub");
    let service = operator::channel::ChannelServer::bind_with_deadline(
        root.path(), std::sync::Arc::new(Answers), DEADLINE,
    ).expect("channel bound");
    (root, service)
}

/// `ssh` without `-t`: standard input is a pipe that stays open after Enter.
#[test]
fn setup_complete_takes_the_line_while_standard_input_stays_open() {
    let (root, _service) = channel();
    let (input, mut owner) = std::io::pipe().expect("pipe");
    owner.write_all(b"one synthetic line\nnot part of it").expect("typed");
    let proof = operator::channel::connect(root.path()).expect("the service runs");
    let data = root.path().to_path_buf();
    let (sender, received) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let read = read_sign_in_line(proof, &data, input).map(|(bytes, _)| bytes.to_vec());
        let _ = sender.send(read.map_err(|refusal| refusal.code));
    });
    let read = received.recv_timeout(Duration::from_secs(10));
    drop(owner);
    assert_eq!(read.expect("read before standard input closed").expect("line"), b"one synthetic line\n");
}

#[test]
fn setup_complete_keeps_the_size_limit_of_its_line() {
    let (root, _service) = channel();
    for (length, accepted) in [(SETUP_INPUT_MAX_BYTES - 1, true), (SETUP_INPUT_MAX_BYTES, false)] {
        let mut line = vec![b'a'; length];
        line.push(b'\n');
        let proof = operator::channel::connect(root.path()).expect("the service runs");
        assert_eq!(read_sign_in_line(proof, root.path(), line.as_slice()).is_ok(), accepted, "{length}");
    }
}
