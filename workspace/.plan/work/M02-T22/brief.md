# Brief M02-T22 - First-start screens: a clear idle state and the design faults G found

## Context
- Repository `/Users/owner/dev/source/teslatlas-service/hub`, your worktree on `task/M02-T22-first-start-idle-state`, branched from `main`. Criteria: the block "### M02-T22" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M02-token-guard.md` (its acceptance lines, `verify:` and `files:`), and the milestone's Definition of Done.
- Process: DEC-070 and DEC-071 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`. Rule 1: no TeslaMate source code is copied, translated or adapted, and you never open TeslaMate's source or fetch external code; its documented behaviour, database schema and public interfaces are fair inputs. All code is our own.
- Builds (DEC-081, bulk testing): develop with `cargo check --locked`; run the block's own verify filter once, at the end, and nothing wider. No full `cargo test --lib`, no clippy, no repeat runs and no extra regression filters: the coordinator runs one full suite per integrated batch. Cargo runs under the build lock (`/Users/owner/dev/source/teslatlas-service/scripts/dev/with-heavy-build-lock.sh`, slot `hub` once M01-T14 lands), nice 12, `CARGO_BUILD_JOBS=3`, at most 3 test threads, `RUSTUP_TOOLCHAIN=1.98.1`. On exit 75 wait and retry. If the sandbox blocks cargo, report partial with the exact commands for the coordinator.
- Notes: ESCALATION ONE RUNG (failed re-check; you are the senior engineer taking over from the Sonnet author on the same branch, head b36b7ae). Read the Codex re-check /Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M02-T22/result.md: fix ONLY its finding 2 (a stale window-state reply restores the idle state after the owner went Back, a window opened, and he returned while the earlier check was still in flight): invalidate observations across page visits, keep a pending refresh when an entry or return check meets an outstanding request, discard the stale reply and run one fresh read-only check; add the held-reply regression it describes (Connect Tesla returns without another navigation or focus change). Also its non-blocking finding 6: add an explicit click on the row title to the whole-row test. Nothing else; no polling. HOST RULE: before each build or test read <other-project> state file; start only while `stopped` is null, `paused` is false and the step number in `last` is 4 or lower; otherwise wait inside and re-check each minute; a 75 from the heavy-build lock means wait and retry. Then run the block verify once (six classes), commit with pathspecs. Never install or launch the app in /Applications; never touch the Keychain. Host rule (DEC-104). Every build-and-test run goes through the two ordinary host slots: check ~/.agents/skills/plan/scripts/hostload.sh status first and start only if the load shown is 12 or less (otherwise wait two minutes and look again, at most 30 minutes, then return with the run marked deferred), then hostload.sh run --strict --wait 1800. Do not set PLAN_LOCK_DIR or PLAN_HEAVY_SLOTS (the extra Tesatlas slot ended on 12 November). Run your own named tests once (a focused run); a whole suite, a whole test target or an AppKit or UI suite beyond a few named tests is not yours to run: say in the RESULT what should be run and the coordinator arranges it, one at a time. If a focused run fails because of load or a timeout, rerun it once; never repair such a failure. Always under run-job with a short job folder name under /Volumes/4TB/dev/jobs/teslatlas-service/ (never inside a repository). Bulk testing (DEC-081): build or cargo check --locked --tests while working, your focused run once, no full suite, no clippy. CARGO_BUILD_JOBS=3 and three test threads for cargo, nice 12; UI tests on at most two simulators (xcodebuild -parallel-testing-worker-count 2, or parallel testing off). Commit with explicit pathspecs as each part lands; never amend; no push. Write flags out in full in commands. App runs: use Scripts/plan-gate.sh as it is; do not add -parallel-testing-enabled (the script already turns parallel testing off and a duplicate flag is rejected) and do not export CARGO_BUILD_JOBS for an xcodebuild run (the Xcode Rust build refuses it).
 Simulators (team-manager chat, 14 November 2026, 02:35 GMT; replaces the earlier ban): the simulator is shared between projects, one booted on the Mac at a time. A simulator run goes through a heavy slot. Make the check at boot time, inside the job: boot only when `xcrun simctl list devices booted` shows none and the 1-minute load is 12 or less; otherwise wait and look again each minute (waiting does not fail the run). After the boot wait five minutes before measuring or testing (the boot itself pushes the load up for about four minutes), then run, and shut the simulator down as soon as the run ends.

## Task
- Do exactly what the block says, within its `files:` list. Nothing else.

## Constraints
- Only the block's files. Never print secrets; no TeslaMate token is ever imported, stored, used or refreshed; no vehicle commands; no VPS access. UK English, no em dashes.

## Done when
- The block's verify command passes (or, if the sandbox blocks it, the RESULT gives the exact commands), and the RESULT lists the tests per acceptance line.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M02-T22

## RESULT M02-T22
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M02-T22/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M02-T22/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label M02-T22 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
