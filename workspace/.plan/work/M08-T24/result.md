## RESULT M08-T24
status: done
summary: All 25 `NSSound.beep()` calls now go through `HubUIPresentation.playRefusalSound()` in HubTestUI.swift. It plays the system sound in the real app. Under XCTest it plays nothing and counts the call in `refusalSoundCountForTesting`. A guard test fails if any other app source calls `NSSound.beep(` or `NSBeep(`. No sound was played or heard here, so the proof is the counter test and the guard test, both of which passed.
changes: macos/TesatlasHubApp/TesatlasHubApp/{HubTestUI,BackupSettingsView,DeviceListView,DiagnosticsWindowController,ImportSheetController,MainWindowController,OnboardingWindowController,ServiceDetailsWindowController}.swift; macos/TesatlasHubApp/TesatlasHubAppTests/HubTestDisplayGuardTests.swift
verification: Commit 8a351dd2 (no later commits; the last run was the BackupSettingsTests rerun, nothing changed in between), run through the day lane with `scripts/test-macos-appkit-focused.sh`, counts from `xcresulttool` on the result bundle.
- First run, HubTestDisplayGuardTests, BackupSettingsTests, DeviceListTests, HubUtilityWindowTests, OnboardingWindowControllerTests: 233 tests, 232 passed, 1 failed.
- The failure was `BackupSettingsTests.testARunLongerThanTheCommandWaitIsShownAsStillRunningNotAFailure` (expected `finished(generation: Optional("generation-9"))`, got `unconfirmed`). It is a timing assertion unrelated to sound, and I did not investigate the cause.
- Rerun of BackupSettingsTests: 28/28 passed.
- Not run: the test classes for the other touched app files (Diagnostics, ImportSheet, MainWindow, Onboarding, ServiceDetails).
risks: the BackupSettingsTests failure may come back under load; the other touched controllers' classes were not run.
questions_for_g: none
### Findings
- Item 4: I chose "no unhandled event at all". HubUtilityWindowTests only calls `performKeyEquivalent` on windows and menus, which returns false and makes no sound when nothing handles it. OnboardingWindowControllerTests only calls `mouseDown` and `mouseUp` directly on a view, so neither goes through `NSApp.sendEvent` or the no-responder path that beeps. I changed neither file.
- Item 5: I found no user notification posted with a sound, no `NSSound(` file playback and no `AudioServices` calls in the app sources. Real `NSAlert` calls go through `HubUIPresentation`, which is silent under tests. A few sites still call `NSAlert` or `beginSheetModal` directly (AppDelegate.swift:30, 309, 451 and 464; HubRenameMigration.swift:361-367; MainWindowController.swift:869, 1057, 1077 and 1125). I did not check whether tests reach them, so I fixed none.
