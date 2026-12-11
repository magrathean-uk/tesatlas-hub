// SPDX-License-Identifier: AGPL-3.0-only

use super::*;
use crate::runtime::recorder_freshness::{RecorderFreshness, RecorderMonitor};

impl AppState {
    pub(super) fn with_recorder_source(mut self, config: &HubConfig) -> Self {
        self.recorder_source = Some(config.into());
        self
    }

    pub(super) async fn recorder_freshness(
        &self,
        vehicle_id: Option<Uuid>,
        now_ms: i64,
    ) -> Option<RecorderFreshness> {
        read_recorder_freshness(self.store.clone(), self.recorder_source?, vehicle_id, now_ms).await
    }
}

async fn read_recorder_freshness(
    store: Arc<HubStore>,
    source: RecorderSource,
    vehicle_id: Option<Uuid>,
    now_ms: i64,
) -> Option<RecorderFreshness> {
    tokio::task::spawn_blocking(move || RecorderFreshness::read(&store, source, vehicle_id, now_ms))
        .await
        .ok()?
        .ok()
}

pub(super) async fn watch_recorder_freshness(store: Arc<HubStore>, source: RecorderSource) {
    let mut monitor = RecorderMonitor::default();
    let mut ticks = tokio::time::interval(Duration::from_secs(30));
    ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        ticks.tick().await;
        if let Ok(now) = current_epoch_ms()
            && let Some(freshness) = read_recorder_freshness(store.clone(), source, None, now).await
        {
            monitor.observe(freshness);
        }
    }
}

#[derive(Serialize)]
pub(super) struct Ready<'a> {
    pub(super) status: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) reason: Option<&'a str>,
    #[serde(flatten)]
    pub(super) recorder: Option<RecorderFreshness>,
}

#[derive(Serialize)]
pub(super) struct CurrentResponse {
    #[serde(flatten)]
    pub(super) summary: crate::current_state::CurrentVehicleSummary,
    #[serde(flatten)]
    pub(super) recorder: Option<RecorderFreshness>,
}
