# Hub Ecosystem Compatibility Implementation Plan

> **Current continuation:** On 2026-09-08 the user requested reconciliation of
> all seven product plans and persistent goals from the latest checkpoint.
> Follow [the ecosystem continuation checkpoint](2026-09-08-ecosystem-resumption.md)
> and its linked product plans for current remaining work, goal-state audit and
> ownership. This original task specification remains the acceptance authority;
> unchecked historical rows do not by themselves describe current completion.

> **For agentic workers:** Use `superpowers:subagent-driven-development` or `superpowers:executing-plans` to execute the checkboxes in dependency order. The originating request was planning only; the owner has since assigned the active goal “implement all these in bulk”. Continue from `hub/docs/compatibility/execution-state.json` and source-bound reports rather than restarting completed tasks. Apply the explicit workspace and publication constraints below instead of generic skill instructions to create worktrees or commit.

**Goal:** Version and verify the six sibling projects as one Hub-aligned release cohort, with real connections to Linux and macOS Hub and reproducible package/runtime evidence.

**Architecture:** Add a protocol-owned `hub-http-v1` profile describing the existing Hub HTTP surface, dedicated current-Hub SDK adapters, a real Viewer SDK bridge, and a polling Home Assistant client. Add an optional Hub v2 Edge consumer with transactionally durable receipts and ACKs. Keep richer protocol profiles and historical Hub bindings independently tested.

**Tech stack:** Rust 1.98/edition 2024 for Hub and Edge; TypeScript/npm/browser tests; SwiftPM/Swift 6; Python/uv/Home Assistant; JSON Schema/OpenAPI; TLS, SQLite, PostgreSQL; macOS LaunchAgent and Debian systemd packaging.

**Spec:** [`../specs/2026-09-05-hub-ecosystem-compatibility.md`](../specs/2026-09-05-hub-ecosystem-compatibility.md). Read the entire specification before executing a task. It contains the inspected commits, exact wire baseline, private resource paths and owner authorization.

## Global constraints

- Workspace is `/Users/owner/dev/source/teslatlas-service`; path names in this document are relative to it unless absolute. Work in the seven existing `main` checkouts. Preserve `app/` and all unrelated dirty files.
- All seven product versions equal the version allocated by `hub/docs/releases/versioning.md`; initial inspected source is `2026.36.1`. Wire/storage/third-party versions remain separate. Do not auto-allocate an already-published version or rename old artifacts.
- GitHub is storage only. Do not create or rely on GitHub CI/build/test automation. Local execution and explicit receipts own acceptance.
- Hub distribution is source-only: no GitHub Releases or prebuilt uploads. Build local packages to verify installation and embedded versions; those tests do not authorize distribution. Re-read the current publishing policy before any later publication instruction.
- Owner installation amendment: no separate macOS installers/application bundles for the six companions. Use CLI/source bootstrap, optionally invoked by Hub setup, and store downloaded components outside the Hub payload. Resolve the newest verified compatible cohort to exact Git commits; never install arbitrary moving HEAD. Follow the specification's companion-installation contract and Task 10a.
- Do not branch, create worktrees, reset, clean, stash, commit, push, tag, publish or alter production infrastructure unless separately authorized. Writing code in the named checkouts and operating isolated test processes becomes in scope when this plan is assigned for implementation.
- Do not search `vendor/`, `upstream/`, `repository-roots/`, `fixtures/teslamate-postgres/`, or `TeslatlasCore.xcframework/`. Exclude build/dependency trees from source searches. Use `codebase-memory-mcp` if available; otherwise use scoped `rg`, not CodeGraph.
- Read each repository's `AGENTS.md`. Update stale product-version guidance as part of Task 2 to reflect the owner's request; preserve wire compatibility and licensing boundaries.
- Use the Fleet token/TeslaMate-copy permission in the specification without requesting it again. Keep secrets and raw real data outside source control and reports. No vehicle wake/commands, no production source modifications, no two refresh owners.
- The actual-Hub acceptance lane must use real production transports and real Hub binaries. No mocked fetch, URLProtocol success stubs, replay adapters, canned Hub doubles, successful empty-data early exits, or skipped prerequisites in that lane.
- Unsupported rich-profile functions remain explicitly unsupported for `hub-http-v1`. Do not inflate this task into implementing Hub SSE, public commands, or every richer history endpoint.

## Work order and ownership

Run Task 1 first, then Task 2. Freeze Task 3's public contract before starting Tasks 4–7. Run independent repository tasks concurrently with one writer per repository and separate runtime resources; serialize shared Hub edits. Task 3 also creates the minimal real-Hub fixture launcher that those tasks use; Task 10 later expands it into the full matrix, so early live gates do not depend on a later unfinished harness. Task 8 freezes Edge v2's delivery contract; Task 9 consumes it. Task 11 uses private resources only after isolated gates; Task 12 closes the cohort. Serialize the Hub edits in Tasks 3, 4, 9 and 10, or assign them to one Hub worker. Explicit file-partition exception for the owner's bulk request: Task 10a's standalone bootstrap may be implemented only in its newly assigned tools/scripts files while Task 9 owns existing Rust/config/storage/test files. No shared CLI, packaging, provenance or compatibility-metadata writes occur until the Task 9 correction freezes. Record both ownership sets and independent baselines in the ledger.

| Task | Deliverable | Prerequisites |
| --- | --- | --- |
| 1 | Execution baseline and candidate identity | None |
| 2 | Shared calendar-version tooling and artifact pins | 1 |
| 3 | Accurate current-Hub public profile | 1–2 |
| 4 | Trusted browser transport and TypeScript adapter | 3 |
| 5 | Viewer live SDK data source | 4 |
| 6 | Current-Hub Swift product | 3 |
| 7 | Home Assistant production client and polling | 3 |
| 8 | Protocol-owned Edge v2 delivery profile | 2; may overlap 3–7 |
| 9 | Hub Edge transaction/worker integration | 8; serialize shared Hub changes |
| 10a | Source bootstrap and Hub setup delegation | 4–9; serialize shared Hub changes |
| 10 | Complete synthetic process and installed-runtime matrix | 4–9 and 10a |
| 11 | Authorized real history and Fleet validation | 10's isolated gates |
| 12 | Cohort evidence, upgrades, review and handoff | 1–11 |

## Task 1: Capture execution authority and preserve the baseline

**Files:** Read root `AGENTS.md`, `WORKSPACE_AUTHORITY.md`, the seven repo `AGENTS.md` files, Hub versioning/architecture/API/configuration documents, and this spec. Modify root `WORKSPACE_AUTHORITY.md` and `AGENTS.md` only to register the six newly authorized roots and correct stale authority links. Create `hub/docs/compatibility/execution-state.json` and private execution evidence outside repositories.

**Interfaces:** Produce the exact repo HEAD/status inventory, source fingerprints, toolchain inventory, selected Hub candidate version and target-host inventory. Later tasks consume that evidence; no historical goal automatically supersedes this specification.

