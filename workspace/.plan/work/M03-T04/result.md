## RESULT M03-T04
status: partial
summary: Cutoff design written first in notes.md: no new state; the window ledger's handback (open, close and gaps) is the cutoff. src/import/source_db/seam.rs builds Hub coverage from it and plan_seam decides, per drive, charge, position and charge sample, which side keeps each row, and reports ids both sides used.
Partial because applying the plan to the store needs src/storage, outside the files list (paths in notes.md); the plan is built and tested but not called by publication yet.
Verify passes on a046ff1: 6 import_seam tests.
changes: src/import/source_db/seam.rs (new), src/import/source_db/seam/tests.rs (new), src/import/source_db/mod.rs (registers seam); commit a046ff1 (my unpushed commit amended once to reword a comment the name-policy gate flagged)
verification: cargo check --locked --tests pass (no warnings); cargo test --locked --lib import_seam -- --test-threads=3 pass (6 passed, 0 failed); verify-repository-layout, verify-provenance, verify-name-policy --strict, verify-own-code pass; evidence in .plan/work/M03-T04/evidence.md
risks: The id-space clash between Hub ids and later source ids stays live in the store until the storage half lands. Charge-watermark reclassification and the position ON CONFLICT DO NOTHING drop are in src/storage, not fixed here. The window high-water marks appear to read rowid rather than the row id (src/runtime/operator/authority.rs, inferred from reading the code).
questions_for_g: May a follow-up task own src/storage/db/import_finalization.rs, transaction_helpers.rs, projection_helpers.rs and src/runtime/operator/authority.rs to apply the plan, translating clashing source ids rather than refusing them? Recommendation: yes, one storage task after this lands.
### Findings
Tests per acceptance line (import cutoff to own collection and back loses and duplicates nothing):
- window open: import_seam_window_open_refuses_the_import_until_the_handback (open, restart inside the window, closing: all refused; coverage recorded only after the handback)
- window close: import_seam_window_open_close_and_handback_hold_every_row_once (drives before, across the open edge, inside, in the gap, missed by the Hub, across the close edge, after; charges and positions likewise; each row once)
- handback to import: import_seam_handback_to_import_takes_later_rows_and_replays_identically (newer snapshot adds only later rows, replay gives the same plan, a second window hands over and back)
- no doubling by id: import_seam_reports_an_id_both_sides_used_instead_of_merging_it
- no window: import_seam_without_a_window_imports_everything
- edge rules: import_seam_coverage_spans_and_handback_validation
