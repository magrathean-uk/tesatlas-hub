# Brief P6e-M08-T16 - lab-guest proof of the upgrade fix as it will land on main

## Context
- This is the guest run described in `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/P6d-M08-T16-guest-proof.md`: read it first. Its Context, its cases A to F, its Constraints and its Done-when all hold, with the changes below.
- The commit: your working directory is checked out at 878cd3ca, the head of `task/M08-T16-handover-readiness`. It is the fix after its last follow-up (a3866da2) merged with Hub main 650be4f3, so it also holds the take-over of the source login. This is what lands on main and then goes on the owner's Mac, so it is the build to prove.
- What changed since Part 3 of the table (DEC-189 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`; the writer's result is `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T16/result.md`), and so what to look at hardest:
  1. A job that is not loaded is bootstrapped and not restarted, so the first hand-over should no longer wait about 31 seconds. In every case record the time from starting the app to its main window (or alert) and the launchd requests the hand-over made, and say plainly whether the 30-second hold is gone.
  2. After a refused hand-over and a successful Try Again the app must show its main window (or the welcome page for a Hub without a login) and come to the front, without being opened again: case F. If the window does not appear, that is a fail, with a screenshot.
  3. The app's launch waits for the hand-over, and the whole confirmation, decoding of the installed service file included, sits inside the 60-second limit. Case E shows the refusal still names its reason.
- An earlier start of this run (on an older version) was stopped by the lead before the guest booted. Its notes: `/Users/owner/dev/source/teslatlas-service/.plan/work/P6d-M08-T16/progress.md`. Its build folder `/Volumes/4TB/dev/jobs/teslatlas-service/hub-build-9428561d/` is of an old version: do not use its products.

## Task
1. Cases A to F of P6d at 878cd3ca, with the two observations of its point 7 in every case.
2. One more, case G, short: after case A has passed, quit the app and open it again. Expected: straight to the main window, no hand-over work, no alert; record the time. (The owner will open the app many times after the upgrade.)
3. Evidence under `~/dev/machine/records/teslatlas/hub-evidence/M08-T16/guest-proof-878cd3ca/`. The table goes into `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T12/guest-proof.md` under the heading "Part 4: the repaired hand-over fix". Leave the built bundle in `/Volumes/4TB/dev/jobs/teslatlas-service/hub-build-878cd3ca/` and name its path and the SHA-256 of its service binary in your result.

## Constraints (in addition to P6d's)
- Heavy steps: read `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md` first. The build and the guest run each go through the day lane with the label `prio-M08-T16-guest` (this run is for the owner's own upgrade, so it goes first). Where P6d names `hostload.sh`, use the day lane instead. A busy lane is normal.
- The external drive `/Volumes/4TB` dropped off at 10:42 GMT today and the Mac was restarted at 11:05 GMT; the drive was checked and is sound. A first start of this run ended with the restart before it built anything. If a path under it is missing, wait and try again; never build or put anything on the internal drive instead. Before booting, check that the guest `<lab-guest>` is listed and stopped, and say so.
- Commit nothing and change no source.

## Done when
- As P6d, with case G, at 878cd3ca; the guest is stopped and confirmed stopped.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT P6e-M08-T16

## RESULT P6e-M08-T16
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/P6e-M08-T16/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/P6e-M08-T16/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label P6e-M08-T16 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
