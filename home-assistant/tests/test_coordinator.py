"""Tests for single-authority current-Hub polling."""

from __future__ import annotations

import asyncio
from dataclasses import replace
from datetime import UTC, datetime, timedelta
from unittest.mock import patch

import pytest
from aiohttp import web
from homeassistant.config_entries import ConfigEntryAuthFailed, ConfigEntryState
from homeassistant.const import CONF_HOST
from homeassistant.core import HomeAssistant
from homeassistant.helpers.aiohttp_client import async_get_clientsession
from homeassistant.helpers.update_coordinator import UpdateFailed
from pytest_homeassistant_custom_component.common import MockConfigEntry

from custom_components.tesatlas_hub.client import (
    HubAuthenticationError,
    HubConnectionError,
)
from custom_components.tesatlas_hub.const import (
    CONF_ACCESS_TOKEN,
    CONF_DEVICE_ID,
    CONF_HUB_ID,
    CONF_PORT,
    CONF_TOKEN_EXPIRES_AT_MS,
    CONF_USE_TLS,
    DOMAIN,
)
from custom_components.tesatlas_hub.coordinator import TesatlasDataCoordinator
from custom_components.tesatlas_hub.current_hub_client import CurrentHubClient
from custom_components.tesatlas_hub.models import HubEndpoint, VehicleState
from tests.helpers import (
    FIXTURE_ACCESS_TOKEN,
    FIXTURE_DEVICE_ID,
    FIXTURE_ROTATED_ACCESS_TOKEN,
    FixtureHubClient,
    initial_snapshot,
)


def _entry(hass: HomeAssistant) -> MockConfigEntry:
    entry = MockConfigEntry(
        domain=DOMAIN,
        unique_id="hub-fixture",
        data={
            CONF_HOST: "hub-fixture.local",
            CONF_PORT: 7443,
            CONF_USE_TLS: True,
            CONF_HUB_ID: "hub-fixture",
            CONF_DEVICE_ID: FIXTURE_DEVICE_ID,
            CONF_ACCESS_TOKEN: FIXTURE_ACCESS_TOKEN,
        },
    )
    entry.add_to_hass(hass)
    entry.mock_state(hass, ConfigEntryState.SETUP_IN_PROGRESS)
    return entry


def _set_expiry(
    hass: HomeAssistant, entry: MockConfigEntry, expires_at: datetime
) -> None:
    hass.config_entries.async_update_entry(
        entry,
        data={
            **entry.data,
            CONF_TOKEN_EXPIRES_AT_MS: int(expires_at.timestamp() * 1000),
        },
    )


async def test_initial_refresh_starts_thirty_second_polling(
    hass: HomeAssistant,
) -> None:
    client = FixtureHubClient()
    coordinator = TesatlasDataCoordinator(hass, _entry(hass), client)
    await coordinator.async_config_entry_first_refresh()

    assert client.snapshot_calls == 1
    assert coordinator.update_interval == timedelta(seconds=30)
    assert coordinator.last_event_id is None

    await coordinator.async_shutdown()
    assert client.closed is True


async def test_due_bearer_rotation_persists_before_switching_client(
    hass: HomeAssistant,
) -> None:
    now = datetime(2026, 9, 26, tzinfo=UTC)
    entry = _entry(hass)
    _set_expiry(hass, entry, now + timedelta(days=7))
    client = FixtureHubClient()
    coordinator = TesatlasDataCoordinator(hass, entry, client, now=lambda: now)

    original_update = hass.config_entries.async_update_entry

    def assert_persisted_before_switch(*args: object, **kwargs: object) -> None:
        assert client.bearer_updates == []
        original_update(*args, **kwargs)

    with patch.object(
        hass.config_entries,
        "async_update_entry",
        side_effect=assert_persisted_before_switch,
    ):
        await coordinator._async_update_data()

    assert client.rotation_calls == 1
    assert entry.data[CONF_ACCESS_TOKEN] == FIXTURE_ROTATED_ACCESS_TOKEN
    assert client.bearer_updates == [(FIXTURE_ROTATED_ACCESS_TOKEN, 2_000_000_000_000)]
    await coordinator.async_shutdown()


