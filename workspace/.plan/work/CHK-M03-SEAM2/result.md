## RESULT CHK-M03-SEAM2
status: done
summary: The whole-library suite on 871d4ae failed: 3394 passed, 50 failed, 114 ignored. All 55 earlier failures are closed, but 50 new failures appear in `collection::collector::tests`. Every one fails at start-up with `ResidentControlSocket`, or waits on that start-up (e.g. "readiness dropped"). The cause is very probably my job-folder name, not a product fault. That folder is one character longer than last time (70 against 69 characters), which puts the Unix socket path at 104 characters against the macOS limit of 103. I checked this with a bind probe (103 binds, 104 fails with "path too long"), but did not rerun any failing test, so it is inferred and not proven.
check: fail
checked: 871d4ae382876967db567314816a41e2aa0762c2
Verify: `cargo test --locked --lib -- --test-threads=3` exited 101 with 3394 passed, 50 failed, 114 ignored.
Open: the 50 failing tests (listed in `.plan/work/CHK-M03-SEAM2/failing.txt`) are all in `collection::collector::tests`, none in the earlier A, B or C groups. A rerun of the suite, or of `collection::collector` only, with a job-folder name of 69 characters or fewer should settle it.
The five T17 charge tests (`import_seam_pack_tests::charges::*`) and `import_seam_the_collectors_own_publication_is_not_refused` all passed.
Name policy: `python3 scripts/verify-name-policy.py --strict` exited 1 with 1 uncovered item, `src/storage/db/tests/import_seam_hub_ids.rs` line 256. M03-T12 added it in c85da18, not T17.
Repair review, product fix: every source-import path still refuses. Only `finalize_import_snapshot_with_binding` skips the guard, and its only production callers are `src/collection/collector/projection.rs:1048` and `src/storage/db/geofences_and_terrain.rs:1045`. The source importer (`src/import/source_db/importer.rs:2108`) stays guarded.
Repair review, test updates: no assertion was removed or loosened beyond id values. The cursor tests now assert `HUB_ID_BASE` instead of watermark plus one, still as strict equality.
changes: none (wrote only under `.plan/work/CHK-M03-SEAM2/`: `evidence.md`, `failing.txt`, `progress.md`)
verification:
- `git rev-parse HEAD` and `git status --porcelain` on the M03-T17 worktree: 871d4ae, clean, pass.
- `hostload.sh status`: load 4.83, slot 1 held by M03-T13, slot 2 free, pass.
- `hostload.sh run --strict --wait 120` behind `run-job --timeout 3600` (job folder `/Volumes/4TB/dev/jobs/teslatlas-service/CHK-M03-SEAM2-20261112T192838Z`): exit 101, fail (50 failures).
- `python3 scripts/verify-name-policy.py --strict`: exit 1, 1 uncovered, as the author reported.
risks:
- The 50 failures could hide a real product defect if the socket-path explanation is wrong; this is inferred from arithmetic and a probe, not from a rerun.
- `finalize_import_snapshot_with_binding` is `pub` and a doc comment is the only thing keeping importers off it. A future importer calling it would skip the seam guard silently.
- The "still refuses" half of the new regression test calls `store.refuse_unplanned_import_seam` directly, not `finalize_source_db_import_snapshot`. Flipping the `SourceImport` branch would fail no test.
questions_for_g: none
### Findings
- No review findings exist: `.plan/work/REV-M03-T17/result.md` is absent, so steps 2 and 4 do not apply.
- Previous 55 failures (A: 51 Hub-id tests, B: `b3_c9_q::c9_st42_query_plans`, C: 3 collector publication tests): closed, none appear in this run's failing list.
- Product fix in `src/storage/db/import_finalization.rs`: closed. Source imports still refuse; the added branch has no direct negative test (see risks).
- The 50 `collection::collector::tests` failures: open until rerun with a shorter job-folder name. `check: fail`.
