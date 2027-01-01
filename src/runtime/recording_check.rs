// SPDX-License-Identifier: AGPL-3.0-only

//! `recording-check`: one answer to "is the Hub still recording?".
//!
//! [`evaluate`] is the whole decision and reads neither a clock nor a database.
//! [`read`] gathers its facts from the store, without writing or using the
//! network. The output holds fixed words and one age, never anything that
//! identifies a car, a place or this machine. Recording, delivery to a paired
//! device and the scheduled backups are answered in separate fields.

use std::{
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

use serde::Serialize;

use crate::{
    config::{CollectionMode, CollectorProvider, HubConfig, collector_mode},
    db::{CarDelivery, DISCOVERY_PRESENCE_REFRESH_MS, HubStore, ReadinessContext, RecorderTiming, StoreError},
    runtime::backup_schedule::check::{self as backup_check, BackupHealth},
};

/// The free space the runbook names for the data volume. This much or less fails.
pub const LOW_FREE_SPACE_BYTES: u64 = 128 * 1024 * 1024;

/// How far ahead of the clock a stored contact may be before it counts as skew.
/// The same allowance as the recorder's capture state.
const CLOCK_SKEW_ALLOWANCE_MS: i64 = 60_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    Ok,
    Failed,
    /// The check could not be made.
    Unknown,
}

/// Whether the recorded sessions can be fetched. Never part of `recording`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Delivery {
    Ok,
    /// A car cannot be fetched now, not yet for longer than the retries take.
    Waiting,
    Stalled,
    NoPairedDevice,
    /// The check did not look.
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub recording: Verdict,
    pub reasons: Vec<&'static str>,
    /// `null` unless every judged car has a contact time that is not ahead of
    /// the clock.
    pub oldest_contact_age_seconds: Option<i64>,
    pub delivery: Delivery,
    pub delivery_reasons: Vec<&'static str>,
    /// Absent when no backups are scheduled. It never changes `recording` or
    /// `delivery`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub backup: Option<BackupHealth>,
    /// `ends_soon`, `ended` or `not_yet_valid` for the certificate phones pin.
    /// It never changes `recording`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub certificate_warning: Option<&'static str>,
}

impl Report {
    /// 0 only when recording is fine, delivery is known not to have stalled
    /// and scheduled backups, if any, are `ok` or `waiting`.
    pub fn exit_status(&self) -> u8 {
        u8::from(
            self.recording != Verdict::Ok
                || matches!(self.delivery, Delivery::Stalled | Delivery::Unknown)
                || matches!(
                    self.backup,
                    Some(BackupHealth::Failed | BackupHealth::Overdue | BackupHealth::Unknown)
                ),
        )
    }

    pub fn unknown(reason: &'static str) -> Self {
        Self {
            recording: Verdict::Unknown,
            reasons: vec![reason],
            oldest_contact_age_seconds: None,
            delivery: Delivery::Unknown,
            delivery_reasons: Vec::new(),
            backup: None,
            certificate_warning: None,
        }
    }
}

/// One recorded car, as the decision sees it.
#[derive(Clone, Copy, Debug)]
pub struct CarFacts<'a> {
    pub hold: &'a str,
    pub capture_state: &'a str,
    pub last_contact_ms: Option<i64>,
}

#[derive(Clone, Debug)]
pub struct Facts<'a> {
    pub mode: CollectionMode,
    pub interval_seconds: u64,
    pub fleet_telemetry: bool,
    /// The collector's service failure, in `/readyz`'s words.
    pub service_failure: Option<&'static str>,
    /// The one collection attention, in `status`'s words.
    pub attention: Option<&'static str>,
    /// The configured provider has no stored login, and nothing else is wrong
    /// with its credential slot.
    pub stored_login_missing: bool,
    pub cars: &'a [CarFacts<'a>],
    /// One entry for each car that is judged.
    pub deliveries: &'a [CarDelivery],
    pub paired: bool,
    pub available_bytes: Option<u64>,
    pub now_ms: i64,
    pub contact_limit_ms: i64,
}

/// An unchanged car is stored again once per refresh period, and only when the
/// account is next listed. Two periods allow one of them to be missed.
pub fn contact_limit_ms(inventory: std::time::Duration) -> i64 {
    DISCOVERY_PRESENCE_REFRESH_MS
        .saturating_mul(2)
        .saturating_add(i64::try_from(inventory.as_millis()).unwrap_or(i64::MAX))
}

