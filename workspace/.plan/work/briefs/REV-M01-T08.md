# Brief {{TASK_ID}} - review M01-T08 (fence dispositions and the runner change)

## Context
- Placement: read-only. These lab files are not in git:
  - `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-check.sh` (sha256 287b8de54c98ace622ea3d8cc44d501cd2693dbb08d6c90abd23ce71919327bf), the new runner;
  - `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-check-logs/M01-T08-rollback/part-check.sh.round3` (sha256 4d581982bfeb790888ad9e2bf3c3ece89f2cf1c692518dd2adb7321adc87e729), the accepted round-3 runner;
  - `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-check-dispositions.json` (sha256 ab11338ea0c567d1ed2d8d3adb97d0ab70160c39df58e8f824fc67690a85fc43).

  Check all three hashes first.
- Criteria: the block "### M01-T08" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M01-goal2-parts.md`. Rulings: DEC-011, DEC-012 and DEC-014 in `.plan/DECISIONS.md` of the same workspace.
- Phase 1 inputs: `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/dispositions/{E,K,S,M}.json`, with summaries in `/Users/owner/dev/source/teslatlas-service/.plan/work/CLS-*/`. Author's report: `.plan/work/M01-T08/result.md`, `notes.md` and `evidence.md`.

## Task
1. Diff the new runner against round 3. Every change must serve one purpose: exact-match dispositions. Check:
   - a hit passes only on an exact (log sha256, record, token, kind) entry whose class is not `possible-read`;
   - a missing or corrupt file fails closed;
   - nothing else got looser.
2. Try to get a hit past the runner that no entry covers. Ideas: a token-key collapse (M's 1,266 lines became 509 keys), a case or normalisation difference, a record renumbering, the same token in another record, and a log appended after classification. Report each success as a synthetic case.
3. Spot-check 30 merged entries across the four parts against phase 1 and DEC-014. Include all 7 DEC-014 M lines and the 4 K notes.
4. Run `bash -n` and `part-check.sh selftest`. If the sandbox blocks `$TMPDIR`, report it under risks. Do not run any part's tests.

## Constraints
- Read-only everywhere except `{{WORK_DIR}}/`. No builds. Quote no fenced content.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: part-check.sh 287b8de54c98`.
- Findings give each required change as path:line, the problem and the fix, followed by every successful bypass case.
