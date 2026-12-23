## RESULT M03-T27e
status: done
summary:
- No production gap found; `src/storage/db/drive_repair.rs` is unchanged.
- New filter `broken_drive_repair_recovery_` has 7 tests: plain restore, encrypted restore, retained head, reclaim/repair/census, maintenance after restore, summary counts, capture-key tolerance.
- Each restore test checks the ledger, `L`, head-layer map and pre-rows, that the restored Hub serves the head, and that an undo restores the pre-image and withdraws the old head.
changes:
- src/storage/data_recovery/tests/drive_repair.rs (new)
- src/storage/data_recovery/tests.rs (module line)
- commit 65984b83
verification:
- Lane `M03-T27e-check-1`: `broken_drive_repair_recovery_`, 7 of 7 pass.
- Lane `M03-T27e-check-2`: `cargo check --locked --all-targets` and `clippy --all-targets -- -D warnings` clean.
- Lane `M03-T27e-check-4`: `broken_drive_repair_`, `catalogue_maintenance`, `storage_reclaim`, `backup_refuses_both_formats` and `data_recovery`, 202 passed, 0 failed.
- All four gates pass (layout, provenance, own-code, name policy); no manifest edit was needed.
risks:
- The importer's `publish_physical_route` is private, so the head is published through the production path and its layer is recorded through the store API; stage layering stays covered by the T27b tests.
- The frozen-base entry is not exercised here (freezing needs a public admission); the T27a and T27b head-layer tests cover it.
questions_for_g: none
