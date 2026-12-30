// SPDX-License-Identifier: AGPL-3.0-only

//! `setup-fleet figures` (M09-T21, DEC-225): the Fleet figures in effect, as the
//! service states them, for the owner to read before consenting.
//!
//! The configuration is read through the service's own loader, so every valid
//! spelling of a setting gives the figure the running service uses, and the
//! figures come from the policy the collector's scheduler and the monthly cap
//! are built from (`CollectorConfig::cadence` then `fleet_policy`). Nothing is
//! opened, sent or written; the data folder need not exist.
//!
//! The binary answers this verb through [`answer_fleet_figures`] before the
//! development journal is initialised, a command event is recorded or logging
//! is set up (M09-T21 repair, R2), so its two streams carry exactly the
//! contract's lines: on success one JSON line on standard output and nothing on
//! standard error; on a refusal only the bare `<code>: <text>` line on standard
//! error, which is the form the contract (interface section 12)
//! uses.

use std::io::Write;
use std::path::Path;

use serde::Serialize;

use crate::runtime::config::{
    CadenceViolation, CollectorMode, ConfigError, FleetPolicy, HubConfig, collector_mode,
};
use crate::runtime::operator::admission::OperatorRefusal;

/// The answer of `setup-fleet figures`; the field order is the contract's.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FleetFigures {
    pub provider: &'static str,
    pub collection_interval_seconds: u64,
    pub polling_seconds: FleetPollingSeconds,
    pub requests_per_dollar: FleetPollingPrices,
    pub monthly_cap_cents: u32,
}

/// The read interval of every Fleet polling class, in seconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FleetPollingSeconds {
    pub driving: u64,
    pub charging: u64,
    pub updating: u64,
    pub online: u64,
    pub state_check: u64,
    pub inventory: u64,
}

/// The prices of the two request kinds polling sends, in requests per US
/// dollar; `state: None` means Tesla does not bill a vehicle list.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct FleetPollingPrices {
    pub data: u32,
    pub state: Option<u32>,
}

impl FleetFigures {
    fn from_policy(collection_interval_seconds: u64, policy: &FleetPolicy) -> Self {
        let intervals = &policy.intervals;
        Self {
            provider: "fleet",
            collection_interval_seconds,
            polling_seconds: FleetPollingSeconds {
                driving: intervals.driving.as_secs(),
                charging: intervals.charging.as_secs(),
                updating: intervals.updating.as_secs(),
                online: intervals.online.as_secs(),
                state_check: intervals.state_check.as_secs(),
                inventory: intervals.inventory.as_secs(),
            },
            requests_per_dollar: FleetPollingPrices {
                data: policy.pricing.data,
                state: policy.pricing.state,
            },
            monthly_cap_cents: policy.monthly_cap_cents,
        }
    }
}

pub const CONFIG_UNREADABLE: &str = "config_unreadable";
pub const CONFIG_INVALID: &str = "config_invalid";
pub const FLEET_PROVIDER_NOT_SELECTED: &str = "fleet_provider_not_selected";
/// A `setup-fleet` verb whose configuration the rename hand-over could not
/// prepare (DEC-160): an I/O failure while pointing it at the renamed folder.
pub const CONFIG_RENAME_FAILED: &str = "config_rename_failed";

/// The refusal of a `setup-fleet` verb when the rename hand-over of its
/// configuration failed; the configuration was left unchanged.
pub fn config_rename_refusal() -> OperatorRefusal {
    OperatorRefusal::new(
        CONFIG_RENAME_FAILED,
        "the configuration could not be prepared for the Hub's current folder name; it was left unchanged",
    )
}

/// Reads the configuration at `config_path` with the service's loader and
/// states its Fleet figures. The loader's diagnostics (a deprecated spelling's
/// warning) are collected and dropped: a program reads this answer, and an
/// accepted spelling is the same setting (R3).
pub fn load_fleet_figures(config_path: &Path) -> Result<FleetFigures, OperatorRefusal> {
    fleet_figures(&load_fleet_config(config_path)?)
}

