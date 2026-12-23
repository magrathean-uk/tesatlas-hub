## RESULT CHK-SEAM4
status: done
summary: The whole-library run on 13add19 passed (3448 passed, 0 failed, 114 ignored); the collector module's 657 tests passed with no socket-path errors.
summary: The worktree was at 13add19 and clean before and after the run. I ran it in job folder S4-2152 under the host rule: slot 2 was taken once M03-T13 held slot 1.
summary: I found two gaps by reading the diff (see risks and Findings). Neither is a suite failure, so they do not block the pass.
check: pass
checked: 13add199849d7765f000bb6b2292b8437a046f7f
changes: none (wrote only under .plan/work/CHK-SEAM4/: evidence.md, progress.md, verify-*.txt)
verification: cargo test --locked --lib -- --test-threads=3 via hostload, retry-lock, heavy-build lock and run-worktree: exit 0, pass
verification: python3 scripts/verify-name-policy.py --strict: exit 0, pass (2452 paths, errors 0, uncovered 0)
verification: python3 scripts/verify-repository-layout.py: exit 0, pass
verification: python3 scripts/verify-provenance.py: exit 0, pass
risks: Refusal after the seam is applied. If the Hub collects the vehicle between the dry run and the real plan, the refusal fires after the seam is committed and its mutations are published. The store and head have then changed, but the message says "nothing was changed". No test reaches this path (src/import/source_db/importer/seam_ahead.rs, route_direct_successor).
risks: The same gap applies to a vehicle with no seam history at pre-check. It skips the dry run, so its own seam can write history and then be refused afterwards.
risks: The incremental tests and the refusal test call a test helper, import_successor, in src/import/source_db/importer/import_seam_pack_tests.rs. It uses the production route_direct_successor and publish_planned_direct_successor. It does not run the production entry point, import_from_postgres_with_updates_capture_policy. The refusal arm there (keep_chunks, discard_unpublished_chunks, run-guard abort) and the Postgres read are not exercised.
questions_for_g: none
### Findings
No review exists for this task, so there are no review findings to close. The brief asked for a list of failing tests by name (none) and two judgements, below. Details are in .plan/work/CHK-SEAM4/evidence.md.
- Failing tests: none. All four T05 tests and the name-free error-display test ran and passed: import_incremental_a_newer_snapshot_adds_only_its_new_rows, rebuild_incremental_one_corrected_drive_is_the_only_row_sent_or_rewritten, import_seam_base_replacement_after_a_window_is_refused_clearly, import_seam_live_spans_are_bound_to_the_import_base and every_reachable_error_display_omits_the_source_project_name.
- ImportBaseReplacementRefused, pre-check path: closed. The refusal fires after dry_run_import_seam_ahead_of_packs, which rolls back its transaction (src/storage/db/import_seam_ahead.rs, commit=false). Store, packs and head are unchanged. observable() equality proves it in import_seam_base_replacement_after_a_window_is_refused_clearly (import_seam_pack_tests.rs:1040 and 1075).
- ImportBaseReplacementRefused, backstop path: open. It fires after the seam is committed and published, so the store and head have changed. The error text is wrong there, and there is no negative test for it (seam_ahead.rs, route_direct_successor, the `if seam_history || ...` branch).
- Tests exercise the production import path: partly. Routing and publishing are production code, but the entry point and the importer's refusal arm are not covered (see the third risk). import_incremental and rebuild_incremental do assert only new or corrected rows are sent, with no new base and earlier deltas kept.
