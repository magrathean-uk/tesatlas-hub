# Brief {{TASK_ID}} - run the full part checks for E, K, S and M before admission (M01-T05)

## Context
- Placement: the workspace checkout, in place. Lab: `/Volumes/4TB/dev/lab/teslatlas-v7` (LAB below).
- Runner: `LAB/v7/G2-4/M2-prep/part-check.sh` (sha256 558f6f0a8743). It takes the heavy-build lock itself, at nice 12 and 3 jobs. The dispositions file is `part-check-dispositions.json` (sha256 8f9658e76500). Read `part-checklist.md` for each part's expected counts.
- Night window (23:00 to 07:00 GMT). The memory watchdog pid 17633 must be alive.

## Task
1. Before each part, check that both sha256 values above still match, and that `date -u` is inside the window and before 06:30.
2. Run, strictly one after another: `part-check.sh E`, then `K`, then `S`, then `M`. Do not set `PART_CHECK_AUDIT_ONLY`; these are full runs with the focused tests.
3. If a part exits 75 (lock held by another job), wait 5 minutes and retry that part, up to 6 times in all. Never kill anything or clear the lock.
4. Write `{{WORK_DIR}}/receipt.md` with one row per part: exit code, focused test counts against the checklist's expected counts, audit result (dispositioned and open), run directory, and wall time. For a failure, list the failing tests by name.

## Constraints
- Write only `{{WORK_DIR}}/` and the runner's own log directory. Edit nothing in the lab, the mirrors or `hub/`. Never print secrets.

## Done when
- `test -s {{WORK_DIR}}/receipt.md` passes, and the receipt has a row for each of the four parts.
- The RESULT gives each part's exit code and test counts.
