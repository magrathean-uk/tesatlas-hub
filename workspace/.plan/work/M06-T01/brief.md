# Brief M06-T01 - Encrypted backup operation, round 2: close the three review findings

## Context
- Repository `/Users/owner/dev/source/teslatlas-service/hub`, your worktree on `task/M06-T01-backup-operation`, branched from `task/M01-T06-admit-v1v2`. Criteria: the block "### M06-T01" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M06-backups.md` (its acceptance lines, `verify:` and `files:`), and the milestone's Definition of Done.
- Process: DEC-070 and DEC-071 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`. Rule 1: no TeslaMate source code is copied, translated or adapted, and you never open TeslaMate's source or fetch external code; its documented behaviour, database schema and public interfaces are fair inputs. All code is our own.
- Builds: develop with `cargo check --locked`; run the block's focused tests before reporting. Cargo runs under the build lock (`/Users/owner/dev/source/teslatlas-service/scripts/dev/with-heavy-build-lock.sh`, slot `hub` once M01-T14 lands), nice 12, `CARGO_BUILD_JOBS=3`, at most 3 test threads, `RUSTUP_TOOLCHAIN=1.98.1`. On exit 75 wait and retry. If the sandbox blocks cargo, report partial with the exact commands for the coordinator.
- Notes: Round 2 on your branch at c43530f. Fix the three blocking findings in /Users/owner/dev/source/teslatlas-service/.plan/work/REV-M06-T01/result.md exactly: (1) the archive must use the password-based format and KDF the Backups decision names (read that decision in DECISIONS.md and the milestone; age with scrypt, or Argon2id), with parameters inside the memory budget and independent format or KDF test vectors; (2) no plaintext staging on disk at any point, SQLite side files included, with a test that inspects scratch while the operation runs; (3) snapshot pack pins taken under the publication gate, the gate released after the catalogue copy, pins held to completion or failure, and tests that run the real GC and compaction paths against the pins. For this round your files also include Cargo.toml and Cargo.lock (prefer a crate already in Cargo.lock; otherwise add the smallest well-known one and make sure the lock file changes only for it) and the minimal change in the GC and compaction code needed to honour the pin row; list every file outside src/storage/data_recovery in the RESULT. Coordinator run at c43530f: data_recovery 37 passed, backup_no_plaintext_staging 1 passed. Use HEAVY_BUILD_SLOT=hub for cargo; on exit 75 wait and retry. End with the RESULT block as the very last thing in your final message.

## Task
- Do exactly what the block says, within its `files:` list. Nothing else.

## Constraints
- Only the block's files. Never print secrets; no TeslaMate token is ever imported, stored, used or refreshed; no vehicle commands; no VPS access. UK English, no em dashes.

## Done when
- The block's verify command passes (or, if the sandbox blocks it, the RESULT gives the exact commands), and the RESULT lists the tests per acceptance line.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M06-T01

## RESULT M06-T01
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M06-T01/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
