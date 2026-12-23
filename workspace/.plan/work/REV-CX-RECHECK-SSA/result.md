## RESULT REV-CX-RECHECK-SSA
status: done
summary: Original P2s 1 and 3 remain open. P2s 2 and 4 are closed. The repair introduced one new P2.
changes: `.plan/work/REV-CX-RECHECK-SSA/findings.md`, `.plan/work/REV-CX-RECHECK-SSA/progress.md`
verification: `git show`, `git diff`, `git grep`, `git diff --check 14e96496..d0febced` and report checks passed. Static review only.
risks: Stream writes can start before the service deadline reaches the collector. Handback can overstate coverage or remove valid coverage.
questions_for_g: none

### Findings

reviewed: d0febced  
verdict: changes required

1. **P2 OPEN.** An overlapping close can start drain writes under the default limits while the timed service stop is still queued. The tests cover the grant after it reaches the slot. `src/runtime/operator/authority.rs:842`, `src/collection/window/supervisor.rs:199`.
2. **P2 CLOSED.** The queued request carries an absolute deadline, and the collector derives its cut-offs from that deadline. `src/runtime/operator/authority.rs:866`, `src/collection/collector/streaming.rs:528`.
3. **P2 OPEN.** A discarded frame’s provider timestamp can precede the poll receipt used as the gap start. The pinning test always puts the poll first. `src/collection/collector/streaming.rs:691`, `src/collection/collector/tests/stream_evidence_b2.rs:861`.
4. **P2 CLOSED.** The warning uses the first stop transaction’s outcome. The test pins the warning for an unrecorded stop. `src/collection/collector/owner_supervision.rs:1160`, `src/collection/collector/streaming.rs:607`.

A car with no qualifying durable evidence receives zero handback coverage. An empty scheduler timestamp alone gives a weaker guarantee because handback also counts current-only discovery and Hub-range rows. `src/storage/db/collection_coverage.rs:304`.

**New P2.** A queue containing only a control event can backdate the account-wide gap even when no frames were lost. That can strip another car’s valid coverage and cause a later import to delete its positions. `src/collection/collector/streaming.rs:691`, `src/storage/db/collection_coverage.rs:759`, `src/storage/db/transaction_helpers.rs:668`.