async def test_max_lifetime_rotation_prompts_once_and_stops_retrying(
    hass: HomeAssistant,
) -> None:
    """A terminal reason keeps reads alive, prompts once and suppresses rotation."""
    clock = [datetime(2026, 9, 26, tzinfo=UTC)]
    entry = _entry(hass)
    expires_at = clock[0] + timedelta(days=3)
    _set_expiry(hass, entry, expires_at)
    original = dict(entry.data)
    client = FixtureHubClient()
    client.rotation_reason = "max_lifetime"
    client.rotated_access_token = FIXTURE_ACCESS_TOKEN
    client.rotation_expires_at_ms = int(expires_at.timestamp() * 1000)
    coordinator = TesatlasDataCoordinator(hass, entry, client, now=lambda: clock[0])

    with patch.object(entry, "async_start_reauth") as start_reauth:
        for _ in range(5):
            snapshot = await coordinator._async_update_data()
            assert snapshot is not None
            clock[0] += timedelta(seconds=30)

    assert client.rotation_calls == 1
    assert client.snapshot_calls == 5
    start_reauth.assert_called_once_with(hass)
    assert coordinator.rotation_reason == "max_lifetime"
    assert dict(entry.data) == original
    assert client.bearer_updates == []

    # A re-paired credential ends the suppression and rotation resumes.
    client.rotation_reason = None
    client.rotated_access_token = FIXTURE_ROTATED_ACCESS_TOKEN
    client.rotation_expires_at_ms = 2_000_000_000_000
    hass.config_entries.async_update_entry(
        entry,
        data={
            **entry.data,
            CONF_ACCESS_TOKEN: "c" * 64,
            CONF_TOKEN_EXPIRES_AT_MS: int(expires_at.timestamp() * 1000),
        },
    )
    await coordinator._async_update_data()
    assert client.rotation_calls == 2
    assert coordinator.rotation_reason is None
    assert entry.data[CONF_ACCESS_TOKEN] == FIXTURE_ROTATED_ACCESS_TOKEN
    await coordinator.async_shutdown()


async def test_max_lifetime_rotation_saves_the_later_expiry_of_the_hub(
    hass: HomeAssistant,
) -> None:
    """The Hub extends a bearer on use, so its expiry can be past the saved one."""
    now = datetime(2026, 9, 26, tzinfo=UTC)
    entry = _entry(hass)
    _set_expiry(hass, entry, now + timedelta(days=7))
    hub_expiry_ms = int((now + timedelta(days=19)).timestamp() * 1000)
    client = FixtureHubClient()
    client.rotation_reason = "max_lifetime"
    client.rotated_access_token = FIXTURE_ACCESS_TOKEN
    client.rotation_expires_at_ms = hub_expiry_ms
    clock = [now]
    coordinator = TesatlasDataCoordinator(hass, entry, client, now=lambda: clock[0])

    with patch.object(entry, "async_start_reauth") as start_reauth:
        assert await coordinator._async_update_data() is client.snapshot
        # Inside the rotation window of the new expiry the answer stays terminal.
        clock[0] = now + timedelta(days=13)
        assert await coordinator._async_update_data() is client.snapshot

    start_reauth.assert_called_once_with(hass)
    assert client.rotation_calls == 1
    assert client.snapshot_calls == 2
    assert entry.data[CONF_ACCESS_TOKEN] == FIXTURE_ACCESS_TOKEN
    assert entry.data[CONF_TOKEN_EXPIRES_AT_MS] == hub_expiry_ms
    assert client.bearer_updates == [(FIXTURE_ACCESS_TOKEN, hub_expiry_ms)]
    await coordinator.async_shutdown()


