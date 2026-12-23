## RESULT REV-M07-T05
status: done
summary: verdict: approve
reviewed: 7ef26be
F1 is fixed. A prepared receipt for a vehicle in a blocked rotation now gets 404 again instead of 503, on both served profiles. The F2 note is fixed: the doc now says the generation guard is defensive and that a real restore relies on receipt binding.
The new test would fail without the fix. The coordinator log at 7ef26be shows all 4 journey6_invalidation tests passing. I found no new defects in the changed lines. Details are in `.plan/work/REV-M07-T05/notes.md` (Round 2).
changes: /Users/owner/dev/source/teslatlas-service/hub/.plan/work/REV-M07-T05/notes.md (added a Round 2 section)
verification: none (read-only review); read coordinator log .plan/work/M07-T05/coord-test-r2.log: cargo test --locked --lib journey6_invalidation at 7ef26be, 4 passed, exit 0
risks: The restore-generation tests change the generation with raw SQL and do not exercise restore_data_backup. This is documented and accepted as a defensive guard.
questions_for_g: none
### Findings
- F1 (round 1, fixed): src/sync/prepared_map.rs:1207-1209 maps PhysicalV3SecondHeadUnsupported to Ok(None), so current_receipt returns None and the route answers 404. On this read path the error is raised only at src/storage/db/physical_v3_admission.rs:747. The other two places that raise it (:103, :122) are staging paths and are not affected. The pack route was already 404, because its candidate SQL requires serve_state='public_first'.
- Test (new, sound): src/sync/prepared_map/journey6_invalidation.rs:397-452 publishes a head and gets the receipt on 1.3.0 and 1.4.0. It then sets the vehicle to blocked_rotation, checks that the store returns SecondHeadUnsupported, and asserts 404 on both the receipt and pack routes for both profiles. Before the fix the receipt route answered 503, so the test fails on the old code.
- Note F2 (round 1, fixed): docs/development/v7/live-sync-wire.md:23 now says no production path changes the source generation, that restore copies the generation along with the catalogue, and that receipt binding rejects preparations from checkpoints newer than the backup. It also names the regression-guard test and the synthetic tests. All of this matches the code.
- New defects in changed lines: none.
