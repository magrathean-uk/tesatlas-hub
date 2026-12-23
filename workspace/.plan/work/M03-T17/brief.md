# Brief M03-T17 - Charges and charge samples through the seam (repair of the stack after the whole-library run)

## Context
- Repository `/Users/owner/dev/source/teslatlas-service/hub`, your worktree on `task/M03-T17-seam-charges`, branched from `task/M03-T16-seam-plan-before-packs`. Criteria: the block "### M03-T17" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M03-import.md` (its acceptance lines, `verify:` and `files:`), and the milestone's Definition of Done.
- Process: DEC-070 and DEC-071 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`. Rule 1: no TeslaMate source code is copied, translated or adapted, and you never open TeslaMate's source or fetch external code; its documented behaviour, database schema and public interfaces are fair inputs. All code is our own.
- Builds (DEC-081, bulk testing): develop with `cargo check --locked`; run the block's own verify filter once, at the end, and nothing wider. No full `cargo test --lib`, no clippy, no repeat runs and no extra regression filters: the coordinator runs one full suite per integrated batch. Cargo runs under the build lock (`/Users/owner/dev/source/teslatlas-service/scripts/dev/with-heavy-build-lock.sh`, slot `hub` once M01-T14 lands), nice 12, `CARGO_BUILD_JOBS=3`, at most 3 test threads, `RUSTUP_TOOLCHAIN=1.98.1`. On exit 75 wait and retry. If the sandbox blocks cargo, report partial with the exact commands for the coordinator.
- Notes: Continue on your branch at 22fd1ea, the tip of the seam stack (M03-T11 to M03-T17); do not rework the seam. The first whole-library run on it failed 55 tests: /Users/owner/dev/source/teslatlas-service/.plan/work/CHK-M03-SEAM/result.md and evidence.md beside it (3388 passed, 55 failed, 114 ignored), in three groups: 51 from the Hub id base (M03-T12), 1 from a changed query parameter count (M03-T12), 3 from a new refusal on the collector's own publication path (M03-T15). For this round your files list is the whole seam stack's files plus the failing tests' files. Decide each group from the code, not from the count: a test that only encodes pre-seam ids or behaviour is updated to the designed behaviour (design: /Users/owner/dev/source/teslatlas-service/.plan/work/M03-SEAM-R3/design.md) without weakening what it protects; but if a group shows a product fault, fix the product. Look hardest at the three collector publication refusals: the Hub's own collection must never be refused by the seam guard in normal operation, so prove whether those tests found a real fault in M03-T15 and fix it with a test if so. The parameter count failure: find the real query and fix it. One commit per group with explicit pathspecs; say in the RESULT, per group, test-only or product fix and why. Run the failing tests by name or filter as focused runs, group by group, then cargo check --locked --tests; the coordinator runs the whole suite again afterwards. Own code only (DEC-070). HEAVY_BUILD_SLOT=hub; umask 022. Host rule today (owner's order, DEC-102). Two kinds of heavy run. (1) A focused run: your own named tests, expected to take under about ten minutes. It uses the Tesatlas extra slot: export PLAN_LOCK_DIR=/Users/owner/dev/machine/state/plan/locks-tesatlas-extra and PLAN_HEAVY_SLOTS=1, check ~/.agents/skills/plan/scripts/hostload.sh status first and start only if the load shown is 12 or less (otherwise wait a minute and look again, at most 25 minutes, then return with the run marked deferred), then hostload.sh run --strict --wait 1800. If a focused run fails because of load or a timeout, rerun it once; never repair such a failure. (2) Anything larger (a whole suite, a whole test target, an AppKit or UI suite beyond a few named tests): do not run it; say in the RESULT what should be run and the coordinator arranges it. Always: under run-job with the job folder under /Volumes/4TB/dev/jobs/teslatlas-service/ (never inside a repository). Bulk testing (DEC-081): build or cargo check --locked --tests while working, your focused run once, no full suite, no clippy. Commit with explicit pathspecs as each part lands; never amend; no push. Write flags out in full in commands. Load rule for everything you compile or test (owner's order, until another project's lab finishes): before any build, cargo check, typecheck of the whole module or test run, look at hostload.sh status and start only when the load shown is 12 or less, waiting a minute at a time otherwise; build with at most four parallel jobs (CARGO_BUILD_JOBS=3 for cargo, xcodebuild -jobs 4) and at most four test threads.

## Task
- Do exactly what the block says, within its `files:` list. Nothing else.

## Constraints
- Only the block's files. Never print secrets; no TeslaMate token is ever imported, stored, used or refreshed; no vehicle commands; no VPS access. UK English, no em dashes.

## Done when
- The block's verify command passes (or, if the sandbox blocks it, the RESULT gives the exact commands), and the RESULT lists the tests per acceptance line.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M03-T17

## RESULT M03-T17
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M03-T17/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M03-T17/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label M03-T17 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
