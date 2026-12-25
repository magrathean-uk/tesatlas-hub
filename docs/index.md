# Tesatlas Hub documentation

Tesatlas Hub gives an Apple-silicon Mac a read-only history copy for one
car. The existing recorder keeps collecting while the Mac is offline.

Created by György Bolyki. Published and maintained by MAGRATHEAN UK LTD.

## First installation

1. [Prepare the reader and install the Mac app](guides/getting-started.md).
   The guide lists the supported source schema and the Mac requirements.
2. [Check an encrypted recovery copy](operations/backup-and-recovery.md#mac-history-recovery).
3. [Keep the previous bundle, configuration and backup when upgrading](releases/upgrade.md#mac-history-only-bundle).

## Developer builds and earlier installations

Use [Build from source](guides/build-from-source.md) for local builds.
The Mac app builder uses the maintained workspace.

| Task | Guide |
|---|---|
| Install and use a source-built Mac app | [Mac setup and everyday use](guides/install-macos.md) |
| Install the Debian package | [Install on Debian](guides/install-debian.md) |
| Run a source-built Docker service | [Docker installation](guides/install-docker.md) |
| Configure collection, TLS, geocoding, or terrain | [Configuration](guides/configuration.md) |
| Configure Fleet API polling | [Fleet setup](guides/fleet-setup.md) |
| Learn the command-line interface | [CLI reference](guides/cli.md) |
| Operate and diagnose Hub | [Operations](operations/runbook.md) |
| Let a mirroring Debian Hub record the car | [Switch from mirroring to recording](operations/switch-to-recording.md) |
| Back up or recover a deployment | [Backup and recovery](operations/backup-and-recovery.md) |
| Upgrade or plan rollback | [Upgrade and rollback](releases/upgrade.md) |
| Consult the earlier collector migration | [Source migration](releases/migration.md) |
| Solve a fault | [Troubleshooting](guides/troubleshooting.md) |

## Understand the system

- [Architecture](architecture/overview.md)
- [Source layout](architecture/source-layout.md)
- [HTTP and sync API](guides/api.md)
- [Security model](architecture/security-model.md)
- [Data and retention](operations/data-and-retention.md)
- [Error reporting (opt-in)](operations/error-reporting.md)
- [Independence and interoperability](architecture/independence-and-interoperability.md)

## Verify or reproduce a release

- [Calendar versioning](releases/versioning.md)
- [2026.36.1 release notes](releases/release-notes-2026.36.1.md)
- [v1.0.0 release notes](releases/release-notes-v1.0.0.md)
- [v1.0.0-beta.1 historical notes](releases/release-notes-v1.0.0-beta.1.md)
- [Changelog](releases/changelog.md)
- [Verify a release](releases/verification.md)
- [Historical release-key notes](releases/release-keys.md)
- [Release process](releases/releasing.md)
- [Corresponding Source](legal/source-availability.md)
- [Release compliance gate](releases/compliance.md)
- [Provenance](legal/provenance.md)

## Legal and project policies

- [Governance](governance/governance.md)
- [Citation metadata](../CITATION.cff)
- [Legal notice](legal/overview.md)
- [Licence](../LICENSE)
- [Additional terms](legal/additional-terms.md)
- [Notices](../NOTICE)
- [Third-party notices](legal/third-party-notices.md)
- [Trade marks](legal/trademarks.md)
- [Privacy](legal/privacy.md)
- [Security policy](../.github/SECURITY.md)
- [Support](../.github/SUPPORT.md)
- [Contributing](../.github/CONTRIBUTING.md)
- [Code of conduct](../.github/CODE_OF_CONDUCT.md)

## Maintainer and governance material

- [Dependency policy](legal/dependency-policy.md)
- [Branding guidelines](brand/branding-guidelines.md)
- [Repository settings](maintainers/github-repository-settings.md)
- [Documentation style](maintainers/documentation-style.md)

Tagged release documentation controls for that release. `main` may describe a
newer development state.
