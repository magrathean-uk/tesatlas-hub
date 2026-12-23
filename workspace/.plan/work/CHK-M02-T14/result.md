## RESULT CHK-M02-T14
status: done
summary: The verify passed on fd32e34 (the worktree was clean before and after).
  The wrapper runs xcodebuild with `-quiet`, so the full run has no per-test counts, only exit 0 and PASS.
  The brief's `OnboardingWindowControllerOwnerTests` and `OnboardingWindowControllerEntryTests` are not classes (they are extensions), so I used `OnboardingWindowControllerTests`.
  I added `HubServiceLifecycleTests`, `HubDiagnosticsPresentationTests` and `CollectionStatusTests`, the other classes that use the owner fake.
  The change to `macos/TeslatlasHubApp/TeslatlasHubAppTests/HubLifecycleOwnerSupport.swift` is confined to the fake's default answer: three lines, a `signedIn` constant and a `"setup"` case in `OwnerRunner.defaultResult`.
  A second run of the 11 finding tests by name, with a result bundle, gave 11 passed, 0 failed, 0 skipped.
check: pass
checked: fd32e3465e7ad4cdd66c0e2d72a9616bbb9bce90
changes: none (evidence only in .plan/work/CHK-M02-T14/: evidence.md, progress.md, jobdir.txt, jobdir2.txt)
verification: hostload.sh run --strict, slot acquired at once, scripts/test-macos-appkit-focused.sh over the six classes above: exit 0, pass
  Same wrapper on the 11 named tests with a result bundle: exit 0, pass
  An earlier by-name attempt exited 65 because of my own shell word-splitting mistake (no tests ran), and I reran it correctly.
risks: The Rust files in the diff (`src/auth`, `src/collection`) were outside this verify and were not run.
  There is no negative test for the `previewMode` refusal in `retryOwnerDiscovery`.
  The onboarding retry button guard (`authWindow == nil, !busy`) is covered only at controller level, not through the button.
questions_for_g: none
### Findings
1. Invalid reports advance onboarding: closed. `testOwnerSignInRefusesAnIncompleteReportAndHoldsNoGrant` sends 32 bad outputs through `configureTeslaAccount` (empty, truncated, `[]`, `{}`, a null `vehicleDiscovery`, and others). None succeed, none record a count or hold a grant, and the app shows its own refusal line. `testOwnerSignInReportReadsOnlyACompleteReport` also passes; the parser is `HubOwnerSignInReport.parse` at HubController.swift:2061-2084.
2. Cancelling a new sign-in leaves the previous grant reusable: closed. `testNewSignInEndsTheHeldGrantBeforePreflightAndCancelCannotRestoreIt` runs failed discovery A, then admits B and cancels it. A's retry is refused and a late B configure fails. C refused at its window check also leaves no grant. The grant is dropped on admission (`supersedeOwnerDiscoveryRetry`, HubController.swift:4175 and 4190).
3. Busy onboarding skips grant expiry: closed. `testControllerExpiresTheHeldGrantWhileOnboardingIsBusy` never reads `canRetryOwnerDiscovery` before expiry. It fires early (grant kept, rescheduled), then at the deadline while busy (grant gone, notification posted, busy page not updated). A retry is then refused, and an idle page updates. The controller's own scheduler does this at HubController.swift:4349-4360.
4. Test gap (non-blocking): closed. `testOnboardingAdvancesOnlyOnAConfiguredReport` reaches `.verify` only on a configured report; failed and unknown states stay on the sign-in page.
   `testOnboardingCancelAndWindowCloseDropTheHeldGrant` goes through the real `cancelOperation`, the non-closing cancel and a window close.
   `testHeldRetrySettlesOnceAndALateCallbackCannotRestoreTheGrant` covers a duplicate retry, a duplicate delivery, a timeout settling once, and a late callback after expiry or discard.
   Author risk: after a retry timeout the app keeps offering the retry until the 10-minute deadline. That is a design choice and leaves no finding open.
