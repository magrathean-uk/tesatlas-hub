## RESULT REV2-AS-M09-SERVICE
status: done
summary: verdict: changes-required
reviewed: 19834a3a 18491da3
Two blocking discovery defects; B1, B3 and B5 closed. B2/B4 limitations recorded as notes.
changes: .plan/work/REV2-AS-M09-SERVICE/findings.md; .plan/work/REV2-AS-M09-SERVICE/progress.md
verification: PASS read-only git diff/show/grep/ls-tree inspection and report readback; no builds or tests run
risks: Production discovery is unreachable without cars; expired access tokens prevent discovery and therefore collector refresh.
questions_for_g: none

### Findings

- Production startup rejects the zero-car state before the new discovery can run.
- Discovery never refreshes an expired access token; the collector that would refresh it requires a configured car.
- Three non-blocking notes cover unhealthy-store admission, replacement proof and process-local window tracking.
- Full evidence: .plan/work/REV2-AS-M09-SERVICE/findings.md
