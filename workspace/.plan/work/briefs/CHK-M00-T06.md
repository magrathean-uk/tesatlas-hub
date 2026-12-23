# Brief {{TASK_ID}} - compile the zip 9.4.2 bump on the pinned toolchain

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
