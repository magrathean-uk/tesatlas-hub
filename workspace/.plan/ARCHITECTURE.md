# Tesatlas product specification

**15 December 2026 · Linux-first release contract**
[Roadmap](master-plan.md) · [Review](release-review-20261215.md) · [Decision history](DECISIONS.md) · [Reconciliation](release-reconciliation-20261215.md)

## Who it serves

Households with an existing compatible recorder want to browse their own driving and charging history without losing control of it. The proprietary Apple reader works with direct sources. The open-source Linux Hub must support independent continuous recording while the Mac and phone are off. Read-only history import remains supported and is the initial deployment mode. Linux is the first packaging target for the core. The native Mac Hub is a later package of that core. The Mac Catalyst reader is a separate product surface. There is no shared version or automatic release between repositories.

This specification consolidates the [December adoption](DECISIONS.md#2-december-2026--december-roadmap-adoption), [Linux decision](DECISIONS.md#7-december-2026--linux-first-core) and [App release record](../app/docs/releases/README.md). G retains product decisions, including the live switch and permanent retirement. Verification requirements in the roadmap are proposed release gates unless already adopted. No new feature, pricing or access authority is implied.

## Behaviour to preserve

| Journey | Contract and failure behaviour | Verification |
|---|---|---|
| Start without a server | Explain free history, Full Access and synthetic demo before connecting. Demo needs no account, vehicle, real data, WeatherKit or purchase. Network map assets may be absent. Demo must stay separate from real records and personal answers. | A4, A5 |
| Connect directly | Keep the shipping 6.5.1 reader on read-only PostgreSQL and MyTeslaMate. Distinguish invalid responses from a valid empty result. Never write to a recorder or take its vehicle login. Show unsupported versions and a route back. | A4 |
| Install the Hub | Debian 13 amd64 and arm64 packages, and Compose. Non-root, loopback and collection off by default. One selected car. Keep recorder custody and collection independent of phone or Mac availability. Restrict history access to the dedicated reader. Permit stock private-network PostgreSQL with TLS off and verified TLS. A failed verification is an error. | H2 |
| Import and refresh | Read a consistent source snapshot. Publish complete selected history once, retain the last good view on interruption and catch up within recorder retention. Include corrections and deletions. Never infer completion from an open session. Show service availability, last observation, latest completed sessions, failed refresh and stale data separately. | H1, H2 |
| Pair and resynchronise | Only the paired candidate uses the Hub. Require explicit LAN enablement on one private IPv4 address, TLS, verified peer and device grant. QR or paste, honest permission and retry states. Support incremental updates, cancellation, interrupted download, background expiry and restart without mixing source generations. No public listener or relay. | H3, A3, A6 |
| Read offline | Cached drives, charges, maps where prepared, trips and last successful sync remain readable offline within valid access. Network imagery, external links, weather, source refresh, purchases and restore may require connectivity. An unavailable snapshot must not erase the mirror or imply a successful refresh. | A3, A4, A6 |
| Understand history | Overview, drives, charging, battery, costs, trends, parked drain, habits, Rewind, routes, replay and comparisons must agree on car, units, timestamps and window. Distinguish estimates, missing data and zero. Keep prices, annotations, saved places and albums through a supported upgrade. | A4 |
| Use optional features | Siri and Shortcuts use deterministic local facts for numeric answers. Optional explanations need compatible hardware, language and consent. Check Spotlight after access changes. Weather is contextual on eligible drive open. Recording and acceleration require device permissions and physical proof, including locked use and final save. Keep export selection and time information intact. | A4, A5 |
| Manage access | Rolling 30 days free, one-off Full Access up to 365 available days, restore legacy annual rights. StoreKit is authoritative. Respect cached validity offline. Handle revoked, expired, refunded, pending and unavailable states across UI, exports, cached results and background work. Never use Dev unlock as the purchase proof. | A4, A5 |
| Remove and recover | Revoke stops new reads and preserves local history until unpair or reset. Unpair must work offline and explain outstanding server revocation. Clear All with pairing retained, derived-data reset and Full Reset are distinct. Join outstanding work, prevent resurrection and test after relaunch. Separate user exports and operator backups from App deletion. Explain any destructive legacy replacement before proceeding. | A3, A7, A4 |
| Recover a host | Verify encrypted backups and restore into private scratch before switching. Reconcile schema, counts, IDs, times and referenced objects. Restore configuration and reader access separately. Restore does not confer device authority. Re-pair. Keep previous data, software and a tested rollback path. Refuse incompatible downgrades. Prove stop, reboot, removal and reinstall. | H2, W2 |

## Interfaces and ownership

| Producer → consumer | Compatibility boundary | Fixture and proof |
|---|---|---|
| External recorder → Hub | [Reviewed schema](../hub/docs/releases/source-schema-compatibility.md), exact migration set and shape. Review is tied to the schema, not a claim about the version on a particular server. | [Two-car seed](../hub/fixtures/history-recorder/README.md), both advances and [11 replay scenarios](../hub/tests/fixtures/replay). Import 101 only, exclude 202, compare after restart. |
| Hub Rust service → independent readers | [Public Protocol](../hub/protocol/README.md) owns wire changes first. HTTP 1.3 default, 1.4 selected. Preserve legacy and current sync, opt-in bundle, live and stable behaviour. A stable manifest must refer to retrievable bytes for its own generation. | [Stable vectors](../hub/protocol/profiles/hub-sync-v1/1.8.0/cases.json), [server tests](../hub/src/api/server/tests/stable_chunks.rs) and [App reader cases](../app/tesatlas-core/tests/hub_sync.rs). Cross both 1.8 layouts, not just the profile name. |
| Hub → App production transport | Swift controls presentation, connection, permissions and task lifetime. Rust verifies and owns raw and projected state, migration, retention and publication. Isolate each pairing, source and car. No matching by vehicle identity across sources. | [Frozen older fixtures](../app/tesatlas-core/tests/fixtures/hub/PROVENANCE.md) plus [real-Hub harness](../app/tesatlas-core/tests/hub_e2e_real_hub.rs) and normal launch. Test the unchanged pair of revisions recorded for each acceptance run. |
| PostgreSQL or MyTeslaMate → direct App | Rust PostgreSQL and Swift API import into the local SQLite mirror. Keep failed batches out of published state. Apple presentation reads through the bridge. | [Snapshot test](../app/tesatlas-core/tests/postgres_snapshot_mutation.rs), synthetic paginated API responses, store migration and restart. External servers and account availability remain unverified. |
| Protocol → Node client and parked Home Assistant | Preserve typed HTTP reads, pagination, retry, reauthentication and stable entity identity. Keep each support policy and licence. | [Generator check](../hub/sdk-typescript/scripts/check-protocol.mjs) and [consumer tests](../hub/home-assistant/tests). No package publication. |
| Compute → Hub and vendored App copy | Hub builds its workspace member. App builds its own pinned copy. Preserve algorithm identity and output parity. | [Hub Compute tests](../hub/compute/tests) and [App copy](../app/vendor/tesatlas-compute). No source consolidation without a measured need. |

Continuous recording may be engineered and tested in isolation. No live recorder transfer, live collection, extra refresh authority, command sending, public ingress, automatic write-back, hosted automation or additional platform is part of this release. Keep old stores recoverable. Recording experiments in December do not authorise a new operating mode. Cloud services, captive accounts and raw owner evidence are outside the test corpus.

## Historical ownership map

The previous December Mac-first map follows verbatim for its rationale, ownership and earlier W references. Use the contract above and current roadmap for sequencing.

# Architecture

Active scope follows the [December roadmap](master-plan.md). The [1 December architecture snapshot](archive/architecture-2026-12-01-v2.md) preserves the previous ownership map and contract history.

## System overview

TeslaMate alone records and refreshes. The Mac Hub uses a read-only PostgreSQL credential to mirror history for one selected car into the Rust-owned SQLite store. It serves history locally, with pinned LAN pairing added only at the roadmap's paired-client milestone. The iPhone App keeps its existing direct-source paths. The supported schema comes from the [Hub schema contract](../hub/docs/releases/source-schema-compatibility.md).

## Module ownership map

Paths are relative to the named checkout. Each shared interface has one writer. Keep shared manifests, migrations and integration with the lead, and sequence work on overlapping files.

| Area | Checkout | Paths | Ownership | Acceptance |
|---|---|---|---|---|
| Hub command refusal | hub | CLI control, resident socket and supervisor wiring, Legacy and Fleet provider action methods and associated tests | W03 | Explicit refusal at CLI and resident boundaries. Synthetic transport sees zero vehicle-action sends. |
| Hub source import and published history | hub | `src/import/**`, `src/application/main/migration.rs`, `src/storage/db/import_publication.rs` | W05, W07 in sequence | Least-privilege input, selected-car isolation and atomic publication. |
| Hub mode and catch-up | hub | `src/runtime/**`, `src/platform/macos_launch_agent.rs`, its tests | W04, W08 in sequence | Loopback first start, disabled collector, bounded catch-up. |
| Hub Mac controls | hub | `macos/**` | W06, W09, W14, W17–W18 in sequence | First-run, freshness, pairing and native presentation. |
| Hub Mac package and public instructions | hub | `scripts/build-macos-app.sh`, W10–W12 documentation | W10–W12 | Clean-account receipt on the exact signed candidate, encrypted recovery and rollback. |
| iPhone companion and presentation | app | Hub onboarding and transport, drive detail and relevant release records | W14–W16, W19 in sequence | Same drive and charge, offline, revocation, existing direct sources and purchase restore. |
| Plan and receipts | workspace | `.plan/**` and private programme records | Lead | Exact artefact and host, command or witness, observed result and disposition. |

## Existing interfaces

The frozen `hub-http-v1` and `hub-sync-v1` profiles remain the contract for supported consumers. Protocol, TypeScript SDK and parked Home Assistant paths retain their existing support. Any proved contract defect starts in `hub/protocol/` with one writer and a new decision entry. Collector credentials, windows, takeover, Fleet and retired Edge, Swift SDK and viewer work remain frozen. The read-only importer uses a consistent PostgreSQL snapshot. The Mac path keeps encrypted backup and scratch restore. Follow DEC-070 for own-code provenance and keep raw household evidence in private records.

## Historical map and conventions

The previous module owners, contract revisions and process references remain in the [dated snapshot](archive/architecture-2026-12-01-v2.md).
