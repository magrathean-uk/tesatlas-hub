# Brief REV-M07-T03 - review M07-T03 (Home Assistant on the served hub-http-v1@1.3.0) before merge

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


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-M07-T03

## RESULT REV-M07-T03
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/teslatlas-home-assistant/.plan/work/REV-M07-T03/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/teslatlas-home-assistant) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/teslatlas-home-assistant/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
