## RESULT REV-CX-RECHECK-WGE
status: done  
summary: Four original findings closed, one remains open, and the repair introduced two P2 defects.  
changes: .plan/work/REV-CX-RECHECK-WGE/findings.md, .plan/work/REV-CX-RECHECK-WGE/progress.md  
verification: `git show`, `git diff`, `git grep` and `git diff --check` passed on the frozen snapshot. Static review only.  
risks: See Findings.  
questions_for_g: none

### Findings

reviewed: eba22424  
verdict: changes required

1. **P1 CLOSED** (`src/collection/window/gate.rs:177`, `src/api/fleet_api/egress.rs:121`). Held streams refuse new sends during the journal write. The pinning test checks a held permit while the write is pending.
2. **P2 CLOSED** (`src/collection/window/controller.rs:888`). The corrected tick reading caps the handback end after a hard-end latch. The test pins both the close reason and handback timestamp.
3. **P2 CLOSED** (`src/collection/window/supervisor.rs:117`). The post-tick reading ends an armed window’s gap. The test pins the restart timestamp after a clock correction and a slow drive check.
4. **P2 CLOSED** (`src/collection/window/supervisor.rs:127`). A no-grace window uses the pre-tick gap endpoint. The test pins that endpoint after a five-second probe.
5. **P2 OPEN** (`src/collection/window/controller.rs:977`, `src/collection/window/clock.rs:95`). Millisecond truncation can measure a 5.0007-second probe as 5,000 ms and reopen grants. The test covers 5.8 seconds.

The author accepted all five findings.

**New P2 defects**

- A held stream can recognise the window as closed before the grace end is durable. A crash in that interval can let a same-boot restart reopen the grace. The existing waker test covers token cancellation only. `src/collection/window/gate.rs:177`, `src/api/fleet_api/egress.rs:121`, `src/collection/window/controller.rs:1593`.
- A corrected latch can cancel an in-flight token exchange immediately. The supervisor compares its stale pre-tick reading against deadlines computed from the corrected close time. `src/collection/window/controller.rs:896`, `src/collection/window/supervisor.rs:214`.

**No-grace judgement.** A window with omitted or zero grace keeps the `db395b0f` signed deadlines, probe behaviour, exchange grace and handback accounting. Synchronous permit checks can now see a close before their tokens are cancelled.
