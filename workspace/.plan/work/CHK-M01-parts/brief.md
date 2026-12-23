# Brief CHK-M01-parts - run the full part checks for E, K, S and M before admission (M01-T05)

## Context
- Placement: the workspace checkout, in place. Lab: `/Volumes/4TB/dev/lab/teslatlas-v7` (LAB below).
- Runner: `LAB/v7/G2-4/M2-prep/part-check.sh` (sha256 558f6f0a8743). It takes the heavy-build lock itself, at nice 12 and 3 jobs. The dispositions file is `part-check-dispositions.json` (sha256 8f9658e76500). Read `part-checklist.md` for each part's expected counts.
- Night window (23:00 to 07:00 GMT). The memory watchdog pid 17633 must be alive.

## Task
1. Before each part, check that both sha256 values above still match, and that `date -u` is inside the window and before 06:30.
2. Run, strictly one after another: `part-check.sh E`, then `K`, then `S`, then `M`. Do not set `PART_CHECK_AUDIT_ONLY`; these are full runs with the focused tests.
3. If a part exits 75 (lock held by another job), wait 5 minutes and retry that part, up to 6 times in all. Never kill anything or clear the lock.
4. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/CHK-M01-parts/receipt.md` with one row per part: exit code, focused test counts against the checklist's expected counts, audit result (dispositioned and open), run directory, and wall time. For a failure, list the failing tests by name.

## Constraints
- Write only `/Users/owner/dev/source/teslatlas-service/.plan/work/CHK-M01-parts/` and the runner's own log directory. Edit nothing in the lab, the mirrors or `hub/`. Never print secrets.

## Done when
- `test -s /Users/owner/dev/source/teslatlas-service/.plan/work/CHK-M01-parts/receipt.md` passes, and the receipt has a row for each of the four parts.
- The RESULT gives each part's exit code and test counts.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT CHK-M01-parts

## RESULT CHK-M01-parts
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 80 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/CHK-M01-parts/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone.
