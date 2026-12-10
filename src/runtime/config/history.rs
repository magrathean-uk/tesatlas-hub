// SPDX-License-Identifier: AGPL-3.0-only

use serde::Deserialize;

use super::ConfigError;

/// How the history refresh watches the recorder (`[history]`). A change
/// applies when the service restarts.
#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct HistoryConfig {
    /// Seconds between tail probes: one cheap statement on a long-lived
    /// reader session that notices a closed drive or charge at once.
    #[serde(default = "default_history_probe_interval_seconds")]
    pub probe_interval_seconds: u64,
    /// Minutes between integrity sweeps: the full checkpoint comparison that
    /// finds an edit the probe's counters cannot (30 restores the earlier
    /// fixed 30-minute cycle).
    #[serde(default = "default_history_integrity_sweep_minutes")]
    pub integrity_sweep_minutes: u64,
}

pub const MIN_HISTORY_PROBE_INTERVAL_SECONDS: u64 = 5;
pub const MAX_HISTORY_PROBE_INTERVAL_SECONDS: u64 = 60;
pub const MIN_HISTORY_INTEGRITY_SWEEP_MINUTES: u64 = 5;
pub const MAX_HISTORY_INTEGRITY_SWEEP_MINUTES: u64 = 7 * 24 * 60;

const fn default_history_probe_interval_seconds() -> u64 {
    15
}

const fn default_history_integrity_sweep_minutes() -> u64 {
    6 * 60
}

impl Default for HistoryConfig {
    fn default() -> Self {
        Self {
            probe_interval_seconds: default_history_probe_interval_seconds(),
            integrity_sweep_minutes: default_history_integrity_sweep_minutes(),
        }
    }
}

impl HistoryConfig {
    pub fn validate(&self) -> Result<(), ConfigError> {
        if !(MIN_HISTORY_PROBE_INTERVAL_SECONDS..=MAX_HISTORY_PROBE_INTERVAL_SECONDS)
            .contains(&self.probe_interval_seconds)
        {
            return Err(ConfigError::Invalid("history.probe_interval_seconds must be between 5 and 60"));
        }
        if !(MIN_HISTORY_INTEGRITY_SWEEP_MINUTES..=MAX_HISTORY_INTEGRITY_SWEEP_MINUTES)
            .contains(&self.integrity_sweep_minutes)
        {
            return Err(ConfigError::Invalid(
                "history.integrity_sweep_minutes must be between 5 and 10080",
            ));
        }
        Ok(())
    }

    pub fn probe_interval(&self) -> std::time::Duration {
        std::time::Duration::from_secs(self.probe_interval_seconds)
    }

    pub fn integrity_sweep_interval(&self) -> std::time::Duration {
        std::time::Duration::from_secs(self.integrity_sweep_minutes.saturating_mul(60))
    }
}
