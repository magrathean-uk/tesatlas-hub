## RESULT REV2-CX-M02-T21
status: done
summary:
verdict: changes-required
reviewed: a1591d7
The four earlier findings are closed in their original scope. Three blocking gaps remain in the new service work.
Findings returned here because the read-only sandbox prevents writing findings.md or progress.md.
changes: none
verification: PASS frozen HEAD and clean tree; static inspection of both requested diffs, implementation and regression tests; git diff --check reports a trailing blank line only; no builds or tests run
risks: Ordinary setup cannot enable collection or survive a restart; catalogue loss can masquerade as first use; the required binary transition remains untested
questions_for_g: none
### Findings

All paths below are relative to the Hub repository.

1. **Blocking: successful owner sign-in leaves the ordinary installation unable to collect or restart.**
   `macos/TeslatlasHubApp/TeslatlasHubApp/HubController.swift:4443` starts the service with the default zero cadence. Successful setup at `HubController.swift:4613` refreshes status without changing that configuration. The collector retains its zero-cadence configuration and refuses `collector_not_ready` at `src/application/main/macos_service.rs:704`.
   The wizard can show “Teslatlas Hub is ready”, but its “Start Hub” action at `macos/TeslatlasHubApp/TeslatlasHubApp/OnboardingWindowController.swift:2036` merely completes onboarding. Neither it nor the completion handler enables collection. After a stop or reboot, production Serve rejects the stored login/car with the collector disabled at `src/platform/macos_launch_agent.rs:61`.
   **Smallest fix:** make the fresh-install completion persist the supported collection cadence and restart or reload the service before reporting completion. Keep collection subject to the existing open-window gate and preserve installed-Hub behaviour. Documentation requiring a manual file edit does not complete this route.
   **Regression:** drive fresh setup through successful sign-in and the final Start Hub action without editing configuration or importing history; observe a collector lease and collection through a Tesla double inside the window, then stop/start successfully and verify no collection outside a window.

2. **Blocking: losing the catalogue can turn an already configured Hub into an apparently fresh idle Hub.**
   `src/platform/macos_launch_agent.rs:88` treats missing `hub.sqlite` as proof of never having been configured. With an existing database, it instead requires a readable catalogue containing no configured cars, published vehicles or Owner/Fleet credential pairs. Configuration must also have zero cadence, no Fleet receiver, no current-source producer and a loopback bind.
   There is no independent record of prior configuration. After this implementation's successful sign-in, cadence remains zero: stop the service and delete only `hub.sqlite`, leaving configuration, secrets, cursor key and packs. Preflight now reports ready/idle. Serve recreates an empty catalogue at `src/application/main/dispatch.rs:1129`, then admits it as idle. A positive configured cadence prevents this particular misclassification.
   Ordinary unreadable or corrupt databases are refused. However, Serve initialises before admission, so truncating the catalogue to an empty SQLite file can also recreate fresh state. The corruption regression covers arbitrary invalid bytes, not this case.
   **Smallest fix:** retain durable evidence of prior initialisation/configuration outside the catalogue and validate it before creating or initialising `hub.sqlite`; missing or empty prior storage must be refused clearly.
   **Regression:** configure a Hub with collection off, stop it, then separately remove or truncate only its catalogue. Require startup refusal without silently replacing its identity or reporting idle.

3. **Blocking: the new tests do not exercise the required binary transition or prove collection begins.**
   `tests/idle_start.rs:347` genuinely launches the production binary on a fresh folder and covers idle startup, operator-channel responses, loopback health, closed-window setup refusal and idle restart. It never opens a window or performs successful setup. Its helper at `tests/idle_start.rs:330` publishes imported history and writes a positive cadence while the service is stopped.
   The substitute at `src/application/main/service_cli_tests.rs:164` seeds credentials, imports a car and rewrites configuration directly. At `service_cli_tests.rs:219` it asserts only that `ServiceCollectorSlot::start` accepted spawning a task, then stops it. The process-wide egress gate remains closed throughout, so the worker cannot pass its real open-window entry guard. No lease, completed collector initialisation or collected observation is asserted.
   Avoiding the owner's login Keychain and SNTP is sound: production uses a host-scoped consumption anchor and `time.apple.com`. That explains the isolation requirement, but does not satisfy DEC-115's required binary journey or detect finding 1.
   **Smallest fix/test:** provide isolated test dependencies for the executable's authority and Tesla interactions, then drive window opening, actual setup/discovery and ordinary activation through its control path. Assert completed collection and successful restart without an import or direct configuration writes.

Earlier findings, assessed by static inspection:

| Prior finding | Result | Would its regression fail on reverting the repair? |
|---|---|---|
| 1. Fresh startup rejected | **Closed for idle admission.** Both preflight and Serve now admit genuinely empty state. Finding 1 above concerns the subsequent journey. | Yes: the real-binary idle-start test exercises both gates. |
| 2. Cleanup could target an existing installation | **Closed for the reported cases.** The route distinguishes inspection failure, checks loaded state, and records its attempt before Start. | Yes for reverting the controller guards: `testOwnerSignInNeverStartsOrRemovesAHubItDidNotInstall`. The production filesystem classifier itself is not exercised by that fake-based test. |
| 3. Failed withdrawal defeated retry | **Closed.** The receipt retains `withdrawing`, reports removal failure, and the next press finishes removal before starting afresh. | Yes: `testFreshMacFailedRemovalIsReportedAndFinishedByTheNextPress` leaves the plist present after bootout and checks subsequent presses. |
| 4. Readiness deadline not enforced | **Closed.** Dispatch and completion check the deadline; the embedded runner caps command timeout by the remaining budget. | Yes for reverting the controller deadline logic: `testFreshMacReadinessDeadlineBoundsEveryStatusCommand`. The embedded runner's timeout forwarding was inspected statically. |

For intact never-configured state, no Tesla egress path was found: the collector cannot start, neither credential slot exists, Fleet/current-source ingestion is disabled, and setup requires an Open window. HTTP remains loopback; operator commands use the local Unix socket. Default pairing refusal and the existing import-profile refusal remain unchanged.

DEC-070 rule 1: no suspicious copied/adapted code or foreign attribution marker found in the reviewed changes. No TeslaMate source was opened.