/// The reasons a configuration alone gives for not recording continuously.
pub fn configuration_reasons(
    mode: CollectionMode,
    interval_seconds: u64,
    fleet_telemetry: bool,
) -> Vec<&'static str> {
    let mut reasons = Vec::new();
    if mode != CollectionMode::AlwaysOn {
        reasons.push("not_always_on");
    }
    if interval_seconds == 0 {
        reasons.push("collection_disabled");
    }
    if fleet_telemetry {
        reasons.push("fleet_telemetry_configured");
    }
    reasons
}

/// The whole decision. A configuration that does not record is answered by
/// itself. Otherwise every car is judged alone, so that a fresh car never hides
/// a stopped one. Cars the owner disabled are not judged. A car in service is
/// judged on its contact, which the account list keeps renewing, and never on
/// its capture.
pub fn evaluate(facts: &Facts<'_>) -> Report {
    let configuration = configuration_reasons(
        facts.mode,
        facts.interval_seconds,
        facts.fleet_telemetry,
    );
    if !configuration.is_empty() {
        return failed(configuration);
    }
    let mut reasons = Vec::new();
    let mut add = |reason| {
        if !reasons.contains(&reason) {
            reasons.push(reason);
        }
    };
    match facts.service_failure {
        // Without a login no collector starts, so that is the cause to name.
        Some("collector_absent" | "collector_stale") if facts.stored_login_missing => {
            add("no_stored_login");
        }
        Some(reason) => add(reason),
        None => {}
    }
    if let Some(reason) = facts.attention {
        add(reason);
    }
    if facts.cars.iter().all(|car| car.hold == "disabled") {
        add("no_car_recorded");
    }
    let mut oldest = None;
    let mut age_unknown = false;
    for car in facts
        .cars
        .iter()
        .filter(|car| car.hold != "disabled")
    {
        let held = match car.hold {
            "removed" => Some("car_removed"),
            "paused" => Some("car_paused"),
            _ => None,
        };
        if let Some(reason) = held {
            add(reason);
        }
        let capture_state = if car.hold == "service" { "held" } else { car.capture_state };
        match capture_state {
            "stalled" => add("capture_stalled"),
            "clock_skew" => add("clock_skew"),
            "quarantined" => add("capture_quarantined"),
            _ => {}
        }
        let age = car
            .last_contact_ms
            .map(|at| facts.now_ms.saturating_sub(at));
        match age {
            None => {
                age_unknown = true;
                if held.is_none() {
                    add("contact_missing");
                }
            }
            Some(age) if age < -CLOCK_SKEW_ALLOWANCE_MS => {
                age_unknown = true;
                add("clock_skew");
            }
            Some(age) => {
                oldest = oldest.max(Some(age.max(0)));
                if held.is_none() && age > facts.contact_limit_ms {
                    add("contact_stale");
                }
            }
        }
    }
    match facts.available_bytes {
        None => add("free_space_unknown"),
        Some(bytes) if bytes <= LOW_FREE_SPACE_BYTES => add("low_free_space"),
        Some(_) => {}
    }
    let (delivery, delivery_reasons) = delivery(facts);
    Report {
        delivery,
        delivery_reasons,
        oldest_contact_age_seconds: oldest.filter(|_| !age_unknown).map(|age| age / 1_000),
        ..failed(reasons)
    }
}

/// The delivery half of the answer, judged apart from recording. A Hub without
/// a paired device has nobody to deliver to.
fn delivery(facts: &Facts<'_>) -> (Delivery, Vec<&'static str>) {
    if !facts.paired {
        return (Delivery::NoPairedDevice, Vec::new());
    }
    if facts.deliveries.iter().any(|car| car.stalled(facts.now_ms)) {
        return (Delivery::Stalled, vec!["delivery_stalled"]);
    }
    if facts.deliveries.iter().any(|car| !car.fetchable) {
        return (Delivery::Waiting, Vec::new());
    }
    (Delivery::Ok, Vec::new())
}

/// `Failed` with these reasons, or `Ok` when there are none.
fn failed(reasons: Vec<&'static str>) -> Report {
    Report {
        recording: if reasons.is_empty() {
            Verdict::Ok
        } else {
            Verdict::Failed
        },
        reasons,
        oldest_contact_age_seconds: None,
        delivery: Delivery::Unknown,
        delivery_reasons: Vec::new(),
        backup: None,
        certificate_warning: None,
    }
}

