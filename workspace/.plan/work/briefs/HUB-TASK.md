# Brief {{TASK_ID}} - {{TITLE}}

## Context
- Repository `{{REPO}}`, your worktree on `{{BRANCH}}`, branched from `{{BASE|main}}`. Criteria: the block "### {{TASK_ID}}" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/{{MILESTONE}}` (its acceptance lines, `verify:` and `files:`), and the milestone's Definition of Done.
- Process: DEC-070 and DEC-071 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`. Rule 1: no TeslaMate source code is copied, translated or adapted, and you never open TeslaMate's source or fetch external code; its documented behaviour, database schema and public interfaces are fair inputs. All code is our own.
- Builds (DEC-081, bulk testing): develop with `cargo check --locked`; run the block's own verify filter once, at the end, and nothing wider. No full `cargo test --lib`, no clippy, no repeat runs and no extra regression filters: the coordinator runs one full suite per integrated batch. Cargo runs under the build lock (`/Users/owner/dev/source/teslatlas-service/scripts/dev/with-heavy-build-lock.sh`, slot `hub` once M01-T14 lands), nice 12, `CARGO_BUILD_JOBS=3`, at most 3 test threads, `RUSTUP_TOOLCHAIN=1.98.1`. On exit 75 wait and retry. If the sandbox blocks cargo, report partial with the exact commands for the coordinator.
- Notes: {{NOTES|none}}

## Task
- Do exactly what the block says, within its `files:` list. Nothing else.

## Constraints
- Only the block's files. Never print secrets; no TeslaMate token is ever imported, stored, used or refreshed; no vehicle commands; no VPS access. UK English, no em dashes.

## Done when
- The block's verify command passes (or, if the sandbox blocks it, the RESULT gives the exact commands), and the RESULT lists the tests per acceptance line.
