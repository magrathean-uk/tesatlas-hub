## RESULT REV-CX-SSA
status: done
summary: Reviewed 14e96496. Verdict **changes required**. Four P2 findings. The default 20 s frame and 22 s gap limits match the baseline.
changes: .plan/work/REV-CX-SSA/findings.md, .plan/work/REV-CX-SSA/progress.md
verification: `git show`, `git diff` and `git grep` completed. `git diff --check db395b0f...14e96496` passed. Static review only.
risks: none
questions_for_g: none

### Findings

1. **P2 - A window close can discard the service deadline.** If the window closes while a 6 s service stop is pending, the default stop can consume the one-shot sender. If both signals are ready, the collector can also select the window close first. Either path can use the default write limits with only 6 s available. `src/application/main/macos_service.rs:750`, `src/collection/collector/owner_supervision.rs:1050`
2. **P2 - Time in the supervisor queue extends the deadline.** A request queued with 10 s left still grants nearly 10 s after a 6 s delay. The collector can start a gap write with under 4 s of service work time left and wait up to 5 s for SQLite. `src/runtime/operator/authority.rs:913`, `src/runtime/operator/authority.rs:1046`
3. **P2 - The earlier stop record can miss discarded telemetry.** With a 6 s grant and a stream whose first frames are still queued, the stop can discard those frames while leaving the gap at shutdown time. Handback can then retain coverage over the missing interval. `src/collection/collector/streaming.rs:618`, `src/collection/collector/tick.rs:2024`
4. **P2 - The short-stop warning can claim a record that never committed.** If a concurrent writer holds the catalogue lock through the first stop transaction’s busy timeout, the warning still says the earlier stop record stands. `src/collection/collector/tick.rs:2025`, `src/collection/collector/streaming.rs:560`
