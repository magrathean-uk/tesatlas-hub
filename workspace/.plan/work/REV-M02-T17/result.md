## RESULT REV-M02-T17
status: done
summary: verdict: changes-required
  reviewed: b4614bc
  Three blocking findings. Review completed; sandbox prevents saving findings.md and progress.md, so findings follow inline.
changes: none
verification: PASS git diff --check 481f912...b4614bc; strict name-policy, provenance and own-code scripts; plutil lint on all 56 locale tables. No builds or suites.
risks: Static review only; coordinator’s AppKit results were not rerun.
questions_for_g: none

### Findings

1. Blocking - resumed unconfirmed setup retains the grant.
   macos/TeslatlasHubApp/TeslatlasHubApp/HubController.swift:4291 does not clear ownerDiscoveryRetry. retryOwnerDiscovery at :4396 passes the held grant without clearing it, so the retry button remains after an unconfirmed outcome. This contradicts T17’s explicit “no grant is held” requirement.
   Required fix: supersede the held retry in the unconfirmed branch; extend the resumed-onboarding test at macos/TeslatlasHubApp/TeslatlasHubAppTests/HubControllerTests.swift:2604 to assert no grant, deadline or retry button remains.
   Impact: normally another click resumes discovery without exchanging the code again (src/auth/credential_sign_in/exchange.rs:192). A non-resumable used code is refused locally at :145. After a service restart both caches are lost, so the old code can reach Tesla again; a refusal returns before any credential write (:301, :319).

2. Blocking - a wrapped command timeout bypasses the unconfirmed handling.
   macos/TeslatlasHubApp/TeslatlasHubApp/HubController.swift:4469 recognises only a bare commandTimedOut. The executor can return commandNotQuiescent(commandTimedOut, ...) at :1095, whose description hides the inner timeout (:503). It therefore reaches the generic failure branch at :4302, without the new line or status refresh.
   Required fix: classify the underlying error using the existing quiescence helpers, preserve child tracking, and route wrapped setup timeouts through the unconfirmed handling. Cover this executor outcome in a focused test.

3. Blocking - the documentation overstates the timing guarantees.
   docs/operations/collection-windows.md:166 promises lapse from 40 seconds and handback by 55 seconds “at the latest”. These are thresholds checked by Supervisor.step (src/collection/window/supervisor.rs:155). The thread then waits afresh between passes (src/runtime/operator/authority.rs:489); next_wakeup_seconds does not schedule either closing threshold (src/collection/window/controller.rs:215).
   For an early close with a stalled write, a second close/kick at +2 seconds can shift subsequent passes to +42 and +57 seconds.
   Required fix: describe cancellation and forced handback on the first supervisor pass at or after the respective thresholds, allowing for polling and successful handback I/O. No service redesign is required.

Other checks:
- Stored-pair connection confirmed: src/auth/credential_sign_in/status.rs:121 reads the owner row; :90 sets present. src/application/main/dispatch.rs:141 emits legacyCredentials. The app refreshes at HubController.swift:3274 and maps that presence to “Connected” at :6206 and .connected at :6235.
- Genuine success, failed discovery and known service refusals retain their existing paths. Onboarding advances only on success (OnboardingWindowController.swift:1743). The new log fields contain neither code nor verifier.
- Sampled ar, he, hi, ta, ru, ja, th and zh-Hans at Resources/<locale>.lproj/Localizable.strings:858. Each preserves uncertainty, possible storage and checking status before another sign-in; syntax and escapes passed.
- The remaining docs claims are supported: permits are cancelled before handback, an already admitted local write can finish, the pair replacement is transactional, and service reply construction waits for the write (gate.rs:305; credential_pairs.rs:798; dispatch.rs:612).
- No copied/adapted-code indication or new attribution marker found in the diff; own-code scan reported zero unallowed markers.
