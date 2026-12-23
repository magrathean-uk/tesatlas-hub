# Brief M02-INT3 - integrate batch 4 and run each suite once

## Context
- Decisions: `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`, DEC-076, DEC-081 and DEC-083 only. Rule 1 (DEC-070): no TeslaMate source is read, copied or adapted.
- Your worktree starts at hub `main` (4faacea). Three finished branches, each with notes under `/Users/owner/dev/source/teslatlas-service/.plan/work/<task>/` (`result.md`, `notes.md`):
  - `task/M06-T04-mac-app-backup-devices` at 8b63a07. It is a chain: the purge command round 1 (M02-T11, 3404020), deprecated aliases (M05-T05, 3502a81), backup schedule and `backup-now` (M06-T03, 763ea64), then the Mac app's backups, `backup-status` and device list (M06-T04).
  - `task/M02-T11-purge-refused-credentials` at b88e2e9: round 2, the service authenticates every requester in `src/runtime/operator/channel.rs` before reading a request. M06-T03 and M06-T04 added forwarded verbs to the same files after round 1, so expect a conflict there; every forwarded verb, old and new, must go through the peer check.
  - `task/M04-T01-collector-hardening` at 362a072 (round 2 closed six review findings; it touched `src/collection/collector/**` and `src/storage/db/identity_and_audit.rs`).

## Task
1. Merge with merge commits (never a rebase): M06-T04, then M02-T11, then M04-T01. Resolve conflicts keeping both intents.
2. `cargo check --locked --tests` until it compiles (M06-T03 added a `backup` field to the configuration that test fixtures on the other branches may now need). Classify every new tracked file in `provenance-manifest.json`; `python3 scripts/verify-repository-layout.py`, `python3 scripts/verify-provenance.py`, `python3 scripts/verify-name-policy.py --strict` and `python3 scripts/verify-own-code.py` must pass.
3. The one run of each suite for this batch (DEC-081), with `umask 022`, each under `run-job` with a new job folder on the 4TB outside any repository: `cargo test --locked --lib -- --test-threads=3`; `cargo test --locked --bin teslatlas-hub -- --test-threads=3`; `cargo test --locked --test cli_admission`; `cargo test --locked --test delivery_restart -- --test-threads=3`; `scripts/test-macos-appkit.sh` (record the executed test count and that `BackupSettingsTests` and `DeviceListTests` ran; their own focused run printed no count). If a suite fails, fix test-side causes and re-run only the failing tests by name; a product fault is listed with file, line and the failing assertion, not patched, unless it is a merge mistake of your own.
4. No clippy.

## Constraints
- Product code changes are limited to what the merges need. No behaviour change beyond that.
- AppKit rules: no window activation, no test window in front, built-in screen only.
- Use `HEAVY_BUILD_SLOT=hub`, `CARGO_BUILD_JOBS=3`, toolchain 1.98.1, nice 12 through `scripts/dev/run-worktree.sh` with `retry-lock.sh` and `with-heavy-build-lock.sh` in front; on exit 75 wait and retry. Never delete or reuse a job folder. Leave no job running.
- No `git add -A`, no `--no-verify`, no rebase, no push. Commit after each merge and each fix with explicit pathspecs. Never print secrets. UK English.
- Draft the RESULT block before the last long run and fill in the counts, so a timeout does not lose it. Two failed approaches on one failure: stop on it, record both, carry on.

## Done when
- The branch holds the merges and fixes, `git status` is clean, and the five suite results on the final commit are recorded with logs in `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M02-INT3/logs/`.
- The RESULT gives the final commit id, the counts of each suite, every conflict and how it was resolved, every test changed, and every product fault found.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M02-INT3

## RESULT M02-INT3
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M02-INT3/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
