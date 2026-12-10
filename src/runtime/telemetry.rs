// SPDX-License-Identifier: AGPL-3.0-only

//! Opt-in error reporting and Cron Monitor check-ins.
//!
//! Stock builds never contain a reporting client: everything here is a no-op
//! unless the Hub is built with the `sentry` cargo feature (off by default)
//! and, at run time, a DSN is configured in `TESATLAS_HUB_SENTRY_DSN`.
//! Even then only allow-listed data leaves the process: structured fields of
//! events, breadcrumbs and spans keep their value only when their name is in
//! [`SAFE_FIELDS`] (diagnostic codes, states, timings and the Hub's own pack
//! counts), and every free-text value that is kept (messages, error text) is
//! stripped of IP addresses, DNS names, paths, quoted values, long numbers,
//! tokens, bearer headers and coordinates by [`scrub_text`]. Recorder hosts,
//! ports, database names, car selection, row counts and vehicle ids are not
//! on the list, so they never reach an envelope.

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

/// The structured fields whose values may leave the process: diagnostic
/// codes, states and reasons, timings, attempt counters and the Hub's own pack
/// counts. Every other field (recorder host, port and database, DNS names,
/// paths, car selection, vehicle ids, row counts and any owner value) is
/// redacted. A field of an enclosing span arrives as `span_name:field` and is
/// judged by its field name. Text values that pass are still scrubbed.
pub const SAFE_FIELDS: &[&str] = &[
    // What went wrong and where the Hub is.
    "error",
    "error_type",
    "kind",
    "code",
    "class",
    "reason",
    "reason_class",
    "refusal",
    "outcome",
    "status",
    "http_status",
    "phase",
    "state",
    "step",
    "component",
    "operation",
    "attention",
    "auth_state",
    "auth_reason",
    "provider",
    "journal_mode",
    "schema_version",
    "prepare_schema_22",
    "gated",
    "configured",
    "running",
    "tls_configured",
    // Timings.
    "ms",
    "duration_ms",
    "duration_seconds",
    "elapsed_s",
    "commit_ms",
    "longest_commit_ms",
    "gate_held_ms",
    "reserve_ms",
    "backoff_ms",
    "delay_ms",
    "next_in_ms",
    "retry_in_s",
    "retry_seconds",
    "interval_seconds",
    "interval_minutes",
    "timeout_seconds",
    "wait_s",
    "outage_ms",
    "queue_lag_ms",
    // Attempts and the Hub's own pack bookkeeping.
    "connect_attempts",
    "subscribe_attempts",
    "transport_attempt",
    "consecutive_failures",
    "failures",
    "refusals",
    "refusal_streak",
    "packs",
    "pack_count",
    "before",
    "after",
    "limit",
    "head_sequence",
    "compacted_delta_packs",
    "replaced_delta_packs",
    // Attributes the tracing integration sets on every span.
    "sentry.tracing.target",
    "code.module.name",
    "code.line.number",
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

/// True when a structured field's value may leave the process (see
/// [`SAFE_FIELDS`]); `span:field` is judged by `field`.
pub fn is_safe_field(key: &str) -> bool {
    let field = key.rsplit_once(':').map_or(key, |(_, field)| field);
    SAFE_FIELDS.contains(&field)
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

/// A DNS name such as `recorder.home.arpa` (with an optional `:port`): two
/// or more labels and an alphabetic top label. File names (`x.sqlite`) match
/// too, which is fine: they are owner data as much as host names are.
fn looks_like_hostname(word: &str) -> bool {
    let word = word.trim_matches(|c: char| matches!(c, '(' | ')' | '[' | ']' | '{' | '}' | '<' | '>' | ',' | ';' | '"' | '\''));
    let word = word.trim_end_matches(['.', ':']);
    let word = match word.rsplit_once(':') {
        Some((host, port)) if !port.is_empty() && port.chars().all(|c| c.is_ascii_digit()) => host,
        _ => word,
    };
    let labels: Vec<&str> = word.split('.').collect();
    labels.len() >= 2
        && labels
            .iter()
            .all(|label| !label.is_empty() && label.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')))
        && labels
            .last()
            .is_some_and(|top| top.len() >= 2 && top.chars().all(|c| c.is_ascii_alphabetic()))
}

/// A file system path (`/home/x`, `~/x`, `a/b`, `C:\\x`): any word with a
/// path separator and something besides it.
fn looks_like_path(word: &str) -> bool {
    word.contains(['/', '\\']) && word.chars().any(|c| c.is_ascii_alphanumeric())
}

/// A bare number of four or more digits (a port, a row count, a timestamp).
fn looks_like_long_number(word: &str) -> bool {
    let word = word.trim_matches(|c: char| !c.is_ascii_alphanumeric());
    word.len() >= 4 && word.chars().all(|c| c.is_ascii_digit())
}

/// Replaces the content of every double-quoted span (ASCII or typographic)
/// with the redaction marker: quoted values in error text and `Debug` output
/// are names and values (a database name, a role, a path), never diagnostics.
fn redact_quoted(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        let close = match c {
            '"' => '"',
            '\u{201c}' => '\u{201d}',
            _ => {
                out.push(c);
                continue;
            }
        };
        // Find the closing quote, honouring backslash escapes.
        let mut inner = String::new();
        let mut closed = false;
        while let Some(next) = chars.next() {
            if next == '\\' {
                inner.push(next);
                if let Some(escaped) = chars.next() {
                    inner.push(escaped);
                }
                continue;
            }
            if next == close || (close == '"' && next == '\u{201d}') {
                closed = true;
                break;
            }
            inner.push(next);
        }
        out.push(c);
        if closed {
            if !inner.is_empty() {
                out.push_str(REDACTED);
            }
            out.push(close);
        } else {
            out.push_str(&inner);
        }
    }
    out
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

/// Removes bearer headers, secrets, IP addresses, DNS names, paths, quoted
/// values, numbers of four or more digits, coordinates, URL userinfo, hosts,
/// query values and values of sensitive `key=value` / `key: value` pairs
/// (also in JSON and Rust `Debug` output) from free text.
pub fn scrub_text(text: &str) -> String {
    let text = redact_quoted(text);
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
    if looks_like_secret(segment)
        || looks_like_address(segment)
        || looks_like_coordinate(segment)
        || looks_like_hostname(segment)
        || looks_like_path(segment)
        || looks_like_long_number(segment)
    {
        return REDACTED.to_owned();
    }
    let Some(split) = segment.find(['=', ':']) else {
        return segment.to_owned();
    };
    let (key, rest) = segment.split_at(split);
    let (separator, value) = rest.split_at(1);
    if looks_like_hostname(key) {
        return REDACTED.to_owned();
    }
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
    use super::{DSN_ENV, ENVIRONMENT_ENV, REDACTED, SERVER_NAME, is_safe_field, scrub_text};
    use sentry::protocol::{Breadcrumb, Context, Envelope, EnvelopeItem, Event, Transaction, Value};
    use sentry::transports::DefaultTransportFactory;
    use sentry::{Transport, TransportFactory, TransportOptions};
    use std::{borrow::Cow, collections::BTreeMap, sync::Arc, time::Duration};

    /// The tracing integration's context holding an event's fields.
    const FIELDS_CONTEXT: &str = "Rust Tracing Fields";
    /// The tracing integration's context holding an event's code location;
    /// only the module and line are kept (a dependency's file path is the
    /// build machine's).
    const LOCATION_CONTEXT: &str = "Rust Tracing Location";

    /// Keeps the value of an allow-listed field (text scrubbed) and redacts
    /// every other one.
    fn allow_map(map: &mut BTreeMap<String, Value>) {
        for (key, value) in map.iter_mut() {
            if is_safe_field(key) {
                allow_value(value);
            } else {
                *value = Value::String(REDACTED.into());
            }
        }
    }

    /// An allow-listed field's value: numbers, booleans and null pass, text is
    /// scrubbed, a list (an error chain) is judged item by item, and a nested
    /// object (owner data of unknown shape) is redacted.
    fn allow_value(value: &mut Value) {
        match value {
            Value::String(text) => *text = scrub_text(text),
            Value::Array(items) => items.iter_mut().for_each(|item| match item {
                Value::Array(_) | Value::Object(_) => *item = Value::String(REDACTED.into()),
                other => allow_value(other),
            }),
            Value::Object(_) => *value = Value::String(REDACTED.into()),
            Value::Null | Value::Bool(_) | Value::Number(_) => {}
        }
    }

    fn allow_tags(tags: &mut BTreeMap<String, String>) {
        for (key, value) in tags.iter_mut() {
            *value = if is_safe_field(key) { scrub_text(value) } else { REDACTED.into() };
        }
    }

    /// Keeps the operating system and runtime, the trace (its data
    /// allow-listed), the allow-listed tracing fields and the module and line
    /// of the code location; every other context goes.
    fn allow_contexts(contexts: &mut BTreeMap<String, Context>) {
        contexts.retain(|name, context| match context {
            Context::Os(_) | Context::Runtime(_) => true,
            Context::Trace(trace) => {
                if let Some(description) = trace.description.as_mut() {
                    *description = scrub_text(description);
                }
                allow_map(&mut trace.data);
                true
            }
            Context::Other(map) if name == FIELDS_CONTEXT => {
                allow_map(map);
                true
            }
            Context::Other(map) if name == LOCATION_CONTEXT => {
                map.retain(|key, value| matches!(key.as_str(), "module_path" | "line") && !value.is_object());
                map.values_mut().for_each(allow_value);
                true
            }
            _ => false,
        });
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
            // Format arguments are values, never diagnostics.
            entry.params.iter_mut().for_each(|param| *param = Value::String(REDACTED.into()));
        }
        for exception in event.exception.values.iter_mut() {
            if let Some(text) = exception.value.as_mut() {
                *text = scrub_text(text);
            }
            if let Some(mechanism) = exception.mechanism.as_mut() {
                if let Some(description) = mechanism.description.as_mut() {
                    *description = scrub_text(description);
                }
                allow_map(&mut mechanism.data);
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
        if let Some(culprit) = event.culprit.as_mut() {
            *culprit = scrub_text(culprit);
        }
        if let Some(transaction) = event.transaction.as_mut() {
            *transaction = scrub_text(transaction);
        }
        allow_map(&mut event.extra);
        allow_tags(&mut event.tags);
        allow_contexts(&mut event.contexts);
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
        allow_map(&mut transaction.extra);
        allow_tags(&mut transaction.tags);
        allow_contexts(&mut transaction.contexts);
        for span in transaction.spans.iter_mut() {
            if let Some(description) = span.description.as_mut() {
                *description = scrub_text(description);
            }
            allow_map(&mut span.data);
            allow_tags(&mut span.tags);
        }
    }

    /// Only events (scrubbed again: idempotent), transactions (scrubbed),
    /// cron check-ins (a fixed slug and status) and client reports (counts of
    /// dropped items) leave; sessions, attachments, logs and anything a later
    /// SDK adds are dropped.
    pub(super) fn clean_envelope(envelope: Envelope) -> Envelope {
        let mut cleaned = Envelope::new();
        for item in envelope.into_items() {
            match item {
                EnvelopeItem::Event(event) => {
                    if let Some(event) = scrub_event(*event) {
                        cleaned.add_item(EnvelopeItem::Event(Box::new(event)));
                    }
                }
                EnvelopeItem::Transaction(mut transaction) => {
                    scrub_transaction(&mut transaction);
                    cleaned.add_item(EnvelopeItem::Transaction(transaction));
                }
                item @ (EnvelopeItem::MonitorCheckIn(_) | EnvelopeItem::ClientReport(_)) => cleaned.add_item(item),
                _ => {}
            }
        }
        cleaned
    }

    pub(super) struct ScrubbingTransport(pub(super) Arc<dyn Transport>);

    impl Transport for ScrubbingTransport {
        fn send_envelope(&self, envelope: Envelope) {
            let cleaned = clean_envelope(envelope);
            if cleaned.items().next().is_some() {
                self.0.send_envelope(cleaned);
            }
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
        allow_map(&mut crumb.data);
        if let Some(category) = crumb.category.as_mut() {
            *category = scrub_text(category);
        }
        Some(crumb)
    }

    pub(super) fn init() -> Option<sentry::ClientInitGuard> {
        let dsn = std::env::var(DSN_ENV).ok()?;
        let environment = std::env::var(ENVIRONMENT_ENV)
            .ok()
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| "self-hosted".to_owned());
        Some(sentry::init(options(&dsn, environment)?))
    }

    /// The client options of an opted-in Hub: every outbound path (events,
    /// breadcrumbs, transactions and the transport itself) goes through the
    /// allow-list above.
    pub(super) fn options(dsn: &str, environment: String) -> Option<sentry::ClientOptions> {
        let dsn = dsn.trim();
        if dsn.is_empty() {
            return None;
        }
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
        Some(options)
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
    fn dns_names_paths_quoted_values_and_long_numbers_are_removed() {
        let cases: &[(&str, &[&str])] = &[
            ("connect to recorder.home.arpa:5432 refused", &["recorder.home", "5432"]),
            ("host=recorder.home.arpa database=household_history", &["recorder.home"]),
            ("database \"household_history\" does not exist", &["household_history"]),
            ("Db { name: \"household history\", rows: 4815162 }", &["household", "4815162"]),
            ("could not remove /home/alice/My Hub/imports/x.sqlite: denied", &["alice", "imports", "x.sqlite"]),
            ("C:\\Users\\alice\\hub", &["alice"]),
            ("counted 4815162 rows", &["4815162"]),
        ];
        for (input, gone) in cases {
            let out = scrub_text(input);
            for value in *gone {
                assert!(!out.contains(value), "{value:?} survived in {out:?} (from {input:?})");
            }
        }
        // Diagnostics stay readable: short numbers, versions and plain words.
        assert_eq!(scrub_text("packs 511 of 512 at 2.2"), "packs 511 of 512 at 2.2");
        assert_eq!(scrub_text("e.g. a read-only snapshot"), "e.g. a read-only snapshot");
    }

    #[test]
    fn only_allow_listed_fields_are_safe() {
        for field in ["error", "packs", "duration_ms", "reason", "refresh:phase"] {
            assert!(is_safe_field(field), "{field}");
        }
        for field in ["host", "port", "database", "selected_car_id", "total_rows", "vehicle_id", "path", "detail", "import:host"] {
            assert!(!is_safe_field(field), "{field}");
        }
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

    /// The reviewer's loopback probe (H1, 10 December 2026): an opted-in Hub
    /// with the installed subscriber and transport records an INFO breadcrumb
    /// with recorder details, car selection and a row count, a span with
    /// recorder details, then an ERROR whose text carries a DNS name, a quoted
    /// database name and a path. The envelopes the transport puts on the wire
    /// to a loopback receiver must hold none of the canaries.
    #[cfg(feature = "sentry")]
    #[test]
    fn the_outbound_envelope_holds_no_recorder_or_owner_value() {
        use std::io::{BufRead as _, BufReader, Read as _, Write as _};
        use std::sync::{Arc, Mutex};
        use tracing_subscriber::layer::SubscriberExt as _;

        const CANARIES: &[&str] = &[
            "canary-recorder",
            "canary_household",
            "canary-owner",
            "54329",
            "917263",
            "4815162",
            "0b5e55ed-canary",
        ];
        crate::crypto::install_default_provider();
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let captured = Arc::new(Mutex::new(Vec::<u8>::new()));
        let sink = captured.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let (mut length, mut chunked, mut gzip) = (0usize, false, false);
                loop {
                    let mut line = String::new();
                    if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                        break;
                    }
                    let lower = line.to_ascii_lowercase();
                    if let Some(value) = lower.strip_prefix("content-length:") {
                        length = value.trim().parse().unwrap_or(0);
                    }
                    chunked |= lower.starts_with("transfer-encoding:") && lower.contains("chunked");
                    gzip |= lower.starts_with("content-encoding:") && lower.contains("gzip");
                }
                let mut body = Vec::new();
                if chunked {
                    loop {
                        let mut size = String::new();
                        reader.read_line(&mut size).unwrap();
                        let size = usize::from_str_radix(size.trim(), 16).unwrap_or(0);
                        let mut chunk = vec![0; size + 2];
                        reader.read_exact(&mut chunk).unwrap();
                        if size == 0 {
                            break;
                        }
                        body.extend_from_slice(&chunk[..size]);
                    }
                } else {
                    body.resize(length, 0);
                    reader.read_exact(&mut body).unwrap();
                }
                if gzip {
                    let mut plain = Vec::new();
                    flate2::read::GzDecoder::new(&body[..]).read_to_end(&mut plain).unwrap();
                    body = plain;
                }
                sink.lock().unwrap().extend_from_slice(&body);
                let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
            }
        });

        let options = client::options(&format!("http://synthetic@127.0.0.1:{port}/1"), "test".into()).unwrap();
        let client = Arc::new(sentry::Client::from(options));
        let hub = Arc::new(sentry::Hub::new(Some(client.clone()), Arc::new(sentry::Scope::default())));
        sentry::Hub::run(hub, || {
            let subscriber = with_reporting(
                tracing_subscriber::registry()
                    .with(tracing_subscriber::EnvFilter::new("info"))
                    .with(tracing_subscriber::fmt::layer().with_writer(std::io::sink)),
            );
            tracing::subscriber::with_default(subscriber, || {
                tracing::info_span!("import", host = "canary-recorder.home.arpa", database = "canary_household", packs = 3u64)
                    .in_scope(|| {
                        tracing::info!(
                            host = "canary-recorder.home.arpa",
                            port = 54329u64,
                            database = "canary_household",
                            prepare_schema_22 = true,
                            "Source database import opening a read-only PostgreSQL snapshot"
                        );
                        tracing::info!(selected_car_id = 917263i64, total_rows = 4815162u64, duration_ms = 12u64, "counted source rows");
                        tracing::warn!(vehicle_id = "0b5e55ed-canary", packs = 511u64, "the sync history is full");
                        let error = "connect to canary-recorder.home.arpa:54329 for database \"canary_household\" \
                                     after removing /home/canary-owner/My Hub/stage failed";
                        tracing::error!(%error, "could not discard unpublished physical source stage");
                    });
            });
        });
        assert!(client.close(Some(std::time::Duration::from_secs(10))));
        let payload = String::from_utf8_lossy(&captured.lock().unwrap()).into_owned();
        assert!(payload.contains("could not discard unpublished physical source stage"), "no event captured: {payload}");
        assert!(payload.contains("\"transaction\""), "no transaction captured: {payload}");
        for canary in CANARIES {
            assert!(!payload.contains(canary), "{canary} reached the envelope: {payload}");
        }
        // The allow-listed diagnostics still arrive.
        assert!(payload.contains("prepare_schema_22") && payload.contains("511"), "{payload}");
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