async def test_max_lifetime_rotation_with_a_new_credential_is_rejected(
    hass: HomeAssistant, caplog: pytest.LogCaptureFixture
) -> None:
    """The terminal reason cannot carry a different bearer into storage."""
    now = datetime(2026, 9, 26, tzinfo=UTC)
    entry = _entry(hass)
    _set_expiry(hass, entry, now + timedelta(days=3))
    client = FixtureHubClient()
    client.rotation_reason = "max_lifetime"
    coordinator = TesatlasDataCoordinator(hass, entry, client, now=lambda: now)

    with patch.object(entry, "async_start_reauth") as start_reauth:
        await coordinator._async_update_data()

    assert "current credential" in caplog.text
    start_reauth.assert_not_called()
    assert entry.data[CONF_ACCESS_TOKEN] == FIXTURE_ACCESS_TOKEN
    assert client.bearer_updates == []
    await coordinator.async_shutdown()


@pytest.mark.parametrize("expires_in", [timedelta(days=6), timedelta(days=-1)])
async def test_rotation_failure_keeps_reading_and_retries_after_a_delay(
    hass: HomeAssistant, expires_in: timedelta
) -> None:
    """A failed rotation must not hide the data that the current bearer can read."""
    now = datetime(2026, 9, 26, tzinfo=UTC)
    clock = [now]
    entry = _entry(hass)
    _set_expiry(hass, entry, now + expires_in)
    client = FixtureHubClient()
    client.rotation_error = HubConnectionError("lost response")
    coordinator = TesatlasDataCoordinator(hass, entry, client, now=lambda: clock[0])

    assert await coordinator._async_update_data() is client.snapshot
    assert entry.data[CONF_ACCESS_TOKEN] == FIXTURE_ACCESS_TOKEN
    assert client.bearer_updates == []

    client.rotation_error = None
    clock[0] = now + timedelta(seconds=30)
    await coordinator._async_update_data()
    assert client.rotation_calls == 1
    clock[0] = now + timedelta(minutes=5)
    await coordinator._async_update_data()
    assert client.rotation_calls == 2
    assert client.snapshot_calls == 3
    assert entry.data[CONF_ACCESS_TOKEN] == FIXTURE_ROTATED_ACCESS_TOKEN
    await coordinator.async_shutdown()


async def test_refused_rotation_starts_reauthentication(
    hass: HomeAssistant,
) -> None:
    """A 401 to the rotation is final and must not fall through to a read."""
    now = datetime(2026, 9, 26, tzinfo=UTC)
    entry = _entry(hass)
    _set_expiry(hass, entry, now - timedelta(days=1))
    client = FixtureHubClient()
    client.rotation_error = HubAuthenticationError("rejected")
    coordinator = TesatlasDataCoordinator(hass, entry, client, now=lambda: now)

    with pytest.raises(ConfigEntryAuthFailed):
        await coordinator._async_update_data()

    assert client.snapshot_calls == 0
    await coordinator.async_shutdown()


async def test_rotation_rejects_another_paired_device(
    hass: HomeAssistant,
) -> None:
    now = datetime(2026, 9, 26, tzinfo=UTC)
    entry = _entry(hass)
    _set_expiry(hass, entry, now + timedelta(days=6))
    client = FixtureHubClient()
    client.rotated_device_id = "another-device"
    coordinator = TesatlasDataCoordinator(hass, entry, client, now=lambda: now)

    with pytest.raises(ConfigEntryAuthFailed, match="authentication expired"):
        await coordinator._async_update_data()

    assert entry.data[CONF_ACCESS_TOKEN] == FIXTURE_ACCESS_TOKEN
    assert client.bearer_updates == []
    await coordinator.async_shutdown()


