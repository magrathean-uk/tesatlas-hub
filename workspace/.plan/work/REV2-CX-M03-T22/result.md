## RESULT REV2-CX-M03-T22
status: done
summary: verdict: changes-required
  reviewed: 1d481b3
  No: the failed-write stale-head path is guarded, but reconciliation introduces a new owner-facing session fault.
changes: none
verification: PASS - frozen git show/git grep inspection and git diff --check 2922820..1d481b3. No builds or tests run.
risks: Inspection only; read-only sandbox prevented progress.md writes.
questions_for_g: none
### Findings
1. P1 - Retrying an older handback can close a later window's active drive or charge. `src/runtime/operator/authority.rs:587` reconciles after supervisor.step(), including while Open. `src/collection/window/controller.rs:682` replays previous handbacks, while open() permits another window with coverage still unreconciled. If a later window collects before the retry succeeds, `src/storage/db/collection_coverage.rs:261` closes its current sessions too. The handback event closes sessions regardless of its older timestamp (`src/runtime/lifecycle/phase_events_tests.rs:484`), so ongoing collection can split a drive or charge prematurely. Fix: reconcile before admitting another window, or restrict replayed closure to the handed-back window's sessions. Add a failed-handback, later-window, delayed-retry regression.
