// SPDX-License-Identifier: AGPL-3.0-only

//! Optional source database current telemetry; never touches Tesla authentication or commands.
use crate::{
    config::ImportSourceCurrentConfig,
    credentials::SourceDbPassword,
    db::{HubStore, ObservationInput, ObservationRecord},
    runtime::development_event_log::{self, Event, Kind, Outcome},
    source_db_connection::ReadOnlySource,
    source_db_reader::{SourceDbCurrentPosition, SourceDbReaderError, read_current_position},
};
use std::{
    fs::File,
    io::Read,
    os::unix::fs::MetadataExt,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

/// The stored record type of the import-source current-position row: the one
/// definition of the value (C6 R64, R70), beside its producer (the `observation` function below).
/// The storage readers and the INSERT in `observation_persistence.rs` (the
/// current-position writer and the observation appender), C6 Part S1's row
/// reader and C6 Part I's identity tidy (C6 R55 (b)) read it through
/// this constant. The import-name schema step migrates existing rows and CHECK text.
pub(crate) const SOURCE_DB_POSITION_RECORD_TYPE: &str = "source_db_position_v1";

/// The one key of the cached current row that the source row did not supply:
/// the last usable level an older row of the same source stated for this
/// vehicle, with that statement's own time and observation id.
pub(crate) const SOURCE_DB_PRIOR_USABLE_KEY: &str = "prior_usable_battery_level";

const MAX_AGE_MS: i64 = 300_000;
const POLL_SECONDS: u64 = 30;

fn valid_source_time(sample: &SourceDbCurrentPosition, now_ms: i64) -> bool {
    sample.observed_at_ms >= 0
        && sample.observed_at_ms <= now_ms
        && sample.observed_at_ms <= sample.source_now_ms
        && sample.source_now_ms.saturating_sub(now_ms).unsigned_abs() <= 120_000
}

fn observation(sample: &SourceDbCurrentPosition, now_ms: i64) -> Option<serde_json::Value> {
    if sample.position_id <= 0
        || sample.car_id <= 0
        || !valid_source_time(sample, now_ms)
        || now_ms.saturating_sub(sample.observed_at_ms) > MAX_AGE_MS
    {
        return None;
    }
    let battery = sample
        .battery_level
        .filter(|value| (0..=100).contains(value));
    let usable = sample
        .usable_battery_level
        .filter(|value| (0..=100).contains(value));
    let bounded = |value: Option<f64>, maximum: f64| {
        value.filter(|value| value.is_finite() && *value >= 0.0 && *value <= maximum)
    };
    let ideal = bounded(sample.ideal_range_km, 2000.0);
    let est = bounded(sample.est_range_km, 2000.0);
    let rated = bounded(sample.rated_range_km, 2000.0);
    let odometer = bounded(sample.odometer_km, 10_000_000.0);
    if battery.is_none()
        && usable.is_none()
        && ideal.is_none()
        && est.is_none()
        && rated.is_none()
        && odometer.is_none()
    {
        return None;
    }
    let mut fields = serde_json::Map::new();
    fields.insert(
        "record_type".into(),
        serde_json::json!(SOURCE_DB_POSITION_RECORD_TYPE),
    );
    fields.insert("position_id".into(), serde_json::json!(sample.position_id));
    if let Some(value) = battery {
        fields.insert("battery_level".into(), serde_json::json!(value));
    }
    if let Some(value) = usable {
        fields.insert("usable_battery_level".into(), serde_json::json!(value));
    }
    for (key, value) in [
        ("ideal_battery_range_km", ideal),
        ("est_battery_range_km", est),
        ("rated_battery_range_km", rated),
        ("odometer_km", odometer),
    ] {
        if let Some(value) = value {
            fields.insert(key.into(), serde_json::json!(value));
        }
    }
    Some(serde_json::Value::Object(fields))
}

/// The payload to cache for `input`: the supplied row, plus the bounded prior
/// usable level that `current`, the cached row of this vehicle, can vouch for.
/// Only a row of the same source counts.
pub(crate) fn cached_payload(
    input: &ObservationInput,
    current: Option<ObservationRecord>,
) -> serde_json::Value {
    let mut cached = input.payload.clone();
    if let Some(fields) = cached.as_object_mut() {
        fields.remove(SOURCE_DB_PRIOR_USABLE_KEY);
        if let Some(prior) = current
            .filter(|current| current.source_id == input.source_id)
            .and_then(|current| prior_usable_level(&current, input.observed_at_ms))
        {
            fields.insert(SOURCE_DB_PRIOR_USABLE_KEY.to_owned(), prior);
        }
    }
    cached
}

/// The newest usable level stated before `incoming_at_ms`, from the cached
/// row's own field or else from what it retained. A row of the same time is a
/// correction, so its own field is not an earlier statement.
fn prior_usable_level(
    current: &ObservationRecord,
    incoming_at_ms: i64,
) -> Option<serde_json::Value> {
    let own = current
        .payload
        .get("usable_battery_level")
        .filter(|value| !value.is_null());
    match own {
        Some(value) if current.observed_at_ms < incoming_at_ms => Some(serde_json::json!({
            "value": value,
            "observed_at_ms": current.observed_at_ms,
            "observation_id": current.observation_id,
        })),
        _ => current.payload.get(SOURCE_DB_PRIOR_USABLE_KEY).cloned(),
    }
}

fn password(path: &std::path::Path) -> Result<SourceDbPassword, ()> {
    use rustix::fs::{Mode, OFlags, openat};
    let directory =
        development_event_log::validated_directory(path.parent().ok_or(())?).map_err(|_| ())?;
    let fd = openat(
        &directory,
        path.file_name().ok_or(())?,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK,
        Mode::empty(),
    )
    .map_err(|_| ())?;
    let file = File::from(fd);
    let initial = file.metadata().map_err(|_| ())?;
    if !initial.is_file()
        || initial.uid() != rustix::process::getuid().as_raw()
        || initial.mode() & 0o777 != 0o600
        || initial.nlink() != 1
    {
        return Err(());
    }
    let mut bytes = zeroize::Zeroizing::new(Vec::new());
    (&file)
        .take(16 * 1024 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| ())?;
    let final_stat = file.metadata().map_err(|_| ())?;
    if bytes.len() > 16 * 1024
        || initial.len() != final_stat.len()
        || initial.mtime() != final_stat.mtime()
        || initial.mtime_nsec() != final_stat.mtime_nsec()
        || initial.mode() != final_stat.mode()
        || initial.nlink() != final_stat.nlink()
    {
        return Err(());
    }
    SourceDbPassword::from_bytes(&bytes).map_err(|_| ())
}

/// Why a poll failed, as the log may name it: fixed words only, never an
/// address, a user name or text the server chose.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PollError {
    SourceUrl,
    PasswordFile,
    Connection,
    Certificate,
    TrustStore,
    Login,
    RolePrivileges,
    Query,
    CarIdentity,
    Store,
    Access,
    Clock,
    TimedOut,
}

