# Brief REV-CX-M09-T12 - the one review of the Mac app's Fleet set-up screens

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub`, frozen commit `beb8144b` (branch `task/M09-T12-fleet-app`, cut from the Fleet line at c3a93d47). Review `git diff c3a93d47..beb8144b` (one commit, 13 files of the Mac app and its tests, about 2,400 lines added). Read with `git show`, `git diff` and `git grep`; do not check out or switch branches. A Claude model (Opus) wrote it.
- What it is. The Mac app's set-up for the paid Fleet route replaces a token-paste form with the steps of the service's contract: prerequisites, the application's details, save the public key, register, sign in with Tesla (begin, a `state` check, redeem with its binding), find the car, a consent page with the polling cadence, the price and the monthly cap, then activation. Until the owner consents nothing is polled: the Hub is set to Fleet with `interval_seconds = 0`.
- The contract the app is written against: `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T19a/interface.md` (section 10 is the order of a first set-up, section 11 is how each input is encoded and every refusal code). The design: task T-B5 and sections B.2 to B.4 of `/Users/owner/dev/source/teslatlas-service/.plan/work/PLAN-TOKEN-ONBOARDING/design.md`. The acceptance: the block "### M09-T12" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M09-takeover-onboarding.md`. The writer's task note with its rules: `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T12/start.md`; what the writer says the service lacks: `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T12/needs-from-service.md`.
- Reported executing results at beb8144b: 228 AppKit tests passed, none failed (FleetSignInFlowTests 12, FleetOnboardingRecoveryTests 5, OnboardingWindowControllerTests 161, HubDiagnosticsPresentationTests 8, HubLocalizationTests 12, SourceTakeoverFlowTests 29, one HubControllerTests case); the repository gates pass.

## Task
Correctness only, no style. This is the one review of this change: list every defect class now.
1. The client secret. Does it reach the command line only on standard input, and is it never written to disk, a preference, a log, a diagnostics report, the pasteboard, a process argument or the environment? Is the field cleared when each call starts and when its step ends, on every path including errors, cancel, back, window close and quit? Name every place a copy of it can outlive its step.
2. The sign-in window. Is the navigation that ends the sign-in matched exactly against the owner's registered redirect URI (scheme, host, port and path; no prefix or look-alike match), is `state` checked before the redeem, and can a redirect with a wrong or missing `state`, a second redirect, or a redirect that arrives after cancel or after a newer sign-in began reach the redeem? Does the code or the redirect address reach a log or a report? Is the owner sign-in's own callback (`tesla://auth/callback`) unchanged?
3. Nothing before consent. Can any path (a quit and a return in each of the three waiting states, an error, going back, a Hub whose configuration is already Fleet) start polling, make a request that Tesla bills, or activate without the consent page having been accepted? Do the cadence, the price and the cap the consent page states agree with the service's constants in the Rust source at this commit?
4. The three waiting states (`awaiting_sign_in`, `awaiting_vehicles`, `awaiting_activation`): does the app continue each at the right step after a quit, and what does it do with a state or a refusal code it does not know? Is the service's own message shown as plain text?
5. The switch that hides Fleet (`HubFleetOnboarding.offeredByDefault = false`): with it off, is any Fleet screen or Fleet command of the app reachable in the shipped app? Is the old token method `configureFleetAccount` (kept in `HubController.swift` for tests) reachable from any production path?
6. Fences. The commit was not to touch the code in `HubController.swift` that starts the service or runs its preflight, nor `AppDelegate.swift`, `main.swift`, `HubRenameMigration.swift` or any Rust file. Did it? Does the flow anywhere send a vehicle command or add a Keychain call?
7. Tests. Can the new tests fail for the faults they are named for (a `state` mismatch, a secret that outlives its step, polling before consent, an unknown refusal code)? Do any of them steal focus, use the general pasteboard, play a sound or show a real alert?

Blocking means: the secret leaves the allowed path or is kept; a sign-in can complete on a redirect that is not exactly the registered one or lacks the bound `state`; anything is polled, billed or activated before consent; Fleet is reachable with the switch off; a fence is broken. Anything else is a note, five at most, each with path:line.

Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M09-T12/findings.md`.

## Constraints
- Read-only except that folder. No builds, tests, git writes or network. No Keychain access of any kind (never run `security`).

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: beb8144b`.
