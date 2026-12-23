# Brief REV-M05-R5 - receipt linkage for M05 gap-list row 5 (collector timing, streaming, auth fuse and refresh; f576e79)

## Context
- Placement: the workspace checkout, in place, read-only except `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M05-R5/`. Hub: `/Users/owner/dev/source/teslatlas-service/hub`, read with `git -C ... show/log/grep` only. Never change its HEAD, index or branch.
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
5. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M05-R5/receipt.md` with the scope map, the receipt table, the closure table and the decision.

## Constraints
- Read-only everywhere except `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M05-R5/`. No builds, no test runs, no git writes. Quote no code; cite names, paths, hashes and counts. Never print secrets.

## Done when
- `test -s /Users/owner/dev/source/teslatlas-service/.plan/work/REV-M05-R5/receipt.md` passes, and it has a decision line.
- The RESULT gives the decision, the row-5 units with their receipt status, and every open item.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-M05-R5

## RESULT REV-M05-R5
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 150 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M05-R5/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone.
