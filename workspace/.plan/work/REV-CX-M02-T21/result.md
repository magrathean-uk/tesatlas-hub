## RESULT REV-CX-M02-T21
status: done
summary:
verdict: changes-required
reviewed: 0c8ac1b
Independent Codex review of the Opus claude-4 change; no prior review had been completed.
Findings returned below because the sandbox prevents writing findings.md or progress.md.
changes: none
verification: PASS frozen HEAD and clean tree; PASS git diff --check 32a354d...0c8ac1b; static inspection only, no builds or tests
risks: Fresh startup cannot succeed; cleanup can affect an existing service; failed cleanup can defeat retry
questions_for_g: none
### Findings

All code paths below are relative to the Hub repository.

1. **Blocking: the real Start refuses a fresh installation.** `macos/TeslatlasHubApp/TeslatlasHubApp/HubController.swift:4301`.
   The new route invokes ordinary Start. Its preflight at `HubController.swift:3168` runs `preflight`, which opens an existing database and requires a configured vehicle and credentials (`src/application/main/dispatch.rs:1011`). `ensureConfig()` creates directories and configuration, not that database or account. Start therefore fails before bootstrap, removes its newly written plist and repeats the same failure on every press.
   Skipping that preflight alone is insufficient: production `serve` also rejects the default disabled collector (`src/platform/macos_launch_agent.rs:60`), then requires configured vehicles and credentials.
   Required fix: provide a supported unconfigured, idle startup path through both preflight and production Serve admission, keeping collection fenced by the window. Add coverage of those real admission rules without real launchd or network. The current fake service returns success without exercising either gate. The installation instructions currently promise behaviour the real binary cannot deliver.

2. **Blocking: “not installed” does not prove cleanup ownership.** `macos/TeslatlasHubApp/TeslatlasHubApp/HubController.swift:4259` and `:4303`.
   The condition is `!(serviceInstalledOverride ?? launchAgent?.isInstalled ?? false)`, after excluding preview, development and real-writer test hosts. Production `isInstalled` returns false both for absence and inspection errors (`HubLaunchAgent.swift:153`).
   For example, an already loaded Hub with an unreadable plist is classified as absent. `ensureInstalled` fails, yet this route unconditionally calls `service remove`; removal bootouts the loaded job before validating or unlinking its plist (`HubController.swift:2682`). This violates the requirement that cleanup never target a previously installed Hub.
   Required fix: distinguish confirmed absence from inspection failure, check for an existing loaded job, and authorise withdrawal only from a receipt proving this attempt created the installation. A healthy slow or busy Hub with a readable, valid plist is **not** misclassified merely because it responds slowly.

3. **Blocking: a failed withdrawal can make the next press unrecoverable.** `macos/TeslatlasHubApp/TeslatlasHubApp/HubController.swift:4376`.
   A removal failure is logged but discarded. If bootout succeeds and the subsequent enable or unlink fails, the plist remains while Hub is stopped. The next press sees “installed”, skips Start and reports “Hub is not running. Start Hub, open a collection window, then sign in.” Connect Tesla cannot repair that partial installation.
   Required fix: retain ownership of unfinished withdrawal, report its failure and let the next press complete cleanup or resume startup for that attempt. Add a regression with installation state changing on Start and a failing Remove. The existing retry test at `HubControllerTests.swift:2468` keeps `agent.installed = false` throughout, masking this case.
   Ordinary `service remove` touches the LaunchAgent and loaded job only; it does not delete configuration, stores, credentials or data.

4. **Non-blocking: the nominal 60-second readiness deadline is not enforced around each command.** `macos/TeslatlasHubApp/TeslatlasHubApp/HubController.swift:4342`.
   The deadline is checked only after a retryable failure. A poll can start after expiry, run for its separate 30-second command timeout, or return an accepted answer after expiry.
   Required fix: check the deadline before dispatch and completion, and bound each status command by the remaining readiness budget. Cover this with the injected clock and scheduler.

The wait retries only error text containing `service_not_running` or `control_channel_failed`, at 0.5-second intervals, with a nominal 60-second deadline and 121-attempt ceiling. Another error ends the wait immediately: busy shows the existing busy line; a command timeout shows “Hub command timed out.” The service remains installed and may still be running while the page reports failure. Repeated retryable errors produce “Hub did not become ready before the startup deadline.” and trigger removal, including while the service is still starting.

For a valid installed Hub, development run and preview run, the existing route remains unchanged. The extracted window-result mapping preserves its previous behaviour, including the separate check before account setup. The new pre-authentication path sends no setup or import request.

The added controller and onboarding regressions use fake service/command runners and scratch homes; their paths do not open Tesla authentication or take focus. Their behavioural assertions would fail if the production fix were reverted. The localisation check alone would still pass because it checks existing strings.

DEC-070 rule 1: no suspicious copied/adapted code or new attribution marker found in the reviewed diff. No TeslaMate source was opened.
