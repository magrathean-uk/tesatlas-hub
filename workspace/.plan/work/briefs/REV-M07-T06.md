# Brief {{TASK_ID}} - review the App v7 H1 frozen contract (M07-T06)

## Context
- Placement: the workspace checkout, in place, read-only except `{{WORK_DIR}}/`. Hub, read-only: `/Users/owner/dev/source/teslatlas-service/hub`; the contract is frozen at `1a5eeb8042d111ac9bf65a1225950d70d0abcb91` (read with `git -C ... show 1a5eeb8:<path>`).
- Contract: `/Users/owner/dev/source/teslatlas-service/.plan/work/M07-T06/contract.md`, with evidence in `evidence.md` beside it. Criteria: the block "### M07-T06" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M07-clients.md`, and DEC-005 and DEC-003 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`.
- The writer was Claude Opus. You are the other family. The App team builds against this document alone, so errors are expensive.

## Task
1. Recompute every fixture sha256 the contract lists at `1a5eeb8`. Confirm that the required set is complete for `hub-http-v1@1.3.0` and `hub-sync-v1@1.4.0`, including which `hub-sync-v1@1.3.0` files 1.4.0 really inherits (`openapi`, profile references, `src/api/server/hub_sync_14.py`-style selectors or their Rust equivalents).
2. Check every token rule (30-day sliding expiry, 180-day maximum, 24 h grace, self-revoke, logout as self-revoke plus discard), and every page and cursor rule, against the cited file:line.
3. The H1 gap statement matches DEC-005. The change procedure is sound: what needs a new revision, and how the App detects a revision change.
4. Judge the writer's inference about re-bootstrapping after 422 `unknown_base_receipt`. If the code shows the real recovery path, cite it.

## Constraints
- Read-only everywhere except `{{WORK_DIR}}/`. No builds, no git writes. Quote no secrets.

## Done when
- `{{WORK_DIR}}/findings.md` exists. The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: contract.md sha256 <value>`.


## Round 2 (last review round)
- The writer fixed F1 to F4 (`/Users/owner/dev/source/teslatlas-service/.plan/work/M07-T06/fix-log.md`); your round-1 findings are kept as `findings-r1.md`. Confirm each fix against the cited code at `1a5eeb8`, and check only the changed contract lines for new defects. Rewrite `{{WORK_DIR}}/findings.md`.
