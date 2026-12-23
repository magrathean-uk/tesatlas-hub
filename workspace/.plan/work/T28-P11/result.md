## RESULT T28-P11
status: done
summary: Commit 3c2d959f. The journey test now requires Check now to settle `repaired` with a new served head, and Undo of that batch to settle `undone` (`served: true`) with another new served head, across restarts. A deferred or refused job fails it.
The data folder comes from a new test-only module (cfg(test) or `journey-doubles`). seed_roots and the apply-test builders moved into it, not copied. journey_doubles.rs and dispatch.rs are unchanged: the test seeds the folder through the library before serve starts.
Automatic on/off now runs after Check now, because the scheduled pass it starts made Check now `deferred: busy`.
Forced deferral (cursor key moved aside) failed the test with `deferred/not_ready`; reverted. Details: .plan/work/T28-P11/notes.md
changes: src/import/source_db/importer/repair_journey_fixture.rs (new), src/import/source_db/importer/physical_route.rs (mod line), src/import/source_db/importer/broken_drive_repair_apply_tests.rs, src/sync/physical_fragments/tests.rs, tests/broken_drive_repair_journey.rs
verification: check-7 on 3c2d959f, all pass: cargo check --locked; check --all-targets; check --all-targets --features journey-doubles; clippy --all-targets -D warnings; --test broken_drive_repair_journey 1 passed; --lib broken_drive_repair_ t28_fix t27_r2_ runtime::operator sync::physical_fragments 157 passed; --bin tesatlas-hub service_cli 4 passed. Four gates pass. check-6 (forced deferral) failed as required.
risks: Three files outside the named scope were edited as part of the move: physical_route.rs holds the mod line because importer.rs would pass the layout gate's 3000-line limit; physical_fragments/tests.rs now re-exports seed_roots; the apply tests import the moved builders.
Served heads are checked by snapshot id and the store's served flag after each stop, not by a paired 1.4 client over HTTPS.
questions_for_g: none
