# Brief REV-M01-T01 - second review of the M01-T01 checklist and runner

## Context
- Placement: read-only. The files under review are lab files, not in git:
  - `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-checklist.md`, sha256 58044c2ce9e04f28ee6960ddd2d8feb4e8c201179f43b24246086612af64e9ec
  - `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-check.sh`, sha256 ec3f52661ec8a5ff93ce889bee3c0e0330a8b7e84a0ba7a04d9100360ca01f3a

  Check both hashes first.
- Round 1, all under `/Users/owner/dev/source/teslatlas-service/.plan/work/`:
  - your findings: `REV-M01-T01/result-r1.md` (the same text is in `result.md` until this run replaces it);
  - the author's answers: `M01-T01/review-r1-answers.md` and `evidence.md`;
  - the round-2 brief with the manager rulings: `briefs/M01-T01-r2.md`.
- Criteria: the block "### M01-T01" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M01-goal2-parts.md`. The new M01-T08 block in the same file is context only: it will classify the historic hits, and is not under review here.

## Task
This is the last review round; the manager rules on whatever remains after it.
1. For each round-1 finding: fixed, partly fixed or not fixed, with evidence.
2. Try to make the strict audit miss a real read of a fenced path or word. Construct concrete cases beyond the 33 selftest cases, for example a variable-built path, `xargs`, `sh -c` nesting, process substitution, `python3 -c` file reads, `git show <rev>:<path>`, `git grep` or tool `Read` records. Report each miss with its synthetic case.
3. Check that the selftest runs only in its own `mktemp -d` directory under `$TMPDIR`, removes nothing else, and that its pass condition is real.
4. Run `bash -n`, `part-check.sh BOGUS` (rc 2) and `part-check.sh selftest`. If the sandbox blocks writing to `$TMPDIR`, report it under risks. Do not run any part's tests (no cargo).

## Constraints
- Read-only everywhere except `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M01-T01/`. No builds, no git writes, never print secrets.
- Give each required change as `path:line`, the problem and the fix.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: part-check.sh ec3f52661ec8`.
- Findings hold the per-finding status, then misses with their synthetic cases, then selftest issues.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-M01-T01

## RESULT REV-M01-T01
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M01-T01/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone.
