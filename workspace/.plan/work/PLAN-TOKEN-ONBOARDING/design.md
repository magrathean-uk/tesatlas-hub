# Design for DEC-172: taking over the TeslaMate token at migration, and Fleet plus Legacy sign-in for new users

Hub at main 172de47. This design was written read-only: nothing was built or run, and no secret was read. Every code claim below was checked against the files cited. Folder this design belongs in: `.plan/work/PLAN-TOKEN-ONBOARDING/` (it does not exist yet; the lead creates it).

## 0. Facts this design builds on (checked)

- The load gate admits exactly one case: origin `hub_login`, slot `owner_api`, owner `hub`. Every other origin is refused as `source_credential_disabled`, and a missing origin as `unknown_origin` (`src/auth/credential_vault.rs:93-108`).
- Write gate (`src/storage/db/credential_pairs.rs:874-934`):
  - The provenance enum has only `Supplied` and `HubGrant` (`:366-372`).
  - A `hub_login` pair without `HubGrant` is refused (`:911-912`).
  - The spent-token check runs for every write (`:916-918`).
  - `Supplied` plus any opaque legacy fence returns `FreshSignInRequired` (`:919-924`).
- The schema already allows origin `source_token` with refresh owner `hub` on the owner slot. The Fleet slot must carry `fleet_oauth` (`src/storage/db/schema_floor.sql:1090-1117`), so neither feature needs a schema change.
- A refresh successor must keep the stored origin (`credential_pairs.rs:1149-1194`, check at `+55`). A taken-over chain therefore stays labelled `source_token` after each Hub refresh.
- The decrypt module `src/auth/source_token_envelope.rs:39-50, 95-140`:
  - Envelope layout: type 1, tag-length byte, tag text, 12-byte IV, 16-byte authentication tag, ciphertext. The key is SHA-256 of the raw key bytes; associated data is `AES256GCM`.
  - It has no release caller.
  - It was written before the DEC-070 rule (history starts at a2b84310, 17 August 2026), and its provenance is not recorded.
- Fleet is refused in four independent places:
  - the load gate above;
  - the egress gate `src/collection/window/gate.rs:191-193` (`ProviderParked`);
  - the operator routing `src/runtime/operator/admission.rs:100-102`;
  - the write refusals in `src/auth/fleet_credentials.rs:131-140` and `src/auth/credential_sign_in/entries.rs`.
- The owner sign-in exchange asks the egress gate before sending (`src/auth/credential_sign_in/exchange.rs:307`), so it needs an open window.
- The migrate command refuses key and token inputs before opening anything (`src/application/main/migration.rs:150-162`). The clap verb has no such flags (`src/runtime/operator/cli.rs:486-520`).
- `sign-out` exists (`cli.rs:190-191`), so the owner slot can be emptied without a new verb.
- Mac app:
  - The migration path never visits the provider or sign-in pages (`OnboardingWindowController.swift:83-140`).
  - The finish page asks for the acknowledgement "I have disabled Tesla access in the source application..." (`:1390`, `en.lproj/Localizable.strings:400`).
  - The auth window recognises only `tesla://auth/callback` (`TeslaAuthWindowController.swift:55, 88-92`).

## A. Taking over the TeslaMate token at migration

### A.1 Reading the token without opening TeslaMate's source

What the database schema and public documentation give:

- **Where the token is.** One row in `private.tokens` with `access` and `refresh` stored as bytea (<private-server-notes>). Two rows stop TeslaMate.
- **That the row is encrypted under the user's `ENCRYPTION_KEY`.** This comes from the owner's notes and TeslaMate's public documentation. T-A5 re-reads that documentation page, because the surveys could not fetch it.
- **The envelope byte layout.** This is the published ciphertext format of the Cloak library, a separate public library, not TeslaMate source. T-A0 records this as the module's provenance, and the reviewer checks the module against Cloak's public documentation.

What they do not give:

- how TeslaMate turns `ENCRYPTION_KEY` into the 32-byte cipher key (the Hub assumes SHA-256 of the raw string);
- the exact plaintext form (the Hub assumes bare UTF-8 token text).

**Why this is still decidable without the source.** AES-GCM is authenticated: a wrong key derivation fails the tag check every time, and a right one passes every time. The decrypted text must then pass the Hub's existing token grammar and issuer pin (`src/auth/legacy_auth/endpoint.rs:185-260`). One run against the owner's real row (T-A0) therefore settles the assumption without reading any TeslaMate code. The run sends no Tesla traffic and spends nothing, so TeslaMate can be started again afterwards.

