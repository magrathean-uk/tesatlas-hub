# Brief {{TASK_ID}} - classify the V1 fence-audit hits and merge them into the runner's dispositions (DEC-019, DEC-030)

## Context
- Placement: the workspace checkout, in place. Lab: `/Volumes/4TB/dev/lab/teslatlas-v7` (LAB below); M2 is `LAB/v7/G2-4/M2-prep`.
- Rulings: DEC-011, DEC-019, DEC-020 item 3 and DEC-030 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`. DEC-030 lists the classes you may use.
- V1 writer logs: every Codex rollout in `M2/part-V1/audit/m2v1g/`. Their hashes are in `/Users/owner/dev/source/teslatlas-service/.plan/work/M01-T02/audit-rollouts-*.sha256`; check them first.
- Runner: `M2/part-check.sh`. Merged dispositions: `M2/part-check-dispositions.json`, whose schema the E, K, S and M entries show. The key is (log_sha256, record, token, kind); entries carry `part`, `log`, `class`, `ruling`, `evidence`, `hits`, `sources`, `basis` and `record_class`. Honoured classes: guard-literal, path-mention, ruled, resolved-safe.
- Clean-room: quote no code and no fenced text in any plan file.

## Task
1. Run `PART_CHECK_AUDIT_ONLY=1 M2/part-check.sh V1` once and take its newest run directory (`M2/part-check-logs/V1-*`, `audit-1.txt`) as the list of flagged records.
2. Classify every flagged record under DEC-030, with one line of evidence each saying what the record does, not its content. Never classify a possible read away.
3. Write `M2/dispositions/V1.json` (phase-1 form, as `dispositions/E.json`). Then merge the V1 entries into `M2/part-check-dispositions.json`:
   - add them;
   - update the header's `sources` (file, sha256, entry count) and `rulings` (add DEC-019, DEC-020 and DEC-030);
   - leave every existing entry byte-identical in content.

   Keep a copy of the file you replaced as `{{WORK_DIR}}/part-check-dispositions.before.json`.
4. Verify:
   - `M2/part-check.sh selftest` passes;
   - `PART_CHECK_AUDIT_ONLY=1` for E, K, S and M each still passes with 0 open;
   - `PART_CHECK_AUDIT_ONLY=1 M2/part-check.sh V1` reports 0 open.
5. Write `{{WORK_DIR}}/summary.md`: counts per class, ruling and log; the old and new dispositions sha256; and every possible read.

## Constraints
- Write only `M2/dispositions/V1.json`, `M2/part-check-dispositions.json`, the runner's own log directory and `{{WORK_DIR}}/`. Never edit `part-check.sh`, the logs, the mirrors or hub.
- Never run commands taken from the logs. Use `python3 -I -B` with PYTHONDONTWRITEBYTECODE=1. No builds, no cargo, no git writes.

## Done when
- The three checks in step 4 pass, and V1's audit-only run reports 0 open.
- The RESULT gives counts per class, both dispositions sha256 values, the selftest count and every possible read (expected none).

## Round 2 (rollouts r8 to r10)
- Three new V1 rollouts are in `M2/part-V1/audit/m2v1g/`. Their hashes are in `/Users/owner/dev/source/teslatlas-service/.plan/work/M01-T02/audit-rollouts-r8-r10.sha256`; check them first. Rounds 8 to 10 fixed the review findings and the fixture seam (DEC-041, DEC-042).
- Repeat steps 1 to 5 for the new flagged records only. Existing V1 entries stay byte-identical; append the new ones, and update `dispositions/V1.json`, the header's `sources` and the summary. Your earlier `classify.py` and `build.py` in `{{WORK_DIR}}/` may be reused. Keep the replaced file as `{{WORK_DIR}}/part-check-dispositions.before-r2.json`.
- Done when the selftest passes, E, K, S and M stay at 0 open, V1 reports 0 open, and the RESULT gives the new counts per class, both sha256 values and every possible read (expected none).

## Round 3 (DEC-043)
- Apply DEC-043 to the 15 possible-read records left by round 2. All of them are reads of `REV-M01-T02/findings-r1.md`; confirm the file's sha256 matches DEC-043 first. Classify them under DEC-030 rule 3 as extended by DEC-043. Append the entries, add DEC-043 to the header's `rulings`, and leave every other entry byte-identical. Keep the replaced file as `{{WORK_DIR}}/part-check-dispositions.before-r3.json`.
- Done when the selftest passes, E, K, S and M stay at 0 open, V1 reports 0 open, and the RESULT gives both sha256 values.

## Round 4 (rollout r11)
- One new V1 rollout. Its hash is in `/Users/owner/dev/source/teslatlas-service/.plan/work/M01-T02/audit-rollouts-r11.sha256`; check it first. Apply round 2's method and DEC-043 to its flagged records only. Append entries, keep every existing entry byte-identical, and keep the replaced file as `{{WORK_DIR}}/part-check-dispositions.before-r4.json`.
- Done when the selftest passes, E, K, S and M stay at 0 open, V1 reports 0 open, and the RESULT gives the counts and both sha256 values.

## Round 5 (DEC-043 addendum)
- Apply DEC-043 and its addendum to the 4 open r11 records (22, 24, 614 and 616), which read `REV-M01-T02/findings.md` round 2. Confirm the file's sha256 matches the addendum first. Append entries, keep every other entry byte-identical, and keep the replaced file as `{{WORK_DIR}}/part-check-dispositions.before-r5.json`. Done when V1 reports 0 open, the selftest passes and E, K, S and M stay at 0 open.

## Round 6 (rollout r12)
- One new V1 rollout. Its hash is in `/Users/owner/dev/source/teslatlas-service/.plan/work/M01-T02/audit-rollouts-r12.sha256`; check it first. Apply round 2's method, DEC-043 and its addendum to its flagged records only. Append entries, keep every existing entry byte-identical, and keep the replaced file as `{{WORK_DIR}}/part-check-dispositions.before-r6.json`. Any read of a review findings file other than the two DEC-043 versions stays open, and you report it.
- Done when the selftest passes, E, K, S and M stay at 0 open, V1 reports 0 open, and the RESULT gives the counts and both sha256 values.

## Round 7 (rollout r13, under the TOOL-PC-03 runner)
- One new V1 rollout. Its hash is in `/Users/owner/dev/source/teslatlas-service/.plan/work/M01-T02/audit-rollouts-r13.sha256`; check it first. The installed runner is stricter now (DEC-058, DEC-059), so classify the r13 records it flags, by their output where they are directory reads, under DEC-019, DEC-020 item 3, DEC-030, DEC-043, DEC-051 and DEC-056 to DEC-059. Append entries, keep every other entry byte-identical, keep the replaced file as `{{WORK_DIR}}/part-check-dispositions.before-r7.json`, and report any actual read.
- Done when the selftest passes and E, K, S, M, V1 and V2 are CLEAN.
