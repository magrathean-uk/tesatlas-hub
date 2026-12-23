# Brief {{TASK_ID}} - review the M01-T01 per-part checklist and runner

## Context
- Placement: read-only. The files under review are in the lab and are not in git:
  - `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-checklist.md`, sha256 f8553a4104afbf835243f64993b03e74cfd564901d814bbc3fc1e50030572454
  - `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-check.sh`, sha256 4fb26240d030bc36a3ff1ffafc9a6038d88e54baead752b9451b4a1832b20c1c

  Check both hashes first. A mismatch makes the verdict changes-required, with that as the only change.
- Criteria: the block "### M01-T01" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M01-goal2-parts.md`, plus the M01 Goal and Definition of Done.
- Author's report and notes: `/Users/owner/dev/source/teslatlas-service/.plan/work/M01-T01/result.md` and `notes.md`.
- Lab records:
  - mirrors under `/Volumes/4TB/dev/lab/teslatlas-v7/mirrors/`
  - part records under `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/`
  - mirror runner `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/tools/run-mirror.sh`
  - fence audit under `/Volumes/4TB/dev/lab/teslatlas-v7/v7/independence/cleanroom/tools/`

## Task
1. Per part (E, K, S, M, V1, V2), check against the lab records: the mirror path, the test filters and expected counts, the fence-audit command, the mutant scope and the review lens. List each one that is wrong.
2. Review part-check.sh:
   - Exit codes: non-zero on any failure, any fence hit, a zero-test selection and a count mismatch.
   - Quoting, and injection safety for PART and paths.
   - BSD userland compatibility.
   - No deletions; writes only under `part-check-logs/`.
   - The `independence` mode.
   - Whether the negated-glob allowance can hide a real fence hit: construct a concrete case.
3. Check the retired M2P-247 to 249 artefacts and the evidence kept as-is: each named path exists, and the list matches the criteria.
4. Run `bash -n` on the runner and `part-check.sh BOGUS` (expect a usage error, rc 2). Do not run any part: no builds, no cargo.

## Constraints
- Read-only everywhere except `{{WORK_DIR}}/`. No builds, no git writes, never print secrets.
- Give each required change as `path:line`, the problem and the fix.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: part-check.sh 4fb26240d030`.
- Findings list per-part errors, runner defects with a reproducing case each, and gaps in the retired list.
