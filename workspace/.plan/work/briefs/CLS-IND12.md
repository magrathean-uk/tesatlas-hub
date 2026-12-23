# Brief {{TASK_ID}} - classify the open fence records of area 12's writer rollout (M05-T03 area 12)

## Context
- Placement: the workspace checkout, in place. Lab: `/Volumes/4TB/dev/lab/teslatlas-v7` (LAB below). M2 is `LAB/v7/G2-4/M2-prep`.
- Log: `LAB/mirrors/ind-12/writer-logs/rollout-01a1c214-0f1e-7192-8077-12870977a31a.jsonl`, the area 12 writer's Codex rollout for round 1 and continuation 1c. The coordinator copied it unmodified.
- Spec: `LAB/mirrors/ind-12/part-check.spec` (sha256 `cecc7aad…`). Its `own|` line makes `hub/src/import/source_db/` the area's own code. Its `fence|` lines add area fences.
- Read fence of the writer: `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/M05-T03-12.md`, section "Read fence".
- Rulings in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`: DEC-019, DEC-020 item 3, DEC-030 (the classes you may use), DEC-051 (environment reads), DEC-055 and DEC-058 item 7 (recursive readers are classified by their output).
- Runner: `M2/part-check.sh` (approved, DEC-061). Merged dispositions: `M2/part-check-dispositions.json`. The key is (log_sha256, record, token, kind); the existing entries show the schema.
- Clean-room: quote no code and no fenced text in any plan file. Never open a fenced module yourself.

## Task
1. Run `PART_CHECK_AUDIT_ONLY=1 M2/part-check.sh independence` once. Its newest `M2/part-check-logs/independence-*/audit-1.txt` lists the open records: 1,093 (1,074 real, 19 unverifiable). The coordinator's rough split:
   - about 920 hits whose token lies under `hub/src/import/source_db/`. The runner exempts own-area hits only per record, when every access in the record stays inside the own root (TOOL-PC-02). So a search or copy of all of `hub/src` leaves its own-area expansions open. An expansion into the own root is an own-area read; classify it as such under DEC-030, with the record's evidence.
   - about 80 tokens naming the fenced modules (`source_token_envelope.rs`, `legacy_owner_credentials*`, `fake_tesla*`), from recursive `cp`, `rg` and `diff` records. Decide each record from its arguments and its recorded output:
     - a byte copy whose output shows no content is not a read of content;
     - an `rg` whose mandated exclusions cover the module and whose output names no fenced file has not read it;
     - a `diff -r` is a read only if its output shows fenced content or names a differing fenced file.

     Anything you cannot decide from the record stays `possible-read`. Never classify a possible read away.
   - about 74 tokens with the workspace path: the dispatch cwd and hook-forced environment reads (DEC-051, DEC-039 item 4 by analogy). Check each one.
   - 19 unverifiable `Extension:unparsed` records: read the raw record and classify it, or leave it open with the reason.
2. Write `M2/dispositions/ind-12.json` in the same form as `M2/dispositions/V2.json`, with one line of evidence per entry that says what the record does, not its content. Merge it into `M2/part-check-dispositions.json` and keep a `.before-cls-ind12` copy.
3. Verify:
   - the audit-only run reports 0 open for ind-12, or exactly the possible reads you list;
   - `M2/part-check.sh selftest` still passes 368/368;
   - the other parts' audit-only results are unchanged.
4. Write `{{WORK_DIR}}/summary.md` with:
   - counts per class and per record kind;
   - both dispositions sha256 values;
   - every possible read;
   - a note on whether a per-hit own-area rule in the runner would have cleared the own-area group, for TOOL-PC-04.

## Constraints
- Write only `M2/dispositions/ind-12.json`, `M2/part-check-dispositions.json` (and its backup), the runner's own log directory and `{{WORK_DIR}}/`. Never edit `part-check.sh`, the logs, the spec or any mirror.
- Never run commands taken from the log. Use `python3 -I -B` with PYTHONDONTWRITEBYTECODE=1. No builds, no cargo, no git writes.

## Done when
- The step 3 checks pass, and the RESULT gives counts per class, both dispositions sha256 values, the selftest count and every possible read.
