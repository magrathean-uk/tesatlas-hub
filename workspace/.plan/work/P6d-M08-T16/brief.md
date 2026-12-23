# Brief P6d-M08-T16 - lab-guest proof of the repaired hand-over fix (second run of the five cases, with times)

## Context
- The rename on Hub main (1ac8196a) failed the second guest proof: for a Hub with a login and a car the renamed app stopped on "replacement Hub service did not become stably ready" at every start. Table and cause: `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T12/guest-proof.md` (Parts 1 and 2) and `/Users/owner/dev/source/teslatlas-service/.plan/work/P6b-M08-T12/notes.md`.
- The fix is the commit your working directory is checked out at (`git rev-parse HEAD`, branch `task/M08-T16-handover-readiness`, four commits on 1ac8196a). Its first version (c73399b3) passed five guest cases (Part 3 of the table) and was then repaired after review: the confirmation has one 60-second limit and the app waits at most 75 seconds per run, nothing is killed; a job that already serves is not restarted; a loaded job that runs another program path is reloaded. Writer's result: `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T16/result.md`. Part 3 also showed two things to look at again: every first hand-over took about 31 seconds because the job was bootstrapped and then at once restarted (launchd held the restart back for 30 seconds), and after a successful Try Again the app had no window until it was opened again.
- Everything the earlier runs made is still there and is to be reused: the old release bundle from `/Volumes/4TB/dev/jobs/teslatlas-service/hub-build-172de47/`, the faulty renamed bundle from `/Volumes/4TB/dev/jobs/teslatlas-service/hub-build-1ac8196a/`, the 172de47 debug build with the tree's test doubles that Part 2 used to write a signed-in state, the lab stub, and all guest scripts under `~/dev/machine/records/teslatlas/hub-evidence/M08-T12/guest-proof-1ac8196a/scripts/`, `.../guest-proof-1ac8196a-part2/` and `~/dev/machine/records/teslatlas/hub-evidence/M08-T16/guest-proof-c73399b3/` (the last one ran exactly these five cases: read its README first and reuse its scripts). If something is gone, rebuild only that.
- Guest `<lab-guest>`, farm `/Volumes/4TB/dev/lab/VM`, wrapper `./vm-tart`, README first. Never touch `macos27-base` or another project's guests.

## Task
1. Build the renamed app at your commit in a heavy slot (the same way Part 1 built 1ac8196a). Check with `codesign -dvv` that the service keeps the signing identifier and team of the old bundle.
2. Case A, the one that failed: make the Part 2 state again with the old release build (a login with origin `hub_login`, one car, the service running, the app showing the account, no window open). Hand over to the fixed build. Expected: the main window with the same account and car, no alert, no welcome page; `status` with the same origin, generation and car; the service ready under the current label; the earlier LaunchAgent file gone; no Keychain dialog. Record how long the app took from start to main window.
3. Case B, inside a window: the same state, but with a collection window open (throwaway issuer, the lab stub in the way of any Tesla request) when the fixed build starts. Expected as in case A, with the window still open afterwards and the collector running again; record the time.
4. Case C, recovery: the same state, hand over with the faulty 1ac8196a bundle first (it must stop on its alert, as Part 2 recorded), quit it, then start the fixed build. Expected: the hand-over completes, nothing is moved twice, the earlier LaunchAgent file is gone, the login and the car are unchanged.
5. Case D, the plain case must still pass: Part 1's steps 3 and 4 (a Hub with no login and no car) with the fixed build.
6. Case E, a real fault is still refused: make the replacement service unable to serve in one honest way that the product itself can be in (say which), start the fixed build, and show the alert names that reason and the earlier LaunchAgent file is kept.
7. Two more observations in every case: the time from starting the app to its main window (or to the alert), and the launchd requests the hand-over made (from its own log or `log show`), so that it is clear whether the 30-second hold is gone. And case F: after a refused hand-over (as in case E), remove the fault, press Try Again, and record whether the main window appears without opening the app again.
8. Evidence under `~/dev/machine/records/teslatlas/hub-evidence/M08-T16/guest-proof-<first 8 of the commit>/`, and a table appended to `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T12/guest-proof.md` under a heading "Part 4: the repaired hand-over fix" (case, expected, seen, time, pass or fail, how driven, what was synthetic).

## Constraints
- Keychain: every Keychain command and every Keychain-touching binary runs inside the guest only. On this Mac run no `security` command and nothing that reads or writes a keychain, except what `codesign` does while the build is signed.
- A dialog in the guest is a result: record it, never kill the process that waits in it. A Keychain dialog in cases A to D fails that case.
- The guest boots only inside a heavy slot (`~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 14400 --label M08-T16-guest -- ...`) and is stopped and confirmed stopped at the end, also when you fail. The build is its own heavy run before that. Export RUSTUP_TOOLCHAIN=1.98.1 and print `cargo --version`. Never install a toolchain in the guest.
- On this Mac: install nothing, start nothing, no launchctl for `com.teslatlas.hub` or `com.tesatlas.hub`. The Hub installed here is collecting for the owner.
- No real Tesla sign-in, no real token, no Tesla traffic: synthetic values only, obviously synthetic.
- Change no source. Never mark a case passed that you did not see. No TeslaMate source. No time estimates.

## Done when
- The table has a seen value for every case and an overall line that says whether a Hub with a login and a car now comes through the hand-over to its main window, between windows and inside one; the guest is stopped.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT P6d-M08-T16

## RESULT P6d-M08-T16
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/P6d-M08-T16/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/P6d-M08-T16/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label P6d-M08-T16 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
