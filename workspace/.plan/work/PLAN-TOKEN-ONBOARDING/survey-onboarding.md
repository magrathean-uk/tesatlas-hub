PATHS: APP = hub/macos/TeslatlasHubApp/TeslatlasHubApp. OWC = APP/OnboardingWindowController.swift. HC = APP/HubController.swift. Strings are in APP/Resources/en.lproj/Localizable.strings.

FACTS

1. Mac app first run (OWC)
- Route machine OWC:83-140. Welcome, then Choose (New installation or Import History), then either Provider or Migration, then Verify, then Finish. The migration path never visits the Provider, Fleet or Owner sign-in pages (advance, OWC:114-118). So the app already separates "migrating" from "new" by the path chosen on the Choose page (OWC:831-841, enum OWC:5-8).
- Welcome (OWC:780, title 684): "Welcome to <product> Hub", three feature rows. Choose (title "How would you like to start?", OWC:685): "New installation" / "Import History…".
- Provider page (OWC:843-854, title "Choose how Hub connects"): two cards, "Owner sign-in" (default, subtitle "Sign in with Tesla. Hub keeps its own login.") and "Fleet Telemetry" (subtitle: Tesla's official streaming API with your own Fleet API app). Nothing is hidden or disabled in the UI.
- Fleet page (OWC:856-882, title "Set up Fleet Telemetry"): not a sign-in. The user pastes client ID, access token, refresh token, region and expiry; the button is "Set Up Fleet" (OWC:1554). The app runs `setup-fleet --all-vehicles` (HC:4955, 5081-5105). The CLI refuses that verb unconditionally with `provider_parked` (src/runtime/operator/admission.rs:100-102; cli.rs:392-399; text at admission.rs:72-76). So Fleet is offered but is a dead end today. docs/guides/fleet-setup.md:10-14 says it is unavailable.
- "Sign in with Tesla" page (OWC:884-918, title OWC:688) is the Owner sign-in. Footer button is "Connect Tesla" (OWC:1557), "Done" when idle. Flow: startLegacySignIn (OWC:1703) calls beginLegacySignIn (HC:5139), then requireOpenWindow (HC:2149; window check at HC:5156, outcomes HC:5190-5215). It refuses unless `window status` says open, then opens the Tesla page (OWC:1831; client `ownerapi`, redirect `tesla://auth/callback`, TeslaAuthWindowController.swift:54-56). The code is handed to `teslatlas-hub setup` on stdin (HC:5755-5777).
- No open window gives a healthy "Hub is set up and running on this Mac" notice and a Done button (OWC:920-926; hub.signIn.idle.*), not an error.
- Ready page (OWC:1382-1407): new install title "<product> Hub is ready", "Start Hub". Migration finish shows "Migration complete" and a checkbox (en:400, OWC:1388-1405) "I have disabled Tesla access in the source application to avoid duplicate requests". Start Hub calls acknowledgeMigrationHandoverAndStart (OWC:2221-2236; HC:6053), which restores the previous provider and interval (HC:6100ff).

2. CLI setup and the app
- `setup` (src/runtime/operator/cli.rs:376-387) reads {"code","codeVerifier","redirectUri"} on stdin, forwards to the running service (admission.rs:98), exchanges the code, discovers cars. It never accepts tokens. App driver: performOwnerSignIn, HC:5546-5577; 5-minute timeout HC:1291.
- `setup-fleet` and `configure-fleet-telemetry` are always refused (admission.rs:102).

3. Import History and `migrate`
- First-run Import is the Migration route (OWC:942-1075, 1077-1116): SSH server, port, user, key or password, sudo option, or a local PostgreSQL snapshot (history only, OWC:1048-1075, note en:479). The app discovers the source Docker deployment over SSH and reads only an allow-list of database values; the encryption-key variable is matched by name only and its value is never read (SourceDeploymentFacts.swift:6-12; SourceDiscovery.swift:55, 85). Then check (HC:3745), import (OWC:2114; HC:3830, which runs `migrate --online-snapshot --accept-schema-evidence`, HC:4783-4788), verify, finish. Required confirmation: source release 4.4.0 or later (en:610). The app says "source application", never the product name (docs/legal/trademarks.md:38-40).
- `migrate` (cli.rs:487-514) takes: --source (password-free PostgreSQL URL), --car-id, --postgres-password-file, --online-snapshot, --history-only, --accept-schema-evidence. Any source key or token input is refused as `source_credential_disabled` (src/application/main/migration.rs:150-160). The importer reads no source tokens table (no reference found under src/import).
- After a full (non history-only) import the Hub stays stopped until the finish checkbox; the Hub then starts with no usable login, because only an own-login pair counts (migration.rs:9-18). A take-over step would sit between import success (OWC:2114-2151, setupFinished 1924) and Verify, or in the finish handover (OWC:2221-2236, HC:6053), replacing the "disabled Tesla access" checkbox.
- Signed-in Hub: File > Import History… (AppDelegate.swift:139-142, 401) opens the history-only sheet (MainWindowController.swift:1150-1160; ImportSheetController.swift ImportAfterWindowsSheetController; HC importHistoryAfterWindows). The older ImportSheetController is referenced only by tests; its static strings (en:348) are still reused. Text: "Hub reads the source database without stopping or changing the source application. After import, Hub tells you when to disable Tesla access in the source application yourself."

4. Windows and first-run sign-in
- Sign-in is refused unless a window is open (collection-windows.md:3-5, 158-170). The app can only read `window status` (HC:5725); it has no way to open one. Opening needs a grant signed by the issuer key, with trust installed by `window trust` (collection-windows.md:53-100). The issuer verbs run only on the owner's Mac, key in 1Password (collection-windows.md:21-26, 74-80). The approver is hard-coded "G" (src/collection/window/grant.rs:20, 51; issuer.rs:358). Ceiling four hours (window.rs:54).
- Answer: no. An ordinary first-run user cannot sign in today. They reach the idle notice and Done. BACKLOG HUB-CONTINUOUS-COLLECTION (.plan/BACKLOG.md:14) already records this.

5. Runbook (docs/operations/beta-side-by-side.md)
- Install 1 (lines 38-48) and Own login 2 (50-62): sign-in only in a window; app hands over the code. Runbook says the other logger "stays in service", is "never stopped, restarted, reconfigured or re-logged-in" (16-22), that Hub never touches another app's credential (26-27), and the import is credential-free (84-89). Draft status, many "planned" markers (3-12).

6. Statements DEC-172 makes wrong or stale
Docs:
- beta-side-by-side.md:1, 16-22, 26-27, 31-33, 55, 74-78 (rollback to the other logger), 86-87, 130, 179, 189.
- collection-windows.md:3-8 (never uses another application's token; "no setting or flag changes that"), 202-204 (Fleet parked, `provider_parked`), 251-276 (roll back to the other logger), 299-304 (stored Fleet pair refused while Fleet is parked).
- docs/architecture/security-model.md:20.
- docs/guides/collection-paths.md:30, 37, 41; fleet-setup.md:10-14; getting-started.md:30-31 (new install uses Fleet or Legacy credentials), 38-39, 53; troubleshooting.md:84-85; install-macos.md:26-29, 65-66, 84-86; cli.md:67-68 (says `migrate` transfers credentials, which is already false); releases/migration.md:24-25, 36-38, 47-49, 92-95.
Code and strings:
- src/auth/credential_sign_in/messages.rs:8, 42-44; src/runtime/operator/admission.rs:72-76; cli.rs:376-380, 392-399, 487; src/auth/credential_vault.rs:93-107; src/runtime/config.rs:426-432; migration.rs:150-156; src/collection/collector/fleet_setup.rs:219-221; src/platform/macos_launch_agent.rs:502-504.
- App strings: en:348, 400, 399, 479, 470, 861, 808, 744, 840 (HC:2277).
Plan files:
- .plan/DECISIONS.md DEC-001 (lines 4-9), DEC-088 heading line 929, line 1055; .plan/ARCHITECTURE.md:6; .plan/master-plan.md:5, 11; .plan/STATE.md:6; milestones M02-token-guard.md:8, 11; M04-collection.md:8; M08-beta-acceptance.md:15, 18.

SMALLEST CHANGE SET
A. Migration take-over
- Hub (Rust): one new migration action that takes the source login, stores it under a new credential origin admitted for the Owner API slot (change admit_stored_origin, credential_vault.rs:103-109, and the messages), then refreshes at once under the existing fence so the source's stored token is spent. Keep every other source-credential refusal. Add the flag or verb beside `migrate` (cli.rs:487), refuse unless the import is done.
- App: in the migration path only, replace the finish checkbox (OWC:1388-1405) with "I have stopped the source application and will not start it again" plus a "Take over sign-in" action before Start Hub; call it from acknowledgeMigrationHandoverAndStart (HC:6053). Add the key input there (a file chosen with Choose…, or read in the existing SSH session by widening the allow-list in SourceDeploymentFacts). Local-snapshot migration stays history only and, after import, is offered the new-user sign-in page.
B. New user, Fleet and Legacy with sign-in
- Window: first-run sign-in and the take-over refresh must be allowed without an owner-issued grant for ordinary users (decision needed).
- Legacy: no UI change except labels. Add a Fleet sign-in: the Fleet page (OWC:856-882) becomes a browser sign-in like OWC:1831, with a Fleet code-exchange verb replacing `setup-fleet` (remove the admission.rs:102 refusal), a Fleet own-login origin in the vault (credential_vault.rs:93-107), and the Fleet app client values. Drop the paste fields, hub.collection.fleet and the providerParked line.
C. Text: rewrite the docs, strings and plan lines in fact 6; the runbook's keep-it-running rule becomes "stop it before take-over, never restart it on the old token".

Not run or verified: any build, test or live behaviour; the App repo and public-docs were not searched for these statements.

## Constraints
- DEC-070 rule 1: no TeslaMate source is copied or opened. The Hub repository holds no note of the format of TeslaMate's encrypted token columns or its key handling; that must come from documented behaviour or inspection of the user's own database. Not found in the Hub records.
- Tesla traffic, including the first token refresh at take-over and sign-in code exchange, is allowed only inside a signed collection window today (collection-windows.md:3-5). Windows need the owner's issuer key and the approver is hard-coded to the owner (grant.rs:20). Ordinary users cannot meet this.
- A Fleet sign-in needs a Tesla-registered application (client ID and redirect). Hub is self-hosted; project rules forbid public ingress operated by the project, and collection-paths.md:24 says the product is not a Tesla partner application. DEC-159 note: Fleet registration stays on the current domain.
- The app and docs call the source product 'the source application' (trademarks.md:38-40, verify-name-policy.py allow list). Naming it in the UI needs an allow-list entry and a legal-text decision; legal files are owner-controlled.
- After the Hub's first refresh the source's stored refresh token is spent (DEC-172 consequences). The Hub cannot stop the source and today never changes it (en:348, import intro 'never changes it'; migration.md:48-49). TeslaMate must therefore be stopped before take-over and never restarted on its old token.
- Credential rules that stay: the own-login origin check is a header check before any key is opened (credential_vault.rs:93-107); one refresh fence; secrets never printed or logged; Hub changes only, the iOS App is a separate writer.
- DEC-165 and the Hub gates apply: one other-vendor review (Tier A: credentials, network) and gitleaks on the range; Hub writes are limited to four parallel writers on disjoint files (DEC-166); live testing only in the DEC-170/171 period.

## Owner questions
- Who stops TeslaMate at take-over: the user (recommended, matches 'Hub never changes the source'), or may the app offer to stop it over the SSH connection it already has?
- How does an ordinary first-run user get a first sign-in and the take-over refresh without an owner-issued window? Recommendation: allow sign-in and take-over without a grant and settle HUB-CONTINUOUS-COLLECTION now, because without it neither new behaviour works for anyone but the owner.
- Which Tesla Fleet application does a new user's Fleet sign-in use: the user's own registered developer app (today's model) or one the project registers? The Hub cannot decide this.
- Label wording: keep 'Owner sign-in' and 'Fleet Telemetry' as today, or rename to 'Legacy' and 'Fleet' as you said? Recommendation: 'Fleet' and 'Legacy (owner sign-in)'.
- Should the UI name TeslaMate (needs a name-policy allow entry and legal text change) or keep 'source application'?
- A migrating user who imports a local snapshot, not over SSH, has no source key available: offer them the new-user Fleet and Legacy sign-in instead of take-over (recommended)?

## Not found
- .plan/work/PLAN-TOKEN-ONBOARDING/ (the design DEC-172 names) does not exist yet
- Any statement of the format or key handling of TeslaMate's encrypted token columns in the Hub repository or plan
- Any CLI verb or app control that opens or issues a collection window for an ordinary user (only `window status` is used by the app, HC:5725)
- Any Fleet sign-in code exchange (Fleet authorisation endpoint, client values, redirect) in the Hub code or app; only pasted credentials and a refused `setup-fleet`
- Any reading of a source tokens table in the importer (src/import has no reference)
- Use of the old ImportSheetController in product code (only tests reference it)
- Statements in the App repository and public-docs: not searched
