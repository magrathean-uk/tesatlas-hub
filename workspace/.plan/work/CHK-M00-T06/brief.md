# Brief CHK-M00-T06 - compile the zip 9.4.2 bump on the pinned toolchain

## Context
- Your working directory is a detached snapshot of `task/M00-T06-dep-audit` in the public hub repository.
- Its author compiled with the cargo on PATH (Rust 1.99.1, REV-M00-T09 round 2). The workspace pins Rust 1.98.1 through `/Users/owner/dev/source/teslatlas-service/scripts/dev/env.sh`; see `/Users/owner/dev/source/teslatlas-service/docs/development/ENVIRONMENT.md`.
- Heavy-build lock: `/Users/owner/dev/source/teslatlas-service/scripts/dev/with-heavy-build-lock.sh`; limits: the workspace `AGENTS.md`, "Lab and storage".

## Task
1. Load the workspace environment so that `cargo --version` and `rustc --version` report 1.98.1; record both.
2. Under the heavy-build lock, at nice 12 with 3 build jobs and 3 test threads: `cargo check --locked --all-targets`, then `cargo test --locked --lib terrain_cache` and `cargo test --locked --lib write_guard`.
3. Report exit codes and wall times; on a failure, the first error lines with `path:line`.

## Constraints
- Change nothing in the snapshot or the workspace; no git command that writes; logs under `$CLEAN_DEV_BUILDS/teslatlas-CHK-M00-T06/`; never set CARGO_TARGET_DIR by hand; one cargo process at a time.

## Done when
- summary starts `verdict: approve` when all three pass on 1.98.1, otherwise `verdict: changes-required` with the failure; then `reviewed: <head sha>`. The RESULT block is at most 30 lines.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT CHK-M00-T06

## RESULT CHK-M00-T06
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 150 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/CHK-M00-T06/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once; fold round notes into that one line.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone.
