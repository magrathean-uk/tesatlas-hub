# Brief {{TASK_ID}} - second and last review of M01-T09 (round 2: globs, rollout cwd, unparsed argument shapes)

## Context
- Placement: read-only. These lab files are not in git:
  - `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-check.sh` (sha256 9eca0d5774c89478ac04e13883f7f76b35ba3268a94d966d5661611f0cb75642);
  - `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-check-dispositions.json` (sha256 9e4e8aefebd9589af8c947055fb76144db6d8369acbf94a6503d7d1600f7dd03).

  The earlier copies are in `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-check-logs/M01-T09/`.
- Criteria: the block "### M01-T09" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M01-goal2-parts.md`. Rulings DEC-016 and DEC-019 are in `.plan/DECISIONS.md` there. Author's report: `.plan/work/M01-T09/result.md`, `notes.md` and `evidence.md`.

## Task
1. Diff the runner against the M01-T08 round-3 runner. The only intended change is the rollout and transcript family's new path fragments, plus the tests for them. Nothing else may be looser.
2. Try to get a Codex rollout read of one of the three modules, or of the workspace path, past the runner: other spellings, relative paths, cwd and workdir fields, and tool-call arguments. Report every miss as a synthetic case.
3. Spot-check 10 of the 30 new M entries against their records.
4. Run `bash -n` and `part-check.sh selftest`. If the sandbox blocks `$TMPDIR`, report it under risks.

## Constraints
- Read-only everywhere except `{{WORK_DIR}}/`. No builds. Quote no fenced content.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: part-check.sh 9eca0d5774c8`.

## Round 2
- Your round-1 findings: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M01-T09/result-r1.md`. The round-2 brief is `.plan/work/briefs/M01-T09-r2.md`, and the report is `.plan/work/M01-T09/result-r2.md`. Mark F1, F2 and S16 fixed, partly fixed or not fixed, and rerun S13 to S16. This is the last round; the manager rules on whatever remains.