**If T-A0 fails**, the Hub cannot decrypt the row without knowledge only TeslaMate's source holds. Feature A then becomes: import history, then one Owner sign-in in the Hub at the end of migration. That path is already built and was shown to refresh on 16 November. The lead takes that back to G as a change to DEC-172 point 1.

A pasted refresh token is not offered as a fallback, for two reasons:
- it reopens the operator-input door that the guard closes;
- TeslaMate does not show the token to its user anyway.

### A.2 The flow, from the user's point of view (Mac app, migration path)

1. **Stop TeslaMate.**
   - The page says: stop TeslaMate and its dashboards; the Hub will take over its Tesla login.
   - The app checks over its existing SSH and Docker path that the TeslaMate container is not running. It refuses to continue while it is.
2. **Supply what the Hub needs.**
   - The database facts the app already discovers (user, password, database name; `SourceDeploymentFacts.swift:9-12`).
   - The TeslaMate encryption key, pasted once into a secure field. It is passed on stdin and never stored or logged. Whether the app may instead read the key over SSH is owner question 1.
3. **History import.** Unchanged `migrate` (cutover mode). It still never inspects credentials, and its status JSON fields stay true.
4. **Token takeover.**
   - A new step runs the new verb `take-over-source-token`.
   - The Hub opens its own read-only connection with the TeslaMate database role, separate from the import, and proves no other session is connected to that database.
   - It reads the single row, decrypts it, and writes it into the owner slot as origin `source_token`, refresh owner `hub`. It sends nothing to Tesla.
5. **First refresh.**
   - The pair is written due for refresh immediately. Expiry comes from the access token's JWT `exp`; an already-expired access token is clamped so the refresh comes first.
   - The Hub's first refresh happens at the start of the next collection window. From then on the Hub alone holds the live chain.
   - Until then, status shows "Taken over from TeslaMate; first refresh at the next window". The time an unused refresh token stays valid is not documented in the code or records, so the page advises opening a window soon.
6. **Finish page** (replaces the current acknowledgement):
   - "Hub now holds your Tesla login. Do not start TeslaMate again: after Hub's first refresh its stored login no longer works, and running both on one login can lock you out."
   - The required checkbox becomes "I will keep TeslaMate stopped".
   - **Going back:**
     - Before the first Hub refresh: sign out in Hub, then start TeslaMate. Its token is still valid.
     - After the first Hub refresh: sign out in Hub, start TeslaMate and sign it in again with its own sign-in page.
     - The Hub never writes to TeslaMate's database and never exports a token.

### A.3 CLI contract: `take-over-source-token`

- **Arguments:** `--source <password-free PostgreSQL URL>` and `--accept-source-stopped` (required, in the style of `--accept-schema-evidence`). Stdin carries one JSON object with exactly `postgresPassword` and `encryptionKey`. Any other key, including any key containing "token", is refused as `setup_input_invalid` or `source_credential_disabled`.
- **Routing:** `Route::Import` with the data-folder lifetime lock (`admission.rs:118-131`), so the service is stopped and cannot refresh at the same time.
- **Reading:**
  - Repeatable-read, read-only transaction with a statement timeout, reusing `ReadOnlySource` and `prepare_read_only_snapshot`.
  - It checks `SELECT count(*) FROM pg_stat_activity WHERE datname = current_database() AND pid <> pg_backend_pid() AND backend_type = 'client backend'` equals 0; otherwise `source_still_running`.
  - It requires exactly one row in `private.tokens`; otherwise `source_token_row_missing` or `source_token_rows_ambiguous`.
  - Each value must fit within `MAX_SOURCE_TOKEN_CIPHERTEXT_BYTES`.
- **Decrypting:** `decrypt_legacy_owner_tokens`. A tag failure returns `source_token_key_mismatch`; failing the grammar or issuer pin returns `source_token_invalid`.
- **Secrets handling:** key, password and plaintext are zeroised and never logged.
- **Output:** one JSON report: `status` ("taken_over"), `origin` ("source_token"), `firstRefresh` ("next_window"), `sourceSessionsSeen` (0), `sourceNeverMutated` (true). It contains no token, fingerprint or key material.
- **The history import role stays as it is.** The import witness that refuses USAGE on `private` (`src/import/source_db/reader/diagnostics.rs:440, 469`) is unchanged.

### A.4 What the token guard admits, and what it still refuses

