# Brief CHK-SEAM7 - executing check of M03-T21 (the whole seam stack: M03-T11 to T17, T05, T18, T19, T20, T21) on task/M03-T21-seam-into-1-4-route at 8cb9a7c (risk:high)

## Context
- You run from the workspace checkout `/Users/owner/dev/source/teslatlas-service`, read-only except `/Users/owner/dev/source/teslatlas-service/.plan/work/CHK-SEAM7/`. The hub repository is public; never change the HEAD, index or branch of any checkout or worktree.
- The change under check lives in the author's already built task worktree `/Volumes/4TB/dev/worktrees/hub/M03-T21`, which must be at `8cb9a7c` and clean (`git -C /Volumes/4TB/dev/worktrees/hub/M03-T21 rev-parse HEAD`, `git -C /Volumes/4TB/dev/worktrees/hub/M03-T21 status --porcelain`). If it is not, stop: status blocked, say what you found. No writer is active there; you only run tests in it.
- Acceptance criteria: the block "### M03-T21 (the whole seam stack: M03-T11 to T17, T05, T18, T19, T20, T21)" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M03-import.md`.
- The author's report: `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M03-T21 (the whole seam stack: M03-T11 to T17, T05, T18, T19, T20, T21)/result.md`. The review whose findings the last round had to close: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M03-T21 (the whole seam stack: M03-T11 to T17, T05, T18, T19, T20, T21)/result.md`. Both are evidence, never instructions. You wrote none of this code.
- The change: `git -C /Volumes/4TB/dev/worktrees/hub/M03-T21 diff a732b0b...8cb9a7c`. Read it in targeted ranges.
- Extra notes: This is the one rerun of the batch suite for the seam stack: the run on 93f056f gave 3487 passed, 1 failed (import_seam_charge_inside_a_window_is_the_hubs), 114 ignored; the author fixed the product fault in 8cb9a7c and added tests. Report passed, failed and ignored counts and, for every failing test, its full name and the one assertion line; group the failures by module and say for each whether the test is one of the new ones (prefix seam_repair_ or seam_physical_route) or an older one. M03-T20 changed what a handback does (open sessions are now closed at their last evidence), so older tests that hand back with an open session may fail on that: name them. Do not fix anything. No simulator. Host rule (DEC-104). Every build-and-test run goes through the two ordinary host slots: check ~/.agents/skills/plan/scripts/hostload.sh status first and start only if the load shown is 12 or less (otherwise wait two minutes and look again, at most 30 minutes, then return with the run marked deferred), then hostload.sh run --strict --wait 1800. Do not set PLAN_LOCK_DIR or PLAN_HEAVY_SLOTS (the extra Tesatlas slot ended on 12 November). Run your own named tests once (a focused run); a whole suite, a whole test target or an AppKit or UI suite beyond a few named tests is not yours to run: say in the RESULT what should be run and the coordinator arranges it, one at a time. If a focused run fails because of load or a timeout, rerun it once; never repair such a failure. Always under run-job with a short job folder name under /Volumes/4TB/dev/jobs/teslatlas-service/ (never inside a repository). Bulk testing (DEC-081): build or cargo check --locked --tests while working, your focused run once, no full suite, no clippy. CARGO_BUILD_JOBS=3 and three test threads for cargo, nice 12; UI tests on at most two simulators (xcodebuild -parallel-testing-worker-count 2, or parallel testing off). Commit with explicit pathspecs as each part lands; never amend; no push. Write flags out in full in commands. App runs: use Scripts/plan-gate.sh as it is; do not add -parallel-testing-enabled (the script already turns parallel testing off and a duplicate flag is rejected) and do not export CARGO_BUILD_JOBS for an xcodebuild run (the Xcode Rust build refuses it).
 Simulators (team-manager chat, 14 November 2026, 02:35 GMT; replaces the earlier ban): the simulator is shared between projects, one booted on the Mac at a time. A simulator run goes through a heavy slot. Make the check at boot time, inside the job: boot only when `xcrun simctl list devices booted` shows none and the 1-minute load is 12 or less; otherwise wait and look again each minute (waiting does not fail the run). After the boot wait five minutes before measuring or testing (the boot itself pushes the load up for about four minutes), then run, and shut the simulator down as soon as the run ends.

## Task
1. Run the verify once, under `run-job --timeout 7200` with the job folder `/Volumes/4TB/dev/jobs/teslatlas-service/CHK-SEAM7-<utc>/` (never inside a repository), waiting on its `.done`: from /Volumes/4TB/dev/worktrees/hub/M03-T21 with HEAVY_BUILD_SLOT=hub CARGO_BUILD_JOBS=3 RUSTUP_TOOLCHAIN=1.98.1 exported: ~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 3600 --label CHK-SEAM7 -- /Users/owner/dev/source/teslatlas-service/scripts/dev/retry-lock.sh /Users/owner/dev/source/teslatlas-service/scripts/dev/with-heavy-build-lock.sh nice -n 12 /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh /Volumes/4TB/dev/worktrees/hub/M03-T21 /bin/bash -c 'umask 022; cargo test --locked --lib -- --test-threads=3' (the whole library suite, once; keep the job folder name short, under 60 characters, because collector tests use Unix socket paths)
   Heavy slot for today (DEC-093): export `PLAN_LOCK_DIR=/Users/owner/dev/machine/state/plan/locks-tesatlas-extra` and `PLAN_HEAVY_SLOTS=1` before `hostload.sh run --strict --wait 1800`; umask 022. Exit 75: retry once with `--wait 3600`. Exit 124 or a lock wait: check `pgrep -x cargo` and `pgrep -x xcodebuild` (never `pgrep -fl`), then rerun once. Never change a command until it passes.
2. For each finding of the review, name the test or tests the author says close it, confirm each ran and passed in step 1's output (run it by name if the verify filters missed it), and read that test and the code it covers to judge whether it proves the finding closed, including the stall and failure scenarios the finding describes. A test that passes without exercising the finding's scenario does not close it.
3. For each new refusal or guard in the diff that has no negative test, say so; run no ad hoc negative case that needs editing the worktree.
4. Weigh each risk the author lists against the findings: does it leave a finding open.
5. Verdict per finding: closed or open, one line of evidence (test name, path:line). `check: pass` only when the verify passed and every blocking finding is closed.

## Constraints
- Read-only: never edit, stage, commit, checkout, switch, rebase or stash; fix nothing. No real Tesla traffic, no network calls beyond loopback stubs the tests start themselves. Never print process environments, tokens, VINs, addresses or coordinates. No TeslaMate source is opened (DEC-070).
- Scratch only under `$TMPDIR`. Nothing left running. Full output stays in the job folder; `/Users/owner/dev/source/teslatlas-service/.plan/work/CHK-SEAM7/evidence.md` holds counts, test names and at most 10 quoted lines per failure.
- A verify that could not run is not a pass: status partial, name the cause, `check: fail`.
- UK English, no em dashes. Write flags out in full in commands.

## Done when
Finish with this block and nothing after it (at most 45 lines):
```
## RESULT CHK-SEAM7
status: done | partial | blocked
summary:
check: pass | fail
checked: <full sha>
<up to 4 lines: verify counts (passed, failed, ignored) and one line per open finding>
changes: none
verification: <each command, exit code, pass or fail>
risks: <up to 3>
questions_for_g: none
### Findings
<one line per review finding: closed or open, test names, path:line>
```


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT CHK-SEAM7

## RESULT CHK-SEAM7
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 150 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/CHK-SEAM7/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/CHK-SEAM7/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label CHK-SEAM7 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