async def test_rotation_rejects_out_of_range_expiry_before_persisting(
    hass: HomeAssistant, caplog: pytest.LogCaptureFixture
) -> None:
    now = datetime(2026, 9, 26, tzinfo=UTC)
    entry = _entry(hass)
    _set_expiry(hass, entry, now + timedelta(days=6))
    client = FixtureHubClient()
    client.rotation_expires_at_ms = 10**100
    coordinator = TesatlasDataCoordinator(hass, entry, client, now=lambda: now)

    await coordinator._async_update_data()
    assert "signed64" in caplog.text
    assert client.snapshot_calls == 1

    assert entry.data[CONF_ACCESS_TOKEN] == FIXTURE_ACCESS_TOKEN
    assert client.bearer_updates == []
    await coordinator.async_shutdown()


@pytest.mark.parametrize("expiry", [0, 1_790_380_800_000])
async def test_rotation_rejects_expired_issued_credential_before_persistence(
    hass: HomeAssistant, caplog: pytest.LogCaptureFixture, expiry: int
) -> None:
    now = datetime(2026, 9, 26, tzinfo=UTC)
    entry = _entry(hass)
    _set_expiry(hass, entry, now + timedelta(days=6))
    client = FixtureHubClient()
    client.rotation_expires_at_ms = expiry
    coordinator = TesatlasDataCoordinator(hass, entry, client, now=lambda: now)

    await coordinator._async_update_data()
    assert "future" in caplog.text
    assert client.snapshot_calls == 1
    assert entry.data[CONF_ACCESS_TOKEN] == FIXTURE_ACCESS_TOKEN
    assert client.bearer_updates == []
    await coordinator.async_shutdown()


async def test_rotation_rejects_control_character_token_before_persistence(
    hass: HomeAssistant, caplog: pytest.LogCaptureFixture
) -> None:
    now = datetime(2026, 9, 26, tzinfo=UTC)
    entry = _entry(hass)
    _set_expiry(hass, entry, now + timedelta(days=6))
    client = FixtureHubClient()
    client.rotated_access_token = "a" * 62 + "\r\n"
    coordinator = TesatlasDataCoordinator(hass, entry, client, now=lambda: now)

    await coordinator._async_update_data()
    assert "access_token" in caplog.text
    assert client.snapshot_calls == 1
    assert entry.data[CONF_ACCESS_TOKEN] == FIXTURE_ACCESS_TOKEN
    assert client.bearer_updates == []
    await coordinator.async_shutdown()


async def test_signed64_maximum_expiry_schedules_without_datetime_conversion(
    hass: HomeAssistant,
) -> None:
    entry = _entry(hass)
    hass.config_entries.async_update_entry(
        entry, data={**entry.data, CONF_TOKEN_EXPIRES_AT_MS: 2**63 - 1}
    )
    client = FixtureHubClient()
    coordinator = TesatlasDataCoordinator(hass, entry, client)
    await coordinator._async_update_data()
    assert client.rotation_calls == 0
    assert client.snapshot_calls == 1
    await coordinator.async_shutdown()


async def test_rotated_signed64_maximum_expiry_is_persisted_without_narrowing(
    hass: HomeAssistant,
) -> None:
    now = datetime(2026, 9, 26, tzinfo=UTC)
    entry = _entry(hass)
    _set_expiry(hass, entry, now + timedelta(days=6))
    client = FixtureHubClient()
    client.rotation_expires_at_ms = 2**63 - 1
    coordinator = TesatlasDataCoordinator(hass, entry, client, now=lambda: now)
    await coordinator._async_update_data()
    assert entry.data[CONF_TOKEN_EXPIRES_AT_MS] == 2**63 - 1
    assert client.bearer_updates == [(FIXTURE_ROTATED_ACCESS_TOKEN, 2**63 - 1)]
    await coordinator.async_shutdown()


