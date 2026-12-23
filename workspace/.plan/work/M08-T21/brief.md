# M08-T21 - after Try Again the app shows its window, and Try Again does not wait out launchd

Read `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md` first (how heavy commands run on this Mac now; lane label M08-T21).

## Where it stands
The upgrade fix (M08-T16) is on Hub main at 878cd3ca. Its lab-guest run passed the upgrade itself (a Hub with a login and a car reaches its main window in under three seconds, between windows and inside one) and failed one recovery case. Read, in this order: Part 4 of `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T12/guest-proof.md`; `/Users/owner/dev/source/teslatlas-service/.plan/work/P6e-M08-T16/notes.md`; the screenshots `shots/F-after-try-again.png` and `shots/F2-after-try-again.png` and the scripts under `~/dev/machine/records/teslatlas/hub-evidence/M08-T16/guest-proof-878cd3ca/` (its README first; `gtryagain.sh` drives case F).

What the guest showed in cases F and F2: the first hand-over is refused with its alert (a real fault: the service cannot serve); the fault is removed; Try Again; the hand-over completes after 54 to 55 seconds and the app logs that it finished launching; the app is the active, frontmost app with no window on screen; the window server holds its window off screen; opening the app a second time puts the window on screen at once. The code that was meant to show it: `presentLaunchWindow` in `AppDelegate.swift`, called through `LaunchGate.release` from `main.swift`. Its four AppKit tests pass, so they do not test what the guest shows. And the 54 seconds: for a loaded job that is not serving the hand-over uses `kickstart -k`, which launchd held about 51 seconds.

## What to deliver
The acceptance is the block "### M08-T21" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M08-beta-acceptance.md`.
1. Find the cause of the missing window from the code and the evidence before changing anything (which call orders the window in, in which activation state and policy, during or after the alert's modal session), and say it in your notes. Fix it, with a test that fails for that cause if AppKit lets a test see it; if it cannot, say so plainly.
2. Try Again without the hold: for a loaded job that is not serving, a fresh load (unload, wait until it is unloaded, load) instead of a restart that launchd throttles, or another way you can show is right. The limit and its meaning stay as they are; nothing is killed or signalled.
3. Prove it in the guest yourself, once your focused tests pass: build your commit through the day lane, then cases E and F, E2 and F2, and A, D and G again, with the scripts of the last run, inside one lane entry for the guest (`<lab-guest>`; read `/Volumes/4TB/dev/lab/VM/README.md` first; never touch another guest). Record the rows under "Part 5: after the Try Again fix" in the same guest-proof file, with screenshots in a new evidence folder named after your commit. All guest rules of `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/P6d-M08-T16-guest-proof.md` hold: Keychain commands only inside the guest, a dialog is a result and is never killed, the guest is stopped and confirmed stopped at the end, nothing is installed or started on this Mac, no real Tesla sign-in or traffic.
4. Answer one question in your result, from the code, without building anything for it: when the owner replaces the app with a newer build of the same name and opens it while the old service is still running and serving, what makes the running service the new binary, and when? Give path:line. If nothing does until the next login, say so: the lead decides what to do about it.

## Limits
- Branch from main (878cd3ca). Do not touch `HubController.swift`, the collector, the publication path or the Fleet files: other writers have them.
- Commit after every step that compiles. Never push, never merge.

## Done when
- The acceptance holds at your final commit, the guest is stopped, and the RESULT names the commit, the cause, the times of Try Again before and after, and the answer to point 4.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M08-T21

## RESULT M08-T21
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M08-T21/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M08-T21/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label M08-T21 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