/// The check of one configuration file. It never fails: what cannot be read is
/// an [`Verdict::Unknown`] report, without the error text, which may hold paths.
pub fn check(config_path: &Path) -> Report {
    let Ok(config) = HubConfig::load(config_path) else {
        return Report::unknown("config_unreadable");
    };
    check_config(&config)
}

/// [`check`] of a configuration that is already loaded.
pub fn check_config(config: &HubConfig) -> Report {
    let mut report = check_loaded(config);
    let now_ms = now_ms();
    // Both are answered whether or not the store can be read.
    report.backup = match now_ms {
        Some(now_ms) => backup_check::of_config(config, now_ms),
        None => config.backup.enabled.then_some(BackupHealth::Unknown),
    };
    report.certificate_warning =
        now_ms.and_then(|now_ms| crate::diagnostics::certificate_word(config, now_ms));
    report
}

fn now_ms() -> Option<i64> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|elapsed| i64::try_from(elapsed.as_millis()).ok())
}

fn check_loaded(config: &HubConfig) -> Report {
    let configuration = configuration_reasons(
        config.collector.mode,
        config.collector.interval_seconds,
        config.collector.fleet_telemetry.is_some(),
    );
    if !configuration.is_empty() {
        return failed(configuration);
    }
    let Some(now_ms) = now_ms() else {
        return Report::unknown("read_failed");
    };
    let Ok(store) = HubStore::open_read_only(&config.data_dir) else {
        return Report::unknown("store_unreadable");
    };
    read(&store, config, now_ms).unwrap_or_else(|_| Report::unknown("read_failed"))
}