- [ ] Re-read all seven HEADs, branch names, origins and `git status --porcelain=v1 --untracked-files=all`; include `app/` as preservation-only. Compare to the spec. Record differences and adapt file locations before editing. Root authority points to now-missing `hub/docs/development/CURRENT_STATE.md`; record the current plan/state path instead of inventing that file's contents.
- [ ] Record available local macOS and isolated Debian 13 amd64/arm64 execution targets, whether native/emulated, service-manager access, free disk, and versions of Rust, Swift, Xcode, Node/npm, Python/uv, browser and Go. Resolve toolchains from each manifest/lock. Use Xcode beta for any iOS 27 regression work. Do not apply the old App Rust 1.97 workaround to Hub/Edge, whose manifests require 1.98.
- [ ] Read local tags and remote tag/release metadata without fetching over or moving local refs. Compare release allocations to the Europe/London ISO date. If current Hub version has already been distributed and implementation will change it, reserve the next valid cohort number in the candidate record and update Hub under Task 2. Do not upload or create the tag.
- [ ] Create a private `0700` run directory outside the repositories. Persist redacted machine-readable results and full secret-free command output there. Private Tesla data, when later needed, uses a separate private subdirectory with a retention record.
- [ ] Amend authority docs with the seven existing roots, this objective and GitHub-storage-only constraint. Do not edit old historical evidence. Capture fingerprints of unrelated dirty files to check again at completion.

Read-only baseline command, executed from the workspace:

```sh
for component in hub teslatlas-protocol teslatlas-sdk-typescript teslatlas-viewer teslatlas-home-assistant teslatlas-edge teslatlas-sdk-swift app; do
  git -C "$component" status --porcelain=v1 --untracked-files=all
  git -C "$component" branch --show-current
  git -C "$component" rev-parse HEAD
  git -C "$component" remote get-url origin
done
```

**Acceptance:** Every component and platform has an explicit state. Unavailable targets are pending, not implicitly waived. Unrelated edits remain byte-identical. Baseline collection runs no product suite and no live credential operation.

## Task 2: Implement shared product versioning and reproducible artifact pins

**Files:** Modify `hub/Cargo.toml`, root package in `hub/Cargo.lock`, `hub/docs/releases/versioning.md`, relevant macOS `project.yml`/Info.plist/build metadata and release inputs. Modify both TypeScript `package.json`/`package-lock.json`, HA `pyproject.toml`/`uv.lock` and integration `manifest.json`, Edge `Cargo.toml`/root lock entry, protocol `pyproject.toml`/`uv.lock`, and affected current docs/tests. Create `VERSION` in protocol and Swift; create generated Swift product version metadata. Create `hub/scripts/sync-ecosystem-versions.py`, `hub/scripts/test_ecosystem_versions.py`, and `hub/docs/compatibility/ecosystem-release.json`. Each sibling receives `compatibility/hub.json` and product-version documentation appropriate to its layout.

**Interfaces:** Hub Cargo package version is the release-cohort authority. The new script supports `--workspace ABSOLUTE_PATH --check` and `--workspace ABSOLUTE_PATH --apply`. `--check` reads only and exits nonzero on any product-version mismatch; `--apply` updates an explicit field allowlist, never broad text replacement. `compatibility/hub.json` records product version, profile ID/revision/hash, tested Hub versions/source fingerprints, required/optional capabilities and test-receipt paths. Create these as `candidate` records with an empty tested-version set; add current-profile hashes after Task 3 exports them and verified results after Task 10. A candidate record must not claim compatibility. Final cohort validation rejects candidate/unbound records.

- [ ] Write tests for exact equality across all product manifests, numeric comparison, ISO rollover, missing/invalid versions, and refusal to rewrite wire/storage/version fixtures. Include the following independent cases:

```json
{
  "iso_release_dates": {"2027-01-01": "2026.53", "2027-01-04": "2027.1"},
  "ordered": ["2026.36.9", "2026.36.10", "2026.37.1", "2027.1.1"],
  "invalid": ["2026.036.1", "2026.36.0", "2026.54.1"],
  "unchanged_wire_values": ["1.0", "1.2.0", "2.2"],
  "edge_spool_format": 2
}
```

- [ ] Implement structured parsing and minimal allowlisted writes, including lockfile root entries. SwiftPM's package manifest has no package-version property: use `VERSION`, generated exported product metadata and the eventual repository tag; do not modify `swift-tools-version` to a calendar number.
- [ ] Give protocol distribution/tooling the shared product version while retaining its existing semantic profile identities. Create a separate identity for `hub-http-v1@1.0.0` rather than replacing `compatibility/1.2.0`. Preserve Edge delivery/config/spool versions and its upstream Tesla bridge pin.
- [ ] Remove SDK hard-coded protocol-commit/profile duplication through one manifest-driven input (`protocol/lock.json` and `scripts/protocol-files.mjs` currently duplicate it). Track richer profile and current-Hub profile independently, including input and generated-output SHA256 hashes. Permit deterministic local candidate generation from a content-addressed protocol export; final published pins must resolve to immutable source when publication is later authorized.
- [ ] Build the TypeScript SDK tarball locally at the shared version and install that tarball into Viewer for integration. Capture tarball name, embedded package version and SHA256. Final distribution metadata must use an exact immutable package version or verified vendored artifact, not an absolute sibling import or an unresolved local path. Keep registry publication disabled until separately authorized.
- [ ] Add embedded-version checks for CLI `--version`, Swift metadata, HA manifest, npm tarballs, Viewer build metadata, macOS product metadata and Debian `Version` with its separate package suffix. Preserve any platform-specific internal build-number rules from Hub's existing scripts.

Commands after implementing the script:

```sh
python3 -m unittest discover -s hub/scripts -p 'test_ecosystem_versions.py' -v
python3 hub/scripts/sync-ecosystem-versions.py --workspace /Users/owner/dev/source/teslatlas-service --check
```

**Acceptance:** One selected product version across seven repos, reproducible existing-artifact pins and candidate metadata, historical/wire identifiers unchanged, and a failing check when any one component is deliberately mismatched in a temporary test fixture. New current-Hub pins are filled from Task 3's actual export and finalized after integration. Version alignment alone is not compatibility acceptance.

## Task 3: Publish an accurate current-Hub contract and real-response validator

**Files:** Create `teslatlas-protocol/profiles/hub-http-v1/1.0.0/{profile.json,openapi.json,discovery.schema.json,resources.schema.json,auth.schema.json,errors.schema.json,field-semantics.json}`, `examples/`, `cases.json`, and `SHA256SUMS` under that profile directory. Create `teslatlas-protocol/tests/test_hub_http_profile.py` and `conformance/adapters/actual-hub`. Create the first `hub/tests/interop/seed.rs`, `hub/tests/interop/scenario.json` and `hub/tools/interop/fixture.py`; Task 10 extends these exact files. Extend `tools/check`, conformance profile selection and generated-artifact checks without changing the existing 1.0/1.1/1.2 semantics. Read Hub `src/api/server.rs`, `src/api/public_query.rs`, `src/collection/current_state.rs`, `src/application/main/pairing.rs` and `tests/tls_import_e2e.rs`.

