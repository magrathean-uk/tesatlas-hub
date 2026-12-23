## RESULT REV-CX-WDG-B
status: done
summary: Changes required. Reviewed the full `4173bbbd..b054e8c4` diff. Found three P1s, four P2s and one P3. Both named legacy grant files verified, and the issuer overlap calculation includes grace on both reservations.
changes: `.plan/work/REV-CX-WDG-B/findings.md`, `.plan/work/REV-CX-WDG-B/progress.md`
verification: `git show`, `git diff`, `git grep` and `git diff --check 4173bbbd..b054e8c4` passed. Independent Python/OpenSSL checks passed for both named grant files. Runtime findings are from static inspection.
risks: Late telemetry can pass the grace fence. A grace can resume after an observed end. Hand-back can overstate coverage.
questions_for_g: none

### Findings

- **P1** `src/api/fleet_api/egress.rs:169` A pending response can succeed after the signed grace end, between clock checks.
- **P1** `src/collection/window/gate.rs:165` The gate can refuse a request past the hard end while awaiting the controller, then enter grace when the wall clock rolls back.
- **P1** `src/collection/window/controller.rs:920` A blocking time probe followed by the supervisor sleep can leave collection open for nearly two ticks after the recorded drive closes.
- **P2** `src/collection/window/gate.rs:274` A held permit can observe expiry, then lose that observation when the journal path rereads a corrected clock.
- **P2** `src/collection/window/controller.rs:1664` A startup refusal leaves the active journal intact until closing state is durable. A second restart can reopen the grace.
- **P2** `src/collection/window/gate.rs:110` A failed journal end write and failed removal can leave a resumable entry after the gate closes.
- **P2** `src/collection/window/supervisor.rs:153` Hand-back can count the pause between signed expiry and grace entry as collected coverage.
- **P3** `src/collection/window/grant.rs:38` Adding an explicit JSON `null` to a legacy grant preserves its signature and bypasses the optional integer field check.
