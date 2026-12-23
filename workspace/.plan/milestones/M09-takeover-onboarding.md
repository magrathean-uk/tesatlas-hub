---
id: M09
name: takeover-onboarding
weight: 12
status: planned
---
# M09 takeover-onboarding
> **Historical milestone.** The status columns are out of date. The last check of what was finished is the [open list](../work/PLAN-AUDIT/open.md): its section 3 names tasks that are merged but still read "todo" or "unmerged" here. The [reconciliation of 15 December](../release-reconciliation-20261215.md#programme-decisions-and-earlier-schedules) decides what is kept and what is held, and the [plan](../master-plan.md) sets the work. Raw logs were not kept. Some cited receipts, designs and reviews are private. Where a cited file is missing, the commit, the counts and the task's `result.md` are the record. A new check cites a short committed receipt with its command, commit and counts, not a log.

Suspended by the December contract ([decisions](../DECISIONS.md#no-longer-in-force)). Scope added by G on 16 November 2026 (DEC-172): a user migrating from TeslaMate has the Hub take over TeslaMate's Tesla login as part of the migration, and a new user is offered Fleet and Legacy, each with a sign-in. Design: `.plan/work/PLAN-TOKEN-ONBOARDING/design.md` (surveys beside it); task ids there (T-A0 to T-B7) map to M09-T01 to M09-T14 in order.

## Goal
The takeover works end to end on a TeslaMate database without opening TeslaMate's source, the token guard admits only that one new origin, and Fleet polling with the user's own Tesla developer application can be signed in from the Mac app beside Legacy.

## Definition of Done
- [ ] The taken-over origin is admitted on the owner slot only, with the Hub as refresher, and every other foreign token is still refused (repo hub): `cargo test --locked --lib credential`
- [x] Review: the decrypt of a real TeslaMate token row is proven on the owner's data with no Tesla traffic, and the module's provenance is recorded (`.plan/work/M09-T01/result.md`)
- [ ] Review: the takeover verb and the Mac app migration path pass their tests and an other-vendor review (`.plan/work/REV-CX-M09-T04/findings.md`)
- [ ] Review: live takeover on the owner's account, once G says TeslaMate is retired (`.plan/work/M09-T07/receipt.md`)
- [ ] Fleet is admitted for the Hub's own Fleet grant, polling only, and the revived Fleet tests pass (repo hub): `cargo test --locked --lib fleet`
- [ ] Review: Fleet sign-in from the Mac app is piloted on the owner's own registration (`.plan/work/M09-T14/receipt.md`)
- [ ] Review: the docs and plan statements listed in design section C say what the product now does (`.plan/work/M09-T06/result.md`)

## Tasks
| id | title | owner | size | tags | status |
|---|---|---|---|---|---|
| M09-T01 | Prove decryption of the real TeslaMate token row (no Tesla traffic) and record the decrypt module's provenance | sol | S | size:S, risk:high | done |
| M09-T02 | Admit the taken-over origin and add the single takeover writer | sol | M | size:M, risk:high | done |
| M09-T03 | Read and decrypt the single private.tokens row with a separate read-only connection | sol | M | size:M, risk:high | done |
| M09-T04 | Operator verb take-over-source-token | sol | M | size:M, risk:high | done |
| M09-T05 | Mac app migration path with stop check, key entry, takeover step and new finish copy | codex | M | size:M | done |
| M09-T06 | Docs for the takeover (security model, collection windows and paths, migration guide) | codex | S | size:S | done |
| M09-T07 | Live takeover acceptance on the owner's account | sol | S | size:S, risk:high | todo |
| M09-T08 | Un-park Fleet admission and egress for the Hub's own Fleet grant | sol | M | size:M, risk:high | done (branch, unmerged) |
| M09-T09 | Fleet sign-in route: setup-fleet begin and redeem through the service | sol | M | size:M, risk:high | done (branch, unmerged) |
| M09-T10 | Fleet partner registration and command key pair (library) | sol | M | size:M, risk:high | done (branch, unmerged) |
| M09-T11 | Revive the parked Fleet tests and close the two Fleet witness gaps | sol | L | size:L | done: repaired at 1c22543a, approved by Codex, merged into the Fleet line at 36d40917 (17 Nov; 1,185 lib tests of the touched areas pass, none failed; the test that failed on the line passes) |
| M09-T12 | Mac app Fleet onboarding: prerequisites, sign-in, public key, consent | sol | L | size:L | accepted at 1ff043b4 on the lead's reading (DEC-239); the branch took the Fleet line and main and is at 0e98f050, where its seven app test classes pass (518 of 518, 18 Nov 06:22 GMT). Owed before main: the review of the figures verb (REV-CX-M09-T21) and every app test class on the branch |
| M09-T19c | The Fleet line takes main 7a6e17b5 (three conflicted Rust files) | sol | M | size:M, risk:high | the line took main again on 18 Nov: merge 437f44d6 of main 0746980d, head 37ee797a (four conflicts; the Fleet refresh's token body is now owned and wiped; record `.plan/work/M09-T19a/merge-main-2.md`). Its Rust suite with the Linux step runs in `night-20261117/job-fleet`; Codex's one yes or no is REV-CX-M09-T19a-MERGE2. One test failed once on a lock race (`fleet_keys_refuses_wide_permissions_and_busy_writer`): to be made deterministic in M09-T22. Earlier: done: main merged at def2e823 and approved by Codex; the Fleet tests merged on top at 36d40917. The Fleet line now holds the service, the library, main 7a6e17b5 and the tests; owed before it lands: M09-T21 (figures verb), M09-T12 (app follow-up), then the line's whole suite at night |
| M09-T13 | Docs for Fleet polling with the user's own application | codex | S | size:S | todo |
| M09-T14 | Pilot Fleet sign-in and polling on the owner's own registration | sol | S | size:S, risk:high | todo |
| M09-T15 | Find the cars for a taken-over login in the first window, without a new sign-in | sol | M | size:M, risk:high | dropped (DEC-183) |
| M09-T16 | Repair the take-over path after its review, service side | sol | M | size:M, risk:high | done |
| M09-T17 | Repair the take-over path after its review, Mac app side | codex | M | size:M, risk:high | done |
| M09-T18 | Fleet partner registration and public key through the service | sol | M | size:M, risk:high | done (branch, unmerged) |
| M09-T19 | Repair the Fleet lane after its two reviews (a: service part, Opus; b: library part, Codex) | sol + codex | L | size:L, risk:high | service follow-up done at c3a93d47, read by the lead (DEC-206); the Fleet line owes its whole-suite run |
| M09-T20 | The take-over line passes the whole suite before it lands | sol | S | size:S, risk:high | done |
| M09-T21 | The service reports its Fleet figures in effect, the registration state and the provider on an idle answer; the app reads them | sol | S | size:S, risk:high | the verb's repair is back at 69c83078 (18 Nov): the four points hold by the writer's tests (a 100-year bound shared with the scheduler; answered before the journal starts; no stray warning; bare refusal lines); Codex's one yes or no is REV2-CX-M09-T21. The rest of the task is todo |
| M09-T22 | Fleet line: the two older fixture writers and the unused generic redeem are test-only or removed | sol | S | size:S, risk:high | todo (after the Fleet branches are merged into the line; from the notes of `.plan/work/REV2-CX-M09-T11/findings.md`) |
| M09-T23 | Two source take-over tests fail on the Fleet branch in a whole run | sol | S | size:S, risk:high | done at 14cb53e8 (18 Nov; on the Fleet app branch): not a Fleet commit but this Mac's state. The test harness piped a 5.3 KB script into `sh -s`; the script exits early, and when the Mac is short of pipe memory a new pipe holds 512 bytes, so the write ended in a broken pipe instead of the exit status. The harness now writes the script to a file first; no assertion and no take-over code changed. 41 of 41 with pipe memory held; live use sends the script over ssh and is not affected |
| M09-T24 | The other `setup-fleet` verbs print their refusals in the contracted form, so the app can read them | sol | S | size:S, risk:high | done (branch, merged into the Fleet line at cf00ee13; DEC-244) |

## Acceptance criteria
### M09-T01 Prove decryption of the real TeslaMate token row (no Tesla traffic) and record the decrypt module's provenance
- Design reference: task T-A0 in `.plan/work/PLAN-TOKEN-ONBOARDING/design.md`.
- An ignored integration test reads the row's two bytea values and the key from file paths given by environment variables (files under $TMPDIR, mode 0600). It reports only booleans: envelope parsed, both values authenticated, token grammar passed, issuer pinned, and whether the access token's client claim matches the owner client if present.
- It prints no token, key, fingerprint or claim value.
- The module doc comment records that the layout follows the Cloak library's published AES-GCM V1 ciphertext format and that the key derivation was confirmed against a real row; no TeslaMate source was opened.
- The lead runs it once with TeslaMate on the VPS stopped under DEC-170, deletes the files afterwards, and writes a receipt under ~/dev/machine/records/teslatlas/. Nothing is sent to Tesla and nothing is written to the source.
- If authentication fails, the receipt says so and feature A switches to the sign-in fallback (design A.1).
- repo: hub
- verify: `TESATLAS_SOURCE_TOKEN_PROOF_BUNDLE=<private bundle path> cargo test --locked --lib source_token_envelope -- --include-ignored` (the ignored test `real_source_row_decrypts` inside the module reads one bundle file; corrected 16 November to match what was built)
- files: hub/tests/source_token_live_row.rs (new); hub/src/auth/source_token_envelope.rs (module doc comment only)

### M09-T02 Admit the taken-over origin and add the single takeover writer
- Design reference: task T-A1 in `.plan/work/PLAN-TOKEN-ONBOARDING/design.md`.
- admit_stored_origin admits source_token only on owner_api with owner hub; source_token with owner external, or on fleet_api, stays source_credential_disabled; hub_login behaviour unchanged.
- New EntryProvenance::SourceTakeover is the only provenance that may write origin source_token, and it may write nothing else. It requires owner_api, owner hub and ReplacePolicy::OnlyIfEmpty.
- The spent-token check and the opaque-fence FreshSignInRequired rule apply to SourceTakeover.
- CredentialVault::store_source_takeover is the only release caller. It derives expires_at from the access token's JWT exp, sets next_refresh_at to now, and clamps an expired access token so refresh comes first, while satisfying the schema CHECKs.
- A refresh of a taken-over pair under a stub endpoint persists a successor that keeps origin source_token, fences the old refresh token, and a later takeover of that old token is refused as refresh_token_spent.
- Tests named source_takeover_*; the existing source_credential_disabled tests updated only for the one newly admitted case.
- repo: hub
- verify: `cargo test --locked --lib source_`
- files: hub/src/auth/credential_vault.rs; hub/src/auth/credential_vault/types.rs; hub/src/storage/db/credential_pairs.rs; hub/src/auth/credential_sign_in/messages.rs; plus the tests and fixtures of the same modules that pin the old refusal: `src/auth/credential_vault/fixtures.rs`, `src/auth/credential_vault/tests.rs`, `src/auth/credential_sign_in/tests.rs`, `src/auth/credentials/refresh_tests.rs`, `src/storage/db/tests/g24_m2_s.rs` (16 November: widened inside the same module owner; refused non-hub_login fixture rows go through the existing test-only insert)

### M09-T03 Read and decrypt the single private.tokens row with a separate read-only connection
- Design reference: task T-A2 in `.plan/work/PLAN-TOKEN-ONBOARDING/design.md`.
- Uses ReadOnlySource and the existing read-only snapshot preparation (repeatable read, read only, statement timeout). It never writes, and is separate from the history import connection and witness, which are unchanged.
- Refuses source_still_running when pg_stat_activity shows any other client backend on the current database, before the token row is read.
- Requires exactly one row; refuses on missing or extra rows; enforces MAX_SOURCE_TOKEN_CIPHERTEXT_BYTES before decrypting.
- Decrypts with decrypt_legacy_owner_tokens. Tag failure maps to source_token_key_mismatch; grammar or issuer failure maps to source_token_invalid.
- Key, password and plaintext are held in zeroising buffers; Debug and error texts contain no secret.
- Tests named source_token_row_* cover the SQL text, the decision rules and the error mapping with fakes.
- repo: hub
- verify: `cargo test --locked --lib source_token_row`
- files: hub/src/import/source_db/token_row.rs (new); hub/src/import/source_db/mod.rs (module line only)

### M09-T04 Operator verb take-over-source-token
- Design reference: task T-A3 in `.plan/work/PLAN-TOKEN-ONBOARDING/design.md`. Depends on: M09-T02, M09-T03.
- The verb takes --source and the required --accept-source-stopped. Stdin carries exactly postgresPassword and encryptionKey; any other key, or a token-named key, is refused before any connection.
- Routed as Route::Import under the data-folder lifetime lock; refused while the Hub service runs.
- Prints one JSON report (status, origin, firstRefresh next_window, sourceSessionsSeen, sourceNeverMutated true) with no secret material.
- The refusal codes slot_occupied, fresh_sign_in_required, refresh_token_spent, source_still_running, source_token_key_mismatch and source_token_invalid reach the operator unchanged.
- migrate still refuses every key and token input exactly as today; setup still refuses token keys.
- Car discovery works for a taken-over login exactly as for the Hub's own sign-in (same slot, same refresher), with a test; it still refuses every other origin.
- repo: hub
- verify: `cargo test --locked --test cli_admission`
- files: hub/src/runtime/operator/cli.rs; hub/src/runtime/operator/admission.rs; hub/src/application/main/dispatch.rs; hub/src/application/main/source_takeover.rs (new); hub/tests/cli_admission.rs; and (16 November, second widening, same feature) `src/auth/credential_vault/entry.rs` and `src/auth/credential_vault.rs` (a public take-over entry point for the binary and the removal of the dead-code expectation on the writer), `src/auth/credential_sign_in/discovery_tests.rs`

### M09-T05 Mac app migration path with stop check, key entry, takeover step and new finish copy
- Design reference: task T-A4 in `.plan/work/PLAN-TOKEN-ONBOARDING/design.md`.
- Before the import, the migration path checks over the existing SSH and Docker route that the TeslaMate container is stopped and blocks until it is.
- The encryption key is a secure field passed on stdin to take-over-source-token and never stored, logged or kept after the call (or read over SSH if owner question 1 says so).
- After a successful import the takeover runs. On failure the page offers Retry and Sign in with Tesla instead (the existing legacy page); a failed takeover never undoes the import.
- The finish page carries the design A.2 copy (never start TeslaMate again; how to go back), and the acknowledgement becomes "I will keep TeslaMate stopped".
- Status shows "Taken over from TeslaMate; first refresh at the next window" until the first refresh.
- Tests use the fake runner against the M09-T04 contract.
- repo: hub
- verify: `scripts/test-macos-appkit-focused.sh SourceTakeoverFlowTests`
- files: hub/macos/TeslatlasHubApp/TeslatlasHubApp/{OnboardingWindowController.swift,HubController.swift,SourceDiscovery.swift,Resources/en.lproj/Localizable.strings}; hub/macos/TeslatlasHubApp/TeslatlasHubAppTests/SourceTakeoverFlowTests.swift (new)

### M09-T06 Docs for the takeover (security model, collection windows and paths, migration guide)
- Design reference: task T-A5 in `.plan/work/PLAN-TOKEN-ONBOARDING/design.md`.
- Every statement listed in design section C for these files is rewritten to the DEC-172 behaviour: takeover only at migration with TeslaMate stopped; the Hub becomes sole refresher; first refresh in a window; how to go back.
- The ENCRYPTION_KEY line is checked against TeslaMate's public documentation page (lead, with network) and cited as such.
- No old product spelling in new prose; UK English; no em dashes.
- repo: hub
- verify: `rg -n "never reads, stores, loads or refreshes a token held by another application|never reads a token held by the source application|preserve-existing-credentials" hub/docs (expect no match)`
- files: hub/docs/architecture/security-model.md; hub/docs/operations/collection-windows.md; hub/docs/guides/collection-paths.md; hub/docs/releases/migration.md; hub/docs/releases/changelog.md

### M09-T07 Live takeover acceptance on the owner's account
- Design reference: task T-A6 in `.plan/work/PLAN-TOKEN-ONBOARDING/design.md`. Depends on: M09-T01, M09-T04, M09-T05.
- Runs only when owner question 2 allows it.
- Order: sign out of the Hub's own login, stop TeslaMate (and disarm its armed restart, or follow G's answer), import, take over, open a window.
- The first refresh succeeds, the generation advances, collection runs, and status shows origin source_token.
- The receipt contains no secret, address or coordinate.
- repo: hub
- verify: `teslatlas-hub --config <owner config> status (credential origin source_token, refresh generation advanced) recorded in the receipt`
- files: ~/dev/machine/records/teslatlas/hub-evidence/takeover/ (receipt only)

### M09-T08 Un-park Fleet admission and egress for the Hub's own Fleet grant
- Design reference: task T-B1 in `.plan/work/PLAN-TOKEN-ONBOARDING/design.md`. Depends on: M09-T02.
- A one-shot upgrade barrier records any fleet_api row present before this version as blocked; it is never admitted and stays on the purge path.
- After the barrier, fleet_oauth with owner hub on fleet_api is admitted. A Fleet-slot write with Supplied provenance is refused, so only store_hub_grant and the refresh successor write it.
- gate.rs no longer refuses Provider::Fleet; Fleet sends still need an open window and stop at its deadline.
- Tests named fleet_admission_* cover the barrier, admission, Supplied refusal and window gating.
- repo: hub
- verify: `cargo test --locked --lib fleet_admission`
- files: hub/src/auth/credential_vault.rs; hub/src/storage/db/credential_pairs.rs; hub/src/auth/credential_migration.rs; hub/src/collection/window/gate.rs

### M09-T09 Fleet sign-in route: setup-fleet begin and redeem through the service
- Design reference: task T-B2 in `.plan/work/PLAN-TOKEN-ONBOARDING/design.md`. Depends on: M09-T04, M09-T08, M09-T10.
- setup-fleet routes to the service. Begin returns the regional authorise URL and binding. Redeem reads exactly code, redirectUri, clientId, clientSecret and region, exchanges through SignInSettings::fleet and stores through store_hub_grant.
- The client secret is zeroised after the exchange and registration and never stored. Token-named keys are refused before any secret is read.
- The exchange is window-gated (window_closed outside a window). configure-fleet-telemetry stays refused with the new text.
- Vehicle discovery runs after a successful Fleet sign-in inside the window. A Fleet-configured Hub refuses vehicle commands exactly as Legacy does.
- Tests named fleet_sign_in_* plus updated cli_admission cases.
- repo: hub
- verify: `cargo test --locked --lib fleet_sign_in`
- files: hub/src/runtime/operator/cli.rs; hub/src/runtime/operator/admission.rs; hub/src/application/main/dispatch.rs; hub/src/auth/credential_sign_in/{protocol.rs,exchange.rs,status.rs}; hub/src/auth/fleet_credentials.rs; hub/tests/cli_admission.rs

### M09-T10 Fleet partner registration and command key pair (library)
- Design reference: task T-B3 in `.plan/work/PLAN-TOKEN-ONBOARDING/design.md`.
- Generates the P-256 command key pair into data_dir/secrets with the existing key code (no new dependency) and exports the public PEM for the user. The private key is excluded from backups as today.
- Partner token by client credentials, then registration of the given domain in the given region. It asks the egress gate before every send, accepts an already-registered domain, and maps Tesla's errors (key file not found at the domain, over limit) to stable codes.
- No secret in logs or errors. Wire tests against a stub server named fleet_partner_*.
- repo: hub
- verify: `cargo test --locked --lib fleet_partner`
- files: hub/src/api/fleet_api/partner.rs (new); hub/src/auth/fleet_keys.rs (new); hub/src/api/fleet_api.rs (module line only)

### M09-T11 Revive the parked Fleet tests and close the two Fleet witness gaps
- Design reference: task T-B4 in `.plan/work/PLAN-TOKEN-ONBOARDING/design.md`. Depends on: M09-T08.
- No test is ignored with the reason 'M02-T02 parks Fleet', G-DIAGNOSTIC-FLEET-WITNESS or G-FLEET-PREFLIGHT-WITNESS.
- Fixtures seed Fleet rows through the own-grant path.
- Tests that need telemetry push or vehicle commands carry a new ignore reason naming the out-of-scope ruling.
- The doctor reports fleetCollectionScopes from a recorded scope witness instead of failing on every Fleet Hub.
- repo: hub
- verify: `cargo test --locked --lib fleet`
- files: hub/src/auth/fleet_credentials/tests.rs; hub/src/collection/collector/**/*test*.rs; hub/src/runtime/diagnostics.rs; hub/src/runtime/diagnostics/readiness_tests.rs; hub/src/platform/macos_launch_agent/tests.rs; hub/src/api/server/tests/readiness.rs; hub/src/application/main/readiness_cli_tests.rs; Fleet test fixtures

### M09-T12 Mac app Fleet onboarding: prerequisites, sign-in, public key, consent
- Design reference: task T-B5 in `.plan/work/PLAN-TOKEN-ONBOARDING/design.md`. Depends on: M09-T05.
- The token-paste form is gone. The Fleet route shows the prerequisites checklist, the fields (client secret secure, never stored), Save public key, Sign in with Tesla, and a consent sheet with cadence, price and monthly cap before polling starts.
- The auth window matches the user's registered redirect URI exactly and cancels that navigation; the Owner sign-in keeps tesla://auth/callback.
- Owner sign-in stays first and the default. The Fleet card copy says it needs your own Tesla developer application and a domain.
- The status row, provider_parked copy and Use Fleet API menu are updated; English strings added, other languages fall back.
- Tests use the fake runner against the contract in `.plan/work/M09-T19a/interface.md` (the repaired service, DEC-196): preflight states, `setup-fleet begin`, the redeem with its binding, `public-key --output`, `register`, `discover`, `activate`. The consent sheet is the step before `activate`; nothing is polled before it. From DEC-222: the cost consent comes before the Tesla sign-in, because the sign-in's redeem makes a list request that Tesla bills; the last page shows the car and runs `activate`; acceptance is kept as a consent record without any secret, and a Fleet configuration or an interval above zero is never evidence of consent.
- Started on 17 November 2026 on a branch cut from the Fleet line (b7057977), beside the service follow-up, because the two touch disjoint files (DEC-188, DEC-196).
- repo: hub
- verify: `scripts/test-macos-appkit-focused.sh FleetSignInFlowTests`
- files: hub/macos/TesatlasHubApp/TesatlasHubApp/{OnboardingWindowController.swift,HubController.swift,TeslaAuthWindowController.swift,HubDiagnosticsPresentation.swift,MainWindowController.swift,Resources/en.lproj/Localizable.strings}; hub/macos/TesatlasHubApp/TesatlasHubAppTests/FleetSignInFlowTests.swift (new); replaced fake-runner Fleet tests (FleetOnboardingRecoveryTests.swift, OnboardingWindowControllerEntryTests.swift Fleet cases)

### M09-T13 Docs for Fleet polling with the user's own application
- Design reference: task T-B6 in `.plan/work/PLAN-TOKEN-ONBOARDING/design.md`.
- fleet-setup.md describes the shipped flow: prerequisites, public key file, Hub-run registration, sign-in, consent, polling only. The manual shell exchange and token paste route are removed.
- collection-paths.md no longer claims anything not built; push telemetry is marked not offered.
- repo: hub
- verify: `rg -n "Fleet setup is not available in this beta|Fleet stays parked|setup-fleet --all-vehicles" hub/docs (expect no match)`
- files: hub/docs/guides/fleet-setup.md; hub/docs/guides/collection-paths.md (Fleet section); hub/docs/operations/collection-windows.md (Fleet lines 202, 304)

### M09-T14 Pilot Fleet sign-in and polling on the owner's own registration
- Design reference: task T-B7 in `.plan/work/PLAN-TOKEN-ONBOARDING/design.md`. Depends on: M09-T09, M09-T11, M09-T12.
- Runs only under the answer to owner question 3. With the owner's existing developer application and domain, inside a window: sign in, register (or confirm already registered), discover the car, poll within the local cap.
- The receipt records the request count and contains no secret, address or coordinate.
- repo: hub
- verify: `teslatlas-hub --config <owner config> status (provider fleet, Fleet credential ok, request counter within cap) recorded in the receipt`
- files: ~/dev/machine/records/teslatlas/hub-evidence/fleet-pilot/ (receipt only)

### M09-T15 Find the cars for a taken-over login in the first window, without a new sign-in
- Found by M09-T04 on 16 November 2026: car discovery has no caller except `setup` after a code exchange, so a user who migrates from TeslaMate and has never signed in to the Hub ends up with a login and no car configured. Depends on: M09-T04.
- After a take-over, the cars are found in the first open collection window, through the same discovery the sign-in uses, with no code exchange and no new sign-in: either the service does it itself when it holds an admitted login and no car, or the smallest operator path that the Mac app can call (the existing "retry finding cars" path extended to a taken-over login). The writer picks the smaller one and says why.
- Discovery still refuses every origin other than the Hub's own sign-in and the take-over on the owner slot with the Hub as refresher; it never runs outside a window; it never sends a vehicle command.
- A Hub that already has its cars configured is left exactly as it is.
- The Mac app's migration finish page (M09-T05) says what happens: the cars appear once the first window opens.
- repo: hub
- verify: `cargo test --locked --lib credential_sign_in && cargo test --locked --test cli_admission`
- files: `src/auth/credential_sign_in/**`, `src/runtime/operator/channel.rs`, `src/runtime/operator/authority.rs`, `src/runtime/operator/cli.rs`, `src/application/main/dispatch.rs`, the collector start path that would trigger it, and their tests


### M09-T16 Repair the take-over path after its review, service side
- The one review of the take-over path (`.plan/work/REV-AS-M09-TAKEOVER/findings.md`, GPT-6 Astra, 17 November 2026) found five blocking points. B1 was the lead's wrong description of the envelope order in the review brief; the code matches the public format and the real row, and gains an independently made test vector. B3 (a committed take-over reported as absent), B4 (a stale signed-out state blocks a taken-over login from starting), B5 (the first refresh described from a clock comparison) and the service part of B2 (no sign-in route for a Hub with imported history and no login) are fixed here.
- The interface with the Mac app is written down in `.plan/work/M09-T16/interface.md`: `refreshProgress` in the status, the `already_taken_over` answer of the verb, and the sign-in route.
- Brief: `.plan/work/briefs/M09-T16-takeover-repair-service.md`. One yes or no from the reviewer follows.
- repo: hub
- verify: `cargo test --locked --test cli_admission && cargo test --locked --lib source_takeover`
- files: `src/auth/source_token_envelope.rs`, `src/application/main/source_takeover.rs`, `src/storage/db/credential_pairs.rs`, `src/auth/credential_vault.rs`, `src/platform/macos_launch_agent.rs`, `src/auth/credential_sign_in/status.rs` and their tests

### M09-T17 Repair the take-over path after its review, Mac app side
- From the same review: the app sides of B2, B3 and B5, and S1 (discovery cannot find an already stopped source), S2 (retry and restart lose the take-over step) and S3 (the key field and the app's copies of the key).
- Brief: `.plan/work/briefs/M09-T17-takeover-repair-app.md`. Written by Codex, so its yes or no comes from a Claude reviewer.
- repo: hub
- verify: `scripts/test-macos-appkit-focused.sh SourceTakeoverFlowTests`
- files: `macos/TesatlasHubApp/TesatlasHubApp/HubController.swift`, `OnboardingWindowController.swift`, `SourceDiscovery.swift`, `macos/TesatlasHubApp/TesatlasHubAppTests/SourceTakeoverFlowTests.swift`

### M09-T18 Fleet partner registration and public key through the service
- Found by M09-T09 on 17 November 2026: the partner registration and key library (M09-T10, design task T-B3) has no caller, and the sign-in's five-key redeem carries no domain. Depends on: M09-T09, M09-T10. The Mac app's Fleet onboarding (M09-T12) calls these verbs in its prerequisites and "Save public key" steps.
- A verb exports the Hub's Fleet public key as PEM to a path the user names, creating the key pair on first use through the library. Nothing secret is printed; the private key never leaves the secrets directory and stays out of backups, as the library already ensures.
- A verb registers the user's domain in the user's region. It reads exactly clientId, clientSecret, domain and region on standard input, and refuses any token-named key before a value is read. It is window-gated (window_closed outside a window), obtains the partner token and registers through the library, and is idempotent (a domain already registered is success). It refuses clearly when the key file cannot be fetched at the domain or does not match the Hub's key. The client secret is wiped after use and never stored.
- Both verbs go through the running service, as setup-fleet does. No vehicle command and no telemetry configuration is added.
- Tests named fleet_partner_* plus cli_admission cases.
- repo: hub
- verify: `cargo test --locked --lib fleet_partner && cargo test --locked --test cli_admission`
- files: hub/src/runtime/operator/cli.rs; hub/src/runtime/operator/admission.rs; hub/src/application/main/dispatch.rs; hub/src/api/fleet_api/partner.rs; hub/src/auth/fleet_credentials.rs; hub/tests/cli_admission.rs

### M09-T19 Repair the Fleet lane after its two reviews
- The reviews: `.plan/work/REV-AS-M09-FLEET/findings.md` (six blocking, four should-fix) and `.plan/work/REV-CL-M09-T10/findings.md` (two blocking, eight should-fix). Rulings and the full task: `.plan/work/briefs/M09-T19-fleet-repair.md` (DEC-187).
- Every vehicle action is refused before any send, for both providers, proved against a running service inside an open window. No telemetry or command-proxy send can happen. A half-finished or signed-out Fleet Hub can be started and finished. A redeem does not switch collection on; a separate step after consent does. The redeem carries its begin's binding. Scopes are checked before a login is replaced. The public-key export cannot overwrite the Hub's own files. Secrets are wiped on every path. The library excludes its folder from Time Machine before writing the key, confirms a registration by reading the key back, and writes the key safely against a crash.
- The contract for the Mac app's Fleet screens is written to `.plan/work/M09-T19/interface.md`.
- repo: hub
- verify: `cargo test --locked --lib fleet_ && cargo test --locked --test cli_admission`
- files: the Fleet service code (`src/api/fleet_api/**`, `src/auth/fleet_credentials.rs`, `src/auth/fleet_keys.rs`, `src/auth/credential_sign_in/**`, `src/collection/collector/fleet_*`, `src/application/main/control.rs`, `dispatch.rs`, `src/runtime/operator/**`, `src/runtime/config.rs`, `src/platform/macos_launch_agent.rs`) and their tests

### M09-T20 The take-over line passes the whole suite before it lands
- The first full run of the take-over line on main (`int/M09-takeover` 937cc004, 17 November 2026): compile, Clippy and the repository gates pass; `cargo test` 3,962 passed and 2 failed; the AppKit classes 262 passed and 1 failed. The failures: the import's guard test objects to the take-over's token reader naming the source token table; an end-to-end test stops on a Unix socket path that is too long (probably the long checkout path); the Delete final message test fails after the rename's repair on main.
- The guard keeps its meaning for the import, with the take-over reader as the one named exception made safe by further checks. The other two are fixed or explained. Then the full `cargo test` and the AppKit classes pass. Brief: `.plan/work/briefs/M09-T20-takeover-integration.md`.
- repo: hub
- verify: `cargo test --locked --no-fail-fast`
- files: the guard test and what it needs, `tests/tls_import_e2e.rs` if needed, the delete message and its test

### M09-T21 The service reports its Fleet figures in effect, the registration state and the provider on an idle answer
- From the review of the Fleet screens (DEC-222, note 3) and `.plan/work/M09-T12/needs-from-service.md`: the consent page states the polling cadence, the price and the monthly cap, and until this task the app reads them from the configuration or refuses.
- A read-only answer of the service gives the cadence in effect for every polling class, the price per request class and the monthly cap in effect, the registration state (domain and region, no secret) and the provider on an `idle` preflight answer; the contract in `.plan/work/M09-T19a/interface.md` describes it.
- The app's consent page, its registration step and its fresh-Hub check read that answer; the app's own copies of the figures and its read of the configuration for them are removed. A changed figure asks for consent again (the consent record of DEC-222).
- repo: hub
- verify: `cargo test --locked --lib fleet` and `scripts/test-macos-appkit-focused.sh FleetSignInFlowTests` (day lane)
- files: hub/src/application/main/dispatch.rs (the answer), hub/src/runtime/config.rs (read only), hub/macos/TesatlasHubApp/TesatlasHubApp/{OnboardingWindowController.swift,HubController.swift} (the Fleet parts) and their tests

### M09-T19c The Fleet line takes main 7a6e17b5
- Main does not merge cleanly into the Fleet line: `src/collection/collector/fleet_setup.rs`, `src/collection/collector/tests/runtime_and_setup.rs` and `src/platform/macos_launch_agent/tests.rs` conflict, chiefly because both lines implemented the refusal of vehicle actions.
- A true merge of 7a6e17b5 into task/M09-T19a-fleet-repair-service in which both sides hold: one implementation of each shared rule with main's codes and words, every test of both sides kept, the Fleet waiting states decided by main's bounded start admission, no direct system sound call in app sources.
- One yes or no by the other vendor on the conflict resolution.
- repo: hub
- verify: `cargo test --locked --lib fleet` and `macos_launch_agent` (day lane), Clippy, the four gates
- files: the three conflicted files, and only what the merge needs elsewhere (named in `.plan/work/M09-T19a/merge-main.md`)

### M09-T22 Fleet line: the two older fixture writers and the unused generic redeem are test-only or removed
- From the yes on M09-T11 (notes 1 and 2): `seed_own_fleet_grant` and `seed_migration_for_test` are compiled under `debug_assertions`, so a debug build of the library can make a Fleet login without the scope check; the public `SignInAttempt::redeem` can store a Fleet grant without the scope check and has no caller in the service. Neither is reachable in the shipped release build.
- Both fixture writers are compiled only for tests or the test-doubles feature, as the own-grant writer is since M09-T11. The generic redeem is removed, or made test-only if a test needs it; no public interface of the library can store a Fleet grant without the scope check.
- repo: hub
- verify: `cargo test --locked --lib fleet` and `credential_sign_in` (day lane), Clippy, the four gates
- files: hub/src/auth/credential_vault/{fixtures.rs,entry.rs}, hub/src/auth/credential_sign_in.rs, hub/src/auth/credential_sign_in/protocol.rs and their tests

### M09-T23 Two source take-over tests fail on the Fleet branch in a whole run
- On task/M09-T12-fleet-app at 0e98f050 a run of every app test class (958 tests) fails `SourceDiscoveryHarnessTests.testOldIdentityWithoutShapeCannotBecomeCandidate` and `SourceTakeoverFlowTests.testInitialDiscoveryFindsStoppedSourceAndRefusesNoneOrAmbiguity`; both pass in whole runs on main's app code.
- The cause is named (a commit of the branch, an order or leftover dependency, or a dependency on this Mac) and fixed where the fault is; no assertion of the take-over tests is weakened.
- Both tests pass alone and in a run of every class on the branch.
- repo: hub
- verify: `nice -n 12 scripts/test-macos-appkit-focused.sh SourceDiscoveryHarnessTests SourceTakeoverFlowTests` (lane, owner at the Mac), then every class
- files: the app's sources and tests under `macos/TesatlasHubApp/`

### M09-T24 The other `setup-fleet` verbs print their refusals in the contracted form
- Found in the repair of M09-T21: sections 1 and 11 of `.plan/work/M09-T19a/interface.md` say a refusal is the bare line `<code>: <text>` on standard error, and the app's `HubFleetRefusal.parse` reads that form. Every `setup-fleet` verb except `figures` prints the binary's name first (`tesatlas-hub: <code>: <text>`), so with the real service the app cannot read the code and shows the raw text for each of their refusals. The app's tests use a fake runner and did not see it.
- Every `setup-fleet` verb prints the contracted line; a command-line test asserts the whole standard error line for each refusal code of each verb. One test in the app's suite reads the refusal lines that the built binary really prints (captured as fixtures by the command-line test), so the two sides cannot drift apart again.
- repo: hub
- verify: `cargo test --locked --test cli_admission` and the app's Fleet classes (lane, owner at the Mac)
- files: `src/application/main/control.rs`, `src/application/main/dispatch.rs`, `tests/cli_admission.rs`, the app's Fleet refusal tests
