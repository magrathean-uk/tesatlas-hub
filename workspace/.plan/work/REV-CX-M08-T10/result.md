## RESULT REV-CX-M08-T10
status: done
summary: verdict: changes-required
  reviewed: 0dd2c0c
  Completed review: 7 blocking and 5 should-fix findings.
changes: .plan/work/REV-CX-M08-T10/findings.md, .plan/work/REV-CX-M08-T10/progress.md
verification: Frozen source/diff inspection completed; git diff --check da80b1d..0dd2c0c PASS, exit 0. No builds, tests, network or Keychain access.
risks: Runtime behaviour remains unverified under the read-only constraints.
questions_for_g: none
### Findings
Full evidence, failure scenarios and smallest fixes: .plan/work/REV-CX-M08-T10/findings.md

1. blocking: Out-of-scope credential window fences and regression tests removed.
2. blocking: Interrupted import loses original config and restart obligation.
3. blocking: Partial Stop failure receives no service recovery.
4. blocking: Loaded LaunchAgent mistaken for successful service restart.
5. blocking: Import recovery proceeds before importer quiescence.
6. should-fix: Import failure masks simultaneous restart failure.
7. should-fix: TLS file publication leaves partial/orphaned files and durability gaps.
8. blocking: TLS setup bypasses existing config-file safety checks.
9. should-fix: Whole-config replacements overwrite concurrent changes.
10. blocking: Pairing retry skips restart after unsuccessful TLS activation.
11. should-fix: History-only rewrite mishandles valid TOML forms.
12. should-fix: Required focused test class still overwrites the general pasteboard.
