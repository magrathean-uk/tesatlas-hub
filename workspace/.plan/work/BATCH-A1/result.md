## RESULT BATCH-A1
status: done
summary: Merged task/STORAGE-T2-st2 as de8fc4fb (merge commit), then closed all seven #60 review findings with design_later_60_ tests.
F1: both backup formats refuse at begin_backup_snapshot, before any kept conversion, while an import publication is pending. F2/5/6/7: a pending intent's files are held in every sweep; hand-back prunes nothing while a publication is pending; a failed adoption keeps the capture and reports an error; leftover capture candidates are swept.
F4: a retried import keeps the earlier committed intent inside its own; an abort or restart puts it back. F3: imports without a capture mark their run before commit, so the commit refuses older physical heads.
No schema rung, protocol or App change. #106 untouched. The table is in .plan/work/BATCH-A1/notes.md.
changes: src/storage/db/{import_publication.rs,errors.rs,maintenance.rs,catalogue_maintenance.rs,import_finalization.rs,import_finalization/base_publication.rs}, src/import/source_db/importer.rs, src/import/source_db/importer/{import_publication.rs,physical_kept.rs,design_later_60_tests.rs,publication_tests.rs}, src/storage/data_recovery/tests.rs; commits 4b61a461, 72c4e4cb, 2cbceeb5, 4b2ea74b, 4ec6c56f, c8ab24be, 01acdb15
verification: lane ISS60-r2-check-2 on 01acdb15: cargo check --locked --all-targets pass, clippy -D warnings pass, tests catalogue_maintenance 10, storage_reclaim 8, design_later_60_ 12 pass; lane ISS60-r2-check-1 on c8ab24be (differs only by the clippy fold): kept_archive 23, handback 57, seam_physical_route_ 16, backup_refuses_both_formats 1, backup_converts 1, backup_conversion 1 pass; layout, provenance, own-code and name-policy --strict gates pass on 01acdb15
risks: The new tests were not run against the old code; "fails before the fix" is reasoned, not observed. publish_history is unchanged for F3: it has no import generation and no production caller. Any compatibility import now refuses the vehicle's physical head until the next import that records a capture, including on stores that had no revision before.
questions_for_g: none
### Findings
1 (P1) backup: maintenance.rs begin_backup_snapshot + require_no_pending_import_publication_in; test design_later_60_backup_waits_for_a_pending_import_publication, backup_refuses_both_formats_while_an_import_publication_is_pending
2 (P1) reclaim/conversion: ImportPublicationHolds, kept_stage_files, remove_superseded_kept_files; test design_later_60_reclaim_and_kept_sweeps_hold_a_capture_moved_before_its_swap
3 (P2) compatibility imports: record_uncaptured_import_publication, commit_import_publication_revision_in; tests design_later_60_uncaptured_compatibility_commit_refuses_the_older_head, design_later_60_staged_compatibility_import_records_a_headless_revision
4 (P2) aborted retry: ImportPublicationIntent.superseding, restore_superseded_import_publication_intent; test design_later_60_uncommitted_retry_keeps_the_earlier_committed_intent
5 (P2) hand-back pruning: publish_vehicle_after_handback pending guard; test design_later_60_handback_keeps_the_adopted_capture_of_a_pending_first_head
6 (P2) failed adoption: finish_import_physical returns PublicationAdoption; test design_later_60_failed_adoption_keeps_the_capture_and_reports_no_publication
7 (P3) capture candidate: sweep_capture_staging; test design_later_60_interrupted_capture_candidate_is_swept
