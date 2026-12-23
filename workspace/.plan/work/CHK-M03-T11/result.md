## RESULT CHK-M03-T11
status: done
summary: I ran the whole library suite once on c5d2717 (worktree clean before and after). It gave 3395 passed, 4 failed, 114 ignored (exit 101), against 3392 passed, 0 failed on bfa0f08. Three failures are test fixtures that pin 79 as the head, and the product code is right. The fourth, the user_lifetime_lock test, is outside the diff and looks flaky. My by-name rerun was deferred because the heavy slot stayed busy, so it has no pass or fail evidence. No review exists yet, so the findings below judge the block's own lines. The slot was released at 14:57 GMT. Full evidence is in .plan/work/CHK-M03-T11/evidence.md and the log is in the job folder under /Volumes/4TB/dev/jobs/teslatlas-service/CHK-M03-T11-*/.
check: fail
checked: c5d2717faf2f187a713d6738246c4ac0615fbb1c
- 3395 passed, 0 of the 7 import_seam tests failed, 4 failed, 114 ignored.
- Open: src/auth/credential_migration/tests.rs:575 (`ct045_fresh_store`) and src/storage/db/tests/g24_m1_suffix.rs:164 (`suffix_steps_run_once`) assert a literal 79 where the head is now 80. Fix in the fixtures.
- Open: src/runtime/diagnostics/g24_m2_diagnostics.rs:34 (`ct045_status_routes`) writes `SCHEMA_VERSION - 1`, which is now 79 and counts as credential-format complete. Fix in the fixture by using the pre-credential rung (version 78).
- Open: src/platform/user_lifetime_lock.rs:249 (`duplicate_process_is_rejected_then_drop_allows_restart`) failed with AlreadyRunning. The diff does not touch src/platform. Rerun by name once a slot is free.
changes: none
verification:
- Worktree HEAD and `git status --porcelain` check: pass.
- The full verify, `hostload.sh run --strict --wait 1800 ... cargo test --locked --lib -- --test-threads=3` under `run-job --timeout 3300`: ran, exit 101, fail on 4 tests.
- By-name rerun of `user_lifetime_lock` under `hostload.sh --wait 300`: deferred because the slot was busy (M06-T09, then M04-T07), not run.
risks:
- src/storage/db/store_opening.rs:460 refuses a v79 store on read-only opens, and no test covers it. This is a product decision for a later task.
- The restartable-migration test (`import_seam_schema_v80_reopen_is_idempotent`) rolls back a hand-built transaction. It does not inject a failure inside the real rung.
- The one-transaction claim covers the v80 rung only. A v78 store commits the credential rung first and the seam rung second, with the guard running before both.
questions_for_g: none
### Findings
- Credential-format checks widened to 79..=SCHEMA_VERSION: closed (`import_seam_schema_v80_credentials_open_and_read_after_migration` passed; `credential_format_schema` in src/storage/db/credential_pairs.rs:2425).
- Migration is one transaction and restartable: closed for the v80 rung (`import_seam_schema_v80_reopen_is_idempotent` passed; `seam_schema_rung` in src/storage/db/migrations.rs). The test does not inject a real mid-rung failure.
- A refused store is left unchanged: closed (`import_seam_schema_v80_refuses_pre_seam_hub_rows_unchanged` and `import_seam_schema_v80_refuses_translated_rows` passed; a v78 store is guarded before the credential rung, src/storage/db/migrations.rs:8).
- A v80 store opens and reads credentials: closed (`import_seam_schema_v80_credentials_open_and_read_after_migration`).
- Backup and restore of a v80 store: closed (`import_seam_schema_v80_restores_a_v79_backup` covers a v80 backup, verify and restore, a v79 backup migrating on restore, and a v79 backup with Hub rows refused with no destination created). It is the only evidence, and there is no encrypted-backup test.
- Hub id range and the two tables: closed (`import_seam_hub_id_range_bounds`, `import_seam_schema_v80_creates_both_tables`).
- Whole-suite breakage from the version bump: open, three fixture fixes needed.
  - `ct045_fresh_store`: change `RUNG` at src/auth/credential_migration/tests.rs:30 to the head.
  - `suffix_steps_run_once`: the literal 79 becomes `SCHEMA_VERSION`.
  - `ct045_status_routes`: use the pre-credential rung instead of `SCHEMA_VERSION - 1`.
- Guards without a negative test:
  - The in-transaction version re-check in `seam_schema_rung`.
  - The `InvalidStoredCount` conversion in the guard.
  - A version above `SCHEMA_VERSION` refused by `credential_format_schema`.
