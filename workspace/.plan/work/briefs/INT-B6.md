# Brief {{TASK_ID}} - integrate batch 6 (import storage cost, importer single pass) and run each Rust suite once

## Context
- Decisions: `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`, DEC-081, DEC-092 and DEC-093 only. Rule 1 (DEC-070): no TeslaMate source or migration file is read, copied or adapted, on disk or on the web.
- Your worktree starts at hub `main` (194ab09). Two finished, reviewed branches, each with its report under `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/<task>/result.md` and its review under `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-<task>/result.md`:
  - `task/M03-T03-import-storage-cost` at d4931a6: each physical v3 pack is verified once at admission (`src/storage/db/**`). Review approved, no findings. Its verify (`cargo test --locked --lib storage`) never ran on d4931a6.
  - `task/M03-T09-importer-single-pass` at 1b5319c: stage rows and projection-state payloads encoded in one pass (`src/import/source_db/**`). Review approved with two non-blocking findings. Its verify (`cargo test --locked --lib source_db`) never ran.
- The Mac app is unchanged in this batch: no AppKit run.
- Extra notes: {{NOTES|none}}

## Task
1. Merge with merge commits (never a rebase): M03-T03, then M03-T09. The file sets do not overlap; resolve any conflict keeping both intents.
2. Close the two non-blocking findings of `.plan/work/REV-M03-T09/result.md` (details in `findings.md` beside it): add negative zero, exponent-form floats, infinity or NaN handling, a non-BMP string, `i64::MIN` and `u128` to the `Mixed` fixture so byte identity is pinned for them, and one doc line in `src/import/source_db/canonical_json.rs` naming the `source_db_canonical_json_*` tests as the guard for `preserve_order` staying off. If a new fixture field shows the single-pass bytes differ from the two-pass reference, that is a product fault: stop, do not paper over it, report it.
3. `cargo check --locked --tests` on the merged tree. `python3 scripts/verify-repository-layout.py`, `python3 scripts/verify-provenance.py`, `python3 scripts/verify-name-policy.py --strict` and `python3 scripts/verify-own-code.py` must pass. No clippy run in this batch.
4. The one run of each suite for this batch (DEC-081), with `umask 022`, each under `run-job` with a new job folder under `/Volumes/4TB/dev/jobs/teslatlas-service/` (never inside a repository), waiting on `.done`: `cargo test --locked --lib -- --test-threads=3`; `cargo test --locked --bin teslatlas-hub -- --test-threads=3`; `cargo test --locked --test cli_admission`; `cargo test --locked --test delivery_restart -- --test-threads=3`. If a suite fails, fix test-side causes and merge mistakes only and re-run only the failing tests; a product fault is reported, not patched. Earlier counts on 194ab09: library 3368 passed, 0 failed, 114 ignored; binary 132 passed, 2 ignored; cli_admission 8; delivery_restart 8.

## Constraints
- Product code changes are limited to the merges and step 2. No other behaviour change.
- Heavy slot for today (DEC-093): export `PLAN_LOCK_DIR=/Users/owner/dev/machine/state/plan/locks-tesatlas-extra` and `PLAN_HEAVY_SLOTS=1` before `hostload.sh run --strict --wait 3600` (one Tesatlas heavy run at a time; another task's verify may hold it, so wait). `HEAVY_BUILD_SLOT=hub`, `CARGO_BUILD_JOBS=3`, toolchain 1.98.1, nice 12 through the workspace's `scripts/dev/run-worktree.sh` with `retry-lock.sh` and `with-heavy-build-lock.sh` in front. A run that dies on a lock wait or timeout is rerun, not repaired; after any exit 124 check `pgrep -x cargo` (never `pgrep -fl`). Never delete or reuse a job folder. Leave no job running.
- No `git add -A`, no `--no-verify`, no rebase, no push. Commit after each merge and each fix with explicit pathspecs. Never print secrets or process environments. Write flags out in full in commands. UK English, no em dashes.
- Draft the RESULT block before the last long run and fill in the counts, so a timeout does not lose it. Two failed approaches on one failure: stop on it, record both, carry on.

## Done when
- The branch holds the two merges and step 2, `git status` is clean, and the four suite results on the final commit are recorded with logs in `{{WORK_DIR}}/logs/`.
- Finish with the RESULT block and nothing after it (at most 40 lines): `## RESULT {{TASK_ID}}`, `status: done | partial | blocked`, `summary:` (final commit id, the counts of each suite as passed, failed, ignored), `changes:`, `verification:`, `risks:` (up to 3), `questions_for_g: none`, then `### Findings` with every conflict and its resolution, every test changed and every product fault found.
