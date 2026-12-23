# Brief M02-T13 - Discover and configure the cars with the Hub's own login inside the window (round 2)

## Context
- Repository `/Users/owner/dev/source/teslatlas-service/hub`, your worktree on `task/M02-T13-owner-car-discovery`, branched from `task/M02-T12-owner-sign-in-exchange`. Criteria: the block "### M02-T13" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M02-token-guard.md` (its acceptance lines, `verify:` and `files:`), and the milestone's Definition of Done.
- Process: DEC-070 and DEC-071 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`. Rule 1: no TeslaMate source code is copied, translated or adapted, and you never open TeslaMate's source or fetch external code; its documented behaviour, database schema and public interfaces are fair inputs. All code is our own.
- Builds (DEC-081, bulk testing): develop with `cargo check --locked`; run the block's own verify filter once, at the end, and nothing wider. No full `cargo test --lib`, no clippy, no repeat runs and no extra regression filters: the coordinator runs one full suite per integrated batch. Cargo runs under the build lock (`/Users/owner/dev/source/teslatlas-service/scripts/dev/with-heavy-build-lock.sh`, slot `hub` once M01-T14 lands), nice 12, `CARGO_BUILD_JOBS=3`, at most 3 test threads, `RUSTUP_TOOLCHAIN=1.98.1`. On exit 75 wait and retry. If the sandbox blocks cargo, report partial with the exact commands for the coordinator.
- Notes: Round 2 on your branch at 7c80898; your round 1 notes are in /Users/owner/dev/source/teslatlas-service/.plan/work/M02-T13/evidence.md and job-1/output.md. A first start of this round was cut off after five minutes by a chat restart with nothing committed; check git status in your worktree first and keep anything useful. Fix the four blocking findings in /Users/owner/dev/source/teslatlas-service/.plan/work/REV-M02-T13/result.md exactly as each Required fix says. (1) is open for the second time (it was finding 4 of REV-M02-T12), so treat the design rule as fixed: a window closes and hands the host claim back within the existing 60-second grace, whatever a sign-in is doing. Persistence under the exchange permit must be deadline-aware and cancellable with a committed-or-refused outcome and no write after handback; restore the bounded close in the supervisor (no unbounded wait for permits) and make late writers refuse by rechecking authority before every mutation. Test a stall after the final permit check, at binding, key publication, commit and durability barrier, and show closure within the grace and no late write. (2) Discovery holds window authority through its local configuration, every wait (the publication gate included) is bounded and cut by closure, authority is rechecked before each mutation, custody is released and the collector can restart; test publication-gate contention across expiry with no configuration write afterwards. (3) The selected configuration commits atomically and the existing configuration survives a failure; publication after a committed configuration is explicit pending aftercare; inject a failure after the first car and after settings persistence, for --vehicle-id and --all-vehicles. (4) Validate the whole inventory for conflicting EID, stream-id and VIN mappings before any mutation and refuse with discovery_answer_invalid; test explicit and all-car selection on a fresh Hub. Each finding gets a test that plays the reviewer's scenario and fails without the fix; name them in the RESULT with the commit of each fix. You may touch the files those fixes need in src/collection/window/**, src/collection/collector/** (authentication.rs, projection.rs, fleet_setup.rs), src/api/owner_api.rs (list validation only), src/auth/credential_vault* and src/storage/db/maintenance.rs (a bounded, cancellable acquisition variant only; do not change other callers' behaviour); list each in the RESULT. Keep the report keys of round 1 (signIn, vehiclesConfigured, discoveryCode, discoveryMessage). Commit after each finding with explicit pathspecs. Loopback stub only; nothing goes to Tesla; invented identifiers in tests. Bulk testing (DEC-081): cargo check --locked --tests while working; at the end, once, umask 022: the task verify plus cargo test --locked --lib collection_window and the collector and vault tests you touched by name filter; no full suite, no clippy. HEAVY_BUILD_SLOT=hub; another Hub writer shares the build slot, so on exit 75 wait and retry; long runs under run-job with the job folder on the 4TB outside any repository, waiting on .done, none left running. Never print secrets or process environments. Rule 1 (DEC-070): never open TeslaMate source. An executing check by another worker follows, so give for each finding the exact test name and the command that runs it. Write flags out in full in commands.

## Task
- Do exactly what the block says, within its `files:` list. Nothing else.

## Constraints
- Only the block's files. Never print secrets; no TeslaMate token is ever imported, stored, used or refreshed; no vehicle commands; no VPS access. UK English, no em dashes.

## Done when
- The block's verify command passes (or, if the sandbox blocks it, the RESULT gives the exact commands), and the RESULT lists the tests per acceptance line.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M02-T13

## RESULT M02-T13
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M02-T13/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M02-T13/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label M02-T13 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
