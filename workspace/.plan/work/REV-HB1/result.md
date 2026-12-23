## RESULT REV-HB1
status: done
summary: #302 approve: the `.tlbk` check (HubDataRemoval.swift:227-231) protects encrypted backups at preview and when a file appears during the deletion, across all roots. Its tests would fail without the fix (source trace). #271 approve: the refresh no longer raises a configured dashboard again, and Dock reopen and rename hand-over are unchanged. But its test still passes if the old line is put back. Details: .plan/work/REV-HB1/findings.md
changes: none (.plan/work/REV-HB1/findings.md and progress.md written)
verification: none (source trace with git diff and show only; no build or XCTest, per DAY-RULES 23)
risks: #271's fix has no test guard against a straight revert (M1); preview-only raise left in place (L1)
questions_for_g: none
### Findings
- #302 verdict: approve. blocker 0, medium 0, low 0, speculative 1
- #302 S1 speculative: HubDataRemoval.swift:229 protects by file name suffix only, so an archive renamed without `.tlbk` is still deleted; no normal use produces one
- #271 verdict: approve (test hardening M1 recommended). blocker 0, medium 1, low 1, speculative 0
- #271 M1 medium: HubRenameMigrationTests.swift:444-471 only sees `presentation.showDashboard()`; the base line called private `self.showDashboard()` (base AppDelegate.swift:422-423), so a straight revert keeps :466 green. Fix: send all refresh-callback presentations through `presentation`, or have the test detect a window opened directly
- #271 L1 low: AppDelegate.swift:420 preview branch still calls `self.showDashboard()` after the refresh (fixture and development runs only)
