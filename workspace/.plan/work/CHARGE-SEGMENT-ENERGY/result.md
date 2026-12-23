## RESULT CHARGE-SEGMENT-ENERGY
status: done
summary: done-unverified: lane check-3 got no host slot in 10 minutes (3 of 3 busy) and was stopped, so the Rust checks and tests did not run.
The 6.0 row was a wrong expectation, not a defect: `next_window` reads 5.00 at T0+3h, so a 6.00 first counter falls across a 2h gap and correctly closes the charge (C1 R65/R66), giving 6.0 then 9.56.
Fix in 61fd8b0f, test only: the plug-in reads a rising counter 6.00, 8.00, 9.56. Without the event R61a would subtract 5.00 and record 4.56, so the test still covers the event.
Reason recorded in the round 3 section of the CHARGE-SEGMENT-ENERGY notes.md.
changes: src/runtime/lifecycle/charge_segment_energy_tests.rs (commit 61fd8b0f)
verification: verify-repository-layout, verify-provenance, verify-own-code and verify-name-policy --strict pass; not run (no slot): CHARGE-SEGMENT-ENERGY-lane3.sh in the teslatlas-service jobs folder (check --all-targets; tests charge_segment_energy_, lifecycle, handback, live_delta_, geofence, coverage; clippy -D warnings)
risks: the 9 of 9 and lifecycle counts are not shown until the lead runs lane3.sh
questions_for_g: none
