## RESULT M04-T03
status: done
summary: Service details and the diagnostics lines now show the Tesla login, the credential state, the collection window (open, pending or closing with times, or closed with its reason, untrusted, faulted, or "Hub is not running"), the sign_in_unavailable refusal and Fleet as parked with no action. Credential states covered: valid with expiry, re-login needed, Owner API refused, refused (not the Hub's own), exposure suspected and needs attention.
summary: `refresh` reads `window status` after `status` only when the controller opts in: `applicationController` does (production and source-run), and the default stays off so the test doubles keep their exact command sequences. A service that isn't loaded is not asked. Nothing is opened, closed or signed in.
summary: Fields are read defensively, and snake_case spellings and millisecond times are accepted. Fields relied on: status `legacyCredentials.present/.storeState/.expiresAt`, `credentialStore.exposureSuspected`, `collectionAttention`; window `phase`, `closeReason`, `deadline`, `startsAt`, `trusted`, `faulted`.
summary: No new files (provenance-manifest.json is outside macos/**) and no new catalogue keys (the localisation test fixes the count at 613), so the new wording is plain English, like the existing attention lines.
changes: macos/TeslatlasHubApp/TeslatlasHubApp/HubDiagnosticsPresentation.swift (HubCollectionStatus), HubController.swift (snapshot field, opt-in window read, sign-in refusal kept), ServiceDetailsWindowController.swift (rows); TeslatlasHubAppTests/HubDiagnosticsPresentationTests.swift (CollectionStatusTests). Commits c7707c2, 71a7bfd.
verification: `scripts/test-macos-appkit-focused.sh CollectionStatusTests` under run-job --timeout 2400, heavy-build lock slot hub, nice 12, at hub@71a7bfd on G's Mac: PASS, exit 0 (log /Volumes/4TB/dev/jobs/hub-M04-T03-verify-192218/log.txt).
verification: Before that, app sources typechecked clean with swiftc -typecheck, and so did the new test file against an emitted module. Details: /Users/owner/dev/source/teslatlas-service/hub/.plan/work/M04-T03/evidence.md
risks: The run passed but did not show its executed-test count, and testing took about a second. The class name matches the selector exactly. For proof, the coordinator's run can set TESLATLAS_HUB_SNAPSHOT_RESULT_BUNDLE.
risks: The status lines are English only (key count fixed), and they live in Service details and diagnostics, not on the dashboard, whose layout and snapshot tests I did not touch. No Collection screen exists yet.
risks: Fleet is shown as parked with no action, but onboarding still offers Fleet first and its setup still runs `setup-fleet` (noted in M02-T08's RESULT; not this block's files).
questions_for_g: none
### Findings
- Own login, credential state and open window with expiry: testOwnLoginValidCredentialAndOpenWindowShowTheirExpiry, testPendingAndClosingWindowsShowTheirTimes, testClosedWindowShowsItsReasonInPlainWords, testStatusShowsLoginCredentialAndOpenWindowFromTheRunningService (controller through to Service details).
- Re-login needed and refused: testReloginNeededFromTheWindowCloseAndFromTheService, testOwnerAPIRefusedIsItsOwnState, testAStoredLoginThatIsNotTheHubsOwnIsRefused, testExposureSuspectedAndOtherStoreStates.
- Service not running, sign_in_unavailable, Fleet parked: testServiceNotRunningIsShownAndNotAsked, testStatusShowsServiceNotRunningWithoutAskingTheWindow, testSignInUnavailableIsShownAndOtherRefusalsAreNotKept, testSignInUnavailableStaysOnStatusUntilTheNextSignIn, testFleetIsParkedWithNoAction.
- Defensive reads and unchanged commands: testMissingOrRenamedFieldsAreNotGuessed, testAControllerThatDoesNotObserveTheWindowKeepsItsCommands.
- No window activation: no test creates, activates or orders front a window; all of them use values and command doubles.
- Design and precedence notes: /Users/owner/dev/source/teslatlas-service/hub/.plan/work/M04-T03/notes.md
