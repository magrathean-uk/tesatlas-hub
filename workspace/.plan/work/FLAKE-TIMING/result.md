## RESULT FLAKE-TIMING
status: done
summary: Under paused tokio time, timers fired spuriously whenever the runtime idled on a blocking task.
summary: The two worker tests now wait through a `guarded` helper with a real-time hang guard.
summary: The operator test now waits on the probe's call count instead of fixed sleeps.
summary: Lane job FLAKE-TIMING-check-1 on db395b0f exited 0. It covered 3 x 10 exact runs, the `c9_` and `runtime::operator` filters, check, clippy and the four gates.
changes: src/collection/collector/tests/b3_c9_w.rs, src/runtime/operator/tests.rs
verification: cargo check --locked --all-targets pass; 3 tests x 10 exact runs pass; c9_ (148) pass; runtime::operator (31) pass; clippy -D warnings pass; four repository gates pass
risks: guarded spins a 200 microsecond yield loop while waiting, which costs some CPU for a test's duration; the real-time guards (180 s and 120 s) only bound a true hang
questions_for_g: none
