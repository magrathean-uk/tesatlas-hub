# Brief REV-M03-T09 - independent review of M03-T09 at 1b5319c

## Context
- Repository `/Users/owner/dev/source/teslatlas-service`, frozen commit `1b5319c` (branch `task/M03-T09-importer-single-pass`). Review `git diff main...1b5319c` only.
- Criteria: the block "### M03-T09" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M03-import.md`; DEC-070 and DEC-071 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md` (rule 1: own code only, no TeslaMate source).
- Coordinator runs: cargo check --locked --tests passed; cargo test --locked --lib canonical_json single_pass_stage passed (6 tests); one warm import exit 0 with the same projected row count as before; the block verify (lib source_db) was deferred by the host slot and is covered by the batch library suite. You are the other vendor, in a fresh context.

## Task
1. Correctness within the block's scope; skip style. Focus: Same-vendor review on another account (the author was Opus on claude-3; Codex review capacity is held for the sign-in work), state that in your summary. Two commits: stage rows and projection-state payloads are now encoded in one pass by a new canonical JSON encoder with a fallback to the old two-pass path. Correctness only: can the single-pass bytes ever differ from the two-pass reference for any row shape the importer can meet (float formatting incl. negative zero, exponents, NaN or infinity handling, integer bounds, string escaping and non-BMP characters, key order, skipped or null fields, nested values), is the fallback taken for every shape the encoder does not prove, are accounting and the sealed digest computed over the same bytes, and do the five new tests prove byte identity rather than assume it. Read-only; run no builds or suites..
2. Rule 1: flag anything that looks copied or adapted from another project, or an attribution marker.
3. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M03-T09/findings.md`: numbered findings, each blocking or non-blocking, with path:line and the required fix. Write no code.

## Constraints
- Read-only except `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M03-T09/`. No builds and no git writes.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: 1b5319c`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-M03-T09

## RESULT REV-M03-T09
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M03-T09/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M03-T09/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV-M03-T09 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
