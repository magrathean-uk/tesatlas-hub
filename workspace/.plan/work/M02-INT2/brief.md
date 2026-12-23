# Brief M02-INT2 - integrate batch 3 and run each suite once

## Context
- Decisions: `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`, DEC-076, DEC-081, DEC-082 and DEC-083 only. Rule 1 (DEC-070): no TeslaMate source is read, copied or adapted.
- Your worktree starts at hub `main` (4ac9cc0). Five finished branches, each with its notes under `/Users/owner/dev/source/teslatlas-service/.plan/work/<task>/` (`result.md`, `notes.md`):
  - `task/M02-T10-operator-window-authority` at aa7c2c8 (operator commands behind the running service; round 2 closed eight review findings).
  - `task/M06-T02-backup-authenticity-secrets` at 9625436 (round 2 closed six review findings).
  - `task/M06-T07-backup-large-catalogue` at 18cac8d, written on top of M06-T02 round 1 (6c29dc1), so it overlaps round 2 in `src/storage/data_recovery/encrypted_backup.rs` (the import block, and `DROP_PACK_PIN_TABLE`, which round 2 extended to drop `backup_runs` while M06-T07 moved the pin table into `migrate()` and empties it at seal).
  - `task/M02-T08-mac-app-no-source-key` at 0561f3b and, on top of it, `task/M04-T03-mac-app-collection-status` at 71a7bfd (Mac app, written on top of M02-T10 round 1 at aac92c4).

## Task
1. Merge with merge commits (never a rebase), in this order: M02-T10, M06-T02, M06-T07, M04-T03 (it contains M02-T08). Resolve conflicts keeping both intents. For the backup files: round 2's authenticated retention, recorded abandoned runs and claimed removals hold, and M06-T07's schema-created pin table and encrypted scratch path hold; `backup_runs` must be treated consistently with the pin table (created by migration, emptied at seal, never exported).
2. The Mac app was written against M02-T10 round 1. Round 2 authenticates the resident service by its executable and peer, added an owner-authorised bootstrap and signed issuer rotation, and a recovery state. Check every command, flag, status field and refusal code the app uses against the merged CLI and service, and fix the app side where it no longer matches (list each change). Do not change the service to suit the app.
3. `cargo check --locked --tests` until it compiles. Classify every new tracked file in `provenance-manifest.json`; `python3 scripts/verify-repository-layout.py`, `python3 scripts/verify-provenance.py`, `python3 scripts/verify-name-policy.py --strict` and `python3 scripts/verify-own-code.py` must pass.
4. The one run of each suite for this batch (DEC-081), with `umask 022`, each under `run-job` with its job folder on the 4TB outside any repository: `cargo test --locked --lib -- --test-threads=3`; `cargo test --locked --bin teslatlas-hub -- --test-threads=3`; `cargo test --locked --test cli_admission`; `scripts/test-macos-appkit.sh`. For the AppKit run record the executed test count and that `CollectionStatusTests` ran (M04-T03's own focused run printed no count). If a suite fails, fix test-side causes and re-run only the failing tests by name; a product fault is listed with file, line and the failing assertion, not patched, unless it is a merge mistake of your own.
5. No clippy.

## Constraints
- Product code changes are limited to what the merges need and the Mac app alignment of step 2. No behaviour change in the service.
- AppKit rules: no window activation, no test window in front, built-in screen only.
- Use `HEAVY_BUILD_SLOT=hub`, `CARGO_BUILD_JOBS=3`, toolchain 1.98.1, nice 12 through `scripts/dev/run-worktree.sh` with `retry-lock.sh` and `with-heavy-build-lock.sh` in front; on exit 75 wait and retry. Leave no job running.
- No `git add -A`, no `--no-verify`, no rebase, no push. Commit after each merge and each fix with explicit pathspecs. Never print secrets. UK English.
- Put the RESULT block together before the last long run finishes and update it with the counts, so a timeout does not lose it. Two failed approaches on one failure: stop on it, record both, carry on.

## Done when
- The branch holds the merges and fixes, `git status` is clean, and the four suite results on the final commit are recorded with logs in `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M02-INT2/logs/`.
- The RESULT gives the final commit id, the counts of each suite, every conflict and how it was resolved, every Mac app change, every test changed, and every product fault found.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M02-INT2

## RESULT M02-INT2
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M02-INT2/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
