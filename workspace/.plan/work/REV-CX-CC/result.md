## RESULT REV-CX-CC
status: done
summary: Reviewed CC-1 to CC-3 at `53e4dff9`. Six P2 findings and no P1 findings.
changes: `.plan/work/REV-CX-CC/findings.md`, `.plan/work/REV-CX-CC/progress.md`
verification: `git show`, `git diff`, `git grep` and `git diff --check` passed. The lead reported passing check, clippy and focused tests. This review was static.
risks: none
questions_for_g: none

### Findings

**Verdict: changes required.**

1. **P2** `hub/src/storage/db/geofences_and_terrain.rs:1227` — Import admission on schema 83 can reach charge close while reconciling an open window. The flag column is absent, so the transaction rolls back and import is refused.
2. **P2** `hub/src/runtime/lifecycle/drive_and_charge.rs:2478` — After A closes at 2.00 kWh, a 3.00 kWh disconnection recovered on the next battery frame records 3.00 kWh and a second £2 fee. The recovered row should record 1.00 kWh with the fee waived.
3. **P2** `hub/src/runtime/lifecycle/drive_and_charge.rs:2717` — A coarse sample overwrites the last full odometer while A is open. B can then miss a 0.20 km same-class rise and record 4.56 kWh with the fee waived instead of 9.56 kWh with a fee.
4. **P2** `hub/src/runtime/lifecycle/state_and_updates.rs:378` — When B opens without an odometer, its first usable odometer can prove movement on the next sample. The open row skips that check and keeps A’s baseline and fee waiver.
5. **P2** `hub/src/runtime/lifecycle/state_and_updates.rs:346` — Upgrading after a parked `NoPower` reading at 0.00 kWh can waive the first real charge’s £2 fee even though no earlier charge row exists.
6. **P2** `hub/src/runtime/lifecycle/charge_continuity_tests.rs:589` — C22 produces and asserts 3.00 kWh for the first row. The adopted table specifies 2.34 kWh, which conflicts with the general empty-ledger rule.

The pack and 1.4 encodings retain their existing fields. The full report is in `.plan/work/REV-CX-CC/findings.md`.
