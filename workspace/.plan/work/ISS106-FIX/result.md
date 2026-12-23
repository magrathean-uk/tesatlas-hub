## RESULT ISS106-FIX
status: partial
summary: All eight findings (all P2) are fixed and none was rejected; the fixes are in commit 491458ba and the tests in ad92211c. Each finding has its own `rev_cx_iss106_N_` test: all 8 fail on 4fdd2138's code and all 8 pass on 491458ba.
Cause of partial: 12 of the 20 `design_later_106_` tests were not run (no build slot; check-7 timed out after 1800 s). 8 passed before the cap; the other required filters all pass.
Finding 5 is fixed by refusing the fold (`Inexact`), so a schema-2.0 base with no settings row is not given a default row. The old test that expected the default row was replaced.
Finding 6 is fixed with a new durable `hub_metadata` mark (`v2_lineage_rebase_live:<vehicle>`) that keeps the import replacement fence after the spans are retired.
Details are in .plan/work/ISS106-FIX/notes.md.
changes: src/collection/collector/owner_supervision.rs, src/storage/db/v2_lineage_rebase.rs, src/sync/hub_pack/lineage_fold.rs, src/storage/db/import_seam_ahead.rs, src/storage/db/import_finalization/lineage_retirement.rs, src/storage/db/tests/lineage_rebase.rs, src/storage/db/tests/lineage_rebase_fold.rs (commits ad92211c, 491458ba)
verification: check-4: `cargo test --lib rev_cx_iss106_` on the old code 0/8 (fail as intended), on 491458ba 8/8 pass.
check-6: `cargo check --locked --all-targets` pass; clippy `--all-targets -- -D warnings` pass.
check-6 filters: compatibility_import_successor_rejects_pack_513_and_preserves_exact_limit 1/1, live_delta_ 5/5, retired_lineage 2/2, seam_physical_route_ 16/16, handback 58/58, design_later_60_ 12/12, import_state_compaction_ 4/4, design_later_106_ 8 passed before the cap.
Not run: the 12 remaining design_later_106_ tests (script /Volumes/4TB/dev/work/jobs/tesatlas/ISS106-FIX-lane-7.sh).
Layout, provenance, own-code and name-policy --strict gates pass on 491458ba.
risks: The `design_later_106_b` fold tests have not run, including the changed `lowered_limits_give_oversized`, and they cover the finding 4 and 5 changes.
In check-5, `design_later_106_` ran for about 27 minutes under heavy load without finishing; the 512-pack fill tests are probably just slow, but a hang is not ruled out.
The finding 6 mark is never cleared, so a rebased vehicle keeps its import replacement fence permanently (intended).
questions_for_g: none
