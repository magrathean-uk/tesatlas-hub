# M08-T28 - the app's journal test writes no folder on the external drive

Read `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md` first (lane label M08-T28; all eleven rules). Your branch is new, cut from main. The acceptance is the block `### M08-T28` in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M08-beta-acceptance.md`.

Why. On the night of 17 to 18 November both whole-suite runs stopped for up to two hours in `DevelopmentEventLogTests`: its helper `canonicalTemporaryDirectory()` takes the lab folder on the external drive from the environment and creates a folder there. Xcode starts the test host as its own app; with nobody at the Mac its first write to the external drive never returned (most likely macOS waits for the owner's consent). Every other test class keeps its scratch on the private test volume that the test script mounts, through `HubTestScratch.swift`.

The task:
1. Read `DevelopmentEventLogTests.swift`, `HubTestScratch.swift` and the journal (`DevelopmentEventLog`) far enough to say why the test wanted a canonical folder outside the user's temporary folder. Write that in one or two sentences in your notes.
2. Move the class's scratch to the private test volume through the existing helper (or the smallest addition to it), in canonical form. The class no longer reads the lab variable under either spelling (the `rename:keep` line goes with it). Where the volume is missing, the tests skip with a plain reason, as the other classes do.
3. Everything the tests assert stays: folder mode 0700 and file mode 0600, rotation and the file count, no secret text, no error or argument fields, the outcomes, the journalled underlying error. Do not weaken or remove an assertion. If an assertion cannot hold on the private test volume, stop and report it with the reason instead of changing it.

Limits: `macos/TesatlasHubApp/TesatlasHubAppTests/DevelopmentEventLogTests.swift`, and `HubTestScratch.swift` only if a small addition is needed. No product code. No test may create, list or remove anything under `/Volumes/4TB`.

Verify in one lane entry, started as rule 2 says (`run-job <folder> -- <the lane command>`, then `wait.sh`), never as a plain foreground command: `TESATLAS_HUB_SNAPSHOT_RESULT_BUNDLE=<job folder>/tests.xcresult nice -n 12 scripts/test-macos-appkit-focused.sh DevelopmentEventLogTests`, the counts from the result bundle (every test of the class passed, none skipped), then the four gates. The Mac's screen is probably locked: that is the case to pass. If the run makes no progress for fifteen minutes, do not stop or kill the test host, xcodebuild or the job (a process that waits on a dialog is never killed on this Mac): leave it running, write what you saw to progress.md and report BLOCKED.

Done when: `grep -rnE "TESATLAS_LAB|TESLATLAS_LAB" macos/TesatlasHubApp/TesatlasHubAppTests/` prints nothing, the class passes with no skip, and the RESULT names your commit and the counts.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M08-T28

## RESULT M08-T28
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 150 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M08-T28/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M08-T28/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label M08-T28 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
