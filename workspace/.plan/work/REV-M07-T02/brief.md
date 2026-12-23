# Brief REV-M07-T02 - review M07-T02 (DEC-005 profile statuses, stale claims, signing-keys fix) before merge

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


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-M07-T02

## RESULT REV-M07-T02
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/REV-M07-T02/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
