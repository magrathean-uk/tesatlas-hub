# Brief M03-T05 - Make later imports incremental; refuse base replacement after a window (repair after CHK-SEAM4)

## Context
- Repository `/Users/owner/dev/source/teslatlas-service/hub`, your worktree on `task/M03-T05-incremental-import`, branched from `task/M03-T17-seam-charges`. Criteria: the block "### M03-T05" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M03-import.md` (its acceptance lines, `verify:` and `files:`), and the milestone's Definition of Done.
- Process: DEC-070 and DEC-071 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`. Rule 1: no TeslaMate source code is copied, translated or adapted, and you never open TeslaMate's source or fetch external code; its documented behaviour, database schema and public interfaces are fair inputs. All code is our own.
- Builds (DEC-081, bulk testing): develop with `cargo check --locked`; run the block's own verify filter once, at the end, and nothing wider. No full `cargo test --lib`, no clippy, no repeat runs and no extra regression filters: the coordinator runs one full suite per integrated batch. Cargo runs under the build lock (`/Users/owner/dev/source/teslatlas-service/scripts/dev/with-heavy-build-lock.sh`, slot `hub` once M01-T14 lands), nice 12, `CARGO_BUILD_JOBS=3`, at most 3 test threads, `RUSTUP_TOOLCHAIN=1.98.1`. On exit 75 wait and retry. If the sandbox blocks cargo, report partial with the exact commands for the coordinator.
- Notes: Repair round on your branch task/M03-T05-incremental-import at 13add19 (whole library suite clean there: 3448 passed, 0 failed). A read of the diff found gaps: /Users/owner/dev/source/teslatlas-service/.plan/work/CHK-SEAM4/result.md and evidence.md beside it (evidence, confirm each against the code first). Close them:
(1) Backstop refusal. If the Hub collects for the vehicle between the dry run and the real plan, ImportBaseReplacementRefused fires after the seam is committed and its mutations are published, while its message says nothing was changed. Preferred fix: make the decision and the apply one step, so the refusal can only happen before anything changes (hold the same gate or transaction across the pre-check and the plan, or re-check inside the transaction that applies the seam and roll it back). Only if that is not possible without touching the frozen profile or the plan and id range: keep the backstop, make its error say truthfully what was applied and that the store is consistent, and prove the store, packs and head are consistent after it. Either way add a test that reaches this interleaving (prefix import_seam_base_replacement_backstop).
(2) A vehicle with no seam history at the pre-check skips the dry run, so its own seam can write history and then be refused afterwards. Apply the same rule as (1) to it, with a test.
(3) The incremental and refusal tests go through the helper import_successor, not the production entry point; the importer's refusal arm (keep_chunks, discard_unpublished_chunks, run-guard abort) is not exercised. Add one test that drives that arm through the highest production function reachable without a Postgres source, or say exactly why none is reachable and what the integration suite must cover.
src/import/source_db/importer.rs is near the 3000-line layout limit: put new code in the existing seam_ahead module. Verify once: cargo check --locked --tests, then cargo test --locked --lib import_seam, import_incremental and rebuild_incremental; then the three verify-*.py gates. Update the design addendum if the rule's wording changes. Host rule today (owner's order, DEC-102). Two kinds of heavy run. (1) A focused run: your own named tests, expected to take under about ten minutes. It uses the Tesatlas extra slot: export PLAN_LOCK_DIR=/Users/owner/dev/machine/state/plan/locks-tesatlas-extra and PLAN_HEAVY_SLOTS=1, check ~/.agents/skills/plan/scripts/hostload.sh status first and start only if the load shown is 12 or less (otherwise wait a minute and look again, at most 25 minutes, then return with the run marked deferred), then hostload.sh run --strict --wait 1800. If a focused run fails because of load or a timeout, rerun it once; never repair such a failure. (2) Anything larger (a whole suite, a whole test target, an AppKit or UI suite beyond a few named tests): do not run it; say in the RESULT what should be run and the coordinator arranges it. Always: under run-job with the job folder under /Volumes/4TB/dev/jobs/teslatlas-service/ (never inside a repository). Bulk testing (DEC-081): build or cargo check --locked --tests while working, your focused run once, no full suite, no clippy. Commit with explicit pathspecs as each part lands; never amend; no push. Write flags out in full in commands. Load rule for everything you compile or test (owner's order, until another project's lab finishes): before any build, cargo check, typecheck of the whole module or test run, look at hostload.sh status and start only when the load shown is 12 or less, waiting a minute at a time otherwise; build with at most four parallel jobs (CARGO_BUILD_JOBS=3 for cargo, xcodebuild -jobs 4) and at most four test threads. UI tests run on at most two simulators (xcodebuild -parallel-testing-worker-count 2, or parallel testing off).

## Task
- Do exactly what the block says, within its `files:` list. Nothing else.

## Constraints
- Only the block's files. Never print secrets; no TeslaMate token is ever imported, stored, used or refreshed; no vehicle commands; no VPS access. UK English, no em dashes.

## Done when
- The block's verify command passes (or, if the sandbox blocks it, the RESULT gives the exact commands), and the RESULT lists the tests per acceptance line.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M03-T05

## RESULT M03-T05
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M03-T05/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M03-T05/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label M03-T05 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
