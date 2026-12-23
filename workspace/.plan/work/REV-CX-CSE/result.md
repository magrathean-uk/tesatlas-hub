## RESULT REV-CX-CSE
status: done
summary: Changes required. Reviewed 05d5c753 against db395b0f and found four P2 defects. The diff stays within the lifecycle and test scope.
changes: .plan/work/REV-CX-CSE/findings.md, .plan/work/REV-CX-CSE/progress.md
verification: git show, git diff, git grep and git diff --check db395b0f..05d5c753 passed. No checkout, build or tests run.
risks: Incorrect energy totals and session fees propagate to sync clients.
questions_for_g: none

### Findings

- **P2 — A new plug-in can be under-counted.** `src/runtime/lifecycle/drive_and_charge.rs:2585` treats the first Active sample after hand-back as evidence that charging began before the window. A plug-in that starts inside the window and is first sampled at 0.66 kWh reports 8.90 kWh when it ends at 9.56.
- **P2 — Split records can total too little or too much.** `src/runtime/lifecycle/drive_and_charge.rs:2587` replaces a known zero closing counter with the resumed reading. After a same-store restart, a split at 0.00 followed by readings of 0.66 and 9.56 totals 8.90 kWh. The existing snapshot also stores the last reading while the row publishes the peak. A dip from 0.64 to 0.63 at hand-back makes the two rows total 9.57 kWh for a session ending at 9.56. `src/runtime/lifecycle/state_and_updates.rs:395`
- **P2 — A new plug-in can lose its only session fee.** `src/runtime/lifecycle/models.rs:1546` interprets the difference between the raw peak and the recorded energy as proof of a prior plug-in record. The new 0.66 kWh subtraction makes both close and retroactive fill waive the fee.
- **P2 — A mid-session record can still count the full counter.** An idle vehicle gets no hand-back event. Even with an event, an Active sample without a usable counter opens at zero and clears the marker. Either path can report 9.56 kWh for a record that began at 0.66. `src/storage/db/collection_coverage.rs:378`, `src/runtime/lifecycle/drive_and_charge.rs:2588`, `src/runtime/lifecycle/projection.rs:475`

A corroborated mid-record reset still closes and reopens the session. The baseline can change both added and inlet energy and therefore per-kWh costs. Profile 1.4 carries the resulting process totals and cost in the existing fields, and its sample rows still carry the car’s cumulative counter.
