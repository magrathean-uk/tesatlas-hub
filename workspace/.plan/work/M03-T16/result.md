## RESULT M03-T16
status: done
summary: The importer applies the Hub side of the seam plan in the store before writing packs: removes the drives and positions that lost with tombstones, moves and widens the kept ones, records links. It publishes those sync mutations as live deltas under the gate it holds. Import delta packs then chain on that head and carry planned source rows only, so no head holds a session twice.
Publication plans again in its transaction and refuses a different plan digest with ImportGenerationConflict. Paths that don't plan the seam refuse once the vehicle has coverage, Hub-range rows or links: base finalisers, legacy bridge, inventory and staged successors, publish_history, and an open-session seed that carries standalone positions.
The import report has seam_skipped (drives, positions). Wire format, pack schema and published fields are unchanged; a source position may carry its winner's Hub-range drive_id value.
Size and risk: L and risk:high confirmed. Design and evidence notes are in .plan/work/M03-T16/notes.md and evidence.md.
changes: src/import/source_db/seam.rs, src/import/source_db/importer.rs, src/storage/db/import_finalization.rs and src/storage/db/observations_and_lifecycle.rs (block files). New files src/import/source_db/importer/seam_ahead.rs, src/import/source_db/importer/import_seam_pack_tests.rs and src/storage/db/import_seam_ahead.rs, included from the block files because without them the layout gate fails at 3000 lines; existing manifest globs cover them. Commits d7bc548 and 761dc26.
verification: on 761dc26, extra heavy slot, run-job /Volumes/4TB/dev/jobs/teslatlas-service/M03-T16-verify: cargo check --locked --tests pass; cargo test --locked --lib import_seam pass, 46 passed. verify-repository-layout pass; verify-provenance pass; verify-own-code 0 hits. verify-name-policy --strict fails with 1 finding, the known one at src/storage/db/tests/import_seam_hub_ids.rs:256 from M03-T12; this diff adds no product name. No full suite was run: the coordinator's suite should cover the refusals added to older publication paths.
risks: (1) Between the seam's live delta and the import pack, a client briefly holds the session zero times, and a moved Hub position briefly points at a drive not yet delivered. (2) An already-packed source position whose drive later becomes skipped keeps its old drive_id on clients. A source position inside coverage that was packed before the window also stays on clients. Unchanged source rows are not re-emitted. (3) The planning reads in import_seam_ahead.rs duplicate T15's in transaction_helpers.rs, a file outside the list. If they drift, publication refuses rather than diverging.
questions_for_g: none
### Findings
Tests per acceptance line, all in src/import/source_db/importer/import_seam_pack_tests.rs:
- Plan before packs; packs carry planned source rows only: import_seam_skipped_source_drive_is_not_in_the_pack
- Sync carries Hub-range rows and tombstones, one head: import_seam_sync_ids_against_pack_ids
- Every advertised head, fresh and existing client, with a replay: import_seam_every_advertised_head_lists_each_session_once
- Parity counts seam-skipped rows: import_seam_parity_accounts_for_seam_skipped_rows
- Digest mismatch refuses: import_seam_plan_digest_mismatch_refuses
- Unplanned paths refuse (F9): import_seam_unplanned_publication_paths_refuse
