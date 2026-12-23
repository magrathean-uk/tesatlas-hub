# Brief REV-M02-T10 - independent review of M02-T10 at aac92c4

## Context
- Repository `/Users/owner/dev/source/teslatlas-service`, frozen commit `aac92c4` (branch `task/M02-T10-operator-window-authority`). Review `git diff main...aac92c4` only.
- Criteria: the block "### M02-T10" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M02-token-guard.md`; DEC-070 and DEC-071 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md` (rule 1: own code only, no TeslaMate source).
- Coordinator runs: writer at aac92c4, umask 022: cli_admission 7 of 7, collection_window 42 of 42, binary target 128 passed with ct077 fixed and passing by name; notes and evidence in /Users/owner/dev/source/teslatlas-service/.plan/work/M02-T10/ (notes.md, evidence.md, result.md). Read the branch at /Volumes/4TB/dev/worktrees/hub/M02-T10 (range 4ac9cc0..aac92c4); run no builds or tests. You are the other vendor, in a fresh context.

## Task
1. Correctness within the block's scope; skip style. Focus: the one and only review round (DEC-076). Look for: any operator command that reads a secret path, stdin or the store, or opens a network connection, before the refusal when no service runs; anything a local unprivileged process can do through the new local socket (who may connect, how the peer is authenticated, replay of a grant, oversized or malformed material, a socket left behind or pre-created by another account, path and permission checks); any way to open, extend or keep open a collection window without a valid signed grant through the forwarded verbs; whether serve really builds the window controller on the process-wide egress gate so that the collector can send only inside an Open window, and whether any code path starts the collector or a Tesla send outside the supervisor; whether removing the refusal-only shims (rulings R6 in /Users/owner/dev/source/teslatlas-service/.plan/work/M02-T01/rulings.md) left any raw-token or source-key input reachable; and whether migrate and restore-data can run while a window is open. Report only such defects, with file, line and a concrete scenario; skip style, clippy, provenance and name-policy matters.
2. Rule 1: flag anything that looks copied or adapted from another project, or an attribution marker.
3. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M02-T10/findings.md`: numbered findings, each blocking or non-blocking, with path:line and the required fix. Write no code.

## Constraints
- Read-only except `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M02-T10/`. No builds and no git writes.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: aac92c4`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-M02-T10

## RESULT REV-M02-T10
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M02-T10/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
