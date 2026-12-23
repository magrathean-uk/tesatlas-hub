# Brief P6g-M08-T22 - the hand-over with a store of the owner's size, again, at main 7a6e17b5 (guest case H)

## Context
- This repeats guest case H of the run P6f on a newer build: brief `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/P6f-M08-T16-guest-large-store.md` (and P6e and P6d, which it points at), result `/Users/owner/dev/source/teslatlas-service/.plan/work/P6f-M08-T16/result.md`, notes `/Users/owner/dev/source/teslatlas-service/.plan/work/P6f-M08-T16/notes.md`, table "Part 4" in `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T12/guest-proof.md`, scripts and evidence under `~/dev/machine/records/teslatlas/hub-evidence/M08-T16/guest-proof-878cd3ca/` (case H in its folder `case-H/`). Same guest (`<lab-guest>`), same constraints, same way of making the 2.28 GB store. Read `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md` first: every build and the guest run only through `scripts/dev/day-lane.sh` (label `M08-T22-guest-H`; after 23:00 GMT the lane passes straight to the host's build slots), and rule 10: the guest starts with `./vm-tart run --no-graphics --no-audio <lab-guest>`.
- Why again. In P6f one of two cold hand-overs on the 2.28 GB store was refused: the new service needed 44 to 54 seconds to serve, because its start ran a whole-store check, and the hand-over's serving check allows 45. Since then main (7a6e17b5, pushed) holds the fix: the production start decides its admission on bounded reads and runs its inventory behind the listener (task M08-T22, notes `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T22/notes.md`). This run shows whether an owner with a store of that size now comes through the upgrade.
- The build to test is main at 7a6e17b5 of `/Users/owner/dev/source/teslatlas-service/hub`, built from a frozen export the same way as the bundle of P6e, into `/Volumes/4TB/dev/jobs/teslatlas-service/hub-build-7a6e17b5/`. The old build is the one P6f used (`hub-build-172de47`).

## Task
1. Build the bundle at 7a6e17b5 (in the lane). Record the commit, the sha256 of the service binary and `codesign -dvv` of the app, as P6e did.
2. Make case H's start state again as P6f did: the old build with a login of origin `hub_login`, one car, the service running, no window open, and the store grown to about 2.28 GB with the same synthetic rows. Record the file size, the page count and the row count.
3. Case H, cold (file cache purged as in P6f): hand over to the 7a6e17b5 build. Record the time from starting the app to its main window, when the new service first served, what `serving-check` answered and when, the launchd requests, any alert, whether the earlier LaunchAgent file is gone, and that no Keychain dialog appeared. Do it twice from the same start state (H and H-r), as P6f did.
4. For each hand-over also record how long the new service is busy after it serves (CPU of the service process, sampled for three minutes) and what `status` and readiness answer in that time: the inventory now runs behind the listener.
5. H2 as in P6f: quit and reopen while idle; reopen straight after a restart of the service, warm and cold. Record the times and what the window says until the service serves.
6. For information, not a pass criterion: with the service stopped, time the command-line `preflight` of the 7a6e17b5 build on the large store, cold and warm, three runs each. This build's `preflight` still runs the whole-store check; the figures are the "before" for the next task.
7. Add a table "Part 6" to `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T12/guest-proof.md` with the seen values beside P6f's, and one plain line: does an owner with a store of this size come through the upgrade on this build, and with what margin to the 45 seconds. Evidence under `~/dev/machine/records/teslatlas/hub-evidence/M08-T22/guest-proof-7a6e17b5/`.

## Constraints
- As P6f, P6e and P6d: Keychain commands and Keychain-touching binaries only inside the guest; a dialog is a result, never kill a process that waits in one; on this Mac install nothing, start nothing, no launchctl for the Hub's labels; no real Tesla sign-in, token or traffic; change no source; never mark a case passed that you did not see. The guest is stopped and confirmed stopped at the end, also when you fail. No sound: `--no-audio`.
- The guest is slower than the owner's Mac: report times as seen and say so; do not scale them. The owner's store also has 19 GB of packs, which the guest cannot hold: say plainly that the packs are not part of this proof.

## Done when
- Part 6 has seen values for H, H-r and H2 and the plain line of point 7; the guest is stopped.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT P6g-M08-T22

## RESULT P6g-M08-T22
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/P6g-M08-T22/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/P6g-M08-T22/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label P6g-M08-T22 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
