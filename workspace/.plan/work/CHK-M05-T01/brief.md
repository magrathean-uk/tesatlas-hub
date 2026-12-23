# Brief CHK-M05-T01 - spot-check the M05-T01 gap list

## Context
- Working directory: the private workspace checkout, in place. The Hub source is `hub/` (read only).
- Under review: `.plan/work/M05-T01/gap-list.md` (sha256 8dda608b2e3e63326fa318cc0ca49f9a9bb6f195d25fc9d84d9198e1b6b29a68), with its `notes.md`; luna wrote it.
- Criteria: the block "### M05-T01" in `.plan/milestones/M05-independence.md`. terra spot-checks the list before it drives M05-T02.
- Audit: `/Volumes/4TB/dev/lab/teslatlas-v7/v7/independence/audit-20261010.md`, with the comparison file next to it. Receipts sit under `/Volumes/4TB/dev/lab/teslatlas-v7/v7/independence/` and `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/`. The allow-listed exceptions are in `.plan/ARCHITECTURE.md` Conventions.

## Task
1. Coverage: every audit area (name groups (a) to (j) and provenance areas 1 to 16) appears exactly once.
2. Every accepted row: the receipt path exists, and the hub sha is in `git -C hub log` and contains the rewrite.
3. Every open row: its hub paths exist at hub HEAD, and the overlap column with M02, M03, M04, M06 and M07 files is right.
4. Every proposed exclusion: whether the named exception in ARCHITECTURE.md Conventions covers it exactly, partly or not at all.
5. Clean-room: gap-list.md quotes no code.

## Constraints
- Read-only on the lab and hub; write only `/Users/owner/dev/source/teslatlas-service/.plan/work/CHK-M05-T01/`. No builds, no git writes.
- Cite paths, line numbers and shas only; quote no code.

## Done when
- `test -s /Users/owner/dev/source/teslatlas-service/.plan/work/CHK-M05-T01/check.md` passes. check.md lists every correction as row, problem and fix, and states the verdict: pass or corrections-needed.
- The RESULT summary starts with `verdict: pass` or `verdict: corrections-needed`, then gives the corrected totals (accepted, open, proposed exclusions) and the exception match for each proposed exclusion.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT CHK-M05-T01

## RESULT CHK-M05-T01
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 150 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/CHK-M05-T01/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone.
