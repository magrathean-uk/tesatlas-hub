## RESULT REV-CX-RECHECK-WDG-B
status: done
summary: Verdict **changes required** for `7ad5b13b`. Three findings are closed and three remain open under the lead’s ruling. The repair introduces three P2 regressions.
changes: `.plan/work/REV-CX-RECHECK-WDG-B/findings.md`, `.plan/work/REV-CX-RECHECK-WDG-B/progress.md`
verification: `git show`, `git diff`, `git grep` and `git diff --check b054e8c4..7ad5b13b` passed. Static review only.
risks: none beyond findings below
questions_for_g: none

### Findings

- **CLOSED · P1 `gate.rs:165`** — `src/collection/window/gate.rs:171–195,445–454` latches a hard-end reading even while grace entry is pending. A rollback cannot reopen that gate.
- **OPEN · P1 `controller.rs:920`** — `src/collection/window/controller.rs:922–948` rechecks the drive after the time probe. DNS runs before the five-second receive timeout at `src/collection/window/clock.rs:409–433`. Two seconds of DNS followed by a timeout can leave collection authorised for about seven seconds after the drive ends.
- **OPEN · P2 `gate.rs:274` under the lead’s ruling** — `src/collection/window/gate.rs:304–307,349–364` now preserves the triggering reading for permits granted in grace. A stream granted before expiry can still see a jump past the hard end and stop without latching the gate. A correction before the next tick can let the window enter grace later.
- **CLOSED · P2 `controller.rs:1664`** — `src/collection/window/controller.rs:1691–1709` journals the start-up refusal before closing. Resume still requires the same recorded drive to be open at `:1568–1574`.
- **OPEN · P2 `supervisor.rs:153`** — `src/collection/window/supervisor.rs:115–120,151–155,177–182` ends the gap at the pre-tick timestamp. If the step starts at signed expiry and the probe delays the replacement by five seconds, handback counts all five seconds as coverage.
- **CLOSED · P3 `grant.rs:38`** — `src/collection/window/grant.rs:40–51` rejects explicit `null` and preserves the signed bytes when the field is absent.

**New P2 defects**

- `src/collection/window/controller.rs:893–917,1129–1145` — A transient wall jump from 30 minutes before signed expiry to just beyond it can make a refused grace claim those 30 uncollected minutes in handback, even after the clock is corrected.
- `src/collection/window/gate.rs:140–146` — Another held permit can report cancellation before the grace end is journalled. A crash before journal replacement can let the same grace resume after the clock is corrected.
- `src/collection/window/gate.rs:230–235,304–307,410–422` — A delayed callback can apply a prior grace permit’s captured wall reading to a later normal window. If that reading is past the later window’s expiry, the callback closes it early despite both current clocks being within its authorised interval.

**Normal windows.** Fresh permits still enforce the signed wall end and the original monotonic deadline. Reusing the tick’s reading removes the second sample, so a transient jump and correction can go unseen where the former sweep would have caught it. The delayed callback above can close a normal window early.

**Fence.** `src/api/fleet_api/egress.rs` carries the reading required by item 1. It is the sole changed path outside the stated module fence, and the brief names no path exception.
