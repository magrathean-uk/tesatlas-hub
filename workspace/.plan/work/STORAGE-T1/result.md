## RESULT STORAGE-T1
status: done
summary: `try_convert_legacy_kept` now removes generations the surviving catalogue record does not name, under the held gate. It does this before each attempt and on every error exit after the archive or pair is written. If the record cannot be reread, or is gone, the files are kept. The new test injects a swap refusal with a SQLite trigger and runs two failed backups. The legacy pair and record stay intact, no unnamed generation is left, and the file set is the same after each attempt. Committed as 8c673064.
changes: src/import/source_db/importer/physical_kept.rs, src/import/source_db/importer/seam_physical_route_kept_archive_tests.rs, notes.md (.plan/work/STORAGE-T1/)
verification: day-lane cargo check --locked --all-targets pass; clippy --locked --all-targets -D warnings pass; test --lib kept_archive pass (23); test --lib storage::data_recovery pass (140, 1 ignored)
risks: none
questions_for_g: none
