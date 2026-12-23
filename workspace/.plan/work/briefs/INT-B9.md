# Brief {{TASK_ID}} - integrate the backup line (M06-T08 to T11, T14, T15, T16) on the Hub stack, run each suite once

## Context
- Decisions: `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`, DEC-081, DEC-122, DEC-124, DEC-128 only. Rule 1 (DEC-070): no TeslaMate source is read, copied or adapted.
- Your worktree starts at `task/M01-T06-admit-v1v2` (15031ed: local main 8785aec plus the merged M02-T22). Two reviewed branches: `task/M06-T15-catalogues-staging-retention-repair` (17f7cf1; it holds M06-T08, T09, T10, T11, T14 and T15 in one line on bfa0f08; Codex approved under DEC-128) and `task/M06-T16-restore-rekeys-physical-state` (6d456ce, on 07c87b9 inside that line; Codex approved). M06-T12, T13 and T17 (Keychain) are NOT part of this batch.
- Read `hub/.plan/work/M06-T16/notes.md` (its list of covered tables) and `hub/.plan/work/M06-T15/result.md`.
- Extra notes: {{NOTES|none}}

## Task
1. Merge `task/M06-T15-catalogues-staging-retention-repair`, then `task/M06-T16-restore-rekeys-physical-state`, each with a merge commit (never a rebase). Resolve any conflict keeping both intents and list it (likely only module lines in `src/storage/data_recovery/tests.rs`).
2. `cargo check --locked --tests` on the merged tree; `python3 scripts/verify-repository-layout.py`, `python3 scripts/verify-provenance.py`, `python3 scripts/verify-name-policy.py --strict`, `python3 scripts/verify-own-code.py`.
3. The one run of each suite for this batch (DEC-081), with `umask 022`, each under `run-job` with a new short job folder under `/Volumes/4TB/dev/jobs/teslatlas-service/` (never inside a repository), waiting on `.done`: the whole library suite (`cargo test --locked --lib -- --test-threads 3`), the binary tests (`cargo test --locked --bin teslatlas-hub`), and the full AppKit suite (`scripts/test-macos-appkit.sh`). A failure: diagnose; a test-side fault you may fix with a commit; a product fault: stop on it and report (no product change beyond conflict resolution).
4. Compare M06-T16's list of covered tables with the merged schema: name any table that holds a signature or a physical receipt id and is not re-keyed at restore.

## Constraints
- HOST RULE (G's <other-project> sitting): before every build or test run read `<other-project> state file`. A run you expect to take under 30 minutes may start through hostload while `stopped` is null, `paused` is false and the step number in `last` is 4 or lower; a run over 30 minutes (the whole library suite, the full AppKit suite) starts only when `stopped` is not null (the sitting is over). Otherwise wait inside your run and re-check the file each minute. A 75 from the heavy-build lock means wait and retry.
- `HEAVY_BUILD_SLOT=hub`, `CARGO_BUILD_JOBS=3`, toolchain 1.98.1, nice 12 through `scripts/dev/run-worktree.sh` with `with-heavy-build-lock.sh` in front. AppKit tests never take focus. No simulator, no VM. Never install, launch or register the app; never touch the Keychain (rules: `/Users/owner/dev/source/teslatlas-service/.plan/work/M06-T17/incident-2026-11-14.md`).
- No `git add -A`, no `--no-verify`, no rebase, no push. Commit each merge and each fix with explicit pathspecs. Never print secrets or process environments. UK English, no em dashes.
- Draft the RESULT block before the last long run and fill in the counts, so a timeout does not lose it.

## Done when
- The branch holds the two merges, `git status` is clean, every suite result on the final commit is recorded with logs in `{{WORK_DIR}}/logs/`.
- Finish with the RESULT block and nothing after it (at most 40 lines): `## RESULT {{TASK_ID}}`, `status: done | partial | blocked`, `summary:` (final commit id; each suite's passed, failed, ignored; the table comparison), `changes:`, `verification:`, `risks:`, `questions_for_g:`.
