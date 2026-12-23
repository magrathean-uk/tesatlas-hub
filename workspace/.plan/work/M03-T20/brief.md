# Brief M03-T20 - Handback closes open sessions; promotion takes the phase from the final state

## Context
- Repository `/Users/owner/dev/source/teslatlas-service/hub`, your worktree on `task/M03-T20-handback-closes-sessions`, branched from `task/M03-T19-seam-repair-packs`. Criteria: the block "### M03-T20" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M03-import.md` (its acceptance lines, `verify:` and `files:`), and the milestone's Definition of Done.
- Process: DEC-070 and DEC-071 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`. Rule 1: no TeslaMate source code is copied, translated or adapted, and you never open TeslaMate's source or fetch external code; its documented behaviour, database schema and public interfaces are fair inputs. All code is our own.
- Builds (DEC-081, bulk testing): develop with `cargo check --locked`; run the block's own verify filter once, at the end, and nothing wider. No full `cargo test --lib`, no clippy, no repeat runs and no extra regression filters: the coordinator runs one full suite per integrated batch. Cargo runs under the build lock (`/Users/owner/dev/source/teslatlas-service/scripts/dev/with-heavy-build-lock.sh`, slot `hub` once M01-T14 lands), nice 12, `CARGO_BUILD_JOBS=3`, at most 3 test threads, `RUSTUP_TOOLCHAIN=1.98.1`. On exit 75 wait and retry. If the sandbox blocks cargo, report partial with the exact commands for the coordinator.
- Notes: Read first: the Codex re-check the block names, /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M03-T18/result.md (finding 1 blocking: promotion restores the previous activity phase; finding 2: sessions open at handback stay unpublished; each with file, line, the fix and the regression test), then the two repairs you build on: /Users/owner/dev/source/teslatlas-service/hub/.plan/work/M03-T18/result.md and design.md (store side; it names the handback call sites and what promotion keeps) and /Users/owner/dev/source/teslatlas-service/hub/.plan/work/M03-T19/result.md and design.md (pack side; your base is its tip 13833e7, where the seam is staged and applied at publication), and DEC-097 in the DECISIONS file (a local write already under way may finish after the window is handed back). Before code, write design.md in your work directory, half a page: where the activity phase is decided after promotion and from what; which handback paths close open sessions (window expiry, operator close, restored-window sealing) and through which lifecycle call; what last evidence means for a drive and for a charge; and why a window that is still open closes nothing. Confirm each finding with a failing test first, then fix it. Name every new test with the prefix seam_repair_handback so the block's verify finds them. If closing at handback cannot be done through the existing lifecycle without changing the collector's own loop, stop after the design and report the smallest version. Another writer (M02-T21) works on another branch in src/application, src/platform, src/storage (a set-up marker only) and macos/: touch none of that beyond your files list. Own-code rule: never open TeslaMate's source. DEC-107: no extra hardening. Develop with cargo check --locked --tests; run the block's verify once at the end, nothing wider. No simulator. Host rule (DEC-104). Every build-and-test run goes through the two ordinary host slots: check ~/.agents/skills/plan/scripts/hostload.sh status first and start only if the load shown is 12 or less (otherwise wait two minutes and look again, at most 30 minutes, then return with the run marked deferred), then hostload.sh run --strict --wait 1800. Do not set PLAN_LOCK_DIR or PLAN_HEAVY_SLOTS (the extra Tesatlas slot ended on 12 November). Run your own named tests once (a focused run); a whole suite, a whole test target or an AppKit or UI suite beyond a few named tests is not yours to run: say in the RESULT what should be run and the coordinator arranges it, one at a time. If a focused run fails because of load or a timeout, rerun it once; never repair such a failure. Always under run-job with a short job folder name under /Volumes/4TB/dev/jobs/teslatlas-service/ (never inside a repository). Bulk testing (DEC-081): build or cargo check --locked --tests while working, your focused run once, no full suite, no clippy. CARGO_BUILD_JOBS=3 and three test threads for cargo, nice 12; UI tests on at most two simulators (xcodebuild -parallel-testing-worker-count 2, or parallel testing off). Commit with explicit pathspecs as each part lands; never amend; no push. Write flags out in full in commands. App runs: use Scripts/plan-gate.sh as it is; do not add -parallel-testing-enabled (the script already turns parallel testing off and a duplicate flag is rejected) and do not export CARGO_BUILD_JOBS for an xcodebuild run (the Xcode Rust build refuses it).
 Simulators (team-manager chat, 13 November 2026, 20:10 GMT): before booting a simulator or starting a UI test, run `xcrun simctl list devices booted`; if any simulator is booted, or the 1-minute load is above 12, do not boot: wait through hostload, or stop and report `verify deferred`. Shut your simulator down as soon as your run ends.

## Task
- Do exactly what the block says, within its `files:` list. Nothing else.

## Constraints
- Only the block's files. Never print secrets; no TeslaMate token is ever imported, stored, used or refreshed; no vehicle commands; no VPS access. UK English, no em dashes.

## Done when
- The block's verify command passes (or, if the sandbox blocks it, the RESULT gives the exact commands), and the RESULT lists the tests per acceptance line.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M03-T20

## RESULT M03-T20
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M03-T20/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M03-T20/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label M03-T20 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
