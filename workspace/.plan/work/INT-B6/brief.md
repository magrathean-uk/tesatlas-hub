# Brief INT-B6 - integrate batch 6 (import storage cost, importer single pass) and run each Rust suite once

## Context
- Decisions: `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`, DEC-081, DEC-092 and DEC-093 only. Rule 1 (DEC-070): no TeslaMate source or migration file is read, copied or adapted, on disk or on the web.
- Your worktree starts at hub `main` (194ab09). Two finished, reviewed branches, each with its report under `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/<task>/result.md` and its review under `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-<task>/result.md`:
  - `task/M03-T03-import-storage-cost` at d4931a6: each physical v3 pack is verified once at admission (`src/storage/db/**`). Review approved, no findings. Its verify (`cargo test --locked --lib storage`) never ran on d4931a6.
  - `task/M03-T09-importer-single-pass` at 1b5319c: stage rows and projection-state payloads encoded in one pass (`src/import/source_db/**`). Review approved with two non-blocking findings. Its verify (`cargo test --locked --lib source_db`) never ran.
- The Mac app is unchanged in this batch: no AppKit run.
- Extra notes: An executing check of another branch (CHK-M02-T14, an AppKit run) shares the one extra slot and may hold it first: wait for it. One other Hub writer (M03-T04) is building in its own worktree. Seed your worktree's target directory the way the workspace's scripts/dev/run-worktree.sh does; do not copy another task's target folder.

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
- The branch holds the two merges and step 2, `git status` is clean, and the four suite results on the final commit are recorded with logs in `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/INT-B6/logs/`.
- Finish with the RESULT block and nothing after it (at most 40 lines): `## RESULT INT-B6`, `status: done | partial | blocked`, `summary:` (final commit id, the counts of each suite as passed, failed, ignored), `changes:`, `verification:`, `risks:` (up to 3), `questions_for_g: none`, then `### Findings` with every conflict and its resolution, every test changed and every product fault found.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT INT-B6

## RESULT INT-B6
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/INT-B6/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/INT-B6/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label INT-B6 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
