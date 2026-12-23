## RESULT REV-CX-M02-T24
status: done
summary: verdict: changes-required
reviewed: 599181b
One blocking history-loss fault. Evidence: .plan/work/REV-CX-M02-T24/notes.md.
changes: .plan/work/REV-CX-M02-T24/progress.md, .plan/work/REV-CX-M02-T24/notes.md
verification: git diff --check 957a30c..599181b PASS; frozen source inspected; no builds or tests run
risks: Live first-sign-in readiness remains unverified
questions_for_g: none
### Findings

- P1 - hub/src/runtime/operator/authority.rs:515: Rebuilding the supervisor discards `gap_start`. When the first sign-in follows an idle period inside an open window, handback falsely records that period as collected. Later imports skip its positions and charge samples despite having no Hub replacements. Fix: clear only the failure count and retry deadline, preserving the pending gap. Add an advancing-clock regression proving the gap survives reload and its source samples remain importable.

### For the backlog

- The synthetic-slot test does not establish that the original persistent collector absence is resolved through real setup and readiness.
