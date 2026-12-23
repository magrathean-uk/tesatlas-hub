// SPDX-License-Identifier: AGPL-3.0-only

use serde::Serialize;
use uuid::Uuid;

use crate::{
    config::{CollectionMode, HubConfig},
    db::{HubStore, StoreError},
};

/// A known observation is stale once it is over two hours old.
pub const RECORDER_STALE_AFTER_MS: i64 = 2 * 60 * 60 * 1_000;

/// How far a recorder's clock may run ahead of the Hub's. A later observation
/// says nothing about when the recorder last wrote.
pub(crate) const RECORDER_CLOCK_SKEW_MS: i64 = 2 * 60 * 1_000;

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
        let (recorder, last) = store.recorder_observation(
            source,
            vehicle_id,
            now_ms.saturating_add(RECORDER_CLOCK_SKEW_MS),
        )?;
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{IMPORT_SOURCE_KIND, SourceDescriptor, VehicleDescriptor};

    const NOW_MS: i64 = 1_800_000_000_000;

    /// One source row dated ahead must not keep a stopped recorder fresh, and
    /// a value an earlier Hub kept gives way to the next true one.
    #[test]
    fn an_observation_from_the_future_does_not_hide_a_stopped_recorder() {
        let temporary = crate::private_tempdir().expect("temporary store");
        let store = HubStore::initialize(temporary.path()).expect("store");
        let source = store
            .register_source(&SourceDescriptor::new(IMPORT_SOURCE_KIND, "recorder"), NOW_MS)
            .expect("source");
        let vehicle = store
            .register_vehicle(&VehicleDescriptor::new(source.source_id, "1"), NOW_MS)
            .expect("vehicle")
            .vehicle_id;
        let read = |now_ms| {
            let reading = RecorderFreshness::read(&store, RecorderSource::Windows, None, now_ms)
                .expect("freshness");
            (reading.recorder_last_wrote_ms, reading.recorder_stale, reading.recorder_status_reason)
        };
        let latest = NOW_MS + RECORDER_CLOCK_SKEW_MS;
        let ahead = NOW_MS + 30 * 24 * 3_600_000;

        store
            .record_source_recorder_observation_until(vehicle, "recorder", ahead, latest)
            .expect("refused quietly");
        assert_eq!(read(ahead).0, None, "a time ahead of the clock is not kept");

        store
            .record_source_recorder_observation(vehicle, "recorder", ahead)
            .expect("kept by an earlier Hub");
        assert_eq!(read(NOW_MS), (None, false, Some("recorder_observation_unavailable")));

        store
            .record_source_recorder_observation_until(vehicle, "recorder", latest, latest)
            .expect("a small skew is allowed");
        assert_eq!(read(NOW_MS), (Some(latest), false, None));
        let stopped = latest + RECORDER_STALE_AFTER_MS + 1;
        assert_eq!(read(stopped), (Some(latest), true, Some("no_new_data")));

        store
            .record_source_recorder_observation_until(vehicle, "recorder", NOW_MS, latest)
            .expect("an earlier true time");
        assert_eq!(read(NOW_MS).0, Some(latest), "a true time never goes back");
    }
}
