## RESULT WGE-FIX
status: done
summary: All five findings are fixed (one P1, four P2), each with a test named after it (wge_fix_1 to wge_fix_5); none was shown wrong. Tests are in 3d73ce63 and fixes in eba22424.
Proof that the tests catch the bugs: with the five source files set back to the base logic, all five wge_fix tests fail; on eba22424 all pass.
Normal windows (no grace field) are unchanged: fix 4 limits the new gap endpoint to grace windows, and fix 2 applies only to grace windows. The signed hard end still holds.
I restored the five files that the stopped run had left set back to the base, then reviewed its commits. Fix 1 reaches the stream's Ping check, so a held stream cannot send while the hard end is being written.
changes: src/api/fleet_api/egress.rs, src/collection/window/clock.rs, src/collection/window/controller.rs, src/collection/window/gate.rs, src/collection/window/supervisor.rs, src/collection/window/tests/drive_grace.rs
verification: Base proof `cargo test --locked --lib wge_fix_` on the base logic: 5 failed, as intended. On eba22424, all through one lane job (WGE-FIX-check-4): `cargo check --locked --all-targets` pass; `cargo test --locked --lib -- wge_fix_ window_grace_edge_ drive_grace collection::window handback window_gate` pass (167 passed, 0 failed, 2 ignored); `cargo clippy --locked --all-targets -- -D warnings` pass. The four repository gates (layout, provenance, own-code, name policy --strict) pass.
risks: A normal window that latches the end on a brief forward clock step still closes at that step's reading, as it did before this work; this is left alone because the brief keeps normal windows exactly as today. The full test suite was not run, only the named tests.
questions_for_g: none
