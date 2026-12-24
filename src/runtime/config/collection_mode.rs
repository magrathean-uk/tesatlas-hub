// SPDX-License-Identifier: AGPL-3.0-only

//! `[collector] mode`: collection windows (the default) or always-on
//! collection on Linux and other non-macOS builds.

use serde::{Deserialize, Serialize};

use super::ConfigError;

/// `[collector] mode`: when the service lets the collector send to Tesla.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CollectionMode {
    /// Only inside an Open collection window opened with a signed grant.
    #[default]
    Windows,
    /// From service start for as long as the service runs, with no window,
    /// grant, issuer trust, anchor or time probe. Refused on macOS builds.
    AlwaysOn,
}

impl CollectionMode {
    /// The value shown by `status`, `doctor` and `window status`.
    pub const fn code(self) -> &'static str {
        match self {
            Self::Windows => "windows",
            Self::AlwaysOn => "always_on",
        }
    }

    /// The source database's current position to read beside serving: none
    /// for an always-on Hub, which is the recorder of its car (third
    /// always-on review), so the source is not read beside its own collection.
    pub fn source_current<T>(self, current: Option<T>) -> Option<T> {
        if self == Self::AlwaysOn && current.is_some() {
            tracing::info!(
                "always-on collection: the source database's current position is not read; this Hub records the car"
            );
            return None;
        }
        current
    }

    /// Whether this mode may run on the Mac (`macos`) or elsewhere. The Mac
    /// Hub keeps its window model; always-on collection is for Linux and other
    /// non-macOS builds only.
    pub fn validate_on(self, macos: bool) -> Result<(), ConfigError> {
        if macos && self == Self::AlwaysOn {
            return Err(ConfigError::AlwaysOnNotOnMacos);
        }
        Ok(())
    }
}

impl super::CollectorConfig {
    /// The direct Owner login uses one account list for every sleeping
    /// vehicle. Keep the list request separate from a vehicle data read.
    /// Five seconds between lists hid entire three- and four-second
    /// drives on wake. Two seconds caught both in the same replay (#326).
    pub(super) fn use_recorder_default(&mut self, table: Option<&toml::Table>) {
        if self.mode != CollectionMode::AlwaysOn
            || super::collector_mode(self) != super::CollectorMode::Legacy
        {
            return;
        }
        let Some(table) = table else { return };
        // The stream carries positions but lacks temperature and tyre
        // pressure. A minute between full reads misses short changes even
        // when every stream frame arrives.
        if !table.contains_key("driving_stream_poll_seconds") {
            self.driving_stream_poll_seconds = 15;
        }
        if !table.contains_key("sleeping_poll_seconds") {
            self.sleeping_poll_seconds = 2;
        }
        // Stream power can stay at zero throughout a charge. Either a
        // 60 s idle poll or a 30 s charging poll can miss the next 14 s
        // session, or the stop between two sessions (#328).
        if !table.contains_key("online_poll_seconds") {
            self.online_poll_seconds = 10;
        }
        if !table.contains_key("charging_poll_seconds") {
            self.charging_poll_seconds = 10;
            self.fast_charge_default = true;
        }
    }
}
