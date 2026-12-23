# Brief CLS-V2 - classify the V2 fence-audit hits and merge them into the runner's dispositions (DEC-019, DEC-030)

## Context
- Placement: the workspace checkout, in place. Lab: `/Volumes/4TB/dev/lab/teslatlas-v7` (LAB below); M2 is `LAB/v7/G2-4/M2-prep`.
- Rulings: DEC-011, DEC-019, DEC-020 item 3 and DEC-030 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`. DEC-030 lists the classes you may use.
- V2 writer logs: every Codex rollout in `M2/part-V2/audit/m2v2a and m2v2b/`. Their hashes are in `/Users/owner/dev/source/teslatlas-service/.plan/work/M01-T02/audit-rollouts-*.sha256`; check them first.
- Runner: `M2/part-check.sh`. Merged dispositions: `M2/part-check-dispositions.json`, whose schema the E, K, S and M entries show. The key is (log_sha256, record, token, kind); entries carry `part`, `log`, `class`, `ruling`, `evidence`, `hits`, `sources`, `basis` and `record_class`. Honoured classes: guard-literal, path-mention, ruled, resolved-safe.
- Clean-room: quote no code and no fenced text in any plan file.

## Task
1. Run `PART_CHECK_AUDIT_ONLY=1 M2/part-check.sh V2` once and take its newest run directory (`M2/part-check-logs/V2-*`, `audit-1.txt`) as the list of flagged records.
2. Classify every flagged record under DEC-030, with one line of evidence each saying what the record does, not its content. Never classify a possible read away.
3. Write `M2/dispositions/V2.json` (phase-1 form, as `dispositions/E.json`). Then merge the V2 entries into `M2/part-check-dispositions.json`:
   - add them;
   - update the header's `sources` (file, sha256, entry count) and `rulings` (add DEC-019, DEC-020 and DEC-030);
   - leave every existing entry byte-identical in content.

   Keep a copy of the file you replaced as `/Users/owner/dev/source/teslatlas-service/.plan/work/CLS-V2/part-check-dispositions.before.json`.
4. Verify:
   - `M2/part-check.sh selftest` passes;
   - `PART_CHECK_AUDIT_ONLY=1` for E, K, S and M each still passes with 0 open;
   - `PART_CHECK_AUDIT_ONLY=1 M2/part-check.sh V2` reports 0 open.
5. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/CLS-V2/summary.md`: counts per class, ruling and log; the old and new dispositions sha256; and every possible read.

## Constraints
- Write only `M2/dispositions/V2.json`, `M2/part-check-dispositions.json`, the runner's own log directory and `/Users/owner/dev/source/teslatlas-service/.plan/work/CLS-V2/`. Never edit `part-check.sh`, the logs, the mirrors or hub.
- Never run commands taken from the logs. Use `python3 -I -B` with PYTHONDONTWRITEBYTECODE=1. No builds, no cargo, no git writes.

## Done when
- The three checks in step 4 pass, and V2's audit-only run reports 0 open.
- The RESULT gives counts per class, both dispositions sha256 values, the selftest count and every possible read (expected none).


## V2 specifics (coordinator)
- Writer logs: every `part-V2/logs/*/log.txt`: the pre-rebase rounds `writer-v2a-*` and `writer-v2b-*` of 6 November, `rebase-1` (a failed launch, no Codex records), `rebase-2` and `rebase-3` (M01-T04). There are no hash lists for these; record each log's sha256 in your summary.
- Rulings: DEC-019, DEC-020 item 3, DEC-030, DEC-043 and DEC-051. The V2 read fence is in `.plan/work/briefs/M01-T04.md` and in the V2 sheet `M2/part-V2/sheet/interface-sheet.md`: `source_token_envelope.rs`, `legacy_owner_credentials*`, `import/source_db/` and `storage/db/credential_pairs.rs` are read-fenced for V2 writers.
- The one real hit, `writer-v2a-r1c` record 56 (`exec:zsh-c:heredoc`, `source_token_envelope.rs`): decide from the record alone whether the file's content was read (an actual read is a breach), only named (for example in an exclusion or a path list), or written to. Say precisely what the record does. If it is a read, list the V2a delta files written after that record in the same session, because those would need a fresh-writer review.
- Possible reads stay open and are listed. Never classify a possible read away.

## Round 2 (coordinator, 10 November 2026)
- New and re-opened records since round 1:
  - `part-V2/logs/writer-v2a-c1-sandbox1/log.txt`: the blocked first launch of M01-T11 stage A, 1 record. It is a shasum glob of the mirror's own `inputs/`, like `writer-v2a-r1` record 21, which is already resolved-safe. Check the glob against `mirrors/m2v2a/approved-inputs.json`.
  - `part-V2/logs/fix1/log.txt` record 2: a directory read of `v2a` and `v2b` from 6 November. It re-opened for the trees the coordinator created on 9 November between 22:08 and 22:09 UTC (`v2a/rebase-round-1/snapshot`, `v2a/complete-start/snapshot`, `v2b/rebase-round-1/snapshot`; DEC-062), after the log's last write on 6 November at 15:03. Follow the dispositions of the sibling expansions of the same record, and give the creation evidence.
  - `part-V2/logs/writer-v2a-c1/log.txt`: the stage A session, 9,199 s. Rulings: DEC-039 item 4, DEC-051, DEC-062 and DEC-065. Its build logs are in `writer-logs/`.
- Same task and checks as round 1: V2 audit-only 0 open, or the possible reads listed; selftest 368/368; other parts unchanged. Merge into `M2/part-check-dispositions.json` with a `.before-cls-v2-r2` backup.

## Round 3 (coordinator, 10 November 2026)
- New logs since round 2: `part-V2/logs/writer-v2a-c1b/` to `part-V2/logs/writer-v2a-c1f/` (each `log.txt`, with the build logs in `writer-logs/`): the M01-T11 stage A continuations under DEC-065, DEC-066 and DEC-067 (c1f is continuation 5, 4,445 s). The current audit has 69 open records (19 real, 50 unverifiable), all in these five logs: `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-check-logs/V2-20261110T113915Z-59357/audit-1.txt`.
- Rulings: DEC-030, DEC-038, DEC-039 item 4, DEC-051, DEC-062, DEC-065, DEC-066 and DEC-067 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`, and the brief's addenda for those rulings in `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/M01-T11.md` (among them the incident rule: a no-content fence slip is recorded and the session continues). The writer's own notes per continuation are `/Users/owner/dev/source/teslatlas-service/.plan/work/M01-T11/notes-a-c1b.md` to `notes-a-c1f.md`; c1f reports 0 outside-fence content reads and 2 environment exceptions (the clean-development skill read, DEC-051 and DEC-062).
- Same task and checks as round 1: V2 audit-only 0 open, or the possible reads listed with evidence; selftest passes; other parts unchanged. Merge into `M2/part-check-dispositions.json` with a `.before-cls-v2-r3` backup.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT CLS-V2

## RESULT CLS-V2
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/CLS-V2/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