/// The configuration at `config_path` as every `setup-fleet` verb reads it
/// (M09-T24): the service's loader, its diagnostics collected and dropped (a
/// program reads the verb's streams), and a configuration that cannot be read
/// or is invalid refused as `config_unreadable` or `config_invalid`.
pub fn load_fleet_config(config_path: &Path) -> Result<HubConfig, OperatorRefusal> {
    let mut diagnostics = Vec::new();
    let config = HubConfig::load_collecting_diagnostics(config_path, &mut diagnostics)
        .map_err(|error| config_refusal(&error))?;
    drop(diagnostics);
    Ok(config)
}

/// The whole command: the figures as one JSON line on `stdout` and exit 0, or
/// the refusal as one bare `<code>: <text>` line on `stderr` and exit 1.
/// Nothing else is written to either stream.
pub fn answer_fleet_figures(
    config_path: &Path,
    stdout: &mut impl Write,
    stderr: &mut impl Write,
) -> u8 {
    match load_fleet_figures(config_path) {
        Ok(figures) => {
            // Strings and integers only: serialising cannot fail.
            let line = serde_json::to_string(&figures).expect("the figures serialise");
            if writeln!(stdout, "{line}").and_then(|()| stdout.flush()).is_ok() {
                0
            } else {
                1
            }
        }
        Err(refusal) => {
            let _ = writeln!(stderr, "{refusal}");
            let _ = stderr.flush();
            1
        }
    }
}

/// The Fleet figures of a loaded configuration.
pub fn fleet_figures(config: &HubConfig) -> Result<FleetFigures, OperatorRefusal> {
    if collector_mode(&config.collector) != CollectorMode::FleetPolling {
        return Err(OperatorRefusal::new(
            FLEET_PROVIDER_NOT_SELECTED,
            "the configuration does not select the Fleet provider",
        ));
    }
    let cadence = config.collector.cadence().map_err(|_| {
        OperatorRefusal::new(
            CadenceViolation::CODE,
            "a polling setting of the configuration is invalid; the service does not collect with it",
        )
    })?;
    Ok(FleetFigures::from_policy(
        config.collector.interval_seconds,
        &cadence.fleet_policy(),
    ))
}

