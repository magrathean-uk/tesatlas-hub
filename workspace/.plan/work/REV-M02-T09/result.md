## RESULT REV-M02-T09
status: done
summary: verdict: changes-required
  reviewed: 74a219a
  Two blocking findings. Report supplied inline under the brief’s fallback because the sandbox prevents writing findings.md.
changes: none
verification: PASS - frozen HEAD confirmed, scoped diff and outbound call chains inspected using git, rg and numbered source reads. No builds or tests run. FAIL - mandated clean-development doctor diagnosis.
risks: Storage diagnosis found a dead/unverifiable lifecycle-lock owner and 37 GB internal free space, below 40 GB; no repairs attempted.
questions_for_g: none
### Findings

1. **Blocking - stream teardown sends after window closure or expiry.** [session.rs:226](/Volumes/4TB/dev/worktrees/hub/M02-T09/src/collection/tesla_stream/session.rs:226) treats permit expiry/cancellation as ordinary shutdown. Call chain: `Shutdown::wait` → `read_loop` → `SessionEnd::shutdown` → `finish_subscribed` → unsubscribe at line 1978 → `close_handshake` → Close frame at line 2026. These writes bypass `egress.rs` after the permit has ended. The new tests explicitly expect those frames after closure, including an unsubscribe at the deadline (`session_tests.rs:2166`, `:2224`). **Required fix:** distinguish window termination from ordinary shutdown and drop the socket without further writes when authority ends; gate and bound other teardown writes. Change the tests to require no post-window frames.

2. **Blocking - cached permits can outlive the absolute window deadline.** [egress.rs:50](/Volumes/4TB/dev/worktrees/hub/M02-T09/src/api/fleet_api/egress.rs:50) converts the gate’s remaining duration into `Tokio Instant::now() + time_left`; `ended` at line 66 subsequently checks only that timer and cancellation. It never rechecks the wall deadline. After a forward wall-clock jump, or macOS sleep across expiry, an existing permit remains usable until a supervisor sweep cancels it. Call chain: stream `attempt` obtains permit → credential/admission wait → `Shutdown::wait` sees neither cancellation nor elapsed Tokio deadline → `open_socket`/`TcpStream::connect` (`session.rs:1205`, `:1438`), subscribe or Ping. **Required fix:** retain absolute authority deadlines and revalidate them before network transitions, including after suspension; enforce absolute expiry for in-flight work independently of supervisor sweeps. Cover wall-clock expiry and sleep with an already-held permit.

Scoped outbound trace:

| Path | Passes through `egress.rs` |
|---|---|
| Legacy refresh, including detached exchange jobs | Yes: `run_exchange` → `ask(TokenExchange)` → `PreparedRequest::send` → `bound` |
| Owner discovery, reads, confirmation, actions and 401 resends | Yes: each reaches `execute_envelope_request_with` → `ask(Request)` → `bound` |
| Fleet refresh | Yes: `FleetAuthApi::refresh` → `ask_gate(TokenExchange)`; Fleet refused |
| Fleet reads, wake, proxy commands and telemetry configuration/removal | Yes: `execute_json` → `ask_gate(Request)`; Fleet refused |
| Stream connect, subscribe and Ping | Initial permit held through `Shutdown`; cached-expiry defect in finding 2 |
| Stream unsubscribe and Close | Ungated teardown; finding 1 |
| Stream reconnects | Each new attempt asks again |
| HTTP redirects and transport retries | Redirects disabled; transport retries remain inside the bounded HTTP future |
| Test endpoint routing | `cfg(test)` only; release uses the process-wide gate |

Initial gate refusal precedes HTTP execution or stream DNS/connect. Token-exchange grace is selected only for refresh sends; subsequent requests obtain separate permits. No current caller reuses a grace permit for another operation.

No copied/adapted-code indicators or foreign attribution markers found in the reviewed diff. No TeslaMate source accessed.
