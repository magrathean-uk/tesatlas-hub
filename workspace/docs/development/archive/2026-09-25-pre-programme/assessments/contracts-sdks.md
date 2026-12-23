# Protocol and SDK assessment

Date: 2026-09-08

This assessment covers the three public contract/client roots that consume the
current Hub HTTP surface. It is planning evidence for the Hub ecosystem plan;
it is not a release or compatibility claim. The active Hub matrix identifies
product version `2026.36.2`, profile `hub-http-v1@1.0.0`, and manifest digest
`b80d940e8edd15896c797f659dd76e08c8b2cf2229e8386d96342b1fa4c7d926`.

The three roots are libraries and test adapters. None is a Hub service, systemd
unit, LaunchAgent, `.deb`, macOS package, or Docker runtime. Hub owns installed
service setup, private SessionInput/configuration, target lifecycle, controller
observations, cleanup and receipt admission. Docker definitions in these roots
are local source/test environments only.

## Authority and baseline

The workspace authority is `WORKSPACE_AUTHORITY.md`; the controlling plan is
`docs/superpowers/plans/2026-09-05-hub-ecosystem-compatibility.md` and its
2026-09-08 continuation. Each repository remains an independent `main`
checkout. No build, install, cleanup, commit, branch, push or live operation
was performed for this assessment.

| Root | HEAD | Working-tree state | Role | Current evidence status |
| --- | --- | --- | --- | --- |
| `teslatlas-protocol` | `05225bd5b2f56885025180d68fedf3a42baaa90b` | 35 changed/untracked entries | Source-neutral contracts, profiles and JSONL conformance adapters | Local profile/reference gates passed; current-Hub profile remains `candidate`; installed rows have no accepted receipts |
| `teslatlas-sdk-typescript` | `b1cd548fef7ddd26be2637c14bb435480166cef7` | 31 changed/untracked entries | Browser and Node transport/client bindings | Local/package/consumer gates passed; all six installed Node/browser cells are blocked |
| `teslatlas-sdk-swift` | `51494612db6aa3d0b0dafd08001ce432befa7fbf` | 45 changed/untracked entries | Strict protocol, historical Hub-v1 and current-Hub Swift products | Local macOS and Linux-arm64 evidence exists; iOS runtime, Linux-amd64, live Hub and installed rows remain open |

The dirty files are pre-existing task work and must be preserved. The
assessment does not interpret any dirty-tree plan or generated artifact as a
publication-ready source identity.

The checked-out host currently reports Node 26.8.1/npm 11.19.0, Python 3.9.6,
Swift 6.4/Xcode 27, Rust 1.98 and Docker client 29.8.0 with no local Docker
server. Repository minima differ: Protocol and the Swift matrix tools require
Python 3.11; TypeScript pins Node 26.7.0/npm 11.19.0; SwiftPM uses tools
version 6.0. Prior receipts used an explicit Colima Linux arm64 engine and
must not be represented as native host or amd64 evidence.

## Protocol: `teslatlas-protocol`

This root correctly owns public, implementation-neutral wire contracts. It
retains rich profiles `1.0.0`, `1.1.0`, `1.2.0` and Edge delivery `2.0.0`,
and adds the separate current-Hub profile `hub-http-v1@1.0.0`. The current
profile describes eight routes: discovery, health, readiness, vehicles, current,
drives, claim and rotation. It declares bounded responses, opaque cursor
binding, signed 64-bit wire integers, exact field semantics, TLS/pairing
rules, and explicit unsupported rich-profile features. Its profile case file
contains 24 route/vector cases; the Hub installed matrix contract contains 21
required lifecycle cases.

Local evidence recorded in `teslatlas-protocol/docs/verification.md` and the
archived Protocol task is strong for contract content: 128 unit tests and 31
rich-profile runs passed, focused current-Hub matrix/adapter tests passed
26/26, and the offline Docker gate passed 133 tests on Linux/arm64. These are
source/package or reference evidence. They do not prove a running Hub,
native process provenance, installed service lifecycle, or target acceptance.

The current-Hub adapter intentionally fails closed without a Hub-owned private
descriptor/SessionInput. The three required rows are macOS arm64, Debian 13
arm64 and Debian 13 amd64; all are presently blocked. The offline arm64 image
gate is useful package evidence, while amd64, container-to-Hub smoke, native
fixture execution and installed receipts remain unverified. Protocol's own
`compatibility/hub.json` is still `candidate`, with a null profile SHA and no
tested Hub versions; it must not be upgraded by copying SDK metadata.

