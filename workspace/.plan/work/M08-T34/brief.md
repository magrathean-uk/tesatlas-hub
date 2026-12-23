# M08-T34 - one backup settings test depends on timing and fails when the Mac is busy

Read `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md` first (lane label M08-T34; all eleven rules). Your branch is new, cut from main (bc911e27). The acceptance is the block `### M08-T34` in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M08-beta-acceptance.md`.

What is known. `BackupSettingsTests.testARunLongerThanTheCommandWaitIsShownAsStillRunningNotAFailure` failed in three runs on 18 November and passed in six others on the same code. The failure text each time: `XCTAssertEqual failed: ("unconfirmed") is not equal to ("finished(generation: Optional("generation-9"))")`. Every failing run had another app test job, or a job that held the Mac's pipe memory, running beside it; alone it passes (28 of 28 in its class). Result bundles of failing runs: `/Volumes/4TB/dev/jobs/teslatlas-service/night-20261117/out-e/tests.xcresult`, `out-e2/tests.xcresult` and `out-fleet-app2/tests.xcresult`.

The task.
1. Read the test and the code it drives. Say in two or three sentences which real wait, timeout or polling interval decides between "unconfirmed" and "finished", and why a busy Mac lands on the wrong side.
2. Decide which is at fault. If only the test depends on real time, make it deterministic with the means the test target already has (an injected clock, a controllable runner, an expectation fulfilled by the event itself): no longer sleeps and no wider timeout as the fix. If the app's backup settings really can show "unconfirmed" for a run that finished, because a confirmation arrives late on a busy Mac, that is a product fault: stop, write what a user would see and when, and report before changing behaviour.
3. Show it: the test passes ten times in a row while a second app test run is going beside it (start one with the lead's script `/Volumes/4TB/dev/jobs/teslatlas-service/night-20261117/app-classes.sh` on your worktree, or say how you loaded the Mac), and the old version fails at least once under the same load.

Limits: `macos/TesatlasHubApp/TesatlasHubAppTests/BackupSettingsTests.swift` and its test helpers; app code only after the stop of point 2. No Rust file.

App tests need the owner at the Mac: the lane refuses them when he has been away for ten minutes (exit 75 with a text). Then finish what you can and report the tests as NOT RUN: owner away; never retry in a loop and never stop a test host that is running. By day the lane runs one job at a time, so the load of point 3 has to come from inside your one lane entry.

Verify in lane entries started as rule 2 says: the class by name, then every class (`/bin/bash /Volumes/4TB/dev/jobs/teslatlas-service/night-20261117/app-all.sh <your worktree> <a job folder on the 4TB>`, result line `APP RESULT 0`), then the four gates.

Notes go to `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T34/notes.md`. Done when: the cause is named, the test is deterministic or the product fault is reported, and the RESULT names your commit and the counts.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M08-T34

## RESULT M08-T34
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 150 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M08-T34/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M08-T34/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label M08-T34 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
