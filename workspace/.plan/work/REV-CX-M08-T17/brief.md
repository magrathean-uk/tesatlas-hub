# Brief REV-CX-M08-T17 - yes or no on the dependency updates that clear six advisories

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub`, frozen commit `66f2859d` (branch `task/M08-T17-dependency-advisories`, the task's two commits 6db139b2 and 38f083d7 merged with main 19c0649e). Review `git diff 19c0649e..66f2859d` (8 files, 70 lines added, 21 removed). Read with `git show`, `git diff` and `git grep`; do not check out or switch branches. A Claude model (Sonnet) wrote it.
- Why it exists. The release gate's dependency audit failed on six advisories (RUSTSEC-2026-0385 ctutils, -0459 libsqlite3-sys, -0391 zstd, -0403 and -0398 zstd-safe, -0410 zstd-sys). Five were cleared inside the current major versions. The SQLite one could not be: the owner's lead allowed the move to rusqlite 0.41.0 with libsqlite3-sys 0.39.0 and the bundled SQLite 3.54.0 (DEC-193), with the source changes that move needs.
- The Hub's store is one SQLite database in WAL mode (about 2 GB on the owner's Mac) that the installed older build wrote and that this build will open after an upgrade.
- The sources of both library versions are in the Cargo registry under `~/dev/machine/toolchains/rust/registry/src/` (read only). Read them for what changed between the versions; do not answer from memory of a changelog.

## Task
1. Is each version change the smallest that clears its advisory, and does the lock file move anything the task did not need to move? Is any advisory silenced by an ignore entry instead of cleared?
2. Do the source changes (`src/storage/db.rs`, `src/storage/db/store_opening.rs`, `src/storage/db/credential_pairs.rs` and the tests) keep the store's behaviour exactly: the open flags, the journal mode, the synchronous level, foreign keys, the busy timeout, every pragma set at open, defensive settings and extension loading? Name any default of rusqlite 0.41.0 or of the bundled SQLite 3.54.0 that differs from the version before in a way that changes durability, locking, statement behaviour or the file on disk.
3. Opening an existing store written by the older library: does the new library change anything in the file at open that the older one did not? Can the older installed build still open a store that the new build has written to (the upgrade keeps a way back for one release)?
4. Are the features of the bundled build unchanged (`Cargo.toml`), and does the Hub rely on any compile-time option that the new bundled build drops or changes?
5. Can the new test in `src/storage/db/tests/database_and_migrations.rs` fail for the fault it is named for?

Answer yes or no. Blocking means: a change in durability, locking, statement behaviour or the file format that can lose or corrupt stored data or stop the older build from opening the store; an advisory silenced instead of cleared; a version move beyond what was allowed. Anything else is a note, three at most, each with path:line.

Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M08-T17/findings.md`.

## Constraints
- Read-only except that folder. No builds, tests, git writes or network. No Keychain access of any kind (never run `security`).
- This is the one review of this change: list every defect class now.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: 66f2859d`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-CX-M08-T17

## RESULT REV-CX-M08-T17
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M08-T17/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M08-T17/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV-CX-M08-T17 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
