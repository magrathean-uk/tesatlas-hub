## RESULT REV-CX-M09-T22
status: done
summary: One-pass review completed at f19e2a8f; verdict changes required.
changes: .plan/work/REV-CX-M09-T22/findings.md and progress.md
verification: PASS frozen git show/diff/grep inspection and git diff --check; no checkout, builds or tests.
risks: Runtime behaviour assessed by inspection only.
questions_for_g: none
### Findings
- `hub/src/auth/credential_sign_in/protocol.rs:292`: public `SignInAttempt::begin` remains available in release and plain debug builds. It uses unbounded authority to commit a pending Fleet sign-in without the real begin flow's window check.
- No additional ungated Fleet grant writer or redemption bypass found. The inspected guards reject `journey-doubles` in release profiles.
- Full evidence: `.plan/work/REV-CX-M09-T22/findings.md`.
