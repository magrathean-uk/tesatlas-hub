# Verification evidence and limits

This page records the current bounded evidence for product `2026.36.2`. It
distinguishes accepted source/runtime journeys from installation, publication,
real-data, and full-platform claims that have not been accepted.

Neither a published profile nor a passing conformance run establishes that a
current installed Hub, SDK, or App implements it.

## Profile status

The table separates what a Hub serves from what a runtime has accepted. A serving
state describes the retained profile files and the Hub source; it is not an
installed-Hub, App or SDK acceptance.

| Contract | Recorded position |
| --- | --- |
| Current-Hub HTTP `hub-http-v1@1.2.0` | Retired as an advertised revision. Frozen profile bytes, including the historical `status: served`, are preserved. Served until the `1.3.0` change; a current Hub now names `1.3.0` and serves a superset that a `1.2.0` client reads. A fresh native conformance run through the interop smoke passed 61 of 61 cases, complete, from the G2-2 P1 commit: native 61/61, receipt `receipt-conformance-1.2.0-<P1 sha>.md` (PROVISIONAL until R-P runs). The offline profile checks run in `./tools/check`. |
| Current-Hub HTTP `hub-http-v1@1.3.0` | Served. The minor a current Hub names in discovery: the `1.2.0` contract plus neutral key names, each old key kept as a deprecated alias with the same value. The offline profile checks and the unit suites run in `./tools/check`; the 59 native cases (`conformance/hub_http_13.py`) run against a Hub with a private descriptor. Hub and client runtime admission is separate and remains open. |
| HTTP readiness `hub-http-v1@1.3.1` | The 1.3.0 runner also checks the [readiness correction](current-hub.md#readiness-correction) against 13 offline cases. The runtime durability test remains separate. |
| Current-Hub HTTP `hub-http-v1@1.4.0` | Served only to a drives list or single drive request that selects it; discovery keeps naming `1.3.0`. The unit suites in `./tools/check` cover the profile files and their digests. No client acceptance is claimed. |
| Hub sync `hub-sync-v1@1.3.0` | Served for the legacy and lineage 2.1 path. 65 deterministic conformance cases run in `./tools/check` and `./conformance/run`. Hub and App runtime admission is separate and remains open. |
| Hub sync `hub-sync-v1@1.4.0` | Served through its selector. Its profile files are retained and digest-bound; the unit suites run in `./tools/check` and the conformance runner does not run it. Hub and App runtime admission is separate and remains open. |
| Hub sync `hub-sync-v1@1.5.0` | Candidate. A Hub running the live overlay serves 1.5. Other Hubs return an empty `406` for that selector. The unit suites in `./tools/check` cover the retained profile files and their digests. No runtime acceptance is claimed. |
| Hub sync `hub-sync-v1@1.6.0` | Candidate, served. The pack bundle route is named in discovery to a client that selects it. The unit suites in `./tools/check` cover the profile files and their digests. No runtime acceptance is claimed. |
| Hub sync `hub-sync-v1@1.7.0` | Candidate, served. The live wait route is named in discovery to a client that selects it; it includes `1.6.0`. Same checks and limit as `1.6.0`. |
| Hub sync `hub-sync-v1@1.8.0` | Candidate, not for new clients. The Hub returns an empty `406` for every history that holds more than the three root rows. Same checks and limit as `1.6.0`. |
| Hub sync `hub-sync-v1@1.9.0` | Candidate, served for a head whose stable chunks the Hub has built; otherwise an empty `406`. Same checks and limit as `1.6.0`. |
| Receiver envelope `receiver-v1@1.0.0` | Implemented in the Hub source and not offered: the Hub refuses the configuration that turns its receiver route on. Evidence: the independent profile tests T1 (`tests/test_receiver_profile.py`) and the Hub route tests T2 (`receiver_answers_the_profile_vectors` in `src/api/server/tests/receiver.rs`) against the same vectors. Edge delivery (`edge-delivery-v2@2.0.0`) was retired; its dated evidence below is historical. |

The [contract corrections](../../README.md#contract-corrections) preserve the
advertised versions. The offline gate checks the corrected OpenAPI references,
linked signatures, SQLite metadata, the corrected 1.4.0 case list and receiver
boundary cases.

## Canonical bindings

| Contract | Revision | Manifest SHA-256 |
| --- | --- | --- |
| Current-Hub HTTP | `hub-http-v1@1.3.0` | `28957c2dfcca9efeefc7d7fee230ef769ee3c73833e60e0b0769d93bcf8b7221` |
| HTTP readiness correction | `hub-http-v1@1.3.1` | `d7a0d695a7286f9497e512d0e4dbea0894d094c64abae36e4a21c9e445d53766` |
| Current-Hub HTTP | `hub-http-v1@1.2.0` | `7aa26deeaa9052bc77e0a6f58b89422fa21ef0ec2fd53cec1adab0361db5f7e1` |
| HTTP correction | `hub-http-v1@1.3.2` | `cc3a848dd191fdc428ad09c6bcac6f6c6a0ea0e7eaed89daa1ca86bf8e71f5af` |
| HTTP correction | `hub-http-v1@1.4.1` | `5e668853144a0fa285d23a15fbb48772a937e329d05d94b9a21ed736fe91ad8c` |
| Sync correction | `hub-sync-v1@1.3.2` | `9e7973fb10b3c3100391292e511ce8c3738e1862b59f217e17fbf8ddeb6dac75` |
| Sync correction | `hub-sync-v1@1.4.1` | `64f90aec25fc4494f8c789820cc890091eeb3bc96be3246b5d25eb71bbd34c70` |
| Sync correction | `hub-sync-v1@1.4.2` | `f6d320e59f84c6224fc6c49a76346b52ae6b718e927cdb17962015f213372cb1` |
| Sync correction | `hub-sync-v1@1.5.1` | `50c770c8de84ef0dfb8fe4ad063882a070d97e6e9ab1c9c12a7657ad1b908f6f` |
| Receiver correction | `receiver-v1@1.0.1` | `acb4881a9f819ced31bb1cfb2fca69b5194ef4fb6a72bd32d670c74babd36579` |

## Accepted bounded evidence

| Gate | Target and consumer | Accepted behavior | Receipts | Limit |
| --- | --- | --- | --- | --- |
| G4 | macOS 27.0 Apple silicon; packed `@tesatlas/sdk@2026.36.2`; Node 26.7.0 and Chrome 153 | Normal TLS, browser rejection before scoped trust and after trust removal, seven CORS preflights, discovery/readiness, claim/replay rejection, two current results, drives `2/2/1`, cursor plus `304`, and credential rotation | Hub `active-macos-arm64-hub-typescript-g2-g4-2026-09-18-r1.json`; TypeScript `macos-arm64-packed-node-browser-g4-2026-09-18-r1.json` | Source-built synthetic Hub and reviewed packed SDK only; no installer, service, real data, or minimum-floor result |
| G5 | Debian GNU/Linux 13.6 ARM64; source-built Edge and Hub | One guarded synthetic event survived Hub outage and Edge restart, retained stable retry identity, committed before occurrence-bound ACK, projected exactly one record, drained pending state, and survived Hub restart | Hub and Edge `g5-debian-arm64-edge-hub-acceptance-2026-09-18-r5.json` | Synthetic source-built lane only; no package, installer, service manager, Tesla account, or vehicle |
| G6 | macOS 27.0 Apple silicon; Swift 6.4 external SwiftPM consumer | Exact discovery/profile/product/capabilities, normal TLS, claim/replay rejection, health/readiness, two current results, drives `2/2/1` with three `304`s, rotation, old-token rejection, and restart continuity | Hub `g6-macos-arm64-swift-hub-acceptance-2026-09-19-r2.json`; Swift `g6-macos-arm64-external-consumer-acceptance-2026-09-19-r2.json` | Synthetic source-built external consumer only; declared macOS 14 SDK and macOS 13 Hub floors were not exercised |

The accepted cohorts were closed with their owned private roots, processes,
listeners, credentials, certificates, and build lock absent as recorded in the
receipts. The receipts named in the table are dated records and are no longer
kept in this repository.

## What current checks establish

| Check | Evidence produced | Limit |
| --- | --- | --- |
| `./tools/check` | Retained-generator consistency, unit checks, and the 65 `hub-sync-v1@1.3.0` fixture cases | No installed or remote product acceptance |
| `./conformance/run --profile hub-http-v1@1.3.0 --config <descriptor>` | Behavior of the owned Hub described by the supplied private descriptor | Limited to the exact source, artifacts, host, cases, and receipts |
| `./conformance/run --profile hub-http-v1@1.2.0 --config <descriptor>` | The same for the retained `1.2.0` contract (50 native cases) | Limited as above. The harness holds every served body to the server-strict `1.2.0` schemas, so this command checks a Hub that serves exactly `1.2.0` (a build from before the `1.3.0` change). Against a Hub that serves `1.3.0`, whatever its discovery names, the body cases fail on the added members, and `discovery-profile` fails by design when discovery names `1.3.0`; the retained cases are judged there in a tolerant client mode that this runner does not offer |
| `tools/check-current-hub` | Bounded read-only remote-wire smoke, held to `hub-http-v1@1.3.0` (discovery must name it) | No pairing, lifecycle, native process provenance, or complete-history proof |
| Docker gate | Checks inside the exact built image | No container-to-Hub or installed-service acceptance by itself |

## What remains unaccepted

- No App integration or Viewer acceptance is claimed by these gates.
- No installer, notarization, package-service, service-manager, or release
  artifact acceptance is claimed.
- No Tesla account, real vehicle, named-source collection, real-data parity,
  production, or public-ingress acceptance is claimed.
- Declared minimum OS floors and a full platform matrix were not exercised.
- x86, x86_64, amd64, and Intel targets remain outside the active scope.

Run local schema and conformance checks when changing contract bytes, but do
not treat those checks as substitutes for the accepted runtime receipts above.
The September runtime fixtures and external receipts referenced by historical
metadata were later removed; their bindings remain provenance, not proof of a
current running installation. Fresh implementation claims need a new run tied
to the exact profile digest, source or artifact identity, platform, invocation,
result, and cleanup.
