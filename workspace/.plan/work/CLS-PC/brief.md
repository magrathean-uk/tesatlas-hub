# Brief CLS-PC - classify the K, M and V2 fence-audit hits and merge them into the runner's dispositions (DEC-019, DEC-030)

## Context
- Placement: the workspace checkout, in place. Lab: `/Volumes/4TB/dev/lab/teslatlas-v7` (LAB below); M2 is `LAB/v7/G2-4/M2-prep`.
- Rulings: DEC-011, DEC-019, DEC-020 item 3 and DEC-030 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`. DEC-030 lists the classes you may use.
- K, M and V2 writer logs: every Codex rollout in `M2/part-K, M and V2/audit/m2v2a and m2v2b/`. Their hashes are in `/Users/owner/dev/source/teslatlas-service/.plan/work/M01-T02/audit-rollouts-*.sha256`; check them first.
- Runner: `M2/part-check.sh`. Merged dispositions: `M2/part-check-dispositions.json`, whose schema the E, K, S and M entries show. The key is (log_sha256, record, token, kind); entries carry `part`, `log`, `class`, `ruling`, `evidence`, `hits`, `sources`, `basis` and `record_class`. Honoured classes: guard-literal, path-mention, ruled, resolved-safe.
- Clean-room: quote no code and no fenced text in any plan file.

## Task
1. Run `PART_CHECK_AUDIT_ONLY=1 M2/part-check.sh K, M and V2` once and take its newest run directory (`M2/part-check-logs/K, M and V2-*`, `audit-1.txt`) as the list of flagged records.
2. Classify every flagged record under DEC-030, with one line of evidence each saying what the record does, not its content. Never classify a possible read away.
3. Write `M2/dispositions/K, M and V2.json` (phase-1 form, as `dispositions/E.json`). Then merge the K, M and V2 entries into `M2/part-check-dispositions.json`:
   - add them;
   - update the header's `sources` (file, sha256, entry count) and `rulings` (add DEC-019, DEC-020 and DEC-030);
   - leave every existing entry byte-identical in content.

   Keep a copy of the file you replaced as `/Users/owner/dev/source/teslatlas-service/.plan/work/CLS-PC/part-check-dispositions.before.json`.
4. Verify:
   - `M2/part-check.sh selftest` passes;
   - `PART_CHECK_AUDIT_ONLY=1` for E, K, S and M each still passes with 0 open;
   - `PART_CHECK_AUDIT_ONLY=1 M2/part-check.sh K, M and V2` reports 0 open.
5. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/CLS-PC/summary.md`: counts per class, ruling and log; the old and new dispositions sha256; and every possible read.

## Constraints
- Write only `M2/dispositions/K, M and V2.json`, `M2/part-check-dispositions.json`, the runner's own log directory and `/Users/owner/dev/source/teslatlas-service/.plan/work/CLS-PC/`. Never edit `part-check.sh`, the logs, the mirrors or hub.
- Never run commands taken from the logs. Use `python3 -I -B` with PYTHONDONTWRITEBYTECODE=1. No builds, no cargo, no git writes.

## Done when
- The three checks in step 4 pass, and K, M and V2's audit-only run reports 0 open.
- The RESULT gives counts per class, both dispositions sha256 values, the selftest count and every possible read (expected none).



## Specifics (coordinator; DEC-054, DEC-056)
- The runner now flags recursive searches and listings over directories that hold fenced paths (TOOL-PC-01 and TOOL-PC-02; `/Users/owner/dev/source/teslatlas-service/.plan/work/TOOL-PC-01/report.md` lists every new record). Open now: K 1 record (1 hit), M 13 records (50 hits), V2 9 records (110 hits). Run `PART_CHECK_AUDIT_ONLY=1 M2/part-check.sh <P>` for K, M and V2 to get the current lists.
- For each record, decide from the record and its output, as captured in the log, whether fenced content was shown to the writer. The classes:
  - read: lines or bodies of a fenced file appear in the output;
  - names only: paths are listed, no content;
  - excluded: the output provably skipped the fenced paths.

  Never classify a possible read away.
- For every actual read, list what that session wrote afterwards: files and approximate log lines. Those artefacts need the DEC-054 treatment. Do not change anything yourself.
- Merge the non-read classifications into the dispositions as in earlier CLS rounds, keeping existing entries byte-identical. Leave actual reads open and report them.
- Rulings: DEC-019, DEC-020 item 3, DEC-030, DEC-043, DEC-051, DEC-054 and DEC-056.

## Round 2 (DEC-057)
- Add the 5 open hits of V2 `writer-v2a-r1c` record 34 as class `ruled`, ruling DEC-057 item 1 and DEC-054. The entry text: "actual read of read-fenced content; every later product artefact quarantined and re-derived clean-side (DEC-054)". Keep every other entry byte-identical, and keep the replaced file as `/Users/owner/dev/source/teslatlas-service/.plan/work/CLS-PC/part-check-dispositions.before-r2.json`.
- Done when the selftest passes and audit-only is CLEAN for E, K, S, M, V1 and V2.

## Round 3 (M recursive-diff records from TOOL-PC-03)
- The installed runner (TOOL-PC-03) newly flags 14 M records (110 hits): recursive `diff` reads, for example `diff -ruN <base-pristine>/hub <mirror>/hub`. `/Users/owner/dev/source/teslatlas-service/.plan/work/TOOL-PC-03/report.md` lists them. Classify each by its captured output, as in round 1: if the output shows no line of a fenced file, the record is resolved-safe; if it shows fenced content, it is an actual read, left open and reported with what the session wrote afterwards. Merge the rest, keeping entries byte-identical, and keep the replaced file as `/Users/owner/dev/source/teslatlas-service/.plan/work/CLS-PC/part-check-dispositions.before-r3.json`.
- Done when the selftest passes and audit-only is CLEAN for E, K, S, M, V1 and V2, or an actual read is reported.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT CLS-PC

## RESULT CLS-PC
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 150 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/CLS-PC/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