fn config_refusal(error: &ConfigError) -> OperatorRefusal {
    match error {
        ConfigError::Read
        | ConfigError::TooLarge
        | ConfigError::UnsafeFile
        | ConfigError::FileIdentityChanged => OperatorRefusal::new(
            CONFIG_UNREADABLE,
            "the configuration file cannot be read safely",
        ),
        _ => OperatorRefusal::new(
            CONFIG_INVALID,
            "the configuration is not a valid Hub configuration",
        ),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt as _;
    use std::path::PathBuf;
    use std::time::Duration;

    use super::*;
    use crate::runtime::config::FLEET_PRICING;

    struct Folder {
        dir: tempfile::TempDir,
    }

    impl Folder {
        fn new() -> Self {
            Self {
                dir: tempfile::tempdir().expect("temporary folder"),
            }
        }

        /// The data folder the configurations name; it is never created.
        fn data(&self) -> PathBuf {
            self.dir.path().join("absent-data")
        }

        /// A configuration file of `collector` under a valid head.
        fn config(&self, name: &str, collector: &str) -> PathBuf {
            let path = self.dir.path().join(name);
            let text = format!(
                "data_dir = {:?}\nbind = '127.0.0.1:8080'\n{collector}",
                self.data().to_str().expect("path")
            );
            fs::write(&path, text).expect("configuration");
            fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).expect("mode");
            path
        }

        fn figures(&self, name: &str, collector: &str) -> Result<FleetFigures, OperatorRefusal> {
            load_fleet_figures(&self.config(name, collector))
        }
    }

    const FLEET: &str = "[collector]\nprovider = 'fleet'\ninterval_seconds = 0\n";

    const PLAIN: &str = "[collector]\nprovider = 'fleet'\ninterval_seconds = 300\n\
         [collector.fleet_polling]\nmonthly_cap_cents = 2000\ndriving_poll_seconds = 60\n";

    fn code(result: Result<FleetFigures, OperatorRefusal>) -> String {
        result.expect_err("refused").code
    }

    #[test]
    fn fleet_figures_refuse_a_configuration_that_is_not_fleet() {
        let folder = Folder::new();
        for (index, collector) in ["", "[collector]\nprovider = 'legacy'\n"].iter().enumerate() {
            assert_eq!(
                code(folder.figures(&format!("legacy-{index}.toml"), collector)),
                FLEET_PROVIDER_NOT_SELECTED
            );
        }
    }

    #[test]
    fn fleet_figures_refuse_an_unreadable_or_invalid_configuration() {
        let folder = Folder::new();
        assert_eq!(
            code(load_fleet_figures(&folder.dir.path().join("missing.toml"))),
            CONFIG_UNREADABLE
        );
        let shared = folder.config("shared.toml", FLEET);
        fs::set_permissions(&shared, fs::Permissions::from_mode(0o666)).expect("mode");
        assert_eq!(code(load_fleet_figures(&shared)), CONFIG_UNREADABLE);
        assert_eq!(code(load_fleet_figures(folder.dir.path())), CONFIG_UNREADABLE);
        assert_eq!(
            code(folder.figures("broken.toml", "[collector\nprovider = 'fleet'\n")),
            CONFIG_INVALID
        );
        assert_eq!(
            code(folder.figures(
                "unknown.toml",
                "[collector]\nprovider = 'fleet'\n[collector.fleet_polling]\nmonthly_cap = 5\n"
            )),
            CONFIG_INVALID
        );
        assert_eq!(
            code(folder.figures(
                "zero.toml",
                "[collector]\nprovider = 'fleet'\n[collector.fleet_polling]\ndriving_poll_seconds = 0\n"
            )),
            CadenceViolation::CODE
        );
    }

    #[test]
    fn fleet_figures_need_no_data_folder() {
        let folder = Folder::new();
        assert!(folder.figures("hub.toml", PLAIN).is_ok());
        assert!(!folder.data().exists(), "nothing was created");
    }

    /// Every figure is the value the collector's scheduler and the monthly cap
    /// are built from: `cadence().fleet_policy()` (scheduler `new_for_mode`,
    /// `RequestLedger::standalone`), whose pricing the request counter prices
    /// data and state requests with, and `interval_seconds`, the supervised
    /// loop's interval.
    #[test]
    fn fleet_figures_equal_the_collector_and_cap_policy() {
        let folder = Folder::new();
        let collectors = [
            FLEET,
            PLAIN,
            "[collector]\nprovider = 'fleet'\ninterval_seconds = 45\n[collector.fleet_polling]\n\
             driving_poll_seconds = 7\ncharging_poll_seconds = 8\nupdating_poll_seconds = 9\n\
             online_poll_seconds = 10\nstate_poll_seconds = 11\ninventory_poll_seconds = 12\n\
             monthly_cap_cents = 0\n",
        ];
        for (index, collector) in collectors.iter().enumerate() {
            let path = folder.config(&format!("policy-{index}.toml"), collector);
            let config = HubConfig::load(&path).expect("configuration");
            let policy = config.collector.cadence().expect("cadence").fleet_policy();
            let figures = load_fleet_figures(&path).expect("figures");
            let seconds = |value: u64| Duration::from_secs(value);
            let polling = figures.polling_seconds;
            assert_eq!(seconds(polling.driving), policy.intervals.driving);
            assert_eq!(seconds(polling.charging), policy.intervals.charging);
            assert_eq!(seconds(polling.updating), policy.intervals.updating);
            assert_eq!(seconds(polling.online), policy.intervals.online);
            assert_eq!(seconds(polling.state_check), policy.intervals.state_check);
            assert_eq!(seconds(polling.inventory), policy.intervals.inventory);
            assert_eq!(figures.monthly_cap_cents, policy.monthly_cap_cents);
            assert_eq!(figures.requests_per_dollar.data, policy.pricing.data);
            assert_eq!(figures.requests_per_dollar.state, policy.pricing.state);
            assert_eq!(policy.pricing, FLEET_PRICING);
            assert_eq!(
                Duration::from_secs(figures.collection_interval_seconds),
                config.collector.supervised_interval().unwrap_or(Duration::ZERO)
            );
        }
    }
}
