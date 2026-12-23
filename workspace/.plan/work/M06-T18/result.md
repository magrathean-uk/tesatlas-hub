## RESULT M06-T18
status: done
summary: Finding 1 fixed: only a regular file named .DS_Store or ._*, checked with non-following metadata, is ignored. Directories, symlinks and other types are refused as unknown members. Finding 2 fixed: the same filter now covers the no-op walker, the streamed `walk_pack_directory`, the streamed copy loop and the restored-pack check. Each finding has a test.
changes: src/storage/data_recovery.rs, src/storage/data_recovery/streamed_directory.rs, src/storage/data_recovery/tests/m06_t18.rs
verification: `cargo test --locked --lib storage::data_recovery -- --test-threads 3` (through hostload, HEAVY_BUILD_SLOT=hub) pass, 123 passed, 0 failed, 1 ignored. I ran it on the tree before committing; the commit contains the same content. Negative cases in the new tests pass: a `.DS_Store` directory with a payload, a `._x` symlink, and a `._link` symlink in the pack directory are each refused. `cargo clippy --locked --all-targets -- -D warnings` fails with 10 errors, none in my files. They are in src/storage/db/live_sync.rs (8), src/storage/db/transaction_helpers.rs (2) and src/import/source_db/importer/seam_ahead.rs (1 location).
risks: The clippy errors predate this change on the head I started from and sit outside my ownership. The test run waited about 685s for a heavy slot first, and my first attempt was killed at its time limit.
questions_for_g: none
