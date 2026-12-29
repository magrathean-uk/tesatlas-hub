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
| Collection | `src/collection/` | Discovery, polling, streaming, scheduling, offline Fleet Telemetry replay, and the reader of telemetry state stored by an older Hub |
| Geography | `src/geo/` | Location enrichment, terrain, geofences, and GPX export |
| Import | `src/import/source_db/` | source capture, schema compatibility and import projection |
| Platform | `src/platform/` | Linux systemd, process ownership, start preflight, rename fallbacks and the macOS serve admission for source runs |
| Runtime | `src/runtime/` | Configuration, diagnostics, and vehicle lifecycle projection |
| Storage | `src/storage/` | SQLite catalogue, recovery, transactions, and durable models |
| Sync | `src/sync/` | Immutable packs, publication, prepared maps, physical-row scanning, manifests, delivery and logical updates |

The intended direction of use is platform, then storage, sync, import, collection
and runtime, with the API and the application on top: a domain uses those named before
it. The code does not keep to this everywhere today, and no check enforces it. New code
does not add a use in the other direction; what several domains need, such as the check
that stops a long build, belongs in `src/platform/`.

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
4. Split a source unit before it exceeds 3,000 lines. The layout check applies
   this to `src/`.
5. Run the checks relevant to the changed behaviour. See
   [Contributing](../../.github/CONTRIBUTING.md) for the validation and provenance
   requirements, and [Build from source](../guides/build-from-source.md) for
   standalone commands.

The layout gate rejects flat source modules, nonconforming Rust names,
tool-specific repository metadata, missing domains, and source units above the
line ceiling. It also counts a module together with the fragments it includes:
at most 15,000 lines, with a higher limit for `src/storage/db.rs` and
`src/collection/collector.rs` that goes down as parts leave them.

## Understand split modules

Large storage, collection, sync-pack, reader, lifecycle, and CLI modules use
named source fragments. Each fragment is included into its owning Rust module,
so the refactor changes physical navigation without changing privacy or public
behaviour. Fragment names describe the responsibility they contain; generic
numbered names are forbidden by convention.

All fragments of a module share its names and its private items, so a fragment
hides nothing from the others. A new responsibility goes into a child module
with its own imports, as `src/storage/db/device_grants.rs` does.

Tests follow the same rule. Shared fixtures remain in the parent test module,
and named fragments group database migration, pairing, projection, scheduler,
terrain, pack-contract, and delta cases. A test file is named after what it tests,
so that its name works as a test filter; a task code goes into its header comment.
The layout gate refuses names that start with a task code.

## Packages in this repository

| Directory | Package | Licence | Status |
|---|---|---|---|
| `compute/` | [Compute library](../../compute/README.md) | Apache-2.0 | Built with the Hub |
| `protocol/` | [Protocol](../../protocol/README.md) | Apache-2.0 | Wire contract |
| `sdk-typescript/` | [TypeScript client](../../sdk-typescript/README.md) | Apache-2.0 | Client for the Hub API |

Three retired packages, `edge/`, `sdk-swift/` and `viewer/`, and the development archive
left the tree in December 2026. Commit `47a47458e9bd` is the last one on `main` that holds them:
`git show 47a47458e9bd:edge/README.md` reads a file from it.

The native Mac app (`macos/`), the Home Assistant package (`home-assistant/`) and
the programme's records (`workspace/`) left the tree in December 2026. Commit
`ab14455d` is the last one on `main` that holds them:
`git show ab14455d:home-assistant/README.md` reads a file from it.

## Distribution

The Hub is distributed as source. This repository contains the Rust service and
[source build instructions](../guides/build-from-source.md).
