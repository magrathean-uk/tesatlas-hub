# Brief REV-CX-M03-T21 - Codex review of the 1.4 route seam (read-only, one round)

## Context
- Repository: the Hub checkout `/Users/owner/dev/source/teslatlas-service/hub` (not your worktree). Branch `task/M03-T21-seam-into-1-4-route`, head 8cb9a7c; the M03-T21 commits are `efc4517..8cb9a7c` (M03-T11 to M03-T20 below it were reviewed already, last REV-CX-M03-T20 approved efc4517). Read with `git -C /Users/owner/dev/source/teslatlas-service/hub diff efc4517..8cb9a7c` and `git show 8cb9a7c:<path>`. Do not edit, build or run tests; the author's focused verify passed on 8cb9a7c.
- Criteria: the block "### M03-T21" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/` (the M03 milestone file); prior findings it closes: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M03-T19/result.md` if present; author result `/Users/owner/dev/source/teslatlas-service/.plan/work/M03-T21/result.md`.

## Task
- One question first: after a collection window, does a fresh and an existing App 1.4 client keep syncing and end with exactly the store's winning drives, charges and children, with no source-only pack reachable through the snapshot or changed-set resolvers? Then report only faults a real owner would hit (wrong or lost data, a stuck sync, a crash, an outside-reachable hole). Everything else goes under "For the backlog". One round only.

## Done when
- The RESULT summary starts with `verdict: approve | changes-required` and `reviewed: 8cb9a7c`; findings (at most 5, each with file and line) under `### Findings`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-CX-M03-T21

## RESULT REV-CX-M03-T21
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M03-T21/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M03-T21/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV-CX-M03-T21 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
