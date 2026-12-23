# Brief ASSESS-hub-v2 - compress inventory slices into one assessment

## Context
- Repository: `/Users/owner/dev/source/teslatlas-service`. Placement: inplace (repository checkout; you write one file).
- Inputs: the slice results matching `/Users/owner/dev/source/teslatlas-service/.plan/work/INV-*/result.md`, expanded from the repository root.
- Output file: `/Users/owner/dev/source/teslatlas-service/.plan/work/assessment-hub.md`
- Old plans, when the slices cite them: `.plan/archive/` and the git history they reference.
- Slice results are luna output: evidence, not truth.

## Task
1. Read every slice result matching the pattern; list the files read on the verification line. Follow a slice's notes.md reference (`.plan/work/<slice-id>/notes.md`) when a claim a plan depends on needs it. A slice whose status is not done, or whose result is malformed, is listed under open questions and in "## Risks".
2. Merge them into `/Users/owner/dev/source/teslatlas-service/.plan/work/assessment-hub.md`, at most 150 lines, with these sections in order: "## What exists", "## What works", "## What is broken", "## Dead candidates", "## Old plan versus reality", "## Contradictions", "## Risks", "## Suggested module ownership map".
3. Deduplicate; keep the path on every claim; mark a claim only one slice made as "single-source".
4. Spot-check at least 10 percent of the claims (never fewer than 5) by opening the cited files or running a cheap rg. Prefer claims a plan would rest on: works, broken, dead.
5. End with "## Spot-check": each claim checked, confirmed or corrected, and the correction. Apply every correction in the body too.
6. The ownership map is a table: module, paths (globs), suggested owner role (terra or codex), depends on, verification command when known. Globs must not overlap.

## Constraints
- Write only `/Users/owner/dev/source/teslatlas-service/.plan/work/assessment-hub.md`, plus `/Users/owner/dev/source/teslatlas-service/.plan/work/ASSESS-hub-v2/` under the output contract. Do not edit slice results, code or any other `.plan/` file.
- Never paste file contents; reference paths and lines.
- No fact without a path; mark inferences "inferred".
- No builds or test suites; rg, ls, git log and targeted reads are enough.
- Do not commit; the orchestrator checkpoints.

## Done when
- `/Users/owner/dev/source/teslatlas-service/.plan/work/assessment-hub.md` exists with the nine sections in order and at most 150 lines (`wc -l` on the verification line).
- The spot-check covers at least 10 percent of the claims and every correction is applied.
- `### Findings` gives the five facts a plan must respect, the number of corrections and the open questions.
- The RESULT block is at most 40 lines.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT ASSESS-hub-v2

## RESULT ASSESS-hub-v2
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 40 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/ASSESS-hub-v2/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
