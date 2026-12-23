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
