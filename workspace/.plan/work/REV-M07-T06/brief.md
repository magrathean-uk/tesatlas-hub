# Brief REV-M07-T06 - review the App v7 H1 frozen contract (M07-T06)

## Context
- Placement: the workspace checkout, in place, read-only except `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M07-T06/`. Hub, read-only: `/Users/owner/dev/source/teslatlas-service/hub`; the contract is frozen at `1a5eeb8042d111ac9bf65a1225950d70d0abcb91` (read with `git -C ... show 1a5eeb8:<path>`).
- Contract: `/Users/owner/dev/source/teslatlas-service/.plan/work/M07-T06/contract.md`, with evidence in `evidence.md` beside it. Criteria: the block "### M07-T06" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M07-clients.md`, and DEC-005 and DEC-003 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`.
- The writer was Claude Opus. You are the other family. The App team builds against this document alone, so errors are expensive.

## Task
1. Recompute every fixture sha256 the contract lists at `1a5eeb8`. Confirm that the required set is complete for `hub-http-v1@1.3.0` and `hub-sync-v1@1.4.0`, including which `hub-sync-v1@1.3.0` files 1.4.0 really inherits (`openapi`, profile references, `src/api/server/hub_sync_14.py`-style selectors or their Rust equivalents).
2. Check every token rule (30-day sliding expiry, 180-day maximum, 24 h grace, self-revoke, logout as self-revoke plus discard), and every page and cursor rule, against the cited file:line.
3. The H1 gap statement matches DEC-005. The change procedure is sound: what needs a new revision, and how the App detects a revision change.
4. Judge the writer's inference about re-bootstrapping after 422 `unknown_base_receipt`. If the code shows the real recovery path, cite it.

## Constraints
- Read-only everywhere except `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M07-T06/`. No builds, no git writes. Quote no secrets.

## Done when
- `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M07-T06/findings.md` exists. The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: contract.md sha256 <value>`.


## Round 2 (last review round)
- The writer fixed F1 to F4 (`/Users/owner/dev/source/teslatlas-service/.plan/work/M07-T06/fix-log.md`); your round-1 findings are kept as `findings-r1.md`. Confirm each fix against the cited code at `1a5eeb8`, and check only the changed contract lines for new defects. Rewrite `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M07-T06/findings.md`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-M07-T06

## RESULT REV-M07-T06
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M07-T06/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
