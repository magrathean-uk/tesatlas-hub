# Hub ecosystem compatibility specification

Status: implementation authorized; active goal is “implement all these in bulk”. Source inspection date: 2026-09-05, Europe/London.

Handoff note: the inventory below records the original inspection. The current workspace contains partial implementation changes and an unpublished `2026.36.2` candidate. Reconcile the execution-state record, actual diffs and source-bound receipts before resuming any task. This specification does not attest that those changes pass acceptance.

## Objective and authority

Make `teslatlas-sdk-typescript`, `teslatlas-viewer`, `teslatlas-home-assistant`, `teslatlas-protocol`, `teslatlas-edge`, and `teslatlas-sdk-swift` work with the Linux and macOS products in `hub/`. Align all six product release versions with Hub, add repeatable tests, and prove actual connections and data behavior. Preserve each independent repository.

The originating request was planning only. The owner subsequently assigned implementation in bulk; the active goal and execution-state record carry that authorization. The owner permits the executor to use their Fleet token and copy TeslaMate from the VPS if needed for this work. This does not authorize vehicle commands, changes to the live VPS deployment, or publication.

Workspace: `/Users/owner/dev/source/teslatlas-service`. The six newly added repositories are in scope by this request even though the older `WORKSPACE_AUTHORITY.md` lists only `app/` and `hub/`. Retain the existing checkouts and Git histories. `app/` is a regression reference, not a seventh version-alignment target.

## Observed baseline

These are inspected source states, not test results or verified remote release states.

| Root | Inspected HEAD | Product/version state |
| --- | --- | --- |
| `hub` | `1a6c18938bbb9f0db73148a99a86b89f29098799` | Cargo `2026.36.1`; calendar policy in `docs/releases/versioning.md` |
| `teslatlas-protocol` | `79ced4c7fdc79520ad31d72a0280bf5f3f19f407` | Tool package `0.0.0`; wire profiles `1.0.0`, `1.1.0`, `1.2.0` |
| `teslatlas-sdk-typescript` | `4a399a1088f4a772a4680493a05239421ce53e8f` | Private `@teslatlas/sdk`, `0.0.0-development`; protocol 1.2 pin |
| `teslatlas-viewer` | `bc0d7f449b9dc6132ec8da1bf73e512550159d9b` | `0.1.0`; no SDK dependency; live transport disabled |
| `teslatlas-home-assistant` | `3a3abe0fd39b1eeea8adf77d0c7886d4cb68ad31` | `0.1.0`; production client pending; manifest says `local_push` |
| `teslatlas-edge` | `0a496449c72148691aa088cc07e565b7c974a0b1` | Cargo `0.1.0`; delivery v1/v2; spool format 2 |
| `teslatlas-sdk-swift` | `735612dc7bc2cb6ba40fc4addd13b526841a88cc` | SwiftPM has no package-version field; strict 1.2 SDK and exact historical Hub v1 binding |

All seven have `main` checkouts and matching `magrathean-uk` GitHub origins; Hub's repository is `teslatlas-hub`. `app/main` was dirty at inspection, HEAD `b3307962d5a644d691cee363584e7bbe6c2da3c8`. Some sibling repositories contain untracked `.DS_Store`; preserve unrelated changes. Recheck every baseline before execution.

The closing status check, at the same Hub HEAD, also showed edits in `hub/macos/TeslatlasHubApp/TeslatlasHubApp/HubController.swift`, `hub/macos/TeslatlasHubApp/TeslatlasHubAppTests/FleetOnboardingRecoveryTests.swift` and `hub/macos/TeslatlasHubApp/TeslatlasHubAppTests/HubControllerTests.swift`. These were not written by the planning pass. Preserve and re-read them before any overlapping implementation or macOS acceptance run.

## Product version contract

- Use the exact shared Hub product version `YEAR.WEEK.REVISION`, initially the inspected `2026.36.1` only if it remains the correctly allocated candidate at execution time.
- `YEAR` and `WEEK` are the ISO week-year and week for the Europe/London release date. Revision starts at 1 each week, increases numerically, and allocated public values remain reserved. Tags are `v` plus the product version.
- All seven components in one verified release cohort carry that exact product version. A publicly changed component requires a newly allocated shared cohort version; never replace the bytes under an old version. Unchanged source may be rebuilt/versioned into the new cohort with explicit evidence.
- API `1.0`, sync protocol `1.0`/lineage `2.0`, pack schemas `2.0`/`2.1`/`2.2`, richer protocol profiles `1.0.0`–`1.2.0`, Edge delivery v1/v2, spool format 2, and third-party bridge versions remain independently versioned. Calendar numbers imply no wire compatibility.
- Runtime compatibility is determined by a verified contract profile, advertised capabilities and identity, with an explicit tested product range. Do not reject every later calendar patch solely because its product number differs; do not accept it solely because it shares a year/week. Historical exact-version adapters remain exact.
- Resolve older SDK/protocol instructions requiring package SemVer by documenting this owner-requested product-version change. Preserve semantic versioning of their wire contracts and retained historical profiles.

