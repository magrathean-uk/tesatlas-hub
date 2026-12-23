## RESULT M03-T10
status: done
summary: The seam plan is applied in the store at publication: drives follow the plan (Hub rows kept or superseded with tombstones), clashing source ids are translated to 2^50+id (reused on replay, no schema change), standalone positions follow the window and same-instant rule, the efficiency charge bound counts charges inside a window as the Hub's, and the high-water marks read the row id (rowid confirmed wrong first).
Publication refuses while a window is not handed back. Verify passes on f73f835: 11 import_seam tests; the import_finalization filter matches no test name, so it runs nothing.
changes: src/import/source_db/seam.rs, src/import/source_db/seam/tests.rs, src/import/source_db/seam/tests/store.rs (new), src/storage/db/import_finalization.rs, src/storage/db/transaction_helpers.rs, src/storage/db/projection_helpers.rs, src/runtime/operator/authority.rs, src/storage/db/tests/projection_state.rs (old refusal test converted to the translation rule), provenance-manifest.json; commits 8a02517, 0d80011, f73f835
verification: cargo check --locked --tests pass, no warnings; cargo test --locked --lib import_seam && cargo test --locked --lib import_finalization (3 test threads, heavy slot and build lock) pass on f73f835: 11 passed, import_finalization 0 tests matched. Earlier runs: 2 failures, then 1, from my own test setup (fixed in test-only commits), and one run killed while waiting for the slot. Layout, provenance, name-policy --strict and own-code gates pass. Details in .plan/work/M03-T10/evidence.md
risks: Cost fill (src/storage/db/geofences_and_terrain.rs) still uses the old id-only charge bound, so Hub charges in a raised W(V) get no cost fill until it switches to seam_charge_import_bound (a one-line change). Publication receives only the car and drives, so Hub charges an imported charge overlaps are not superseded, and packs still carry untranslated source ids for synced clients; both need importer changes. Recognising a Hub row that shares a source id, without new state, compares start and end times with the source and the prior digest; if the source rewrites a drive's times inside a window, the drive could be stored twice.
questions_for_g: none
### Findings
Tests per acceptance line:
- Publication applies the plan, nothing doubled or dropped: import_seam_store_window_open_close_and_handback_to_import (refused while open; after the handback, the skip, supersede, translate and Hub-missed cases; tombstones; replay identical; a later snapshot adds only its new drive)
- Window open / close / handback: same test, plus the 6 existing plan tests from M03-T04
- Replay gives the same store: same test (replacement publish twice), and import_seam_store_clashing_id_is_translated_not_refused (unchanged promote)
- Clashing id translated, not refused or merged: import_seam_store_clashing_id_is_translated_not_refused (drive and standalone position), import_seam_direct_successor_translates_a_new_import_id_owned_by_live_collection (delta-successor path)
- Charge watermark follows the plan: import_seam_store_charge_watermark_keeps_hub_charges
- High-water marks read the row id: import_seam_store_high_water_reads_row_ids_not_rowid
- Position conflict rule: import_seam_store_clashing_id_is_translated_not_refused (inside window skipped, clash translated, fresh stored under its own id)
