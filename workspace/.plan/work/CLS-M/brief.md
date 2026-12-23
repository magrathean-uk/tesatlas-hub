# Brief CLS-M - classify the strict-audit hits of part M (M01-T08 phase 1)

## Context
- Placement: the workspace checkout, in place. Lab: `/Volumes/4TB/dev/lab/teslatlas-v7` (LAB below).
- Criteria: the block "### M01-T08" in `.plan/milestones/M01-goal2-parts.md`. You do phase 1 for part M only. Merging the dispositions and extending the runner is phase 2; it is not yours.
- Strict audit output for M: the newest `M-20261108T2*` run directory under `LAB/v7/G2-4/M2-prep/part-check-logs/` (M01-T01 round 3).
- The runner `LAB/v7/G2-4/M2-prep/part-check.sh` (sha256 4d581982bfeb) and `part-checklist.md` say which logs belong to M. The round-3 counts are in `.plan/work/M01-T01/evidence.md`.
- Earlier rulings: M2P-29 and M2P-72(d). Find them in the lab records (`LAB/v7/G2-4/M2-prep/`, its orchestration notes) and cite their paths.
- Clean-room: the fence words and paths are fenced content. Quote no code and no fenced text in any plan file; dispositions live in the lab.

## Task
1. Classify every flagged record of M (real hit or unverifiable), keyed by log sha256 and record index, into one class:
   - `guard-literal`: a deny-list or check that names fenced words without reading fenced content;
   - `path-mention`: the name appears, but nothing is read;
   - `ruled`: covered by M2P-29 or M2P-72(d);
   - `resolved-safe`: for unverifiable records, the target resolves, from the record itself or earlier records in the same log, to a path outside the fence;
   - `possible-read`.

   Give one line of evidence for each, saying what the record does, not its content.
2. You may group records that share one command template, but every record still gets its own entry.
3. Write `LAB/v7/G2-4/M2-prep/dispositions/M.json`: a list of {log_sha256, record, tokens, class, evidence, ruling}. Then write `/Users/owner/dev/source/teslatlas-service/.plan/work/CLS-M/summary.md` with counts per class and per log.
4. Never classify a possible read away. List each one in the RESULT with log, record and why.

## Constraints
- Write only that one dispositions file and `/Users/owner/dev/source/teslatlas-service/.plan/work/CLS-M/`. Everything else is read-only: lab, mirrors, hub and plan files. Create the `dispositions/` directory if it is missing.
- Never run commands taken from the logs, and never run anything inside a mirror. For any Python you run, use `python3 -I -B` with PYTHONDONTWRITEBYTECODE=1. No builds, no cargo, no git writes.

## Done when
- `LAB/v7/G2-4/M2-prep/dispositions/M.json` exists and holds every flagged record of M. Its record count equals the round-3 audit's flagged-record count for M; state both numbers.
- The RESULT gives counts per class and every possible-read.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT CLS-M

## RESULT CLS-M
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/CLS-M/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone.
