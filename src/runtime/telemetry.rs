// SPDX-License-Identifier: AGPL-3.0-only

//! Opt-in error reporting and Cron Monitor check-ins.
//!
//! Stock builds never contain a reporting client: everything here is a no-op
//! unless the Hub is built with the `sentry` cargo feature (off by default)
//! and, at run time, a DSN is configured in `TESATLAS_HUB_SENTRY_DSN`.
//! Even then, before an event or breadcrumb leaves the process it is stripped
//! of IP addresses, tokens, bearer headers, request data, hostnames and
//! coordinates by [`scrub_text`] and the event filters below.

use std::time::Duration;

/// The environment variable that opts a build with the `sentry` feature in.
pub const DSN_ENV: &str = "TESATLAS_HUB_SENTRY_DSN";
/// Optional environment name (default `self-hosted`).
pub const ENVIRONMENT_ENV: &str = "TESATLAS_HUB_SENTRY_ENVIRONMENT";

/// How often the serving Hub checks in to its heartbeat monitor.
pub const HEARTBEAT_INTERVAL: Duration = Duration::from_secs(5 * 60);

const SENSITIVE_KEYS: &[&str] = &[
    "authorization",
    "bearer",
    "cookie",
    "token",
    "secret",
    "password",
    "passwd",
    "apikey",
    "api_key",
    "latitude",
    "longitude",
    "lat",
    "lon",
    "lng",
    "position",
    "coordinates",
    "address",
    "vin",
    "email",
    "form",
    "body",
    "ip",
    "ip_address",
    "access",
    "refresh",
    "key",
    "dsn",
    "url",
    "path",
];

const REDACTED: &str = "[redacted]";
/// Fixed host name on every event and transaction, so the machine name never leaves.
#[cfg(feature = "sentry")]
const SERVER_NAME: &str = "hub";

fn is_sensitive_key(key: &str) -> bool {
    let key = key.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '_').to_ascii_lowercase();
    !key.is_empty()
        && SENSITIVE_KEYS
            .iter()
            .any(|word| key == *word || key.ends_with(&format!("_{word}")) || key.starts_with(&format!("{word}_")))
}

fn looks_like_secret(word: &str) -> bool {
    let word = word.trim_matches(|c: char| !c.is_ascii_alphanumeric());
    word.len() >= 32
        && word.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '+' | '/' | '='))
}

fn looks_like_address(word: &str) -> bool {
    // "[v6]:port" with optional surrounding punctuation.
    let bracketed = word.trim_start_matches(['(', '"', '\'']);
    if let Some(inner) = bracketed.strip_prefix('[')
        && let Some((address, _)) = inner.split_once(']')
        && address.parse::<std::net::IpAddr>().is_ok()
    {
        return true;
    }
    let word = word.trim_matches(|c: char| matches!(c, '[' | ']' | '(' | ')' | ',' | ';' | '"' | '\''));
    if word.parse::<std::net::IpAddr>().is_ok() || word.parse::<std::net::SocketAddr>().is_ok() {
        return true;
    }
    // host:port of an IPv4 or bracketed IPv6 address, with trailing punctuation.
    let trimmed = word.trim_end_matches(['.', ':']);
    trimmed.parse::<std::net::IpAddr>().is_ok()
}

fn looks_like_coordinate(word: &str) -> bool {
    word.split([',', ';']).any(looks_like_decimal_degrees)
}

fn looks_like_decimal_degrees(part: &str) -> bool {
    let word = part.trim_matches(['(', ')', '[', ']']);
    let Some((whole, fraction)) = word.split_once('.') else { return false };
    let whole = whole.strip_prefix('-').unwrap_or(whole);
    !whole.is_empty()
        && whole.len() <= 3
        && whole.chars().all(|c| c.is_ascii_digit())
        && fraction.len() >= 4
        && fraction.chars().all(|c| c.is_ascii_digit())
}

