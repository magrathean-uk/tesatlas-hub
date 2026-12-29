<p align="center">
  <img src="https://raw.githubusercontent.com/magrathean-uk/tesatlas-hub/main/docs/assets/tesatlas-hub-icon.png" width="96" height="96" alt="">
</p>

<h1 align="center">Tesatlas Home Assistant</h1>

<p align="center">Read-only vehicle sensors for Home Assistant, using the public Tesatlas Hub HTTP API.</p>

<p align="center">
  <a href="docs/architecture/overview.md">Documentation</a> ·
  <a href="LICENSE">Licence</a>
</p>

## Overview

Read-only vehicle sensors for Home Assistant, using the public Tesatlas Hub HTTP API. The integration connects to your Hub; it does not contact Tesla or ask for Tesla credentials.

## Status

This checkout contains candidate version `2026.36.2`, bound to `hub-http-v1@1.3.0`. It has not been published through HACS. Do not install it on a production Home Assistant instance yet.

The [compatibility record](compatibility/hub.json) names the served 1.3.0 contract that the tests in this folder check with synthetic data. It is not a live-Hub acceptance result: it does not prove that this checkout works with a current real Hub, and it does not establish HA OS, real-data operation, replacement upgrades or broader platform acceptance.

## What it provides

- Manual setup, invitation pairing, reauthentication and endpoint reconfiguration.
- One polling coordinator per entry, with a 30-second interval, no overlapping refreshes and at most four current-state reads in flight.
- Vehicle sensors for charge level, charging state, power and limit, range, odometer, activity, temperatures, lock state, software state and the time of the last telemetry.
- Stable vehicle and entity identities, dynamic vehicle addition, and unavailable entities when a vehicle disappears.
- Credential rotation and diagnostics that redact credentials, identities, endpoints and locations.

Missing fields remain unknown; numeric zero remains zero. There are no vehicle commands, buttons or switches. Zeroconf and event streaming are not implemented by the current profile. Collector health, Fleet cost, backup age and data quality are not exposed as sensors.

## Try it in an isolated Home Assistant installation

The locked development environment uses Home Assistant `2026.12.3`. The minimum version declared in [hacs.json](hacs.json) is `2026.8.3`, and the Compose example below pins `2026.12.3`. `uv run --isolated --locked --no-default-groups --group floor pytest` runs the tests against that minimum in a separate environment. Use a compatible Hub that implements the checked profile, a reachable HTTPS endpoint with a trusted certificate, and a fresh pairing invitation. A certificate pin supplements normal certificate and hostname validation.

1. Back up the Home Assistant configuration and the previous component before replacing an installation.
2. From this repository, copy only `custom_components/tesatlas_hub` to `/config/custom_components/tesatlas_hub`, including its `profile` and `translations` directories. Exclude generated caches. Restart Home Assistant.
3. Open **Settings > Devices & services > Add integration > Tesatlas Hub**.
4. Enter the Hub host, port and TLS settings. Keep TLS enabled; plain HTTP is accepted only for a loopback IP address such as `127.0.0.1`. Supply the certificate fingerprint when provided with the invitation.
5. Enter the pairing ID, secret and device name. Complete the validation step so the integration can confirm authenticated access before saving the credential.

This is a custom integration, not a Supervisor add-on or a HACS publication. Do not copy the test tools, fixtures or development environment into `/config`.

For an isolated Linux Container installation, use the [Container guide](docs/guides/docker.md) and the pinned [Compose example](compose.yaml). A Mac can access a separately managed Home Assistant runtime; this project does not install a native macOS Home Assistant service.

## Everyday operation

Use the entry's reauthentication flow with a fresh invitation when a credential expires or is revoked. The Hub decides whether a credential is still valid; the saved expiry only tells the integration when to ask for a rotation. An older entry that uses plain HTTP to another host keeps working and logs a warning. Its reauthentication asks you to reconfigure it with TLS and a certificate fingerprint first. Reconfigure an endpoint through Home Assistant; the new endpoint must identify the same Hub. Stop if the certificate, pin or Hub identity is unexpected.

For an intentional certificate replacement, or to pin an existing unpinned entry, reconfigure with HTTPS and the Hub's lowercase 64-character certificate fingerprint. Verify and approve the displayed fingerprint, then enter a fresh invitation from the same Hub. The integration validates the new credential before updating the saved connection and preserves the entry identity. A connection failure during validation can retry the issued credential without claiming the invitation again; an expired or rejected replacement returns to fresh invitation entry.

A temporary outage makes affected entities unavailable. An invalid answer for one vehicle affects only that vehicle, and a vehicle time more than five minutes in the future leaves only the time of its last telemetry unknown. The integration retries with bounded backoff up to 300 seconds. Missing current-state values stay unknown. See [support](.github/SUPPORT.md) for setup and recovery checks.

When you remove the entry or pair it again, the integration asks the Hub to revoke the device that it no longer uses, so that a token in an old backup stops working. If the Hub is offline or does not confirm this, the log says so and the token stays valid until it expires: list the devices on the Hub with `tesatlas-hub control paired-devices` and end the old one with `tesatlas-hub control revoke-device <device id>`.

The **Last telemetry** sensor changes only when new telemetry arrives. The older **Telemetry age** sensor writes a new state at every poll, about 2,880 rows a day for each car, so it is off in a new installation. It stays on where you had it: once no automation or dashboard uses it, disable it in its entity settings.

Protect the whole Home Assistant configuration directory, including `core.config_entries`, as credential-bearing data. To roll back, stop Home Assistant and restore the matching configuration backup and component version before restarting. Older components may not understand a newer configuration schema.

## Development and reference

Start with [contributing](.github/CONTRIBUTING.md) for local setup and targeted checks.

- [Architecture](docs/architecture/overview.md): requests, credentials and entity lifecycle.
- [Protocol binding](docs/reference/protocol-readiness.md): embedded profile and compatibility limits.
- [Product versioning](docs/reference/product-versioning.md): component, Home Assistant and protocol versions.
- [Security](.github/SECURITY.md): reporting and data boundaries.

## Licence

Tesatlas Home Assistant is licensed under the Apache License 2.0. See [LICENSE](LICENSE) and [NOTICE](NOTICE). See [licensing and attribution](docs/legal/licensing.md) for the distinction between this integration, its protocol bundle and third-party dependencies. Contributions: see [CONTRIBUTING](.github/CONTRIBUTING.md).

<sub>© 2026 MAGRATHEAN UK LTD · [Legal](https://github.com/magrathean-uk/.github/blob/main/LEGAL.md)</sub>
