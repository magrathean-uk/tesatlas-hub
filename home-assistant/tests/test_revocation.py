# SPDX-License-Identifier: Apache-2.0
"""Tests for ending a device's access when Home Assistant stops using it."""

from __future__ import annotations

import asyncio
from collections.abc import Awaitable, Callable
from typing import Any
from unittest.mock import AsyncMock, patch

import pytest
from aiohttp import web
from homeassistant.config_entries import SOURCE_REAUTH, SOURCE_RECONFIGURE
from homeassistant.const import CONF_HOST
from homeassistant.core import HomeAssistant
from pytest_homeassistant_custom_component.common import MockConfigEntry

from custom_components.tesatlas_hub import revocation
from custom_components.tesatlas_hub.config_flow import APPROVE_NEW_TLS_PIN
from custom_components.tesatlas_hub.const import (
    CONF_ACCESS_TOKEN,
    CONF_DEVICE_ID,
    CONF_DEVICE_NAME,
    CONF_HUB_ID,
    CONF_PAIRING_ID,
    CONF_PAIRING_SECRET,
    CONF_PORT,
    CONF_TLS_PIN,
    CONF_TOKEN_EXPIRES_AT_MS,
    CONF_USE_TLS,
    DOMAIN,
)
from custom_components.tesatlas_hub.models import HubEndpoint
from tests.helpers import (
    FIXTURE_ACCESS_TOKEN,
    FIXTURE_DEVICE_ID,
    FIXTURE_EXPIRES_AT_MS,
    FixtureHubClient,
)

HUB_ID = "11111111-1111-4111-8111-111111111111"
OTHER_HUB_ID = "22222222-2222-4222-8222-222222222222"
OLD_TOKEN = "c" * 64
OLD_DEVICE_ID = "55555555-5555-4555-8555-555555555555"
PAIRING_INPUT = {
    CONF_PAIRING_ID: "44444444-4444-4444-8444-444444444444",
    CONF_PAIRING_SECRET: "fixture-pairing-secret",
    CONF_DEVICE_NAME: "Home Assistant",
}


def _entry(hass: HomeAssistant, **data: Any) -> MockConfigEntry:
    entry = MockConfigEntry(
        domain=DOMAIN,
        title="Fixture Hub",
        unique_id=data.get(CONF_HUB_ID, "hub-fixture"),
        version=1,
        minor_version=2,
        data={
            CONF_HOST: "old-hub.local",
            CONF_PORT: 443,
            CONF_USE_TLS: True,
            CONF_TLS_PIN: "c" * 64,
            CONF_HUB_ID: "hub-fixture",
            CONF_ACCESS_TOKEN: OLD_TOKEN,
            CONF_DEVICE_ID: OLD_DEVICE_ID,
            CONF_TOKEN_EXPIRES_AT_MS: FIXTURE_EXPIRES_AT_MS,
        }
        | data,
    )
    entry.add_to_hass(hass)
    return entry


async def _http_entry(
    hass: HomeAssistant,
    aiohttp_server,
    answer: Callable[[], Awaitable[web.Response]],
    *,
    hub_id: str = HUB_ID,
    capabilities: tuple[str, ...] = ("query.vehicles", "query.current", "auth.revoke"),
) -> tuple[MockConfigEntry, list[tuple[str | None, bytes]]]:
    """Save an entry for a real local server that records each revocation."""
    revocations: list[tuple[str | None, bytes]] = []

    async def discovery(request: web.Request) -> web.Response:
        assert "Authorization" not in request.headers
        return web.json_response(
            {
                "hub_id": hub_id,
                "protocol": "teslatlas-sync",
                "protocol_major": 1,
                "api_versions": ["1.0"],
                "capabilities": list(capabilities),
            }
        )

    async def revoke(request: web.Request) -> web.Response:
        revocations.append((request.headers.get("Authorization"), await request.read()))
        return await answer()

    app = web.Application()
    app.router.add_get("/.well-known/teslatlas-hub", discovery)
    app.router.add_post("/v1/device/revoke", revoke)
    server = await aiohttp_server(app)
    entry = _entry(
        hass,
        **{
            CONF_HOST: server.host,
            CONF_PORT: server.port,
            CONF_USE_TLS: False,
            CONF_TLS_PIN: None,
            CONF_HUB_ID: HUB_ID,
        },
    )
    return entry, revocations


@pytest.mark.parametrize(
    ("status", "warned"), [(204, False), (401, False), (503, True), (200, True)]
)
async def test_removed_entry_revokes_its_device_and_always_goes(
    hass: HomeAssistant,
    aiohttp_server,
    socket_enabled,
    caplog: pytest.LogCaptureFixture,
    status: int,
    warned: bool,
) -> None:
    """The token in a backup must not outlive the entry that used it."""

    async def answer() -> web.Response:
        return web.Response(status=status)

    entry, revocations = await _http_entry(hass, aiohttp_server, answer)

    await hass.config_entries.async_remove(entry.entry_id)

    assert revocations == [(f"Bearer {OLD_TOKEN}", b"")]
    assert not hass.config_entries.async_entries(DOMAIN)
    assert ("control revoke-device" in caplog.text) is warned
    assert "Error calling entry remove callback" not in caplog.text
    assert OLD_TOKEN not in caplog.text


