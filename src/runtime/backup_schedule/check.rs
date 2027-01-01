// SPDX-License-Identifier: AGPL-3.0-only

//! Whether the scheduled backups still succeed, for `recording-check`, from
//! the schedule's state file and the configuration. It writes nothing.

use serde::Serialize;

use super::{MS_PER_HOUR, state, state::ScheduleState};
use crate::config::HubConfig;

/// How far ahead of the clock a recorded time may be before it says nothing.
const CLOCK_SKEW_ALLOWANCE_MS: i64 = 60_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BackupHealth {
    /// The last backup succeeded in time.
    Ok,
    /// The first backup is still to come, within the allowance.
    Waiting,
    /// A scheduled backup has failed since the last good one.
    Failed,
    /// No failure is recorded, but no backup succeeded in time.
    Overdue,
    /// The record is missing or unreadable, its time is ahead of the clock, or
    /// the service has not been restarted since the schedule was turned on.
    Unknown,
}

/// How much later than due a backup may succeed: a quarter of the interval, at
/// least 1 hour and at most 6.
fn allowance_ms(interval_ms: i64) -> i64 {
    (interval_ms / 4).clamp(MS_PER_HOUR, 6 * MS_PER_HOUR)
}

/// The whole decision; `None` is a record that could not be read.
pub fn judge(state: Option<&ScheduleState>, interval_ms: i64, now_ms: i64) -> BackupHealth {
    let Some(state) = state else {
        return BackupHealth::Unknown;
    };
    // Whatever it holds is from before: the running service schedules nothing.
    if state.schedule_off {
        return BackupHealth::Unknown;
    }
    if state.consecutive_scheduled_failures > 0 {
        return BackupHealth::Failed;
    }
    // A first backup is due minutes after the start, not one interval later.
    let (base_ms, due_after_ms, in_time) = match (state.last_success_ms, state.waiting_since_ms) {
        (Some(success_ms), _) => (success_ms, interval_ms, BackupHealth::Ok),
        (None, Some(waiting_ms)) => (waiting_ms, 0, BackupHealth::Waiting),
        (None, None) => return BackupHealth::Unknown,
    };
    if base_ms.saturating_sub(now_ms) > CLOCK_SKEW_ALLOWANCE_MS {
        BackupHealth::Unknown
    } else if now_ms.saturating_sub(base_ms) > due_after_ms.saturating_add(allowance_ms(interval_ms)) {
        BackupHealth::Overdue
    } else {
        in_time
    }
}

/// [`judge`] for the state file the service of this configuration writes;
/// `None` when it schedules no backups.
pub fn of_config(config: &HubConfig, now_ms: i64) -> Option<BackupHealth> {
    config.backup.enabled.then(|| {
        let state = state::read(&config.data_dir.join(state::STATE_FILE)).ok();
        let interval_ms = i64::from(config.backup.interval_hours).saturating_mul(MS_PER_HOUR);
        judge(state.as_ref(), interval_ms, now_ms)
    })
}