Protocol milestones for the master plan:

1. Hub independently reviews the profile against raw current-Hub responses
   and admits the exact canonical manifest. Acceptance is the profile hash,
   route/case evidence and a review that rejects rich-profile substitutions.
2. Hub supplies fresh private descriptors after service/bootstrap setup. Run
   the adapter separately on macOS, Debian arm64 and Debian amd64, requiring
   all 21 cases, exact source/profile/runtime identities, retained raw and
   normalized evidence, controller lifecycle and cleanup acknowledgement.
3. Only accepted receipts populate `compatibility/hub.json`; a source-only
   final freeze then rechecks generated artifacts and all historical profiles.

Do not add Hub internals, deployment automation or generated SDK code here.
The current `Dockerfile` remains a checker image, never a Hub runtime.

## TypeScript: `teslatlas-sdk-typescript`

The package is `@teslatlas/sdk` version `2026.36.2`. It exposes the existing
richer protocol client plus separate `createHubClient` bindings from both
`./node` and `./browser`. The current-Hub client validates discovery, origin,
capabilities, invitation URI/TLS-pin material, typed errors, opaque cursors,
strong ETags, empty `304` bodies, bounded streamed bodies and credential
lifecycle. Credential storage remains caller-owned. The five-file
`examples/hub` consumer is a package consumer, not a service.

The SDK is generated from Protocol artifacts through `protocol/lock.json` and
has a current-Hub bundle pin of `b80d…c7d926`. The local acceptance record
reports format/lint/typecheck, 271 unit tests, 25 Node/browser conformance
tests, 52 protocol tests, an 81-member package check, clean/stale package
consistency and an external Node/Chromium consumer check. This is package and
consumer evidence, not live Hub or installed service evidence.

There is an artifact identity item to resolve before installed admission:
the current acceptance record says the exact Node 26.7.0 pack is
`03ddddf132185056d60a490bc5237b3f6213d8e212209cfe111be5e09cf0a75c`, while
older Hub-bound candidates include `4602b950…` and the archived SDK task
reported `f7a311…`. Extracted entry bytes and member counts were reported
stable, but archive bytes are not interchangeable for admission. Hub must bind
one freshly reproduced archive and reject every other digest; then the source
candidate, Hub registry and receipt must all use that same digest. The current
Hub matrix also pins Node `v26.7.0` and its runtime hash.

All six SDK installed cells are blocked: Node and browser actors on macOS,
Debian 13 amd64 and Debian 13 arm64. The SDK scripts correctly stop when
`TESLATLAS_HUB_HTTP_CONFIG` is absent. Remaining evidence requires Hub-owned
installed service identity, trusted CA/origin, browser witness, private pairing
inputs, service restart/outage/revocation behavior and retained receipts. A
fixture server, mocked Fetch, CORS bypass, or Hub user-process harness cannot
fill these cells.

TypeScript milestones:

1. Freeze the exact package source/archive/runtime tuple and update Hub's
   source-bound actor contract only after an independent pack and consumer
   check. Acceptance includes the 81-member inventory, package entry hashes,
   runtime hash and one digest in every registry/receipt.
2. Run Node and real-browser actors through Hub's fixed installed registry on
   all three targets. Require all 21 common cases plus browser CORS/TLS cases,
   actual wrong-secret `401`, restart/revocation/re-pair, and teardown.
3. Admit the package only from the exact owner-staged archive; keep the
   compatibility record `candidate` until Hub accepts every required cell.

No TypeScript task should build a daemon, install a service, provision Azure,
or place credentials in the package.

## Swift: `teslatlas-sdk-swift`

Swift Package Manager publishes four library boundaries: `TeslatlasHubSDK`,
`TeslatlasCommands`, `TeslatlasHubV1Compatibility` and `TeslatlasCurrentHub`,
plus a small example executable. The strict 1.2 protocol client, the pinned
historical Hub v1.0.0 client, and current `hub-http-v1@1.0.0` client remain
separate. `TeslatlasCurrentHub` supports discovery, health/readiness, claim,
rotation, vehicles, current state and bounded drives; unsupported operations
fail before network I/O. Apple uses URLSession/Security and Linux uses the
existing OpenSSL-backed libcurl shim. The package and Docker image are not Hub
services.

