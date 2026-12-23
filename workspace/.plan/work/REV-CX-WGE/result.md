## RESULT REV-CX-WGE
status: done  
summary: Reviewed `db395b0f...5e92fa3b` and recorded one P1 and four P2 findings. Successor-grant isolation and the file fence pass.  
changes: `.plan/work/REV-CX-WGE/findings.md`, `.plan/work/REV-CX-WGE/progress.md`  
verification: `git show`, `git diff`, `git grep` and `git diff --check db395b0f...5e92fa3b` passed. Static review only.  
risks: none  
questions_for_g: none

### Findings

**Verdict: changes required.**

- **P1** `src/collection/window/gate.rs:152` - If the wall clock is corrected after the hard end latches but while the journal is syncing, a held stream can still send a Ping before its permit is cancelled.
- **P2** `src/collection/window/controller.rs:884` - A held permit that sees a brief wall jump past the hard end can cause handback to claim 30 minutes of future coverage after the clock is corrected.
- **P2** `src/collection/window/supervisor.rs:122` - A stale pre-tick reading of expiry plus 120 seconds can end the gap there even though the grace collector restarted at expiry plus six seconds.
- **P2** `src/collection/window/supervisor.rs:183` - In a normal window, a five-second probe on the step that restarts the collector extends an existing custody gap by five seconds compared with the base.
- **P2** `src/collection/window/controller.rs:966` - A 5.8-second probe can measure as five seconds and reopen grants in drive grace.
