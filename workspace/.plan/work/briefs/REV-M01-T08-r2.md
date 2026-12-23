# Brief {{TASK_ID}} - second and last review of M01-T08

## Context
- Placement: read-only. These lab files are not in git:
  - `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-check.sh` (sha256 7b6e535f922ab906414c9b025eebea6a606604cddcab5a4030207745a284ca13);
  - `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-check-dispositions.json` (sha256 ab11338ea0c567d1ed2d8d3adb97d0ab70160c39df58e8f824fc67690a85fc43);
  - `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-checklist.md` (sha256 ff984cf0ba67faa8cdd3b69676c8c0456d20539096812395a83c09a11b4aa529).

  Check all three hashes first. The round-1 runner is under `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-check-logs/M01-T08-rollback/`.
- Your round-1 findings: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M01-T08/result-r1.md`. Round-2 brief: `.plan/work/briefs/M01-T08-r2.md`. Author's report: `.plan/work/M01-T08/result-r2.md`, `notes.md` and `evidence.md`. All three paths are under that workspace.

## Task
This is the last round; the manager rules on whatever remains.
1. Check that the round-1 required change (one snapshot, a hash of those exact bytes, live-log comparison at the end) and the case finding are really fixed. Rerun your C1, C2 and C3 cases.
2. Try new ways past the runner, mainly around the snapshot (symlinked logs, logs that change between snapshot and comparison, missing logs) and the prose/path split.
3. Run `bash -n` and `part-check.sh selftest`. If the sandbox blocks `$TMPDIR`, report it under risks.

## Constraints
- Read-only everywhere except `{{WORK_DIR}}/`. No builds. Quote no fenced content.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: part-check.sh 7b6e535f922a`.
- Findings give each round-1 item as fixed, partly fixed or not fixed, then any new bypass as a synthetic case.