## Companion installation and updates

Owner amendment during implementation: the six companion projects need no separate macOS application bundles or native installers. Provide CLI tools and a simple source bootstrap. Hub setup can invoke that bootstrap to download selected companions from their existing Git repositories; keep companion source, dependencies and installed outputs outside the Hub application/package payload. The Hub's own macOS app/service and Linux service packaging remain in scope.

- “Current version” means the newest verified cohort compatible with the installed Hub. Resolve a moving catalog only to select a cohort, then fetch each allowlisted repository at its recorded full immutable commit. Verify the product version, profile digest and expected source contents before building/installing. Never install arbitrary branch HEAD, mix cohort versions, or silently upgrade Hub to satisfy a companion. Initially select the same calendar version as Hub; use later versions only when an explicit tested compatibility record admits that Hub.
- Keep all six repositories independent. The TypeScript and Swift SDKs remain libraries usable by consumer projects, and protocol remains schema/conformance tooling. Supply development/bootstrap outputs without inventing always-running SDK or protocol services. Build and serve Viewer through its CLI; install the Home Assistant integration only into an explicitly selected HA configuration environment; deploy Edge on a selected supported Linux target. A Mac Hub does not imply a new production Mac Edge deployment.
- Expose one noninteractive bootstrap interface with component selection, installation prefix, Hub version, dry run/status/update/rollback and a machine-readable result. Hub setup delegates to the same interface with an explicit selected component set. Download/build work runs as the intended unprivileged user, with narrowly scoped service installation where required. Do not download and execute remote shell text as root from package postinstall scripts.
- Stage verified source and outputs in versioned component directories. Record repository, commit, source digest, product/profile versions, dependency locks and installed output hashes. Activate only after build and smoke checks succeed; retain the previous working installation and preserve configuration, paired credentials, HA registry identities and Edge spool data. Repeat installation of identical inputs is a no-op; network/build failures retain the active installation and produce a nonzero, actionable result.
- Do not install a new Tesla credential owner or automatically register a vehicle while installing companions. The bootstrap receives ordinary component/Hub settings; pairing and Edge service configuration retain their existing supported flows.
- Respect source-only distribution: build from Git source using locked dependencies. No GitHub Actions, Release assets, registry publication or new tags are required. Current local uncommitted candidate files are not downloadable Git revisions. Verify the candidate through an explicit local content-bound source mode; mark public Git availability pending until separately authorized source publication makes the exact revisions reachable. Never claim a local candidate was fetched from GitHub.
- Test fresh installation, same-input no-op, compatible update, interrupted/failed update and rollback in disposable macOS/Linux environments. Test wrong repository/ref/version/profile, missing tools and unsupported targets before activation. The installer evidence supplements real Hub connection evidence; it cannot substitute for it.

## Connection architecture

Establish a distinct public contract profile named `hub-http-v1`, revision `1.0.0`, describing actual Hub behavior. Put it beside, not inside or on top of, the existing richer protocol profiles. `teslatlas-protocol` owns source-neutral schemas, OpenAPI, examples and conformance requirements; `hub/` owns server implementation and cross-repository execution orchestration. Author contract descriptions independently; do not copy AGPL Hub implementation into Apache-licensed repositories.

The first mandatory client feature set is discovery, process health/readiness where represented accurately, pairing/rotation, vehicles, current state, and bounded drive queries. Preserve the existing signed pack routes and their iOS-consumer regression coverage. A profile may describe sync routes without claiming every SDK imports packs.

| Current Hub surface | Binding requirement |
| --- | --- |
| `GET /.well-known/teslatlas-hub` | Plain UUID `hub_id`; `protocol: "teslatlas-sync"`; `protocol_major: 1`; `api_versions: ["1.0"]`; capability strings; product `version`; `sourceUrl`; `pack_format`; optional `manifestPublicKey`. No mandatory ETag. |
| `GET /healthz`, `GET /readyz` | Represent process health and serving readiness with their actual meanings. Neither proves a fresh vehicle observation. |
| `POST /v1/pairings/{pairing_id}/claim` | Body `{secret, device_name}`; response `{device_id, access_token, expires_at_ms}`. Single-use, expiring invitation. |
| `POST /v1/device/rotate` | Current paired bearer authenticates; response uses the same credential envelope. |
| `GET /v1/vehicles` | `{vehicles: [{vehicle_id, display_name}]}`; nullable display name; no mandatory ETag or fabricated page metadata. |
| `GET /v1/vehicles/{vehicle_id}/current` | Actual nullable Hub summary fields and millisecond timestamps. No fabricated quality/revision/epoch. |
| `GET /v1/vehicles/{vehicle_id}/drives` | `from_ms` inclusive, `to_ms` exclusive, `limit` 1–500, opaque `cursor`; `{items,next_cursor}`; descending `(start_date_ms,id)`; strong ETag/304. |
| Failure responses | Bind each route's JSON `{error:{code,message}}` or bare status accurately; do not require RFC problem details everywhere. |

