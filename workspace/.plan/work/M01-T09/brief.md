# Brief M01-T09 - M01-T09 round 3 (manager rulings, DEC-021)

## Context
- Earlier briefs: `.plan/work/briefs/M01-T09.md` and `M01-T09-r2.md`. Their constraints apply, including the atomic `.new` then `mv` install.
- Final review: `.plan/work/REV-M01-T09/result-r2.md`.
- There is no third review. The manager accepts this round on the selftest and the four clean audits, so every case must be real.

## Rulings
1. Remove the glob literal-spelling floor (`GLOB_SPELL`). A read or search glob is a hit when its expansion could match any fenced path or fenced root, case-insensitive. Exclusion globs stay exclusions.
2. JavaScript tool calls resolve their operands against their own literal `workdir`, falling back to the turn cwd.
3. Any tool-call input whose shape the runner does not parse (including a bare string `input`) is class `unverifiable`.
4. Selftest: add S17, S18, S23 and S24 from the review, each expecting a hit or unverifiable. Add controls: a glob that cannot match any fenced path passes. Keep all 133 existing cases.
5. Rerun the audit-only checks for E, K, S, M and V2. Classify and disposition every new hit as in M01-T08. A possible read stops the task.

## Done when
- This passes: `part-check.sh selftest && for p in E K S M; do PART_CHECK_AUDIT_ONLY=1 part-check.sh "$p" || exit 1; done` (full lab paths).
- The RESULT gives the new hashes and the new hits per part with their classes.

## Relaunch note
- A previous round-3 attempt ran out of turns before installing anything. The live runner is still the round-2 runner, sha256 9eca0d5774c8. Its partial work is in `LAB/v7/G2-4/M2-prep/part-check-logs/M01-T09/r3/` and `part-check-dispositions.json.new` (written 01:59). Reuse it if it is sound, otherwise discard the `.new` file by overwriting it; never delete the live files. Work in small steps and install as soon as the selftest passes.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M01-T09

## RESULT M01-T09
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/M01-T09/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone.
