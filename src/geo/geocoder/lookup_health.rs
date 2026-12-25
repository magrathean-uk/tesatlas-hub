// SPDX-License-Identifier: AGPL-3.0-only

//! Whether the address lookup works, said once when it starts to fail and once
//! when it works again.

use std::{
    sync::{Arc, Mutex, OnceLock},
    time::{Duration, Instant},
};

use super::{GeocodedAddress, GeocoderError};
use crate::db::StoreError;

/// At most one "failing" line, and so one "working again" line, in this time.
const REPORT_INTERVAL: Duration = Duration::from_secs(60 * 60);

#[derive(Default)]
struct LookupHealth {
    /// A "failing" line was written and no "working again" line since.
    reported: bool,
    last_report: Option<Instant>,
}

impl LookupHealth {
    /// Whether a failure at `now` is to be logged.
    fn failed(&mut self, now: Instant) -> bool {
        if self.reported
            || self
                .last_report
                .is_some_and(|at| now.saturating_duration_since(at) < REPORT_INTERVAL)
        {
            return false;
        }
        self.reported = true;
        self.last_report = Some(now);
        true
    }

    /// Whether an answer of the provider is to be logged.
    fn answered(&mut self) -> bool {
        std::mem::take(&mut self.reported)
    }
}

type SharedHealth = Arc<Mutex<LookupHealth>>;

fn health() -> SharedHealth {
    #[cfg(test)]
    if let Some(own) = THREAD_HEALTH.with(|own| own.borrow().clone()) {
        return own;
    }
    static HEALTH: OnceLock<SharedHealth> = OnceLock::new();
    HEALTH.get_or_init(SharedHealth::default).clone()
}

/// The kind of an ordinary failure: a fixed word, never the error's own text.
fn error_class(error: &GeocoderError) -> &'static str {
    match error {
        GeocoderError::Timeout => "timeout",
        GeocoderError::Transport => "transport",
        GeocoderError::HttpStatus(403 | 429) => "refused",
        GeocoderError::HttpStatus(_) => "httpStatus",
        GeocoderError::ResponseTooLarge => "responseTooLarge",
        GeocoderError::ResponseRead => "responseRead",
        GeocoderError::InvalidConfig(_)
        | GeocoderError::InvalidEndpoint
        | GeocoderError::ClientBuild => "configuration",
        GeocoderError::Cache(_) => "cache",
        GeocoderError::BackingOff => "backingOff",
        _ => "other",
    }
}

/// [`error_class`] of the text that a job keeps as its last error.
pub(crate) fn stored_error_class(text: &str) -> &'static str {
    if let Some(status) = text.strip_prefix("geocoder returned HTTP status ") {
        return match status.parse() {
            Ok(code) => error_class(&GeocoderError::HttpStatus(code)),
            Err(_) => "other",
        };
    }
    if text.starts_with("invalid geocoder configuration") {
        return "configuration";
    }
    [
        GeocoderError::Timeout,
        GeocoderError::Transport,
        GeocoderError::ResponseTooLarge,
        GeocoderError::ResponseRead,
        GeocoderError::InvalidEndpoint,
        GeocoderError::ClientBuild,
        GeocoderError::Cache(StoreError::InvalidAddressEnrichment),
        GeocoderError::BackingOff,
    ]
    .iter()
    .find(|error| error.to_string() == text)
    .map_or("other", error_class)
}

/// Note what one lookup step ended with. `from_cache` says that no request was
/// made, so a cached answer proves nothing about the provider. A refusal and
/// its pause have their own lines, and the answers that close a job for good
/// are not failures of the lookup.
pub(crate) fn note_lookup(result: &Result<GeocodedAddress, GeocoderError>, from_cache: bool) {
    let health = health();
    let Ok(mut health) = health.lock() else {
        return;
    };
    match result {
        Ok(_) | Err(GeocoderError::NoResult) if !from_cache => {
            if health.answered() {
                tracing::info!(
                    target: "collector.enrichment",
                    reason = "address_lookup_working",
                    "address lookups work again"
                );
            }
        }
        Ok(_)
        | Err(
            GeocoderError::NoResult
            | GeocoderError::MalformedResponse
            | GeocoderError::Disabled
            | GeocoderError::EgressDenied
            | GeocoderError::BackingOff
            | GeocoderError::HttpStatus(403 | 429),
        ) => {}
        Err(error) => {
            if health.failed(Instant::now()) {
                tracing::warn!(
                    target: "collector.enrichment",
                    reason = "address_lookup_failing",
                    class = error_class(error),
                    "address lookups fail; the jobs stay queued and are retried"
                );
            }
        }
    }
}

#[cfg(test)]
thread_local! {
    static SCRIPTED_BODY: std::cell::Cell<Option<&'static str>> = const { std::cell::Cell::new(None) };
}

/// The next request of this test thread gets `body` as its successful response.
#[cfg(test)]
pub(crate) fn script_body_for_test(body: &'static str) {
    SCRIPTED_BODY.with(|scripted| scripted.set(Some(body)));
}

#[cfg(test)]
pub(super) fn take_scripted_body() -> Option<&'static str> {
    SCRIPTED_BODY.with(|scripted| scripted.take())
}

#[cfg(test)]
thread_local! {
    static THREAD_HEALTH: std::cell::RefCell<Option<SharedHealth>> =
        const { std::cell::RefCell::new(None) };
}

/// Give the calling test thread a lookup state of its own.
#[cfg(test)]
pub(crate) fn isolate_lookup_health_for_test() {
    THREAD_HEALTH.with(|own| *own.borrow_mut() = Some(SharedHealth::default()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failure_is_reported_once_and_at_most_once_an_hour() {
        let start = Instant::now();
        let mut health = LookupHealth::default();
        assert!(!health.answered(), "nothing to recover from");
        assert!(health.failed(start));
        assert!(!health.failed(start + 2 * REPORT_INTERVAL), "still the same failure");
        assert!(health.answered());
        assert!(!health.answered());
        assert!(!health.failed(start + REPORT_INTERVAL - Duration::from_secs(1)));
        assert!(!health.answered(), "a silent failure has a silent end");
        assert!(health.failed(start + REPORT_INTERVAL));
    }

    #[test]
    fn a_stored_error_has_the_class_of_its_error() {
        for error in [
            GeocoderError::Disabled,
            GeocoderError::InvalidConfig(crate::config::ConfigError::InvalidGeocoderLanguage),
            GeocoderError::ClientBuild,
            GeocoderError::InvalidEndpoint,
            GeocoderError::Timeout,
            GeocoderError::Transport,
            GeocoderError::ClockUnavailable,
            GeocoderError::HttpStatus(403),
            GeocoderError::HttpStatus(429),
            GeocoderError::HttpStatus(500),
            GeocoderError::ResponseTooLarge,
            GeocoderError::ResponseRead,
            GeocoderError::RateLimiterPoisoned,
            GeocoderError::Cache(StoreError::InvalidAddressEnrichment),
            GeocoderError::BackingOff,
        ] {
            assert_eq!(stored_error_class(&error.to_string()), error_class(&error), "{error}");
        }
    }
}
