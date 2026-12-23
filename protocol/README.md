<h1 align="center">Tesatlas Protocol</h1>

<p align="center">Public, source-neutral protocol contracts for Tesatlas Hub clients and integrations.</p>

<p align="center">
  <a href="docs/legal/licensing.md">Licence</a> ·
  <a href="AGENTS.md">Agent guidance</a>
</p>

## Overview

This repository owns the stable public boundary between Tesatlas Hub and
Tesatlas, public SDKs, open reference clients, Home Assistant, user-operated
telemetry receivers, and future third-party integrations. The protocol is
implementable from this repository alone: a client does not need Hub Rust or
proprietary Tesatlas source.

It carries three distinct contract families with different identities:

- Current-Hub HTTP: `hub-http-v1@1.3.0`, the minor a current Hub names in its
  discovery document, documented in
  [`docs/reference/current-hub.md`](docs/reference/current-hub.md). It keeps the
  whole `1.2.0` contract and every `1.2.0` key, as a deprecated alias that carries
  the same value, and adds neutral key names: 28 for `current`, the renamed `car`
  and `car.settings` keys and 33 for the history items. Its predecessor
  `hub-http-v1@1.2.0` is retired as an advertised revision; its published
  bytes are retained unchanged, including its historical `status: served` field. The `1.2.0` minor added JSON pages for charges,
  charge samples and drive positions, address and elevation provenance, device
  vehicle grants, same-successor rotation retries, a bounded credential lifetime
  and self-revocation to the discovery, pairing, vehicle, current and drives reads.
  The earlier `1.0.0` and `1.1.0` profiles were retired and are no longer
  in this package.
  The additive `hub-http-v1@1.4.0` minor adds `elevation_coverage` to drive
  items for a request that selects it with `x-teslatlas-http-profile`; every
  other request reads the `1.3.0` body. A Hub serves `1.4.0`, and no published
  client selects it yet.
- Served Hub changes-since: `hub-sync-v1@1.4.0`, documented in
  [`docs/reference/hub-sync.md`](docs/reference/hub-sync.md). It defines
  schema 2.2 PhysicalV3 bootstrap checkpoints, bounded signed changed sets,
  no-op receipts, vehicle-bound signing-key discovery, and complete signed
  replacement after compaction. The served `1.3.0` profile handles the legacy
  and lineage 2.1 path and also defines
  signed prepared map months.
  The candidate `hub-sync-v1@1.5.0` adds a live overlay (`base_live_sequence`,
  `live_sequence`, the `sync.live` capability) to a PhysicalV3 head; a Hub that
  runs the overlay serves it. The candidates `1.6.0` (pack bundle), `1.7.0`
  (live wait) and `1.9.0` (roots-first stable bootstrap) require
  explicit selection. A 1.8.0 selection can receive the common roots-only
  layout or a refusal allowing the usual head-bound fallback.
- `profiles/receiver-v1/1.0.0/`: the envelope of a self-hosted telemetry
  receiver; the current Hub offers no route for it

These are protocol profiles, not claims about a deployed Hub or SDK release.
This repository contains no Hub implementation, generated SDK, or proprietary
Tesatlas source.

## Contract corrections

Use the following supplements alongside the cited base directories. Keep the
directory names and relative paths when copying them. The signatures, request
selectors, discovery identifiers and published base digests stay unchanged.
The patch versions identify documents. Clients continue to send the existing
wire versions.

| Supplement | Wire version | What to check |
| --- | --- | --- |
| [HTTP 1.3.2](profiles/hub-http-v1/1.3.2/profile.json) | 1.3.0 | Additional claim metadata, status-specific readiness bodies and legacy manifest delivery |
| [HTTP 1.4.1](profiles/hub-http-v1/1.4.1/profile.json) | 1.4.0 | Elevation coverage on every item on a negotiated drives page |
| [Sync 1.3.2](profiles/hub-sync-v1/1.3.2/profile.json) | 1.3.0 | Signed checkpoint and replacement examples, digest filenames and HTTP byte ranges |
| [Sync 1.4.1](profiles/hub-sync-v1/1.4.1/profile.json) | 1.4.0 | Exact metadata keys and text values in physical delta packs |
| [Sync 1.4.2](profiles/hub-sync-v1/1.4.2/profile.json) | 1.4.0 | The case list with an input for every case and the outcome a validator gives |
| [Sync 1.5.1](profiles/hub-sync-v1/1.5.1/profile.json) | 1.5.0 | Separate publication and journal retention rules |
| [Receiver 1.0.1](profiles/receiver-v1/1.0.1/profile.json) | 1.0.0 | Integer tokens and the separate request and stored record limits |