**Interfaces:** Export a deterministic profile bundle identified by `hub-http-v1@1.0.0` plus SHA256. The actual-Hub adapter receives an endpoint and private credential file path from a private run config; it emits redacted conformance results, never credentials or synthesized successful responses. It validates raw server bytes before any SDK normalization.

- [ ] Write independent positive/negative vectors for every route in the spec, endpoint-specific ETag requirements, empty-body errors, UUIDs, nullability and bounded integers. Capture deterministic synthetic actual-Hub responses as additional evidence; do not derive expected values by calling the implementation under test.
- [ ] Implement `python3 hub/tools/interop/fixture.py --config PRIVATE_CONFIG` now, using Task 10's declared two-vehicle/five-drive scenario and a harness-only seed helper. It launches the exact Hub binary with synthetic isolated data and trusted TLS, writes endpoint/profile/secret-file references into a private connection descriptor, and cleans up only its owned processes on shutdown. Tasks 4–7 use this launcher for focused real-network checks; Task 10 reuses it for orchestration and every target host. Do not defer all real networking until Task 10.
- [ ] Specify the invitation representation from Hub's actual machine-readable `pair --json` output, including endpoint trust material and secret lifetime. Keep secret payloads only in private harness files. Make pairing UUID, secret and device name distinct fields.
- [ ] Record each current/drive field's true source units, epoch scale and nullable meaning in `field-semantics.json`. Resolve units by tracing the Hub transformation, especially speed, odometer, range and timestamps. Do not assume a field is SI merely from a friendly client name. Preserve large integer IDs losslessly or reject outside the declared client's supported exact range.
- [ ] Freeze the current capability names and unsupported-feature table. Do not require `Teslatlas-Protocol-Version` response headers, discovery ETags, URN UUIDs, snapshot revisions or SSE epochs that Hub does not emit. Bound optional/additive fields without allowing unsupported required semantics.
- [ ] Specify drive cursor binding to Hub identity, vehicle and exact time bounds. Preserve byte-for-byte cursor strings; never log or parse real cursor contents. Define full-snapshot-only schema 2.2 and preserve existing manifest-signature, hash, Range and no-op contracts in the sync regression appendix.
- [ ] Implement actual-network conformance selection such as `--profile hub-http-v1@1.0.0`. Retain default reference-adapter tests but label them harness consistency. An explicit acceptance invocation must fail when its Hub endpoint, profile hash or synthetic data prerequisites are absent.

Test vectors must include these concrete requests and expectations:

```text
GET discovery                       -> 200; exact profile; absent ETag is valid
GET vehicles                        -> 200; vehicles array, nullable name
GET current                         -> 200; null observed_at_ms remains null
GET drives?limit=0                  -> 400; error.code=invalid_limit
GET drives?from_ms=20&to_ms=10       -> 400; error.code=invalid_time_range
GET drives?from=2026-09-01          -> 400; error.code=invalid_query
GET drives with another car cursor -> 400; error.code=invalid_cursor
GET same drive page + If-None-Match -> 304; no response body
POST reused pairing invitation     -> 401; no credential in diagnostics
```

```sh
cd /Users/owner/dev/source/teslatlas-service/teslatlas-protocol
./tools/check
./conformance/run --profile hub-http-v1@1.0.0 --adapter /Users/owner/dev/source/teslatlas-service/teslatlas-protocol/conformance/adapters/actual-hub --json
```

**Acceptance:** Old profiles retain their gates. The new profile matches raw current-Hub responses and fails known rich-profile substitutions. Record route/case coverage and exact profile hash; an independent reviewer checks the specification against Hub source before clients implement it.

## Task 4: Add current-Hub TypeScript APIs and browser transport support

**Files:** Create SDK `src/hub/{models.ts,validate.ts,client.ts}`, `tests/unit/{hub-models.test.ts,hub-client.test.ts}`, and current-profile generation inputs. Modify `src/browser.ts`, `src/node.ts`, exports/package scripts and compatibility docs. Read existing `src/client/session.ts`, `src/http/response-decoder.ts`, opaque cursor and transport utilities. In Hub modify `src/runtime/config.rs`, `src/runtime/config/tests.rs`, `src/api/server.rs` and `src/api/server/tests.rs` for CORS; update configuration docs.

**Interfaces:** Export `createHubClient` from browser and Node entrypoints with explicit endpoint/expected identity, caller-owned credential provider and abort signal. Methods: `discover`, `health`, `readiness`, `claimPairing`, `rotateDevice`, `vehicles`, `current`, `drives`. Return typed current-profile DTOs/metadata; `drives` distinguishes a page from `notModified`. Preserve the richer `createClient` boundary. Viewer consumes only this exported interface.

- [ ] Write failing tests with exact Task 3 bytes for optional discovery ETag, UUID identity, capability names, nullable current fields, millisecond drive filters, numeric IDs, typed/bare errors, and unsupported method rejection before fetch. Validate returned vehicle identity against the requested one.
- [ ] Implement the dedicated adapter from generated current-profile types. Reuse safe low-level transport only where semantics match. Keep `query.current` and `query.drives` gates distinct; credentials are never sent during initial unauthenticated discovery or to an unvalidated different Hub/origin.
- [ ] Implement actual invitation claim/rotation. Reject malformed/expired replies and redirects; rotate the caller's credential atomically only after a valid success. Abort pending reads and clear identity-bound cursors/cache on logout or endpoint/profile change. Never treat local logout as server revocation.
- [ ] Add Hub `[http] allowed_origins` configuration as an explicit list of full origins, default empty. Limit CORS to the public read/pair/rotation routes, never the internal Fleet route. Support the methods/headers actually needed by the bound routes: GET/POST/OPTIONS, Authorization, Content-Type, If-None-Match, plus Range/If-Range only for declared pack access. Expose ETag, X-Request-ID and required manifest/range headers. No `*`, `null` origin acceptance, cookie credentials or origin reflection without allowlist matching; vary by Origin.
- [ ] Test allowed and denied preflight, denied/null origins, same-origin operation and TLS with a normally trusted test CA. Browser Fetch cannot implement certificate pinning: do not bypass certificate errors or manufacture a fingerprint from discovery.
- [ ] Add `test:hub:node` and `test:hub:browser`, backed by real default fetch against the Task 10 harness. Validate the packed SDK in both Node and browser entrypoints, not only source-module imports.

```sh
cd /Users/owner/dev/source/teslatlas-service/teslatlas-sdk-typescript
npm run verify
npm run test:hub:node
npm run test:hub:browser
```

