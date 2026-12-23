# Brief P6i-B1 - the build that would be installed, now main 00c05d06 (with the outside review's 20 fixes): the same guest run again

## Context
- This repeats the run P6h, which passed at f92404c9 two hours ago: brief `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/P6h-M08-T25-guest-install-build.md` (read it first: its context, tasks 1 to 6 and constraints all apply here unless this brief says otherwise), result and notes in `/Users/owner/dev/source/teslatlas-service/.plan/work/P6h-M08-T25/`, table "Part 7" in `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T12/guest-proof.md`, scripts and evidence under `~/dev/machine/records/teslatlas/hub-evidence/M08-T25/guest-proof-f92404c9/` (reuse its scripts).
- The build to test is main at 00c05d06 of `/Users/owner/dev/source/teslatlas-service/hub` (pushed 18 Nov 03:29 GMT). Beside f92404c9 it holds the first batch of an outside review: 20 pull requests and one repair, 43 files, none of the Mac app. The ones that can change what this run sees: the catalogue paths are now admitted before every connection open (owner, mode, type, symbolic links, side files; `src/storage/db/store_opening.rs`), containing folders are flushed after path creation, the listeners have a resource policy (`src/api/server/connection_policy.rs`), a completed window close survives a restore, `status` no longer prints the current place. The lead plans one install of this build on the owner's Mac (DEC-200): this run is its gate. The old build is the one P6f, P6g and P6h used (`hub-build-172de47`).
- Lane label `prio-B1-guest`; export `DAY_LANE_NO_APP_TESTS=1` for your lane entries as P6h did; build from a frozen export into `/Volumes/4TB/dev/jobs/teslatlas-service/hub-build-00c05d06/`, never inside your read-only worktree.

## Task
1. to 5. As P6h's tasks 1 to 5, on this build: the build and its identity; H and H-r cold; the six Start presses and the `preflight` times; H2; E, F and A.
6. New, because of the path admission: before each hand-over and after it, record owner, group and mode of the data folder, of `hub.sqlite` and of its `-wal`, `-shm` and `-journal` files where they exist, as the old build left them and as the new build has them. Search the new service's log and the app's journal for a refusal that names an unsafe data folder or an unsafe SQLite file; none is expected, and one is a failed case: report its exact text.
7. New, because of the listener policy: in cases A and F note that the app's own control channel and the readiness and status answers behave as in P6h (same answers, no new refusal, no new delay above one second).
8. Add a table "Part 8" to `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T12/guest-proof.md` with the seen values beside Part 7's, and the same two plain lines as P6h plus a third: did any path admission or listener refusal appear. Evidence under `~/dev/machine/records/teslatlas/hub-evidence/B1/guest-proof-00c05d06/`.

## Constraints
- All of P6h's constraints, unchanged: Keychain only inside the guest; a dialog is a result, never kill a process that waits in one; on this Mac install nothing, start nothing, no launchctl for the Hub's labels, do not open or launch the built app on this Mac, no app tests on this Mac; no real Tesla sign-in, token or traffic; change no source; never mark a case passed that you did not see; the guest starts with `./vm-tart run --no-graphics --no-audio <lab-guest>` and is stopped and confirmed stopped at the end, also when you fail; never touch `macos27-base` or another project's guests.

## Done when
- Part 8 has seen values for every row of Part 7, the modes of point 6 and the three plain lines; the guest is stopped.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT P6i-B1

## RESULT P6i-B1
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/P6i-B1/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/P6i-B1/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label P6i-B1 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
