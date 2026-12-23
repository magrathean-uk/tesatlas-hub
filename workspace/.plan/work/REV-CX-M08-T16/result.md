## RESULT REV-CX-M08-T16
status: done
summary: verdict: changes-required
  reviewed: c73399b3
  One blocking defect and three should-fix items. Full report: .plan/work/REV-CX-M08-T16/findings.md
changes: .plan/work/REV-CX-M08-T16/findings.md, .plan/work/REV-CX-M08-T16/progress.md
verification: PASS frozen Git inspection, git diff --check and report checks; no builds or tests run
risks: Source inspection only; separate guest proof remains with the lead
questions_for_g: none

### Findings

- Blocking: `src/platform/name_migration/cli.rs:118` waits indefinitely for a hung serving-check, preventing both the app window and retry alert.
- Should-fix: `src/platform/name_migration/tests.rs:632` fabricates restart success; the real check can accept collector absence during an Open window.
- Should-fix: `src/platform/name_migration/cli.rs:85` restarts an already serving recovery Hub; failed anchor/time revalidation can close its live window.
- Should-fix: `src/platform/macos_launch_agent.rs:634` retains launchd’s loaded definition; after a bundle-path change, confirmation can accept the earlier binary.
- Ordinary recovery preserves data, note and retirement ordering. Claim fencing and late Keychain-helper handling remain unchanged.
