// SPDX-License-Identifier: AGPL-3.0-only

//! Operating-system service and process integration.

pub(crate) mod build_stop;
pub(crate) mod file_attempts;
#[cfg(unix)]
pub mod hub_user_process;
#[cfg(target_os = "linux")]
pub mod linux_systemd;
#[cfg(target_os = "macos")]
pub mod macos_launch_agent;
pub mod name_migration;
#[cfg(unix)]
pub(crate) mod private_directory;
pub mod service_coordination;
#[cfg(unix)]
pub mod installed_service;
#[cfg(unix)]
pub mod start_preflight;
#[cfg(unix)]
pub(crate) mod user_lifetime_lock;
