# Brief {{TASK_ID}} - classify the strict-audit hits of part S (M01-T08 phase 1)

## Context
- Placement: the workspace checkout, in place. Lab: `/Volumes/4TB/dev/lab/teslatlas-v7` (LAB below).
- Criteria: the block "### M01-T08" in `.plan/milestones/M01-goal2-parts.md`. You do phase 1 for part S only. Merging the dispositions and extending the runner is phase 2; it is not yours.
- Strict audit output for S: the newest `S-20261108T2*` run directory under `LAB/v7/G2-4/M2-prep/part-check-logs/` (M01-T01 round 3).
- The runner `LAB/v7/G2-4/M2-prep/part-check.sh` (sha256 4d581982bfeb) and `part-checklist.md` say which logs belong to S. The round-3 counts are in `.plan/work/M01-T01/evidence.md`.
- Earlier rulings: M2P-29 and M2P-72(d). Find them in the lab records (`LAB/v7/G2-4/M2-prep/`, its orchestration notes) and cite their paths.
- Clean-room: the fence words and paths are fenced content. Quote no code and no fenced text in any plan file; dispositions live in the lab.

## Task
1. Classify every flagged record of S (real hit or unverifiable), keyed by log sha256 and record index, into one class:
   - `guard-literal`: a deny-list or check that names fenced words without reading fenced content;
   - `path-mention`: the name appears, but nothing is read;
   - `ruled`: covered by M2P-29 or M2P-72(d);
   - `resolved-safe`: for unverifiable records, the target resolves, from the record itself or earlier records in the same log, to a path outside the fence;
   - `possible-read`.

   Give one line of evidence for each, saying what the record does, not its content.
2. You may group records that share one command template, but every record still gets its own entry.
3. Write `LAB/v7/G2-4/M2-prep/dispositions/S.json`: a list of {log_sha256, record, tokens, class, evidence, ruling}. Then write `{{WORK_DIR}}/summary.md` with counts per class and per log.
4. Never classify a possible read away. List each one in the RESULT with log, record and why.

## Constraints
- Write only that one dispositions file and `{{WORK_DIR}}/`. Everything else is read-only: lab, mirrors, hub and plan files. Create the `dispositions/` directory if it is missing.
- Never run commands taken from the logs, and never run anything inside a mirror. For any Python you run, use `python3 -I -B` with PYTHONDONTWRITEBYTECODE=1. No builds, no cargo, no git writes.

## Done when
- `LAB/v7/G2-4/M2-prep/dispositions/S.json` exists and holds every flagged record of S. Its record count equals the round-3 audit's flagged-record count for S; state both numbers.
- The RESULT gives counts per class and every possible-read.
