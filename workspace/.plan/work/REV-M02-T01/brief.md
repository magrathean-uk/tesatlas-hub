# Brief REV-M02-T01 - second review of the M02-T01 design sheet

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
- Read-only everywhere except `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M02-T01/`. Cheap commands only; no builds, servers or tests. Never open `.env` files or credential stores.
- Give each required change as `path:line`, the problem and the fix.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: b98d85f7283063451e1dee206d8e6c4c4fe786e7`.
- Findings hold the per-finding status table (counts plus every one not fully fixed), then new problems, then flagged rulings.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-M02-T01

## RESULT REV-M02-T01
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M02-T01/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone.
