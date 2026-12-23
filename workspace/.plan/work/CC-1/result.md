## RESULT CC-1
status: done
summary: Session ledger (design 2.1 to 2.4) gives every record (R61, R70, issue #13 reopen, gap recovery) its baseline and fee slot; every close writes back its peak; old blobs seed once from a charge-close snapshot.
  The parked snapshot no longer sets the energy baseline; `charge_energy_baseline` is removed. `ProjectionCharge.continues_plug_in` (never serialised, None outside the lifecycle) is carried, billing does not read it yet.
  Deviations (notes.md): preset counter kept in `OpenCharge.preset_last_kwh`; Disconnected break applied after the charge steps; C22 asserts 3.00 + 2.00 (design table says 2.34).
  `the_baseline_follows_r61a` replaced by `the_baseline_follows_the_session_ledger`; decisions-log line in notes.md.
  Commit a8baf7d4; notes: .plan/work/CC-1/notes.md
changes: src/runtime/lifecycle/{models,state_and_updates,drive_and_charge,projection,charge_tests,cost_tests,b3_c2_b_tests}.rs, src/runtime/lifecycle.rs, new src/runtime/lifecycle/charge_continuity_tests.rs, src/sync/hub_pack/model.rs, src/import/source_db/projection.rs, test literals in src/storage/db/tests/{cost_close,schema22_and_lifecycle}.rs, src/api/public_query/b3_c6_c1_tests.rs, src/api/server/tests/public_history.rs, src/sync/hub_pack/tests/writer_basics.rs, src/import/source_db/direct/tests.rs
verification: lane job CC-1-check-2 on a8baf7d4's tree: cargo check --locked --all-targets pass; cargo test --locked --lib -- lifecycle handback cost_tests charge_continuity_ pass (467 passed, 29 charge_continuity_c*); clippy --all-targets -D warnings pass; layout, provenance, own-code, name-policy --strict gates pass; full unfiltered suite not run (day rule 5)
risks: K_ODO_MIXED_KM = 1.0 km is below one step if a sparse source sends whole miles (models.rs doc says so; no parser rounds, the stream carries 0.1 mi)
  A fresh Hub that sees only parked readings before its first charge now counts that charge's whole counter (design C28); main subtracted the parked counter
  ProjectionCharge derives PartialEq: a test outside the filters that compares a lifecycle row with a stored copy would now differ
questions_for_g: none
