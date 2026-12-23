# Brief REV-M06-T02 - independent review of M06-T02 at 6c29dc1

## Context
- Repository `/Users/owner/dev/source/teslatlas-service`, frozen commit `6c29dc1` (branch `task/M06-T02-backup-authenticity-secrets`). Review `git diff main...6c29dc1` only.
- Criteria: the block "### M06-T02" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M06-backups.md`; DEC-070 and DEC-071 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md` (rule 1: own code only, no TeslaMate source).
- Coordinator runs: writer at 6c29dc1, umask 022: backup_path_substitution 4, backup_secret_exclusion 3, restore_revocation 3, data_recovery 54 passed; notes in /Users/owner/dev/source/teslatlas-service/.plan/work/M06-T02/notes.md and result.md. Read the branch at /Volumes/4TB/dev/worktrees/hub/M06-T02 (range 4ac9cc0..6c29dc1); run no builds or tests. You are the other vendor, in a fresh context.

## Task
1. Correctness within the block's scope; skip style. Focus: the one and only review round (DEC-076). Look for: any way a backup, a directory generation or a restored catalogue can carry a refresh token, bearer, Fleet private key, credential ciphertext or their deleted remains (free pages, WAL, journal, temp files, the pin table, indexes); any way a restore can make a revoked device, a refused or pre-upgrade credential, or an old login usable again; any way an attacker who can write to the destination can substitute, rename, truncate, replay an older generation or plant a file so that rotation or stale-partial cleanup deletes a genuine generation or restore accepts a forged one; and whether the manifest authentication binds the file name, generation order and contents under the password-derived key without a downgrade path. Also check that POSIX admission is skipped only where the volume truly cannot enforce ownership. Report only such defects, with file, line and a concrete scenario; skip style, clippy, provenance and name-policy matters.
2. Rule 1: flag anything that looks copied or adapted from another project, or an attribution marker.
3. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M06-T02/findings.md`: numbered findings, each blocking or non-blocking, with path:line and the required fix. Write no code.

## Constraints
- Read-only except `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M06-T02/`. No builds and no git writes.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: 6c29dc1`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-M06-T02

## RESULT REV-M06-T02
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M06-T02/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
