# Brief INT-B7 - pre-integrate the owner sign-in stack (M02-T12 to M02-T16) on batch 6 and run each suite once

## Context
- Decisions: `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`, DEC-081, DEC-085, DEC-088, DEC-090 and DEC-093 only. Rule 1 (DEC-070): no TeslaMate source or migration file is read, copied or adapted, on disk or on the web.
- Your worktree starts at hub `main` (cf4b2e6, batch 6). One stack of five finished tasks ends at `task/M02-T16-owner-sign-in-wording` (481f912) and contains, in order: M02-T12 owner sign-in exchange (4e02f5b), M02-T13 car discovery (a06464b), M02-T14 Mac app reads the sign-in report (fd32e34), M02-T15 owner sign-in offered first (825b6d2), M02-T16 wording (481f912). The stack was cut from 194ab09, before batch 6. Reports: `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/<task>/result.md`; reviews and checks: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-<task>/result.md` and `CHK-<task>/result.md`.
- This is a pre-integration: nothing lands from it yet. One point of M02-T13 (CHK-M02-T13, finding 1) is with the owner; his answer adds either a docs-only commit or a further Rust task to the stack. Do not try to fix that point.
- Extra notes: One other Hub writer (M03-T10, the import seam in src/storage and src/import) is building in its own worktree and shares the one extra heavy slot: wait for it. The earlier integration (INT-B6) left its logs under /Users/owner/dev/source/teslatlas-service/hub/.plan/work/INT-B6/logs/ as a model for the wrappers.

## Task
1. Merge `task/M02-T16-owner-sign-in-wording` with a merge commit (never a rebase). Batch 6 touched `src/storage/db/**` and `src/import/source_db/**`; the stack touched `src/auth/**`, `src/collection/**`, `src/api/owner_api.rs`, `src/storage/db/maintenance.rs`, `src/application/main/**`, `docs/operations/collection-windows.md` and the Mac app. Resolve any conflict keeping both intents and list it.
2. `cargo check --locked --tests` on the merged tree. `python3 scripts/verify-repository-layout.py`, `python3 scripts/verify-provenance.py`, `python3 scripts/verify-name-policy.py --strict` and `python3 scripts/verify-own-code.py` must pass. No clippy run.
3. The one run of each suite for this batch (DEC-081), with `umask 022`, each under `run-job` with a new job folder under `/Volumes/4TB/dev/jobs/teslatlas-service/` (never inside a repository), waiting on `.done`: `cargo test --locked --lib -- --test-threads=3`; `cargo test --locked --bin teslatlas-hub -- --test-threads=3`; `cargo test --locked --test cli_admission`; `cargo test --locked --test delivery_restart -- --test-threads=3`; `scripts/test-macos-appkit.sh` (record the executed test count from the xcodebuild log or result bundle, and that `HubControllerTests`, `OnboardingWindowControllerTests` and `HubLocalizationTests` ran). If a suite fails, fix test-side causes and merge mistakes only and re-run only the failing tests; a product fault is reported, not patched. Counts on cf4b2e6: library 3376 passed, 0 failed, 114 ignored; binary 132 passed, 2 ignored; cli_admission 8; delivery_restart 8; AppKit 748 passed, 1 skipped on 194ab09.

## Constraints
- Product code changes are limited to the merge and its conflict resolutions. No other behaviour change. AppKit rules: no window activation, no test window in front, built-in screen only; never open the Tesla login window.
- Heavy slot for today (DEC-093): export `PLAN_LOCK_DIR=/Users/owner/dev/machine/state/plan/locks-tesatlas-extra` and `PLAN_HEAVY_SLOTS=1` before `hostload.sh run --strict --wait 3600` (one Tesatlas heavy run at a time; another task's verify may hold it, so wait). `HEAVY_BUILD_SLOT=hub`, `CARGO_BUILD_JOBS=3`, toolchain 1.98.1, nice 12 through the workspace's `scripts/dev/run-worktree.sh` with `retry-lock.sh` and `with-heavy-build-lock.sh` in front. A run that dies on a lock wait or timeout is rerun, not repaired; after any exit 124 check `pgrep -x cargo` (never `pgrep -fl`). Never delete or reuse a job folder. Leave no job running.
- No `git add -A`, no `--no-verify`, no rebase, no push. Commit after each merge and each fix with explicit pathspecs. Never print secrets or process environments. Write flags out in full in commands. UK English, no em dashes.
- Draft the RESULT block before the last long run and fill in the counts, so a timeout does not lose it. Two failed approaches on one failure: stop on it, record both, carry on.

## Done when
- The branch holds the merge, `git status` is clean, and the five suite results on the final commit are recorded with logs in `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/INT-B7/logs/`.
- Finish with the RESULT block and nothing after it (at most 40 lines): `## RESULT INT-B7`, `status: done | partial | blocked`, `summary:` (final commit id, the counts of each suite as passed, failed, ignored), `changes:`, `verification:`, `risks:` (up to 3), `questions_for_g: none`, then `### Findings` with every conflict and its resolution, every test changed and every product fault found.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT INT-B7

## RESULT INT-B7
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/INT-B7/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/INT-B7/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label INT-B7 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
