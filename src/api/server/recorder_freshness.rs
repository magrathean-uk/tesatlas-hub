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
        vehicle_id: Uuid,
        now_ms: i64,
    ) -> Option<RecorderFreshness> {
        read_recorder_freshness(
            self.store.clone(),
            self.recorder_source?,
            Some(vehicle_id),
            now_ms,
        )
        .await
        .inspect_err(|_| tracing::error!("cannot read recorder freshness"))
        .ok()
    }
}

async fn read_recorder_freshness(
    store: Arc<HubStore>,
    source: RecorderSource,
    vehicle_id: Option<Uuid>,
    now_ms: i64,
) -> Result<RecorderFreshness, String> {
    tokio::task::spawn_blocking(move || RecorderFreshness::read(&store, source, vehicle_id, now_ms))
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string())
}

pub(super) struct WatchConfig {
    source: RecorderSource,
    timing: Option<crate::db::RecorderTiming>,
}

impl From<&HubConfig> for WatchConfig {
    fn from(config: &HubConfig) -> Self {
        Self {
            source: config.into(),
            timing: crate::db::RecorderTiming::for_config(config),
        }
    }
}

#[derive(Default)]
struct VehicleWatch {
    alarm: Option<&'static str>,
    /// The hold and its reason already said while the alert stands.
    told_hold: Option<(String, String)>,
    /// The car was quiet or held since the last warning, so that a new stall is
    /// a new fault.
    quiet: bool,
    pending: Option<(i64, std::time::Instant)>,
    blocked: bool,
    movement: Option<crate::lifecycle::UnaccountedMovement>,
}

impl VehicleWatch {
    fn observe(&mut self, car: &crate::db::RecorderVehicleProgress, now: std::time::Instant) {
        if car.unaccounted_movement != self.movement {
            self.movement = car.unaccounted_movement;
            if let Some(interval) = self.movement {
                tracing::warn!(target: "recorder.freshness",
                    count = interval.count, previous_at_ms = interval.previous_at_ms,
                    observed_at_ms = interval.observed_at_ms,
                    "parked odometer advanced outside recorded drive distance");
            }
        }
        // Only current data ends an alert: a car that is held, quiet or waiting
        // for its first reading has recorded nothing again.
        match car.capture_state {
            reason @ ("stalled" | "clock_skew" | "quarantined") => {
                if self.alarm != Some(reason) || self.quiet {
                    self.alarm = Some(reason);
                    self.quiet = false;
                    tracing::warn!(target: "recorder.freshness", reason,
                        last_observed_at_ms = car.last_observed_at_ms, "recorder needs attention");
                }
            }
            "held" | "asleep" | "offline" | "suspended" => self.quiet = true,
            "current" if self.alarm.is_some() => {
                self.alarm = None;
                self.quiet = false;
                tracing::info!(target: "recorder.freshness", state = car.capture_state,
                    "recorder alert cleared");
            }
            _ => {}
        }
        // Also for a quarantined car, whose state does not show its hold.
        if car.hold == "none" {
            self.told_hold = None;
        } else if self.alarm.is_some() {
            let hold = (car.hold.clone(), car.hold_reason.clone());
            if self.told_hold.as_ref() != Some(&hold) {
                self.told_hold = Some(hold);
                let hold = match car.hold.as_str() {
                    "paused" => "paused", "service" => "service", "removed" => "removed",
                    "disabled" => "disabled", _ => "unknown",
                };
                let reason = match car.hold_reason.as_str() {
                    "paused_persistent_failure" => "paused_persistent_failure",
                    "paused_mobile_access_disabled" => "paused_mobile_access_disabled",
                    "paused_legal_privacy" => "paused_legal_privacy",
                    "paused_access_refused" => "paused_access_refused",
                    "service_entered" => "service_entered", "service_probe" => "service_probe",
                    "vehicle_removed" => "vehicle_removed", "vehicle_disabled" => "vehicle_disabled",
                    _ => "unknown",
                };
                tracing::warn!(target: "recorder.freshness", hold, reason, "the car is on hold; the recorder alert stays");
            }
        }
        self.pending = car
            .oldest_pending_revision
            .map(|revision| match self.pending {
                Some((old, since)) if old == revision => (old, since),
                _ => (revision, now),
            });
        let blocked = self.pending.is_some_and(|(_, since)| {
            now.saturating_duration_since(since) >= Duration::from_secs(60)
        });
        if blocked != self.blocked {
            self.blocked = blocked;
            if blocked {
                tracing::warn!(target: "recorder.freshness",
                    oldest_pending_revision = car.oldest_pending_revision, "live publication is stalled");
            } else {
                tracing::info!(target: "recorder.freshness", "live publication advanced");
            }
        }
    }
}

