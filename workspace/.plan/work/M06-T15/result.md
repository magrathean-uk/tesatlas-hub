## RESULT M06-T15
status: done
summary: Round 2 (DEC-128) is finished on the same branch: findings 2 and 11 are fixed in 992cc6c, and 17f7cf1 removes an unused `mut` that `cargo check` flagged.
Finding 2: a test seam makes the volume fill part-way through a run (a short write, then ENOSPC). Encrypted and plaintext streamed backups and restores each fail with an error, the previous good backup still verifies and the live data are unchanged.
Finding 11: the signal thread now takes the prompt lock and ends the process while still holding it, so the hidden-typing mode can no longer be switched on just before exit. A deterministic PTY test covers this.
Every heavy step waited on the <other-project> state file, then hostload, then the heavy-build lock. The block verify passed on the final commit.
Details: .plan/work/M06-T15/notes.md and .plan/work/M06-T15/evidence.md (Round 2 sections).
changes: src/storage/data_recovery.rs, src/storage/data_recovery/encrypted_backup.rs, src/storage/data_recovery/recovery_password.rs, src/storage/data_recovery/tests/m06_t15.rs, docs/operations/backup-and-recovery.md
verification: `cargo check --locked --tests` on 992cc6c (job T15-check-6) passed with one unused_mut warning, fixed in 17f7cf1. `cargo test --locked --lib data_recovery -- --test-threads 3` on 17f7cf1 (job T15-verify-3) passed: 116 passed, 0 failed, 1 ignored (it was already ignored before this task), no compiler warnings. The layout, provenance and name-policy `--strict` gates passed; `git diff --check` is clean. The coordinator should run the full suite for the integrated batch.
risks: The plaintext backup's payload copy goes through the store's `fs::copy` (src/storage/db/maintenance.rs, outside this block), so the plaintext test fills the volume at the envelope (manifest and completion marker) rather than mid-payload. That path was already in place and still deletes the unpublished payload before returning the error. The finding 11 test is shown to fail on 1280db9 by reasoning only, not by a run (DEC-081 allows one focused run).
questions_for_g: none
### Findings
- Finding 2 tests: data_recovery_m06_t15_a_volume_filling_partway_fails_encrypted_runs_safely, data_recovery_m06_t15_a_volume_filling_partway_fails_plaintext_streamed_runs_safely
- Finding 11 tests: data_recovery_m06_t15_pty_signal_before_activation_keeps_the_terminal (child data_recovery_m06_t15_pty_child_signalled_before_activation)
- The round 1 acceptance-line tests are unchanged and all pass; they are mapped per line in evidence.md.
