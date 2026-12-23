# Brief {{TASK_ID}} - close the fence runner's directory-search blind spot (DEC-054 item 3)

## Context
- Placement: the workspace checkout, in place. M2 is `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep`. Runner: `M2/part-check.sh`; its contract is `M2/part-checklist.md`.
- The gap: CLS-V2 (`/Users/owner/dev/source/teslatlas-service/.plan/work/CLS-V2/summary.md`, the L06 paragraph) found that writer-v2a-r1c record 34 was a context search over directories. Its output showed read-fenced files, but the runner raised no hit: the operands were directories, and no fenced token was in the command. Rulings: DEC-011, DEC-019, DEC-030 and DEC-054 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`.

## Task
1. Work on a copy, `M2/part-check.sh.next`. Extend the command analysis so that every recursive search or listing counts as a possible read of each fenced path under its operands: `rg`, `grep -r` and `-R`, `ag`, `git grep`, `find` with any action or print, `ls -R`, `tree`, `fd`, and shell globs like `cat dir/*`. This applies whether or not context flags are given, and also when the operand is `.` or the working directory and that directory holds a fenced path. The fenced paths are each part's pinned read-fence paths and FENCE tokens.
   - The command's own exclusions remove the flag only when they provably cover the fenced paths: `rg -g '!…'` and `--glob`, `grep --exclude` and `--exclude-dir`, and `find -not -path` or `-prune`.
   - Keep every existing behaviour unchanged.
2. Selftests in the runner's selftest:
   - the record 34 shape, which must flag;
   - the same command with covering exclusions, which must not flag;
   - a recursive listing of a parent of a fenced directory, which must flag;
   - a search over an unrelated directory, which must not flag.

   Run `part-check.sh.next selftest`: all pass, including the old 158.
3. With no other `part-check.sh` process running (check with `pgrep -f part-check.sh`), swap atomically: copy the old runner to `M2/part-check.sh.before-tool-pc-01`, then `mv part-check.sh.next part-check.sh`. Re-run `selftest`.
4. Run `PART_CHECK_AUDIT_ONLY=1 part-check.sh <P>` for E, K, S, M, V1 and V2, and for `independence` if an `ind-*` mirror exists. For each, report:
   - the open count before and after;
   - every new open record (log, record number, kind and the fenced path it would cover).

   Do not classify them; CLS rounds follow.
5. Write `{{WORK_DIR}}/report.md`: the change, its tests, and the per-part audit results with the new records listed.

## Constraints
- Write only `M2/part-check.sh` (by the atomic swap), `M2/part-check.sh.next`, `M2/part-check.sh.before-tool-pc-01`, the runner's own fixture and log directories, and `{{WORK_DIR}}/`. Never edit dispositions or writer logs.
- No git writes. `python3 -I -B` with PYTHONDONTWRITEBYTECODE=1.

## Done when
- The selftest passes, including the new cases. The swap is done. The RESULT gives the per-part open counts before and after, and the number of new records per part.