**Acceptance:** The packed SDK authenticates and reads actual Hub on each server target. Existing mock Node/browser conformance stays independently green. Browser cross-origin success has a real successful preflight and normal certificate validation; no mock route satisfies it.

## Task 5: Replace Viewer's disabled live path with the packaged SDK

**Files:** Modify Viewer `package.json`, lockfile, `src/data/create-data-source.ts`, `src/data/types.ts`, `src/app/use-viewer.ts`, the connection panel and affected views. Create `src/data/sdk-data-source.ts`, mapper/lifecycle unit tests and `e2e/live-hub.spec.ts`. Update browser support, SDK integration roadmap and build metadata documentation.

**Interfaces:** `sdk-data-source.ts` implements the existing data-source boundary through Task 4's public SDK. Its resource results distinguish present/null/unsupported/temporarily failed/retained stale data. Do not force current-Hub values into the fixture profile's required quality, revision or fingerprint fields.

- [ ] Write failing mapping tests for a known vehicle, battery `0`, battery `null`, null drive distance/duration, millisecond timestamps and separate estimated/rated range. Unknown locked state must remain unknown. Distinguish Hub UUID, manifest key and TLS identity.
- [ ] Install the exact SDK artifact and replace `UnavailableLiveDataSource` in live mode. Keep fixture mode selectable and explicitly labelled. Feed endpoint and a valid invitation into the real claim API; retain caller credentials in memory unless a separately implemented explicit storage policy is tested.
- [ ] Show real health/readiness, vehicles, current state and drive sessions. Render charges, quality, collector-cost/backup-age and remote device management as unsupported for this profile. Clearing local pairing clears the session; it does not claim to revoke a device. Do not reach Hub's private local control socket.
- [ ] Make snapshot loading resource-specific: one unavailable route cannot erase successfully read data. Keep retained data visibly stale during outages, prevent late requests repopulating a logged-out session, and cancel reads on endpoint/vehicle changes.
- [ ] Add real browser tests for pairing, two drive pages, ETag replay, reconnect, auth loss, wrong Hub, unavailable routes and logout. Assert actual network requests and seeded values. Existing `viewer.spec.ts` no-network fixture assertions remain fixture tests.

```sh
cd /Users/owner/dev/source/teslatlas-service/teslatlas-viewer
npm run typecheck
npm run build
npm test -- --run
npm run test:e2e
npm run test:e2e:hub
```

**Acceptance:** A built Viewer served from a separate trusted origin connects to every Hub target through the packed SDK, displays the exact synthetic values and sends zero requests for unsupported features. Record browser engine/version; WebKit automation is not a real Safari claim.

## Task 6: Add a separately bound current-Hub Swift product

**Files:** Add `Sources/TeslatlasCurrentHub/` with `CurrentHubClient.swift`, `CurrentHubModels.swift`, `CurrentHubBinding.swift`, `CurrentHubTransport.swift` and copied protocol-owned `Binding/` resources. Add `Tests/TeslatlasCurrentHubTests/` for binding, routes, transport, security and `CurrentHubLiveTests.swift`. Modify `Package.swift` and version/compatibility docs. Preserve `Sources/TeslatlasHubV1Compatibility/` and its exact historical binding.

**Interfaces:** Export product `TeslatlasCurrentHub` with `CurrentHubClient`, explicit endpoint/expected identity/credential storage boundary and async discovery, health/readiness, pairing/rotation, vehicles/current/drives APIs matching Task 3. Its profile hash and tested Hub version metadata are explicit. `TeslatlasHubSDK`/`TeslatlasCommands` remain the richer profile; `TeslatlasHubV1Compatibility` remains bound to historical Hub `v1.0.0`.

- [ ] Write tests from Task 3's independent artifact for discovery and optional headers, nullable current values, exact route/query encoding, lossless Int64 IDs, cursor identity/bounds, ETag/304 and bare-status errors. Do not reuse rich-profile DTOs implicitly.
- [ ] Implement the new product with bounded transport, redirect rejection, cancellation, trusted TLS and explicit credential redaction on Darwin and FoundationNetworking. Existing Linux bounded-loader code can guide transport reuse; verify its behavior instead of repeating stale documentation that Linux size bounds are missing.
- [ ] Preserve strict historical binding tests and exact `v1.0.0` source checks. Do not loosen the historical client's version equality to admit current Hub. Current-Hub profile negotiation uses tested profile/capability semantics with explicit tested versions, not unbounded CalVer acceptance.
- [ ] Add mandatory live mode using a private run config file. Missing host, selected vehicle, expected data or second page fails the requested suite; do not reuse `LiveHubBlackBoxTests` skip behavior. Cover trust failure, oversized chunked response, auth rotation and cancellation on both client OSes.

```sh
cd /Users/owner/dev/source/teslatlas-service/teslatlas-sdk-swift
swift package dump-package
swift test
swift build -c release
swift test -c release
swift test --filter CurrentHubLiveTests
```

**Acceptance:** Current product connects to each Hub target; native macOS and Linux client transport rows both pass. Supported Swift deployment targets remain explicit (currently iOS 17/macOS 14); these do not change Hub's macOS 13 server target. Historical adapter evidence stays separate.

## Task 7: Implement Home Assistant's real current-Hub polling path

**Files:** Add `custom_components/teslatlas_hub/current_hub_client.py` and checked current-profile resources. Modify `client.py`, `config_flow.py`, `models.py`, `const.py`, `coordinator.py`, `__init__.py`, `sensor.py`, other affected entity/diagnostic files, strings/translations and `manifest.json`. Add actual-Hub tests under `tests/integration/` and `tools/test-live-hub`.

**Interfaces:** `create_client()` returns a bounded production async client. Pairing consumes endpoint, pairing UUID, secret and device name; stores only the resulting device credential and identity metadata. Coordinator uses a single polling authority; profile absence of events means no stream task. Set manifest `iot_class` to `local_poll` for this supported integration.

- [ ] Replace the test asserting `_PendingProtocolClient` with failing real adapter contract tests. Verify probe is unauthenticated and checks same-Hub identity before any saved bearer is dispatched to a reconfigured endpoint.
- [ ] Implement TLS/trust validation, bounded async body reads, timeout, concurrency cap, redirect rejection and typed authentication/unavailable/contract errors using the HA-supported session boundary. No synchronous network calls in the event loop.
- [ ] Implement actual invitation setup and reauthentication. Keep manual endpoint configuration reliable. Do not claim zeroconf discovery unless real Hub advertisement and its identity/TLS fields are verified; otherwise gate that path truthfully.
- [ ] Poll vehicles and current state every 30 seconds by default, never overlap refreshes, cap in-flight current reads at 4, back off on transient errors and surface 401/expiry through reauth. Treat per-vehicle reads as separate observations, not an atomic global snapshot. Cancel all reads/timers on unload and reload.
- [ ] Map only bound source fields/units. Retain null vs zero and unknown lock state. Calculate telemetry age only from `observed_at_ms`; a missing timestamp is unknown, and a future timestamp outside a documented clock-skew allowance is invalid rather than fresh. Remove/gate fixture-only collector-health, Fleet-cost and backup-age sensors.
- [ ] Preserve stable entity IDs whose semantics match; explicitly retire unsupported ones. Test vehicle addition/removal, config-entry reload, session expiry, outage recovery and diagnostics redaction. Never treat a fixture-only stored entry as a valid live pairing without validation.
- [ ] Add real Linux HA runtime installation/config-entry tests targeting each Hub platform. Assert exact sensor values and that a later synthetic observation appears on the next poll. For this profile assert zero SSE subscriptions and no epoch/Last-Event-ID traffic.

