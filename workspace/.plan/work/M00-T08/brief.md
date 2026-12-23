# Brief M00-T08 - confirm the Hub ownership map after the hub-docs rewording

## Context
- Round 1 (yours): `/Users/owner/dev/source/teslatlas-service/.plan/work/M00-T08/result.md`, with `evidence.md` and `match.py` in the same folder.
- The hub-docs row in `/Users/owner/dev/source/teslatlas-service/.plan/ARCHITECTURE.md` now reads `/*.md` (repository root only), as round 1 proposed; nothing else in the map changed.
- Repositories (read only): `/Users/owner/dev/source/teslatlas-service/hub` and `/Users/owner/dev/source/teslatlas-service/teslatlas-home-assistant`.

## Task
Re-run the matcher, or an equivalent check, over every tracked path of both repositories against the current rows under both the git pathspec and the gitignore reading, and report gaps and overlaps.

## Constraints
- Read-only except notes under `/Users/owner/dev/source/teslatlas-service/.plan/work/M00-T08/`; no git command that writes; paths only, never file contents.

## Done when
- summary starts `verdict: approve` when every tracked path falls in exactly one row of its repository, otherwise `verdict: changes-required` with the remaining gaps or overlaps and the row change you propose; then `reviewed: <hub sha> <home assistant sha>`. The RESULT block is at most 40 lines.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M00-T08

## RESULT M00-T08
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/M00-T08/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
