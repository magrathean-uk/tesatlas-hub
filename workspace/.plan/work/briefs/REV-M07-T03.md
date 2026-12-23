# Brief {{TASK_ID}} - review M07-T03 (Home Assistant on the served hub-http-v1@1.3.0) before merge

## Context
- Placement: read-only, detached at `63c764b` on `task/M07-T03-served-profile` in the teslatlas-home-assistant repository (public). Base: `main` at `889e47f`.
- Criteria: the block "### M07-T03" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M07-clients.md`; DEC-005; item 10 of `/Users/owner/dev/source/teslatlas-service/.plan/work/M07-T01/decision.md` section 3. Writer evidence: `.plan/work/M07-T03/result.md`, `notes.md` and `evidence.md`. Its verify passed: pytest 332 passed and 2 skipped (main and floor groups), ruff clean.
- The writer was Codex. You are the other family.

## Task
1. `PROFILE_ID`, every sent header or query, and every parsed response follow `hub-http-v1@1.3.0`. The bundled 1.3.0 profile is byte-identical to the hub's (`/Users/owner/dev/source/teslatlas-service/hub/protocol/profiles/hub-http-v1/1.3.0/` at `1a5eeb8`), and `SHA256SUMS` matches.
2. `compatibility/hub.json` (profile, hash, `test_receipt_paths`) is correct and every path exists. The docs named in item 10 are updated.
3. The inventory change (32 to 64 members) keeps the retired 1.0.0 bundle intact and changes nothing else in the inventory rules.
4. No live Hub or Tesla call, no secret, no source-project name.

## Constraints
- Read-only, no builds, no git writes.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: 63c764b`, with file:line for each finding.


## Round 2 (last review round)
- Review commit `ecd5318` (writer round 3) on the same branch. Your round-1 findings F1 to F6 are in `.plan/work/REV-M07-T03/result-r1.md`. F4 was fixed on the workspace side: `.plan/work/M07-T03/evidence.md` is now tracked. Confirm each finding is fixed, and check only the changed lines for new defects. The summary's `reviewed:` line names `ecd5318`.
