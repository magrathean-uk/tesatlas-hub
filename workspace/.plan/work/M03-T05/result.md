## RESULT M03-T05
status: done
summary: (1) The refusal can now only happen before anything changes. The dry run records whether the vehicle had seam history before this import's own seam, plus the seam plan and the waiting sync mutations. The seam is applied only if the transaction that applies it finds the same, otherwise it is rolled back and the decision is taken again. The backstop after planning is removed.
summary: Opening a window writes coverage without the publication gate, so the interleaving can really happen. The new test reaches it: the Hub collects between the decision and the seam, and the import is refused with nothing changed.
summary: (2) A vehicle with no seam history now always gets the dry run first. Its route to a new base applies none of the seam, so its own seam cannot write history and then be refused.
summary: (3) The importer's refusal arm (discard the candidate packs, abort the run) moved into `route_direct_successor_for_run` in seam_ahead.rs, and a test drives it there. The PostgreSQL read and the call site need the integration suite.
summary: All checks are on commit efd3c48. The design addendum is rewritten (points 2 to 6 and the tests).
changes: src/import/source_db/importer/seam_ahead.rs, src/import/source_db/importer.rs (call site only, now 2974 lines), src/import/source_db/importer/import_seam_pack_tests.rs, src/storage/db/import_seam_ahead.rs; also .plan/work/M03-T05/design-addendum.md, evidence.md, progress.md
verification: cargo check --locked --tests (job M03-T05-r2-check1): pass, no warnings
verification: cargo check --locked --tests && cargo test --locked --lib import_seam -- --test-threads 3 import_incremental rebuild_incremental on efd3c48, extra slot via hostload --strict (job M03-T05-r2-focused): pass, 60 passed, 0 failed
verification: python3 scripts/verify-repository-layout.py, verify-provenance.py, verify-name-policy.py --strict: pass (exit 0 each)
risks: src/storage/db/import_seam_ahead.rs is outside the block's `src/import/**` list. The previous round also changed it, and the re-check inside the transaction (the brief's preferred fix) needs it. The frozen profile, the plan and the id range are untouched.
risks: The new-base route still has a gap. A vehicle that gains seam history after the confirming dry run and before publication is caught by the finalisation guards in their own transaction, so nothing changes, but the error is a conflict error, not the clear ImportBaseReplacementRefused message.
risks: The coordinator should run the full library suite. The integration suite should cover one refused later import against a real PostgreSQL source.
questions_for_g: none
### Findings
Tests per acceptance line:
- Incremental import adds only new or changed rows: import_incremental_a_newer_snapshot_adds_only_its_new_rows
- One corrected drive does not rebuild or retransfer history: rebuild_incremental_one_corrected_drive_is_the_only_row_sent_or_rewritten
- DEC-103 refusal before any change: import_seam_base_replacement_after_a_window_is_refused_clearly
- CHK-SEAM4 (1), Hub collects between the decision and the seam: import_seam_base_replacement_backstop_collection_after_the_decision_is_refused_unchanged
- CHK-SEAM4 (2), vehicle with no seam history whose own seam would write: import_seam_base_replacement_backstop_own_seam_without_history_applies_nothing
- CHK-SEAM4 (3), the importer's refusal arm: import_seam_base_replacement_refusal_discards_the_candidate_and_aborts_the_run
- Live spans stay bound to the import base: import_seam_live_spans_are_bound_to_the_import_base
Evidence: .plan/work/M03-T05/evidence.md; design: .plan/work/M03-T05/design-addendum.md
