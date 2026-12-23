# Brief REV-M07-T01-r2 - re-verify the corrected M07-T01 decision

## Context
- Your working directory is a frozen snapshot of the public hub repository at its main head.
- Corrected findings, revision 2 (read only): `/Users/owner/dev/source/teslatlas-service/.plan/work/M07-T01/decision.md` and `/Users/owner/dev/source/teslatlas-service/.plan/work/M07-T01/result.md`.
- The round-1 review: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M07-T01/result.md`.

## Task
1. For each round-1 item marked refuted or unclear, state whether revision 2 now matches the code, with `path:line`.
2. Check that Option A and Option B are each stated accurately, with their consequences for App v7 and the Hub plan; name factual errors only, not preferences.

## Constraints
- Read-only; no builds, servers or test suites; cite `path:line`, never paste code.

## Done when
- summary starts `verdict: approve` when every corrected fact matches the code and both options are stated accurately, otherwise `verdict: changes-required` listing each error; then `reviewed: <hub head sha>`. The RESULT block is at most 40 lines.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-M07-T01-r2

## RESULT REV-M07-T01-r2
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/REV-M07-T01-r2/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