Admitted, in one place: `admit_stored_origin` accepts origin `source_token` on slot `owner_api` with owner `hub`, in addition to today's `hub_login` case. Every projection that reuses the gate follows automatically:
- status (`credential_sign_in/status.rs:86`);
- the LaunchAgent install check;
- the purge inventory.

Write gate, new rules:
- A new provenance `EntryProvenance::SourceTakeover` is the only way to write origin `source_token`, the mirror of the `hub_login` rule at `:911`.
- `SourceTakeover` is valid only for `source_token` on `owner_api` with owner `hub`, under `ReplacePolicy::OnlyIfEmpty`.
- The spent-token check applies.
- The opaque-fence rule applies to `SourceTakeover` as well, so an upgraded store with opaque fences returns `fresh_sign_in_required` and the app offers the Owner sign-in.

There is one release writer, `CredentialVault::store_source_takeover`, called only from the new verb. The single-use rotation, the receipt written before each send, the unresolved-attempt stop and the refresh fence stay as they are.

Still refused:
- token keys on `setup`;
- `migrate` key and token flags;
- `entries.rs` direct, provider and pasted tokens (the `Prepared*` types stay uninhabited);
- `source_token` with owner `external`, or on the Fleet slot;
- `source_token` written through `Supplied` (including the debug-only `store_supplied_entry`);
- a takeover into an occupied owner slot (`slot_occupied`: "Hub already has its own login; sign out first if you want to take over TeslaMate's");
- spent, malformed or foreign-issuer tokens;
- any Tesla send outside a window;
- any write to the source database.

### A.5 Atomicity and failure paths

| Situation | Result | What the user is offered |
|---|---|---|
| TeslaMate still running | Refused before the row is read: the app's container check, then the Hub's session check | Stop it; retry |
| Wrong encryption key or unexpected format | `source_token_key_mismatch` or `source_token_invalid`; nothing written | Re-enter the key, or sign in with Tesla instead |
| Import succeeded, takeover failed | History stays imported; the owner slot stays empty; TeslaMate's token is untouched | Retry the takeover alone (the verb is separate), or sign in; TeslaMate can be restarted safely |
| Takeover succeeded, first refresh rejected (for example TeslaMate was started and refreshed first) | Existing behaviour (`refresh_reuse`): refreshing stops, re-login state | Owner sign-in in the Hub |
| Refresh outcome unknown | Existing unresolved receipt: refreshing stops, re-login state | Owner sign-in |
| Crash during the write | One SQLite transaction; either a sealed pair exists or nothing does | Retry |
| Second run after success | `slot_occupied`. After a sign-out, the old refresh token is fenced as spent once the Hub has refreshed, so it is `refresh_token_spent` | None needed |

### A.6 Collection windows

- The takeover sends nothing to Tesla, so it may run outside a window.
- The first refresh and all collection happen only inside a window, through the unchanged egress gate.
- No change to the window rules.

### A.7 Tests

- Unit tests, `cargo test --locked --lib source_takeover`:
  - admission matrix for the gate;
  - write-gate rules (provenance pairing, occupied slot, spent, opaque fence);
  - expiry derivation and clamp;
  - the successor keeping its origin;
  - a refresh of a taken-over pair under a stub endpoint.
- Reader unit tests, `--lib source_token_row`: the session-check SQL, the row-count rules, size caps, error mapping, and redaction of the report.
- CLI admission tests: stdin key set, refusals before any secret is read, the lock, `migrate` still refusing its flags.
- Mac tests, `SourceTakeoverFlowTests`: the stop gate, the secure field never persisted, the retry and sign-in fallbacks, the finish copy.
- One ignored live-row proof (T-A0).

## B. New-user onboarding: Fleet and Legacy, each with a sign-in

### B.1 Position

- **Legacy (Owner sign-in)** already works end to end and stays the first, default card (`OnboardingWindowController.swift:843-855`). Only copy changes.
- **Fleet** is built and tested against test doubles but refused in four places. The surrounding onboarding was never built: sign-in screen, partner registration, public-key file, consent.
- Fleet can be offered **without a new owner decision** only on the model the code and the 8 October 2026 ruling already assume: each user brings their own Tesla developer application, and the Hub runs no relay. This design builds that model, with **polling only**:
  - no telemetry push, so no public inbound endpoint;
  - no vehicle commands;
  - so the AGENTS.md "no public ingress, no vehicle commands" rules hold.
