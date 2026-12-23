# Brief {{TASK_ID}} - review M07-T02 (DEC-005 profile statuses, stale claims, signing-keys fix) before merge

## Context
- Placement: read-only, detached at commit `edfaa05` on `task/M07-T02-profile-statuses` in the hub repository (public). Base: `main` at `fdf932b`.
- Criteria: the block "### M07-T02" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M07-clients.md`; DEC-005 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`; the verdicts and items in `/Users/owner/dev/source/teslatlas-service/.plan/work/M07-T01/decision.md` (section 1 statuses, section 3 items 1 to 9 and 11 to 13).
- Writer evidence: `/Users/owner/dev/source/teslatlas-service/.plan/work/M07-T02/result.md`, `notes.md` and `evidence.md`. Outside the sandbox the coordinator ran `cd protocol && tools/check`: 361 unit tests OK, conformance 65 PASS, 0 FAIL.
- The writer was Codex. You are the other family; this is Tier A (signing keys and schemas).

## Task
1. Check each status field, discovery constant and selector against section 1, and each item 1 to 9 and 11 to 13 against its fix.
2. Signing keys: the 1.4.0 `fixture-signing-keys.json` and `signing-keys.schema.json` changes fix the mismatch without weakening verification, without introducing a real key, and agree with what the server serves (`src/api/**`, `src/sync/**`).
3. Frozen bytes: no byte of `hub-http-v1@1.2.0` changed. List every changed file under `protocol/profiles/` and say whether each change is metadata DEC-005 requires or a contract change. Check that no file whose digest `src/sync/hub_pack.rs` or any test pins has changed, or that the pin moved with it.
4. `src/api/public_query.rs`: confirm the change is correct and limited to the decision.
5. No source-project name and no secret is introduced.

## Constraints
- Read-only. No builds, no git writes. Quote no secrets.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: edfaa05`.
- The findings cover steps 1 to 5, each met or not met, with file:line for every required change.
