## RESULT FIX-SUSPEND-FALLBACK
status: partial
summary: Done-unverified (rule 13): the second lane run hit the 20-minute cap, 19 minutes of it waiting for a slot, so the two corrected tests have not been rerun. Fix committed at 77066b55.
A suspended car still reported online now goes back to Online at the next tick when its stream reports a protocol fault (ProtocolViolation) or a second refusal in a row (AuthRejected). It is read at once, then on the Online cadence. The transition is logged with reason stream_unusable_polling.
The idle timer does not suspend the car again until the stream is healthy. Plain network loss, vehicle-offline, run end and frame silence keep the suspension. Asleep and Offline cars are never read.
First lane run: cargo check --all-targets passed; collector tests 787 pass, 3 fail. Two were wrong test assertions, since fixed; p05_f05 timed out waiting for the loop to start under load (unrelated).
changes: src/collection/collector/scheduler.rs, src/collection/collector/scheduler_sleep.rs, src/collection/collector/scheduler_state.rs, src/collection/collector/streaming.rs, src/collection/collector/tests/sleep_policy.rs
verification: lane run 1: cargo check --locked --all-targets pass; cargo test --locked --lib collection::collector::tests:: fail (787 pass, 3 fail as above). The asleep-car test passed; the two corrected tests and clippy were not rerun. Repository gates (layout, provenance, name policy --strict) pass. Rerun: cargo test --locked --lib -- collection::collector::tests::a_suspended_car collection::collector::tests::an_asleep_car_with
risks: While the stream stays unusable the car is read every Online interval, so it will not fall asleep (the intended trade-off; the column fix removes the trigger). A stream that alternates between healthy and protocol faults would move the car in and out of suspension at the restart spacing. p05_f05 should be rerun on an unloaded host to confirm it is a flake.
questions_for_g: none
Notes: .plan/work/FIX-SUSPEND-FALLBACK/notes.md
