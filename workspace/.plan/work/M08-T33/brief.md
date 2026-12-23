# M08-T33 - two app tests fail on main in a whole run

Read `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md` first (lane label M08-T33; all eleven rules). Your branch is new, cut from main (27961ded). The acceptance is the block `### M08-T33` in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M08-beta-acceptance.md`.

What is known. The whole app suite ran three times on main's app code on 18 November (result bundles `/Volumes/4TB/dev/jobs/teslatlas-service/night-20261117/out/appkit.xcresult`, `out-a/appkit.xcresult`, `out-a2/appkit.xcresult`; read a failure with `xcrun xcresulttool get test-results tests --path <bundle> --compact`). Each time the same two tests failed and everything else passed:
1. `HubTestScratchTests.testNoTestSourceBuildsAFixtureFromTheRealHomeOrTheRoutedTemporaryDirectory`: a guard that scans the test sources. It also fails on the branch `task/M08-T28-journal-test-volume` (846a516d), which moves `DevelopmentEventLogTests` off the lab folder, so that file is not, or not alone, what it objects to.
2. `OnboardingWindowControllerTests.testEntryLocalImportUsesLifecycleOwner`: it fails on main and passes on the branch `task/M09-T12-fleet-app` (0e98f050), where the Fleet screens changed the same controller and its tests. Compare the two before you decide where the fault is.

The task. For each test: the cause, read from the result bundle and the source, written in two or three sentences in your notes; then the fix where the fault is. The guard is not loosened: the test source that breaks the scratch rule is corrected (if several do, all of them). For the onboarding test, say whether the test or the code it tests is wrong and why; if the Fleet branch already holds the right fix, bring exactly that change here and name its commit, so the later merge is clean.

Limits: test sources, and app code only if the onboarding test shows a real fault in it (then stop and report before you change behaviour that a user sees). No Rust file.

App tests need the owner at the Mac: the lane refuses them when he has been away for ten minutes (exit 75 with a text). Then finish what you can and report the tests as NOT RUN: owner away; never retry in a loop and never stop a test host that is running.

Verify in lane entries started as rule 2 says: `TESATLAS_HUB_SNAPSHOT_RESULT_BUNDLE=<job folder>/tests.xcresult nice -n 12 scripts/test-macos-appkit-focused.sh HubTestScratchTests OnboardingWindowControllerTests`, then every class (`/bin/bash /Volumes/4TB/dev/jobs/teslatlas-service/night-20261117/app-all.sh <your worktree> <a job folder on the 4TB>`, result line `APP RESULT 0`), then the four gates.

Notes go to `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T33/notes.md`. Done when: both tests pass, every class passes, and the RESULT names your commit and the counts.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M08-T33

## RESULT M08-T33
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 150 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M08-T33/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M08-T33/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label M08-T33 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
