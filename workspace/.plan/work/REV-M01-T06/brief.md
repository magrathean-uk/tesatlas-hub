# Brief REV-M01-T06 - independent review of M01-T07 at 9217497

## Context
- Repository `/Users/owner/dev/source/teslatlas-service/hub`, frozen commit `9217497` (branch `task/M01-T06-admit-v1v2`). Review `git diff main...9217497` only.
- Criteria: the block "### M01-T07" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M01-goal2-parts.md`; DEC-070 and DEC-071 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md` (rule 1: own code only, no TeslaMate source).
- Coordinator runs: M01-T13 at 976001b: cargo test --locked --lib 3,293 passed, 0 failed, 15 ignored; V2 frozen selections pass; details in /Users/owner/dev/source/teslatlas-service/.plan/work/M01-T13/result.md and its notes and evidence beside it; admission notes in /Users/owner/dev/source/teslatlas-service/.plan/work/M01-T06/. You are the other vendor, in a fresh context.

## Task
1. Correctness within the block's scope; skip style. Focus: the one and only review of the stack (DEC-076, DEC-078), two lenses in one job. Lens 1: V1 credential vault and V2 credential sign-in production code against DEC-065 to DEC-069 and the DEC-068 C5-X8 reading: no path stores, logs or returns a credential in plaintext; refresh and sign-out leave no usable secret behind; debug bridges are unreachable in release builds; failure paths fail closed. Lens 2: the retirement in M01-T13 removed only replaced code and dead tests, the tests it rewrote still prove what the removed ones proved, and nothing in the stack is copied or adapted from TeslaMate (rule 1; do not open its source). Report only defects with a file and line and a concrete failure scenario, most serious first, at most 12; skip style, provenance, name-policy and clippy matters.
2. Rule 1: flag anything that looks copied or adapted from another project, or an attribution marker.
3. Write `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/REV-M01-T06/findings.md`: numbered findings, each blocking or non-blocking, with path:line and the required fix. Write no code.

## Constraints
- Read-only except `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/REV-M01-T06/`. No builds and no git writes.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: 9217497`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-M01-T06

## RESULT REV-M01-T06
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/REV-M01-T06/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
