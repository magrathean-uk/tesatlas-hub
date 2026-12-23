## RESULT M03-T25
status: done
summary: Five separate tested commits. Final commit 6f0ba898302dbd80b4afa23249bc06ef41677f79; worktree clean. Evidence: .plan/work/M03-T25/repair-evidence.md.
changes: src/application/main/migration.rs; src/import/source_db/direct.rs; src/import/source_db/direct/tests.rs; src/import/source_db/fragments.rs; src/import/source_db/fragments/tests.rs; src/import/source_db/importer.rs; src/import/source_db/importer/import_seam_pack_tests.rs; src/import/source_db/importer/tests.rs; src/import/source_db/projection.rs; src/import/source_db/projection/tests.rs
verification: PASS all-target check; broken_drive tests 12 passed; import tests 490 passed; Clippy with -D warnings; layout, provenance, strict naming and own-code gates. Native counts remain 31/83; no rerun required.
risks: Independent yes-or-no review pending.
questions_for_g: none
### Findings

B1 - broken_drive_handover_lifecycle_close_then_reimport_has_one_position_form
S1 - broken_drive_staged_upgrade_emits_only_recovered_positions_without_rebuilding_base
S2 - broken_drive_shape_counts_tied_starts_and_the_whole_terminal_run
S3 - broken_drive_policy_does_not_classify_in_progress_or_completed_short_drives; broken_drive_tracker_filters_both_cars_and_their_observations; broken_drive_native_import_preserves_all_positions_when_configured now requires exact equality.
S4 - broken_drive_accounting_rejects_a_completed_parent_missing_from_the_projection_map