For the receiver, write `version` as the literal number `1`. Send
`received_at_ms` and `timestamp_ms` as decimal integers with no exponent or
fraction. An integral floating-point value can pass JSON Schema and still be
refused by the parser. The complete request must fit in 262,144 bytes. For an
alert or error, also check the size of the compact event record with its
metadata. This has its own inclusive limit of 262,144 bytes. The
[boundary examples](profiles/receiver-v1/1.0.1/cases.json) exercise both
limits independently.

Run `./tools/check` to regenerate and compare all seven bundles and verify their
examples. [Verification](docs/reference/verification.md#canonical-bindings)
lists the SHA-256 digest of each `SHA256SUMS` file.

## Contract discipline

This repository is source-neutral. Public files must be sufficient for an
unaffiliated client to implement the contract without Hub Rust, proprietary
App source, or private deployment knowledge. `MUST`, `MUST NOT`, `REQUIRED`,
`SHOULD`, `SHOULD NOT`, and `MAY` are normative terms as defined by RFC 2119
and RFC 8174 when written in uppercase.

Machine-readable artifacts are the wire authority. Prose explains intent but
must not contradict schemas, OpenAPI, profiles, or
conformance cases; an unresolved conflict blocks release. A contract change
updates every affected artifact, example, fixture, profile, generated output,
and test, with the local gate as the release check.

Goal: publish stable, versioned, implementation-neutral contracts and
executable evidence for independent clients. Non-goals: Hub internals,
proprietary App behaviour, generated SDK implementations, hosted automation,
or deployment instructions.

## Features

- `profiles/hub-http-v1/1.3.0/`: the current-Hub HTTP minor: the `1.2.0`
  contract plus neutral key names with deprecated aliases, assembled from
  `1.2.0` by `tools/build_hub_http_profile_13.py`. Offline checks run with
  `./conformance/run --profile hub-http-v1@1.3.0`.
- `profiles/hub-http-v1/1.2.0/` - frozen, retired HTTP schemas, OpenAPI 3.1.0,
  examples, cases, and content hash. Distribute the complete directory because
  its OpenAPI references adjacent schema files. Offline checks run with
  `./conformance/run --profile hub-http-v1@1.2.0`.
- `profiles/hub-sync-v1/1.9.0/` selects the roots-first stable layout
  explicitly. The three roots travel once and unchanged months retain their
  digests. See [selection and fallback](docs/reference/hub-sync.md).
- `profiles/hub-sync-v1/1.8.0/` preserves the candidate stable chunk format.
  Its selector alone cannot distinguish the two historical reader layouts.
- `profiles/hub-sync-v1/1.7.0/` — candidate live wait: one route,
  `GET /v1/vehicles/{vehicle_id}/sync/wait`, a long poll (at most 25 s) that
  answers when the vehicle's live sequence or head moves, and the
  `sync.live_wait` discovery token for a client that selects the profile. It
  includes 1.6.0 and changes no manifest, pack or bundle.
- `profiles/hub-sync-v1/1.6.0/` — candidate pack bundle: one route,
  `GET /v1/vehicles/{vehicle_id}/sync/bundle`, that streams the packs of a
  bootstrap manifest as length-prefixed frames, resumable with `from_chunk`, and
  the `sync.pack_bundle` discovery token for a client that selects the profile.
  It changes no manifest or pack and is independent of the 1.3 to 1.5 selectors.
- `profiles/hub-sync-v1/1.5.0/` — candidate live overlay on a PhysicalV3 head:
  `base_live_sequence`, one-step live changed sets, a live no-op, a signed
  rebase for any superseded or expired head, and an in-place upgrade of a 1.4
  checkpoint, chained on 1.4.0 and referring to its unchanged artefacts by
  relative path.
- `profiles/hub-sync-v1/1.4.0/` — negotiated schema 2.2 PhysicalV3 changed
  sets, typed delta packs, bounded admission, no-op and full-replacement rebase.
- [Standalone GET state](docs/reference/hub-sync.md#standalone-get-no-op-state)
  uses the `1.3.1` contract correction and a detached signature. The POST
  receipt and wire selectors retain their existing versions.
- `profiles/hub-sync-v1/1.3.0/` - served changes-since, no-op, key discovery,
  schema 2.2 multi-chunk manifests, and signed prepared map months.
- `profiles/receiver-v1/1.0.0/` — the receiver envelope schema, examples and
  vectors, with the two annotated rules a conforming receiver enforces.
- `generators/` — documented `openapi-generator` recipes for
  `profiles/hub-http-v1/1.3.0/openapi.json`; no generated code is committed.
- `conformance/` — the `hub-sync-v1@1.3.0` fixture cases, the offline and native
  checks of `hub-http-v1@1.2.0` and `hub-http-v1@1.3.0`, and the runner.

## Getting started

Python 3.11 or later and [uv](https://docs.astral.sh/uv/) are required. Run
these commands from this package. The portable conformance run checks the
published fixtures without generating new ones.

```sh
uv sync --locked
./conformance/run
```

### Exact fixture writer

The complete gate also regenerates the compressed Sync 1.3 and 1.4 packs.
Their SQLite headers record the writer version. Both generators require
SQLite **3.53.1** before writing or comparing bytes. This requirement only
applies to fixture generation. Keep the existing files when the interpreter
reports another version.

The Protocol Dockerfile builds this library from a digest-checked archive.
With a dynamically linked system Python on Linux, a C compiler and curl,
the following runs the same writer in a temporary directory.

```sh
writer=$(mktemp -d)
curl --fail --location --proto '=https' \
    https://sqlite.org/2026/sqlite-amalgamation-3530100.zip -o "$writer/sqlite.zip"
python3 tools/fixture_sqlite.py "$writer/sqlite.zip" "$writer/lib"
uv sync --locked --python /usr/bin/python3
LD_LIBRARY_PATH="$writer/lib" ./tools/check
```

Use a dedicated checkout if it already has an environment using a different
Python. An interpreter that links SQLite statically needs the container or a
different interpreter. On any platform where the locked Python environment
already uses 3.53.1, run `./tools/check` directly.

The gate checks that each retained generator reproduces its profile byte for
byte, runs the unit suite, and runs the 65 `hub-sync-v1@1.3.0` fixture cases.
This is local contract evidence, not installed-Hub, product, real-data, or
release acceptance. It uses no hosted CI.

### Check a receiver request before sending

The published `receiver-v1@1.0.0` envelope, digest and record identities stay
unchanged. The current Hub does not serve this profile.
The outer schema alone admits some requests the receiver refuses.
The additive [payload check](conformance/receiver_payload.py) documents the
profile's rules. It needs no negotiation and sends nothing. From this directory
with the locked dependencies installed, call it on a decoded envelope with
unique object keys.

```python
from conformance.receiver_payload import validate_envelope

validate_envelope(envelope)  # raises jsonschema.ValidationError on failure
```

The [supplemental schema](conformance/receiver-payload.schema.json) acts on
a copy with the following normalisation. Send the original bytes. For
`tx_type`, connectivity status and field name comparisons, keep only ASCII
letters and digits, then lowercase. Use one spelling of each member.

- `v`, `data` and `vehicledata` require `payload.data`. Supply a map of
  readings or a list of objects containing just `key` and `value`. Both
  forms allow at most 256 fields. Names use 1–128 ASCII letters, digits,
  dots, hyphens or underscores and must be unique after normalisation.
  Optional members are `vin` (must match the envelope when supplied),
  `createdAt` and `isResend`. Map `created_at` and `is_resend` to the camel-case
  spellings for validation.
- `connectivity` requires `payload.status` (`Status` is an alias). Accepted
  normalised values are `connected`, `online`, `disconnected` and `offline`.
  Map optional `connection_id` or `ConnectionId` to `connectionId`, and
  `created_at` or `CreatedAt` to `createdAt`.
- `alerts` and `errors` use an object without required payload members.

The check covers structure, the envelope clock rule and the integer form of
`version`, `received_at_ms` and `timestamp_ms`. The receiver still
checks the raw 262144-byte body limit, event time, timestamp formats and
individual telemetry values. The independent Protocol tests and Hub route
use the same [request cases](conformance/receiver-payload-vectors.json).

## Documentation

- [Product versioning](docs/reference/product-versioning.md)
- [Architecture](docs/architecture/overview.md)
- [Current-Hub walkthrough](docs/reference/current-hub.md)
- [Generated-client recipes](generators/README.md)
- [Hub changes-since contract](docs/reference/hub-sync.md)
- [Docker checker and read-only smoke](docs/guides/docker.md)
- [Verification status](docs/reference/verification.md)
- [Conformance](docs/guides/conformance.md)
- [Standards the profiles rely on](docs/reference/standards.md)

Read [CONTRIBUTING](.github/CONTRIBUTING.md) before changing a contract. Use
[SUPPORT](.github/SUPPORT.md) for questions and [SECURITY](.github/SECURITY.md)
for sensitive reports. GitHub is source storage for this project; validation
runs locally.

## Licence

Tesatlas Protocol is licensed under the Apache License 2.0. See
[LICENSE](LICENSE) and [NOTICE](NOTICE). Third-party dependency notices are in
[`docs/legal/third-party-notices.md`](docs/legal/third-party-notices.md); the
project/dependency licensing boundary is explained in the
[licensing guide](docs/legal/licensing.md).

<sub>© 2026 MAGRATHEAN UK LTD · [Legal](https://github.com/magrathean-uk/.github/blob/main/LEGAL.md)</sub>
