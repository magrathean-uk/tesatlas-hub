## RESULT REV-CX-RECHECK-CSE
status: done
summary: Changes required at Hub `61fd8b0f`. All four original cases close under the revised rule. Five new P2 regressions remain. The repair stayed within the authorised files.
changes: `.plan/work/REV-CX-RECHECK-CSE/findings.md`, `.plan/work/REV-CX-RECHECK-CSE/progress.md`
verification: Frozen-commit `git show`, `git diff`, `git grep` and `git diff --check 05d5c753..61fd8b0f` passed. Source inspection only. The lead’s build and test results were reported separately.
risks: Charge energy and session fees can be undercounted or double-counted across hand-back.
questions_for_g: none

### Findings

1. **P2-1 CLOSED.** A new plug-in first seen at 0.66 kWh after a drive hand-back or a visible reset records the full 9.56 kWh. `src/runtime/lifecycle/drive_and_charge.rs:2585`, `src/runtime/lifecycle/state_and_updates.rs:317`.
2. **P2-2 CLOSED.** The stored mark preserves a known zero and uses the accounted peak across a same-store restart. The original zero, mixed-source odometer and peak-dip examples conserve energy. `src/runtime/lifecycle/models.rs:146`, `src/runtime/lifecycle/state_and_updates.rs:341`.
3. **P2-3 CLOSED.** The new plug-ins in the original cases keep their session fee. `src/runtime/lifecycle/drive_and_charge.rs:630`, `src/runtime/lifecycle/models.rs:1585`.
4. **P2-4 CLOSED under the revised rule.** Idle vehicles get a hand-back event when their parked counter could be reused. A continuation candidate waits for the first usable counter. `src/storage/db/collection_coverage.rs:381`, `src/runtime/lifecycle/drive_and_charge.rs:630`.

**New P2 defects**

- **False join.** After a 10-mile drive between plug-ins, a `Stopped` reply with no counter or odometer followed by a sparse `Charging` reply can preserve the old 5.00 kWh baseline. The second plug-in records 4.56 of 9.56 kWh and loses its fee. The prior code recognised the odometer rise in this sequence. `src/runtime/lifecycle/state_and_updates.rs:328`.
- **False split on a dip.** An uninterrupted session handed back at 0.64 kWh and resumed at 0.63 reports 10.20 kWh when it finishes at 9.56. The same dip in a `Stopped` reply can clear the mark before charging resumes. `src/runtime/lifecycle/drive_and_charge.rs:631`, `src/runtime/lifecycle/state_and_updates.rs:386`.
- **False split after `Complete`.** A car left plugged in at 5.00 kWh before hand-back can top up to 9.56 on the same counter. The repair reports 14.56 kWh across the two rows and applies both fees. `src/storage/db/collection_coverage.rs:381`, `src/runtime/lifecycle/state_and_updates.rs:342`.
- **Stale amount after gap recovery.** After gap recovery advances the accounted counter from 2.00 to 3.00 kWh, the next top-up still subtracts 2.00. A single plug-in ending at 5.00 is reported as 6.00 kWh. `src/runtime/lifecycle/drive_and_charge.rs:2456`, `src/runtime/lifecycle/projection.rs:476`.
- **Duplicate fee at zero.** One uninterrupted DC plug-in split at 0.00 kWh now incurs two £2 session fees. The billing predicate cannot recognise a continuation with a zero baseline. `src/runtime/lifecycle/models.rs:1592`.

**Idle vehicles that never charge.** A `NoPower` reply with a 0.00 counter can qualify for the event. The event itself leaves coverage and sync history rows unchanged. It queues an export check and can advance the catalogue’s last-seen timestamp, reordering `GET /v1/vehicles` even when the car was unseen in that window. `src/storage/db/collection_coverage.rs:306`, `src/storage/db/geofences_and_terrain.rs:351`, `src/storage/db/identity_and_audit.rs:644`.
