# Tesatlas Home Assistant

`custom_components/tesatlas_hub` is a read-only integration for the Hub's public HTTP profile. `../AGENTS.md` applies too. New features are parked, but people have it installed and it is the reference for third-party clients, so it must keep working at every change to the Hub's API.

## What must stay true

- Use only the routes of the profile that the Hub serves. No commands, no event stream, no access to the Hub's storage, and no Tesla credentials.
- One polling loop per entry that never overlaps itself, and at most four reads at once.
- Check the certificate and the Hub's identity before a saved credential is sent. Save a new credential before the old one is dropped.
- Keep device and entity IDs stable, because people's dashboards and automations use them.
- Show missing data as missing, not as zero, an outage or a removed vehicle.
- Keep diagnostics redacted: no credential, address or position.

## Checks

`.github/CONTRIBUTING.md` describes the pinned environment. Run `tools/gate.sh` in this folder to check both supported versions. For focused checks, keep the pytest plugins in separate environments.

```sh
uv run --isolated --locked pytest tests/test_config_flow.py tests/test_coordinator.py tests/test_diagnostics.py
uv run --isolated --locked --no-default-groups --group floor pytest
uv run --isolated --locked ruff check .
```

A change to the client also needs `tests/integration/test_current_hub_client.py`, entities `tests/test_sensor.py`, set-up or migration `tests/test_init.py` and `tests/test_migration.py`, and documentation `tests/test_documentation.py`. Unit tests do not prove an installed integration or a real Hub, so name what was not tried.

Read `docs/architecture/overview.md`, `docs/reference/protocol-readiness.md` and `.github/SECURITY.md` before you change one of those boundaries.