/// Gathers the facts of one open store and decides.
pub fn read(store: &HubStore, config: &HubConfig, now_ms: i64) -> Result<Report, StoreError> {
    let collector = &config.collector;
    let configuration = configuration_reasons(
        collector.mode,
        collector.interval_seconds,
        collector.fleet_telemetry.is_some(),
    );
    if !configuration.is_empty() {
        return Ok(failed(configuration));
    }
    // With the reasons above ruled out, only a broken cadence leaves no timing.
    let (Ok(cadence), Some(timing)) = (collector.cadence(), RecorderTiming::for_config(config))
    else {
        return Ok(failed(vec!["collector_cadence_invalid"]));
    };
    // The longest wait between two account lists under this configuration.
    let inventory = if timing.owner_wire {
        cadence
            .inventory
            .max(cadence.sleeping)
            .max(cadence.suspended)
    } else {
        let intervals = cadence.fleet_policy().intervals;
        intervals.inventory.max(intervals.state_check)
    };
    // The same readiness reads as `status`.
    let view = store.collector_readiness_view(&ReadinessContext::configured(
        true,
        now_ms,
        collector_mode(collector),
        None,
    ));
    let credentials = crate::auth::credential_sign_in::credential_status(
        store,
        &config.data_dir,
        now_ms,
    )?;
    let credential_error = crate::auth::credential_sign_in::credential_store_unhealthy(
        &credentials,
        collector.provider == CollectorProvider::Legacy,
        collector.provider == CollectorProvider::Fleet,
    );
    let slot = match collector.provider {
        CollectorProvider::Legacy => &credentials.legacy_credentials,
        CollectorProvider::Fleet => &credentials.fleet_credentials,
    };
    // A slot that is blocked, pending or unreadable may still hold a login.
    let stored_login_missing = !slot.present && slot.store_state == "ok";
    let progress = store.read_recorder_progress(timing, now_ms, false)?;
    let cars: Vec<CarFacts<'_>> = progress
        .vehicles
        .iter()
        .map(|car| CarFacts {
            hold: &car.hold,
            capture_state: car.capture_state,
            last_contact_ms: car.last_contact_ms,
        })
        .collect();
    // A failed delivery read says nothing about recording. Without a paired
    // device there is nothing to read; one car's fault does not hide another.
    let mut deliveries = Vec::new();
    let mut unreadable = false;
    let paired = store.has_paired_device(now_ms).unwrap_or_else(|_| {
        unreadable = true;
        false
    });
    if paired {
        // The cars `status` lists: the published ones, and those with closed
        // sessions that never got that far.
        let mut judged = Vec::new();
        match store.published_vehicles() {
            Ok(published) => judged.extend(published.iter().map(|car| car.vehicle_id)),
            Err(_) => unreadable = true,
        }
        match store.unpublished_cars_with_sessions() {
            Ok(unpublished) => judged.extend(unpublished),
            Err(_) => unreadable = true,
        }
        for vehicle_id in judged {
            let disabled = progress
                .vehicles
                .iter()
                .any(|car| car.vehicle_id == vehicle_id && car.hold == "disabled");
            if disabled {
                continue;
            }
            match store.car_delivery(vehicle_id) {
                Ok(delivery) => deliveries.push(delivery),
                Err(_) => unreadable = true,
            }
        }
    }
    let report = evaluate(&Facts {
        mode: collector.mode,
        interval_seconds: collector.interval_seconds,
        fleet_telemetry: collector.fleet_telemetry.is_some(),
        service_failure: if credential_error {
            Some("credential_store_error")
        } else {
            view.service.err().map(|failure| failure.code.code())
        },
        attention: view.attention.map(|attention| attention.code()),
        stored_login_missing,
        cars: &cars,
        deliveries: &deliveries,
        paired,
        available_bytes: progress.available_bytes,
        now_ms,
        contact_limit_ms: contact_limit_ms(inventory),
    });
    let mut report = report;
    if unreadable {
        // A car that is known to have stalled stays reported as such.
        if report.delivery != Delivery::Stalled {
            report.delivery = Delivery::Unknown;
            report.delivery_reasons.clear();
        }
        report.delivery_reasons.push("delivery_unreadable");
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_800_000_000_000;
    const MINUTE: i64 = 60_000;
    const LIMIT: i64 = 35 * MINUTE;

    fn car(minutes_ago: i64) -> CarFacts<'static> {
        CarFacts { hold: "none", capture_state: "asleep", last_contact_ms: Some(NOW - minutes_ago * MINUTE) }
    }

    fn facts<'a>(cars: &'a [CarFacts<'a>]) -> Facts<'a> {
        Facts {
            mode: CollectionMode::AlwaysOn,
            interval_seconds: 300,
            fleet_telemetry: false,
            service_failure: None,
            attention: None,
            stored_login_missing: false,
            cars,
            deliveries: &[],
            paired: true,
            available_bytes: Some(LOW_FREE_SPACE_BYTES * 8),
            now_ms: NOW,
            contact_limit_ms: LIMIT,
        }
    }

    fn reasons(facts: &Facts<'_>) -> Vec<&'static str> {
        let report = evaluate(facts);
        assert_eq!(report.recording == Verdict::Ok, report.reasons.is_empty());
        report.reasons
    }

    #[test]
    fn the_limit_is_two_refreshes_and_one_inventory_interval() {
        let inventory = std::time::Duration::from_secs(crate::config::DEFAULT_INVENTORY_INTERVAL_SECONDS);
        assert_eq!(contact_limit_ms(inventory), LIMIT);
    }

    #[test]
    fn an_asleep_car_heard_ten_minutes_ago_passes() {
        let cars = [car(10)];
        let report = evaluate(&facts(&cars));
        assert_eq!(
            serde_json::to_string(&report).unwrap(),
            r#"{"recording":"ok","reasons":[],"oldestContactAgeSeconds":600,"delivery":"ok","deliveryReasons":[]}"#,
        );
    }

    #[test]
    fn contact_older_than_the_limit_fails() {
        assert_eq!(reasons(&facts(&[car(35)])), Vec::<&str>::new());
        assert_eq!(reasons(&facts(&[car(36)])), ["contact_stale"]);
    }

    #[test]
    fn a_fresh_second_car_hides_nothing() {
        for (stopped, reason) in [
            (CarFacts { hold: "removed", ..car(1) }, "car_removed"),
            (CarFacts { hold: "paused", ..car(1) }, "car_paused"),
            (car(36), "contact_stale"),
            (CarFacts { last_contact_ms: None, ..car(1) }, "contact_missing"),
            (CarFacts { capture_state: "stalled", ..car(1) }, "capture_stalled"),
            (CarFacts { capture_state: "clock_skew", ..car(1) }, "clock_skew"),
            (CarFacts { capture_state: "quarantined", ..car(1) }, "capture_quarantined"),
        ] {
            assert_eq!(reasons(&facts(&[stopped, car(1)])), [reason]);
            assert_eq!(reasons(&facts(&[car(1), stopped])), [reason]);
        }
    }

    #[test]
    fn disabled_cars_are_ignored() {
        let held = CarFacts { hold: "disabled", capture_state: "stalled", last_contact_ms: None };
        let report = evaluate(&facts(&[held, car(2)]));
        assert_eq!(report.recording, Verdict::Ok);
        assert_eq!(report.oldest_contact_age_seconds, Some(120));
    }

    #[test]
    fn a_car_in_service_is_judged_on_contact_and_never_on_capture() {
        for capture_state in ["held", "stalled", "clock_skew", "quarantined"] {
            let fresh = CarFacts { hold: "service", capture_state, ..car(20) };
            let report = evaluate(&facts(&[fresh]));
            assert_eq!(report.reasons, Vec::<&str>::new(), "{capture_state}");
            assert_eq!(report.oldest_contact_age_seconds, Some(1_200), "{capture_state}");
        }
        let in_service = |minutes_ago| CarFacts { hold: "service", ..car(minutes_ago) };
        assert_eq!(reasons(&facts(&[in_service(35)])), Vec::<&str>::new());
        assert_eq!(reasons(&facts(&[in_service(36)])), ["contact_stale"]);
        let never = CarFacts { last_contact_ms: None, ..in_service(1) };
        assert_eq!(reasons(&facts(&[never])), ["contact_missing"]);
    }

    #[test]
    fn of_two_cars_one_in_service_each_answers_for_its_own_contact() {
        let in_service = |minutes_ago| CarFacts { hold: "service", ..car(minutes_ago) };
        for (cars, expected) in [
            ([in_service(90), car(1)], vec!["contact_stale"]),
            ([in_service(1), car(90)], vec!["contact_stale"]),
            ([in_service(1), car(1)], vec![]),
        ] {
            assert_eq!(reasons(&facts(&cars)), expected);
        }
    }

    #[test]
    fn no_recorded_car_fails_but_a_car_in_service_still_counts_as_recorded() {
        assert_eq!(reasons(&facts(&[])), ["no_car_recorded"]);
        let disabled = CarFacts { hold: "disabled", ..car(1) };
        assert_eq!(reasons(&facts(&[disabled])), ["no_car_recorded"]);
        let in_service = CarFacts { hold: "service", ..car(1) };
        assert_eq!(reasons(&facts(&[in_service])), Vec::<&str>::new());
    }

    #[test]
    fn a_missing_login_replaces_only_the_missing_or_stale_collector() {
        let cars = [car(1)];
        let without = |service_failure| Facts { stored_login_missing: true, service_failure, ..facts(&cars) };
        for failure in ["collector_absent", "collector_stale"] {
            assert_eq!(reasons(&without(Some(failure))), ["no_stored_login"]);
        }
        assert_eq!(reasons(&without(Some("catalogue_unavailable"))), ["catalogue_unavailable"]);
        // A running collector is not contradicted.
        assert_eq!(reasons(&without(None)), Vec::<&str>::new());
    }

    #[test]
    fn a_car_never_recorded_fails_and_gives_no_age() {
        let cars = [CarFacts { last_contact_ms: None, ..car(1) }, car(1)];
        let report = evaluate(&facts(&cars));
        assert_eq!(report.reasons, ["contact_missing"]);
        assert_eq!(report.oldest_contact_age_seconds, None);
    }

    #[test]
    fn a_contact_in_the_future_is_clock_skew_not_fresh() {
        assert_eq!(reasons(&facts(&[car(-1)])), Vec::<&str>::new());
        let report = evaluate(&facts(&[car(-10)]));
        assert_eq!(report.reasons, ["clock_skew"]);
        assert_eq!(report.oldest_contact_age_seconds, None);
    }

    #[test]
    fn a_configuration_that_does_not_record_continuously_fails() {
        let cars = [car(1)];
        let windows = Facts { mode: CollectionMode::Windows, ..facts(&cars) };
        assert_eq!(reasons(&windows), ["not_always_on"]);
        let off = Facts { interval_seconds: 0, ..facts(&cars) };
        assert_eq!(reasons(&off), ["collection_disabled"]);
        let telemetry = Facts { fleet_telemetry: true, ..facts(&cars) };
        assert_eq!(reasons(&telemetry), ["fleet_telemetry_configured"]);
    }

    #[test]
    fn service_failures_and_attention_fail_and_are_named_once() {
        let cars = [car(1)];
        let stale = Facts { service_failure: Some("collector_stale"), ..facts(&cars) };
        assert_eq!(reasons(&stale), ["collector_stale"]);
        let refused = Facts { attention: Some("collector_api_refused"), ..facts(&cars) };
        assert_eq!(reasons(&refused), ["collector_api_refused"]);
        let both = Facts { service_failure: Some("collector_auth_terminal"), ..refused };
        assert_eq!(reasons(&both), ["collector_auth_terminal", "collector_api_refused"]);
        let twice = [car(36), car(40)];
        assert_eq!(reasons(&facts(&twice)), ["contact_stale"]);
    }

    #[test]
    fn low_free_space_fails_at_the_floor_and_passes_above_it() {
        let cars = [car(1)];
        let at = Facts { available_bytes: Some(LOW_FREE_SPACE_BYTES), ..facts(&cars) };
        assert_eq!(reasons(&at), ["low_free_space"]);
        let above = Facts { available_bytes: Some(LOW_FREE_SPACE_BYTES + 1), ..facts(&cars) };
        assert_eq!(reasons(&above), Vec::<&str>::new());
        let unreadable = Facts { available_bytes: None, ..facts(&cars) };
        assert_eq!(reasons(&unreadable), ["free_space_unknown"]);
    }

    fn blocked(minutes: Option<i64>) -> CarDelivery {
        CarDelivery {
            fetchable: false,
            reason: Some("lineage_full"),
            not_since_ms: minutes.map(|minutes| NOW - minutes * MINUTE),
        }
    }

    const FETCHABLE: CarDelivery = CarDelivery { fetchable: true, reason: None, not_since_ms: None };

    fn delivery_line(deliveries: &[CarDelivery], paired: bool) -> (String, u8) {
        let cars = [car(1), car(1)];
        let report = evaluate(&Facts { deliveries, paired, ..facts(&cars) });
        (serde_json::to_string(&report).unwrap(), report.exit_status())
    }

    fn line(delivery: &str, reasons: &str) -> String {
        format!(
            r#"{{"recording":"ok","reasons":[],"oldestContactAgeSeconds":60,"delivery":"{delivery}","deliveryReasons":[{reasons}]}}"#
        )
    }

    #[test]
    fn delivery_one_stalled_car_of_two_fails_and_leaves_recording_ok() {
        for cars in [[blocked(Some(91)), FETCHABLE], [FETCHABLE, blocked(Some(91))]] {
            assert_eq!(delivery_line(&cars, true), (line("stalled", r#""delivery_stalled""#), 1));
        }
    }

    #[test]
    fn delivery_a_wait_within_the_retries_passes() {
        for wait in [None, Some(0), Some(90)] {
            assert_eq!(delivery_line(&[blocked(wait), FETCHABLE], true), (line("waiting", ""), 0));
        }
        assert_eq!(delivery_line(&[FETCHABLE, FETCHABLE], true), (line("ok", ""), 0));
    }

    #[test]
    fn delivery_and_a_certificate_warning_are_reported_together() {
        let cars = [car(1), car(1)];
        for (deliveries, delivery, reasons, exit_status) in [
            ([FETCHABLE, FETCHABLE], "ok", "", 0),
            ([blocked(Some(91)), FETCHABLE], "stalled", r#""delivery_stalled""#, 1),
        ] {
            for word in ["ends_soon", "ended", "not_yet_valid"] {
                let mut report = evaluate(&Facts { deliveries: &deliveries, ..facts(&cars) });
                // As `check` adds it, after the decision.
                report.certificate_warning = Some(word);
                let both = line(delivery, reasons).replace('}', &format!(r#","certificateWarning":"{word}"}}"#));
                assert_eq!(serde_json::to_string(&report).unwrap(), both);
                assert_eq!(report.recording, Verdict::Ok);
                assert_eq!(report.exit_status(), exit_status);
            }
        }
    }

    #[test]
    fn delivery_without_a_paired_device_nothing_fails() {
        assert_eq!(
            delivery_line(&[blocked(Some(10_000))], false),
            (line("no_paired_device", ""), 0),
        );
    }
}
