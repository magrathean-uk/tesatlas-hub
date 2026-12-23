# Brief {{TASK_ID}} - runner features for independence areas: own paths, pending areas, per-area fences, writer-log location (DEC-055)

## Context
- Placement: the workspace checkout, in place. M2 is `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep`. Runner: `M2/part-check.sh` (as changed by TOOL-PC-01; read `/Users/owner/dev/source/teslatlas-service/.plan/work/TOOL-PC-01/report.md` first). Contract: `M2/part-checklist.md`.
- The four gaps G1 to G4 and their proposed changes are in section 4 of `/Users/owner/dev/source/teslatlas-service/.plan/work/PREP-M05-T03-12/plan.md`. The first area is `LAB/mirrors/ind-12`, whose spec is `ind-12/part-check.spec`. Rulings: DEC-011, DEC-030, DEC-054 and DEC-055.

## Task
1. On a copy, `M2/part-check.sh.next`, implement G1 to G4 as plan.md proposes:
   - G1 `own|<path>` spec lines: a hit whose only fenced tokens name an own path, and which reads or writes only under own paths, is not a hit for that area. Any other fenced token still is.
   - G2: a `PENDING` marker means pending, reported, not failed.
   - G3 `fence|<regex>` spec lines: added to both families for that area only.
   - G4: also read `M2/ind-<area>/writer-logs/*/` rollouts.

   Document the spec lines in `part-checklist.md`, which you may edit for this purpose.
2. Selftests for each feature, positive and negative. Keep all earlier selftests passing.
3. Add the `own|` and `fence|` lines plan.md lists to `ind-12/part-check.spec`, and a `PENDING` marker in its writer-logs.
4. Swap atomically when no `part-check.sh` process runs, keeping `part-check.sh.before-tool-pc-02`. Re-run the selftest, and `PART_CHECK_AUDIT_ONLY=1` for `independence`, E, K, S, M, V1 and V2. Report the open counts; none may rise because of this change.
5. Write `{{WORK_DIR}}/report.md`.

## Constraints
- Write only the runner (by the swap), `part-checklist.md`, `ind-12/part-check.spec`, its `PENDING` marker, the runner's fixture and log directories, and `{{WORK_DIR}}/`. No git writes. `python3 -I -B`.

## Done when
- The selftest passes, including the new cases. The independence audit-only run reports area 12 as pending, not failed. The RESULT gives the per-part open counts.
