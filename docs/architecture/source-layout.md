# Source layout

The Rust workspace is grouped by product domain. New implementation belongs in
the narrowest owning domain; `src/lib.rs` is the only Rust file permitted at the
`src/` root.

## Find implementation

| Domain | Path | Responsibility |
|---|---|---|
| API | `src/api/` | HTTP service, provider clients, transport, and sync protocol |
| Application | `src/application/` | CLI entry point, service control, migration, and pairing commands |
| Authentication | `src/auth/` | Credential custody, encryption, recovery, and refresh inputs |
| Collection | `src/collection/` | Discovery, polling, streaming, Fleet Telemetry, and scheduling |
| Geography | `src/geo/` | Location enrichment, terrain, geofences, and GPX export |
| Import | `src/import/source_db/` | source capture, schema compatibility and import projection |
| Platform | `src/platform/` | macOS launchd, Linux systemd, and process ownership |
| Runtime | `src/runtime/` | Configuration, diagnostics, and vehicle lifecycle projection |
| Storage | `src/storage/` | SQLite catalogue, recovery, transactions, and durable models |
| Sync | `src/sync/` | Immutable packs, publication, prepared maps, physical-row scanning, manifests, delivery and logical updates |

The `tesatlas_hub` library is internal to this repository: the Hub binaries
and the tests build on it, and it is not a supported external API. Its public
items may change or be removed without notice. The crate keeps short module
paths such as `tesatlas_hub::db` and `tesatlas_hub::collector` because the
binaries and tests use them. New code should use domain paths such as
`tesatlas_hub::storage::db` and `tesatlas_hub::collection::collector`.

## Add or change code

1. Put the file below its owning domain using lowercase `snake_case`.
2. Add the module to that domain's `mod.rs`.
3. Keep tests beside their implementation in a `tests.rs` file or a named
   `tests/` fragment when a suite has several concerns.
4. Split a source unit before it exceeds 3,000 lines.
5. Run the checks relevant to the changed behaviour. See
   [Contributing](../../.github/CONTRIBUTING.md) for the validation and provenance
   requirements, and [Build from source](../guides/build-from-source.md) for
   standalone commands and workspace constraints.

The layout gate rejects flat source modules, nonconforming Rust names,
tool-specific repository metadata, missing domains, and source units above the
line ceiling.

## Understand split modules

Large storage, collection, sync-pack, reader, lifecycle, and CLI modules use
named source fragments. Each fragment is included into its owning Rust module,
so the refactor changes physical navigation without changing privacy or public
behaviour. Fragment names describe the responsibility they contain; generic
numbered names are forbidden by convention.

Tests follow the same rule. Shared fixtures remain in the parent test module,
and named fragments group database migration, pairing, projection, scheduler,
terrain, pack-contract, and delta cases.

## Packages in this repository

| Directory | Package | Licence | Status |
|---|---|---|---|
| `compute/` | [Compute library](../../compute/README.md) | Apache-2.0 | Built with the Hub |
| `protocol/` | [Protocol](../../protocol/README.md) | Apache-2.0 | Wire contract |
| `sdk-typescript/` | [TypeScript client](../../sdk-typescript/README.md) | Apache-2.0 | Client for the Hub API |
| `home-assistant/` | [Home Assistant integration](../../home-assistant/README.md) | Apache-2.0 | Parked, kept working |
| `edge/` | [Edge](../../edge/README.md) | AGPL-3.0-only | Retired, source preserved, not built or tested by the hub gates |
| `sdk-swift/` | [Swift SDK](../../sdk-swift/README.md) | Apache-2.0 | Retired, source preserved, not built or tested by the hub gates |
| `viewer/` | [Viewer](../../viewer/README.md) | Apache-2.0 | Retired, source preserved, not built or tested by the hub gates |

## Distribution

The signed Mac download, once released, is distributed on the Magrathean product site. This
repository contains the Rust service, the native Mac app and
[source build instructions](../guides/build-from-source.md).
