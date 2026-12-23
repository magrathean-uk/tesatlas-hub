## RESULT REV-M02-T14
status: done
summary: verdict: changes-required
  reviewed: 3a406de
  Three blocking findings and one non-blocking test gap.
  Findings returned inline: read-only sandbox prevented writing findings.md or progress.md.
changes: none
verification: PASS - frozen git diff/show inspection and git diff --check 7c80898...3a406de; no builds or suites run
risks: Runtime behaviour unverified; no new attribution markers or grant persistence paths found in the reviewed changes
questions_for_g: none
### Findings

Paths are relative to hub/.

1. BLOCKING - Invalid reports advance onboarding.
   macos/TeslatlasHubApp/TeslatlasHubApp/HubController.swift:4262
   Nil parsing results and missing or wrongly typed vehicleDiscovery fall through to success. Empty output, truncated JSON, [], {}, and {"vehicleDiscovery":null} therefore reach setupFinished's state.advance() at OnboardingWindowController.swift:1739.
   The service always supplies vehicleDiscovery (src/application/main/dispatch.rs:652), so preserving incomplete fakes creates a fail-open path.
   Required fix: require a valid report with the expected status, signIn, discovery state and configured count before reporting success. Update fakes and test malformed, truncated, non-object and incomplete output through configureTeslaAccount.

2. BLOCKING - Cancelling a new sign-in leaves the previous grant reusable.
   macos/TeslatlasHubApp/TeslatlasHubApp/HubController.swift:4189
   Clearing happens only when the new grant reaches performOwnerSignIn. beginLegacySignIn at line 4147 leaves the previous retry intact; cancelling the Tesla page merely settles its operation. After failed discovery A, starting and cancelling sign-in B still permits retrying A.
   Required fix: invalidate the previous grant when a new sign-in is admitted, before preflight or authentication, and ensure cancelled generations cannot restore it. Add a regression covering this sequence.

3. BLOCKING - Busy onboarding can skip grant expiry permanently.
   macos/TeslatlasHubApp/TeslatlasHubApp/OnboardingWindowController.swift:1720
   The one-shot timer clears its reference, then short-circuits on busy before calling canRetryOwnerDiscovery, which performs deletion. For example, leave failed discovery for migration and remain busy across the deadline: the timer disappears and migration does not read that getter, leaving the grant retained beyond ten minutes.
   Required fix: clear expired controller state independently of UI activity, suppressing only the UI update while busy. Prevent late callbacks from restoring expired state. Test expiry without reading canRetryOwnerDiscovery first.

4. NON-BLOCKING - Test names overstate behavioural coverage.
   macos/TeslatlasHubApp/TeslatlasHubAppTests/HubControllerTests.swift:2522
   “AdvancesWithTheCarCount” checks controller completion and count, without creating onboarding or asserting advancement. At line 2602, expiry is triggered by reading the getter and cancellation is represented by calling discard directly, so timer and user-action wiring remain untested.
   Required fix: exercise onboarding advancement and failed/unknown refusal, actual cancel/window-close paths, and expiry while busy. Add held-runner coverage for duplicate retry and timeout settlement.