```sh
cd /Users/owner/dev/source/teslatlas-service/teslatlas-home-assistant
uv sync --locked --group dev
uv run --locked pytest
uv run --locked ruff check .
uv run --locked ruff format --check .
./tools/test-live-hub
```

**Acceptance:** Real config-entry setup, polling, reauthentication, entity values and clean unload pass against each Hub target using the exact integration artifact/version. Keep the pinned HA `2026.8.3` lane; verify any additional supported HA versions explicitly. HACS publication is outside this execution.

## Task 8: Freeze Edge v2 delivery semantics in public contract artifacts

**Files:** Read `teslatlas-edge/docs/hub-delivery-contract.md`, `src/{protocol,delivery,spool}.rs` and related modules/tests. Create `teslatlas-protocol/profiles/edge-delivery-v2/2.0.0/` with profile, schemas, deterministic examples, sequence/ACK cases and hash manifest. Update Edge compatibility metadata/docs and protocol validation/generation tests. Preserve pinned bridge source/overlay provenance.

**Interfaces:** `edge-delivery-v2@2.0.0` defines existing `GET /v2/hub/batches/next` and `POST /v2/hub/acks`, mTLS plus dedicated bearer, stable/legacy IDs, batches, merged record/gap sequences and contiguous-prefix ACK semantics. All Hub worker/store tests consume these independent vectors.

- [ ] Specify exact existing v2 envelope/ID hashing, accepted event types, limits, sequence and replay behavior. Derive executable fixtures independently from prose/wire fields, not by copying the AGPL implementation into protocol.
- [ ] Cover v2 stable identity when receiver arrival time changes, payload-change identity, retained v1 aliases, gap notices, stale batch correlation, duplicate keys/IDs, oversized batches and lost ACK response. Preserve v1 behavior and spool format 2.
- [ ] Specify Hub disposition categories: projected telemetry, durable non-projection event, durable gap, duplicate, and rejected invalid envelope. Valid alerts/errors or valid but unprojectable record types must have durable reason/hash/identity evidence before ACK; malformed identity/auth data fails closed and remains visible, without advancing the ACK prefix.
- [ ] Replace misleading sample payloads with valid Fleet protojson where projection is expected. `{Soc:80}` is not automatically a valid Hub vehicle payload. Keep test records for alerts/errors and unsupported payloads to prove they cannot silently disappear or indefinitely block without a visible disposition.

```sh
cd /Users/owner/dev/source/teslatlas-service/teslatlas-edge
cargo test --locked --test protocol_contract
cargo test --locked --test delivery_contract
cargo test --locked --test spool_contract
```

**Acceptance:** Protocol and Edge agree on literal IDs/order/ACK bytes in independent vectors; receipt ownership is explicit. The new Hub consumer uses v2 only and never silently falls back to v1.

## Task 9: Implement Hub's durable Edge consumer

**Files:** Create Hub `src/collection/edge_delivery.rs` plus focused submodules as needed, `src/storage/db/edge_delivery.rs`, schema migration and tests. Modify `src/runtime/config.rs`, collector lifecycle wiring, module exports, `src/storage/db/observations_and_lifecycle.rs`, transaction helpers in `observation_persistence.rs`, and recovery/publication wiring. Add `hub/tests/edge_delivery_e2e.rs`; extend Edge fault tests without replacing existing double tests.

**Interfaces:** Introduce one internal transaction-owned Edge acceptance operation taking verified Edge installation identity, v2 sequence/IDs, classified payload/disposition and expected source/vehicle mapping. It returns the durable contiguous ACK frontier only after commit. The network worker consumes this result and the original batch correlation when emitting ACK. Map Edge/VIN/source to one existing configured Hub vehicle; do not create duplicate vehicle identities or overwrite TeslaMate history ownership.

- [ ] Write store tests proving receipt, aliases, sequence, raw observation/current/lifecycle effects and pending derived-export work share one SQLite transaction. Existing `accept_owner_observation_and_lifecycle` starts and commits its own transaction; extract a transaction-owned helper before composing Edge receipt writes. Do not wrap that public method and insert a receipt afterward.
- [ ] Separate application deduplication from delivery tracking. Keep one application receipt per Edge identity/stable event ID and separate per-sequence dispositions/aliases. Edge can legitimately re-enqueue an already-ACKed stable ID at a new `spool_seq` with changed `received_at_ms` and a new legacy alias: commit the new sequence/alias as a duplicate disposition, do not reapply telemetry, then allow ACK progress. Reject conflicting payload identity or reuse of the same sequence for a different item. Persist exact durable gap/non-projection dispositions; unknown valid events retain a bounded record/reason instead of fictitious telemetry.
- [ ] Persist the Edge path's bounded accumulator state, including per-field watermarks and split pack components, in that same acceptance transaction. Existing `FleetTelemetryAccumulator::restore` does not preserve all of those values. Version and validate the new stored state, and restore it before processing the next distinct event. A corrupted/unknown state fails visibly without ACK advancement; do not silently reset watermarks. Edge installation identity is an explicit trusted configuration binding; v2 currently supplies no public epoch field. A spool replacement/sequence reset requires a new explicitly bound lineage, not automatic reuse of old sequence receipts.
- [ ] Implement bounded outbound mTLS/bearer client, certificate trust and Edge identity binding, no redirect/downgrade, response/decompression limits, timeout/cancellation and backoff. Add opt-in `[collector.edge]` configuration. Validate that a selected vehicle/source uses a single intended ingestion authority; do not run the old direct receiver and new Edge source as accidental duplicate collectors.
- [ ] Process merged sequence order, commit the contiguous accepted prefix, then ACK. Re-read after lost response/stale batch; deduplicate before applying state. Publish accumulator memory only after durable success. Derived export failure after ingest commit must leave resumable work; receipt existence cannot suppress that recovery.
- [ ] Add supervisor integration and diagnostics for connected/backoff/auth-failed/blocked record/pending publication. Stop worker connections on Hub shutdown; resume after restart. Never expose Edge secrets through public discovery or client APIs.
- [ ] Exercise the fault table below against real Edge and Hub processes/stores using private temporary certificates and synthetic events.

