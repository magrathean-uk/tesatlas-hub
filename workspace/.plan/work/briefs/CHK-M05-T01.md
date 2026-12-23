# Brief {{TASK_ID}} - spot-check the M05-T01 gap list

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
- Read-only on the lab and hub; write only `{{WORK_DIR}}/`. No builds, no git writes.
- Cite paths, line numbers and shas only; quote no code.

## Done when
- `test -s {{WORK_DIR}}/check.md` passes. check.md lists every correction as row, problem and fix, and states the verdict: pass or corrections-needed.
- The RESULT summary starts with `verdict: pass` or `verdict: corrections-needed`, then gives the corrected totals (accepted, open, proposed exclusions) and the exception match for each proposed exclusion.
