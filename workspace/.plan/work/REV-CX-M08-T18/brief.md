# Brief REV-CX-M08-T18 - yes or no on the refusal of vehicle actions on main

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub`, frozen commit `3d6e4ea3` (branch `task/M08-T18-refuse-vehicle-actions`). Review `git diff 650be4f3..3d6e4ea3` (one commit, seven files). Read with `git show`, `git diff` and `git grep`; do not check out or switch branches. A Claude model (Opus) wrote it.
- Why it exists. The programme's rule is that the Hub sends no vehicle command at all. A review of the Fleet line found that a running service could still execute `control <action> --confirm`; that was fixed there (commit 4d4e825f, confirmed fixed by its reviewer). The same hole exists on main for the Legacy service, and main is what gets installed, so this commit ports the Legacy part to main: the command line refuses a vehicle action before it loads the configuration, and the resident control socket's Legacy executor refuses as its first statement. The Fleet executor's refusal stays on the Fleet line. Task note: `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T18/start.md`. The writer's survey of every caller of the send functions: `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T18/notes.md`. Claims to be checked, not trusted.
- Reported executing results at 3d6e4ea3: six library tests of the control path including `m09_t19_the_legacy_service_refuses_every_vehicle_action_inside_an_open_window`; the command-line test `legacy_hub_refuses_every_vehicle_action_at_the_command_line`; nine binary control tests; Clippy with -D warnings; the layout, provenance and name-policy gates.

## Task
1. Is every vehicle action (every mapped action and wake) refused before any token is read and before anything is sent, at the command line and in the running Legacy service, inside an open collection window too?
2. Check the caller survey line by line against the code at 3d6e4ea3: is there any reachable caller of a send function for a vehicle action that the survey misses (another verb, the operator channel, the API server, a test double left reachable in production builds, a feature flag)?
3. Does the open-window test drive the real path of a running service and assert that nothing was sent, and can it fail for the fault it names?
4. Is anything else changed that should not be: reads, polling, the live stream, the receipts of refused actions, the answer codes that the Mac app parses?

Answer yes or no. Blocking means: a vehicle command can still be sent from main. Anything else is a note, three at most, each with path:line.

Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M08-T18/findings.md`.

## Constraints
- Read-only except that folder. No builds, tests, git writes or network. No Keychain access of any kind (never run `security`).
- This is the one yes or no for this change.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: 3d6e4ea3`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-CX-M08-T18

## RESULT REV-CX-M08-T18
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M08-T18/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M08-T18/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV-CX-M08-T18 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