| Injection | Required observable result |
| --- | --- |
| Raw insert, lifecycle write, receipt insert or commit failure | All transaction writes rolled back; no ACK; original sequence redelivered |
| Crash before commit | No receipt or application; replay applies once |
| Crash after commit before ACK | Receipt/data present; replay deduplicates; ACK advances once |
| Re-enqueue stable ID after completed ACK | New sequence/alias committed as duplicate; one application; restart and ACK continue |
| Restart between sparse or delayed distinct events | Same exact current/history as uninterrupted sequence, including per-field watermarks and split voltage/current components |
| Lost ACK response / Edge restart | Re-read batch/correlation; no duplicate Hub application or premature deletion |
| Gap interleaved with records | Exact merged order persisted; later-only ACK rejected |
| Alert/error/unprojectable valid event | Durable explicit disposition before ACK, no fake current-state value |
| Invalid certificate/bearer/identity or conflicting ID | No data write/ACK; redacted visible failure |
| Publication failure after ingest commit | Durable pending work survives restart and completes independently |

```sh
cd /Users/owner/dev/source/teslatlas-service/hub
cargo test --locked --test edge_delivery_e2e
```

**Acceptance:** Actual Hub SQLite state and Edge spool state match independent record IDs, exact ordering and expected values through every injected failure. Existing `tests/support/hub_double.rs` evidence is not accepted as this integration receipt.

## Task 10a: Add source bootstrap and Hub setup delegation

**Files:** Add a shared bootstrap under `hub/scripts/`, its focused tests and companion source-install manifest/schema under `hub/docs/compatibility/`. Extend Hub CLI/setup and local package inputs only enough to expose/delegate to the bootstrap. Put the bootstrap/control metadata in Hub's payload; keep all six companion sources, dependencies and outputs outside it. Add a Viewer CLI/static-serving entry point if its present package has none. Update the affected installation/versioning documentation and Hub provenance classification. Do not create companion `.pkg`, `.app` or DMG products.

**Interfaces:** Implement one noninteractive entry point for install, update, status, rollback and dry run with explicit `--components`, `--prefix`, `--hub-version` and machine-readable output. Hub setup invokes the same entry point for selected components. Use distinct optional HA configuration and Linux Edge target parameters; do not assume that either environment lives on a Mac Hub's host. Keep SDK/protocol artifacts usable as ordinary libraries/tooling. Read the specification's companion-installation contract before coding.

- [ ] Inventory the existing CLI and build commands in each independent repo. Use their pinned toolchains and dependency locks; keep the Viewer dependent on the exact newly built SDK tarball. Do not replace the SDK with source imports to make the bootstrap work.
- [ ] Define the cohort source catalog with allowlisted Git repository URLs, full immutable commits, source digests, calendar product version and profile hashes. Resolve “current” to the newest record explicitly verified against the installed Hub, defaulting to the same calendar cohort. Reject candidate/unbound records in remote production mode; accept explicit locally content-bound candidate sources only in the local verification mode. A moving catalog may select an immutable record but may not supply arbitrary shell commands.
- [ ] Fetch/build as the intended unprivileged user into versioned staging directories. Verify source identity/version/profile before executing build scripts. Use fixed component build recipes, bounded subprocess/network behavior and a per-prefix installation lock. Validate the complete selected component set before activation. Record installed source/dependency/output hashes in a local receipt that excludes itself from its hash input.
- [ ] Activate a successful set atomically where the target supports it, with recoverable markers for external HA/Edge installation steps. A failed or interrupted operation preserves the prior active set. Repeat the identical installation without rebuilding. Keep runtime data, credentials, HA configuration/registry identity and Edge spool outside replaceable code directories; rollback restores code and only reverses compatible changes, never discards newer data.
- [ ] Add Hub CLI/setup delegation with explicit component selection and machine-readable progress/failure. Do not fetch/build network source as root inside macOS package postinstall. Keep the Hub's own existing macOS app/service and Debian installation behavior, including migration/upgrade safeguards.
- [ ] Test resolver rejection (wrong repository, ref, product version, profile, missing tools, unsupported target), selection of the highest admitted compatible cohort, staging/activation failure, interrupted resume, same-input no-op and rollback. Run real local candidate source builds/install smoke checks in isolated macOS and Debian environments. Exercise Git transport against immutable test inputs separately; do not label a local source snapshot as a public GitHub download.
- [ ] Pass focused independent review, then freeze the resulting inputs for Task 10's final artifacts and installed-runtime matrix. Record remote candidate availability as pending until separate source publication makes those commits reachable. Do not publish to satisfy this task.

**Acceptance:** Selected companions install through one bootstrap/Hub setup route with no companion Mac installers or embedded companion payloads. Repeated and failed installations preserve the active setup; evidence identifies exact sources and built outputs. Public source availability, installation behavior and actual Hub connectivity are separately recorded.

## Task 10: Build the mandatory cross-platform integration harness

**Files:** Extend Task 3's `hub/tests/interop/seed.rs`, `hub/tests/interop/scenario.json` and `hub/tools/interop/fixture.py`. Create `hub/tools/interop/run.py`, `hub/tools/interop/test_run.py`, `hub/docs/compatibility/matrix.json`, and `hub/docs/compatibility/receipt.schema.json`. Integrate the real client commands already defined in Tasks 3–7 and wire Task 9. Keep raw/private artifacts outside repositories.

**Interfaces:** Implement `python3 hub/tools/interop/run.py --config PRIVATE_CONFIG --require-complete --receipt OUTPUT`. `PRIVATE_CONFIG` gives absolute candidate binary/package/profile paths, endpoint/trust/credential file paths and host mappings. It contains no inline secret values in command arguments. The runner seeds its own synthetic stores, uses real networking, invokes actual client artifacts and emits a validated receipt. Missing matrix cells/skips/prerequisites return nonzero.

- [ ] Define a deterministic scenario: two vehicles; at least five completed drives with an equal-start-time tie and known descending IDs; page size 2 giving three pages; one charge/history seed for preservation checks; nullable fields; known zero values; one later observation; Unicode names. Store literal expected IDs/time/order/value vectors independently of the seed implementation. Reopening the seeded database must reproduce the same projection facts.
- [ ] Start Hub from the exact candidate binary with isolated data/config, geocoder/terrain disabled and collector egress disabled. Use both a loopback development lane and a TLS/paired-device lane. Loopback plaintext disables pairing/auth in current Hub, so it cannot satisfy authentication acceptance. Use normal trusted test CA setup for TLS clients/browser.
- [ ] Create invitations with the supported Hub CLI, route secret-bearing JSON directly to private files/pipes, and claim through production client APIs. Seed data through a harness-only helper; do not add an unauthenticated production data-seeding endpoint. Use the supported local control command for revocation.
- [ ] Run all required rows below against each Hub target. Require a real request transcript summarized by method/route/status/request ID, plus independent expected-vs-actual data assertions. Redact bearers, invitations and raw private telemetry.

