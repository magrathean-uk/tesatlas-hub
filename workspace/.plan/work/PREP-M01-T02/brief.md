# Brief PREP-M01-T02 - prepare the M01-T02 launch packet (V1 in the fresh fenced mirror m2v1g)

## Context
- Placement: the workspace checkout, in place. Lab: `/Volumes/4TB/dev/lab/teslatlas-v7` (LAB below).
- Criteria: the blocks "### M01-T02" and "### M01-T03" in `.plan/milestones/M01-goal2-parts.md`, the V1 row of `LAB/v7/G2-4/M2-prep/part-checklist.md`, and DEC-011 to DEC-016 in `.plan/DECISIONS.md` (literal paths in writer commands, the Codex shim and `PLAN_CODEX_EXTRA_WRITABLE`, the strict fence audit).
- V1 history:
  - `.plan/work/M00-T01/result.md`: phase 5 was blocked by both reviews; Source20 compiled but was never reviewed.
  - `.plan/work/INV-goal2-parts/result.md`.
  - The lab rulings file `LAB/v7/G2-4/M2-prep/coordinator-rulings-m2prep-20261027.md`: M2P-97 (export-v1 pristine copy and V1 mirror) and later rulings up to M2P-249.
  - The V1 records under `LAB/v7/G2-4/M2-prep/part-V1*` and `/Users/owner/dev/machine/records/teslatlas-service/development-20261107/` (the v1-phase5-* reviews).
- Lab tools: `LAB/v7/G2-4/tools/` (place-inputs.py, m-snapshot.py, run-mirror.sh) and `LAB/v7/independence/cleanroom/tools/`.
- You are the dirty-side preparer, in a separate context. You will never write V1 code, and the writer will be a fresh session that gets only the stubbed mirror and your interface sheet.

## Task
1. Choose the base for `m2v1g`: the recorded pristine V1 export (M2P-97) or the successor the rulings name. State its tree hash and why.
2. Build `LAB/mirrors/m2v1g` with the lab tools, the same way the earlier fenced mirrors were built: stubbed tree, `approved-inputs.json`, `identity.json`. Prove it holds no fenced content: run a fence scan over the tree and expect zero hits.
3. Write the interface sheet `LAB/v7/G2-4/M2-prep/part-V1/m2v1g/interface-sheet.md`:
   - what V1 must deliver, from the C10 spec's V1 part;
   - the interfaces of the accepted E, K, S and M parts it builds on;
   - the focused tests with their exact selectors (the checklist's 43 plus the 4 C5 tests);
   - the lessons of the phase-5 reviews and Source20, stated as behaviour requirements, for example the R21 resume-error propagation.

   Quote no removed code, and no code from earlier V1 rounds.
4. Write the writer brief `.plan/work/briefs/M01-T02.md` in the Plan Creator brief format (see `.plan/work/briefs/M01-T01.md` for the style). It must cover:
   - a fresh session;
   - literal paths in every command (DEC-012);
   - builds and tests through `run-mirror.sh` under the heavy-build lock at nice 12;
   - the checklist's focused tests;
   - the writer's logs copied to the audit location the checklist names (`part-V1/audit/m2v1g/`);
   - diagnostics as names, paths, hashes and counts only;
   - the two-approach limit;
   - the RESULT block.

   Propose the engine (a Codex writer through the shim, or a Claude writer) with the reason, and list exactly the `PLAN_CODEX_EXTRA_WRITABLE` roots a Codex writer would need: mirror, build output, `CARGO_HOME`, lab locks and tmp.
5. Do not start the writer.

## Constraints
- Write only `LAB/mirrors/m2v1g/**`, `LAB/v7/G2-4/M2-prep/part-V1/m2v1g/**`, `.plan/work/briefs/M01-T02.md` and `/Users/owner/dev/source/teslatlas-service/.plan/work/PREP-M01-T02/`.
- No cargo builds; tree hashing and the lab tools' own checks are fine. Never edit another mirror or `hub/`. No deletions. Quote no removed code anywhere. Use `python3 -I -B` with PYTHONDONTWRITEBYTECODE=1 (mirror tree hashes must not change from pycache).

## Done when
- `m2v1g` exists with its identity and approved-inputs files, the fence scan shows zero hits, and both the interface sheet and the writer brief are written.
- The RESULT gives: the base tree hash, the m2v1g tree hash, the sheet's sha256, the proposed engine, and the writable roots.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT PREP-M01-T02

## RESULT PREP-M01-T02
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/PREP-M01-T02/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone.
