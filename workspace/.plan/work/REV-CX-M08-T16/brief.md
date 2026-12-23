# Brief REV-CX-M08-T16 - the one review of the hand-over readiness fix at c73399b3

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub`, frozen commit `c73399b3` (branch `task/M08-T16-handover-readiness`). Review `git diff 1ac8196a..c73399b3` (two commits: `src/platform/name_migration/cli.rs` and its tests, a new `installed_config_path` in `src/platform/macos_launch_agent.rs`, a doc comment in `HubRenameMigration.swift`, and `HubRenameMigrationTests.swift`). Read with `git show`, `git diff` and `git grep`; do not check out or switch branches.
- The fault it fixes: after the rename, the hand-over waited for ten consecutive HTTP 200 "ready" answers within five seconds. A Hub with a car answers 503 `collector_absent` between collection windows, which is normal, so the renamed app stopped on an alert at every start and never opened. Evidence from a lab guest: `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T12/guest-proof.md` (Part 2) and `/Users/owner/dev/source/teslatlas-service/.plan/work/P6b-M08-T12/notes.md`.
- The fix: the hand-over confirms its start with the binary's own `serving-check` verb against the configuration path the current LaunchAgent names, waiting up to 45 seconds; `between_windows` counts as started, every other reason is refused and shown; the earlier LaunchAgent file and the hand-over note are kept until the start is confirmed. Writer's result: `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T16/result.md`. Claims to be checked, not trusted.
- You reviewed the rename's migrations twice. What those reviews established must still hold: the host claim fence, the earlier service stopped before data moves, the earlier LaunchAgent file removed only after the current start is confirmed, no Keychain call added, a late `security` helper never killed.
- Reported executing results at c73399b3: 74 `name_migration` library tests (4 new), 14 of 14 `HubRenameMigrationTests`, Clippy with -D warnings and the repository gates pass. In those tests `serving-check` is played by stand-in scripts; a lab-guest rerun with the real verb is in progress and is not yours to settle.

## Task
1. Is the start confirmed correctly: which process and which configuration `serving-check` is run against, whether it can confirm a different or stale Hub (the earlier service still running, another data folder, a configuration path taken from a file an attacker or a crash could have left), and whether every outcome of the verb (each reason, a non-zero exit, a hang, a missing binary, unreadable output) maps to the right one of "started" and "refused".
2. The wait: its bound, what happens at the bound, whether anything is killed, and what state is left for the next start (the note, the earlier LaunchAgent file, the service).
3. Recovery: a Hub left by 1ac8196a in the failed state (moved, running under the current label, earlier LaunchAgent file present, note present) completes at the next start without moving data twice or stopping a service it should not.
4. Inside an open window: the hand-over's own restart and the 45-second wait cannot leave the window's collector stopped, lose the window, or collect outside it.
5. Anything the earlier reviews established that this diff weakens.
6. The tests: do they prove what they claim, given that the verb is a stand-in.

Report blocking defects, then at most five should-fix items, then at most three notes. Blocking means: an upgrading owner could lose data, a login, pairing or a backup password; be left with a Hub that does not start or an app that does not open; or have collection run outside a window. Every item needs path:line at the frozen commit and the concrete sequence. No style points.

Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M08-T16/findings.md`.

## Constraints
- Read-only except that folder. No builds, tests, git writes or network. No Keychain access of any kind (never run `security`).
- This is the one review of this fix: list every defect now.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: c73399b3`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-CX-M08-T16

## RESULT REV-CX-M08-T16
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M08-T16/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M08-T16/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV-CX-M08-T16 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
