# Brief M02-T18 - Install the reviewed Hub on the owner's Mac, idle

## Context
- Repository `/Users/owner/dev/source/teslatlas-service/hub`, your worktree on `task/M02-T18-install-hub-idle`, branched from `main`. Criteria: the block "### M02-T18" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M02-token-guard.md` (its acceptance lines, `verify:` and `files:`), and the milestone's Definition of Done.
- Process: DEC-070 and DEC-071 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`. Rule 1: no TeslaMate source code is copied, translated or adapted, and you never open TeslaMate's source or fetch external code; its documented behaviour, database schema and public interfaces are fair inputs. All code is our own.
- Builds (DEC-081, bulk testing): develop with `cargo check --locked`; run the block's own verify filter once, at the end, and nothing wider. No full `cargo test --lib`, no clippy, no repeat runs and no extra regression filters: the coordinator runs one full suite per integrated batch. Cargo runs under the build lock (`/Users/owner/dev/source/teslatlas-service/scripts/dev/with-heavy-build-lock.sh`, slot `hub` once M01-T14 lands), nice 12, `CARGO_BUILD_JOBS=3`, at most 3 test threads, `RUSTUP_TOOLCHAIN=1.98.1`. On exit 75 wait and retry. If the sandbox blocks cargo, report partial with the exact commands for the coordinator.
- Notes: This task is unlike a code task: it changes no tracked file, builds nothing and commits nothing. The block M02-T18 was amended on 14 November: read it twice. A first run of this task (your result.md and notes.md in the work folder hold its survey) was blocked on the toolchain; that is fixed and landed, and the app is already built by the integration task. Read /Users/owner/dev/source/teslatlas-service/.plan/work/M02-T07/runbook.md sections 0 and 1, /Users/owner/dev/source/teslatlas-service/hub/.plan/work/INT-B8/result.md and logs/app-identity.txt, /Users/owner/dev/source/teslatlas-service/.plan/work/M02-T21/evidence.md (section "Fresh Mac, person's path after the fix") and the installation and uninstall parts of the docs in the main checkout /Users/owner/dev/source/teslatlas-service/hub (now at 1c7aa56; read only, do not use your old worktree's docs). The brief's sentences about cargo check and tests do not apply. Do not open or launch the app, not even with open -g, and do not run any Hub subcommand other than `source` and `--version`-style read-only identity commands on the installed binary: starting it is the person's six clicks. Copy with `ditto` or `cp -R` so the signature survives; no sudo; if /Applications refuses the write, stop and report. Never use pgrep -fl (pgrep -x only); never print process environments. Run the block's verify line last and report its outcome word for word. Host rule (DEC-104). Every build-and-test run goes through the two ordinary host slots: check ~/.agents/skills/plan/scripts/hostload.sh status first and start only if the load shown is 12 or less (otherwise wait two minutes and look again, at most 30 minutes, then return with the run marked deferred), then hostload.sh run --strict --wait 1800. Do not set PLAN_LOCK_DIR or PLAN_HEAVY_SLOTS (the extra Tesatlas slot ended on 12 November). Run your own named tests once (a focused run); a whole suite, a whole test target or an AppKit or UI suite beyond a few named tests is not yours to run: say in the RESULT what should be run and the coordinator arranges it, one at a time. If a focused run fails because of load or a timeout, rerun it once; never repair such a failure. Always under run-job with a short job folder name under /Volumes/4TB/dev/jobs/teslatlas-service/ (never inside a repository). Bulk testing (DEC-081): build or cargo check --locked --tests while working, your focused run once, no full suite, no clippy. CARGO_BUILD_JOBS=3 and three test threads for cargo, nice 12; UI tests on at most two simulators (xcodebuild -parallel-testing-worker-count 2, or parallel testing off). Commit with explicit pathspecs as each part lands; never amend; no push. Write flags out in full in commands. App runs: use Scripts/plan-gate.sh as it is; do not add -parallel-testing-enabled (the script already turns parallel testing off and a duplicate flag is rejected) and do not export CARGO_BUILD_JOBS for an xcodebuild run (the Xcode Rust build refuses it).
 Simulators (team-manager chat, 14 November 2026, 02:35 GMT; replaces the earlier ban): the simulator is shared between projects, one booted on the Mac at a time. A simulator run goes through a heavy slot. Make the check at boot time, inside the job: boot only when `xcrun simctl list devices booted` shows none and the 1-minute load is 12 or less; otherwise wait and look again each minute (waiting does not fail the run). After the boot wait five minutes before measuring or testing (the boot itself pushes the load up for about four minutes), then run, and shut the simulator down as soon as the run ends.

## Task
- Do exactly what the block says, within its `files:` list. Nothing else.

## Constraints
- Only the block's files. Never print secrets; no TeslaMate token is ever imported, stored, used or refreshed; no vehicle commands; no VPS access. UK English, no em dashes.

## Done when
- The block's verify command passes (or, if the sandbox blocks it, the RESULT gives the exact commands), and the RESULT lists the tests per acceptance line.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M02-T18

## RESULT M02-T18
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M02-T18/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M02-T18/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label M02-T18 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
