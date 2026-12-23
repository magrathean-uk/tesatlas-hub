## RESULT CHK-M02-T17
status: done
summary: The verify passed on b4614bc: 371 tests run, 371 passed, 0 failed, 0 skipped. All five new tests passed by name. No review result existed, so I judged the block's two acceptance lines and the status-refresh point. All three are met.
check: pass
checked: b4614bceeee176538e193b8adcf7c27df3f7c44b
verify counts: passed 371, failed 0, ignored 0. No open findings. Full evidence is in `.plan/work/CHK-M02-T17/evidence.md`.
changes: none
verification:
- Worktree HEAD is b4614bc and clean: pass.
- `hostload.sh run --strict --wait 3600 --label CHK-M02-T17 -- nice -n 12 scripts/test-macos-appkit-focused.sh HubControllerTests OnboardingWindowControllerTests HubLocalizationTests`, under `run-job --timeout 3600`, exit 0: pass. The heavy slot was busy behind M06-T08, so it waited and then ran. Counts read from `result.xcresult` in the job folder.
risks:
1. On a resumed retry, a grant held from the earlier discovery failure stays held after an unconfirmed outcome (author's risk 2, existing behaviour). No test asserts grant state on that path. The "no grant held" test covers only a fresh sign-in.
2. The 55 non-English lines are the author's own translations. The localisation test proves each is present and not a copy of English, not that it is correct.
3. The Swift fallback text (`HubController.swift:2122`) differs slightly from the English strings value. It is only used if the key is missing.
questions_for_g: none
### Findings
- Acceptance line 1, both outcomes show the new line and refresh status: closed. `HubControllerTests.testOwnerSignInThatGetsNoAnswerIsUnconfirmedRefreshesStatusAndHoldsNoGrant` (`macos/TeslatlasHubApp/TeslatlasHubAppTests/HubControllerTests.swift:2496`). It drives `control_channel_failed` and `commandTimedOut`, and asserts the line text and one status read each. The code is `HubController.swift:4291-4301` and `:4470-4474`.
- Acceptance line 1 (no advance, line shown in onboarding): closed. `testOnboardingShowsTheUnconfirmedLineAndDoesNotAdvance` (`HubControllerTests.swift:2604`) asserts the line is shown, the route stays `.legacy`, and status is re-read.
- Acceptance line 2, a later status with a stored pair shows connected: closed. `testOwnerSignInUnconfirmedRefreshReadsAStoredPairAsConnected` (`:2549`) and the second half of the first test (`:2496`).
- Acceptance line 2, no grant held and nothing of the code or verifier logged: closed for a fresh sign-in. The first test (`:2496`) asserts `canRetryOwnerDiscovery` false, no retry deadline, and neither secret in `HubAppLog.shared.recentText()`. The resumed path is risk 1.
- Extra point, a status reporting a stored own pair shows the account as connected, so an owner is not left believing nothing is stored: closed.
  - By test: `testOwnerSignInUnconfirmedRefreshReadsAStoredPairAsConnected` (`HubControllerTests.swift:2549`) asserts `accountState == .connected` inside the completion, so the refresh ran before the line was shown.
  - By code: `HubController.swift:6199` and `:6235` map a present stored pair to `.connected`. The refresh at `:4300` runs before the completion.
- New guard, `afterSetup` in `signInError`: has negative tests. `testOnlyASetupWithNoAnswerIsUnconfirmedAndOtherFailuresAreUnchanged` (`:2570`) covers `afterSetup: false`, other command failures, a `window_closed` line, and a lost window check (no setup sent, no status read).
- Localisation: closed. `HubLocalizationTests.testTheUnconfirmedSignInLineIsTranslatedInEveryLocale` covers 56 locales, with the en variants following English, and the English key count is 731.
