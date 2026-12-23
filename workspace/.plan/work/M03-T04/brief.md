# Brief M03-T04 - Hand history between import and own collection

## Context
- Repository `/Users/owner/dev/source/teslatlas-service/hub`, your worktree on `task/M03-T04-import-seam`, branched from `task/M03-T09-importer-single-pass`. Criteria: the block "### M03-T04" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M03-import.md` (its acceptance lines, `verify:` and `files:`), and the milestone's Definition of Done.
- Process: DEC-070 and DEC-071 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`. Rule 1: no TeslaMate source code is copied, translated or adapted, and you never open TeslaMate's source or fetch external code; its documented behaviour, database schema and public interfaces are fair inputs. All code is our own.
- Builds (DEC-081, bulk testing): develop with `cargo check --locked`; run the block's own verify filter once, at the end, and nothing wider. No full `cargo test --lib`, no clippy, no repeat runs and no extra regression filters: the coordinator runs one full suite per integrated batch. Cargo runs under the build lock (`/Users/owner/dev/source/teslatlas-service/scripts/dev/with-heavy-build-lock.sh`, slot `hub` once M01-T14 lands), nice 12, `CARGO_BUILD_JOBS=3`, at most 3 test threads, `RUSTUP_TOOLCHAIN=1.98.1`. On exit 75 wait and retry. If the sandbox blocks cargo, report partial with the exact commands for the coordinator.
- Notes: Your base is the M03-T09 branch at 1b5319c (single-pass stage encoding in src/import/source_db, under review): build on it, do not rework it, and stay out of src/import/source_db/canonical_json* and the stage encoder unless the seam needs it. M02-T03 (code-enforced collection windows) is on main. The accepted source set is TeslaMate 4.4.0 only (DEC-087). Own code only (DEC-070): no TeslaMate source is opened. First find how a cutoff can be recorded with the least new state and write that design in five lines in your notes before coding; if the seam cannot be met inside the files list, return partial naming the exact paths and why rather than widening it. Tests use fixtures and loopback only: no Tesla traffic, no collection window opened for real, and the source PostgreSQL copy on 127.0.0.1:<port> is not needed. Bulk testing (DEC-081): cargo check --locked --tests while working, the task verify once, no full suite, no clippy. Heavy slot for today (DEC-093): export PLAN_LOCK_DIR=/Users/owner/dev/machine/state/plan/locks-tesatlas-extra and PLAN_HEAVY_SLOTS=1 before hostload.sh run --strict --wait 1800 (one Tesatlas heavy run at a time; a check of another branch may hold it, so wait); HEAVY_BUILD_SLOT=hub; umask 022; a verify that dies on a lock wait or timeout is rerun once, then reported as deferred, never repaired. Long runs under run-job with the job folder under /Volumes/4TB/dev/jobs/teslatlas-service/. Commit with explicit pathspecs as each part lands. Write flags out in full in commands.

## Task
- Do exactly what the block says, within its `files:` list. Nothing else.

## Constraints
- Only the block's files. Never print secrets; no TeslaMate token is ever imported, stored, used or refreshed; no vehicle commands; no VPS access. UK English, no em dashes.

## Done when
- The block's verify command passes (or, if the sandbox blocks it, the RESULT gives the exact commands), and the RESULT lists the tests per acceptance line.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M03-T04

## RESULT M03-T04
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M03-T04/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M03-T04/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label M03-T04 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