pub(super) async fn watch_recorder_freshness(store: Arc<HubStore>, config: WatchConfig) {
    let mut monitor = RecorderMonitor::default();
    let mut vehicles = std::collections::HashMap::<Uuid, VehicleWatch>::new();
    let mut unavailable = false;
    let mut lease_missing_since = None;
    let mut lease_alarm = false;
    let mut ticks = tokio::time::interval(Duration::from_secs(30));
    ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        ticks.tick().await;
        let Ok(now) = current_epoch_ms() else {
            continue;
        };
        let Some(timing) = config.timing else {
            match read_recorder_freshness(store.clone(), config.source, None, now).await {
                Ok(freshness) => {
                    if std::mem::take(&mut unavailable) {
                        tracing::info!(target: "recorder.freshness", "recorder freshness available again");
                    }
                    monitor.observe(freshness);
                }
                Err(_) => {
                    if !unavailable {
                        tracing::warn!(target: "recorder.freshness", "cannot read recorder freshness");
                        unavailable = true;
                    }
                }
            }
            continue;
        };
        let db = store.clone();
        let result =
            tokio::task::spawn_blocking(move || db.read_recorder_progress(timing, now, false))
                .await;
        let Ok(Ok(progress)) = result else {
            if !unavailable {
                tracing::warn!(target: "recorder.freshness", "cannot read recorder progress");
                unavailable = true;
            }
            continue;
        };
        if std::mem::take(&mut unavailable) {
            tracing::info!(target: "recorder.freshness", "recorder progress available again");
        }
        vehicles.retain(|id, _| progress.vehicles.iter().any(|v| v.vehicle_id == *id));
        let instant = std::time::Instant::now();
        // The first tick may precede collector start-up. Once running, a
        // service that stops renewing its lease is unhealthy even if all
        // vehicles were asleep at the last observation.
        if progress.lease_current {
            lease_missing_since = None;
        } else {
            lease_missing_since.get_or_insert(instant);
        }
        let expired = lease_missing_since.is_some_and(|since| {
            instant.saturating_duration_since(since) >= Duration::from_secs(30)
        });
        if expired != lease_alarm {
            lease_alarm = expired;
            if expired {
                tracing::warn!(target: "recorder.freshness", heartbeat_at_ms = progress.heartbeat_at_ms,
                    "continuous collector has no current active lease");
            } else {
                tracing::info!(target: "recorder.freshness", "continuous collector lease is current");
            }
        }
        for car in &progress.vehicles {
            vehicles
                .entry(car.vehicle_id)
                .or_default()
                .observe(car, instant);
        }
    }
}

