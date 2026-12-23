## RESULT INT-B6
status: done
summary: Final commit is cf4b2e6 on task/INT-B6-batch6-integration. It holds merges 7106d4f (M03-T03) and a90d57f (M03-T09), then the step 2 fix in cf4b2e6.
All four suites passed on cf4b2e6 (passed, failed, ignored): library 3376, 0, 114; binary 132, 0, 2; cli_admission 8, 0, 0; delivery_restart 8, 0, 0.
Against 194ab09, the library suite has 8 more passing tests, all from the merged branches and the new fixture. The other suites are unchanged.
changes: src/import/source_db/canonical_json.rs (one doc line); src/import/source_db/canonical_json/tests.rs (new `Mixed` fixture fields, plus an out-of-range u128 check). The merges bring in src/storage/db/** (M03-T03) and src/import/source_db/** (M03-T09).
verification: `cargo check --locked --tests` pass (logs/check.log). verify-repository-layout, verify-provenance, verify-name-policy --strict and verify-own-code pass on cf4b2e6 (logs/gates.log). `cargo test --locked --lib -- --test-threads=3` pass; `--bin teslatlas-hub -- --test-threads=3` pass; `--test cli_admission` pass; `--test delivery_restart -- --test-threads=3` pass. Each suite ran once on cf4b2e6 with umask 022, in its own run-job folder under /Volumes/4TB/dev/jobs/teslatlas-service/INT-B6-*. All ran inside hostload --strict --wait 3600 on the Tesatlas extra slot (DEC-093), behind retry-lock.sh, with-heavy-build-lock.sh and run-worktree.sh. Logs, job folders and commit ids are in .plan/work/INT-B6/logs/. No jobs are left running and `git status` is clean.
risks: cargo check ran at HEAD a90d57f with the step 2 edits uncommitted. The tree was byte-identical to cf4b2e6, which was committed right after, and the library suite then compiled and passed on cf4b2e6.
questions_for_g: none
### Findings
- Conflicts: none. Both merges were clean and no files overlapped.
- Tests changed in src/import/source_db/canonical_json/tests.rs:
  - `Mixed` gains these fields: negative_zero (-0.0), exponent_small (1e-7), exponent_large (1e300), min_positive (f64::MIN_POSITIVE), infinity, negative_infinity, non_bmp ("\u{1F600} \u{10FFFF}"), i64_min (i64::MIN) and wide (u128::from(u64::MAX)).
  - All five `source_db_canonical_json_*` tests pass, so the single-pass bytes equal the two-pass reference for every new field.
  - Without arbitrary_precision, serde_json accepts a u128 only within the u64 range. The fallback test therefore adds a struct holding u128::MAX: the single pass returns None and `to_value` fails on the two-pass path.
- Doc: src/import/source_db/canonical_json.rs now names the `source_db_canonical_json_*` tests as the guard that `preserve_order` stays off. Both REV-M03-T09 findings are closed.
- Product faults: none found.
