# Brief TOOL-BUILD-01 - one shared build cache for hub worktrees, and the Hub stops taking the App build slot

## Context
- Decision: `.plan/DECISIONS.md`, DEC-081 (read that entry only). Owner request, 11 November 2026: the Hub uses too much CPU.
- Cause: every hub task worktree under `$CLEAN_DEV_WORK/worktrees/hub/<task>` has its own `target/` (2 to 11 GB each, eleven of them today), so each task compiles every dependency and the Hub from scratch.
- Second problem: `scripts/dev/with-heavy-build-lock.sh` lets `HEAVY_BUILD_SLOT=hub` fall over to the `app` slot when `hub` is busy, which starves App builds.
- Files: `scripts/dev/run-worktree.sh`, `scripts/dev/with-heavy-build-lock.sh`, their tests under `scripts/dev/` (`test-*.sh`), `docs/development/ENVIRONMENT.md`, `.clean-development.json`, and the two build lines of `AGENTS.md` ("Lab and storage") only where they become wrong.
- Load the `clean-development` skill before choosing any path.

## Task
1. Shared cache. When `run-worktree.sh` runs a command in a hub worktree and the caller has set no `CARGO_TARGET_DIR`, it exports one stable shared target directory for all hub worktrees. Choose the location the way the machine already routes Xcode's shared DerivedData (a stable directory under the routed cache's builds area on the 4TB, not the per-session `$CLEAN_DEV_BUILDS`, never the internal drive, never inside a repository or worktree). In internal storage mode (no 4TB) keep today's per-worktree behaviour. A caller's explicit `CARGO_TARGET_DIR` keeps working under the existing validation. Home Assistant runs and the main `hub/` checkout are unchanged.
2. One Hub build at a time. In `with-heavy-build-lock.sh` the `hub` slot no longer falls over to the `app` slot: a Hub build that finds `hub` busy exits 75 as an App build does. `all` is unchanged.
3. Tests: extend the existing script tests so they fail without each change (shared directory chosen for a hub worktree; explicit directory honoured; internal mode unchanged; non-hub roots unchanged; a `hub` request never takes `app`).
4. Smoke proof, once, under the lock (`HEAVY_BUILD_SLOT=hub`, `CARGO_BUILD_JOBS=3`, nice 12, toolchain 1.98.1, `scripts/dev/retry-lock.sh` in front): run `cargo check --locked` through the wrapper in `/Volumes/4TB/dev/worktrees/hub/M01-T06` (branch `task/M01-T06-admit-v1v2`; read-only use, change nothing there), then in `/Volumes/4TB/dev/worktrees/hub/M05-T04`. Record that the artefacts land in the shared directory and that the second run compiles only the workspace crates (count of `Compiling` lines in each run). Put both logs in `/Users/owner/dev/source/teslatlas-service/.plan/work/TOOL-BUILD-01/logs/`. If another job holds the slot for more than 40 minutes, skip the smoke proof and say so.
5. Docs: `ENVIRONMENT.md` describes the shared cache, where it is, that Hub builds queue on one slot, and how to clear the cache (a path the owner or a session may remove, since it is rebuildable). Keep `.clean-development.json` accurate.

## Constraints
- You own only the files listed above, in this worktree. Do not touch `.plan/` except `/Users/owner/dev/source/teslatlas-service/.plan/work/TOOL-BUILD-01`, nor `hub/`, `app/`, or any file inside the hub worktrees.
- Do not delete any existing `target/` directory; removing the old per-worktree build folders is a separate step for the coordinator.
- Shell stays BSD-compatible (no GNU `timeout`, `sed -i ''`). Install nothing. Never print process environments.
- No `git add -A`, no `--no-verify`, no push. Commit with explicit pathspecs and a conventional message.
- UK English, hyphens not em-dashes.

## Done when
- `bash -n` passes for both scripts, and every `scripts/dev/test-*.sh` that covers them passes.
- The smoke proof is recorded (or skipped with the reason), and the RESULT gives the shared directory path, the two `Compiling` counts, the commit id and each file changed.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT TOOL-BUILD-01

## RESULT TOOL-BUILD-01
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 150 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/TOOL-BUILD-01/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
