# Brief {{TASK_ID}} - receipt linkage for M05 gap-list row 5 (collector timing, streaming, auth fuse and refresh; f576e79)

## Context
- Placement: the workspace checkout, in place, read-only except `{{WORK_DIR}}/`. Hub: `/Users/owner/dev/source/teslatlas-service/hub`, read with `git -C ... show/log/grep` only. Never change its HEAD, index or branch.
- Why: DEC-011 counts row 5 as open (re-verify) until an independent comparison-review receipt exists. The row is accepted on the f576e79 commit message only. Row text: `/Users/owner/dev/source/teslatlas-service/.plan/work/M05-T01/gap-list.md`; check row C9 in `/Users/owner/dev/source/teslatlas-service/.plan/work/CHK-M05-T01/check.md`.
- B2 clean-room records (lab): `/Volumes/4TB/dev/lab/teslatlas-v7/v7/independence/cleanroom/B2/`, including:
  - `final-run-results-20261013.json`, with keys C5-review-upstream, C5-review-tests, C5-review-spec, B2-review-codex and the fix entries;
  - `consolidated/work-order-v2-20261013.md`;
  - `fix-rulings-final-20261013.md` and its addendum;
  - `reconciled/`, `B2-fix/`, `B2-proof*/` and `B2-round3/` beside it.

  Also read the audit `/Volumes/4TB/dev/lab/teslatlas-v7/v7/independence/audit-20261010.md` (row 5's area) and `comparison-20261010.md`.
- You wrote none of this code and none of these records.

## Task
1. Scope: from the audit and the work order, list the units or files that make up row 5. Map each to the paths f576e79 changed (`git show --stat f576e79`).
2. Receipts: for each B2 review entry, record:
   - what it reviewed (unit, base and frozen commit or tree hash);
   - whether it was independent: a reviewer that wrote neither the spec nor the code, from the other family where the record says so;
   - its verdict;
   - whether its frozen input is an ancestor of, or identical to, what f576e79 admitted.
3. Closure: for every `changes_needed` verdict, find the fix report and the re-verification that closes it, with paths. List any that stays open.
4. Decide one of:
   - `linked`: an independent comparison review covers every row-5 unit at an input f576e79 admitted unchanged, and every changes_needed item is closed;
   - `partial`: name the units without one;
   - `none`.
5. Write `{{WORK_DIR}}/receipt.md` with the scope map, the receipt table, the closure table and the decision.

## Constraints
- Read-only everywhere except `{{WORK_DIR}}/`. No builds, no test runs, no git writes. Quote no code; cite names, paths, hashes and counts. Never print secrets.

## Done when
- `test -s {{WORK_DIR}}/receipt.md` passes, and it has a decision line.
- The RESULT gives the decision, the row-5 units with their receipt status, and every open item.
