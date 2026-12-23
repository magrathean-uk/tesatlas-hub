## RESULT REV-CX-M02-T25
status: done
summary: verdict: approve
reviewed: 04dcee2
Both test changes faithfully reflect intended product behaviour and retain the security checks.
changes: .plan/work/REV-CX-M02-T25/progress.md only
verification: PASS - frozen git diff/show/grep inspection against M02-T10 and DEC-131; no builds or tests run
risks: none blocking
questions_for_g: none
### Findings
- Credential test: both second acquisitions are refused while their original holders remain live; acquisition succeeds after release. The integration test exercises production lease code without cfg(test).
- Supervision test: tolerates the first missed probe and drives the remaining retries. It retains assertions for ClockInvalid, observation release before handback, Closed state and a closed gate.
- For the backlog: replace fixed 100 ms sleeps with probe synchronisation to avoid scheduler-dependent failures.
