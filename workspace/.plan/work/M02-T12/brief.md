# Brief M02-T12 - Exchange the owner sign-in code in the service with the standard values (round 2)

## Context
- Repository `/Users/owner/dev/source/teslatlas-service/hub`, your worktree on `task/M02-T12-owner-sign-in-exchange`, branched from `main`. Criteria: the block "### M02-T12" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M02-token-guard.md` (its acceptance lines, `verify:` and `files:`), and the milestone's Definition of Done.
- Process: DEC-070 and DEC-071 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`. Rule 1: no TeslaMate source code is copied, translated or adapted, and you never open TeslaMate's source or fetch external code; its documented behaviour, database schema and public interfaces are fair inputs. All code is our own.
- Builds (DEC-081, bulk testing): develop with `cargo check --locked`; run the block's own verify filter once, at the end, and nothing wider. No full `cargo test --lib`, no clippy, no repeat runs and no extra regression filters: the coordinator runs one full suite per integrated batch. Cargo runs under the build lock (`/Users/owner/dev/source/teslatlas-service/scripts/dev/with-heavy-build-lock.sh`, slot `hub` once M01-T14 lands), nice 12, `CARGO_BUILD_JOBS=3`, at most 3 test threads, `RUSTUP_TOOLCHAIN=1.98.1`. On exit 75 wait and retry. If the sandbox blocks cargo, report partial with the exact commands for the coordinator.
- Notes: Round 2 on your branch at de23ee9; your round 1 notes are in /Users/owner/dev/source/teslatlas-service/.plan/work/M02-T12/ (evidence.md, output.md). First merge hub main (194ab09) into your branch with a merge commit (it moved: importer version texts in dispatch.rs, clippy fixes, Mac app strings) and make it compile. Then fix the four blocking findings in /Users/owner/dev/source/teslatlas-service/.plan/work/REV-M02-T12/result.md exactly as each Required fix says. (1) The forwarded setup command's input parser (src/application/main/dispatch.rs near line 295) validates the redirect against the shared owner constant; test through the real forwarded-command parser, not past it. (2) A sign-in while the collector holds the vault inside an Open window: coordinate collector quiescence and custody of the single admitted vault, keep refresh exclusive, refresh cached credential state afterwards; test setup with an active collector. (3) Persistence is failure-safe for attempt-created bindings and keys, existing credentials are preserved, committed success is distinguished from aftercare failure; fault-injection tests at the binding, key-publication, commit-barrier and aftercare boundaries. (4) The exchange guard is held through durable persistence or final refusal within the existing grace limit; a close-during-exchange test with persistence paused shows handback cannot complete early (design.md section 2.7). You may touch the files those fixes need in src/auth/credential_vault*, src/collection/window/** and src/collection/collector/terrain.rs, smallest change that meets the fix; list each such file in the RESULT. Vehicle discovery stays out (it is M02-T13, next, on top of this branch). Each finding gets a test that plays the reviewer's scenario and fails without the fix; name the four in the RESULT. Commit after each finding with explicit pathspecs. Every test uses a loopback stub; nothing goes to Tesla. Bulk testing (DEC-081): cargo check --locked --tests while working; at the end, once, umask 022: the task verify plus cargo test --locked --lib collection_window and the credential_vault tests you touched by name filter; no full suite, no clippy. HEAVY_BUILD_SLOT=hub; an import rehearsal shares the hub build slot and the host slots today, so on exit 75 wait and retry; long runs under run-job with the job folder on the 4TB outside any repository, none left running. Never print secrets or process environments. Rule 1 (DEC-070): never open TeslaMate source. Write flags out in full in commands.

## Task
- Do exactly what the block says, within its `files:` list. Nothing else.

## Constraints
- Only the block's files. Never print secrets; no TeslaMate token is ever imported, stored, used or refreshed; no vehicle commands; no VPS access. UK English, no em dashes.

## Done when
- The block's verify command passes (or, if the sandbox blocks it, the RESULT gives the exact commands), and the RESULT lists the tests per acceptance line.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M02-T12

## RESULT M02-T12
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M02-T12/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M02-T12/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label M02-T12 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
