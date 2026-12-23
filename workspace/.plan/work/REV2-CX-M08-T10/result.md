## RESULT REV2-CX-M08-T10
status: done
summary:
verdict: changes-required
reviewed: 61f74cc
No. Seven earlier findings are fixed; four remain incompletely fixed.
changes: [findings.md](.plan/work/REV2-CX-M08-T10/findings.md) and progress.md
verification: PASS frozen-source inspection, credential-path diff empty, git diff --check. No builds, tests, network or Keychain access.
risks: Source inspection only; execution receipts not independently reproduced.
questions_for_g: none

### Findings

- Fixed: 2, 3, 5, 6, 8, 10 and 12.
- Not fully fixed: 4, 7, 9 and 11.
- Blocking: serving-check accepts genuine service failures as `not_ready`.
- Blocking: TLS recovery can delete another active setup’s identity.
- New blocking defect: a stale import record can restart Hub after a later explicit Stop.
- Full path:line evidence and repair recommendations are in findings.md.