- A shared project application stays out unless G chooses it (owner question 3).
- Fleet tasks run after the Legacy and takeover work. The Fleet card stays hidden behind a build-time default until T-B4 and T-B5 pass.

### B.2 What the Fleet user must bring

- A Tesla developer application with the authorisation-code grant, scopes vehicle information and location, a client id and secret, and a registered redirect URI.
- A domain the user controls, serving the Hub-generated public key at `/.well-known/appspecific/com.tesla.3p.public-key.pem` (a static file; no inbound connection to the Hub).
- A payment method and billing limit on the developer account. Polling costs money (prices hard-coded at `src/runtime/config.rs:993`). The Hub enforces a local monthly cap (default 1000 cents).

### B.3 What un-parking needs in code

1. **Admission (T-B1).**
   - Admit `fleet_oauth` with owner `hub` on `fleet_api`.
   - The comment at `credential_vault.rs:93-102` says this label once also marked supplied and migrated Fleet rows. A one-shot upgrade barrier in the credential format therefore records any `fleet_api` row that exists before the un-park as blocked: refused material on today's purge path. It is never admitted.
   - The write gate refuses a Fleet-slot write under `Supplied` provenance (the mirror of `:911`), so only `store_hub_grant` and the refresh successor can write it.
   - The egress gate drops its `ProviderParked` refusal for Fleet; Fleet stays window-gated.
   - No schema change.
2. **Sign-in route (T-B2).**
   - `setup-fleet` becomes `Route::Service`, like `setup`. It takes two steps, as the owner sign-in does:
     - **begin**: creates the binding and state, and returns the regional authorise URL with the Fleet scope (`protocol.rs:12`);
     - **redeem**: stdin JSON with exactly `code`, `redirectUri`, `clientId`, `clientSecret`, `region`. The exchange uses `SignInSettings::fleet` and `SignInAttempt::redeem` (`protocol.rs:80-256`), then `store_hub_grant`.
   - The client secret is used for the exchange and registration only, zeroised, never stored. Refresh needs no secret (`src/api/fleet_api.rs:1694`).
   - Any token-named key is refused. `configure-fleet-telemetry` stays refused, with new text: "Fleet telemetry push is not offered".
3. **Partner registration and public key (T-B3).**
   - The Hub generates the P-256 command key pair under `data_dir/secrets`, using the key code `lan-tls` already uses (no new dependency), and exports the public PEM for the user to upload.
   - Inside a window it obtains a partner token (client credentials) and registers the user's domain in the user's region.
   - It is idempotent: a domain already registered is accepted. It reports a clear error when the key file is not reachable at the domain.
4. **Tests and witnesses (T-B4).**
   - Revive the 99 tests ignored as "M02-T02 parks Fleet", repairing fixtures to seed Fleet rows through the own-grant path.
   - Close G-DIAGNOSTIC-FLEET-WITNESS (`src/runtime/diagnostics.rs:639-645`; 2 tests) and G-FLEET-PREFLIGHT-WITNESS (1 test).
   - Tests for telemetry push or commands get a new ignore reason naming the out-of-scope ruling.
5. **Mac app (T-B5).**
   - Replace the token-paste form (`fleetBody` `:856-880`, `configureFleet` `:1670-1697`, `fleetSetupInvocation` `HubController.swift:5081-5105`) with:
     - a prerequisites checklist (developer application, domain, card);
     - fields for client id, client secret (secure), region, redirect URI and domain;
     - a "Sign in with Tesla" button that reuses `TeslaAuthWindowController`, matching the user's registered redirect URI exactly and cancelling that navigation before it loads (so no page needs to exist there);
     - a "Save public key" step;
     - a consent sheet showing the polling cadence, the per-request price and the monthly cap before anything is polled.
   - Update the status row (`HubDiagnosticsPresentation.swift:360`), the `provider_parked` copy (`HubController.swift:2277`) and the "Use Fleet API" menu.
   - English strings now; the other localisations fall back to English until translated.

### B.4 Screens and CLI summary

**Screen sequence:** Welcome, then Choose (New installation / Import history). New installation goes to the Provider page:
- **Owner sign-in (recommended, default)**: the existing Sign in with Tesla page.
- **Fleet API (your own Tesla developer app, polling)**: Fleet prerequisites, Fleet details, save the public key, Sign in with Tesla, consent.

Both routes then go to Verify and Finish. Both sign-ins need an open collection window (`HubController.swift:2149`); with no window the page shows today's healthy idle notice.

