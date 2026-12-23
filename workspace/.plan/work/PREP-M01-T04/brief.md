# Brief PREP-M01-T04 - prepare the V2 rebase onto V1, phase 1: analysis and writer brief, no mirror changes (M01-T04)

## Context
- Placement: the workspace checkout, in place. Lab: `/Volumes/4TB/dev/lab/teslatlas-v7` (LAB); `M2 = LAB/v7/G2-4/M2-prep`.
- Criteria: the block "### M01-T04" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M01-goal2-parts.md`, and the V2 row of `M2/part-checklist.md` (mirrors, focused tests, the mandatory `rebase-*` audit round, mutant scope, review lens).
- V2 records: `M2/part-V2/**` (in particular `v2a/brief-final.md` and `v2b/brief-final.md`, "Owned scope and extents"; `inputs-required.md`; the fix1 and fix2 results). Mirrors `LAB/mirrors/m2v2a` and `m2v2b` hold V2 on its earlier V1 base.
- New V1 base: the frozen V1 snapshot `M2/part-V1/m2v1g/round-1/snapshot` (tree `cf3aae2eb07f`). The V1 review (M01-T03) is running, so treat this base as provisional. Also read the V1 interface sheet's section 2, "Seams V1 owes V2": `M2/part-V1/m2v1g/interface-sheet.md`.
- You are the dirty-side preparer, in a separate context. You write no V2 code, and the rebase writer will be a fresh session.

## Task
1. For V2a and V2b, list every file and extent each owns, and its delta against its old V1 base: added, modified, and the V1 APIs it calls.
2. Map each delta onto the new V1 tree: applies cleanly; conflicts textually; or calls a V1 API whose final shape differs (name, signature, error variant, seam). For each conflict, give the V1 file:line and the change the rebase needs, described in words, not code.
3. Write the phase-2 mirror build steps: build the new `m2v2a` and `m2v2b` from the accepted V1 tree plus the V2 deltas, with pristine bases for the mutant scope and identity files as `m2v1g` has them. Do not run them.
4. Write the rebase writer brief `.plan/work/briefs/M01-T04.md` in the Plan Creator brief format (see `.plan/work/briefs/M01-T02.md`). It must cover:
   - a Codex writer through the shim, with the exact `PLAN_CODEX_EXTRA_WRITABLE` roots;
   - literal paths in every command (DEC-012);
   - builds through `run-mirror.sh` under the heavy-build lock;
   - the checklist's focused tests;
   - logs to `M2/part-V2/logs/rebase-*/log.txt`;
   - the day rules;
   - the two-approach limit;
   - the RESULT block.

## Constraints
- Write only `/Users/owner/dev/source/teslatlas-service/.plan/work/PREP-M01-T04/` and `.plan/work/briefs/M01-T04.md`. No mirror changes, no builds, no git writes. Use `python3 -I -B` with PYTHONDONTWRITEBYTECODE=1. Quote no removed code.

## Done when
- `/Users/owner/dev/source/teslatlas-service/.plan/work/PREP-M01-T04/analysis.md` (deltas, conflicts, phase-2 steps) and the writer brief exist. The RESULT gives counts per mirror (clean, textual conflict, API conflict) and the writable roots.

## Round 2 (re-run on the final V1, snapshot round-3)
- V1 changed after round 1's analysis: rounds 8 to 11 (DEC-041, DEC-042, DEC-045). The final V1 snapshot is `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-V1/m2v1g/round-3` (tree `79148c7eea4033737bd5144e1af339e630620e33b76de95c996c9a03b28d4878`). Its V1 API changes for V2 are under `api_changes_for_v2` in `/Users/owner/dev/source/teslatlas-service/.plan/work/M01-T02/report.json`: 5 constructor signatures, plus the cfg(test)-only connection re-take (DEC-045 item 1).
- A coordinator dry run of `phase2-build.py`, with the snapshot set to round-3 and the carry set to the live V2 mirrors, stopped at `FAIL v2a hub/src/auth/credentials.rs: V1 file differs from the analysed snapshot`.
- Re-run tasks 1 to 4 against round-3 with your tools in `.plan/work/PREP-M01-T04/tools/`:
  - regenerate `filemap.json`, `merge3.json` and `delta-map.json`;
  - update `phase2-config.json` to point at round-3 (keep the carry and pristine layout of analysis section 4);
  - dry-run `phase2-build.py` into `$TMPDIR` with the live mirrors as carry: it passes, with identity-only fence hits;
  - update `.plan/work/briefs/M01-T04.md` with the new line numbers and every delta that calls a changed V1 API, with how the writer adapts it.
- Write the changes to `analysis.md` as a "Round 2" section. Keep round 1's files as `*-r1.*` copies.
- Same constraints as round 1: no builds, no writes to the mirrors, read-only on V1.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT PREP-M01-T04

## RESULT PREP-M01-T04
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/PREP-M01-T04/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
