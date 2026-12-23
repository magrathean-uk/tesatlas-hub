# Brief REV2-CX-M08-T12A - yes or no on the repaired Hub rename migrations at b515df71

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub`, frozen commit `b515df71` (branch `task/M08-T12-hub-rename`). Its base is main `172de47` (the merge-base): review `git diff 172de47..b515df71` only. Read with `git show`/`git grep`; do not check out or switch branches.
- Your review of the earlier head a58ae00: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M08-T12A/findings.md` (three blocking, five should-fix, one note, and the lead's rulings at the end). The branch was rebased onto a newer main since, so compare by finding, not by commit.
- The writer's result: `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T12/result.md` (claims to be checked, not trusted). Executing results at b515df71: `cargo check --locked --tests`, Clippy with -D warnings, 87 focused Rust tests and AppKit `HubRenameMigrationTests` pass.
- This is the one yes-or-no round after the repair: judge findings 1 to 8 against the code, and name only a new blocking defect the repair itself introduces. Not a fresh review. Blocking means an upgrading owner could lose data, a login, pairing or a backup password, or be left with a Hub that does not start.

## Task
1. For each of findings 1 to 8: fixed or not, with path:line evidence at b515df71.
2. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M08-T12A/findings.md`.

## Constraints
- Read-only except that folder. No builds, tests, git writes or network. No Keychain access of any kind (never run `security`).

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: b515df71`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV2-CX-M08-T12A

## RESULT REV2-CX-M08-T12A
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M08-T12A/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M08-T12A/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV2-CX-M08-T12A -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
