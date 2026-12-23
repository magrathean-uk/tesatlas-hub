<p align="center">
  <img src="../docs/assets/tesatlas-hub-icon.png" width="96" height="96" alt="">
</p>

<h1 align="center">Tesatlas Hub</h1>

<p align="center">Self-hosted collector that keeps a local, read-only copy of a car's drive and charge history.</p>

<p align="center">
  <a href="https://magrathean.uk/solutions/tesatlas/">Website</a> ·
  <a href="https://github.com/magrathean-uk/tesatlas-hub/tree/main/docs">Documentation</a>
</p>

- A **Rust** service with a native **macOS** control app; also installable on Debian or in Docker.
- Reads your existing recorder's PostgreSQL database through a read-only role; the recorder keeps collecting.
- Needs the database schema of recorder release 4.5.0. Check the
  [compatibility page](../docs/releases/source-schema-compatibility.md#current-contract-schema-20261102130000)
  before you update the recorder: Hub keeps the history it has but reads nothing new until it
  supports the new schema.
- History is stored locally in **SQLite**, with encrypted backup and recovery.
- Distributed as source only; the signed Mac download, once released, comes from the Magrathean product site.

## Documentation

The [documentation index](../docs/index.md) lists every guide. To start, follow
[Getting started](../docs/guides/getting-started.md): it covers the Apple-silicon Mac
requirements, preparing a dedicated read-only PostgreSQL role and seeing the first
completed drive and charge.

- [Build from source](../docs/guides/build-from-source.md)
- [Mac history recovery](../docs/operations/backup-and-recovery.md#mac-history-recovery)
- [Upgrade and rollback](../docs/releases/upgrade.md)
- [Packages in this repository](../docs/architecture/source-layout.md#packages-in-this-repository), with licences and status
- [Contributing](CONTRIBUTING.md)

## Features

- A read-only database connection and local history for a selected car.
- Last source observation, latest completed drive and charge, and an offline status.
- Catch-up when the Mac starts or wakes, with the latest imported history available if the source goes offline.
- Encrypted backup and recovery.
- An HTTP and sync API, a command-line interface and TypeScript client.

## Security

Vehicle history can contain precise locations and other sensitive information. Keep
plaintext HTTP on loopback, and use TLS and paired-device authentication for remote
clients. Read the
[privacy guidance](../docs/legal/privacy.md) and [security policy](SECURITY.md); report
vulnerabilities as described there.

## Licence

Free software under the [GNU AGPL version 3 only](../LICENSE), with
[attribution terms](../docs/legal/additional-terms.md) under its section 7. See
[NOTICE](../NOTICE), [third-party notices](../docs/legal/third-party-notices.md),
[Corresponding Source](../docs/legal/source-availability.md) and
[citation metadata](../CITATION.cff). The SDKs and protocol are Apache-2.0.

- Use it for any purpose, including commercially.
- Apps that talk to the Hub through its API are separate programs and may use any licence.
- If you distribute a changed Hub, or run one for others over a network, publish your source
  under the same licence, keep the attribution and use your own name.
- Only the maintainer changes the official Hub, through reviewed pull requests.

Developed independently of the software it connects to.

## Credits

Created by György Bolyki and published by MAGRATHEAN UK LTD.
