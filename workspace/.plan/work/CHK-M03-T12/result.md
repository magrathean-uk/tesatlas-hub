## RESULT CHK-M03-T12
status: done
summary: The focused verify passed on c85da183939bb4ffac0ffab6f48c74a735f476fa. No review exists for this task, so there are no review findings to close.
check: pass
checked: c85da183939bb4ffac0ffab6f48c74a735f476fa
- Verify counts: `cargo test --locked --lib import_seam` gave 18 passed, 0 failed, 0 ignored. All 10 new tests ran and passed.
- Coverage gap, not blocking: `admit_stage_source_ids` (`src/import/source_db/importer.rs`, staged path) and the direct-capture admission call (`src/import/source_db/importer.rs:1038`) have no negative test.
- Run history: the first attempt never got the extra slot and was killed by the harness's 10-minute background limit before cargo started. The single rerun passed with the slot free. Evidence is in `.plan/work/CHK-M03-T12/evidence.md`.
changes: none
verification:
- Worktree at `c85da18`, `status --porcelain` empty: pass.
- `hostload.sh run --strict --wait 1800` (extra slot) with `retry-lock.sh`, `with-heavy-build-lock.sh`, `nice -n 12`, `run-worktree.sh`, umask 022: `cargo check --locked --tests && cargo test --locked --lib import_seam -- --test-threads=3`, under `run-job --timeout 2400`: exit 0, pass. The only warning is a linker `__eh_frame` message, not a code warning.
risks:
- `admit_stage_source_ids` and the direct-capture admission have no negative test, so "refused on all three import paths" is proven for two of three. The staged path is wired at `src/import/source_db/importer.rs:1529` and direct capture at `src/import/source_db/importer.rs:1038`.
- The author's earlier note that existing tests may expect small collected ids is not borne out by this filter. The 8 pre-existing `import_seam` tests still passed. The full suite was not run, so tests outside `import_seam` remain unchecked. Please arrange a whole-suite run.
- Charge and terrain ownership is "Hub-range id, or above the import watermark", which is looser than a pure `is_hub_id` rule. This was not exercised beyond `import_seam_cost_fill_and_efficiency_agree` and `import_seam_terrain_boundary_uses_the_range`.
questions_for_g: none
### Findings
- No review exists (`.plan/work/REV-M03-T12/result.md` is absent), so there is nothing to close or leave open.
- Ids in range on fresh, imported, restored and closed-state stores: closed. `import_seam_collector_allocates_in_the_range_after_an_import` (`src/storage/db/tests/import_seam_hub_ids.rs:101`), `import_seam_import_seeding_raises_restored_cursors_into_the_range` (`:209`), `import_seam_restored_lifecycle_cursors_below_the_range_are_raised` (`src/collection/collector/tests/import_seam_hub_ids.rs`), `import_seam_superseded_hub_id_is_never_reused` (`:154`) and `import_seam_inherited_session_keeps_its_id_children_get_hub_ids` (`:251`) all passed.
- Exhaustion refuses: closed. `import_seam_range_exhaustion_refuses` (`src/storage/db/tests/import_seam_hub_ids.rs:335`) passed. It covers `allocate_hub_id` and a live drive via `apply_sample`.
- Source id at or above the base refused on all three import paths: partly closed. `import_seam_source_id_at_the_base_is_refused` (`src/storage/db/tests/import_seam_hub_ids.rs:557`) passed for session admission, history admission and `publish_history` end to end. The staged path and the direct-capture call have no test.
- Ownership by the range (cost fill, terrain, high water): closed. `import_seam_cost_fill_and_efficiency_agree`, `import_seam_terrain_boundary_uses_the_range` and `import_seam_high_water_reads_the_range` passed.
