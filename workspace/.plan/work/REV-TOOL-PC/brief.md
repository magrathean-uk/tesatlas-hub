# Brief REV-TOOL-PC - independent review of the fence runner changes TOOL-PC-01 and TOOL-PC-02

## Context
- Placement: the workspace checkout, in place, read-only except `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-TOOL-PC/`. M2 is `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep`.
- Before: `M2/part-check.sh.before-tool-pc-01` (the runner before both changes; byte-equal to `part-check.sh.before-tool-pc-02`). After: `M2/part-check.sh` (installed by the coordinator). Contract: `M2/part-checklist.md`, which TOOL-PC-02 edited.
- Purpose: `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/TOOL-PC-01.md` (flag recursive searches and listings over directories that hold fenced paths, unless covering exclusions apply) and `TOOL-PC-02.md` (G1 own paths, G2 pending, G3 per-area fences, G4 writer-log location). Reports: `.plan/work/TOOL-PC-01/report.md` and `.plan/work/TOOL-PC-02/report.md`. Rulings: DEC-054, DEC-055 and DEC-056 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`.
- The writers were Codex; you are the other family, in a fresh context.

## Task
1. Diff before and after. Check correctness, looking for false negatives first: a directory search or listing that exposes fenced content but is not flagged. Check each tool form (`rg`, `grep -r`/`-R`, `ag`, `git grep`, `find`, `ls -R`, `tree`, `fd`, globs), `.` and working-directory operands, and exclusion parsing. An exclusion should count only when it truly covers the fenced paths, for example `-g '!x'` against `-g 'x'`, and the order of `--glob` arguments.
2. G1: can an `own|` path exempt a fenced token outside the area, or a read outside the own paths? G2: can `PENDING` hide a real log? G3: are per-area fences confined to their area? G4: can a writer place a fake log the runner trusts?
3. Selftests: do the new cases pin each behaviour, positive and negative? Name any missing case.
4. Run `M2/part-check.sh selftest`; reading and running the selftest is allowed. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-TOOL-PC/findings.md`: numbered findings with line numbers, each marked blocking or not.

## Constraints
- Read-only, apart from running the selftest and audit-only checks. No edits to the runner, dispositions or logs. No git writes.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: <sha256 of M2/part-check.sh>`.

## Round 2 (last review round; DEC-058)
- The installed runner is now TOOL-PC-03's (`M2/part-check.sh`); `part-check.sh.before-tool-pc-03` is the round-1 version you reviewed. The report is `/Users/owner/dev/source/teslatlas-service/.plan/work/TOOL-PC-03/report.md`. Your round-1 findings are `findings-r1.md`; leave it unchanged.
- For each round-1 item 1 to 8, 11 and 12, state whether it is fixed, with line numbers. Re-run your probes, `probe*.py`, against the installed runner. Look for new false negatives the fixes might have introduced, and for regressions: compare the audit-only results for E, K, S, M, V1 and V2 with the report's table.
- Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-TOOL-PC/findings.md`, each item marked blocking or not. The summary starts with the verdict, then `reviewed: <sha256 of M2/part-check.sh>`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-TOOL-PC

## RESULT REV-TOOL-PC
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-TOOL-PC/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
