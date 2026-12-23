# Brief REV2-CX-M08-T10 - yes or no on the repaired Hub app pre-beta batch at 61f74cc

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub`, frozen commit `61f74cc` (branch `task/M08-T10-hub-app-prebeta`). Its base is `40ab5af` (the merge-base with main): review `git diff 40ab5af..61f74cc` only. Read with `git show`/`git grep` at that commit; do not check out or switch branches.
- Your review of the earlier head: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M08-T10/findings.md` (12 findings, with the lead's rulings at the end). Finding 1 was an artefact of the base I gave you then (the branch had been cut before the credential fence merged); the branch is now rebased, so confirm only that the diff above touches nothing under `src/auth`, `src/storage` or `src/collection`.
- The writer's result and evidence: `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T10/result.md` and `evidence.md` (claims to be checked, not trusted). Executing results at 61f74cc: `cargo check --locked --tests`, AppKit `HubControllerTests` and `HubDiagnosticsPresentationTests` pass; focused Rust tests 27 passed.
- Criteria: block "### M08-T10" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M08-beta-acceptance.md`.
- This is the one yes-or-no round after the repair: judge findings 2 to 12 against the diff, and name only a new blocking defect the repair itself introduces. Not a fresh review.

## Task
1. For each of findings 2 to 12: fixed or not, with path:line evidence. Pay attention to the two new pieces the repair added: the hidden `serving-check` verb (can it be used to learn anything or change anything without the same authority as the other operator verbs; does "serving but not ready" let Import or Pair report success wrongly) and the on-disk recovery record for Import History (written before the pause, finished at next launch: can a stale or tampered record start or stop the service wrongly).
2. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M08-T10/findings.md`.

## Constraints
- Read-only except that folder. No builds, tests, git writes or network. No Keychain access of any kind (never run `security`).

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: 61f74cc`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV2-CX-M08-T10

## RESULT REV2-CX-M08-T10
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M08-T10/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M08-T10/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV2-CX-M08-T10 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
