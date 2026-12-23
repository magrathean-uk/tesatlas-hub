## RESULT REV-CX-M08-T25
status: done
summary:
verdict: changes-required
reviewed: 94f89fa4
Completed all six review questions; two blocking defect classes.
changes: .plan/work/REV-CX-M08-T25/findings.md; .plan/work/REV-CX-M08-T25/progress.md
verification: PASS - frozen git show/diff/grep inspection; no builds, tests, network or Keychain access
risks: Guest timing remains unverified
questions_for_g: none

### Findings

- B1: The credentials-present CLI still hashes the entire catalogue twice on success. Other conditional history scans and an idle-path pack check remain.
- B2: Refusals change beyond the stated integrity exception, including an unreadable staging directory on an otherwise healthy store.
- Credential predicate parity holds for stable facts; no new login-loss or wrong-login mechanism found.
- Full evidence and test limits: `.plan/work/REV-CX-M08-T25/findings.md`.