| Client/producer | macOS arm64 Hub | Debian 13 amd64 Hub | Debian 13 arm64 Hub |
| --- | --- | --- | --- |
| Protocol `hub-http-v1` actual adapter | Required | Required | Required |
| Packed TypeScript SDK, Node | Required | Required | Required |
| Packed TypeScript SDK, real browser/CORS | Required | Required | Required |
| Built Viewer through packed SDK | Required | Required | Required |
| Current Swift product | Required | Required | Required |
| Installed Linux Home Assistant integration | Required | Required | Required |
| Linux Edge v2 to real Hub | Required | Required | Required |

- [ ] Additionally run Swift transport/cancellation/body-limit tests with both native macOS and Linux clients. Record browser engine support actually exercised. HA on a Linux VM hosted by a Mac remains a Linux HA runtime.
- [ ] Bind cases to each client's declared surface. All HTTP clients require discovery identity/profile, unauthenticated discovery, bad/expired/replayed invitation, real auth, credential lifecycle/reauth, revocation, unknown vehicle, exact current values, endpoint restart, outage recovery and unsupported-operation zero-request behavior. Protocol, both SDKs and Viewer additionally require three-page drive order with no duplicates/gaps, terminal cursor, ETag/304 and wrong vehicle/filter cursor. HA's polling integration does not gain an unused drives API merely for this gate. Test rotation APIs in protocol/SDKs/Viewer; test the resulting credential loss and reauthentication in HA. Keep every platform matrix row mandatory.
- [ ] Verify existing Hub signed manifest, pack hash, Range-resume, no-op and schema-2.2 regression behavior remains intact. This prevents browser/config/profile additions breaking existing App consumers; do not edit App to hide server regressions.
- [ ] Run required repo gates once per final relevant source state. Use exact pinned dependencies and isolated caches. Existing commands include:

```sh
# In hub/
cargo fmt --check
cargo test --locked
cargo clippy --locked --all-targets
cargo test --locked --test tls_import_e2e
./scripts/test-linux-packaging.sh
./scripts/test-macos-packaging.sh
./scripts/test-macos-appkit.sh

# In teslatlas-edge/
cargo fmt --check
cargo test --locked
cargo build --locked --release
./scripts/test-fleet-telemetry-bridge.sh
```

- [ ] Build/install candidate packages in isolated target environments and test actual service start, health/readiness, TLS config, endpoint reachability after restart and clean stop. Reuse `hub/scripts/build-macos-app.sh` and `build-deb.sh` with verified binary/legal-bundle inputs. Current Debian docs say Fleet companions are omitted; core HTTP compatibility does not prove complete Fleet collection. A Fleet/Edge acceptance lane must explicitly supply its verified companion requirements or record it pending.
- [ ] Test the real macOS app/LaunchAgent packaged service and Debian systemd service, not only `cargo run`. Do not install over the owner's live Mac instance; use an isolated macOS test account/VM and independent Linux VMs. TLS trust modifications stay in disposable test environments.

Minimum receipt data:

```json
{
  "schema_version": 1,
  "product_version": "2026.36.1",
  "profile_id": "hub-http-v1",
  "profile_revision": "1.0.0",
  "source_identity_fields": ["repo", "head", "dirty_patch_sha256", "untracked_source_manifest_sha256"],
  "artifact_identity_fields": ["name", "embedded_version", "sha256"],
  "runtime_identity_fields": ["os", "architecture", "native_or_emulated", "service_mode", "tool_versions"],
  "case_result_fields": ["id", "status", "command", "exit_code", "expected", "actual", "evidence_path"],
  "allowed_case_statuses": ["passed", "failed", "pending", "not_applicable"]
}
```

The example product version is replaced by Task 1's allocation. Implement the actual JSON Schema with required values and reject missing artifact/source identities. `not_applicable` requires a profile-defined reason and cannot excuse a required matrix row. Exclude generated evidence from its own hash input to avoid self-referential digests.

**Acceptance:** All required cells pass real process and packaged-runtime checks. Exact binaries/packages/profile/source inputs are recoverable from the receipt. Missing hosts remain pending and the aggregate exits nonzero; a local fixture pass cannot close them.

## Task 11: Use the authorized TeslaMate copy and Fleet token when needed

**Files:** Read the spec's private-resource section, the VPS skill, VPS `AGENTS.md`, canonical VPS services/backup/secret-location docs, Hub migration/Fleet setup docs, and current credential/import code. Add private harness support under `hub/tools/interop/` with redaction tests. Store raw backups/tokens only in the private run area; check in only synthetic fixtures and redacted procedures.

**Interfaces:** The private lane reuses the known VPS address and saved TeslaMate config paths. It loads a correctly identified Fleet credential using Hub's existing secure boundary and records only a credential-source path/reference, provider, scope summary and refresh-owner decision. Real-data evidence augments synthetic acceptance; it does not retroactively make mocked tests live.

- [ ] Require Task 10's isolated contract/auth/transaction gates first. Then read live VPS metadata through `<private-path>`; identify actual TeslaMate/PostgreSQL containers, schema/application version and available completed backup. Do not print `.env`, tokens or raw Docker inspection environment. Never run `sync.sh`.
- [ ] Prefer an existing consistent backup or stream a read-only consistent PostgreSQL dump over `ssh -p <ssh-port> <user>@<server-ip>` to an owner-only local file. Use the actual discovered database/container and the saved credentials; do not hardcode a guessed DB username. No remote temporary dump, source service stop, upgrade, writeback or cutover is needed. Hash the completed transfer and reject truncation.
- [ ] Restore into an isolated PostgreSQL runtime matching the dump's required server/tool version. Keep network access to Tesla disabled and do not start a copied TeslaMate collector with live tokens. Preserve the unmodified snapshot. Rehearse restoration and record successful schema/query verification before describing the copy as usable.
- [ ] Run Hub source compatibility checks against the restored copy. Require the exact reviewed v4.2-compatible schema and truthful runtime-version acknowledgement. If necessary, migrate a second copy in isolation; never upgrade the VPS or bypass a newer/older-schema rejection. Prevent credential refresh/telemetry reconfiguration while migration tools run.
- [ ] Import history without taking production refresh ownership. Audit the current `migrate` credential requirements: it currently couples migration to a legacy credential path, with `--online-snapshot` and a hidden preserve-existing-credentials option. Use a supported proved history-only/preserve-account path; if insufficient, add a focused history-only harness/import path with tests proving credential tables unchanged and zero Tesla egress. Do not satisfy it with live copied legacy refresh credentials or pretend the current CLI has a general history-only flag.
- [ ] Compare selected-car source content to Hub projection and each consumer using independently normalized row-content hashes, IDs, ordering, null counts, UTC bounds, totals and justified transformations. Matching row counts alone is insufficient. Include geofence/billing/tariff values where part of the reviewed projection; list omitted or transformed fields explicitly. Keep raw routes/positions private.
- [ ] Identify the authorized Tesla Fleet credential through existing Hub storage/configuration and supported secure loader. The MyTeslaMate prefill file is a different credential class. Verify metadata/region/scope/expiry without logging values. Designate exactly one refresh owner before refresh; prefer bounded read-only discovery and already-admitted passive observations. Missing usable credentials are a recorded private-lane blocker, not a reason to send a different token.
- [ ] Feed credential material to Hub through the supported private storage/stdin boundary (current CLI `setup-fleet` reads bounded JSON from stdin). First inspect that path's side effects; use only the read-only subset allowed here. Do not call wake/commands, `configure-fleet-telemetry`, registration APIs, or change the existing live receiver policy. Prefer existing accepted passive Fleet traffic for provenance checks. Edge and clients receive only their own dedicated credentials.
- [ ] Record a starting observation watermark, then prove a strictly newer durably committed observation with `observation-watermark`/`verify-observation`, and show its data through the clients. Define the observation window and expected event availability before the run. If no passive event arrives, record pending; a sleeping vehicle or elapsed timeout is not proof of broken compatibility or permission to wake it.
- [ ] For real Tesla-to-Edge provenance, reuse an already-authorized available ingress if one exists without changing production policy. Otherwise retain synthetic real-process Edge acceptance and explicitly mark real-Tesla ingress pending; token possession alone does not authorize receiver re-registration. Record any additional concrete external action separately from completed work.