/// Removes bearer headers, secrets, IP addresses, coordinates, URL userinfo,
/// hosts, query values and values of sensitive `key=value` / `key: value`
/// pairs (also in JSON and Rust `Debug` output) from free text.
pub fn scrub_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    // Words still to redact after a bearer or authorization header word.
    let mut redact_next = 0u8;
    for (index, word) in text.split_whitespace().enumerate() {
        if index > 0 {
            out.push(' ');
        }
        if redact_next > 0 {
            redact_next -= 1;
            out.push_str(REDACTED);
            continue;
        }
        for (position, segment) in word.split(',').enumerate() {
            if position > 0 {
                out.push(',');
            }
            out.push_str(&scrub_segment(segment, &mut redact_next));
        }
    }
    out
}

fn alpha_lower(text: &str) -> String {
    text.trim_matches(|c: char| !c.is_ascii_alphabetic()).to_ascii_lowercase()
}

fn scrub_segment(segment: &str, redact_next: &mut u8) -> String {
    match alpha_lower(segment).as_str() {
        // "Authorization: Bearer <token>": the scheme and the credential both go.
        "authorization" if !segment.contains(['=', ':']) || segment.ends_with([':', '=']) => {
            *redact_next = 2;
            return segment.to_owned();
        }
        "bearer" if !segment.contains('=') => {
            *redact_next = 1;
            return segment.to_owned();
        }
        _ => {}
    }
    if let Some(index) = segment.find("://") {
        return scrub_url(segment, index);
    }
    if looks_like_secret(segment) || looks_like_address(segment) || looks_like_coordinate(segment) {
        return REDACTED.to_owned();
    }
    let Some(split) = segment.find(['=', ':']) else {
        return segment.to_owned();
    };
    let (key, rest) = segment.split_at(split);
    let (separator, value) = rest.split_at(1);
    if is_sensitive_key(key) {
        if alpha_lower(key) == "authorization" {
            match alpha_lower(value).as_str() {
                "" => *redact_next = 2,
                "bearer" | "basic" | "token" => *redact_next = 1,
                _ => {}
            }
        } else if value.trim_matches(|c: char| !c.is_ascii_alphanumeric()).is_empty() {
            // "password: hunter2": the value is the next word.
            *redact_next = 1;
        }
        return format!("{key}={REDACTED}");
    }
    if value.is_empty() {
        return segment.to_owned();
    }
    format!("{key}{separator}{}", scrub_segment(value, redact_next))
}

