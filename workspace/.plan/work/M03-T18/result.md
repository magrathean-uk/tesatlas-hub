## RESULT M03-T18
status: done
summary: Second part done on top of 18cc4ec, which is unchanged. Charges and charge samples now have the same two guarantees as drives. The four tests went in first (ba22ff2) and all four failed, each for its own finding. The fix is c46b9ec.
summary: Open charge: the charge reader both planners already shared (import_seam_hub_charges_in_connection) now also includes the lifecycle's open charge when the Hub owns it and the vehicle has coverage, with its open samples. Publication settles it before promotion. If it lost or its source copy replaced it, its in-coverage samples are stored under the planned charge and journalled. If it was kept, it stays open and promotion keeps it with its open rows.
summary: Inherited charges: an inherited charge whose stored copy the seam kept, and which no Hub sample holds once the plan is applied, gets a self-link and is read as the Hub's on every later plan. One difference from drives: one charge apply function serves both the planner ahead of the packs and publication, so settling and self-links happen only at publication. Ahead of the packs it touches materialised rows only. Same open-row table as drives; no schema change. design.md has a "Charges" section.
summary: Fact for the reviewer: an open drive or charge the seam keeps stays open in the lifecycle state and in lifecycle_open_rows for as long as the Hub does not collect. Every later import keeps it and weighs it as a Hub session ending at its last evidence, so a later source copy that covers it settles it then. Until that happens its positions or samples never reach the materialised tables, sync or the packs, and the source's open session is not taken over. The fix belongs at handback: close the open sessions at their last evidence through the lifecycle. The call sites are src/collection/window/controller.rs and src/runtime/operator/admission.rs, both of which call record_coverage_handback. That is outside this block.
changes: src/storage/db/tests/seam_repair_store.rs (ba22ff2); src/storage/db/import_seam_ahead.rs, src/storage/db/transaction_helpers.rs (c46b9ec). No change to credential_migration.rs, docs or provenance-manifest.json.
verification: Fail-first on ba22ff2, `cargo test --locked --lib seam_repair_store_charge`: 0 passed, 4 failed, each for its finding (job M03-T18-fail2).
verification: `cargo check --locked --tests` on the fix: pass, no warnings (job M03-T18-check3).
verification: Block verify on c46b9ec, `cargo test --locked --lib seam_repair_store && cargo test --locked --lib import_seam_schema`: pass, 9 then 8 tests. Ran through hostload and the heavy-build lock, slot hub, and finished at 23:14 GMT, before the quiet window (job M03-T18-verify2).
verification: git diff --check, layout, provenance, name policy --strict and own-code (0 hits) all pass. Evidence: .plan/work/M03-T18/evidence.md, items 5 to 8.
verification: Not run here (DEC-081): the coordinator should run `cargo test --locked --lib import_seam`, which includes the T17 importer charge tests, then the whole library suite.
risks: Promotion now keeps a Hub-owned open charge whenever the vehicle has coverage, as it already does for drives. Any existing test that combines coverage, such a charge and an import is unproven until the full suite runs.
risks: When both the Hub's open charge and the source's open drive stand, promotion keeps the previous phase. This is the same simplification the first part made for drives.
risks: none beyond these two.
questions_for_g: none
### Findings
Tests per acceptance line (all in src/storage/db/tests/seam_repair_store.rs):
- An open charge at handback takes part in the seam with its samples, and each in-window Hub sample survives once under the winning charge: seam_repair_store_charge_open_samples_survive_handback (the source charge wins; a replay changes nothing) and seam_repair_store_charge_open_kept_stays_open_with_its_samples (the Hub charge is kept).
- The same holds after a restore: seam_repair_store_charge_open_samples_survive_restore.
- An inherited charge that is kept stays inherited in both the store planner and the planner ahead of the packs, and its row and journal are unchanged on replay: seam_repair_store_charge_inherited_stays_the_hubs_on_replay.
- The first part's five tests and the eight import_seam_schema tests still pass.
