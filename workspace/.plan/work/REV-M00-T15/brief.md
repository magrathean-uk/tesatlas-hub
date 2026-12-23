# Brief REV-M00-T15 - review round 2 of M00-T15 (narrow)

## Context
- Repository `/Users/owner/dev/source/teslatlas-service/teslatlas-home-assistant`, detached at the head of `task/M00-T15-ha-pycache-test`; diff: `git diff main...HEAD`.
- Criteria: the block "### M00-T15" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M00-foundation.md`. Round 1: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M00-T15/result.md`.
- Orchestrator ruling on round 1's only NOT MET item: the author's `env -u PYTHONPYCACHEPREFIX` run was an extra diagnostic of the unrouted case, outside the change; the criterion "no routing variable unset" applies to the change. The routed verify runs in merge.sh, outside any sandbox, before the merge.

## Task
Judge the diff itself: does it unset, override or bypass any routing variable, weaken, skip or delete a test, or change runtime code? Confirm the fix addresses the routed cause, with `path:line`.

## Constraints
- Read-only; cite `path:line`.

## Done when
- summary starts `verdict: approve` or `verdict: changes-required`, then `reviewed: <head sha>`; the RESULT block is at most 25 lines.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-M00-T15

## RESULT REV-M00-T15
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/teslatlas-home-assistant/.plan/work/REV-M00-T15/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once; fold round notes into that one line.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/teslatlas-home-assistant) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/teslatlas-home-assistant/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone.
