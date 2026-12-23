# Ownership map of 2 December 2026

> Archived on 23 December 2026. This Mac-first map described the work before Linux came first. The [product contract](../ARCHITECTURE.md) replaces it. `hub/` means the root of this repository.

Active scope follows the [December roadmap](../roadmap-20261217.md#tesatlas-december-roadmap-record). The [1 December architecture snapshot](architecture-2026-12-01-v2.md) preserves the previous ownership map and contract history.

## System overview

TeslaMate alone records and refreshes. The Mac Hub uses a read-only PostgreSQL credential to mirror history for one selected car into the Rust-owned SQLite store. It serves history locally, with pinned LAN pairing added only at the roadmap's paired-client milestone. The iPhone App keeps its existing direct-source paths. The supported schema comes from the [Hub schema contract](../../../docs/releases/source-schema-compatibility.md).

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

The previous module owners, contract revisions and process references remain in the [dated snapshot](architecture-2026-12-01-v2.md).
