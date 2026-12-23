## RESULT REV-CX-CONFIRM-DOCK-REOPEN
status: done
summary: The prior P2 is closed. No new P1 or P2 in the Dock reopen path.
changes: `.plan/work/REV-CX-CONFIRM-DOCK-REOPEN/findings.md`, `.plan/work/REV-CX-CONFIRM-DOCK-REOPEN/progress.md`
verification: `git show 3fe86550`, scoped `git grep`, and `git diff --check 3fe86550^ 3fe86550` passed.
risks: AppKit behaviour and XCTest execution remain unverified.
questions_for_g: none

### Findings

**Approve `3fe86550`.** When first-run onboarding is refused during Delete Hub and Data, the reopen handler now brings the existing dashboard forward and activates the app.
