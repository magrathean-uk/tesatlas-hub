# Brief REV-M00-T09 - confirm the M00-T09 toolchain fix (round 3, narrow)

## Context
- Repository `/Users/owner/dev/source/teslatlas-service/hub`, detached at the head of `task/M00-T09-hub-gate`. Change since round 2: `git diff f02eaab..HEAD`.
- Round 2 review: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M00-T09/result.md` (required change 1: every cargo step must run through the workspace environment). Author's round 3 report: `/Users/owner/dev/source/teslatlas-service/.plan/work/M00-T09/result.md`.

## Task
1. Confirm required change 1 is fixed: every cargo, test and audit path in `scripts/gate.sh` runs with the workspace environment (Rust 1.98.1), with `path:line`.
2. Confirm nothing else regressed: `sh -n scripts/gate.sh && scripts/gate.sh --dry-run quick && python3 scripts/verify-repository-layout.py && python3 scripts/verify-provenance.py`.

## Constraints
- Read-only; no builds; cite `path:line`.

## Done when
- summary starts `verdict: approve` or `verdict: changes-required`, then `reviewed: <head sha>`; the RESULT block is at most 30 lines.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-M00-T09

## RESULT REV-M00-T09
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/REV-M00-T09/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once; fold round notes into that one line.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone.
