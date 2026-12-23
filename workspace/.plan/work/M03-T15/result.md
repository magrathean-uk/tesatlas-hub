## RESULT M03-T15
status: done
summary: Publication now applies plan_seam to drives and positions in the store, in the same transaction as the seam links and tombstones. Ownership is decided by is_hub_id. A stored drive with a source id counts as the Hub's inherited session when the prior import did not list it or a Hub-range position belongs to it. Winning source drives are written. Losing Hub drives are removed with a tombstone, and their positions move to the winner and are journalled. Losing source drives are skipped and linked. Stale rows are removed with a tombstone. Kept sessions widen to hold their children. Standalone source positions inside coverage are not written. A source id inside the Hub range is refused.
This base has none of M03-T10's code: TRANSLATED_ID_BASE, translated_id and the digest and time ownership test do not exist here. The equivalent here was the live-collision refusal in reconcile_imported_materialisation, which the plan replaces.
Restore boundary: the bug was in M03-T13's code. The seal now falls 1 ms after the last Hub row, so the end-excluded coverage includes that row. The fix is in collection_coverage.rs, and I updated the expectations of M03-T13's test, which is outside the block's files list.
Size and risk: L and risk:high confirmed (the store changes ownership, deletes rows and writes tombstones).
changes: src/storage/db/transaction_helpers.rs, src/storage/db/import_finalization.rs, src/storage/db/seam_links.rs, src/storage/db/tests/projection_state.rs (1ef564b); src/storage/db/collection_coverage.rs, src/collection/window/tests/import_seam_coverage.rs (207b86e)
verification: on 1ef564b in the worktree, extra heavy slot, run-job /Volumes/4TB/dev/jobs/teslatlas-service/M03-T15-verify: cargo check --locked --tests pass (no warnings); cargo test --locked --lib import_seam pass, 40 passed including the 8 new tests. verify-repository-layout pass; verify-provenance pass; verify-own-code 0 hits; verify-name-policy --strict fails with 1 finding, the same one as before, in src/storage/db/tests/import_seam_hub_ids.rs:256 (M03-T12's file, not changed here). Tests per acceptance line are in .plan/work/M03-T15/evidence.md.
risks: (1) No full suite run here. Old store tests that insert pre-seam live drives with small ids overlapping imported drives in time will now be weighed by the plan where they used to be refused or kept; the coordinator's full suite should show any such test. (2) An inherited drive the Hub extended without recording any position is recognised only until the import lists it; after that the source copy replaces it on replay. (3) decided_seq is a per-vehicle decision counter, not the head sequence; source rows removed in the store also get a sync tombstone, and M03-T16 must keep packs consistent with that.
questions_for_g: none
### Findings
Tests (all in src/storage/db/tests/projection_state.rs; each scenario test publishes twice and checks the replay changes nothing):
- import_seam_source_id_at_the_base_is_refused (replaces the test at :570)
- import_seam_replay_after_a_clash_keeps_every_drive
- import_seam_drive_across_a_window_edge_is_stored_once
- import_seam_inherited_drive_closed_earlier_by_source_keeps_hub_positions
- import_seam_standalone_positions_inside_coverage_are_the_hubs
- import_seam_source_time_correction_after_a_skip
- import_seam_publishing_between_two_windows (also checks that an open window refuses publication without changing anything)
- import_seam_restore_then_import (the Hub position at the last instant is kept: this test is the restore boundary fix)
