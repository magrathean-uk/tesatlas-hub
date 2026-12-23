## RESULT M03-T28b
status: partial
summary: Summary, Check now, automatic on/off, Protect, Attest, Undo, Retry and a job poll work over the owner channel, each returning a job receipt. Check now and Undo run as jobs, one per vehicle. The real-binary journey passes.
changes: `src/runtime/operator/{channel,authority,admission,cli,tests}.rs`, `src/application/main/dispatch.rs`, `tests/broken_drive_repair_journey.rs`
verification: `broken_drive_repair_control_` 11, journey 1, `runtime::operator` 42, `service_cli`, `handback`, clippy `--all-targets`, `check --all-targets` and the four gates all pass. The `broken_drive_repair_` filter passed earlier apart from the retry test, which I then rewrote and which now passes within the 11. I did not re-run the full filter afterwards.
risks:
- Served packs for repaired and undone drives are not shown through the channel. The seeding fixtures (`publish_physical_route`, `activate_drive_repairs`, `seed_imported`) are private to `src/import/source_db/importer/broken_drive_repair_apply_tests.rs`. They are at `setup()` around line 389 and `seed_imported` around line 238, and `tests/` cannot reach them. A pub(crate) seam or an in-crate journey next to them would close the gap.
- Receipts live in memory, keep the last 32, and are lost on restart; a lost receipt answers `repair_job_unknown`.
- The journey's Check now and Undo outcomes depend on the idle service. Check now may defer, and Undo fails with a named code because no cursor key exists.

questions_for_g: none

Notes are at `~/dev/source/teslatlas-service/.plan/work/M03-T28b/notes.md`. They cover the verbs, their authority checks and what T28c calls.