impl PollError {
    fn code(self) -> &'static str {
        match self {
            Self::SourceUrl => "source_url_invalid",
            Self::PasswordFile => "password_file_unusable",
            Self::Connection => "connection_failed",
            Self::Certificate => "certificate_rejected",
            Self::TrustStore => "trust_store_unavailable",
            Self::Login => "login_refused",
            Self::RolePrivileges => "role_privileges_refused",
            Self::Query => "query_failed",
            Self::CarIdentity => "car_mismatch",
            Self::Store => "store_failed",
            Self::Access => "hub_access_refused",
            Self::Clock => "clock_invalid",
            Self::TimedOut => "timed_out",
        }
    }

    fn from_reader(error: &SourceDbReaderError) -> Self {
        if error.is_tls_certificate_rejection() {
            return Self::Certificate;
        }
        match error {
            SourceDbReaderError::ConnectTimedOut
            | SourceDbReaderError::SourceAddressesUnavailable
            | SourceDbReaderError::SourceTlsDeclined
            | SourceDbReaderError::SourceIo(_) => Self::Connection,
            SourceDbReaderError::NativeTrustStoreUnavailable => Self::TrustStore,
            SourceDbReaderError::PrivateSchemaUsageGranted
            | SourceDbReaderError::SourceRoleWritable => Self::RolePrivileges,
            SourceDbReaderError::Postgres(error) => match error.code() {
                // SQLSTATE class 28: invalid authorisation.
                Some(state) if state.code().starts_with("28") => Self::Login,
                // SQLSTATE class 08: connection exception.
                Some(state) if state.code().starts_with("08") => Self::Connection,
                Some(_) => Self::Query,
                None => Self::Connection,
            },
            _ => Self::Query,
        }
    }
}

