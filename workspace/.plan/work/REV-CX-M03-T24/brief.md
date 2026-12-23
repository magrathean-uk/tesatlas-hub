# Brief REV-CX-M03-T24 - review the one-transaction window rebind at 93fb0d5

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub`, frozen commit `93fb0d5` (branch `task/M03-T24-one-transaction-rebind`, two commits on main f0d1703: ca34694, 93fb0d5). Read with `git show`/`git grep` at that commit; review `git diff f0d1703..93fb0d5` only. Do not check out or switch branches.
- Criteria: the block "### M03-T24" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M03-import.md`; DEC-150, DEC-151 and DEC-103 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`; the earlier reviews `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M03-T23/result.md` and `REV2-CX-M03-T23/result.md`; the writer's notes `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M03-T24/notes.md` and result.md.
- hub-sync-v1@1.4.0 is frozen for App v7: no wire change beyond the 406 for a 2.1-only requested range.

## Task
1. Correctness within that scope; skip style. Focus: an interruption at any step leaves either the old window lineage or the complete new one, never a retired lineage without its seam; the seam planned against the uncommitted rebind equals what is published; the rolled-back planning transaction leaves no trace; the frozen prior copy (about 12 million state digests on the owner's history, in $TMPDIR) is correct, bounded in memory and cleaned up on every path; the SQLite write lock is not held longer than before in a way that blocks the collector's windows; `stage_rebound_seam_in_transaction` cannot drift from `import_seam_ahead_of_packs` in a harmful way; the 2.1-only range answer; the file splits change no behaviour.
2. Rule 1: flag anything that looks copied or adapted from another project.
3. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M03-T24/findings.md`: numbered findings, blocking or non-blocking, path:line, failure scenario, required fix.

## Constraints
- Read-only except `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M03-T24/`. No builds, no tests, no git writes, no network.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: 93fb0d5`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-CX-M03-T24

## RESULT REV-CX-M03-T24
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M03-T24/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M03-T24/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV-CX-M03-T24 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
