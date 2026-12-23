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