async def test_cancelled_shutdown_waiter_rejoins_client_cleanup(
    hass: HomeAssistant,
) -> None:
    client = FixtureHubClient()
    coordinator = TesatlasDataCoordinator(hass, _entry(hass), client)
    cleanup_started = asyncio.Event()
    finish_cleanup = asyncio.Event()
    original_close = client.async_close

    async def blocked_close() -> None:
        cleanup_started.set()
        await finish_cleanup.wait()
        await original_close()

    with patch.object(client, "async_close", side_effect=blocked_close) as close:
        first = asyncio.create_task(coordinator.async_shutdown())
        await asyncio.wait_for(cleanup_started.wait(), timeout=1)
        first.cancel()
        with pytest.raises(asyncio.CancelledError):
            await first
        retry = asyncio.create_task(coordinator.async_shutdown())
        await asyncio.sleep(0)
        assert not retry.done()
        assert client.closed is False
        finish_cleanup.set()
        await asyncio.wait_for(retry, timeout=1)
        await coordinator.async_shutdown()
        close.assert_awaited_once()
    assert client.closed is True


async def test_due_rotation_is_not_attempted_concurrently(
    hass: HomeAssistant,
) -> None:
    now = datetime(2026, 9, 26, tzinfo=UTC)
    entry = _entry(hass)
    _set_expiry(hass, entry, now + timedelta(days=6))
    client = FixtureHubClient()
    coordinator = TesatlasDataCoordinator(hass, entry, client, now=lambda: now)
    rotation_started = asyncio.Event()
    finish_rotation = asyncio.Event()
    original_rotate = client.async_rotate

    async def blocked_rotate() -> object:
        rotation_started.set()
        await finish_rotation.wait()
        return await original_rotate()

    with patch.object(client, "async_rotate", side_effect=blocked_rotate):
        first = asyncio.create_task(coordinator._async_update_data())
        await rotation_started.wait()
        second = asyncio.create_task(coordinator._async_update_data())
        await asyncio.sleep(0)
        assert client.rotation_calls == 0
        finish_rotation.set()
        await asyncio.gather(first, second)

    assert client.rotation_calls == 1
    await coordinator.async_shutdown()


async def test_outage_backoff_recovers_to_default_interval(
    hass: HomeAssistant,
) -> None:
    client = FixtureHubClient()
    coordinator = TesatlasDataCoordinator(hass, _entry(hass), client)
    client.snapshot_error = HubConnectionError("offline")

    with pytest.raises(UpdateFailed):
        await coordinator._async_update_data()
    assert coordinator.update_interval == timedelta(seconds=30)
    with pytest.raises(UpdateFailed):
        await coordinator._async_update_data()
    assert coordinator.update_interval == timedelta(seconds=60)

    client.snapshot_error = None
    await coordinator._async_update_data()
    assert coordinator.update_interval == timedelta(seconds=30)
    await coordinator.async_shutdown()


async def test_outage_backoff_reaches_and_caps_at_five_minutes(
    hass: HomeAssistant,
) -> None:
    """Keep transient polling backoff bounded at the declared five-minute cap."""
    client = FixtureHubClient()
    coordinator = TesatlasDataCoordinator(hass, _entry(hass), client)
    client.snapshot_error = HubConnectionError("offline")

    for expected_seconds in (30, 60, 120, 300, 300):
        with pytest.raises(UpdateFailed):
            await coordinator._async_update_data()
        assert coordinator.update_interval == timedelta(seconds=expected_seconds)

    await coordinator.async_shutdown()


async def test_all_failed_current_reads_back_off_and_recover(
    hass: HomeAssistant,
) -> None:
    client = FixtureHubClient()
    coordinator = TesatlasDataCoordinator(hass, _entry(hass), client)
    healthy = client.snapshot
    unavailable = healthy.create(
        info=healthy.info,
        status=healthy.status,
        vehicles=[
            VehicleState(vehicle.vehicle_id, vehicle.name, current_read_failed=True)
            for vehicle in healthy.vehicles.values()
        ],
        received_at=healthy.received_at,
    )
    client.snapshot = unavailable

    for expected_seconds in (30, 60, 120, 300, 300):
        assert await coordinator._async_update_data() is unavailable
        assert coordinator.update_interval == timedelta(seconds=expected_seconds)

    client.snapshot = healthy
    assert await coordinator._async_update_data() is healthy
    assert coordinator.update_interval == timedelta(seconds=30)

    client.snapshot = unavailable
    await coordinator._async_update_data()
    assert coordinator.update_interval == timedelta(seconds=30)
    await coordinator.async_shutdown()


