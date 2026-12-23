## RESULT M03-T20
status: done
summary: F1: promotion takes the phase from the final open session (open drive Driving, else open charge Charging) and never restores the previous phase.
summary: F2: a new lifecycle Hub event `handback` closes the open drive and the open charge at their last evidence. It is stored and applied through the ordinary intake, as `no_data` is, with no change to the collector's loop. It runs in the transaction that records a window's handback (expiry, operator close, the admission mirror) or seals a restored window with no window running here, and only on that change, so it runs once. A window still open closes nothing.
summary: Fail-first: 9 failed, each on its finding. The first verify on 4b4ea88 failed only on a test assertion (it counted stored events, which the intake prunes once applied). efc4517 asserts the lifecycle cursor instead; verify then passed.
changes: src/storage/db/transaction_helpers.rs (promotion phase), src/runtime/lifecycle/projection.rs and drive_and_charge.rs (handback event), src/storage/db/collection_coverage.rs (close at handback and restore sealing; record_coverage_handback lives there too), doc comments in src/collection/window/controller.rs and src/runtime/operator/admission.rs, docs/operations/collection-windows.md (handback paragraph).
changes: Tests: new src/storage/db/tests/seam_repair_handback.rs and src/collection/window/tests/seam_repair_handback.rs, plus a test in src/runtime/lifecycle/phase_events_tests.rs. Registered in src/storage/db/tests.rs and src/collection/window/tests.rs. Fixtures exposed in seam_repair_store.rs and import_seam_coverage.rs; the T18 open-drive fixture gains an odometer so a close keeps the drive. provenance-manifest.json unchanged (existing globs cover the new files). Commits 7945382, 01371de, 4b4ea88, efc4517.
verification: Fail-first on 7945382, `cargo test --locked --lib seam_repair_handback`: 1 passed, 9 failed on their findings (job M03-T20-fail1).
verification: `cargo check --locked --tests`: pass, no warnings (jobs M03-T20-check1, M03-T20-check2).
verification: Verify on 4b4ea88: 7 failed on the event-count assertion only (job M03-T20-verify2).
verification: Block verify on efc4517, `cargo test --locked --lib seam_repair_handback && cargo test --locked --lib seam_repair_store`: pass, 10 then 9 (job M03-T20-verify3, hostload slot with PLAN_LOAD_MAX=12, build lock slot hub).
verification: Gates on efc4517: layout, provenance, name policy --strict, verify-own-code (0 hits), git diff --check: pass. Evidence: .plan/work/M03-T20/evidence.md.
verification: Not run (DEC-081): the coordinator should run the whole library suite. Any test that hands back, or seals a restored window, with lifecycle sessions still open now sees them closed.
risks: After the close the phase follows the last recorded reach. For a seeded open session with no Hub observation the phase stays as it was, which is the existing `no_data` behaviour.
risks: The admission mirror dates the event at that window's close, even when a later window left the session open. The end is still the last evidence, because the event time never sets it.
risks: none beyond these two.
questions_for_g: none
### Findings
Tests per acceptance line:
- F1, phase from the final state on both publications (drive adopted, charge samples once, persisted and served `Driving`): seam_repair_handback_promotion_takes_the_phase_from_the_final_state.
- F2, closed at last evidence, mid-drive and mid-charge, then later disjoint imports, twice; materialised and journalled once: seam_repair_handback_mid_drive_closes_once_at_its_last_evidence, seam_repair_handback_mid_charge_closes_once_at_its_last_evidence.
- F2, after a restore: seam_repair_handback_restore_closes_the_open_drive_once, seam_repair_handback_restore_closes_the_open_charge_once, seam_repair_handback_restored_window_closes_once_on_either_path (new host and import admission).
- F2, window expiry and operator close through the real controller: seam_repair_handback_expiry_closes_the_open_charge, seam_repair_handback_operator_close_closes_the_open_drive.
- F2, the lifecycle event itself: seam_repair_handback_event_closes_the_drive_and_the_charge_at_their_last_evidence.
- A window still open closes nothing: seam_repair_handback_a_window_still_open_closes_nothing.
