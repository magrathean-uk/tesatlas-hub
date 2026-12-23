## RESULT PG-1
status: done
summary: Hub quick gate passes on 6849c829. Each round 2 finding test fails with its fix reverted and passes with it restored. The notes.md Round 2 close is written. No new commit was needed.
changes: none in the repo; notes.md and progress.md updated under .plan/work/PG-1/
verification:
- pass: `cargo check --locked --all-targets`
- pass: `cargo clippy --locked --all-targets -- -D warnings`
- pass: `cargo test --locked --lib pg1_` (8 passed)
- pass: all four repository gates (layout, provenance, own-code, name-policy --strict)
- finding 1 (revert `drop(gate)`): `pg1_finding1_gate_held_total_is_logged_after_the_gate_is_released` FAILED
- finding 2 (old resume `?` and log-only-if-resumed): `pg1_finding2_resume_is_timed_when_no_intent_is_left` and `pg1_finding2_resume_is_timed_when_the_sweep_fails` both FAILED
- finding 3 (remove `HandbackRun::start()`): `pg1_finding3_repair_recovery_logs_one_line_per_vehicle_and_phase` FAILED
risks:
- The finding 1 test checks that the gate is released before the total is logged. It does not check the moved start sample (taken before each acquisition attempt); that part rests on reading the code.
- No full suite was run, per the brief; the night suite covers it.
questions_for_g: none
