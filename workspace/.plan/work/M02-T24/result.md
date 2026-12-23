## RESULT M02-T24
status: done
summary: The review's P1 is fixed. Supervisor::reset_start_backoff clears only failures and retry_at_mono, keeping gap_start and custody. The Signal::Reloaded arm calls it instead of rebuilding the supervisor. A new advancing-clock regression shows the pre-sign-in gap survives reload and appears in the handback (gap T0..T0+30, coverage 10 s).
changes: src/collection/window/supervisor.rs, src/runtime/operator/authority.rs, src/application/main/operator_window_tests.rs
verification: cargo test --locked --bin teslatlas-hub collection_window PASS (3 tests, run via hostload, HEAVY_BUILD_SLOT=hub); cargo test --locked --lib collection::window PASS (60 tests). Negative case: my first draft of the new test failed ("the backoff holds") when the clock had already passed the 4 s backoff, so the test does detect an expired backoff. I did not run a mutant that restores the rebuild. Lint: cargo fmt --check and cargo clippy -D warnings both report findings, but in files outside my ownership (tests/interop/seed.rs, n1_cli_report_tests.rs, lifecycle code) and on import lines in supervisor.rs that I did not touch. I did not fix these.
risks: Live first-sign-in readiness is still unverified end to end; the tests use synthetic slots. Pre-existing fmt and clippy findings on main remain.
questions_for_g: none