The current binding carries the same candidate profile digest
`b80d…c7d926` and product version `2026.36.2`. The working plan records local
release non-live 139/139, adapter 27/27, all 25 synthetic cases for both actor
shapes, native macOS consumer 1/1, iOS target compilation and Linux arm64
container evidence. Its development record reports 148 non-live Linux-arm64
tests in the explicit Colima run. These records are distinct from live or
installed acceptance; the earlier archived task's 134-test count is historical
and must not be merged into the current total without a fresh receipt.

Open gates are material: SwiftPM has no iOS XCTest application host for
simulator runtime execution; physical-device runtime is untested; Linux amd64
was not executed; live Hub credentials/TLS are absent; and Hub has not yet
admitted a Swift fixed registry entry or supplied complete SessionInput,
launcher, Docker rebinding and runtime callbacks. The prior Debian arm64 guest
is quarantined. The three installed rows are macOS arm64, Debian 13 amd64 and
fresh Debian 13 arm64, each requiring both current-Hub actors and all 25 cases.

Swift milestones:

1. Keep the local package, Apple compile/macOS consumer and Linux arm64
   evidence as separate receipts. Supply an iOS XCTest host and run the
   production Apple transport if iOS runtime is required for the release bar;
   compilation alone remains compile evidence.
2. Hub adds and independently reviews the fixed Swift registry entry,
   hash-bound source/product/profile/phase inputs, native macOS and Linux
   worker launchers, and controller/cleanup callbacks. Swift must not simulate
   this Hub-owned seam.
3. Execute both Swift actors across the three installed rows, requiring 25/25
   cases per actor/target, real TLS and wrong-secret `401`, restart/revocation/
   re-pair, cursor/ETag provenance, bounded deadlines and cleanup. Only then
   change the candidate compatibility record.

## Cross-root dependency order

The minimum dependency chain is:

`Hub current HTTP implementation and installed service` → `Protocol profile
review/admission` → `TypeScript archive and Swift binding freeze` → `Hub fixed
registry and private SessionInputs` → `three-target installed matrix` →
`compatibility receipts and source-only final freeze`.

The profile digest is currently present in the SDK bindings but intentionally
not accepted in Protocol or the sibling `compatibility/hub.json` records. Keep
product version `2026.36.2` separate from wire revisions (`hub-http-v1@1.0.0`,
rich protocol `1.2.0`, SwiftPM tools version and package/runtime identities).
Do not call calendar-version alignment compatibility proof.

Hub's `docs/compatibility/execution-state.json` records Tasks 1–9 complete,
Task 10 source gates complete but installed runtime pending, Task 10a approved
with installed matrix pending, and Tasks 11–12 pending. This is consistent
with the three SDK assessments: continue Hub-owned runtime/bootstrap/.deb/pkg
work there, while SDK/protocol follow-up is limited to exact source/contract
rebinding and consuming accepted receipts.

## Historical plans and evidence to preserve

The following are superseded as execution authorities but remain useful
specifications or evidence and must not be deleted:

- Root `docs/superpowers/plans/2026-09-05-hub-ecosystem-compatibility.md` and
  `docs/superpowers/specs/2026-09-05-hub-ecosystem-compatibility.md` remain the
  ecosystem acceptance authority; the 2026-09-08 continuation selects the
  current milestones.
- Protocol `docs/plans/2026-08-30-foundation.md` and
  `docs/superpowers/plans/2026-09-08-working-product-plan.md` preserve contract
  and adapter work; its `docs/verification.md` is the current evidence record.
- TypeScript `docs/plans/2026-08-30-foundation.md`,
  `docs/superpowers/plans/2026-08-30-sdk-foundation.md`,
  `docs/superpowers/plans/2026-08-31-protocol-client-reconciliation.md`, their
  specs, and the 2026-09-08 working plan preserve design and local gate history;
  `docs/acceptance.md` is the current package evidence record.
- Swift `docs/plans/2026-08-30-foundation.md`,
  `docs/superpowers/plans/2026-08-30-protocol-gated-foundation.md`, its spec,
  and the 2026-09-08 working plan preserve the three-boundary design and
  current residual gates; `docs/development.md` and `docs/current-hub.md`
  describe the current evidence limits.

Archived task summaries corroborate the same boundary: Protocol local gates
were 128/31 with installed rows blocked; TypeScript local verify was green with
installed rows blocked by missing Hub config; Swift local package/adapter gates
were green while live, iOS runtime, Linux amd64 and installed rows remained
open. These archived receipts are supporting evidence only; revalidate any
identity that changes before admission.

