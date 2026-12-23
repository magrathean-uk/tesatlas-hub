## RESULT PREP-M02-T14
status: done
summary: Service keys confirmed at this commit. The app ignores them: `HubController.swift:4130-4140` drops the `setup` output. It also always passes `--all-vehicles` (`HubController.swift:4192-4199`) and defaults the provider to Fleet (`OnboardingWindowController.swift:97`, `:774-790`). Verify line below is a proposal; I did not run it.
changes: none (notes in .plan/work/PREP-M02-T14/)
verification: none run (read-only survey; rg and sed only)
risks: 1) The service gives no car list or ID for a failed discovery, so the app cannot show one. 2) `HubAccountSignIn` is single-use (`HubController.swift:1995-2002`), so resume needs the grant kept in memory. 3) `HubLocalizationTests.swift:20` hard-codes 721 English keys and must be bumped.
questions_for_g: Is "failed car list" the `discoveryMessage` text plus a retry, or a real list of cars? The service names no cars (docs/operations/collection-windows.md:140-153), so a real list needs a service change.

### Findings
Task block, ready to paste:

### M02-T14 Mac app follows the owner sign-in report (DEC-085, DEC-088)
- The app parses the `setup` report keys `status`, `signIn`, `vehicleDiscovery`, `vehiclesConfigured`, `discoveryCode` and `discoveryMessage`; a report with `vehicleDiscovery` "failed" is not shown as success and onboarding does not advance.
- On a failed discovery the app shows the service's `discoveryMessage` and a retry that re-sends the same grant (code, verifier, redirect) with no new Tesla page, valid for 10 minutes. After that, or after an app restart, it asks for a new sign-in.
- A "configured" report advances onboarding and shows `vehiclesConfigured`.
- Onboarding offers Legacy sign-in first and as the default. Fleet is not the default and carries no "recommended" wording. The Fleet path stays reachable and unchanged.
- Every new user-facing line is a `HubL10n` key present in all 56 `*.lproj/Localizable.strings` files, with non-empty values.
- No token, code, VIN or car name appears in logs or UI.
- verify: `scripts/test-macos-appkit-focused.sh HubControllerTests/testOwnerSignInChecksTheWindowThenHandsOnlyTheCodeExchangeToSetup HubControllerTests/testOwnerSignInMapsTheServiceRefusals HubLocalizationTests/testEveryBundledLanguageContainsTheCompleteGUIAndPluralTables OnboardingWindowControllerOwnerTests/testOAuthCompletionUsesItsOwnerAndIgnoresCancelledGeneration`
- files: `macos/TeslatlasHubApp/TeslatlasHubApp/HubController.swift`, `macos/TeslatlasHubApp/TeslatlasHubApp/OnboardingWindowController.swift`, `macos/TeslatlasHubApp/TeslatlasHubApp/Resources/*.lproj/Localizable.strings`, `macos/TeslatlasHubApp/TeslatlasHubAppTests/HubControllerTests.swift`, `macos/TeslatlasHubApp/TeslatlasHubAppTests/HubLocalizationTests.swift`, `macos/TeslatlasHubApp/TeslatlasHubAppTests/OnboardingWindowControllerOwnerTests.swift`, `provenance-manifest.json`

Fit: split into two writers. T14a is the report parsing, failed state and in-memory resume in `HubController.swift`. T14b is the provider order, wording and strings in `OnboardingWindowController.swift`. One writer in 90 minutes is tight, mainly because of strings across 56 locales plus the key-count bump. Sequence T14b after T14a, since both touch the same strings table.

Confirmed service keys (`src/application/main/dispatch.rs:640-665`; docs/operations/collection-windows.md:131-153; tests `src/application/main/credential_sign_in_exchange_tests.rs:76,270-281`):
- `status` is always "signed_in".
- `slot` is "owner_api".
- `origin` is "hub_login".
- `signIn` is a string, "exchanged" or "resumed".
- `aftercare` is a string; the tests show "complete" and the code says "pending" is also possible.
- `vehicleDiscovery` is a string, "configured" or "failed".
- `vehiclesConfigured` is an integer, only when configured.
- `discoveryCode` is a string, only when failed. Documented codes: `discovery_vehicle_not_listed`, `discovery_selection_required`, `discovery_answer_invalid`, `discovery_refused`, `window_closed`. The test also shows `discovery_selection_invalid`, and `provider_parked` and `discovery_settings_invalid` appear in the docs.
- `discoveryMessage` is a non-empty English owner text, only when failed.

App facts:
- Sign-in flow: `OnboardingWindowController.swift:1585-1668` (`startLegacySignIn`, `openTeslaLogin`, `setupFinished`).
- The controller side is `HubController.swift:1995-2030` (`HubAccountSignIn.configure`), `:4045-4150` (`performOwnerSignIn`) and `:4172-4200` (`setupInvocation`).
- The setup command has a 5-minute timeout (`HubController.swift:1169`).
- The only existing JSON parsing of status is `window status` (`HubController.swift:4156-4180`); there is no setup-report parser.
- `setupFinished` takes `Result<Void, Error>`, so there is nowhere to carry a report today.
- Provider screen: Fleet is the first choice, and `OnboardingWindowController.swift:631-632` says "Fleet Telemetry is recommended".

Existing tests:
- `HubControllerTests.swift:2353-2488` has five `testOwnerSignIn*` tests covering window check, refusal, recovery, unavailable and refusal mapping. Class is `HubControllerTests`.
- `OnboardingWindowControllerOwnerTests.swift:216` (`testOAuthCompletionUsesItsOwnerAndIgnoresCancelledGeneration`) covers the grant handoff.
- `OnboardingWindowControllerEntryTests.swift:502-513` and `HubControllerPairMatrix.swift:90-92,194` use `beginLegacySignIn`.

Localisation check: `HubLocalizationTests/testEveryBundledLanguageContainsTheCompleteGUIAndPluralTables` (`HubLocalizationTests.swift:8-39`) asserts 56 languages, identical key sets to `en.lproj`, and non-empty values. Line 20 hard-codes 721 English keys, so adding N keys means changing it to 721+N. New keys go in all 56 files (57 entries in `Resources` including `AppIcon.icns`).

Service gaps the app would need:
- No car list or per-car IDs in the report, by design. A user cannot choose a car in the app, and the app always sends `--all-vehicles`. This is what the question for G is about.
- No machine-readable "resumable" flag or expiry key. The app must track the 10 minutes itself, which is approximate because the service starts the window at its own store time.
- `discoveryMessage` is English only. The app needs its own localised line per `discoveryCode`, and only the five documented codes (plus `discovery_selection_invalid`) are known.

Not determined: whether the service enforces the 10 minutes from sign-in storage or from the first request. `src/auth/credential_sign_in/exchange.rs` would settle it; I only confirmed `Resumed` there (line 73) and the 10-minute wording in the docs. The verify command is unrun: it needs Apple silicon and the managed heavy-build lock.
