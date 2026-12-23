## RESULT REV-CX-M09-T11
status: done
summary:
verdict: changes-required
reviewed: 2a745183
Three blocking defects and one should-fix item. All five review areas completed.
changes: .plan/work/REV-CX-M09-T11/{findings.md,evidence.md,progress.md}
verification: PASS - frozen git diff/show/grep inspection and fourteen unchanged test-body comparisons. No builds or tests run.
risks: Executing results remain writer-reported; collector-wide receipt predates the reviewed commit.
questions_for_g: none
### Findings
- B1: Doctor treats origin as current scope proof after an unchecked narrowed refresh: src/runtime/diagnostics.rs:438.
- B2: Public fixture writer is gated only by debug assertions, allowing non-test builds: src/auth/credential_sign_in.rs:77.
- B3: Missing-scope coverage became older-row refusal coverage: src/platform/macos_launch_agent/tests.rs:1335; src/runtime/diagnostics/readiness_tests.rs:931.
- S1: Ignored Fleet fence test already expects command refusal and should run: src/collection/collector/tests/write_guard.rs:1305.
- Full findings and evidence: .plan/work/REV-CX-M09-T11/findings.md and evidence.md.
