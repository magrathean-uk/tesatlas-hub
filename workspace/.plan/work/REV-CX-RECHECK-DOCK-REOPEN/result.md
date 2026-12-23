## RESULT REV-CX-RECHECK-DOCK-REOPEN
status: done
summary: Reviewed `3dd34618`. Verdict **changes required**. All three round-one findings are closed. One new P2 and no new P1s.
changes: `.plan/work/REV-CX-RECHECK-DOCK-REOPEN/findings.md`, `.plan/work/REV-CX-RECHECK-DOCK-REOPEN/progress.md`
verification: `git show`, `git diff` and `git grep` passed for the review. `git diff --check` passed for `d1d97ddb...3dd34618` and `8500da45...3dd34618`.
risks: AppKit runtime behaviour and XCTest execution remain unverified.
questions_for_g: none

### Findings

1. **Closed.** Dock reopen raises the existing onboarding controller. The test checks its identity, route and dismissal policy. `macos/TesatlasHubApp/TesatlasHubApp/MainWindowController.swift:1417`
2. **Closed.** Tests call both AppKit delegate methods and check their responses before and after launch work completes. `macos/TesatlasHubApp/TesatlasHubAppTests/HubRenameMigrationTests.swift:446`
3. **Closed.** The panel test checks that the weak reference clears after every attempt and before the retry alert. `macos/TesatlasHubApp/TesatlasHubAppTests/HubRenameMigrationTests.swift:325`
4. **New P2.** During **Delete Hub and Data**, click the Dock icon after the configuration is removed while the dashboard is minimised. Reopen requests first-run onboarding, which the active deletion blocks. The callback still reports success and suppresses AppKit’s default handling, leaving the dashboard minimised. `macos/TesatlasHubApp/TesatlasHubApp/AppDelegate.swift:349`
