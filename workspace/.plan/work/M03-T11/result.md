## RESULT M03-T11
status: done
summary: I fixed the three tests that still expected 79 as the newest schema version (3 failures out of 4 in the checker's full run). Read-only opens now accept a v79 store instead of failing with "unsupported hub schema version 79". v79 lacks only the two seam tables, which are empty and which no read-only path reads. A new test proves it, and the first writable open still migrates the store to 80. The doctor check still reports a v79 store as not at the current version until it is migrated. Commit 6d5ecdd. Evidence: .plan/work/M03-T11/evidence.md. The tests ran in the host slot M03-T13 released; load was 9.40 when they started.
changes: src/auth/credential_migration/tests.rs (RUNG = SCHEMA_VERSION), src/storage/db/tests/g24_m1_suffix.rs (79 -> SCHEMA_VERSION), src/runtime/diagnostics/g24_m2_diagnostics.rs (the test now writes MIN_STORE_VERSION 78), src/storage/db/store_opening.rs (read-only opens accept CREDENTIAL_FORMAT_SCHEMA_VERSION), src/storage/db/tests/import_seam_schema.rs (new test import_seam_schema_v80_read_only_opens_a_v79_store)
verification:
- Run through hostload, the build lock and run-worktree.sh (slot hub, 3 build jobs, Rust 1.98.1), as job M03-T11-repair, exit 0.
- `cargo check --locked --tests`: pass. Its only warning is a linker note about the size of the test binary.
- `cargo test --locked --lib -- --test-threads=3 ct045_fresh_store suffix_steps_run_once ct045_status_routes import_seam`: pass, 11 passed and 0 failed.
- Tests per acceptance line:
  - Old fixtures: ct045_fresh_store, suffix_steps_run_once, ct045_status_routes.
  - Hub id range: import_seam_hub_id_range_bounds.
  - The two tables: import_seam_schema_v80_creates_both_tables.
  - Refused store left unchanged: import_seam_schema_v80_refuses_pre_seam_hub_rows_unchanged and import_seam_schema_v80_refuses_translated_rows.
  - Credentials open and read: import_seam_schema_v80_credentials_open_and_read_after_migration.
  - Restartable migration: import_seam_schema_v80_reopen_is_idempotent.
  - Backup and restore: import_seam_schema_v80_restores_a_v79_backup.
  - Read-only v79 open: import_seam_schema_v80_read_only_opens_a_v79_store.
- The user_lifetime_lock test was not run (outside the diff, as briefed).
risks:
- A later task that reads the seam tables through a read-only path must handle a v79 store, where those tables do not exist yet.
- The read-only path has no test using open_immutable_read_only (the doctor's snapshot open). It goes through the same version check.
- I have not run the whole library suite on 6d5ecdd. The coordinator's per-batch run covers it.
questions_for_g: none
