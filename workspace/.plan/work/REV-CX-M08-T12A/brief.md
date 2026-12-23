# Brief REV-CX-M08-T12A - review the Hub rename migrations (part A) at a58ae00

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub` (public), frozen commit `a58ae00` (branch `task/M08-T12-hub-rename`, five commits). Its base is `274bdb6`: review `git diff 274bdb6..a58ae00` only (49 files, about 2600 added lines). Read with `git show`/`git grep`; do not check out or switch branches.
- What it is: the product is being renamed from the old spelling to Tesatlas (decision `## DEC-160` in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`, read that entry only). Part A adds only the code that lets an installed Hub survive the later scripted name swap: module `src/platform/name_migration/` and `macos/TeslatlasHubApp/TeslatlasHubApp/HubRenameMigration.swift`, plus single-line hooks. It is written to do nothing until the swap changes the current names. The swap itself (part B) is not in this diff.
- The writer's result, inventory and notes: `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T12/result.md`, `inventory.md`, `notes.md` (claims to be checked, not trusted). Executing results at a58ae00: `cargo check --locked --tests` pass; focused Rust tests 59 passed; AppKit `HubRenameMigrationTests` pass.
- The App's own rename failed review twice on this kind of code; the defect classes found there are in `/Users/owner/dev/source/teslatlas-service/app/.plan/work/REV-M05-T10/findings.md` and `/Users/owner/dev/source/teslatlas-service/app/.plan/work/REV2-M05-T10/findings.md`. Check this diff against those classes.
- The author is Claude; you are the other-vendor reviewer. This is the one review round: list every defect class now. Correctness only, no style.

## Task
1. For each migration, judge it with the old state present, on a second launch, when interrupted mid-way, and when both old and new exist: the data, window-claim, log and cache folder moves and the `config.toml` path rewrite; the LaunchAgent label hand-over (can the service be left stopped, or two services run against one data folder; is a deliberately stopped Hub left stopped); the Keychain copy of the backup password item and the window anchors (can a credential be removed before the copy is stored and read back; does a failed or locked Keychain ever fail a working load or latch a failure); the app settings domain copy; environment variable fallbacks; the wire side (old and new discovery path, request headers and change-set format both accepted, so a paired App that still sends the old spelling keeps working).
2. Does anything in the diff change behaviour BEFORE the swap (it should be inert now)? Does any hook run before the device or Keychain is available and treat that as failure?
3. The writer kept all crypto domain strings in the old spelling because renaming them would break stored logins, pairing and existing backups. Confirm from the code that this is true, with one example each.
4. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M08-T12A/findings.md`: numbered findings with severity (blocking / should-fix / note), path:line, the concrete failure scenario and the smallest fix. Blocking means an upgrading owner could lose data, a login, pairing or a backup password, or be left with a Hub that does not start.

## Constraints
- Read-only except that folder. No builds, tests, git writes or network. No Keychain access of any kind (never run `security`).

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: a58ae00`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-CX-M08-T12A

## RESULT REV-CX-M08-T12A
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M08-T12A/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M08-T12A/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV-CX-M08-T12A -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
