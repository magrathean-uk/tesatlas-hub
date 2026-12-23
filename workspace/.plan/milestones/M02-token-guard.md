---
id: M02
name: token-guard
weight: 12
status: active
---
# M02 token-guard
> **Historical milestone.** The status columns are out of date. The last check of what was finished is the [open list](../work/PLAN-AUDIT/open.md): its section 3 names tasks that are merged but still read "todo" or "unmerged" here. The [reconciliation of 15 December](../release-reconciliation-20261215.md#programme-decisions-and-earlier-schedules) decides what is kept and what is held, and the [plan](../master-plan.md) sets the work. Raw logs were not kept. Some cited receipts, designs and reviews are private. Where a cited file is missing, the commit, the counts and the task's `result.md` are the record. A new check cites a short committed receipt with its command, commit and counts, not a log.

G's rule (round 2, answer 4): the Hub uses only its own separate Tesla login; TeslaMate's token stays disabled for the whole plan; live collection happens only in short windows G approves in advance, each enforced in code with a written rollback; outside a window the Hub imports read-only from TeslaMate's database. No window opens before this milestone's guard is implemented, tested and independently reviewed.

## Goal
No code path can import, store, load, use or refresh TeslaMate's token, and no check or confirmation can enable one; a fresh Hub uses its own login with collection off; collection windows have a hard expiry, stop automatically, never extend silently and survive restart correctly; one refresh fence covers Legacy and Fleet; docs state one rule and a written rollback.

## Definition of Done
- [x] No path imports, stores, loads, uses or refreshes a source credential; import, config, CLI and runtime refuse it and no check or confirmation enables it (repo hub): `cargo test --locked --lib source_credential_disabled` (evidence: batch 2 on hub `main` 4ac9cc0; the one full library suite there passed 3272 with 0 failed, `.plan/work/M02-INT/logs/`; DEC-082)
- [x] A fresh configuration uses the Hub's own login and collection stays off until a window opens (repo hub): `cargo test --locked --lib own_login_default` (evidence: batch 2 on hub `main` 4ac9cc0; the one full library suite there passed 3272 with 0 failed, `.plan/work/M02-INT/logs/`; DEC-082)
- [x] A window opens only with a grant that carries a hard expiry within the code ceiling, stops collection automatically at expiry and never extends without a new grant (repo hub): `cargo test --locked --lib collection_window` (evidence: M02-T03 on hub `main` 6daf6cb; collection_window 21 passed and window_resume 24 passed at 68e806c, after the one review round and its six fixes)
- [x] Restart inside a window resumes only until the original expiry, restart after expiry stays stopped, and after a window the Hub returns to read-only import with a durable handback record; row-level catch-up is proven by M03-T04 (repo hub): `cargo test --locked --lib window_resume` (evidence: M02-T03 on hub `main` 6daf6cb; collection_window 21 passed and window_resume 24 passed at 68e806c, after the one review round and its six fixes)
- [x] One refresh fence covers Legacy and Fleet credentials, with no concurrent refresh across them (repo hub): `cargo test --locked --lib refresh_fence` (evidence: batch 2 on hub `main` 4ac9cc0; the one full library suite there passed 3272 with 0 failed, `.plan/work/M02-INT/logs/`; DEC-082)
- [x] A rejected or reused refresh token stops refreshing and surfaces a re-login state instead of retrying (repo hub): `cargo test --locked --lib refresh_reuse` (evidence: batch 2 on hub `main` 4ac9cc0; the one full library suite there passed 3272 with 0 failed, `.plan/work/M02-INT/logs/`; DEC-082)
- [x] The binary refuses removed inputs, source-key input, recovery and window verbs before reading any secret path and with no network connection (repo hub): `cargo test --locked --test cli_admission` (evidence: batch 3 on the stack and local hub `main` at 4faacea; M02-INT2 ran each suite once, umask 022: library 3306 passed with the 1 test-side failure fixed and re-run, binary 130, cli_admission 7, AppKit 730 run and 729 passed; `.plan/work/M02-INT2/logs/`)
- [x] The Hub Mac app never reads, carries or writes the source key, history import works without it and sign-in accepts only the code exchange (repo hub, night window): `scripts/test-macos-appkit.sh` (evidence: batch 3 on the stack and local hub `main` at 4faacea; M02-INT2 ran each suite once, umask 022: library 3306 passed with the 1 test-side failure fixed and re-run, binary 130, cli_admission 7, AppKit 730 run and 729 passed; `.plan/work/M02-INT2/logs/`)
- [x] Hub docs state one rule and no line says the Hub refreshes or takes over the source token (repo hub): `rg -n -i "refreshes it automatically|sole owner|Run only one|reuse the existing token" docs; test $? -eq 1` (evidence: hub b4c1e05, rg exit 1, 12 November 2026; .plan/work/M02-T05/result.md)
- [x] Review: the written window rollback (stop the Hub, revoke the Hub's own grant, confirm TeslaMate's positions advance) and restart procedure exist (`hub` `docs/operations/collection-windows.md`) (evidence: `docs/operations/collection-windows.md` on hub `main` since 48238ca, command names corrected by M02-T10)
- [x] Review: an other-family review at a frozen hub commit approves the guard, the windows and the fence before any window opens (`.plan/work/REV-M02-T02/result.md`) (evidence: one other-vendor review round each for the guard, the windows, the egress gate and the stack, `.plan/work/REV-M02-T02`, `REV-M02-T03`, `REV-M02-T09`, `REV-M01-T06`; 15 findings in all, each closed with a test; ruled under DEC-076 and DEC-082 without a second round; the fence had no separate review)
- [x] Review: G approved the first window in advance and the Hub's first managed refresh on its own grant inside it is recorded, TeslaMate's token row unchanged (redacted attestation `.plan/work/M02-T07/receipt.md`; raw evidence in `~/dev/machine/records/teslatlas/hub-evidence/M02-T07/`) (evidence: W1 seq 3 on 957a30c, TeslaMate token row unchanged, positions advancing; W2 seq 4 refresh HTTP 200 inside the window, closed `expired`, 15 Nov 2026)
- [ ] The reviewed Hub is installed and idle on the owner's Mac (M02-T18): `H="/Applications/Teslatlas Hub.app/Contents/Resources/teslatlas-hub"; "$H" source | grep -q 'tree/1c7aa560669e8ea6b19557b89897e79c333ea605$' && launchctl print gui/$(id -u)/com.teslatlas.hub | grep -q 'state = running' && test -s ~/dev/machine/records/teslatlas/hub-evidence/M02-T07/install/uninstall.md`

## Tasks
| id | title | owner | size | tags | status |
|---|---|---|---|---|---|
| M02-T01 | Write the token-guard and collection-window design sheet | sol | M | size:M, cross-cutting | done |
| M02-T02 | Disable source credentials and default to the Hub's own login | codex | L | size:L, cross-cutting, hard | done |
| M02-T03 | Implement code-enforced collection windows | codex | L | size:L, cross-cutting, hard | done |
| M02-T04 | Unify the Legacy and Fleet refresh fence | codex | M | size:M | done |
| M02-T09 | Gate every Tesla send through the window | codex | M | size:M, cross-cutting, hard | done |
| M02-T10 | Move operator commands behind the service's window authority | codex | L | size:L, cross-cutting, hard | done |
| M02-T08 | Remove the source key from the Mac app | codex | L | size:L, cross-cutting | done |
| M02-T05 | Reconcile the docs and write the window rollback | terra | S | size:S | done |
| M02-T06 | Review the guard, windows and fence | sol | M | size:M, hard | done |
| M02-T07 | Record the first G-approved window and managed refresh | terra | S | size:S, gate | done |
| M02-T11 | Add an explicit command that purges refused credentials | sol | M | size:M, hard | done |
| M02-T12 | Exchange the owner sign-in code in the service with the standard values | sol | M | size:M, risk:high | done |
| M02-T13 | Discover and configure the cars with the Hub's own login inside the window | sol | M | size:M, risk:high | done |
| M02-T14 | Mac app reads the owner sign-in report and resumes a failed car discovery | sol | M | size:M, risk:high | done |
| M02-T15 | Mac app offers the owner sign-in first, with its lines in every locale | terra | M | size:M | done |
| M02-T16 | Mac app names the owner sign-in consistently and keeps Fleet selected in its preview | terra | M | size:M | done |
| M02-T17 | Mac app says a sign-in is unconfirmed, not failed, when the Hub does not answer in time | terra | S | size:S | done |
| M02-T18 | Install the reviewed Hub on the owner's Mac, idle | sol | M | size:M, risk:high | done |
| M02-T19 | Initialise the window issuer, store its key in 1Password and trust it | sol | S | size:S, risk:high | done |
| M02-T20 | Re-lock the app build to the Go, Xcode and SDK installed on the owner's Mac | sol | S | size:S, risk:high | done |
| M02-T21 | Owner sign-in starts the Hub service itself on a fresh Mac | sol | M | size:M, risk:high, cross-cutting | done |
| M02-T22 | First-start screens: a clear idle state and the design faults G found | terra | M | size:M | done |
| M02-T23 | A missed network time probe no longer closes a collection window | sol | M | size:M | done |
| M02-T24 | The collector starts after the first sign-in without a service restart | sol | M | size:M | done |
| M02-T25 | Two failing tests on main diagnosed and fixed | terra | S | size:S | done |
| M02-T26 | Between windows the Hub app shows an idle state, not "Attention needed" | terra | M | size:M | done |
| M02-T27 | The idle state shows on the real installed Hub | terra | S | size:S, debug | done |

## Acceptance criteria
### M02-T01 Write the token-guard and collection-window design sheet
- Defines credential origins (own Legacy login, Fleet) and the refusal of source credentials at import, config, CLI and runtime, with no enabling path; the window grant (start, hard expiry, approver G, code ceiling on length), persisted window state, automatic stop, no silent extension, restart and post-window handback to read-only import; failure and re-login states; one collector at a time across the Mac and the guest.
- Reconciles `docs/architecture/security-model.md:19`, `docs/guides/collection-paths.md:37-42`, `src/auth/credentials.rs:3`, `src/runtime/config.rs:645` and the MASTER_PLAN refresh rows into one rule; proposes the code ceiling for G to confirm at the first window gate.
- Doubles as the clean-room interface sheet for T02 to T04; quotes no removed code.
- repo: workspace
- verify: `test -s .plan/work/M02-T01/design.md`
- files: `.plan/work/M02-T01/**`

### M02-T02 Disable source credentials and default to the Hub's own login
- Default configuration selects the Hub's own login with collection off; the importer never reads or stores source token columns; config keys, CLI verbs and runtime paths that could load a source-derived pair are removed or refuse with a clear error; tests `source_credential_disabled` and `own_login_default` cover default, import, config, CLI and runtime refusal.
- Written in a fenced lab mirror from the T01 sheet and its rulings (`.plan/work/M02-T01/design.md`, `rulings.md`) by a fresh writer; review in T06. Runs after M01-T07. Leaves refusal-only shims for the setup entry points `dispatch.rs` still calls until T10 (rulings R6).
- repo: hub
- verify: `cargo test --locked --lib source_credential_disabled && cargo test --locked --lib own_login_default`
- files: `src/auth/**` except `src/auth/legacy_auth/wire.rs`, `src/auth/legacy_auth/wire_tests.rs` and `src/auth/legacy_auth/attempt.rs`; `src/runtime/config.rs`, `src/runtime/config/**`, `src/runtime/diagnostics.rs`, `src/import/source_db/**`, `src/lib.rs`, `src/application/main.rs`, `src/application/main/control.rs`, `src/application/main/source_check.rs`, `src/application/main/migration.rs`, `src/application/main/tests.rs`, `src/application/main/n1_cli_report_tests.rs`, `src/platform/macos_launch_agent.rs`, `src/collection/collector/fleet_setup.rs`

### M02-T03 Implement code-enforced collection windows
- A window opens only with a signed grant for this host from the single issuer on the Mac (design.md 2.1 to 2.10, rulings R1 to R4); the service stops collection at expiry even if the operator is away; extension needs a new grant; state persists across restart; tests `collection_window` and `window_resume`.
- Starts after M01-T06 (DEC-071), in a hub worktree on files disjoint from T02; merges `main` back after M01-T07. Config and CLI wiring stay in T10. Operator commands, `dispatch.rs` and the service supervisor belong to T10.
- repo: hub
- verify: `cargo test --locked --lib collection_window && cargo test --locked --lib window_resume`
- files: `src/collection/mod.rs`, `src/collection/window.rs`, `src/collection/window/**`

### M02-T04 Unify the Legacy and Fleet refresh fence
- One fence (lease plus process lock) serialises every refresh, whichever origin; a rejected or reused token stops refreshing and raises re-login; tests `refresh_fence` and `refresh_reuse`.
- Files disjoint from T03. Runs after M02-T02 and M01-T15 have merged into the stack (DEC-080): the refresh start now lives in `credential_pairs.rs`, and the lease check changes about 25 refresh fixtures in `src/auth/**` that T02 is editing. T04 owns those fixture updates then.
- repo: hub
- verify: `cargo test --locked --lib refresh_fence && cargo test --locked --lib refresh_reuse`
- files: `src/collection/collector/authentication.rs`, `src/storage/db.rs`, `src/storage/db/maintenance.rs`, `src/storage/db/legacy_credentials.rs`, `src/storage/db/legacy_credentials/**`, `src/storage/db/fleet_credentials.rs`, `src/storage/db/fleet_credentials/**`, `src/storage/data_recovery.rs`, `src/storage/data_recovery/**`, `src/storage/db/credential_pairs.rs`, `src/storage/db/store_opening.rs`, and the fixtures that start a refresh (`src/auth/credential_vault/fixtures.rs`, `src/auth/credential_sign_in/manager_fixture.rs`, `src/collection/collector/tests/**`)

### M02-T05 Reconcile the docs and write the window rollback
- Security model, Fleet setup and collection-paths guides state the T01 rule in neutral wording; `docs/operations/collection-windows.md` gives the open, stop, rollback (stop, revoke the Hub's own grant, confirm the other logger's positions advance) and restart steps; strict name policy passes.
- repo: hub
- Also corrects `docs/releases/release-notes-v1.0.0-beta.1.md` and classifies every new tracked file from T02 to T10 in `provenance-manifest.json`; the operations guide covers issuing, trust, issuer key custody, stop, rollback and restart. Runs after T08.
- verify: `rg -n -i "refreshes it automatically|sole owner|Run only one|reuse the existing token" docs; test $? -eq 1 && python3 scripts/verify-name-policy.py --strict && python3 scripts/verify-provenance.py`
- files: `docs/architecture/security-model.md`, `docs/guides/fleet-setup.md`, `docs/guides/collection-paths.md`, `docs/operations/collection-windows.md`, `docs/releases/release-notes-v1.0.0-beta.1.md`, `provenance-manifest.json`

### M02-T09 Gate every Tesla send through the window
- One egress gate: every Legacy, Fleet and streaming send asks T03's window authority at the send boundary; streams and retries stop at the deadline; a closed gate refuses before any connection; tests `collection_window_egress` (design.md section 4).
- Runs after T03 is admitted; may run beside T10; fenced lab mirror.
- repo: hub
- verify: `cargo test --locked --lib collection_window_egress`
- files: `src/auth/legacy_auth/wire.rs`, `src/auth/legacy_auth/wire_tests.rs`, `src/auth/legacy_auth/attempt.rs`, `src/api/fleet_api.rs`, `src/api/fleet_api/**`, `src/api/owner_api/legacy_requests.rs`, `src/collection/tesla_stream/session.rs`, `src/collection/tesla_stream/session_tests.rs`

### M02-T10 Move operator commands behind the service's window authority
- The clap tree and admission move into library modules that the binary calls; `setup`, sign-in, discovery, window and recovery commands forward bounded material to the running service and refuse before any secret read or network access when it is not running (rulings R5); the supervisor keeps the API up whatever the collector does; removes T02's shims (rulings R6); `tests/cli_admission.rs` runs the built binary.
- Runs after T03 and T04 are admitted; may run beside T09; fenced lab mirror.
- repo: hub
- verify: `cargo test --locked --test cli_admission && cargo test --locked --lib collection_window`
- files: `src/runtime/mod.rs`, `src/runtime/operator.rs`, `src/runtime/operator/**`, `src/application/main/cli.rs`, `src/application/main/dispatch.rs`, `src/application/main/macos_service.rs`, `src/application/main/*_tests.rs` except `tests.rs` and `n1_cli_report_tests.rs`, `tests/cli_admission.rs`

### M02-T08 Remove the source key from the Mac app
- The Hub Mac app selects only the database fields it needs remotely, never reads the source key variable, carries it or writes a key file, keeps guided and manual history import working without it, and signs in only through the code exchange (design.md section 7, rulings R7); AppKit tests never take focus.
- Runs after T10 is admitted (uses its `setup` and `window status`); before T05 and T06; night window for the AppKit suite.
- repo: hub
- verify: `scripts/test-macos-appkit.sh`
- files: under `macos/TeslatlasHubApp/TeslatlasHubApp/`: `HubController.swift`, `ImportSheetController.swift`, `OnboardingWindowController.swift`, `SourceDeploymentFacts.swift`, `SourceDiscovery.swift`, `SourceServerImporter.swift`, `TeslaAuthWindowController.swift`, `Resources/*.lproj/Localizable.strings`; under `macos/TeslatlasHubApp/TeslatlasHubAppTests/`: `HubControllerEntryTests.swift`, `HubControllerOwnerTests.swift`, `HubControllerPairMatrix.swift`, `HubControllerTests.swift`, `HubLifecycleOwnerSupport.swift`, `OnboardingHubControllerTests.swift`, `SourceDiscoveryHarnessTests.swift`, `OnboardingWindowControllerEntryTests.swift`, `OnboardingWindowControllerOwnerTests.swift`

### M02-T06 Review the guard, windows and fence
- Other-family review (Tier A: auth) of T02 to T05 and T08 to T10 at a frozen hub commit; traces every path that can load, use or refresh a credential and every path that can start collection against the T01 sheet; verdict approve or numbered gaps. Approval is a precondition of T07 and of every later window.
- repo: workspace
- verify: `test -s .plan/work/REV-M02-T02/result.md`
- files: `.plan/work/REV-M02-T02/**`

### M02-T07 Record the first G-approved window and managed refresh
- G gate: G approves the window (start, expiry) in advance; the window runs on the reviewed build; one managed refresh of the Hub's own grant; receipt shows the grant, automatic stop at expiry, the fence held, TeslaMate's token row unchanged and its positions advancing; no token value printed.
- Raw evidence stays in `~/dev/machine/records/teslatlas/hub-evidence/M02-T07/` (internal drive, mode 0700); the receipt is a redacted attestation with the sha256 and path of each raw file (ARCHITECTURE.md Conventions, private evidence).
- repo: workspace
- verify: `test -s .plan/work/M02-T07/receipt.md && test -d ~/dev/machine/records/teslatlas/hub-evidence/M02-T07 && test "$(stat -f %Lp ~/dev/machine/records/teslatlas/hub-evidence)" = 700`
- files: `.plan/work/M02-T07/**`, `~/dev/machine/records/teslatlas/hub-evidence/M02-T07/**`

### M02-T11 Add an explicit command that purges refused credentials
- G, 11 November 2026 (DEC-083): refused pre-upgrade and Fleet credential rows are removed only by an explicit operator command, never automatically. The command lists what it will remove (slots, origins, old key files, old tables; no secret values), needs a confirmation flag, and then deletes the refused rows, their ciphertext, the pre-upgrade key files and the old tables in one transaction with the key files removed after commit. It never touches an admitted own-login pair, and it refuses while a refresh or a collection window is active.
- After a purge the store reports no refused slot, cleanup completes and backups are no longer "blocked". Before a purge, status, the doctor and the backup refusal name the command to run.
- The command goes through the running service like the other operator commands (rulings R5) and makes no network connection.
- Runs after M02-T10 merges (same command modules).
- repo: hub
- verify: `cargo test --locked --lib refused_credential_purge && cargo test --locked --test cli_admission`
- files: `src/runtime/operator.rs`, `src/runtime/operator/**`, `src/application/main/cli.rs`, `src/application/main/dispatch.rs`, `src/auth/credential_vault.rs`, `src/auth/credential_vault/**`, `src/storage/db/credential_pairs.rs`, `src/storage/db/credential_migration.rs`, `src/storage/data_recovery/**` (the blocked message only), `tests/cli_admission.rs`, `docs/operations/collection-windows.md` or a new operations page, `provenance-manifest.json`

### M02-T12 Exchange the owner sign-in code in the service with the standard values
- DEC-088 closes G-OWNER-VALUES: the service's `setup` (today `sign_in_unavailable` in `src/application/main/dispatch.rs`) exchanges the authorisation code, PKCE verifier and redirect URI itself at Tesla's owner token endpoint with the standard public owner client, through the egress gate, only while a window is Open; the response is persisted only with origin `OwnLegacyExchange`; vehicle discovery follows inside the same window; refresh of the Hub's own pair uses the same client under the refresh fence. The client, endpoints and redirect are defined once and match what the Mac app's sign-in window already sends (design.md sections 1.1 and 4).
- Tests against a local stub endpoint, never Tesla: a successful exchange stores one own pair and nothing else; a Closed window refuses before any connection; an error, malformed or oversized response, a wrong redirect or verifier leaves no partial state; no code or token appears in output, logs or errors; a second exchange with the same code is refused locally.
- No real Tesla traffic by the worker. The first real sign-in is M02-T07, inside a window G approves.
- repo: hub
- verify: `cargo test --locked --lib credential_sign_in && cargo test --locked --bin teslatlas-hub sign_in`
- files: `src/auth/credential_sign_in/**`, `src/auth/credential_sign_in.rs`, `src/auth/legacy_auth/**`, `src/application/main/dispatch.rs` (the `setup` backend only), `src/application/main/credential_sign_in_*tests.rs`, `macos/TeslatlasHubApp/TeslatlasHubApp/TeslaAuthWindowController.swift` (only to read, or to share the one definition), `docs/operations/collection-windows.md`, `provenance-manifest.json`

### M02-T13 Discover and configure the cars with the Hub's own login inside the window
- M02-T12 stores the Hub's own pair but `setup` reports `"vehicleDiscovery": "not_run"`: the only discovery entry (`src/collection/collector/fleet_setup.rs`) refuses every pair. After a successful exchange, inside the same Open window and through the egress gate, `setup` lists the account's cars over the owner API with the vault's own pair, applies `--vehicle-id` or `--all-vehicles`, and records the configured cars so `collector_can_start` holds. Fleet stays parked.
- A repeat sign-in while the collector holds the vault inside a window works or is refused with a clear, stable code (today `credential_connection_taken`).
- The four findings of `.plan/work/REV-M02-T12/result.md` were closed by M02-T12 round 2 (4e02f5b); this task builds on that branch.
- Tests against a loopback stub only: discovery outside an Open window refuses before any connection; a listed car is configured and an unlisted `--vehicle-id` is refused; an error or malformed list leaves the stored pair intact and no car configured; no token, VIN or name in output, logs or errors beyond the masked forms the product already uses.
- repo: hub
- verify: `cargo test --locked --lib credential_sign_in && cargo test --locked --lib owner_discovery && cargo test --locked --bin teslatlas-hub sign_in`
- files: `src/collection/collector/fleet_setup.rs`, `src/collection/collector/**` (discovery only), `src/auth/credential_sign_in/**`, `src/auth/credential_sign_in.rs`, `src/application/main/dispatch.rs` (the `setup` backend only), `src/application/main/credential_sign_in_*tests.rs`, `docs/operations/collection-windows.md`, `provenance-manifest.json`

### M02-T14 Mac app reads the owner sign-in report and resumes a failed car discovery
- Follow-up to M02-T13 (DEC-085, DEC-088, DEC-090; survey `.plan/work/PREP-M02-T14/result.md`): today the Mac app drops the `setup` output. The app parses the report keys `status`, `signIn`, `vehicleDiscovery`, `vehiclesConfigured`, `discoveryCode` and `discoveryMessage`; a report with `vehicleDiscovery` "failed" is never shown as success and onboarding does not advance; a "configured" report advances and shows `vehiclesConfigured`.
- On a failed discovery the app shows its own localised line for the `discoveryCode` (a general line for an unknown code) and a retry that re-sends the same grant with no new Tesla page, offered for 10 minutes; after that, or after an app restart, it asks for a new sign-in. The grant lives only in memory, is cleared on success, expiry, cancel and quit, and is never written to disk, defaults, logs or the UI.
- No token, code, verifier, VIN or car name appears in logs or UI. No real Tesla traffic; tests use the existing fakes.
- New user-facing lines are `HubL10n` keys present in all 56 locales with non-empty values (the key-count assertion in `HubLocalizationTests` is updated).
- repo: hub
- verify: `scripts/test-macos-appkit-focused.sh HubControllerTests HubLocalizationTests`
- files: `macos/TeslatlasHubApp/TeslatlasHubApp/HubController.swift`, `macos/TeslatlasHubApp/TeslatlasHubApp/OnboardingWindowController.swift` (only the `setupFinished` hand-off and the failed and resume state), `macos/TeslatlasHubApp/TeslatlasHubApp/Resources/*.lproj/Localizable.strings`, `macos/TeslatlasHubApp/TeslatlasHubAppTests/HubControllerTests.swift`, `macos/TeslatlasHubApp/TeslatlasHubAppTests/HubLocalizationTests.swift`, `provenance-manifest.json`

### M02-T15 Mac app offers the owner sign-in first, with its lines in every locale
- After M02-T14 (same strings table): onboarding offers the owner (Legacy) sign-in first and as the default; Fleet is not the default and carries no "recommended" wording; the Fleet path stays reachable and otherwise unchanged (Fleet stays parked, DEC-085).
- Every changed or new user-facing line is a `HubL10n` key present in all 56 locales with non-empty values; the unused key that still names v4.2 (`hub.OnboardingWindowController.895.1994`) is removed from every locale if nothing reads it.
- repo: hub
- verify: `scripts/test-macos-appkit-focused.sh OnboardingWindowControllerTests HubLocalizationTests`
- files: `macos/TeslatlasHubApp/TeslatlasHubApp/OnboardingWindowController.swift`, `macos/TeslatlasHubApp/TeslatlasHubApp/Resources/*.lproj/Localizable.strings`, `macos/TeslatlasHubApp/TeslatlasHubAppTests/OnboardingWindowControllerOwnerTests.swift`, `macos/TeslatlasHubApp/TeslatlasHubAppTests/OnboardingWindowControllerEntryTests.swift`, `macos/TeslatlasHubApp/TeslatlasHubAppTests/HubLocalizationTests.swift`, `provenance-manifest.json`

### M02-T16 Mac app names the owner sign-in consistently and keeps Fleet selected in its preview
- After M02-T15 (review REV-M02-T15, its one non-blocking finding and its wording inventory): the explicit Fleet preview constructs its state with the Fleet provider, so Back then Continue returns to Fleet; a test covers Fleet preview, Back, Continue.
- The provider is called "Owner sign-in" wherever the app names it to the user: the account menu ("Use owner sign-in"), account summaries and provider-change notices, the removal confirmation ("Fleet and owner sign-in credentials"), and the sign-in page title ("Sign in with Tesla" instead of "Connect with a token"). Lines that are about tokens as such stay: the Fleet access and refresh token fields, "Tokens are encrypted on this Mac", "Hub never accepts a token", token expiry diagnostics.
- The unused English line "Enter both the access token and refresh token." and the two retained error descriptions without throw sites are removed only if nothing reads them. Every changed line is a real translation in all 56 locales; the pinning tests and the key count follow.
- repo: hub
- verify: `scripts/test-macos-appkit-focused.sh OnboardingWindowControllerTests HubControllerTests HubLocalizationTests`
- files: `macos/TeslatlasHubApp/TeslatlasHubApp/OnboardingWindowController.swift`, `macos/TeslatlasHubApp/TeslatlasHubApp/MainWindowController.swift`, `macos/TeslatlasHubApp/TeslatlasHubApp/HubController.swift` (the provider's display name only), `macos/TeslatlasHubApp/TeslatlasHubApp/TeslaAuthWindowController.swift` (the two unused error descriptions only), `macos/TeslatlasHubApp/TeslatlasHubApp/Resources/*.lproj/Localizable.strings`, `macos/TeslatlasHubApp/TeslatlasHubAppTests/**` (tests that pin these lines), `provenance-manifest.json`

### M02-T17 Mac app says a sign-in is unconfirmed, not failed, when the Hub does not answer in time
- From the read-only answer `hub/.plan/work/EXPL-M02-OWNER/result.md` (DEC-096): when `setup` ends with `control_channel_failed` or the app's command timeout, the service may still be storing the Hub's own pair, yet the app shows the raw failure text and offers only a new sign-in. The app maps both to its own line, in all 56 locales, saying the Hub did not confirm the sign-in, that it may be stored, and to check the Hub's status before signing in again; it then refreshes status, and onboarding does not advance on it.
- Tests: both outcomes show the new line and trigger a status refresh; a later status with a stored pair shows the account as connected; no grant is held and nothing of the code or verifier is logged. Sign-in behaviour, report parsing and retry are otherwise unchanged; nothing under `src/` changes.
- repo: hub
- verify: `scripts/test-macos-appkit-focused.sh HubControllerTests OnboardingWindowControllerTests HubLocalizationTests`
- files: `macos/TeslatlasHubApp/TeslatlasHubApp/HubController.swift` (`signInError` and the setup completion path only), `macos/TeslatlasHubApp/TeslatlasHubApp/OnboardingWindowController.swift` (showing the line only), `macos/TeslatlasHubApp/TeslatlasHubApp/Resources/*.lproj/Localizable.strings`, `macos/TeslatlasHubApp/TeslatlasHubAppTests/HubControllerTests.swift`, `macos/TeslatlasHubApp/TeslatlasHubAppTests/HubLocalizationTests.swift`, `provenance-manifest.json`

### M02-T18 Install the reviewed Hub on the owner's Mac, idle
- Authority: DEC-111 (G through the team-manager chat, 13 November 2026: "Yes to both"), DEC-121. Amended 14 November after the install batch landed on local `main` 1c7aa560669e8ea6b19557b89897e79c333ea605 (INT-B8: all suites passed). No build in this task: the app to install is the one INT-B8 built from that commit, `/Volumes/4TB/dev/lab/teslatlas-v7/build/hub/dist/Teslatlas Hub.app` (identity in `hub/.plan/work/INT-B8/logs/app-identity.txt`; service binary sha256 2e0958a9ae7b34c4c9ef80bf89a7c9b3a6397a1ce5772b40669c5cd968040e88). Confirm it is unchanged first (source line, sha256, signature); if it differs, stop and report.
- Before anything is installed, record what already exists on this Mac: an older `Teslatlas Hub.app`, a `com.teslatlas.hub` plist or service, any Hub data or configuration folder under `~/Library`. If a Hub store, configuration or keyring already exists, stop and report; change nothing.
- Install: copy that app to `/Applications`, no sudo, and confirm the copy is byte-identical and its signature verifies. The app is NOT opened and the service is NOT registered or started by this task: the first start is six clicks by a person (Get Started; New installation, Continue; Owner sign-in, Continue; Connect Tesla), after which the Hub runs idle and shows "Sign-in needs an open collection window". Nothing is issued, trusted, opened, signed in or imported; no issuer key is created (that is M02-T19).
- A macOS permission prompt, a Keychain prompt or a first-launch dialog is never answered: stop there and report its text.
- Recorded in `~/dev/machine/records/teslatlas/hub-evidence/M02-T07/install/` (mode 0700): the build commit, the sha256 of the installed service binary, the survey, `first-start.md` (the six clicks in the app's own words, what the person should then see, and what to tell us if the line differs), `after-first-start.md` (the exact read-only commands a later check runs once the person has clicked: the plist as installed, the listening addresses, loopback only, the non-secret fields of `status` and `window status`, preconditions P2, P3, P4 and P7 of `.plan/work/M02-T07/runbook.md`), and `uninstall.md` with the exact steps that remove the app, the service and what the service created, plus the hand recovery for the orphan-keyring limit (`.plan/BACKLOG.md`, the DEC-121 entry).
- repo: hub (no tracked change, nothing committed)
- verify: `A="/Applications/Teslatlas Hub.app"; H="$A/Contents/Resources/teslatlas-hub"; "$H" source | grep -q 'tree/1c7aa560669e8ea6b19557b89897e79c333ea605$' && shasum -a 256 "$H" | grep -q '^2e0958a9ae7b34c4c9ef80bf89a7c9b3a6397a1ce5772b40669c5cd968040e88' && codesign --verify --deep "$A" && test ! -e ~/Library/LaunchAgents/com.teslatlas.hub.plist && test -s ~/dev/machine/records/teslatlas/hub-evidence/M02-T07/install/uninstall.md && test -s ~/dev/machine/records/teslatlas/hub-evidence/M02-T07/install/first-start.md`
- files: `/Applications/Teslatlas Hub.app`, `~/dev/machine/records/teslatlas/hub-evidence/M02-T07/install/**`

### M02-T19 Initialise the window issuer, store its key in 1Password and trust it
- Authority: DEC-111. After M02-T18, with the service running and the window closed, follow the one-time set-up in `.plan/work/M02-T07/runbook.md` section 1: `window issuer-init`, the key file stored as one new item <vault>/<item> in 1Password, the local key copy removed from the session scratch only after the item reads back with the same sha256, then `window trust`. The key value is never printed, logged or written outside the session scratch and 1Password.
- Dispatched only when the team-manager chat says G is at the Mac (the 1Password prompt needs him). No window is issued or opened.
- Recorded: preconditions P5 and P6 pass; the item reference (never the value) in `~/dev/machine/records/teslatlas/hub-evidence/M02-T07/install/issuer.md`.
- repo: hub (worktree only; no tracked change)
- verify: `test "$(stat -f %Lp ~/dev/machine/records/teslatlas/hub-evidence/window-issuer)" = 700 && "/Applications/Teslatlas Hub.app/Contents/Resources/teslatlas-hub" window status | grep -q '"trusted": *true'`
- files: `~/dev/machine/records/teslatlas/hub-evidence/window-issuer/**`, `~/dev/machine/records/teslatlas/hub-evidence/M02-T07/install/issuer.md`, the 1Password item

### M02-T20 Re-lock the app build to the Go, Xcode and SDK installed on the owner's Mac
- DEC-112. At hub main 32a354d `scripts/build-macos-app.sh --check-go-toolchain` fails on this Mac ("go1.27.3 is required exactly: go1.27.4") and the lock records Xcode 27.1 (27A9275) and SDK 27.0 (26A425) against the installed Xcode 27.2 (27B52) and SDK 27.2 (26B118). Facts and line references: `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/EXPL-M02-T18-PATH/answer.md`, part A.
- Re-lock to the toolchain installed now (Homebrew Go 1.27.4, Xcode 27.2, SDK 27.2): the Go version constant in every place it is written, the build-host identity, and the subject digests and sizes from real builds of the Fleet command proxy and the Fleet telemetry bridge with that toolchain (every locked subject, the Linux ones included; say plainly if one cannot be built here). Go modules come only through the checksums already in the repository (`go.sum`); no dependency version changes.
- The pin stays exact: no check is loosened, removed or made optional, and no other toolchain is installed.
- `docs/guides/build-from-source.md` names the new versions. `provenance-manifest.json` is touched only if a tracked file is added (none is expected).
- repo: hub
- verify: `scripts/build-macos-app.sh --check-go-toolchain && scripts/test-go-toolchain-selection.sh && scripts/test-go-proxy-evidence.sh && scripts/test-fleet-telemetry-evidence.sh`
- files: `scripts/tesla-proxy-lock.json`, `packaging/fleet-telemetry-bridge/**` (the lock only), `scripts/build-macos-app.sh`, `scripts/build-tesla-command-proxy.sh`, `scripts/build-fleet-telemetry-bridge.sh`, `scripts/go-proxy-evidence.py`, `scripts/go_toolchain.py` (only if a constant lives there), `scripts/test-go-proxy-evidence.sh`, `scripts/test-go-toolchain-selection.sh`, `scripts/test-fleet-telemetry-evidence.sh`, `docs/guides/build-from-source.md`, `scripts/fleet-telemetry-evidence.py`, `packaging/linux/sidecar-sha256.lock`, `docs/guides/fleet-setup.md` (the Go version only)

### M02-T21 Owner sign-in starts the Hub service itself on a fresh Mac
- DEC-112. Defect at 32a354d (facts and line references: `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/EXPL-M02-T18-PATH/answer.md`, part B): on a Mac with no configuration and no LaunchAgent, the first-offered route "Owner sign-in" > "Connect Tesla" checks the window status, which needs the running service, and fails; the service is registered only by "Start Hub", which is hidden until the Hub is installed.
- Wanted: when the Hub is not installed, that route writes the default configuration, installs and starts the service, waits until it answers, and only then checks the window. With no open window it shows the existing line "Sign-in needs an open collection window. Open a window, then sign in again." and leaves the service running and idle; pressing again once a window is open goes on to the Tesla sign-in as today. An installed Hub behaves exactly as before.
- Nothing is sent to Tesla, nothing is imported and no account or credential is created by the start; a start that fails shows a clear line (an existing localised line if one fits, else one new line in every locale) and leaves nothing half-installed that the next try cannot repair.
- Tests with the existing fakes (no real launchd, no network, no focus taken): fresh Mac with no window; fresh Mac then window open then sign-in; start failure; installed Hub unchanged. `docs/guides/install-macos.md` and `docs/operations/collection-windows.md` say the order for a fresh Mac.
- Round 2 (DEC-115, after `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M02-T21/result.md`, changes-required): the real service must be able to start idle when nothing was ever configured, through its start check and its serve admission. Idle means, and stays: no Tesla traffic, collector off, no token, window commands answered on loopback only, and the App is still refused clearly until the condition DEC-106 and DEC-103 set. A store that was never configured starts idle; one that is configured but broken still refuses to start, as today.
- At least one test drives the real service binary on a fresh data folder: start idle, open a window, sign in and configure through the existing test doubles for Tesla (no network), and collection begins only then.
- The clean-up after a failed first start runs only on proof that this attempt created the installation (confirmed absence before, not an inspection error; no job already loaded), never against a Hub that was installed before; a failed or half-done clean-up is remembered, reported, and finished or resumed by the next press (review findings 2 and 3). The readiness deadline bounds every status command (finding 4).
- One repair and one Codex re-check (DEC-115): if the design cannot keep "idle" as defined, stop after the design note and report.
- Round 3, the last (DEC-116, after `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M02-T21/result.md`): its three blocking findings and nothing else. (1) The fresh-install route is complete without any manual file edit: the setup itself persists the supported collection interval and the service is restarted or reloaded before completion is reported; the Hub then collects inside the open window, never outside one, and starts again after a stop or a reboot. The documentation line that tells the owner to edit the configuration by hand goes. (2) "Set up before" is a durable marker outside the catalogue, checked before `hub.sqlite` is created or initialised: a configured Hub whose catalogue file is missing or truncated to an empty database refuses to start clearly and never comes up as new or replaces its identity. (3) One journey test on the real service binary and a fresh data folder: start idle, open a window, sign in, the collection interval is set by the setup itself, one collection completes (a lease and a collected observation, through a Tesla double), the Hub is stopped and started and is still configured, and nothing is collected outside a window; no import and no direct configuration write in that test.
- No switch that exists in the release binary may bypass the window authority, the Keychain anchor or the time source: test doubles are compile-time only (a test-only feature or cfg that release builds never enable), and a test proves the release configuration has none.
- Round 3 continued (the author stopped before any code, as told, because the journey needs files outside the list; covered by DEC-116 condition 4, compile-time doubles only): the files list gains `src/api/owner_api.rs`, only so that a test-only feature (never enabled in a plain debug or a release build) lets the Owner API client accept a plain-HTTP loopback base, a test-fakes module wired into `serve` and `setup` under that same feature, and `Cargo.lock`. A build check, part of the verify, proves that a plain debug build and a release build have the feature off, accept only HTTPS for the Owner API and contain none of the fakes.
- Round 3, last step (DEC-119): on this Mac `/usr/bin/tmutil addexclusion` takes about 11 s and the binary allows 10 s, so every real sign-in is refused with `secrets_backup_exclusion_failed`. The time limit goes to 30 s, in its own commit with a test; nothing else about the exclusion changes: it must still succeed before a credential pair is stored, and a failure or a timeout still refuses the sign-in.
- Bounded fix-up (DEC-120), exactly the two findings of `/Users/owner/dev/source/teslatlas-service/.plan/work/REV3-CX-M02-T21/result.md`, each with its smallest fix and its regression. (a) Before the catalogue is created or initialised, surviving evidence of an earlier set-up is inspected: a missing or empty catalogue beside such evidence, the credential keyring included, is refused, also when the marker is lost with the catalogue; an intact catalogue of an installation from before the marker gets the marker written from it. Regression: a signed-in installation from before the marker, then its catalogue removed, truncated to empty, and replaced by an empty catalogue, each refused without creating or changing the catalogue identity; the same after the marker is lost. (b) The test feature is refused in any release-profile build, whatever the debug-assertions setting; the regression really runs the negative build (release profile, the feature on, debug assertions on) and requires it to fail, and a plain release build to succeed without any of the doubles.
- Last step (DEC-121): only the fix the Codex confirmation `/Users/owner/dev/source/teslatlas-service/.plan/work/REV4-CX-M02-T21/result.md` names: a non-empty, schema-less SQLite file in the catalogue's place beside surviving set-up evidence is refused before any initialisation, at both entry points (the start check and a direct Serve); the case is added to both entry-point regressions. Nothing else.
- repo: hub
- verify: `cargo test --locked idle_start && cargo test --locked fresh_install_journey && scripts/test-macos-appkit-focused.sh HubControllerTests OnboardingWindowControllerTests HubLocalizationTests`
- files: `macos/TeslatlasHubApp/TeslatlasHubApp/HubController.swift` (the owner sign-in pre-check and the install-and-start path only), `macos/TeslatlasHubApp/TeslatlasHubApp/OnboardingWindowController.swift` (showing the line only), `macos/TeslatlasHubApp/TeslatlasHubApp/Resources/*.lproj/Localizable.strings`, `macos/TeslatlasHubApp/TeslatlasHubAppTests/HubControllerTests.swift`, `macos/TeslatlasHubApp/TeslatlasHubAppTests/OnboardingWindowControllerTests.swift`, `macos/TeslatlasHubApp/TeslatlasHubAppTests/HubLocalizationTests.swift`, `docs/guides/install-macos.md`, `docs/operations/collection-windows.md`, `provenance-manifest.json`, `src/application/main/dispatch.rs` (the start preflight only), `src/platform/macos_launch_agent.rs` and `src/application/main/macos_service.rs` (serve admission only), `src/runtime/operator/admission.rs` (only if the idle state needs a rule there), the tests of those files and one integration test, `macos/TeslatlasHubApp/TeslatlasHubApp/HubLaunchAgent.swift` (telling absence from an inspection error), `src/application/main/**` (setup completion, start admission and the marker only), `src/storage/**` (the marker only), `Cargo.toml` (a test-only feature, if needed), `tests/**`, `src/api/owner_api.rs` (the test-only loopback base only), `Cargo.lock` (the self dev-dependency entry), `src/auth/credential_keys.rs` (the time limit of the backup exclusion and its test only), `build.rs` (only the refusal of the test feature in the release profile, for finding b of DEC-120)

### M02-T22 First-start screens: a clear idle state and the design faults G found
- G, 14 November 2026, 08:26 GMT, after his first start on this Mac (screenshots `/Users/owner/dev/source/teslatlas-service/.plan/work/M02-T22/g-signin-page.webp` and `/Users/owner/dev/source/teslatlas-service/.plan/work/M02-T22/g-connect-choice.webp`): "design issues and not working". The service was in fact running idle on 127.0.0.1:8080; the screen made it look broken. DEC-125.
- Sign-in page with no open window: no error line and no dead end. It says plainly that Hub is set up and running on this Mac and that Tesla sign-in opens only during a collection window, and that the owner is told when; both sign-in actions are unavailable then, and the bottom primary becomes Done (closes set-up; the service keeps running). With a window open the page and the Tesla sign-in work exactly as today.
- One sign-in action, not two: the inline "Sign in with Tesla" button and the bottom "Connect Tesla" do the same thing; keep the bottom primary only.
- Notices (this one and the start-failure lines) use the app's notice style with an icon, not plain body text.
- G, 14 November 08:3x GMT: on "Choose how Hub connects" a click on the Owner sign-in or Fleet Telemetry row often does nothing and needs several clicks. The whole row (icon, title, description, empty space and the radio) selects it on the first click, every time; a test clicks the row's middle and its empty space and checks the selection.
- "Choose how Hub connects": the stray focus ring drawn over the Owner sign-in icon at the row's left edge is removed (the selected row shows its own highlight only); the Fleet Telemetry line no longer mentions vehicle commands (Hub sends none): "Tesla's official streaming API, with your own Fleet API app."
- Sign-in page wording without jargon: "Your Tesla password goes only to Tesla. Hub keeps its own login, encrypted on this Mac." replaces "Hub never accepts a token" and "Tokens are encrypted on this Mac".
- The same layout on every set-up page: the sign-in page header centred like the others; one Back button style.
- The window's close button: if it is disabled during set-up, enable it once the service runs, and say what closing does.
- The product name stays "Teslatlas Hub" here (the Hub rename is a later batch). Every changed or new line in every locale the app ships. No accessibility work.
- Tests: OnboardingWindowControllerTests for the idle state (no open window: no error line, actions unavailable, Done closes, service untouched), the open-window path unchanged, the single sign-in action; HubLocalizationTests for every new line. AppKit tests never take focus.
- Screenshots (DEC-125, gate lifted by DEC-126: they hold nothing up): after the review and before or at landing, screenshots of every set-up page, old (local `main`) beside new (this branch), rendered from a test build, never from the installed app, are put under `~/dev/machine/records/teslatlas/design/M02-T22/` and the team-manager chat is told. A separate screenshot step does this if the author did not.
- repo: hub
- verify: `scripts/test-macos-appkit-focused.sh OnboardingWindowControllerTests HubLocalizationTests HubControllerTests OnboardingWindowControllerEntryTests OnboardingWindowControllerOwnerTests OnboardingHubControllerTests`
- files: `macos/TeslatlasHubApp/TeslatlasHubApp/**` (set-up window and its pages, their strings and locales only; not `HubMaintenance.swift` or anything of backups), `macos/TeslatlasHubApp/TeslatlasHubAppTests/OnboardingWindowControllerTests.swift`, `macos/TeslatlasHubApp/TeslatlasHubAppTests/HubLocalizationTests.swift`, `macos/TeslatlasHubApp/TeslatlasHubAppTests/OnboardingWindowControllerEntryTests.swift` (added in round 2 by the lead: its helper counted the page's new read-only window check as a sign-in effect), `docs/guides/**` and `docs/operations/collection-windows.md` (the first-start steps only)


### M02-T23 A missed network time probe no longer closes a collection window
- Cause (`.plan/work/DIAG-W1-CLOCK/result.md` and `notes.md`): G's window seq 2 closed itself `clock_invalid` at 11:25:54 on 14 November because one SNTP probe (time.apple.com, one UDP packet, 5 s timeout, every 300 s) got no reply; `check_offset` treats a failed measurement exactly like an offset over 30 s. Decided: DEC-131 (auto).
- A probe that fails to measure (timeout, transport error, bad reply) does not close the window. The controller keeps a consecutive-failure count, retries after about 30 s instead of 300 s, and closes `clock_invalid` only after 3 failures in a row or when a run of misses has lasted about 300 s (counted from the first miss of the run; REV-M02-T23), whichever comes first. A good measurement resets the count and returns to the 300 s cadence.
- A measured offset over 30 s still closes at once, unchanged. Expiry stays enforced by the wall plus monotonic guard; the tolerance never extends a window past its end. The same tolerance applies while the window is Pending and at open only where a probe fails to measure; a measured bad offset at open still refuses.
- The close line in the log names the probe cause (for example `probe=timeout failures=3` or `offset_s=31.2`), so the two causes are told apart.
- Tests (ManualClock and ManualProbe in `src/collection/window/tests/collection_window.rs`): one failure then a good reading stays Open and resets; 3 failures in a row close `ClockInvalid`; failures spanning over 300 s since the last good reading close; a measured offset of 31 s closes at once; the existing test's "so does a failed measurement" part is updated to the new rule.
- repo: hub
- verify: `cargo test --locked --lib collection::window -- --test-threads 3`
- files: `src/collection/window/**`

### M02-T24 The collector starts after the first sign-in without a service restart
- DEC-141. Window 1 on G's Mac (14 November 2026, Hub 957a30c): the service was running idle before any login; after the owner sign-in the log shows "setup completed the fresh install: collection reloaded interval_seconds=300", yet `status` stayed `ready` false, `readinessReason` `collector_absent`, and the app's check showed "Service: Installed - needs attention"; a service restart (`launchctl kickstart -k`) started the collector inside the open window at once.
- After the first owner sign-in in an open window, the running service starts its collector without a restart, and `status` reaches `ready` true with `collectorRunning` true; outside a window it starts at the window's start as today.
- Test: a service started with no credentials, an open window, then the sign-in setup: the collector runs and readiness is true, with no restart.
- repo: hub
- verify: `cargo test --locked --lib collection -- --test-threads 3`
- files: the service runtime and setup paths that reload collection (`src/runtime/**`, `src/application/**`), `src/collection/window/supervisor.rs` (DEC-143 note: widened for REV-CX-M02-T24 finding 1) and their tests

### M02-T25 Two failing tests on main diagnosed and fixed
- DEC-139 BACKLOG item, promoted (DEC-143). On main 957a30c, run alone: `runtime::operator::tests::collection_window_operator_observation_is_supervised_for_its_whole_life` panics "the observation was stopped by the supervision: Elapsed" (src/runtime/operator/tests.rs:752; possibly stale since M02-T23's 30 s probe retry), and `tests/credential_vault_production_claims.rs` `production_claims_remain_taken_after_release` panics "production store is once only".
- For each: find whether the test or the product is wrong (git bisect over hub main history is allowed); fix the one that is wrong; a product fault is fixed with its test. Report the cause in one line each.
- repo: hub
- verify: `cargo test --locked --lib runtime::operator::tests::collection_window_operator_observation_is_supervised_for_its_whole_life -- --test-threads 3 && cargo test --locked --test credential_vault_production_claims`
- files: the two tests and, only for a product fault, the code they exercise

### M02-T26 Between windows the Hub app shows an idle state, not "Attention needed"
- DEC-145. Found on G's Mac after Window 2 (Hub 816ab19): with the window closed by expiry, a good login (`hub_login`, store ok) and the service loaded, `status` gives `ready` false, `readinessReason` `collector_absent`, `readinessDetail` [`collector_gap_unnotified`], and the Overview shows a red "Attention needed" with "Hub service: Installed - needs attention" (HubController.swift `HubSnapshot(health: ready ? .running : .degraded ...)` and `statusSnapshot`). Between windows is the normal state under the token guard, so the owner sees red most of the time.
- Between windows (no window open, phase closed or pending, no fault, login present and usable), the Overview and the menu bar show a neutral idle state that says the Hub is waiting for its next collection window (and when it starts, if one is pending); no red, no "needs attention". The time outside a window is not reported as a gap the owner must act on.
- Real faults still show "Attention needed": service not loaded or state unknown, version mismatch, a window that is open but whose collector is absent, a faulted window, an unusable login or credential store, collection attention.
- The App-facing `hub-http-v1` and `hub-sync-v1` contracts are unchanged; if the fix changes `status` JSON for the Mac app, it adds a field or a readiness reason and keeps existing ones.
- Tests: Rust for any status change; AppKit unit tests for the snapshot mapping (idle between windows, attention with an open window and no collector, attention for each real fault above). No focus-stealing tests.
- repo: hub
- verify: `cargo test --locked --lib status -- --test-threads 3` and the AppKit tests for the changed mapping through `scripts/test-macos-appkit.sh` (focused selector if the script supports one)
- files: `macos/TeslatlasHubApp/**` (status mapping, strings and their tests), and only if needed the Rust status/readiness code and its tests (`src/storage/db.rs`, `src/runtime/diagnostics.rs`, the `status` command module)

### M02-T27 The idle state shows on the real installed Hub
- DEC-147. Hub main d8f0139 (M02-T26) installed on G's Mac at 01:28 GMT, 15 Nov 2026: between windows the Overview still shows red "Attention needed" and "Installed - needs attention" after several refreshes. The live outputs are `.plan/work/M02-T26/live-status.json` (`status`) and `.plan/work/M02-T26/live-window-status.json` (`window status`): ready false, `collector_absent`, no collection attention, own login `hub_login` storeState ok, window closed `expired`. M02-T26's unit tests pass, so one guard in the production refresh path (`HubController` refresh: `checkLiveReadiness`/`liveReady`, `HubRelease.bundledVersion` against `version`, `readCollectionWindow`, `HubBetweenWindows.from`, or the order the snapshot fields are set) differs from the tests.
- Find the guard that fails for these exact two outputs in the production path and fix it; a test feeds both files' JSON through the same path the app uses (not a hand-built snapshot) and gets the idle state; the M02-T26 attention tests still pass.
- repo: hub
- verify: the AppKit suite through `scripts/test-macos-appkit.sh` (only the known 8 DevelopmentEventLogTests may fail)
- files: `macos/TeslatlasHubApp/**`

