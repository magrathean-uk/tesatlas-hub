// SPDX-License-Identifier: AGPL-3.0-only

use serde::Serialize;
use uuid::Uuid;

use crate::{
    config::{CollectionMode, HubConfig},
    db::{HubStore, StoreError},
};

/// A known observation is stale once it is over two hours old.
pub const RECORDER_STALE_AFTER_MS: i64 = 2 * 60 * 60 * 1_000;

#[derive(Clone, Copy)]
pub(crate) enum RecorderSource {
    HistoryOnly,
    Windows,
    HubCollector,
}

impl From<&HubConfig> for RecorderSource {
    fn from(config: &HubConfig) -> Self {
        if config.is_history_only() {
            Self::HistoryOnly
        } else {
            match config.collector.mode {
                CollectionMode::Windows => Self::Windows,
                CollectionMode::AlwaysOn => Self::HubCollector,
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecorderFreshness {
    recorder_last_wrote_ms: Option<i64>,
    recorder_stale: bool,
    recorder_status_reason: Option<&'static str>,
}

impl RecorderFreshness {
    pub fn for_config(store: &HubStore, config: &HubConfig, now_ms: i64) -> Result<Self, StoreError> {
        Self::read(store, config.into(), None, now_ms)
    }

    pub(crate) fn read(
        store: &HubStore,
        source: RecorderSource,
        vehicle_id: Option<Uuid>,
        now_ms: i64,
    ) -> Result<Self, StoreError> {
        let (recorder, last) = store.recorder_observation(source, vehicle_id)?;
        let stale = last.is_some_and(|at| now_ms.saturating_sub(at) > RECORDER_STALE_AFTER_MS);
        let reason = if stale {
            Some(match recorder {
                RecorderSource::HubCollector => "recorder_stale",
                RecorderSource::HistoryOnly | RecorderSource::Windows => "no_new_data",
            })
        } else if last.is_none() {
            Some("recorder_observation_unavailable")
        } else {
            None
        };
        Ok(Self {
            recorder_last_wrote_ms: last,
            recorder_stale: stale,
            recorder_status_reason: reason,
        })
    }
}

#[derive(Default)]
pub(crate) struct RecorderMonitor {
    stale: bool,
}

impl RecorderMonitor {
    pub(crate) fn observe(&mut self, freshness: RecorderFreshness) {
        let Some(at) = freshness.recorder_last_wrote_ms else {
            return;
        };
        if freshness.recorder_stale == self.stale {
            return;
        }
        self.stale = freshness.recorder_stale;
        if freshness.recorder_status_reason == Some("no_new_data") {
            tracing::info!(target: "recorder.freshness", recorder_last_wrote_ms = at, "no new data from external recorder");
        } else if self.stale {
            tracing::warn!(target: "recorder.freshness", recorder_last_wrote_ms = at, "recorder is stale");
        } else {
            tracing::info!(target: "recorder.freshness", recorder_last_wrote_ms = at, "recorder data is fresh again");
        }
    }
}
