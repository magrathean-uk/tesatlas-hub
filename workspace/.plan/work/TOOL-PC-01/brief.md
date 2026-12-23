# Brief TOOL-PC-01 - close the fence runner's directory-search blind spot (DEC-054 item 3)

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
5. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/TOOL-PC-01/report.md`: the change, its tests, and the per-part audit results with the new records listed.

## Constraints
- Write only `M2/part-check.sh` (by the atomic swap), `M2/part-check.sh.next`, `M2/part-check.sh.before-tool-pc-01`, the runner's own fixture and log directories, and `/Users/owner/dev/source/teslatlas-service/.plan/work/TOOL-PC-01/`. Never edit dispositions or writer logs.
- No git writes. `python3 -I -B` with PYTHONDONTWRITEBYTECODE=1.

## Done when
- The selftest passes, including the new cases. The swap is done. The RESULT gives the per-part open counts before and after, and the number of new records per part.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT TOOL-PC-01

## RESULT TOOL-PC-01
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/TOOL-PC-01/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
