## RESULT WGE-b
status: blocked
summary: blocked: slot. Same as done-unverified: code committed, but check, focused tests and clippy not run (no lane slot in 12 minutes, load 24.21, 3 holders).
The gate pauses new grants during an in-grace probe and leaves held permits running; a timely answer while driving resumes the grants and keeps the grace, otherwise the window closes as today. Normal windows never pause.
New test window_grace_edge_probe_in_the_grace_keeps_held_permits_and_pauses_new_ones; the round-1 probe test now shares its setup helpers, assertions unchanged. Commits: test abbaa9af, fix 5e92fa3b.
Probe bound: NTP_TIMEOUT in src/runtime/operator/authority.rs:44 is private, so the 5 s constant stays in the controller with a comment naming it.
Details in .plan/work/WGE-b/notes.md (round 2 section).
changes: src/collection/window/gate.rs, src/collection/window/controller.rs, src/collection/window/tests/drive_grace.rs
verification: four repository gates pass on 5e92fa3b; check-4.sh not run (no slot): cargo check --locked --all-targets, cargo test --locked --lib -- window_grace_edge_ drive_grace collection::window handback window_gate, cargo clippy --locked --all-targets -- -D warnings
risks: nothing compiled yet; I judged from the code, without running it, that the new test fails on f6bf6089.
questions_for_g: none
