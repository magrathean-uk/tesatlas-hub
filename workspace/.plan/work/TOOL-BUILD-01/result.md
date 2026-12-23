## RESULT TOOL-BUILD-01
status: done
summary: Hub Cargo worktrees now share one target, `/Volumes/4TB/machine/cache/builds/cargo-target-hub`, when the caller sets no `CARGO_TARGET_DIR`. The `hub` heavy-build slot no longer borrows `app`.
summary: Smoke proof passed under the lock: `M01-T06` had 56 `Compiling` lines, `M05-T04` had 1 (`rustix`; the `teslatlas-hub` crate was not rebuilt). Shared directory is 329M.
summary: Evidence is in `.plan/work/TOOL-BUILD-01/evidence.md`, with logs in `logs/smoke-M01-T06.log` and `logs/smoke-M05-T04.log`.
changes: scripts/dev/run-worktree.sh; scripts/dev/with-heavy-build-lock.sh; scripts/dev/test-with-heavy-build-lock.sh; scripts/dev/test-run-worktree.sh (new); docs/development/ENVIRONMENT.md. Commit a8da5e3 on task/TOOL-BUILD-01-shared-hub-build-cache.
verification: `bash -n scripts/dev/*.sh` pass; `test-with-heavy-build-lock.sh` pass (9 checks); `test-run-worktree.sh` pass (9 checks); old scripts fail the new checks; `cargo check --locked` in `M01-T06` pass (56 Compiling) and `M05-T04` pass (1 Compiling).
risks: The shared target sits under `builds/` and is only pruned by hand; housekeeping preview showed no pruning of it, unlike `DerivedData`'s 14-idle-day rule. Cargo's own build-directory lock serialises builds that share the target. Old per-worktree `target/` folders (2 to 11 GB each) are untouched and remain for the coordinator to remove.
questions_for_g: none
