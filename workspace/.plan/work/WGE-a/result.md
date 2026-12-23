## RESULT WGE-a
status: done
summary: All four edges are fixed, each with a `window_grace_edge_` test that fails on db395b0f code and passes on 8f30ca84.
- Edge 1: the hand-back gap now ends at a clock reading taken after the tick, so a slow tick keeps the gap.
- Edge 2: the grace end is journalled before held permits are cut.
- Edge 3: a held permit's reading only acts on the window it was granted in, never on a successor.
- Edge 4: permits of a window with a drive grace now report what they see, so a hard end seen before the signed end is final. A reading inside the grace still ends nothing. Normal windows behave as before. Detail is in .plan/work/WGE-a/notes.md.
changes: src/collection/window/gate.rs, src/collection/window/supervisor.rs, src/collection/window/tests/drive_grace.rs (commits 08011db3 tests, 8f30ca84 fixes)
verification: Through the lane on this Mac. The new tests on db395b0f gate.rs and supervisor.rs: 4 failed (pass expected). `cargo check --locked --all-targets` pass. `cargo test --locked --lib -- window_grace_edge_ drive_grace collection::window handback window_gate fleet_api::egress`: 159 passed, 0 failed, 2 ignored. `cargo clippy --locked --all-targets -- -D warnings` pass. The repository-layout, provenance, own-code and name-policy (strict) gates all pass. Logs are in .plan/work/WGE-a/check-1.log and check-2.log.
risks: (1) Edge 4 means a permit granted before the signed end can now trigger the waiting-for-the-controller state at the signed end, which a fresh permit request already did. (2) A permit granted between `open` and `arm_drive_grace` does not report (the controller arms straight after opening).
questions_for_g: none