Hub currently advertises `query.vehicles`, `query.current`, and, when its cursor key is available, `query.drives` and `sync.packs`. It does not provide public SSE, charges, data quality, general commands, paired-device listing/revocation, or collector-cost/backup-age queries. Missing operations must produce typed unavailability and zero outgoing request. Richer SDK APIs and fixtures retain their own distinct profile coverage.

Use a dedicated current-Hub adapter in each SDK. Viewer calls only the TypeScript SDK. Home Assistant uses its own bounded async public HTTP adapter and polling (`local_poll`) for this profile. No client may read Hub storage or hold Tesla account credentials. Add opt-in exact-origin CORS to Hub for real browser connections; normal TLS trust and paired bearer authentication remain required.

Edge is an optional Fleet Telemetry ingress, with outbound Hub-to-Edge mTLS plus a dedicated Edge bearer. Implement a real Hub v2 pull/commit/ACK consumer. Keep Edge's v1 endpoints but prohibit automatic downgrade. Persist stable identities, aliases, sequence, gap/non-projection dispositions and corresponding Hub data effects in the same SQLite transaction before ACK; derived export work must be recoverable after that commit. Edge never holds Tesla account credentials.

## Mandatory platform and evidence scope

- Test current Hub on native macOS arm64 and Debian 13 amd64 and arm64. If an architecture runs under emulation, record that fact; it is not native execution evidence. A missing target leaves that target pending.
- Run actual TypeScript Node and browser clients, Viewer, Swift, protocol conformance, and Linux Home Assistant against each Hub target. The client host need not match the Hub host. Test Swift transport on both macOS and Linux as well.
- Run Linux Edge against both macOS Hub and Linux Hub. Edge itself does not need a new macOS production deployment to satisfy this request. Its existing shared-user macOS mode remains development-only unless separate isolation work is completed.
- Distinguish local schema/mock tests, real synthetic process integration, installed package/service behavior, and authorized real-data validation in every receipt. None substitutes for another.
- Required acceptance runs fail on missing inputs, skipped tests, zero selected vehicles, or insufficient seeded pages. Optional developer smoke tests may skip, but cannot satisfy acceptance.

## Authorized private resources

Read `<private-path>` and `<private-path>` before VPS work. Known SSH is `ssh -p <ssh-port> <user>@<server-ip>`; helper is `<private-path>`. Known TeslaMate compose root is `<server-path>`. Reinspect live metadata before selecting a backup/container/schema; the skill's July snapshot is historical.

Verified local path names only:

- `<private-path>`: PostgreSQL connection variables.
- `<private-path>`: existing TeslaMate smoke connection variables.
- `<private-path>`: used by App scripts as MyTeslaMate prefill (`BASE_URL`, `LOGIN`, `PASSWORD`, `API_TOKEN`). This filename does not establish a Tesla Fleet OAuth token.

Reuse these paths without asking for already-known server details. Discover the authorized Fleet credential from existing Hub credential storage/configuration using the supported secret-loading boundary; establish issuer/provider, intended audience, region, scopes and refresh ownership without emitting values. Never send the MyTeslaMate API token to Tesla or to a paired-client route.

Fleet token use and TeslaMate copy are pre-authorized for this compatibility task after isolated gates. Keep the VPS read-only: select a verified backup or stream a consistent database dump over SSH into private local storage. Restore/migrate only the isolated copy. Do not stop, upgrade, reconfigure or cut over production TeslaMate. Do not start a cloned TeslaMate collector with copied OAuth credentials. No wake, commands, automatic telemetry-registration changes, or simultaneous refresh owners are part of this authorization.

Current Hub admits the reviewed TeslaMate v4.2-compatible schema and requires a truthful app-version acknowledgement. The July VPS snapshot's 4.0.1 is not current evidence. If a copied source is older, upgrade a second isolated copy with Tesla egress disabled; preserve the original. If it is newer/unreviewed, retain rejection and use a reviewed compatible copy or explicitly extend the importer with schema evidence. Do not bypass the schema gate.

## Completion conditions

All seven product versions agree; contract/artifact pins are reproducible; each required connection matrix cell has a passing actual-runtime receipt; supported data survives pagination, reconnect, restart and identity checks; unsupported features stay truthful; Edge has durable exactly-once application under at-least-once delivery; package upgrades preserve identity/data/configuration and expose the correct embedded version. Report any unavailable host or live-data condition precisely and keep it pending. No CI, commit, push, tag, registry upload, HACS publication or production deployment is implied.
