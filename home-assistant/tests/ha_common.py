"""Test helpers from whichever Home Assistant test plugin is installed.

The development group uses pytest-homeassistant. The floor group tests an older
Home Assistant, for which only pytest-homeassistant-custom-component exists.
"""

try:
    from pytest_homeassistant.common import MockConfigEntry
except ModuleNotFoundError:
    from pytest_homeassistant_custom_component.common import MockConfigEntry

__all__ = ["MockConfigEntry"]
