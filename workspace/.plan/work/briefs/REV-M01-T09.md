# Brief {{TASK_ID}} - review M01-T09 (Codex rollout coverage in the part runner)

## Context
- Placement: read-only. These lab files are not in git:
  - `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-check.sh` (sha256 5f77cfcee5100c3f007678cc025d78637d18d80ba3a84db08ed5dc0150918945);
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
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: part-check.sh 5f77cfcee510`.
