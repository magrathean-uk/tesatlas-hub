# Brief REV-M02-T02 - independent review of M02-T02 at c5729de

## Context
- Repository `/Users/owner/dev/source/teslatlas-service`, frozen commit `c5729de` (branch `task/M02-T02-own-login-default`). Review `git diff task/M01-T06-admit-v1v2...c5729de` only.
- Criteria: the block "### M02-T02" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M02-token-guard.md`; DEC-070 and DEC-071 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md` (rule 1: own code only, no TeslaMate source).
- Coordinator runs: writer at c5729de: source_credential_disabled 8 lib and 2 bin tests pass, own_login_default 2 pass; notes in /Users/owner/dev/source/teslatlas-service/.plan/work/M02-T02/notes.md and result.md. Read the branch at /Volumes/4TB/dev/worktrees/hub/M02-T02; the range to review is the writer's own commits (168ad9a, c828757, 2188e89, c5729de), not the merge 9413023 of the stack. Run no builds or tests. You are the other vendor, in a fresh context.

## Task
1. Correctness within the block's scope; skip style. Focus: the one and only review round (DEC-076): find any way a source-derived credential pair can still be read, imported, stored, loaded or used. Trace every entry point: default configuration, config keys and environment, each CLI verb and flag (migrate, setup, setup-fleet, source database-check, recovery), the importer's reads of the source database, the vault's load and store paths by origin, the launch agent, and the refusal-only shims kept until M02-T10 (rulings R6 in /Users/owner/dev/source/teslatlas-service/.plan/work/M02-T01/rulings.md). Check that every refusal happens before any secret file is opened or any network or database connection is made, that refused rows already in a store cannot be used after upgrade, and that the test fixtures' own-login seeding (CredentialEntry::own_login_fixture) is unreachable in a release build. Also judge the three items the writer lists as not done (host-id binding in the envelope, recovery bundle refusal of the pre-upgrade owner key, re-sealing non-admitted rows on rotation): does leaving them open let a source pair be used. Report only such paths, with file, line and call chain; skip style, clippy, provenance and name-policy matters.
2. Rule 1: flag anything that looks copied or adapted from another project, or an attribution marker.
3. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M02-T02/findings.md`: numbered findings, each blocking or non-blocking, with path:line and the required fix. Write no code.

## Constraints
- Read-only except `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M02-T02/`. No builds and no git writes.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: c5729de`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-M02-T02

## RESULT REV-M02-T02
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M02-T02/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
