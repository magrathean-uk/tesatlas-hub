# Brief P6h-M08-T25 - the build that would be installed (main f92404c9): hand-over, Start and the short run, in the guest

## Context
- This repeats the run P6g on a newer build and adds the Start button. P6g: brief `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/P6g-M08-T22-guest-large-store.md` (it points at P6f, P6e and P6d, which define the cases, the guest and the way the 2.28 GB store is made), result `/Users/owner/dev/source/teslatlas-service/.plan/work/P6g-M08-T22/result.md`, notes in the same folder, table "Part 6" in `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T12/guest-proof.md`, scripts and evidence under `~/dev/machine/records/teslatlas/hub-evidence/M08-T22/guest-proof-7a6e17b5/`. Same guest (`<lab-guest>`), same constraints.
- The build to test is main at f92404c9 of `/Users/owner/dev/source/teslatlas-service/hub` (pushed 18 Nov 02:24 GMT). Beside P6g's build it holds M08-T19 (a hand-back with nothing new no longer rewrites or re-reads the history) and M08-T25 (the app's Start asks `preflight`, which now answers on bounded reads and no longer checks the whole store; contract and notes in `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T25/`). The lead plans one install of this build on the owner's Mac (DEC-200): this run is its gate. The old build is the one P6f and P6g used (`hub-build-172de47`).
- Read `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md` first: every build and the guest run only through `scripts/dev/day-lane.sh` (label `prio-M08-T25-guest`), started as rule 2 says. Two things are new since P6g. First: app tests are on hold on this Mac (read `/Volumes/4TB/dev/lab/teslatlas-v7/locks/app-tests-hold`); the lane refuses a job whose script names xcodebuild unless the caller exports `DAY_LANE_NO_APP_TESTS=1`. Your build compiles the app and starts no app test on the host, so export it for your lane entries, and never run `xcodebuild test` or the app test scripts on the host. Second: build from a frozen export into `/Volumes/4TB/dev/jobs/teslatlas-service/hub-build-f92404c9/`, never inside your read-only worktree (the last run left 969 MB of build output there).

## Task
1. Build the bundle at f92404c9. Record the commit, the sha256 of the service binary and `codesign -dvv` of the app, as P6e did.
2. Case H, cold, twice from the same start state (H and H-r), exactly as P6g: the same records (time to the main window, when the new service first served, what `serving-check` answered and when, the launchd requests, any alert, the earlier LaunchAgent file, no Keychain dialog, the service's CPU for three minutes after it serves).
3. The Start button on the large store (new). With the f92404c9 build in place in the guest, the store at 2.28 GB and the service stopped by the app's Stop: press Start in the app, cold (file cache purged) and warm, three times each. Record for each: the time from the click to the app showing the service running, what the app showed meanwhile, any alert, and whether the Start check stayed within its 30 seconds. Then time the command-line `preflight` of this build on the same store with the service stopped, cold and warm, three runs each, and put the figures beside P6g's (cold 66.9, 98.6 and 37.8 s; warm 7.2, 7.3 and 11.7 s).
4. H2 as in P6g (quit and reopen while idle; reopen straight after a restart of the service, warm and cold).
5. The short run on this exact build: cases A and F as P6e defined them. Record pass or what you saw.
6. Add a table "Part 7" to `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T12/guest-proof.md` with the seen values beside Part 6's, and two plain lines: does an owner with a store of this size come through the upgrade on this build, with what margin to the 45 seconds; and does Start work on that store, with what margin to the 30 seconds. Evidence under `~/dev/machine/records/teslatlas/hub-evidence/M08-T25/guest-proof-f92404c9/`.

## Constraints
- As P6g, P6f, P6e and P6d: Keychain commands and Keychain-touching binaries only inside the guest; a dialog is a result, never kill a process that waits in one; on this Mac install nothing, start nothing, no launchctl for the Hub's labels, and do not open or launch the built app on this Mac; no real Tesla sign-in, token or traffic; change no source; never mark a case passed that you did not see. The guest starts with `./vm-tart run --no-graphics --no-audio <lab-guest>` and is stopped and confirmed stopped at the end, also when you fail. Never touch `macos27-base` or another project's guests.
- The guest is slower than the owner's Mac: report times as seen and say so; do not scale them. The owner's store also has 19 GB of packs, which the guest cannot hold: say plainly that the packs are not part of this proof.

## Done when
- Part 7 has seen values for H, H-r, the six Start presses, the `preflight` times, H2, A and F, and the two plain lines; the guest is stopped.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT P6h-M08-T25

## RESULT P6h-M08-T25
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/P6h-M08-T25/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/P6h-M08-T25/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label P6h-M08-T25 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
