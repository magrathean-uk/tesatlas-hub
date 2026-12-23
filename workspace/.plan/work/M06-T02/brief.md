# Brief M06-T02 - Backup authenticity, round 2: close the six review findings

## Context
- Repository `/Users/owner/dev/source/teslatlas-service/hub`, your worktree on `task/M06-T02-backup-authenticity-secrets`, branched from `main`. Criteria: the block "### M06-T02" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M06-backups.md` (its acceptance lines, `verify:` and `files:`), and the milestone's Definition of Done.
- Process: DEC-070 and DEC-071 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`. Rule 1: no TeslaMate source code is copied, translated or adapted, and you never open TeslaMate's source or fetch external code; its documented behaviour, database schema and public interfaces are fair inputs. All code is our own.
- Builds (DEC-081, bulk testing): develop with `cargo check --locked`; run the block's own verify filter once, at the end, and nothing wider. No full `cargo test --lib`, no clippy, no repeat runs and no extra regression filters: the coordinator runs one full suite per integrated batch. Cargo runs under the build lock (`/Users/owner/dev/source/teslatlas-service/scripts/dev/with-heavy-build-lock.sh`, slot `hub` once M01-T14 lands), nice 12, `CARGO_BUILD_JOBS=3`, at most 3 test threads, `RUSTUP_TOOLCHAIN=1.98.1`. On exit 75 wait and retry. If the sandbox blocks cargo, report partial with the exact commands for the coordinator.
- Notes: Round 2 on your branch at 6c29dc1. Fix the six blocking findings in /Users/owner/dev/source/teslatlas-service/.plan/work/REV-M06-T02/result.md exactly as each 'Required fix' says. Summary: (1) the newest archive counts for retention only after the complete published generation is authenticated and its identity is the object that was written; if that cannot be established, older generations are kept. (2) A candidate counts or is deleted only after full authentication, member digests and trailer included. (3) A complete authenticated generation found under a partial name is preserved; partial cleanup needs trusted abandoned-run state, not a name and a UUID. (4) Removal claims the candidate atomically into a protected namespace through directory handles and authenticates the claimed object; where that protection is not available nothing is deleted. (5) POSIX admission applies wherever the volume enforces ownership, removable or not. (6) Admission inspects ACLs through held descriptors and refuses grants that let another account write, add or delete (see the existing case at src/platform/private_directory/tests.rs:300). The rule behind all six: when in doubt, keep every existing generation and report, never delete. Each finding gets a test that plays the reviewer's scenario and fails without the fix; name the six in the RESULT. M06-T07 is being written in parallel on top of 6c29dc1 in the catalogue-copy path of encrypted_backup.rs; keep your edits to rotation, cleanup, removal and backup_admission.rs. Bulk testing (DEC-081): cargo check --locked --tests while working; backup_path_substitution, backup_secret_exclusion, restore_revocation and data_recovery once at the end, umask 022; no full suite, no clippy. Use HEAVY_BUILD_SLOT=hub; on exit 75 wait and retry; long runs under run-job, none left running. Commit in small steps. End with the RESULT block as the very last thing in your final message.

## Task
- Do exactly what the block says, within its `files:` list. Nothing else.

## Constraints
- Only the block's files. Never print secrets; no TeslaMate token is ever imported, stored, used or refreshed; no vehicle commands; no VPS access. UK English, no em dashes.

## Done when
- The block's verify command passes (or, if the sandbox blocks it, the RESULT gives the exact commands), and the RESULT lists the tests per acceptance line.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M06-T02

## RESULT M06-T02
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M06-T02/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
