## RESULT INTEG-20261119
status: done
summary: The v82 rung (`collector_retry_schema_rung`) adds `unreachable_until_ms`, `consecutive_unreachable` and `inventory_unavailable` to `collector_account_state`. The tests failed because the floor rows were compared as whole rows. `rows_after_import_state_compaction` now appends the documented defaults (NULL, 0, 0) to each floor row before comparing. Every floor value is still compared exactly, and no table is skipped.
changes: src/storage/db/tests/g2_4_m1.rs
verification: `floor_store_preserves_populated_tables`, `m1_t3_floor_fixture_rows_survive_to_head` and `m1_t4_import_readers_equal_stepwise_store` pass, each run alone. `cargo test --locked --lib storage::db::` passes (611 passed, 0 failed, 2 ignored). `cargo clippy --locked --all-targets -- -D warnings` passes. I did not run the four repository gates, since only a test file changed.
risks: The first two lane runs were killed at the 2-hour background limit while waiting out the heavy-run hold. The third ran detached and finished; the whole lane took about 12 minutes once it had a slot.
questions_for_g: none
