# Brief M06-T11 - Authenticate every published generation before reporting success, and close the admission and staging gaps

## Context
- Repository `/Users/owner/dev/source/teslatlas-service/hub`, your worktree on `task/M06-T11-authenticate-published-generation`, branched from `task/M06-T10-no-member-cap`. Criteria: the block "### M06-T11" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M06-backups.md` (its acceptance lines, `verify:` and `files:`), and the milestone's Definition of Done.
- Process: DEC-070 and DEC-071 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`. Rule 1: no TeslaMate source code is copied, translated or adapted, and you never open TeslaMate's source or fetch external code; its documented behaviour, database schema and public interfaces are fair inputs. All code is our own.
- Builds (DEC-081, bulk testing): develop with `cargo check --locked`; run the block's own verify filter once, at the end, and nothing wider. No full `cargo test --lib`, no clippy, no repeat runs and no extra regression filters: the coordinator runs one full suite per integrated batch. Cargo runs under the build lock (`/Users/owner/dev/source/teslatlas-service/scripts/dev/with-heavy-build-lock.sh`, slot `hub` once M01-T14 lands), nice 12, `CARGO_BUILD_JOBS=3`, at most 3 test threads, `RUSTUP_TOOLCHAIN=1.98.1`. On exit 75 wait and retry. If the sandbox blocks cargo, report partial with the exact commands for the coordinator.
- Notes: Your base is the backup fix stack at 1e08acf (M06-T08 shipped commands, M06-T09 restore re-keys, M06-T10 the v5 bundle with no member cap; read their result.md files under /Users/owner/dev/source/teslatlas-service/hub/.plan/work/). Read findings 7, 1 and 4 of /Users/owner/dev/source/teslatlas-service/.plan/work/REV-M06-T06/result.md (paths and lines; the code has moved since, so locate each by name) and the frozen Backups row of 8 October 2026 in /Users/owner/dev/source/teslatlas-service/.plan/archive/MASTER_PLAN.md ('Network and removable destinations rely on the authenticated encryption, not on POSIX ownership checks'). Confirm or refute each finding with a failing test first; a refuted finding is reported with evidence, not fixed. Order: 7 (success and the schedule's last good generation only after the complete published file is authenticated and its written-object identity established, on every destination; an invalid publication is its own error), then 1 (ACL inspection bound to the held object; an ancestor-swap test), then 4 (a restore that fails authentication leaves no plaintext staging behind, including after an interruption, cleaned at the next start; with the v5 streaming restore say exactly when plaintext first touches disk and what guarantees nothing unauthenticated is adopted). Do not change the bundle format, the password handling or the restore's key handling. Tests use temp directories only. Own code only (DEC-070). HEAVY_BUILD_SLOT=hub; umask 022. Host rule today (owner's order, DEC-102). Two kinds of heavy run. (1) A focused run: your own named tests, expected to take under about ten minutes. It uses the Tesatlas extra slot: export PLAN_LOCK_DIR=/Users/owner/dev/machine/state/plan/locks-tesatlas-extra and PLAN_HEAVY_SLOTS=1, check ~/.agents/skills/plan/scripts/hostload.sh status first and start only if the load shown is 12 or less (otherwise wait a minute and look again, at most 25 minutes, then return with the run marked deferred), then hostload.sh run --strict --wait 1800. If a focused run fails because of load or a timeout, rerun it once; never repair such a failure. (2) Anything larger (a whole suite, a whole test target, an AppKit or UI suite beyond a few named tests): do not run it; say in the RESULT what should be run and the coordinator arranges it. Always: under run-job with the job folder under /Volumes/4TB/dev/jobs/teslatlas-service/ (never inside a repository). Bulk testing (DEC-081): build or cargo check --locked --tests while working, your focused run once, no full suite, no clippy. Commit with explicit pathspecs as each part lands; never amend; no push. Write flags out in full in commands.

## Task
- Do exactly what the block says, within its `files:` list. Nothing else.

## Constraints
- Only the block's files. Never print secrets; no TeslaMate token is ever imported, stored, used or refreshed; no vehicle commands; no VPS access. UK English, no em dashes.

## Done when
- The block's verify command passes (or, if the sandbox blocks it, the RESULT gives the exact commands), and the RESULT lists the tests per acceptance line.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M06-T11

## RESULT M06-T11
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M06-T11/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M06-T11/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label M06-T11 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