async def test_bad_name_in_the_vehicle_list_keeps_every_vehicle_updating(
    hass: HomeAssistant,
    aiohttp_server,
    socket_enabled,
    caplog: pytest.LogCaptureFixture,
) -> None:
    """One unusable list name must not make all vehicles unavailable."""
    del socket_enabled
    hub_id = "11111111-1111-4111-8111-111111111111"
    healthy_id = "22222222-2222-4222-8222-222222222222"
    bad_name_id = "33333333-3333-4333-8333-333333333333"

    async def discovery(_request: web.Request) -> web.Response:
        return web.json_response(
            {
                "hub_id": hub_id,
                "protocol": "teslatlas-sync",
                "protocol_major": 1,
                "api_versions": ["1.0"],
                "capabilities": ["query.vehicles", "query.current"],
            }
        )

    async def vehicles(_request: web.Request) -> web.Response:
        return web.json_response(
            {
                "vehicles": [
                    {"vehicle_id": healthy_id, "display_name": "Atlas"},
                    {"vehicle_id": bad_name_id, "display_name": 7},
                ]
            }
        )

    async def current(request: web.Request) -> web.Response:
        return web.json_response(
            {
                "vehicle_id": request.match_info["vehicle_id"],
                "observed_at_ms": None,
                "battery_level": 50,
            }
        )

    app = web.Application()
    app.router.add_get("/.well-known/teslatlas-hub", discovery)
    app.router.add_get("/v1/vehicles", vehicles)
    app.router.add_get("/v1/vehicles/{vehicle_id}/current", current)
    server = await aiohttp_server(app)
    entry = _entry(hass)
    hass.config_entries.async_update_entry(
        entry, data={**entry.data, CONF_HUB_ID: hub_id}
    )
    client = CurrentHubClient(
        async_get_clientsession(hass),
        HubEndpoint(host=server.host, port=server.port, use_tls=False),
        bearer_token=FIXTURE_ACCESS_TOKEN,
        expected_hub_id=hub_id,
    )
    coordinator = TesatlasDataCoordinator(hass, entry, client)

    for _ in range(2):
        snapshot = await coordinator._async_update_data()
        assert snapshot.vehicles[healthy_id].name == "Atlas"
        assert snapshot.vehicles[bad_name_id].name == "Tesla vehicle"
        for vehicle in snapshot.vehicles.values():
            assert vehicle.state_of_charge == 50
            assert vehicle.current_read_failed is False
    assert caplog.text.count("invalid display_name") == 1
    await coordinator.async_shutdown()


async def test_identity_change_is_authentication_failure_before_publish(
    hass: HomeAssistant,
) -> None:
    client = FixtureHubClient()
    client.snapshot = replace(
        initial_snapshot(),
        info=replace(initial_snapshot().info, hub_id="other-hub"),
    )
    coordinator = TesatlasDataCoordinator(hass, _entry(hass), client)

    with pytest.raises(ConfigEntryAuthFailed, match="identity"):
        await coordinator._async_update_data()
    await coordinator.async_shutdown()


async def test_vehicle_removal_replaces_prior_mapping(
    hass: HomeAssistant,
) -> None:
    client = FixtureHubClient()
    coordinator = TesatlasDataCoordinator(hass, _entry(hass), client)
    await coordinator.async_config_entry_first_refresh()
    without_beta = initial_snapshot().create(
        info=initial_snapshot().info,
        status=initial_snapshot().status,
        vehicles=[initial_snapshot().vehicles["vehicle-alpha"]],
        received_at=initial_snapshot().received_at,
    )
    client.snapshot = without_beta

    coordinator.async_set_updated_data(await coordinator._async_update_data())
    assert tuple(coordinator.data.vehicles) == ("vehicle-alpha",)
    await coordinator.async_shutdown()
