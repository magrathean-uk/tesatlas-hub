# Brief M03-T11 - Schema v80: hub id range, seam links, collection coverage (repair round)

## Context
- Repository `/Users/owner/dev/source/teslatlas-service/hub`, your worktree on `task/M03-T11-schema-v80-seam`, branched from `task/INT-B7-sign-in-integration`. Criteria: the block "### M03-T11" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M03-import.md` (its acceptance lines, `verify:` and `files:`), and the milestone's Definition of Done.
- Process: DEC-070 and DEC-071 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`. Rule 1: no TeslaMate source code is copied, translated or adapted, and you never open TeslaMate's source or fetch external code; its documented behaviour, database schema and public interfaces are fair inputs. All code is our own.
- Builds (DEC-081, bulk testing): develop with `cargo check --locked`; run the block's own verify filter once, at the end, and nothing wider. No full `cargo test --lib`, no clippy, no repeat runs and no extra regression filters: the coordinator runs one full suite per integrated batch. Cargo runs under the build lock (`/Users/owner/dev/source/teslatlas-service/scripts/dev/with-heavy-build-lock.sh`, slot `hub` once M01-T14 lands), nice 12, `CARGO_BUILD_JOBS=3`, at most 3 test threads, `RUSTUP_TOOLCHAIN=1.98.1`. On exit 75 wait and retry. If the sandbox blocks cargo, report partial with the exact commands for the coordinator.
- Notes: The one repair round: continue on your branch at c5d2717, do not restart. An executing check ran the whole library suite on it: /Users/owner/dev/source/teslatlas-service/.plan/work/CHK-M03-T11/result.md and evidence.md (3395 passed, 4 failed, 114 ignored). Fix the three fixture failures it names exactly as it says (ct045_fresh_store: the RUNG constant in src/auth/credential_migration/tests.rs follows the head; suffix_steps_run_once in src/storage/db/tests/g24_m1_suffix.rs: the literal 79 becomes SCHEMA_VERSION; ct045_status_routes in src/runtime/diagnostics/g24_m2_diagnostics.rs: its fixture uses the pre-credential rung, version 78); these three test files are added to your files list for this round. The fourth failure (a user_lifetime_lock test) is outside your diff and looks flaky: do not touch it, but say what you see if it fails for you. Then settle your own risk 3 with a test: src/storage/db/store_opening.rs read-only opens accept only versions 80 and 78, so status lanes refuse a v79 store until a writable open migrates it; decide from the code whether a v79 store can be met read-only in practice (hub main is at 79 today, so yes after an update before the first writable open) and make the read-only path either open it or refuse it with a clear, stable message, never a confusing error; src/storage/db/store_opening.rs is added to your files list for that. You run your own tests this round: the three named tests, the seven import_seam tests and the new one, by name. Host rule today: heavy runs use the two default host slots only (do NOT set PLAN_LOCK_DIR or PLAN_HEAVY_SLOTS); before starting, run ~/.agents/skills/plan/scripts/hostload.sh status and start only while one slot is held by label M03-T13 and the load shown is at or below 12; otherwise wait a minute and look again, for at most 12 minutes, then return with the tests marked deferred. HEAVY_BUILD_SLOT=hub; umask 022; under run-job with the job folder under /Volumes/4TB/dev/jobs/teslatlas-service/. Hard stop: end before 15:48 GMT today (machine maintenance at 16:00): check date -u, commit with explicit pathspecs, never amend, return partial rather than overrun. Write flags out in full in commands.

## Task
- Do exactly what the block says, within its `files:` list. Nothing else.

## Constraints
- Only the block's files. Never print secrets; no TeslaMate token is ever imported, stored, used or refreshed; no vehicle commands; no VPS access. UK English, no em dashes.

## Done when
- The block's verify command passes (or, if the sandbox blocks it, the RESULT gives the exact commands), and the RESULT lists the tests per acceptance line.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M03-T11

## RESULT M03-T11
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M03-T11/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M03-T11/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label M03-T11 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
