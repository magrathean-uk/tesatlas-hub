# Brief P6j-FINAL - the build that would be installed: tonight's final main, the same guest run a third time

## Context
- This repeats the runs P6h (f92404c9, Part 7) and P6i (00c05d06, Part 8) on tonight's final main, the commit named in your dispatch line (the frozen commit of your worktree). Read the brief of P6i first, `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/P6i-B1-guest-install-build.md`, and through it P6h's: their context, tasks and constraints all apply here unless this brief says otherwise. Results and notes: `/Users/owner/dev/source/teslatlas-service/.plan/work/P6i-B1/` and `P6h-M08-T25/`; tables "Part 7" and "Part 8" in `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T12/guest-proof.md`; scripts and evidence of P6i under `~/dev/machine/records/teslatlas/hub-evidence/B1/guest-proof-00c05d06/` (reuse its scripts).
- What this build adds to 00c05d06: the dependency update (rusqlite 0.41.0 with the bundled SQLite 3.54.0, the zstd crates), so the new service opens a store that the old build's SQLite wrote; and the Start check moved to a module that every platform compiles, with no intended change on macOS. The lead plans one install of exactly this build on the owner's Mac (DEC-200): this run is its gate. The old build is the one the earlier runs used (`hub-build-172de47`).
- Lane label `prio-final-guest`; export `DAY_LANE_NO_APP_TESTS=1` for your lane entries; build from a frozen export into `/Volumes/4TB/dev/jobs/teslatlas-service/hub-build-<the first eight characters of the commit>/`, never inside your read-only worktree.

## Task
1. to 7. As P6i's tasks 1 to 7 on this build: the build and its identity; H and H-r cold; the six Start presses and the `preflight` times; H2; E, F and A; the modes of the store's files before and after; the refusal search; the listener answers.
8. New, because of the library update: after the first hand-over, confirm that the new service reads and writes the store the old build wrote: `status`, one window opened and closed with the lab's stand-in as the earlier parts did if they did, or else the smallest write the cases already make; then `doctor` (or the store check the earlier parts used) reports the store sound. Record the SQLite version the new service reports if a verb or log line states it.
9. New, because P6i saw two slow starts (launch to "serve starting" 4.9 s and 10.1 s, against 1.2 s in P6h): for every cold start in this run record the split: app launch, service process start, "serve starting", listener bound, first `serving` answer. If the service's log or a sample shows what it waits for before "serve starting" (for example a device flush of the data folder, new with 00c05d06's lifetime lock change), name it with its duration. Run H-r a third time if two cold hand-overs differ by more than five seconds.
10. Add a table "Part 9" to `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T12/guest-proof.md` with the seen values beside Part 8's, the three plain lines of P6i, and a fourth: does the new service work on the old build's store with the new SQLite. Evidence under `~/dev/machine/records/teslatlas/hub-evidence/FINAL/guest-proof-<commit>/`.

## Constraints
- All of P6h's and P6i's constraints, unchanged (Keychain only inside the guest; a dialog is a result, never kill a process that waits in one; on this Mac install nothing, start nothing, no launchctl for the Hub's labels, do not open or launch the built app, no app tests; no real Tesla sign-in, token or traffic; change no source; never mark a case passed that you did not see; `./vm-tart run --no-graphics --no-audio <lab-guest>`, stopped and confirmed stopped at the end, also when you fail; never touch `macos27-base` or another project's guests).

## Done when
- Part 9 has seen values for every row of Part 8, the splits of point 9 and the four plain lines; the guest is stopped.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT P6j-FINAL

## RESULT P6j-FINAL
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/P6j-FINAL/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/P6j-FINAL/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label P6j-FINAL -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