**CLI:**
- `setup` (unchanged);
- `setup-fleet begin` and `setup-fleet` redeem (stdin JSON as above);
- `take-over-source-token` (feature A);
- `configure-fleet-telemetry` (still refused).

### B.5 What stays refused (Fleet)

- token paste in any form;
- pre-un-park Fleet rows;
- `Supplied` Fleet writes;
- telemetry push configuration;
- every vehicle command, which stays refused exactly as for Legacy (a test proves a Fleet-configured Hub refuses `climate-start` before any send);
- any Fleet send outside a window;
- storing the client secret.

## C. Doc and plan statements that must change

Hub docs:
- `docs/architecture/security-model.md:20` (Tesla credentials row: "never reads, stores, loads or refreshes a token held by another application").
- `docs/operations/collection-windows.md:3-8` ("own login", "never reads... a token held by another application, and no setting or flag changes that"), `:202` ("Fleet stays parked") and `:304` (Fleet slot never replaced while parked).
- `docs/guides/collection-paths.md:37-42` (step 3 and the "never reads a token held by the source application" line) and `:69-98` (claims of a registration call and consent screen; rewrite as polling-only with the user's own app).
- `docs/guides/fleet-setup.md:10-14` (not available), `:16-43` (prerequisites), `:60-160` (the manual shell exchange and token paste route; delete).
- `docs/releases/migration.md:47-49` (cutover step: now the Hub takes over the login; describe the takeover step and going back) and `:92-95` (the `--preserve-existing-credentials` flag no longer exists).
- `docs/releases/changelog.md` (new entry).

Hub code text:
- `src/runtime/operator/admission.rs:72-76` (`provider_parked` message);
- `src/auth/credential_sign_in/messages.rs:42-44`;
- the doc comment at `src/auth/credential_vault.rs:93-102`;
- the comment at `src/application/main/migration.rs:150-153`;
- the doc comment on the `migrate` verb at `cli.rs:486` stays true (migrate itself remains credential-free);
- Mac `Localizable.strings:400` (finish acknowledgement) and the Fleet subtitle and status strings.

Plan (lead):
- `.plan/STATE.md:6` (release_scope: "the Hub uses only its own login, TeslaMate's token stays disabled").
- `.plan/milestones/M02-token-guard.md:8` (G's rule), `:11` (goal: "No code path can import, store, load, use or refresh TeslaMate's token"), DoD `:14` (source credential refused), `:20` (removed inputs; add the new verb), `:21` ("the Mac app never reads, carries or writes the source key"), plus the M02-T02 Fleet parking task text.
- `.plan/milestones/M04-collection.md:8` (Legacy on own login only).
- `.plan/milestones/M08-beta-acceptance.md:11` ("its token never touched"), `:18` ("credential audit shows only its own grant"), M08-T04 title ("beside TeslaMate").
- `.plan/BACKLOG.md:30` (G-DIAGNOSTIC-FLEET-WITNESS becomes T-B4), `:31` ("token handover" becomes feature A; the rest stays), `:32` ("new Fleet polling" becomes feature B).
- A new DEC recording these rulings:
  - polling only;
  - each user brings their own developer application;
  - takeover only into an empty owner slot;
  - a T-A0 failure falls back to sign-in;
  - the decrypt module's provenance is the Cloak public layout.

## D. Review routing

T-A1, T-A2, T-A3, T-B1, T-B2 and T-B3 are Tier A (credentials, crypto, network). Each gets one other-vendor review on a frozen commit that also checks DEC-070 rule 1 (DEC-165: one review, one repair, one yes or no). T-A0 is reviewed with T-A2.

## E. Order and parallel lanes

| Lane | Tasks | Notes |
|---|---|---|
| Rust credential core (sequential, same files) | T-A1, then T-B1 | |
| Reader and proof (disjoint, parallel with lane 1) | T-A0 and T-A2 | |
| Operator verbs (sequential, same files) | T-A3 (after A1, A2), then T-B2 (after A3, B1, B3) | |
| Fleet library (parallel with B1) | T-B3 | |
| Fleet test revival | T-B4 | After B1; parallel with B2, B3, B5 |
| Mac app (sequential, shared files) | T-A4, then T-B5 | Each can start against its fixed CLI contract with a fake runner |
| Docs | T-A5 and T-B6 | Any time; merged with their feature |
| Live acceptance | T-A6, T-B7 | Last; gated by owner questions 2 and 3 |
