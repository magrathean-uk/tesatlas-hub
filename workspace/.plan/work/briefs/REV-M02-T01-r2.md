# Brief {{TASK_ID}} - second review of the M02-T01 design sheet

## Context
- Placement: read-only. Workspace: `/Users/owner/dev/source/teslatlas-service` (private). Hub source: its `hub/` checkout (public; read only).
- Under review: `.plan/work/M02-T01/design.md`, tracked at workspace commit b98d85f7283063451e1dee206d8e6c4c4fe786e7, sha256 007cd90c98c7f7a799a51713a9b0d07a75c01df6edd93eb033861a8e948bb2aa. Check the hash first.
- Round 1:
  - your findings: `.plan/work/REV-M02-T01/result-r1.md` (the same text is in `result.md` until this run replaces it);
  - the author's answers: `.plan/work/M02-T01/review-r1-answers.md`;
  - the round-2 brief with the manager rulings: `.plan/work/briefs/M02-T01-r2.md`.
- Criteria: the block "### M02-T01" in `.plan/milestones/M02-token-guard.md`, plus that file's header, Goal and DoD. G's rule is DEC-001. The clean-room rule is in `.plan/ARCHITECTURE.md` Conventions.

## Task
This is the last review round; the manager rules on whatever remains after it.
1. For each round-1 finding, check that the fix at the cited design.md line is real and sufficient: fixed, partly fixed or not fixed.
2. Look for problems the revision introduced, above all in:
   - the signed host-bound grant and its single issuer;
   - issuer key custody;
   - egress gating (new T09);
   - operator wiring (new T10);
   - the Mac app task (T08);
   - the final split, where file lists must be disjoint and every change must have one owner.
3. The manager rulings are final. Do not re-argue them, but flag any ruling that is technically unsound, with the reason.
4. Clean-room: the sheet still quotes no code.

## Constraints
- Read-only everywhere except `{{WORK_DIR}}/`. Cheap commands only; no builds, servers or tests. Never open `.env` files or credential stores.
- Give each required change as `path:line`, the problem and the fix.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: b98d85f7283063451e1dee206d8e6c4c4fe786e7`.
- Findings hold the per-finding status table (counts plus every one not fully fixed), then new problems, then flagged rulings.