/// `scheme://userinfo@host:port/path?query#fragment`: userinfo, host (with
/// port), query values and fragment are removed; long secret-like path
/// segments too.
fn scrub_url(segment: &str, marker: usize) -> String {
    let start = segment[..marker]
        .rfind(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.')))
        .map_or(0, |index| {
            index + segment[index..].chars().next().map_or(1, char::len_utf8)
        });
    let (prefix, rest) = segment.split_at(start);
    let scheme_end = marker - start;
    let (scheme, after) = (&rest[..scheme_end], &rest[scheme_end + 3..]);
    let tail_start = after.find(['/', '?', '#']).unwrap_or(after.len());
    let (authority, tail) = after.split_at(tail_start);
    let mut out = format!("{prefix}{scheme}://");
    if authority.contains('@') {
        out.push_str(REDACTED);
        out.push('@');
    }
    out.push_str(REDACTED);
    let (before_fragment, fragment) = match tail.split_once('#') {
        Some((head, _)) => (head, true),
        None => (tail, false),
    };
    let (path, query) = match before_fragment.split_once('?') {
        Some((path, query)) => (path, Some(query)),
        None => (before_fragment, None),
    };
    let path = path
        .split('/')
        .map(|part| if looks_like_secret(part) { REDACTED } else { part })
        .collect::<Vec<_>>()
        .join("/");
    out.push_str(&path);
    if let Some(query) = query {
        out.push('?');
        let pairs = query
            .split('&')
            .map(|pair| match pair.split_once('=') {
                Some((key, _)) => format!("{key}={REDACTED}"),
                None if pair.is_empty() => String::new(),
                None => REDACTED.to_owned(),
            })
            .collect::<Vec<_>>();
        out.push_str(&pairs.join("&"));
    }
    if fragment {
        out.push('#');
        out.push_str(REDACTED);
    }
    out
}

#[cfg(feature = "sentry")]
mod client {
    use super::{DSN_ENV, ENVIRONMENT_ENV, REDACTED, SERVER_NAME, is_sensitive_key, scrub_text};
    use sentry::protocol::{Breadcrumb, Context, Envelope, EnvelopeItem, Event, Transaction, Value};
    use sentry::transports::DefaultTransportFactory;
    use sentry::{Transport, TransportFactory, TransportOptions};
    use std::{borrow::Cow, collections::BTreeMap, sync::Arc, time::Duration};

    fn scrub_map(map: &mut BTreeMap<String, Value>) {
        for (key, value) in map.iter_mut() {
            if is_sensitive_key(key) {
                *value = Value::String(REDACTED.into());
            } else {
                scrub_value(value);
            }
        }
    }

    fn scrub_value(value: &mut Value) {
        match value {
            Value::String(text) => *text = scrub_text(text),
            Value::Array(items) => items.iter_mut().for_each(scrub_value),
            Value::Object(object) => {
                for (key, inner) in object.iter_mut() {
                    if is_sensitive_key(key) {
                        *inner = Value::String(REDACTED.into());
                    } else {
                        scrub_value(inner);
                    }
                }
            }
            _ => {}
        }
    }

    pub(super) fn scrub_event(mut event: Event<'static>) -> Option<Event<'static>> {
        event.user = None;
        event.request = None;
        event.server_name = Some(Cow::Borrowed(SERVER_NAME));
        event.modules.clear();
        if let Some(message) = event.message.as_mut() {
            *message = scrub_text(message);
        }
        if let Some(entry) = event.logentry.as_mut() {
            entry.message = scrub_text(&entry.message);
            entry.params.iter_mut().for_each(scrub_value);
        }
        for exception in event.exception.values.iter_mut() {
            if let Some(text) = exception.value.as_mut() {
                *text = scrub_text(text);
            }
            if let Some(stacktrace) = exception.stacktrace.as_mut() {
                for frame in stacktrace.frames.iter_mut() {
                    frame.vars.clear();
                    frame.pre_context.clear();
                    frame.context_line = None;
                    frame.post_context.clear();
                    frame.abs_path = None;
                }
            }
        }
        for thread in event.threads.values.iter_mut() {
            thread.stacktrace.iter_mut().flat_map(|s| s.frames.iter_mut()).for_each(|frame| {
                frame.vars.clear();
                frame.abs_path = None;
            });
        }
        scrub_map(&mut event.extra);
        event.tags.retain(|key, _| !is_sensitive_key(key));
        event.tags.values_mut().for_each(|value| *value = scrub_text(value));
        event.contexts.retain(|_, context| {
            matches!(
                context,
                sentry::protocol::Context::Os(_) | sentry::protocol::Context::Runtime(_)
            )
        });
        event.breadcrumbs.values = std::mem::take(&mut event.breadcrumbs.values)
            .into_iter()
            .filter_map(scrub_breadcrumb)
            .collect();
        Some(event)
    }

    /// Transactions are sent straight to the transport and never pass
    /// `before_send`, so they are cleaned here instead.
    pub(super) fn scrub_transaction(transaction: &mut Transaction<'static>) {
        transaction.user = None;
        transaction.request = None;
        transaction.server_name = Some(Cow::Borrowed(SERVER_NAME));
        if let Some(name) = transaction.name.as_mut() {
            *name = scrub_text(name);
        }
        scrub_map(&mut transaction.extra);
        transaction.tags.retain(|key, _| !is_sensitive_key(key));
        transaction.tags.values_mut().for_each(|value| *value = scrub_text(value));
        transaction
            .contexts
            .retain(|_, context| matches!(context, Context::Os(_) | Context::Runtime(_) | Context::Trace(_)));
        for span in transaction.spans.iter_mut() {
            if let Some(description) = span.description.as_mut() {
                *description = scrub_text(description);
            }
            scrub_map(&mut span.data);
            span.tags.retain(|key, _| !is_sensitive_key(key));
            span.tags.values_mut().for_each(|value| *value = scrub_text(value));
        }
    }

    struct ScrubbingTransport(Arc<dyn Transport>);

    impl Transport for ScrubbingTransport {
        fn send_envelope(&self, envelope: Envelope) {
            let mut cleaned = Envelope::new();
            for item in envelope.into_items() {
                match item {
                    EnvelopeItem::Transaction(mut transaction) => {
                        scrub_transaction(&mut transaction);
                        cleaned.add_item(EnvelopeItem::Transaction(transaction));
                    }
                    other => cleaned.add_item(other),
                }
            }
            self.0.send_envelope(cleaned);
        }

        fn flush(&self, timeout: Duration) -> bool {
            self.0.flush(timeout)
        }

        fn shutdown(&self, timeout: Duration) -> bool {
            self.0.shutdown(timeout)
        }
    }

    struct ScrubbingTransportFactory;

    impl TransportFactory for ScrubbingTransportFactory {
        fn create_transport_with_options(&self, options: TransportOptions) -> Arc<dyn Transport> {
            Arc::new(ScrubbingTransport(DefaultTransportFactory.create_transport_with_options(options)))
        }
    }

    pub(super) fn scrub_breadcrumb(mut crumb: Breadcrumb) -> Option<Breadcrumb> {
        if let Some(message) = crumb.message.as_mut() {
            *message = scrub_text(message);
        }
        scrub_map(&mut crumb.data);
        Some(crumb)
    }

    pub(super) fn init() -> Option<sentry::ClientInitGuard> {
        let dsn = std::env::var(DSN_ENV).ok()?;
        let dsn = dsn.trim();
        if dsn.is_empty() {
            return None;
        }
        let environment = std::env::var(ENVIRONMENT_ENV)
            .ok()
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| "self-hosted".to_owned());
        let mut options = sentry::ClientOptions::new()
            .sample_rate(1.0)
            .traces_sample_rate(1.0)
            .before_send(scrub_event)
            .before_breadcrumb(scrub_breadcrumb);
        options.dsn = Some(dsn.parse().ok()?);
        options.release = Some(Cow::Borrowed(env!("CARGO_PKG_VERSION")));
        options.environment = Some(Cow::Owned(environment));
        options.send_default_pii = false;
        options.attach_stacktrace = true;
        options.server_name = Some(Cow::Borrowed(SERVER_NAME));
        options.transport = Some(Arc::new(ScrubbingTransportFactory));
        Some(sentry::init(options))
    }
}

/// Held for the life of the process; dropping it flushes pending events.
pub struct Guard {
    #[cfg(feature = "sentry")]
    _client: Option<sentry::ClientInitGuard>,
}

/// Starts reporting when the build has the feature and a DSN is configured.
pub fn init() -> Guard {
    Guard {
        #[cfg(feature = "sentry")]
        _client: client::init(),
    }
}

/// True only when events are actually being sent.
pub fn enabled() -> bool {
    #[cfg(feature = "sentry")]
    {
        sentry::Hub::current().client().is_some_and(|client| client.is_enabled())
    }
    #[cfg(not(feature = "sentry"))]
    {
        false
    }
}

/// Installs the log subscriber, adding the reporting layer only when enabled.
/// The root is a `Registry`: the reporting layers use per-layer level filters,
/// which a plain `fmt::Subscriber` does not support (it panics at start).
pub fn install_logging<L>(filter: tracing_subscriber::EnvFilter, output: L)
where
    L: tracing_subscriber::Layer<
            tracing_subscriber::layer::Layered<tracing_subscriber::EnvFilter, tracing_subscriber::Registry>,
        > + Send
        + Sync
        + 'static,
{
    use tracing_subscriber::{layer::SubscriberExt as _, util::SubscriberInitExt as _};
    let base = tracing_subscriber::registry().with(filter).with(output);
    #[cfg(feature = "sentry")]
    {
        if enabled() {
            with_reporting(base).init();
            return;
        }
    }
    base.init();
}

/// Errors become events, warnings and info breadcrumbs, info spans are traced.
#[cfg(feature = "sentry")]
fn with_reporting<S>(subscriber: S) -> impl tracing::Subscriber + Send + Sync + 'static
where
    S: tracing::Subscriber + for<'a> tracing_subscriber::registry::LookupSpan<'a> + Send + Sync + 'static,
{
    use sentry::integrations::tracing::{BreadcrumbLayer, ErrorLayer, SpanLayer};
    use tracing_subscriber::{Layer as _, filter::LevelFilter, layer::SubscriberExt as _};
    subscriber
        .with(ErrorLayer::new().with_filter(LevelFilter::ERROR))
        .with(BreadcrumbLayer::new().with_filter(LevelFilter::INFO))
        .with(SpanLayer::new().with_filter(LevelFilter::INFO))
}

/// One scheduled run reported to a Sentry Cron Monitor.
pub struct Job {
    #[cfg(feature = "sentry")]
    run: Option<(&'static str, sentry::protocol::Uuid, std::time::Instant)>,
}

impl Job {
    /// Reports the start of a run of the monitor `slug`, expected every
    /// `interval_minutes`. A no-op unless reporting is enabled.
    pub fn start(slug: &'static str, interval_minutes: u64) -> Self {
        #[cfg(feature = "sentry")]
        {
            if enabled() {
                let id = sentry::protocol::Uuid::new_v4();
                send_checkin(slug, id, sentry::protocol::MonitorCheckInStatus::InProgress, None, Some(interval_minutes));
                return Self { run: Some((slug, id, std::time::Instant::now())) };
            }
            Self { run: None }
        }
        #[cfg(not(feature = "sentry"))]
        {
            let _ = (slug, interval_minutes);
            Self {}
        }
    }

    /// Reports how the run ended.
    pub fn finish(self, ok: bool) {
        #[cfg(feature = "sentry")]
        if let Some((slug, id, started)) = self.run {
            let status = if ok {
                sentry::protocol::MonitorCheckInStatus::Ok
            } else {
                sentry::protocol::MonitorCheckInStatus::Error
            };
            send_checkin(slug, id, status, Some(started.elapsed()), None);
        }
        #[cfg(not(feature = "sentry"))]
        let _ = ok;
    }
}

#[cfg(feature = "sentry")]
fn send_checkin(
    slug: &str,
    id: sentry::protocol::Uuid,
    status: sentry::protocol::MonitorCheckInStatus,
    duration: Option<Duration>,
    interval_minutes: Option<u64>,
) {
    use sentry::protocol::{MonitorCheckIn, MonitorConfig, MonitorSchedule, MonitorIntervalUnit};
    let Some(client) = sentry::Hub::current().client() else { return };
    let mut envelope = sentry::Envelope::new();
    envelope.add_item(MonitorCheckIn {
        check_in_id: id,
        monitor_slug: slug.to_owned(),
        status,
        environment: None,
        duration: duration.map(|d| d.as_secs_f64()),
        monitor_config: interval_minutes.map(|minutes| MonitorConfig {
            schedule: MonitorSchedule::Interval { value: minutes, unit: MonitorIntervalUnit::Minute },
            checkin_margin: Some(minutes.max(5)),
            max_runtime: Some(60),
            timezone: None,
            failure_issue_threshold: Some(1),
            recovery_threshold: Some(1),
        }),
    });
    client.send_envelope(envelope);
}

/// Starts the heartbeat monitor of a serving Hub: one check-in every
/// [`HEARTBEAT_INTERVAL`] while the process runs, so a missed check-in tells
/// an uptime monitor the Hub stopped. Does nothing unless reporting is enabled.
/// Must be called inside a Tokio runtime.
pub fn spawn_heartbeat() {
    if !enabled() {
        return;
    }
    tokio::spawn(async {
        loop {
            Job::start("hub-heartbeat", HEARTBEAT_INTERVAL.as_secs() / 60).finish(true);
            tokio::time::sleep(HEARTBEAT_INTERVAL).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bearer_tokens_addresses_and_coordinates_are_removed() {
        let text = "request from 192.168.1.20 with Authorization: Bearer abc.def at 51.50735,-0.12776 failed";
        let out = scrub_text(text);
        assert!(!out.contains("192.168"));
        assert!(!out.contains("abc.def"));
        let header = scrub_text("sent Authorization: Bearer secretvalue then more");
        assert!(!header.contains("secretvalue"));
        assert!(header.contains("then more"));
        assert!(!out.contains("51.50735"));
        assert!(!out.contains("0.12776"));
        assert!(out.contains("failed"));
    }

    #[test]
    fn sensitive_pairs_and_long_secrets_are_removed() {
        let out = scrub_text("token=abc123 latitude=51.5 refresh_token: x ok eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9abcdefghi");
        assert!(!out.contains("abc123"));
        assert!(!out.contains("51.5"));
        assert!(!out.contains("eyJhbGci"));
        assert!(out.contains("ok"));
    }

    #[test]
    fn every_known_leak_form_is_removed() {
        let cases: &[(&str, &[&str])] = &[
            ("password: hunter2", &["hunter2"]),
            ("Credentials { token: \"abc123\", password: \"hunter2\" }", &["abc123", "hunter2"]),
            ("{\"refresh_token\": \"short\"}", &["short"]),
            ("{\"refresh_token\":\"short\",\"b\":1}", &["short"]),
            ("http://192.168.1.20:4000/api?token=abc123", &["192.168", "abc123", "4000"]),
            ("postgres://recorder:hunter2@192.168.1.20:5432/recorder", &["hunter2", "192.168", "5432"]),
            ("Authorization=Bearer abc123", &["abc123"]),
            ("Authorization: Bearer abc123", &["abc123"]),
            ("addr=10.0.0.1:443", &["10.0.0.1"]),
            ("failed (https://hub.example.net/x?a=1&b=2#frag)", &["hub.example", "a=1", "b=2", "frag"]),
            ("connect to [::1]:8080 refused", &["::1"]),
            ("\u{201c}http://192.168.1.20/x\u{201d}", &["192.168"]),
            ("\u{e9}://x", &[]),
            ("\u{2192}https://10.0.0.1/a", &["10.0.0.1"]),
        ];
        for (input, gone) in cases {
            let out = scrub_text(input);
            for value in *gone {
                assert!(!out.contains(value), "{value:?} survived in {out:?} (from {input:?})");
            }
        }
        assert!(scrub_text("password: hunter2 and more").contains("and more"));
    }

    #[test]
    fn plain_text_passes_through() {
        assert_eq!(scrub_text("history refresh needs attention"), "history refresh needs attention");
    }

    #[cfg(feature = "sentry")]
    #[test]
    fn transactions_lose_host_and_span_secrets() {
        use sentry::protocol::{Span, Transaction, Value};
        let mut span = Span {
            description: Some("GET http://192.168.1.20:4000/api?token=abc123".into()),
            ..Span::default()
        };
        span.data.insert("addr".into(), Value::String("10.0.0.1:443".into()));
        span.data.insert("password".into(), Value::String("hunter2".into()));
        let mut transaction = Transaction { server_name: Some("my-laptop".into()), ..Transaction::default() };
        transaction.spans.push(span);
        client::scrub_transaction(&mut transaction);
        let json = serde_json::to_string(&transaction).unwrap();
        for leaked in ["my-laptop", "192.168", "abc123", "10.0.0.1", "hunter2"] {
            assert!(!json.contains(leaked), "{leaked} survived in {json}");
        }
        assert_eq!(transaction.server_name.as_deref(), Some("hub"));
    }

    #[test]
    fn stock_build_sends_nothing() {
        let _guard = init();
        #[cfg(not(feature = "sentry"))]
        assert!(!enabled());
        Job::start("test", 1).finish(true);
    }

    /// The reporting layers must compose with the subscriber the Hub installs
    /// without panicking (9 December 2026: on a plain `fmt::Subscriber` the
    /// per-layer filters panicked at start with "does not currently support filters").
    #[cfg(feature = "sentry")]
    #[test]
    fn reporting_layers_compose_with_the_installed_subscriber() {
        use tracing_subscriber::layer::SubscriberExt as _;
        let base = tracing_subscriber::registry()
            .with(tracing_subscriber::EnvFilter::new("info"))
            .with(tracing_subscriber::fmt::layer().with_writer(std::io::sink));
        tracing::subscriber::with_default(with_reporting(base), || {
            tracing::info_span!("refresh").in_scope(|| {
                tracing::info!("breadcrumb");
                tracing::error!("event");
            });
        });
    }
}