#[derive(Serialize)]
pub(super) struct CurrentResponse {
    #[serde(flatten)]
    pub(super) summary: crate::current_state::CurrentVehicleSummary,
    #[serde(flatten)]
    pub(super) recorder: Option<RecorderFreshness>,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A read that keeps failing is said once, and so is its recovery.
    #[tokio::test(start_paused = true)]
    async fn the_watch_reports_a_freshness_read_that_fails_and_recovers() {
        use tracing_subscriber::{Layer, layer::SubscriberExt};

        #[derive(Clone, Default)]
        struct Levels(Arc<Mutex<Vec<tracing::Level>>>);

        impl<S: tracing::Subscriber> Layer<S> for Levels {
            fn on_event(&self, event: &tracing::Event<'_>, _: tracing_subscriber::layer::Context<'_, S>) {
                if event.metadata().target() == "recorder.freshness" {
                    self.0.lock().unwrap().push(*event.metadata().level());
                }
            }
        }

        let temporary = crate::private_tempdir().expect("temporary store");
        let store = Arc::new(HubStore::initialize(temporary.path()).expect("store"));
        let catalogue = store.database_path().to_path_buf();
        let away = catalogue.with_extension("away");
        fs::rename(&catalogue, &away).expect("take the catalogue away");
        let levels = Levels::default();
        let _logged = tracing::subscriber::set_default(
            tracing_subscriber::registry().with(levels.clone()),
        );
        let watch = watch_recorder_freshness(
            store,
            WatchConfig { source: RecorderSource::Windows, timing: None },
        );
        tokio::pin!(watch);
        assert!(tokio::time::timeout(Duration::from_secs(70), &mut watch).await.is_err());
        assert_eq!(*levels.0.lock().unwrap(), [tracing::Level::WARN]);
        fs::rename(&away, &catalogue).expect("put it back");
        assert!(tokio::time::timeout(Duration::from_secs(70), &mut watch).await.is_err());
        assert_eq!(*levels.0.lock().unwrap(), [tracing::Level::WARN, tracing::Level::INFO]);
    }

    #[test]
    fn continuous_progress_watches_each_vehicle_and_stuck_publication_separately() {
        let now = std::time::Instant::now();
        let mut car = crate::db::RecorderVehicleProgress {
            oldest_pending_revision: Some(3),
            ..progress("current")
        };
        let mut watch = VehicleWatch::default();
        watch.observe(&car, now);
        car.capture_state = "stalled";
        watch.observe(&car, now + Duration::from_secs(59));
        assert_eq!(watch.alarm, Some("stalled"));
        assert!(!watch.blocked);
        car.capture_state = "current";
        watch.observe(&car, now + Duration::from_secs(60));
        assert_eq!(watch.alarm, None);
        assert!(watch.blocked);
        car.oldest_pending_revision = Some(4);
        watch.observe(&car, now + Duration::from_secs(61));
        assert!(!watch.blocked);
        car.unaccounted_movement = Some(crate::lifecycle::UnaccountedMovement {
            count: 1,
            previous_at_ms: 50,
            observed_at_ms: 400,
        });
        car.capture_state = "asleep";
        car.oldest_pending_revision = None;
        watch.observe(&car, now + Duration::from_secs(500));
        assert_eq!(watch.alarm, None);
        assert_eq!(watch.pending, None);
        assert_eq!(watch.movement, car.unaccounted_movement);
        assert!(!watch.blocked);
        for state in ["clock_skew", "quarantined"] {
            car.capture_state = state;
            watch.observe(&car, now + Duration::from_secs(510));
            assert_eq!(watch.alarm, Some(state));
        }
    }

    /// A paused car is not a recovered one: the alert stays, the hold is said
    /// once, and only current data clears the alert.
    #[test]
    fn an_alert_stays_through_a_hold_until_the_car_is_current_again() {
        // Level, message, and the hold, reason and state of one captured line.
        fn words(line: &str) -> String {
            let (head, rest) = line.split_once(" recorder.freshness: ").expect("a watch line");
            let split = [" hold=", " reason=", " state="]
                .iter().filter_map(|field| rest.find(field)).min().unwrap_or(rest.len());
            let (message, fields) = rest.split_at(split);
            let mut words = vec![head.split_whitespace().last().expect("level"), message];
            for name in ["hold=", "reason=", "state="] {
                words.extend(fields.split_whitespace().find_map(|field| field.strip_prefix(name)));
            }
            words.join(" | ").replace('"', "")
        }

        let now = std::time::Instant::now();
        let mut car = progress("stalled");
        let mut watch = VehicleWatch::default();
        let mut see = |hold: &str, reason: &str, state: &'static str| {
            car.hold = hold.to_owned();
            car.hold_reason = reason.to_owned();
            car.capture_state = state;
            crate::test_log_capture::arm();
            watch.observe(&car, now);
            let log = crate::test_log_capture::disarm();
            assert!(!log.contains(&car.vehicle_id.to_string()));
            assert!(!log.contains("vehicle_id="));
            log.lines().map(words).collect::<Vec<_>>()
        };
        let attention = |state: &str| [format!("WARN | recorder needs attention | {state}")];
        let kept = |hold: &str, reason: &str| {
            [format!("WARN | the car is on hold; the recorder alert stays | {hold} | {reason}")]
        };
        let none: [String; 0] = [];

