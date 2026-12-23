## RESULT DOCK-REOPEN
status: done
summary: The first-run step now reports whether its window was shown: `LaunchPresentation.showFirstRunOnboarding` returns Bool (`showFirstRunOnboarding() != nil` in production). If that window is refused (for example during Delete Hub and Data), `showLaunchWindow` raises the dashboard, so a Dock click is no longer lost (commit 3fe86550).
New test: HubRenameMigrationTests/testADockReopenRaisesTheDashboardWhenFirstRunOnboardingIsRefused calls the real `applicationShouldHandleReopen` through the recorded seam. It expects ["first-run onboarding refused", "dashboard"] and a false return.
The test cannot pass on 3dd34618 because it does not compile there: the seam returned Void.
Round 3 section added to .plan/work/DOCK-REOPEN/notes.md; G's test command is unchanged because the new test is in HubRenameMigrationTests.
changes: macos/TesatlasHubApp/TesatlasHubApp/AppDelegate.swift, macos/TesatlasHubApp/TesatlasHubAppTests/HubRenameMigrationTests.swift
verification: build.sh build-for-testing via run-job/slot (jobs/dockreopen/r3-build-1) BUILD-FOR-TESTING-OK, exit 0; verify-repository-layout pass; verify-provenance pass; verify-name-policy --strict pass; verify-own-code pass (0 hits); git status clean. No tests run (DAY-RULES 23).
risks: The new test and the updated recorder are compiled but not run until G runs the focused AppKit command.
questions_for_g: none
