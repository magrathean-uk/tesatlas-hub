## RESULT REV-CX-M03-T24
status: done
summary: verdict: changes-required
  reviewed: 93fb0d5
  Two blocking findings; full report in .plan/work/REV-CX-M03-T24/findings.md.
  No external-code copying indicator found.
changes: .plan/work/REV-CX-M03-T24/findings.md, evidence.md, progress.md
verification: PASS frozen SHA, git diff --check and static extraction comparison; no builds, tests or network access
risks: Static inspection only; collector lock duration remains unmeasured
questions_for_g: none

### Findings

1. Blocking, P2: `src/import/source_db/projection_state/frozen_prior.rs:18` leaves the history-sized temporary prior behind after process death. Add crash-safe ownership and recovery or an anonymous file lifetime.
2. Blocking, P2: `src/import/source_db/importer/seam_physical_route_handback_tests.rs:1347` tests ordinary error returns without restarting the store. Add the required subprocess kill-and-reopen proof around staging, publication and commit.
