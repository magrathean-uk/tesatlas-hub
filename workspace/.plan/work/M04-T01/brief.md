# Brief M04-T01 - Collector hardening, round 2: close the six review findings

## Context
- Repository `/Users/owner/dev/source/teslatlas-service/hub`, your worktree on `task/M04-T01-collector-hardening`, branched from `main`. Criteria: the block "### M04-T01" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M04-collection.md` (its acceptance lines, `verify:` and `files:`), and the milestone's Definition of Done.
- Process: DEC-070 and DEC-071 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`. Rule 1: no TeslaMate source code is copied, translated or adapted, and you never open TeslaMate's source or fetch external code; its documented behaviour, database schema and public interfaces are fair inputs. All code is our own.
- Builds (DEC-081, bulk testing): develop with `cargo check --locked`; run the block's own verify filter once, at the end, and nothing wider. No full `cargo test --lib`, no clippy, no repeat runs and no extra regression filters: the coordinator runs one full suite per integrated batch. Cargo runs under the build lock (`/Users/owner/dev/source/teslatlas-service/scripts/dev/with-heavy-build-lock.sh`, slot `hub` once M01-T14 lands), nice 12, `CARGO_BUILD_JOBS=3`, at most 3 test threads, `RUSTUP_TOOLCHAIN=1.98.1`. On exit 75 wait and retry. If the sandbox blocks cargo, report partial with the exact commands for the coordinator.
- Notes: Round 2 on your branch at 8e15c1c. Fix the six blocking findings in /Users/owner/dev/source/teslatlas-service/.plan/work/REV-M04-T01/result.md exactly as each 'Required fix' says: (1) the egress gate is asked before any startup branch, the cadence-configuration wait included, so no lease, wait-state write or cursor key happens with the window closed; (2) window authority is held for the whole run and re-checked before each mutation, heartbeat renewals included, and background work stops when it ends (only explicitly authorised shutdown operations remain); (3) inventory and identity mutations happen inside the tick's transaction, on the first list after a restart and for a renamed car too; (4) a tick commits once even when one vehicle answers late (reconcile the commit-age mechanism with one transaction per tick); (5) an ordinary retry with unchanged credentials and configuration does not lift Owner API refused and sends nothing; only a fresh sign-in or a configuration change does; (6) a restart keeps the unchanged persisted scheduler state, and the first poll with no new observation makes no durable write (the test must assert that, not allow it). Each finding gets a test that plays the reviewer's scenario and fails without the fix; name the six in the RESULT. Stay inside the block's files; if a fix needs src/auth/credentials.rs (finding 5) or another file outside them, make the smallest change and list it. Commit after each finding. Bulk testing (DEC-081): cargo check --locked --tests while working; collector_resilience, owner_api_refused and the existing collection::collector::tests filter once at the end, umask 022, under run-job with a new job folder on the 4TB outside any repository; no full suite, no clippy. Use HEAVY_BUILD_SLOT=hub; on exit 75 wait and retry; leave no job running. End with the RESULT block as the very last thing in your final message.

## Task
- Do exactly what the block says, within its `files:` list. Nothing else.

## Constraints
- Only the block's files. Never print secrets; no TeslaMate token is ever imported, stored, used or refreshed; no vehicle commands; no VPS access. UK English, no em dashes.

## Done when
- The block's verify command passes (or, if the sandbox blocks it, the RESULT gives the exact commands), and the RESULT lists the tests per acceptance line.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M04-T01

## RESULT M04-T01
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M04-T01/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
