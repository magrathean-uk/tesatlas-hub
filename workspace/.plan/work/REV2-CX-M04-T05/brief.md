# Brief REV2-CX-M04-T05 - yes or no on the M04-T08 repair at b8e132e

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub`, frozen commit `b8e132e` (branch `task/M04-T08-collection-review-repair`, three commits on main f0d1703: 56e7a9a, 12c1ec4, b8e132e). Read with `git show`/`git grep` at that commit; review `git diff f0d1703..b8e132e` only; do not check out or switch branches.
- Your earlier review: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M04-T05/findings.md` (findings 1 to 3 blocking). The writer's report: `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M04-T08/result.md` (verify passed at b8e132e: collector 693, hub_pack 69, credential 361 tests).
- DEC-131: this is the one yes-or-no round after the repair.

## Task
1. For each of findings 1 to 3: fixed or not, with path:line evidence; and any new blocking regression the repair introduced within the M04 scope (window fence, one tick transaction, pack cleanup, write guards).
2. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M04-T05/findings.md`.

## Constraints
- Read-only except that folder. No builds, tests, git writes or network.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: b8e132e`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV2-CX-M04-T05

## RESULT REV2-CX-M04-T05
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M04-T05/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M04-T05/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV2-CX-M04-T05 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
