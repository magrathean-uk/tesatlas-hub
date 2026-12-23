# Brief REV2-CX-M06-T06 - review the landed backup line (M06-T06) at Hub main f0d1703

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub`, frozen commit `f0d1703` (Hub main). Read with `git show f0d1703:<path>` and `git grep ... f0d1703`; do not check out or switch branches.
- Criteria: the M06 Definition of Done and the blocks "### M06-T01" to "### M06-T04", "### M06-T08" to "### M06-T11", "### M06-T14" to "### M06-T16" and "### M06-T18" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M06-backups.md`; the Backups decision in `/Users/owner/dev/source/teslatlas-service/.plan/archive/MASTER_PLAN.md`; DEC-095, DEC-098 and DEC-070/071 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`.
- Earlier reviews: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M06-T01/result.md` (at c43530f) and `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M06-T06/result.md` (at cf4b2e6). Say for each of their blocking findings whether it is closed at f0d1703.
- Out of scope: the Keychain password and password source (M06-T12, M06-T13, M06-T17) are not on main; do not review them, but flag anything on main that would break when they land.

## Task
1. Tier A review (secrets and crypto) for correctness within that scope; skip style. Focus: generation authentication, secret exclusion, restore cannot resurrect revoked access, schedule and device list, password handling on disk, Finder metadata tolerance, failure paths leave no partial state.
2. Rule 1: flag anything that looks copied or adapted from another project, or an attribution marker other than the DEC-072 Tesla Auth exception.
3. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M06-T06/findings.md`: numbered findings, blocking or non-blocking, with path:line and the required fix, then the closure table. Write no code.

## Constraints
- Read-only except `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M06-T06/`. No builds, no test runs, no git writes, no network.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: f0d1703`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV2-CX-M06-T06

## RESULT REV2-CX-M06-T06
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M06-T06/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M06-T06/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV2-CX-M06-T06 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
