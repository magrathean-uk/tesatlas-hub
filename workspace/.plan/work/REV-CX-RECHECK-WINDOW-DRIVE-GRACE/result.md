## RESULT REV-CX-RECHECK-WINDOW-DRIVE-GRACE
status: done
summary: Changes required on Hub `95aa3a2e`. Findings 1, 3 and 5 remain open. Three new P2 defects affect restart and hand-back.
changes: `.plan/work/REV-CX-RECHECK-WINDOW-DRIVE-GRACE/findings.md` and `progress.md` in the same directory
verification: `git show`, `git diff` and `git grep` pass for static inspection. `git diff --check 1da0d422..95aa3a2e` passed. Report read-back passed. No build or tests run.
risks: A held request can accept a late response. An expired grace can reopen. Hand-back can misstate coverage.
questions_for_g: none

### Findings

1. **OPEN (P1)** - A held request can finish after the grace end or confirmation deadline when wall time steps forward between checks. `src/api/fleet_api/egress.rs:161`, `:201`.
2. **CLOSED** - Renewal and restart require the persisted vehicle and drive IDs. `src/collection/window/controller.rs:987`, `:1020`, `:1369`, `:1522`.
3. **OPEN (P2)** - A pre-expiry run or stream can hit its private deadline before the gate enters grace. The real-run test checks task and lease survival and hand-back. Its assertions do not establish a post-expiry observation. `src/api/fleet_api/egress.rs:62`, `:173`, `:183`, `src/collection/collector/tests/collector_resilience.rs:1981`.
4. **CLOSED** - The lifecycle check qualifies inherited live drives. `src/runtime/operator/authority.rs:208`, `src/storage/db/import_seam_ahead.rs:551`.
5. **OPEN (P2)** - A held permit can observe expiry without journalling it, and the fresh-permit path ignores an end-journal write failure. Same-boot restart can reopen the grace after a wall rollback. `src/collection/window/gate.rs:255`, `:327`, `:333`, `src/collection/window/controller.rs:1489`.
6. **CLOSED by ruling 7** - The `observe` timer was excluded. `src/application/main/dispatch.rs:2322`.
7. **CLOSED** - The grant and issuer reject overflow of expiry plus grace plus gap. `src/collection/window/grant.rs:89`, `src/collection/window/issuer.rs:435`.

Absent and zero grace preserve main’s signed cut-off by inspection, including for a run or stream already under way. The qualifying-drive check passes live and on restart. The strict held-permit deadline and durable observed-end checks fail.

- **New P2** - Resume reconstructs the monotonic confirmation deadline from the wall deadline and can renew after the actual lease expired. `src/collection/window/controller.rs:1517`.
- **New P2** - An operator close before the first grace tick can omit authorised grace collection from hand-back. `src/collection/window/controller.rs:864`, `:939`, `:1097`.
- **New P2** - Restart calculates the gap before adopting the grace journal and can count downtime as covered. `src/collection/window/controller.rs:1249`, `:1489`.
