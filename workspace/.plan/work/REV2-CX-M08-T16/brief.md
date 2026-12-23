# Brief REV2-CX-M08-T16 - yes or no on the repaired hand-over readiness fix at 9428561d

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub`, frozen commit `9428561d` (branch `task/M08-T16-handover-readiness`). This round covers the repair only: `git diff c73399b3..9428561d` (two commits: Rust in `src/platform/name_migration/cli.rs`, `src/platform/macos_launch_agent.rs` and their tests, doc comments in `hand_over.rs`; Swift in `HubRenameMigration.swift` and its tests). Read with `git show`, `git diff` and `git grep`; do not check out or switch branches.
- Your review of c73399b3: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M08-T16/findings.md` (B1, S1, S2, S3, notes). What the writer was told: `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T16/repair.md`. The writer's result: `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T16/result.md`. Claims to be checked, not trusted.
- A lab-guest run of the earlier head c73399b3 with the real builds (`/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T12/guest-proof.md`, Part 3) passed its five cases and showed two things the lead wants your reading of in the repaired code:
  - every first hand-over took about 31 seconds, because the job was bootstrapped and then at once restarted with `kickstart -k`, which launchd held back for its 30-second throttle;
  - after a successful Try Again the app finished launching with no window until it was opened again.
- Reported executing results at 9428561d: 80 `name_migration` and 57 `macos_launch_agent` library tests, 16 of 16 `HubRenameMigrationTests`, Clippy with -D warnings and the repository gates pass. A lab-guest rerun at this commit is in progress and is not yours to settle.

## Task
1. B1: is every wait on the confirmation now bounded from the caller's side, in the Rust step and in the app, with nothing killed or signalled, and with the note, the earlier LaunchAgent file and the service left as they are at the limit? Can any call the step makes (the start, the probe, the reload, the checks) still block past the limit? What does a Try Again do while an earlier run is still alive?
2. S2: an already serving current job is not restarted; a job that is not serving is. Follow the fresh hand-over (the current job was never loaded): after the bootstrap, does the code restart the job it has just started before that job has had time to serve, and so meet the 30-second throttle again? Say what the sequence of launchd requests is in that case.
3. S3: the reload when the loaded job's program differs from the installed one. Can it unload a job and then fail to load the new one, leaving no service; what does the owner see then; does it act only in that case?
4. S1: the comments, names and the new test claim only what is checked.
5. The app after Try Again: on a successful second run, does the app go on to show its main window, in the code as it is at 9428561d?
6. Anything the earlier reviews established that this repair weakens (the claim fence, the earlier service stopped before data moves, the earlier LaunchAgent file removed only after the start is confirmed, no Keychain call added, a late helper never killed).

Blocking means: an upgrading owner could lose data, a login, pairing or a backup password; be left with a Hub that does not start or an app that does not open; or have collection run outside a window. Anything else is a note, five at most.

Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M08-T16/findings.md`.

## Constraints
- Read-only except that folder. No builds, tests, git writes or network. No Keychain access of any kind (never run `security`).
- This is the one yes or no for this fix. It is not a fresh review.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: 9428561d`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV2-CX-M08-T16

## RESULT REV2-CX-M08-T16
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M08-T16/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M08-T16/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV2-CX-M08-T16 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
