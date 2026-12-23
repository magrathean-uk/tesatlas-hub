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
