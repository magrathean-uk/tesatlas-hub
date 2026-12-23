## RESULT CHK-M03-SEAM
status: done
summary: The whole library suite on 22fd1ea gave 3388 passed, 55 failed, 114 ignored, so `check: fail`. The failures fall into three groups: 51 from the Hub id base (M03-T12), 1 from a changed query parameter count (M03-T12), and 3 from a new refusal on the collector's own publication path (M03-T15).
check: fail
checked: 22fd1eaad6da825715aa8c574457fe121366bfdd
Verify: `cargo test --locked --lib` exit 101, 3388 passed, 55 failed, 114 ignored (988 s). Host rule met: slot 1 held by M03-T13, load 3.8, run on the other default slot.
The first attempt was killed by the harness background limit (no result). The rerun is the same command and is the only verdict.
No `.plan/work/REV-M03-T17/result.md` exists, so there are no review findings to judge (steps 2 and 4 not applicable). Details, names and quotes are in `.plan/work/CHK-M03-SEAM/evidence.md` and `failing.txt`.
changes: none (wrote only under .plan/work/CHK-M03-SEAM/)
verification:
- git rev-parse HEAD, status --porcelain on the M03-T17 worktree: 22fd1ea, clean, pass
- hostload.sh run --strict --wait 120 behind run-job --timeout 3600, running the whole library suite: exit 101, fail (55 failures)
- Not run: the T17 acceptance tests by name (they sit inside the 3388 passed). I did not read the code they cover.
- Not done: step 3 (guards without a negative test).
risks:
- Group C may be a product defect, not an old-test problem: the collector's production `commit_tick` path now fails with `ImportGenerationConflict`.
- The fixes for groups A and B are not applied. The old tests must be updated before the whole library suite can pass.
- T17's own tests are not in the failing list, but the stack cannot be accepted until all 55 pass.
questions_for_g: none
### Findings
There are no review findings to close (REV-M03-T17/result.md is absent). The failing tests, grouped by cause:
- A. Hub id base (M03-T12), 51 tests. Fix in the old tests, which hard-code live ids 1, 2 or 4, or filters such as `drive_id == Some(1)`. Product code is right: `HUB_ID_BASE = 1 << 30` at src/storage/db/hub_ids.rs:14. Evidence is left `1073741824` against right `1`.
  - Collector: `st93_the_collector_seed_allocates_live_ids_above_the_import_watermarks`, `live_publication_includes_v2_state_and_update_history`.
  - `runtime::lifecycle` (35 of 51 in total across the Hub-id group), for example `charge_tests::st51_a_basic_charge_opens_at_charging_and_closes_at_complete` and `drive_tests::st23_basic_drive_with_a_lead_from_the_parked_spot`.
  - Also `phase_tests::st10_state_intervals_open_close_and_continue`, `phase_tests::imported::st80_imported_state_interval_closes_with_its_imported_id` and `b3_c1_a::c1_st106_dip_inside_charge`.
  - `storage::db::tests`: `lifecycle_integration::st93_*` and `st105_*`, `drive_lifecycle::st95_*` to `st98_*`, `cost_fill::t35e_*`, `import_generation::import_generation_staging_survives_active_state_and_promotes_once`, `b3_c2_c::c2_t86_every_domain_seed_promotion`.
  - `b3_c1_b::c1_st111_discarded_inherited_drive_stored`, `c1_st111_recompute_and_replay`.
  - Six are inferred from their source, not from the panic text, and need confirming when fixed: `c8_t29_open_drive`, `t61_a_restart_mid_charge...`, `t65_a_commit_that_closes_a_charge...`, `standalone_positions_while_driving_are_drive_children`, `stream_drive_closes_before_owner_poll...`, `st90_the_preset_is_the_snapshots_counter...`.
- B. Query parameter count (M03-T12), 1 test. Fix in the old test. `b3_c9_q::c9_st42_query_plans` (src/storage/db/tests/b3_c9_q.rs:633) gives `InvalidParameterCount(2, 3)`. `TERRAIN_WATERMARK_BOUNDARY_SQL` gained `?3` at src/storage/db/terrain_selection.rs:30 and the test passes two parameters at b3_c9_q.rs:684.
- C. New refusal on the collector's publication path (M03-T15), 3 tests, needs an owner ruling.
  - Tests: `ct56_the_decision_log_carries_the_hub_id_and_no_identifier_of_the_car` (durable_state.rs:136), `outbox_remains_scheduled_until_every_bounded_mutation_batch_is_published` (projection_and_outbox.rs:928), `synthetic_drive_and_charge_survive_mid_session_restart` (projection_and_outbox.rs:1478). All fail with `Store(ImportGenerationConflict)`.
  - Cause: `refuse_unplanned_import_seam_in_transaction` (src/storage/db/import_seam_ahead.rs:459) is reached from `finalize_import_snapshot_with_metadata` (src/storage/db/import_finalization.rs:2409). The collector's own base publication (src/collection/collector/projection.rs:1048) goes through it, and it refuses once the vehicle has any Hub-range row.
  - Either the tests encode an ordering production never has (fix the tests), or the guard is too wide for the live collector (fix M03-T15's product code; base replacement after collection is M03-T05). `ct56` uses the production `commit_tick`, so I lean to a product check first.
