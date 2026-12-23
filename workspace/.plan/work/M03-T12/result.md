## RESULT M03-T12
status: partial
summary: verify deferred: heavy slot busy. The hostload gate polled for 1502 s from 16:03Z: M03-T13 held slot 1 the whole time, and slot 2 went from the M07-T13 suite to M03-T13 at 16:23:58Z.
Every allocator on the six tables now takes ids through next_hub_id, and allocation refuses once the range is used up. Import seeding and the collector seed raise the cursors into the range and above the store's highest Hub-range ids, counting import_seam_links.
StoreHighWater, charge ownership (cost fill and efficiency) and the terrain boundary now go by the range. The importer refuses any source id at or above the base on all three import paths (direct capture, staged and whole-history), with a new InvalidImportGeneration{table,id}.
Commits 0955423 (code) and c85da18 (tests). Design choices are in .plan/work/M03-T12/notes.md and the exact verify commands in .plan/work/M03-T12/evidence.md.
changes: src/runtime/lifecycle/models.rs, src/runtime/lifecycle/drive_and_charge.rs, src/runtime/lifecycle/projection.rs, src/runtime/lifecycle/state_and_updates.rs (the state allocator; the block's files list omits it), src/collection/collector/projection.rs, src/runtime/operator/authority.rs, src/storage/db/projection_helpers.rs, src/storage/db/terrain_selection.rs, src/import/source_db/importer.rs (the importer's id admission). Tests: src/storage/db/tests/import_seam_hub_ids.rs and src/collection/collector/tests/import_seam_hub_ids.rs (new), plus src/storage/db/tests.rs and src/collection/collector/tests.rs (one module line each). geofences_and_terrain.rs is unchanged: the bound's rule changed in one place, which covers it.
verification:
- cargo check --locked --tests (build lock, slot hub, run-worktree.sh, 3 jobs, Rust 1.98.1): pass on c85da18, no warnings.
- python3 scripts/verify-repository-layout.py, verify-provenance.py and verify-name-policy.py --strict: pass, 2445 tracked files.
- cargo test --locked --lib import_seam: deferred, never run. The exact hostload command is in evidence.md.
- Tests per acceptance line (all are import_seam_*):
  - Allocation after an import: collector_allocates_in_the_range_after_an_import, inherited_session_keeps_its_id_children_get_hub_ids.
  - Restored state and closed sessions: restored_lifecycle_cursors_below_the_range_are_raised (collector seed) and import_seeding_raises_restored_cursors_into_the_range.
  - Superseded Hub ids: superseded_hub_id_is_never_reused.
  - Exhaustion: range_exhaustion_refuses.
  - Source id refusal: source_id_at_the_base_is_refused.
  - Ownership by the range: cost_fill_and_efficiency_agree, terrain_boundary_uses_the_range, high_water_reads_the_range.
risks:
- Existing tests that expect small collected ids, or cursors raised from import watermarks, will probably fail in the batch suite until their expected values are rebased on HUB_ID_BASE. The likely files are listed in notes.md. This is the intended behaviour change.
- Charge and terrain ownership is "Hub-range id, or above the import watermark". On any store the v80 guard admits this gives the same answer as is_hub_id alone, and it keeps the existing fixtures working. A stricter pure is_hub_id rule would need those fixtures changed.
- The new tests have only been compiled, not run, so the payloads that drive the live drive and the inherited-drive positions are not yet proven.
questions_for_g: none
