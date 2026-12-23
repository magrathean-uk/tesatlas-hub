"""Tesatlas Hub Home Assistant integration."""

from __future__ import annotations

import asyncio
import logging
from typing import TYPE_CHECKING

from homeassistant.config_entries import ConfigEntry
from homeassistant.const import CONF_HOST
from homeassistant.core import HomeAssistant
from homeassistant.exceptions import ConfigEntryError

from .client import create_client, endpoint_requires_tls
from .const import (
    CONF_ACCESS_TOKEN,
    CONF_HUB_ID,
    CONF_PORT,
    CONF_TLS_PIN,
    CONF_TOKEN_EXPIRES_AT_MS,
    CONF_USE_TLS,
    CONFIG_ENTRY_MINOR_VERSION,
    CONFIG_ENTRY_VERSION,
    PLATFORMS,
)
from .coordinator import TesatlasDataCoordinator
from .models import HubEndpoint
from .revocation import async_revoke_device

if TYPE_CHECKING:
    from homeassistant.helpers.typing import ConfigType

_LOGGER = logging.getLogger(__name__)

type TesatlasConfigEntry = ConfigEntry[TesatlasDataCoordinator]


async def async_setup(hass: HomeAssistant, config: ConfigType) -> bool:
    """Set up the config-entry-only integration."""
    return True


async def async_setup_entry(
    hass: HomeAssistant,
    entry: TesatlasConfigEntry,
) -> bool:
    """Validate one Hub and start its bounded polling coordinator."""
    required = (CONF_HOST, CONF_PORT, CONF_USE_TLS, CONF_HUB_ID, CONF_ACCESS_TOKEN)
    missing = [key for key in required if key not in entry.data]
    if missing:
        raise ConfigEntryError(
            "Tesatlas Hub config entry is missing required data: " + ", ".join(missing)
        )
    endpoint = HubEndpoint(
        host=entry.data[CONF_HOST],
        port=entry.data[CONF_PORT],
        use_tls=entry.data[CONF_USE_TLS],
        tls_pin=entry.data.get(CONF_TLS_PIN),
    )
    client = create_client(
        endpoint,
        bearer_token=entry.data[CONF_ACCESS_TOKEN],
        expected_hub_id=entry.data[CONF_HUB_ID],
        bearer_expires_at_ms=entry.data.get(CONF_TOKEN_EXPIRES_AT_MS),
        hass=hass,
        # An entry from before TLS was required must keep working.
        allow_plain_http=True,
    )
    coordinator = TesatlasDataCoordinator(hass, entry, client)
    entry.runtime_data = coordinator
    try:
        await coordinator.async_config_entry_first_refresh()
        await hass.config_entries.async_forward_entry_setups(entry, PLATFORMS)
    except asyncio.CancelledError:
        await coordinator.async_shutdown()
        raise
    except Exception:
        await coordinator.async_shutdown()
        raise
    if endpoint_requires_tls(endpoint):
        # Logged after a successful setup, so that setup retries do not repeat it.
        _LOGGER.warning(
            "A Tesatlas Hub entry uses plain HTTP, so other devices on the network "
            "can read its credential. Reconfigure the entry with TLS"
        )
    return True


async def async_unload_entry(
    hass: HomeAssistant,
    entry: TesatlasConfigEntry,
) -> bool:
    """Unload entities and release all polling resources."""
    if unload_ok := await hass.config_entries.async_unload_platforms(entry, PLATFORMS):
        await entry.runtime_data.async_shutdown()
    return unload_ok


async def async_remove_entry(
    hass: HomeAssistant,
    entry: TesatlasConfigEntry,
) -> None:
    """End the access of this entry, because backups can still hold its token."""
    await async_revoke_device(hass, entry.data)


async def async_migrate_entry(
    hass: HomeAssistant,
    entry: TesatlasConfigEntry,
) -> bool:
    """Advance known entry metadata without inventing a legacy wire schema."""
    if entry.version != CONFIG_ENTRY_VERSION:
        return False
    if entry.minor_version < CONFIG_ENTRY_MINOR_VERSION:
        hass.config_entries.async_update_entry(
            entry,
            version=CONFIG_ENTRY_VERSION,
            minor_version=CONFIG_ENTRY_MINOR_VERSION,
        )
    return True
