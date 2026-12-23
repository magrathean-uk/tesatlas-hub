## RESULT REV-CX-R4
status: done
summary: Completed both one-pass reviews; full findings in .plan/work/REV-CX-R4/findings.md.
changes: .plan/work/REV-CX-R4/findings.md; .plan/work/REV-CX-R4/progress.md
verification: PASS: git show/git diff inspection, gh issue view 100/38/51, output readback. No checkout, build or tests.
risks: Process-exit and interruption-recovery behaviour assessed by source inspection only.
questions_for_g: none
### Findings
ISS-B100: APPROVE. Selected-pair pinning meets the design on inspection; no P1/P2 defect found.

ISS-A3851: CHANGES REQUIRED. #38 remains unfixed; #51 diagnostics implemented, with no separate P1/P2 finding.

- P2: hub/src/application/main/source_check.rs:38 - synchronous checkpoint can overrun the shutdown deadline before runtime teardown is reached.
- P2: hub/src/application/main/dispatch.rs:2073 - stop cancels backups only; sign-in requests and collection remain admitted throughout listener drain.
- P2: hub/src/runtime/operator/authority.rs:776 - collector stop timeout is discarded, allowing successful shutdown reporting while the collector still owns unfinished writes.
