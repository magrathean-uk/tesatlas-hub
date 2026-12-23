# SPDX-License-Identifier: Apache-2.0
"""Best-effort revocation of a device credential that is no longer used."""

from __future__ import annotations

import asyncio
import logging
from collections.abc import Mapping
from typing import TYPE_CHECKING, Any

from homeassistant.const import CONF_HOST

from .client import (
    HubAuthenticationError,
    HubClientError,
    HubIdentityError,
    create_client,
)
from .const import (
    CONF_ACCESS_TOKEN,
    CONF_HUB_ID,
    CONF_PORT,
    CONF_TLS_PIN,
    CONF_USE_TLS,
)
from .credentials import validate_access_token
from .models import HubEndpoint

if TYPE_CHECKING:
    from homeassistant.core import HomeAssistant

_LOGGER = logging.getLogger(__name__)

# Removing an entry waits for this, so an absent Hub must not hold it up for long.
REVOKE_TIMEOUT_SECONDS = 10


async def async_revoke_device(
    hass: HomeAssistant, entry_data: Mapping[str, Any]
) -> None:
    """Ask the Hub to revoke the credential in this data; a failure is only logged."""
    required = (CONF_HOST, CONF_PORT, CONF_USE_TLS, CONF_HUB_ID, CONF_ACCESS_TOKEN)
    if any(key not in entry_data for key in required):
        return
    try:
        validate_access_token(entry_data[CONF_ACCESS_TOKEN])
        client = create_client(
            HubEndpoint(
                host=entry_data[CONF_HOST],
                port=entry_data[CONF_PORT],
                use_tls=entry_data[CONF_USE_TLS],
                tls_pin=entry_data.get(CONF_TLS_PIN),
            ),
            bearer_token=entry_data[CONF_ACCESS_TOKEN],
            expected_hub_id=entry_data[CONF_HUB_ID],
            hass=hass,
            # An entry from before TLS was required used this channel at every poll.
            allow_plain_http=True,
        )
        try:
            async with asyncio.timeout(REVOKE_TIMEOUT_SECONDS):
                await client.async_revoke()
        finally:
            await client.async_close()
    except (HubClientError, TimeoutError) as err:
        if isinstance(err, HubAuthenticationError) and not isinstance(
            err, HubIdentityError
        ):
            # The Hub no longer accepts the credential, so there is nothing to revoke.
            return
        _LOGGER.warning(
            "A Tesatlas Hub credential that Home Assistant no longer uses could not "
            "be revoked and stays valid until it expires. Revoke its device on the "
            "Hub with control revoke-device"
        )