@pytest.mark.parametrize(
    "server",
    [
        {"hub_id": OTHER_HUB_ID},
        {"capabilities": ("query.vehicles", "query.current")},
    ],
)
async def test_removed_entry_sends_no_token_to_another_or_older_hub(
    hass: HomeAssistant,
    aiohttp_server,
    socket_enabled,
    caplog: pytest.LogCaptureFixture,
    server: dict[str, Any],
) -> None:
    """The Hub's identity and capability are checked before the token is sent."""

    async def answer() -> web.Response:
        return web.Response(status=204)

    entry, revocations = await _http_entry(hass, aiohttp_server, answer, **server)

    await hass.config_entries.async_remove(entry.entry_id)

    assert revocations == []
    assert not hass.config_entries.async_entries(DOMAIN)
    assert "control revoke-device" in caplog.text


async def test_silent_hub_does_not_block_the_removal(
    hass: HomeAssistant, caplog: pytest.LogCaptureFixture
) -> None:
    """A Hub that never answers holds the removal up only for the limit."""
    client = FixtureHubClient()

    async def never() -> None:
        await asyncio.Event().wait()

    entry = _entry(hass)
    with (
        patch.object(revocation, "create_client", return_value=client),
        patch.object(revocation, "REVOKE_TIMEOUT_SECONDS", 0.01),
        patch.object(client, "async_revoke", new=never),
    ):
        async with asyncio.timeout(5):
            await hass.config_entries.async_remove(entry.entry_id)

    assert client.closed is True
    assert not hass.config_entries.async_entries(DOMAIN)
    assert "control revoke-device" in caplog.text


@pytest.fixture
def paired_again(hass: HomeAssistant):
    """Give the flows a working Hub, and record the client that revokes."""
    revoker = FixtureHubClient()
    with (
        patch(
            "custom_components.tesatlas_hub.config_flow.create_client",
            side_effect=lambda *_args, **_kwargs: FixtureHubClient(),
        ),
        patch.object(revocation, "create_client", return_value=revoker) as factory,
        patch.object(hass.config_entries, "async_reload", AsyncMock(return_value=True)),
    ):
        yield revoker, factory


async def test_reauthentication_revokes_the_replaced_device(
    hass: HomeAssistant, paired_again
) -> None:
    """A new pairing must not leave the former token valid on the Hub."""
    revoker, factory = paired_again
    entry = _entry(hass)
    result = await hass.config_entries.flow.async_init(
        DOMAIN,
        context={"source": SOURCE_REAUTH, "entry_id": entry.entry_id},
        data=entry.data,
    )
    factory.assert_not_called()
    result = await hass.config_entries.flow.async_configure(
        result["flow_id"], PAIRING_INPUT
    )
    await hass.async_block_till_done()

    assert result["reason"] == "reauth_successful"
    assert entry.data[CONF_ACCESS_TOKEN] == FIXTURE_ACCESS_TOKEN
    assert revoker.revoke_calls == 1
    assert revoker.closed is True
    assert factory.call_args.kwargs["bearer_token"] == OLD_TOKEN
    assert factory.call_args.kwargs["expected_hub_id"] == "hub-fixture"


async def test_new_pairing_for_the_same_device_is_never_revoked(
    hass: HomeAssistant, paired_again
) -> None:
    """Revoking by the former token would also end the new one."""
    revoker, _factory = paired_again
    entry = _entry(hass, **{CONF_DEVICE_ID: FIXTURE_DEVICE_ID})
    result = await hass.config_entries.flow.async_init(
        DOMAIN,
        context={"source": SOURCE_REAUTH, "entry_id": entry.entry_id},
        data=entry.data,
    )
    result = await hass.config_entries.flow.async_configure(
        result["flow_id"], PAIRING_INPUT
    )
    await hass.async_block_till_done()

    assert result["reason"] == "reauth_successful"
    assert revoker.revoke_calls == 0


async def test_replaced_certificate_revokes_over_the_approved_connection(
    hass: HomeAssistant, paired_again
) -> None:
    """The former token goes only to the endpoint that was approved and validated."""
    revoker, factory = paired_again
    entry = _entry(hass)
    result = await hass.config_entries.flow.async_init(
        DOMAIN,
        context={"source": SOURCE_RECONFIGURE, "entry_id": entry.entry_id},
        data=entry.data,
    )
    result = await hass.config_entries.flow.async_configure(
        result["flow_id"],
        {
            CONF_HOST: "replacement.local",
            CONF_PORT: 8443,
            CONF_USE_TLS: True,
            CONF_TLS_PIN: "d" * 64,
        },
    )
    result = await hass.config_entries.flow.async_configure(
        result["flow_id"], {APPROVE_NEW_TLS_PIN: True}
    )
    factory.assert_not_called()
    result = await hass.config_entries.flow.async_configure(
        result["flow_id"], PAIRING_INPUT
    )
    await hass.async_block_till_done()

    assert result["reason"] == "reconfigure_successful"
    assert revoker.revoke_calls == 1
    assert factory.call_args.args == (
        HubEndpoint(
            host="replacement.local", port=8443, use_tls=True, tls_pin="d" * 64
        ),
    )
    assert factory.call_args.kwargs["bearer_token"] == OLD_TOKEN
