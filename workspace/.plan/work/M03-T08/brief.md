# Brief M03-T08 - Accept the source TeslaMate schema 20261014120000 in the importer (round 2)

## Context
- Repository `/Users/owner/dev/source/teslatlas-service/hub`, your worktree on `task/M03-T08-accept-schema-20261014`, branched from `main`. Criteria: the block "### M03-T08" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M03-import.md` (its acceptance lines, `verify:` and `files:`), and the milestone's Definition of Done.
- Process: DEC-070 and DEC-071 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`. Rule 1: no TeslaMate source code is copied, translated or adapted, and you never open TeslaMate's source or fetch external code; its documented behaviour, database schema and public interfaces are fair inputs. All code is our own.
- Builds (DEC-081, bulk testing): develop with `cargo check --locked`; run the block's own verify filter once, at the end, and nothing wider. No full `cargo test --lib`, no clippy, no repeat runs and no extra regression filters: the coordinator runs one full suite per integrated batch. Cargo runs under the build lock (`/Users/owner/dev/source/teslatlas-service/scripts/dev/with-heavy-build-lock.sh`, slot `hub` once M01-T14 lands), nice 12, `CARGO_BUILD_JOBS=3`, at most 3 test threads, `RUSTUP_TOOLCHAIN=1.98.1`. On exit 75 wait and retry. If the sandbox blocks cargo, report partial with the exact commands for the coordinator.
- Notes: Round 2 on your branch at 0770ea5; your round 1 result is preserved in /Users/owner/dev/source/teslatlas-service/.plan/work/M03-T08/output.md and schema-delta.md. Fix the three blocking findings in /Users/owner/dev/source/teslatlas-service/.plan/work/REV-M03-T08/result.md exactly as each Required fix says. (1) Separate current source admission (new set only, unchanged) from verification of historical artefacts: each reviewed set is a tuple of revision, hash, count and maximum, and src/sync verifies a witness, capture or pack against the tuple of its own revision; test that a store published under the 20260808090000 set still verifies after upgrade and can publish a successor, and that an unknown revision is refused. (2) Update the shared report fixtures, synthetic counts and label assertions of n1_cli_report_tests.rs together and verify both report paths. (3) Bring the producer (source_check.rs, migration.rs, dispatch.rs, src/runtime/operator/cli.rs), the Mac app parser HubSourceCheckResult.swift, its fixtures and tests, and docs/releases/migration.md in line with the new set and version 4.4.0; a successful new-set report must enable import in the app and an old-set source must get actionable guidance (upgrade the source to 4.4.0 first). Another writer is editing the Mac app's strings files and the backup, device-list and collection-status views right now: do not add or rename localisation keys; if a guidance text needs a new value, change the existing key's English value and list the key in the RESULT for translation. Each finding gets a test that plays the reviewer's scenario and fails without the fix; name the three in the RESULT. Commit after each finding. Bulk testing (DEC-081): cargo check --locked --tests while working; at the end, once, umask 022: cargo test --locked --lib source_db, the sync tests your change touches by name filter, and cargo test --locked --bin teslatlas-hub n1_cli_report; no full suite, no clippy, no AppKit run (the integrated batch runs them). HEAVY_BUILD_SLOT=hub; on exit 75 wait and retry; long runs under run-job with the job folder on the 4TB outside any repository, none left running (the PostgreSQL copy stays up). Rule 1 (DEC-070) stays strict: no TeslaMate source or migration files. Write flags out in full in commands.

## Task
- Do exactly what the block says, within its `files:` list. Nothing else.

## Constraints
- Only the block's files. Never print secrets; no TeslaMate token is ever imported, stored, used or refreshed; no vehicle commands; no VPS access. UK English, no em dashes.

## Done when
- The block's verify command passes (or, if the sandbox blocks it, the RESULT gives the exact commands), and the RESULT lists the tests per acceptance line.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M03-T08

## RESULT M03-T08
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M03-T08/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M03-T08/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label M03-T08 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
