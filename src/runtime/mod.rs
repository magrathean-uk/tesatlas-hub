// SPDX-License-Identifier: AGPL-3.0-only

//! Configuration, diagnostics, and lifecycle projection.

pub mod backup_schedule;
pub mod broken_drive_repair;
pub mod config;
pub mod diagnostics;
pub mod fleet_figures;
#[cfg(unix)]
pub mod history_rebuild;
#[cfg(unix)]
pub mod history_refresh;
pub mod import_room;
#[cfg(unix)]
pub mod live_overlay;
pub mod lifecycle;
pub mod operator;
#[cfg(unix)]
pub mod recording_check;
pub mod recorder_freshness;
pub mod shutdown;
pub mod telemetry;

pub mod development_event_log;

pub mod legacy_names;

#[cfg(test)]
pub(crate) mod name_test_support;
