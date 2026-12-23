# Brief P6f-M08-T16 - the hand-over with a store of the owner's size (guest case H)

## Context
- This continues the guest run P6e: brief `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/P6e-M08-T16-guest-proof.md` (and P6d, which it points at), result `/Users/owner/dev/source/teslatlas-service/.plan/work/P6e-M08-T16/result.md`, table "Part 4" in `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T12/guest-proof.md`, scripts and evidence under `~/dev/machine/records/teslatlas/hub-evidence/M08-T16/guest-proof-878cd3ca/`, the built bundle in `/Volumes/4TB/dev/jobs/teslatlas-service/hub-build-878cd3ca/`. Same commit (878cd3ca), same guest (`<lab-guest>`), same constraints. Read `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md` first; the guest boots only inside the day lane (label `M08-T16-guest-H`, not a `prio-` one: several writers have waited for the lane since the morning).
- Why this case exists. On the owner's Mac the Hub's store `hub.sqlite` is 2,131 MB (the table `import_projection_state_rows` 1,207 MB, its automatic index 752 MB) and its packs folder is 19 GB in 2,660 packs. After every start the installed service is busy for 12 to 14 minutes on its hand-back publication thread, while it does answer the operator channel. Every guest case so far used a store of a few megabytes, so none of them showed whether the new build's first start on a large store (its migrations, its start-up steps, the folder move) still confirms inside the hand-over's 60-second limit. An imported history with its packs cannot be made in the guest; the large state table can, and it is the part of the store a migration would have to scan.

## Task
1. Make case A's state again with the old release build (a login with origin `hub_login`, one car, the service running, no window open). Stop the service and grow the store to about 2 GB with synthetic rows, in the guest, with `sqlite3`: preferably rows of the same shape in `import_projection_state_rows` (read its schema from the store; random values, obviously synthetic), because that is what fills the owner's store. If the old build refuses or removes such rows at start, say so and use the closest honest alternative. Record the file size, the page count and the row count.
2. Start the old build's service on that store and measure, before any hand-over: how long it is busy (CPU of the service process, sampled), and whether `status` and the operator channel answer while it is busy and after how long.
3. Case H: hand over to the fixed build. Expected, as in case A: the main window with the same account and car, no alert, the service ready under the current label, the earlier LaunchAgent file gone, no Keychain dialog; all of it although the new service is busy with its check. Record the time from starting the app to its main window, what `serving-check` answered and when, the launchd requests, and how long the new service stays busy after the hand-over.
4. If the hand-over is refused because the service does not confirm in time, that is the result: record the alert's text and what is left in place, wait until the service has finished its check, press Try Again, and record what happens.
5. Quit the app and open it again while the service is idle, and once more straight after a restart of the service (so while it checks): expected each time the main window, no hand-over work, no alert; record the times.
6. Add the rows to the Part 4 table as case H (and H2 for step 5), with one line that says plainly whether an owner with a 2 GB store comes through the upgrade, and what he would see while the service checks its store. Evidence under `.../guest-proof-878cd3ca/case-H/`.

## Constraints
- As P6e and P6d: Keychain commands and Keychain-touching binaries only inside the guest; a dialog is a result, never kill a process that waits in one; on this Mac install nothing, start nothing, no launchctl for the Hub's labels; no real Tesla sign-in, token or traffic; change no source; never mark a case passed that you did not see. The guest is stopped and confirmed stopped at the end, also when you fail.
- The guest's disk must hold the 2 GB store twice (the move keeps one copy at a time, the old build's rollback copy may exist): check free space in the guest first and say what it was.
- The guest is slower than the owner's Mac: report times as seen and say so; do not scale them.

## Done when
- The table has seen values for case H and H2 and the plain line of point 6; the guest is stopped.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT P6f-M08-T16

## RESULT P6f-M08-T16
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/P6f-M08-T16/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/P6f-M08-T16/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label P6f-M08-T16 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