**Acceptance:** Known resources are reused autonomously within scope; VPS remains unchanged; copy restore and content preservation have explicit evidence; no credential values enter logs/repositories; no second refresh authority runs. Report precisely whether the run proves real history, Fleet read-only access, passive new observations and/or actual Tesla-to-Edge ingress.

## Task 12: Verify upgrades, reconcile evidence and finish the cohort

**Files:** Update all seven compatibility manifests/current support docs and Hub `docs/compatibility/{execution-state.json,matrix.json,ecosystem-release.json}`. Create `hub/docs/compatibility/acceptance.md` and a redacted receipt index. Preserve historical release/profile fixtures and all unrelated changes.

**Interfaces:** Final output names the shared version, each component source/artifact/profile digest, completed matrix cells, supported and unsupported features, upgrade results, private-lane scope and any blockers. It is an agent-readable handoff for a separate publication instruction, not publication itself.

- [ ] Rebuild and test each component's distributable artifact from the final inputs. Verify actual embedded versions and package contents; no metadata-only renaming. Use native package conventions without changing wire versions or injecting calendar values into upstream bridge/version fields.
- [ ] Test upgrade from each previously distributed relevant component artifact to the candidate in isolated environments. If a sibling has never been distributed, record that with checked tag/release evidence and test fresh installation; do not invent a predecessor release. For Hub preserve store content, installation UUID, paired devices, configuration and required pack/query semantics. For HA preserve matching registry IDs; for Edge verify spool-format admission and pending-record survival; for clients clear only state invalidated by an actual identity/profile change.
- [ ] Define mixed-version rollout behavior explicitly: before all artifacts are installed, current-profile clients either negotiate the supported profile or fail with a clear unsupported-profile result before credential use. Retain existing historical/richer tests; do not claim an untested previous release is supported. Test the intended Hub-first/client-first rollout cases using actual immutable predecessor artifacts where available.
- [ ] Run version and artifact-pin checks after all generated changes. Re-run only suites affected by new edits or unresolved failures; preserve the full final gate receipts. Check no source change occurred after the receipt fingerprints were calculated.
- [ ] Dispatch independent review of the final raw contracts, credential/origin handling, Edge transaction/ACK fault evidence and matrix completeness. Review must inspect evidence and implementation, not just worker summaries. Fix findings and rerun their affected gates.
- [ ] Recheck all Git statuses and preservation fingerprints, including dirty `app/`. Report only files changed for this plan. Ensure secrets/raw real data/private backup files are absent from package contents and intended source diffs.
- [ ] Produce final receipt and handoff. Set `execution-state` complete only when all mandatory synthetic/platform/package gates pass; keep separately requested real-data conditions explicit if externally pending. A reviewer, schema pass or successful build alone cannot close the objective. Stop before commit/push/tag/upload unless a later instruction explicitly authorizes them.

Final handoff fields:

```text
cohort_version
component_versions_and_source_fingerprints
contract_profile_hashes
artifact_hashes_and_embedded_versions
required_matrix_passed_failed_pending_counts
upgrade_and_mixed_version_results
real_history_fleet_and_edge_provenance_scope
unsupported_capabilities
remaining_external_actions_with_exact_reasons
receipt_index_path
unrelated_workspace_preservation_result
publication_performed=false
```

## Execution resume checkpoint

Read `hub/.superpowers/sdd/2026-09-05-hub-ecosystem-compatibility/progress.md`, `hub/docs/compatibility/execution-state.json`, current diffs and source-bound reports before selecting a task. The unchecked task lists define outcomes; they are not instructions to recreate completed work.

- Tasks 1–5 and 8 have accepted scoped evidence. Task 7's first correction round passed independent review with one deferred cleanup issue. Task 6's first correction round is undergoing independent review. Task 9 is finalizing its durable consumer and real-runtime evidence. Recheck the state file because these statuses continue to change.
- The browser HTTP 304 defect, Viewer selective-resource/cursor defects and initial Swift Linux delegate stall are resolved in their scoped reports. Do not reopen them from the superseded planning checkpoint. Final artifacts still need the complete cross-platform Task 10 matrix after the remaining source changes.
- Task 10a implements the owner's later CLI/Git-bootstrap requirement. Its Viewer CLI slice can run independently; serialize Hub bootstrap/CLI/package changes after the Task 9 writer freezes its input. The six companions need no separate Mac installers or embedded companion payloads.
- Candidate `2026.36.2` is allocated locally and remains unpublished. Retain its identity; confirm publication state before any later distribution step. Public profiles remain `hub-http-v1@1.0.0` and `edge-delivery-v2@2.0.0` with the accepted hashes in their reports.
- Retained original local Hub `2026.36.1` macOS/ARM64 Debian/AMD64 Debian packages have been installed, paired, restarted and stopped in three isolated VMs. Their private 60-table/configuration/identity baselines are ready for Task 12 candidate upgrades. Keep these separate from earlier freshly source-built predecessor preparations. No candidate upgrade has yet been accepted.
- Preliminary Go/build-host repairs, source builds and installed-service checks are retained evidence, not final-cohort acceptance. Rerun only checks invalidated by source/toolchain changes or unresolved failures. Keep real credential/history validation, source publication and final matrix status explicit.

The source inventory in the specification remains the historical planning baseline. Current implementation is authorized by the active goal. Preserve unrelated edits, all retained evidence and existing repository histories; no commit, push, tag, release upload or live VPS change is authorized by this checkpoint.
