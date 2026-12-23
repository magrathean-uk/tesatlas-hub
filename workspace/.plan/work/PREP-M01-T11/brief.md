# Brief PREP-M01-T11 - prepare V2 completion: interface sheet and writer briefs (M01-T11; DEC-039)

## Context
- Placement: the workspace checkout, in place. Lab: `/Volumes/4TB/dev/lab/teslatlas-v7` (LAB); `M2 = LAB/v7/G2-4/M2-prep`.
- Criteria: the blocks "### M01-T11" and "### M01-T12" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M01-goal2-parts.md`; DEC-039 in `.plan/DECISIONS.md`; the V2 row of `M2/part-checklist.md` (68 focused tests; key lists in `M2/part-V2/v2a/brief-final.md` and `v2b/brief-final.md`).
- Spec: C10 r11, `M2/part-V1/m2v1g/inputs/C10-spec-r11.md`, the V2 part, with its V1-to-V2 split (sections 2 and 2.1). V2 history: `M2/part-V2/**` (briefs, fix1 and fix2, reviews). V1 seams owed to V2: section 2 of `M2/part-V1/m2v1g/interface-sheet.md`.
- Re-base analysis: `/Users/owner/dev/source/teslatlas-service/.plan/work/PREP-M01-T04/analysis.md` (V2 deltas; the phase-2 build makes the writer mirrors after V1 is accepted).
- V1 base: the snapshot `M2/part-V1/m2v1g/round-1/snapshot` is provisional. V1 round 8 is changing the Legacy and Fleet constructors to take the vault (review finding 4), and logs those changes under `api_changes_for_v2` in `/Users/owner/dev/source/teslatlas-service/.plan/work/M01-T02/report.json` once it finishes. Mark every V1 interface that this may change as provisional.
- You are the dirty-side preparer, in a separate context. You write no V2 code.

## Task
1. Write the V2 interface sheet at `M2/part-V2/sheet/interface-sheet.md`:
   - what V2 must deliver (entry paths, sign-out, status, logging) per C10's V2 part;
   - the V1, E, K, S and M interfaces it builds on;
   - every one of the 68 tests with its exact selector and what it proves;
   - the files each mirror may edit;
   - the lessons of earlier V2 rounds and reviews, as behaviour requirements.

   Quote no removed code and no code from earlier V2 rounds.
2. Write the writer brief `.plan/work/briefs/M01-T11.md` in the Plan Creator format (see `.plan/work/briefs/M01-T02.md`), covering both mirrors (one Codex writer per mirror). It must cover:
   - literal paths in every command (DEC-012);
   - builds through `run-mirror.sh` under the heavy-build lock;
   - day rules;
   - logs to `M2/part-V2/logs/<round>/log.txt`;
   - cwd placement (DEC-039 item 4);
   - the two-approach limit;
   - the RESULT block.

   List the `PLAN_CODEX_EXTRA_WRITABLE` roots.
3. Write the review brief `.plan/work/briefs/REV-M01-T11.md`, modelled on `.plan/work/briefs/REV-M01-T02.md`, with the V2 review lens from the checklist.

## Constraints
- Write only `M2/part-V2/sheet/**`, the two briefs and `/Users/owner/dev/source/teslatlas-service/.plan/work/PREP-M01-T11/`. No mirror changes, no builds, no git writes. Use `python3 -I -B` with PYTHONDONTWRITEBYTECODE=1.

## Done when
- The sheet and both briefs exist. Prove the sheet quotes no code: run `/Users/owner/dev/source/teslatlas-service/.plan/work/CHK-M05-T02/nocode_check.py`'s method against the V2 hub files, or an equivalent check, and record the result in `/Users/owner/dev/source/teslatlas-service/.plan/work/PREP-M01-T11/evidence.md`. The RESULT gives the test count per mirror and every provisional V1 interface.


## Round 2 (finish; round 1 ran out of turns)
- Round 1 wrote `M2/part-V2/sheet/interface-sheet.md`, `.plan/work/briefs/M01-T11.md` and `.plan/work/briefs/REV-M01-T11.md`, and started a no-code check under `/Users/owner/dev/source/teslatlas-service/.plan/work/PREP-M01-T11/nocode` and `/Users/owner/dev/source/teslatlas-service/.plan/work/PREP-M01-T11/tools`. Do not rewrite them unless a check below fails.
- Finish:
  1. Run the no-code check of the sheet against the V2 hub files of both mirrors (6-token runs, 12-character literals, 5-token SQL windows, as in `/Users/owner/dev/source/teslatlas-service/.plan/work/CHK-M05-T02/nocode_check.py`). Fix any real hit in the sheet, and triage the rest in `/Users/owner/dev/source/teslatlas-service/.plan/work/PREP-M01-T11/evidence.md`.
  2. Confirm that each brief names the 68 tests per the checklist row, literal paths and the writable roots.
  3. Return the RESULT, with the test counts per mirror, every provisional V1 interface, and the sha256 of the sheet and both briefs.

## Round 3 (finalise section 8 against the final V1)
- V1 is final at snapshot `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-V1/m2v1g/round-3` (tree `79148c7eea4033737bd5144e1af339e630620e33b76de95c996c9a03b28d4878`), after rounds 8 to 11 (DEC-041, DEC-042, DEC-045). Its `api_changes_for_v2` is in `/Users/owner/dev/source/teslatlas-service/.plan/work/M01-T02/report.json`. The V2 re-base analysis on round-3 is `.plan/work/PREP-M01-T04/analysis.md`, section "Round 2".
- Turn section 8's provisional items P1 to P6 of `M2/part-V2/sheet/interface-sheet.md` into final statements, each with round-3 file:line:
  - P1 and P2: the final constructor signatures. Say whether `from_store` (P2) still exists.
  - P3: `open_for_runtime` (inputs, return, caller), and the DEC-045 item 1 rule: in production a store hands out its credential connection, and an admission its vault, once only. The re-take after a drop exists only under cfg(test). V2 code must open once and pass the vault.
  - P4: the Fleet seam functions.
  - P5: the fixture APIs V2 tests must use (store-lifetime admission, explicit revocation, the fresh-context and restart-after-revocation helpers, the 30-second bounds).
  - P6: every V1 line number the sheet cites.
- Update `.plan/work/briefs/M01-T11.md` and `.plan/work/briefs/REV-M01-T11.md` wherever they cite these items or line numbers. Re-run the sheet's no-code checks the way your earlier evidence shows. Record the new sheet sha256 in your result and in the briefs' hash checks.
- Write only the V2 sheet, those two briefs and `/Users/owner/dev/source/teslatlas-service/.plan/work/PREP-M01-T11/`. No builds, no mirror writes, no git writes.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT PREP-M01-T11

## RESULT PREP-M01-T11
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/PREP-M01-T11/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
