<p align="center">
  <img src="../docs/assets/tesatlas-hub-icon.png" width="120" alt="Tesatlas Hub icon">
</p>

<h1 align="center">Tesatlas Hub</h1>

<p align="center">Read-only TeslaMate history on your Mac.</p>

<p align="center">
  <a href="../docs/guides/build-from-source.md">Build from source</a> ·
  <a href="../docs/guides/getting-started.md">Get started</a> ·
  <a href="../docs/index.md">Documentation</a> ·
  <a href="SUPPORT.md">Support</a>
</p>

Tesatlas Hub copies history for one car from an existing TeslaMate
installation. TeslaMate records continuously and the optional Hub serves
the local copy on the Mac.

## Mac release

The signed Mac download, once released, is distributed on the Magrathean
product site. This repository contains the Rust service, the native Mac app
and [source build instructions](../docs/guides/build-from-source.md).

## What Hub provides

- A read-only PostgreSQL connection and local SQLite history for a selected car.
- Last source observation, latest completed drive and charge, and an offline status.
- Catch-up when the Mac starts or wakes, with the latest imported history available if the source goes offline.
- Encrypted backup and recovery.

## First setup

Use an Apple-silicon Mac, keep TeslaMate recording and prepare a dedicated
read-only PostgreSQL role. Follow [Getting started](../docs/guides/getting-started.md)
to check the requirements and see the first completed drive and charge.

## Guides and reference

| Task | Guide |
|---|---|
| Connect and verify history | [Getting started](../docs/guides/getting-started.md) |
| Prepare the PostgreSQL role | [Read-only database setup](../docs/guides/getting-started.md#prepare-the-postgresql-reader) |
| Check an encrypted backup | [Mac history recovery](../docs/operations/backup-and-recovery.md#mac-history-recovery) |
| Replace or recover a bundle | [Upgrade and rollback](../docs/releases/upgrade.md) |
| Contribute | [Contributing](CONTRIBUTING.md) |

See the [documentation index](../docs/index.md) for the full guide and policy list.

## Packages in this repository

| Directory | Package | Licence | Status |
|---|---|---|---|
| `compute/` | [Compute library](../compute/README.md) | Apache-2.0 | Built with the Hub |
| `protocol/` | [Protocol](../protocol/README.md) | Apache-2.0 | Wire contract |
| `sdk-typescript/` | [TypeScript client](../sdk-typescript/README.md) | Apache-2.0 | Client for the Hub API |
| `home-assistant/` | [Home Assistant integration](../home-assistant/README.md) | Apache-2.0 | Parked, kept working |
| `edge/` | [Edge](../edge/README.md) | AGPL-3.0-only | Retired, source preserved, not built or tested by the hub gates |
| `sdk-swift/` | [Swift SDK](../sdk-swift/README.md) | Apache-2.0 | Retired, source preserved, not built or tested by the hub gates |
| `viewer/` | [Viewer](../viewer/README.md) | Apache-2.0 | Retired, source preserved, not built or tested by the hub gates |

## Privacy and security

Vehicle history can contain precise locations and other sensitive information.
Keep plaintext HTTP on loopback, use TLS and paired-device authentication for
remote clients, and never expose the internal telemetry ingestion route. Do not
post tokens, invitations, VINs, locations, or private databases in issues. Read
the [privacy guidance](../docs/legal/privacy.md), [security model](../docs/architecture/security-model.md),
and [security policy](SECURITY.md).

## Licence

Tesatlas Hub is free software under the [GNU AGPL version 3 only](../LICENSE),
with [attribution terms](../docs/legal/additional-terms.md) under its section 7.
See [NOTICE](../NOTICE), [third-party notices](../docs/legal/third-party-notices.md),
[Corresponding Source](../docs/legal/source-availability.md) and
[citation metadata](../CITATION.cff).

- Use it for any purpose, including commercially.
- Apps that talk to the Hub through its API are separate programs and may use
  any licence. The SDKs and protocol are Apache-2.0.
- If you distribute a changed Hub, or run one for others over a network,
  publish your source under the same licence, keep the attribution and use
  your own name.
- Only the maintainer changes the official Hub, through reviewed pull
  requests. See [CONTRIBUTING](CONTRIBUTING.md).

Tesatlas Hub was created by György Bolyki and is published by MAGRATHEAN UK
LTD. It is developed independently: Tesla, Inc. and the makers of the software
it works with did not make, approve or sponsor it.

<sub>© 2026 MAGRATHEAN UK LTD · [Legal](https://github.com/magrathean-uk/.github/blob/main/LEGAL.md)</sub>