        assert_eq!(see("none", "", "stalled"), attention("stalled"));
        let paused = ("paused", "paused_persistent_failure");
        assert_eq!(see(paused.0, paused.1, "held"), kept(paused.0, paused.1));
        assert_eq!(see(paused.0, paused.1, "held"), none);
        // Released, or quiet, is not yet recording again.
        for state in ["awaiting_data", "asleep", "offline", "suspended"] {
            assert_eq!(see("none", "resumed", state), none, "{state}");
        }
        // After a hold or a quiet time a stall is a new fault, and said once.
        assert_eq!(see("none", "", "stalled"), attention("stalled"));
        for state in ["awaiting_data", "stalled"] {
            assert_eq!(see("none", "", state), none, "{state}");
        }
        for state in ["asleep", "offline", "suspended"] {
            assert_eq!(see("none", "", state), none, "{state}");
            assert_eq!(see("none", "", "stalled"), attention("stalled"), "{state}");
        }
        // A later hold is said again, and so is another reason of the same hold.
        assert_eq!(see("service", "service_entered", "held"), kept("service", "service_entered"));
        assert_eq!(see(paused.0, paused.1, "held"), kept(paused.0, paused.1));
        for expected in [&kept("paused", "paused_access_refused")[..], &none[..]] {
            assert_eq!(see("paused", "paused_access_refused", "held"), expected);
        }
        assert_eq!(see("none", "", "current"), ["INFO | recorder alert cleared | current"]);
        // A quarantine hides the hold in the state, not in the log.
        assert_eq!(see("none", "", "quarantined"), attention("quarantined"));
        assert_eq!(see(paused.0, paused.1, "quarantined"), kept(paused.0, paused.1));
        assert_eq!(see(paused.0, paused.1, "quarantined"), none);
        assert_eq!(see("none", "", "current"), ["INFO | recorder alert cleared | current"]);
        // Unknown stored text cannot put identifiers or tokens in the log.
        assert_eq!(see("none", "", "stalled"), attention("stalled"));
        assert_eq!(see("synthetic-token", "synthetic-account", "held"), kept("unknown", "unknown"));
        assert_eq!(see("none", "", "current"), ["INFO | recorder alert cleared | current"]);
        // A hold without an alert says nothing here.
        assert_eq!(see(paused.0, paused.1, "held"), none);
        assert_eq!(see("none", "resumed", "current"), none);
    }

    fn progress(capture_state: &'static str) -> crate::db::RecorderVehicleProgress {
        crate::db::RecorderVehicleProgress {
            vehicle_id: Uuid::new_v4(),
            phase: "driving".to_owned(),
            hold: "none".to_owned(),
            hold_reason: String::new(),
            capture_state,
            stale_after_ms: 60_000,
            last_observed_at_ms: Some(3),
            last_received_at_ms: Some(5),
            last_contact_ms: Some(5),
            last_durable_write_ms: Some(10),
            open_drive_since_ms: Some(1),
            open_charge_since_ms: None,
            last_completed_drive_ms: None,
            unaccounted_movement: None,
            last_completed_charge_ms: None,
            last_live_publication_ms: None,
            reader_head_sequence: None,
            pending_changes: None,
            oldest_pending_revision: None,
            next_probe_ms: None,
        }
    }
}
