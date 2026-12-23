# M09-T23 - two source take-over tests fail on the Fleet branch in a whole run

Read `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md` first (lane label M09-T23; all eleven rules). Your branch is new, cut from task/M09-T12-fleet-app at 0e98f050 (the Fleet screens after they took the Fleet line and main 0746980d). Another writer is repairing a Rust verb on the Fleet line in its own worktree; you touch no Rust file.

What is known. Every app test class ran on this head on 18 November, 06:29 GMT, with the owner at the Mac: 958 tests, 955 passed, 3 failed (result bundle `/Volumes/4TB/dev/jobs/teslatlas-service/night-20261117/out-fleet-app/tests.xcresult`; read a failure with `xcrun xcresulttool get test-results tests --path <bundle> --compact`). The three:
1. `SourceDiscoveryHarnessTests.testOldIdentityWithoutShapeCannotBecomeCandidate`
2. `SourceTakeoverFlowTests.testInitialDiscoveryFindsStoppedSourceAndRefusesNoneOrAmbiguity`
3. `HubTestScratchTests.testNoTestSourceBuildsAFixtureFromTheRealHomeOrTheRoutedTemporaryDirectory`: this one fails on main too and belongs to another task (M08-T33); leave it, but say in your notes whether a test source of the Fleet work is among what it objects to.
Tests 1 and 2 passed in three whole runs on main's app code the same morning (bundles `night-20261117/out/appkit.xcresult`, `out-a/appkit.xcresult`), and the seven classes of the Fleet screens pass on this head (518 of 518). So either this branch broke them, or they depend on the order of the classes, on leftovers of another class, or on the state of this Mac.

The task.
1. Read the two failures in the result bundle. Run each of the two classes alone on this head three times, and once together with the Fleet classes in the order of the whole run. Say for each test: fails always, fails only after certain classes, or passes alone.
2. Find the cause: a change of this branch (name the commit), a shared fixture or scratch folder, a leftover process or file of an earlier class, or something of this Mac that a test must not depend on. Write it in your notes in a few sentences.
3. Fix it where the fault is. A test that depends on another class's leftovers gets its own clean state; a real fault in the take-over code that the Fleet work introduced is repaired in the Fleet work, with the reason stated. Do not weaken an assertion of the take-over tests: they guard the hand-over from the source application.

Limits: the app's sources and tests under `macos/TesatlasHubApp/`. No Rust file. No change to how the take-over decides anything unless point 2 shows a real fault; then stop and report before changing what a user sees.

App tests need the owner at the Mac: the lane refuses them when he has been away for ten minutes (exit 75 with a text). Then finish what you can and report the tests as NOT RUN: owner away; never retry in a loop and never stop a test host that is running.

Verify in lane entries started as rule 2 says: the two classes by name, then every class (`/bin/bash /Volumes/4TB/dev/jobs/teslatlas-service/night-20261117/app-all.sh <your worktree> <a job folder on the 4TB>`; the only failure left may be the scratch guard of M08-T33), then the four gates.

Notes go to `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T23/notes.md`. Done when: the two tests pass alone and in the whole run, and the RESULT names your commit, the cause and the counts.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M09-T23

## RESULT M09-T23
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M09-T23/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M09-T23/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label M09-T23 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