async fn poll(
    store: &HubStore,
    config: &ImportSourceCurrentConfig,
    admission: &crate::hub_user_process::AdmittedUserHub,
) -> Result<bool, PollError> {
    let source = ReadOnlySource::parse(&config.source_url).map_err(|_| PollError::SourceUrl)?;
    let password = password(&config.password_file).map_err(|()| PollError::PasswordFile)?;
    let Some(sample) = read_current_position(&source, &password, config.car_id)
        .await
        .map_err(|error| PollError::from_reader(&error))?
    else {
        return Ok(false);
    };
    if sample.car_id != config.car_id {
        return Err(PollError::CarIdentity);
    }
    let stable_key = if sample.eid > 0 {
        format!("eid:{}", sample.eid)
    } else {
        format!(
            "vin:{}",
            sample
                .vin
                .as_deref()
                .filter(|vin| !vin.trim().is_empty())
                .ok_or(PollError::CarIdentity)?
        )
    };
    let source_id = store
        .source_db_current_source(
            &config.source_key,
            config.vehicle_id,
            &stable_key,
            sample.vin.as_deref(),
        )
        .map_err(|_| PollError::Store)?
        .ok_or(PollError::CarIdentity)?;
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| PollError::Clock)?
        .as_millis()
        .try_into()
        .map_err(|_| PollError::Clock)?;
    let Some(payload) = observation(&sample, now_ms) else {
        // This sample can describe when the recorder last wrote even if it
        // is too old for, or supplies no fields to, the live current view.
        if sample.position_id > 0 && valid_source_time(&sample, now_ms) {
            admission.assert_sensitive_access().map_err(|_| PollError::Access)?;
            // A future time that an earlier Hub saved gives way to this one.
            store
                .record_source_recorder_observation_until(
                    config.vehicle_id,
                    &config.source_key,
                    sample.observed_at_ms,
                    now_ms.saturating_add(crate::runtime::recorder_freshness::RECORDER_CLOCK_SKEW_MS),
                )
                .map_err(|_| PollError::Store)?;
        }
        return Ok(false);
    };
    admission.assert_sensitive_access().map_err(|_| PollError::Access)?;
    store
        .record_source_db_current(
            &ObservationInput {
                source_id,
                vehicle_id: config.vehicle_id,
                observed_at_ms: sample.observed_at_ms,
                payload,
            },
            now_ms,
        )
        .map_err(|_| PollError::Store)
}

#[cfg(unix)]
pub(crate) async fn run<F: std::future::Future<Output = ()>>(
    store: HubStore,
    config: ImportSourceCurrentConfig,
    admission: std::sync::Arc<crate::hub_user_process::AdmittedUserHub>,
    shutdown: F,
) {
    tokio::pin!(shutdown);
    let mut failures = 0_u32;
    let mut logged = None;
    let mut delay = Duration::ZERO;
    loop {
        tokio::select! { () = &mut shutdown => return, () = tokio::time::sleep(delay) => {} }
        if admission.assert_sensitive_access().is_err() {
            return;
        }
        match store.check_current_import_source_key(&config.source_key) {
            Ok(()) => {}
            Err(crate::db::StoreError::UnmatchedCurrentImportSource { .. }) => {
                tracing::error!(code = "unmatched_import_source", "current position worker stopped");
                return;
            }
            Err(error) => {
                tracing::warn!(%error, "current position store check will retry");
                delay = Duration::from_secs(POLL_SECONDS);
                continue;
            }
        }
        let started = std::time::Instant::now();
        let result = tokio::select! {
            () = &mut shutdown => return,
            result = tokio::time::timeout(Duration::from_secs(15), poll(&store, &config, &admission)) => result.unwrap_or(Err(PollError::TimedOut)),
        };
        let outcome = match result {
            Ok(true) => Outcome::Complete,
            Ok(false) => Outcome::NoOp,
            Err(_) => Outcome::Failed,
        };
        // Once per cause: the worker retries for as long as the Hub runs.
        match result {
            Err(error) if logged != Some(error) => {
                tracing::warn!(code = error.code(), "current position read from the recorder failed; it will retry");
                logged = Some(error);
            }
            Ok(_) if logged.take().is_some() => {
                tracing::info!("current position read from the recorder works again");
            }
            _ => {}
        }
        let mut event = Event::new(Kind::Current, outcome);
        event.duration_ms = started.elapsed().as_millis().min(u64::MAX as u128) as u64;
        event.rows = u64::from(matches!(result, Ok(true)));
        development_event_log::record(event);
        failures = if result.is_ok() {
            0
        } else {
            failures.saturating_add(1)
        };
        delay = Duration::from_secs((POLL_SECONDS * (1_u64 << failures.min(4))).min(300));
    }
}

#[cfg(test)]
#[path = "source_db_current/tests.rs"]
mod tests;
