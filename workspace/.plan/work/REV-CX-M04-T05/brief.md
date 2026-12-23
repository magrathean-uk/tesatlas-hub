# Brief REV-CX-M04-T05 - review the collection changes (M04-T05) at Hub main f0d1703

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub`, frozen commit `f0d1703` (Hub main). Read it with `git show`/`git grep` at that commit; do not check out or switch branches.
- Criteria: the blocks "### M04-T01", "### M04-T02", "### M04-T03", "### M04-T06" and "### M04-T07" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M04-collection.md`, and the M04 Definition of Done at the top of that file. Decisions: DEC-070 and DEC-071 (rule 1: own code only), and any DEC naming collection windows, the egress gate, Legacy or Fleet, in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`.
- An earlier review of M04-T01 alone (`.plan/work/REV-M04-T01/result.md`, at 8e15c1c) required changes; check that each of its six findings is closed at f0d1703, and say which are not.

## Task
1. Correctness within the M04 scope; skip style. Focus: no collector entry, restart path, retry, scheduler wake-up or background task can take the lease, write, or send to Tesla without first asking the window's egress gate; no path enables polling after a Legacy failure or collects outside a window; delivery and restart do not lose or duplicate rows; failed publications leave no pack files behind; the Mac app shows login, credential state and window truthfully.
2. Rule 1: flag anything that looks copied or adapted from another project, or an attribution marker.
3. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M04-T05/findings.md`: numbered findings, each blocking or non-blocking, with path:line and the required fix. Write no code.

## Constraints
- Read-only except `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M04-T05/`. No builds, no test runs, no git writes. No network.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: f0d1703`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-CX-M04-T05

## RESULT REV-CX-M04-T05
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M04-T05/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M04-T05/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV-CX-M04-T05 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
