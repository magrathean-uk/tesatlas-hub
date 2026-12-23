# Brief M05-T01 - apply the spot-check corrections to the gap list

## Context
- Your round-1 list: `/Users/owner/dev/source/teslatlas-service/.plan/work/M05-T01/gap-list.md`.
- The corrections: `.plan/work/CHK-M05-T01/check.md` (C1 to C9, written by terra), with its RESULT in `.plan/work/CHK-M05-T01/result.md`.
- Round 1 brief: `.plan/work/briefs/M05-T01.md`. Its constraints still apply.

## Task
1. Apply C1 to C9 exactly as check.md states; change nothing else.
2. Add an "exception match" note to each of the four proposed exclusions: row 9 partial, row 10 exact, row 12 none, row 14 none.
3. Keep the totals (15 accepted, 7 open, 4 proposed exclusions) unless a correction changes them.

## Constraints
- Write only `/Users/owner/dev/source/teslatlas-service/.plan/work/M05-T01/gap-list.md` and `/Users/owner/dev/source/teslatlas-service/.plan/work/M05-T01/notes.md`; read-only elsewhere. Quote no code. Start no background jobs.
- The RESULT block is mandatory and is the last thing you write.

## Done when
- `test -s /Users/owner/dev/source/teslatlas-service/.plan/work/M05-T01/gap-list.md` passes and C1 to C9 are all applied.
- The RESULT block lists each correction with the gap-list.md line it changed.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M05-T01

## RESULT M05-T01
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 80 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/M05-T01/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone.
