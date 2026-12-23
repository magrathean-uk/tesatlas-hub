## RESULT T27-R2
status: done
summary: P1 first-import history repairs: a run with any member sample the store does not hold is now refused with recorded reason samples_not_materialised; this also closes the pack-only protection bypass.
A component whose recorded pre-rows the stage no longer matches is superseded and compensated at publication instead of withholding the head (a batch still publishing keeps the old compensate-and-wait path).
A retry keeps the pre-rows a recorded head names in hub_metadata; a source correction relabelled by a fence during import is recognised as the source's row; evidence without row_digest reads again.
Seven t27_r2_ tests (one per finding, the changed-sample test covering two cases); the earlier first-import test was replaced and one publish test renamed, as both pinned the old behaviour. Notes: .plan/work/T27-R2/notes.md (workspace).
changes: src/import/broken_drive_repair.rs, src/import/source_db/importer/physical_route.rs, src/storage/db/drive_repair.rs, src/storage/db/drive_repair/apply.rs, src/storage/db/drive_repair/head_layer.rs, src/import/source_db/importer/broken_drive_repair_import_tests.rs, src/import/source_db/importer/broken_drive_repair_apply_tests.rs, src/import/source_db/importer/broken_drive_repair_publish_tests.rs, src/storage/db/tests/drive_repair.rs (commit 7ef042cf)
verification: hub@7ef042cf, this Mac, day lane check-4: cargo check --locked --all-targets pass; cargo clippy --locked --all-targets -- -D warnings pass; cargo test --locked --lib with t27_r2_ plus all brief acceptance filters 458 passed, 0 failed, 4 ignored; cargo test --locked --test broken_drive_repair_journey 1 passed; four repository gates pass; git diff --check clean
risks: On a real first import no run is repairable until its samples are in the Hub's store, so repairs of imported history are effectively off for now.
"Fails on a03cffcc" is by reasoning, not an executed run (brief forbids another worktree); the held-head retry test would not compile there because it uses a new store reader.
Kept pre-rows live in hub_metadata under drive_repair_held_pre_rows:<vehicle>:<component> and are pruned with the head layer records.
questions_for_g: Should imported history samples be stored in the Hub (the positions endpoint and GPX are empty for imported drives today) so first-import repairs become possible, or is refusal the intended end state?
