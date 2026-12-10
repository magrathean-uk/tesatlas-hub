// SPDX-License-Identifier: AGPL-3.0-only

//! Opt-in error reporting and Cron Monitor check-ins.
//!
//! Stock builds never contain a reporting client: everything here is a no-op
//! unless the Hub is built with the `sentry` cargo feature (off by default)
//! and, at run time, a DSN is configured in `TESATLAS_HUB_SENTRY_DSN`.
//!
//! Even then no free text from the program leaves the process. An event or a
//! breadcrumb carries its level, its timestamp and the static identity of its
//! call site (target, module and line) instead of its message; its fields keep
//! only integers, floats and booleans named in [`SAFE_FIELDS`] and text that is
//! exactly one of the diagnostic codes in [`KNOWN_CODES`]. Every other field,
//! formatted messages, error text and exception values are dropped, not
//! scrubbed. A span carries its static name and allow-listed numbers only.

use std::time::Duration;

/// The environment variable that opts a build with the `sentry` feature in.
pub const DSN_ENV: &str = "TESATLAS_HUB_SENTRY_DSN";
/// Optional environment name (default `self-hosted`).
pub const ENVIRONMENT_ENV: &str = "TESATLAS_HUB_SENTRY_ENVIRONMENT";

/// How often the serving Hub checks in to its heartbeat monitor.
pub const HEARTBEAT_INTERVAL: Duration = Duration::from_secs(5 * 60);

/// The structured fields whose values may leave the process: diagnostic
/// codes, states and reasons, timings, attempt counters and the Hub's own pack
/// counts. A number or boolean in one of them is sent; text only when it is one
/// of [`KNOWN_CODES`]. Every other field (recorder host, port and database,
/// DNS names, paths, car selection, vehicle ids, row counts, error text and any
/// owner value) is dropped. A field of an enclosing span arrives as
/// `span_name:field` and is judged by its field name.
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
    // The line number the tracing integration sets on every span.
    "code.line.number",
];

/// The only text values that may leave the process, each a fixed diagnostic
/// code the Hub logs in an allow-listed field: states, outcomes, phases,
/// history refresh reasons, collector classes, providers, SQLite journal
/// modes and `std::io::ErrorKind` names. Any other text is dropped.
pub const KNOWN_CODES: &[&str] = &[
    // States and outcomes.
    "ok", "failed", "running", "completed", "incomplete", "pending", "none", "unknown", "starting", "complete",
    "ready", "degraded", "stopped", "skipped", "refused", "timed_out", "needs_attention", "current",
    // Phases.
    "counting", "metadata", "related_positions", "positions", "charges", "finalising", "lifetime_lock",
    // History refresh reasons.
    "access_refused", "saved_source_invalid", "password_unreadable", "cursor_key_unavailable",
    "clock_unavailable", "different_history", "no_stored_checkpoint", "checkpoint_unavailable",
    "history_too_large", "too_many_changes", "basis_changed", "refresh_timed_out", "source_refused",
    "insufficient_free_space", "sync_packs_behind", "rebuild_crashed", "import_failed",
    // Collector classes, operations and providers.
    "store", "post_clear_scrub", "Legacy", "Fleet", "legacy", "fleet",
    // SQLite journal modes.
    "wal", "delete", "truncate", "persist", "memory", "off",
    // std::io::ErrorKind.
    "NotFound", "PermissionDenied", "AlreadyExists", "WouldBlock", "InvalidInput", "InvalidData", "TimedOut",
    "WriteZero", "Interrupted", "Unsupported", "UnexpectedEof", "OutOfMemory", "StorageFull",
    "ReadOnlyFilesystem", "ResourceBusy", "BrokenPipe", "ConnectionRefused", "ConnectionReset",
    "ConnectionAborted", "NotConnected", "AddrInUse", "AddrNotAvailable", "Other",
];

/// Fixed host name on every event and transaction, so the machine name never leaves.
#[cfg(feature = "sentry")]
const SERVER_NAME: &str = "hub";

/// True when a structured field's value may leave the process (see
/// [`SAFE_FIELDS`]); `span:field` is judged by `field`.
pub fn is_safe_field(key: &str) -> bool {
    let field = key.rsplit_once(':').map_or(key, |(_, field)| field);
    SAFE_FIELDS.contains(&field)
}

/// True when `text` is one of the fixed [`KNOWN_CODES`].
pub fn is_known_code(text: &str) -> bool {
    KNOWN_CODES.contains(&text)
}

/// True for the static identity of a call site (`tesatlas_hub::runtime:42`,
/// `collector.decision`): a short run of identifier characters, colons, dots
/// and dashes. No message, path or quoted value has that shape once it holds a
/// space, a slash or a quote, so anything else is dropped.
pub fn is_callsite_identity(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= 160
        && text.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | ':' | '.' | '-'))
}

#[cfg(feature = "sentry")]
mod client {
    use super::{DSN_ENV, ENVIRONMENT_ENV, SERVER_NAME, is_callsite_identity, is_known_code, is_safe_field};
    use sentry::protocol::{Breadcrumb, Context, Envelope, EnvelopeItem, Event, Transaction, Value};
    use sentry::transports::DefaultTransportFactory;
    use sentry::{Transport, TransportFactory, TransportOptions};
    use std::{borrow::Cow, collections::BTreeMap, sync::Arc, time::Duration};
    use tracing::field::{Field, Visit};

    /// An event or span field that may leave the process: an allow-listed
    /// name with a number, a boolean or a known code.
    fn keeps(key: &str, value: &Value) -> bool {
        is_safe_field(key)
            && match value {
                Value::Bool(_) | Value::Number(_) => true,
                Value::String(text) => is_known_code(text),
                _ => false,
            }
    }

    /// A span field that may leave the process: an allow-listed number.
    fn keeps_number(key: &str, value: &Value) -> bool {
        is_safe_field(key) && matches!(value, Value::Bool(_) | Value::Number(_))
    }

    fn keep_identity(text: &mut Option<String>) {
        if text.as_deref().is_some_and(|text| !is_callsite_identity(text)) {
            *text = None;
        }
    }

    /// Records only what [`keeps`] lets through. `Debug` and `Display` values
    /// of an allow-listed field are formatted and kept only when the result is
    /// a known code; error values and every other field are never read.
    #[derive(Default)]
    pub(super) struct Fields(pub(super) BTreeMap<String, Value>);

    impl Fields {
        fn keep(&mut self, field: &Field, value: Value) {
            if keeps(field.name(), &value) {
                self.0.insert(field.name().to_owned(), value);
            }
        }
    }

    impl Visit for Fields {
        fn record_i64(&mut self, field: &Field, value: i64) {
            self.keep(field, value.into());
        }

        fn record_u64(&mut self, field: &Field, value: u64) {
            self.keep(field, value.into());
        }

        fn record_f64(&mut self, field: &Field, value: f64) {
            self.keep(field, value.into());
        }

        fn record_bool(&mut self, field: &Field, value: bool) {
            self.keep(field, value.into());
        }

        fn record_str(&mut self, field: &Field, value: &str) {
            if is_safe_field(field.name()) && is_known_code(value) {
                self.0.insert(field.name().to_owned(), value.into());
            }
        }

        fn record_error(&mut self, _field: &Field, _value: &(dyn std::error::Error + 'static)) {}

        fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
            if is_safe_field(field.name()) {
                let text = format!("{value:?}");
                if is_known_code(&text) {
                    self.0.insert(field.name().to_owned(), text.into());
                }
            }
        }
    }

    /// The static identity of a call site: its module and line (the target
    /// when it has no module), never a file path of the build machine.
    pub(super) fn callsite_identity(metadata: &tracing::Metadata<'_>) -> String {
        let place = metadata.module_path().unwrap_or_else(|| metadata.target());
        match metadata.line() {
            Some(line) => format!("{place}:{line}"),
            None => place.to_owned(),
        }
    }

    fn sentry_level(level: tracing::Level) -> sentry::Level {
        match level {
            tracing::Level::ERROR => sentry::Level::Error,
            tracing::Level::WARN => sentry::Level::Warning,
            tracing::Level::INFO => sentry::Level::Info,
            _ => sentry::Level::Debug,
        }
    }

    /// Turns errors into events and the other levels into breadcrumbs, built
    /// from the call site's static metadata and the fields [`Fields`] keeps.
    /// The message, error values and enclosing spans' fields are never read.
    pub(super) struct CallsiteLayer;

    impl<S: tracing::Subscriber> tracing_subscriber::Layer<S> for CallsiteLayer {
        fn on_event(&self, event: &tracing::Event<'_>, _ctx: tracing_subscriber::layer::Context<'_, S>) {
            let metadata = event.metadata();
            let mut fields = Fields::default();
            event.record(&mut fields);
            let level = sentry_level(*metadata.level());
            let identity = callsite_identity(metadata);
            if *metadata.level() == tracing::Level::ERROR {
                sentry::capture_event(Event {
                    logger: Some(metadata.target().to_owned()),
                    level,
                    message: Some(identity),
                    extra: fields.0,
                    ..Default::default()
                });
            } else {
                sentry::add_breadcrumb(Breadcrumb {
                    ty: "log".into(),
                    category: Some(metadata.target().to_owned()),
                    level,
                    message: Some(identity),
                    data: fields.0,
                    ..Default::default()
                });
            }
        }
    }

    /// Keeps the operating system, the runtime and the trace (its numbers
    /// only); every other context (the tracing fields and location among
    /// them) goes.
    fn allow_contexts(contexts: &mut BTreeMap<String, Context>) {
        contexts.retain(|_, context| match context {
            Context::Os(_) | Context::Runtime(_) => true,
            Context::Trace(trace) => {
                keep_identity(&mut trace.op);
                keep_identity(&mut trace.description);
                trace.data.retain(|key, value| keeps_number(key, value));
                true
            }
            _ => false,
        });
    }

    fn allow_tags(tags: &mut BTreeMap<String, String>) {
        tags.retain(|key, value| is_safe_field(key) && is_known_code(value));
    }

    /// The last line of defence before an event leaves: whatever produced it
    /// (the call-site layer, a panic, a later integration), no free text
    /// survives. A message is kept only when it is a call-site identity;
    /// exception values, log entries and culprits go.
    pub(super) fn scrub_event(mut event: Event<'static>) -> Option<Event<'static>> {
        event.user = None;
        event.request = None;
        event.server_name = Some(Cow::Borrowed(SERVER_NAME));
        event.modules.clear();
        event.logentry = None;
        event.culprit = None;
        keep_identity(&mut event.message);
        keep_identity(&mut event.logger);
        keep_identity(&mut event.transaction);
        for exception in event.exception.values.iter_mut() {
            exception.value = None;
            if exception.ty != "panic" {
                exception.ty = "error".into();
            }
            keep_identity(&mut exception.module);
            if let Some(mechanism) = exception.mechanism.as_mut() {
                mechanism.description = None;
                mechanism.help_link = None;
                mechanism.data.clear();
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
            thread.name = None;
            thread.stacktrace.iter_mut().flat_map(|s| s.frames.iter_mut()).for_each(|frame| {
                frame.vars.clear();
                frame.abs_path = None;
            });
        }
        event.extra.retain(|key, value| keeps(key, value));
        allow_tags(&mut event.tags);
        allow_contexts(&mut event.contexts);
        event.breadcrumbs.values = std::mem::take(&mut event.breadcrumbs.values)
            .into_iter()
            .filter_map(scrub_breadcrumb)
            .collect();
        Some(event)
    }

    /// Transactions are sent straight to the transport and never pass
    /// `before_send`, so they are cleaned here instead: names, operations and
    /// descriptions only when they are static identities, numbers only.
    pub(super) fn scrub_transaction(transaction: &mut Transaction<'static>) {
        transaction.user = None;
        transaction.request = None;
        transaction.server_name = Some(Cow::Borrowed(SERVER_NAME));
        if transaction.name.as_deref().is_some_and(|name| !is_callsite_identity(name)) {
            transaction.name = Some("span".into());
        }
        transaction.extra.retain(|key, value| keeps_number(key, value));
        allow_tags(&mut transaction.tags);
        allow_contexts(&mut transaction.contexts);
        for span in transaction.spans.iter_mut() {
            keep_identity(&mut span.op);
            keep_identity(&mut span.description);
            span.data.retain(|key, value| keeps_number(key, value));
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
        keep_identity(&mut crumb.message);
        keep_identity(&mut crumb.category);
        crumb.data.retain(|key, value| keeps(key, value));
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

/// Errors become events, warnings and info breadcrumbs (both through
/// [`client::CallsiteLayer`]), info spans are traced.
#[cfg(feature = "sentry")]
fn with_reporting<S>(subscriber: S) -> impl tracing::Subscriber + Send + Sync + 'static
where
    S: tracing::Subscriber + for<'a> tracing_subscriber::registry::LookupSpan<'a> + Send + Sync + 'static,
{
    use sentry::integrations::tracing::SpanLayer;
    use tracing_subscriber::{Layer as _, filter::LevelFilter, layer::SubscriberExt as _};
    subscriber
        .with(client::CallsiteLayer.with_filter(LevelFilter::INFO))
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
    fn only_allow_listed_fields_are_safe() {
        for field in ["error", "packs", "duration_ms", "reason", "refresh:phase"] {
            assert!(is_safe_field(field), "{field}");
        }
        for field in ["host", "port", "database", "selected_car_id", "total_rows", "vehicle_id", "path", "detail", "import:host"] {
            assert!(!is_safe_field(field), "{field}");
        }
    }

    #[test]
    fn only_call_site_identities_and_known_codes_pass() {
        for text in ["tesatlas_hub::runtime::telemetry:42", "collector.decision", "import"] {
            assert!(is_callsite_identity(text), "{text}");
        }
        for text in [
            "",
            "could not remove /home/alice/Private Archive/x",
            "Private r2SpacedStageCanary Archive",
            "\"quoted\"",
            "a/b",
            "C:\\Users",
        ] {
            assert!(!is_callsite_identity(text), "{text}");
        }
        assert!(is_known_code("too_many_changes") && is_known_code("NotFound"));
        assert!(!is_known_code("too many changes") && !is_known_code("/home/alice"));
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
        for leaked in ["my-laptop", "192.168", "abc123", "10.0.0.1", "hunter2", "token"] {
            assert!(!json.contains(leaked), "{leaked} survived in {json}");
        }
        assert_eq!(transaction.server_name.as_deref(), Some("hub"));
    }

    /// The reviewer's loopback probes (H1, 10 December 2026): an opted-in Hub
    /// with the installed subscriber and transport records INFO and WARN
    /// breadcrumbs with recorder details, car selection, a row count and free
    /// text in allow-listed fields, a span with recorder details, a spaced path
    /// and an `error` field, then ERRORs whose messages and `error` fields hold
    /// quoted and unquoted multi-word values and a private stage path with a
    /// space in a directory name (the real stage error type). The envelopes the
    /// transport puts on the wire to a loopback receiver must hold none of the
    /// canaries.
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
            "r2SpacedStageCanary",
            "MsgUnquotedCanary",
            "MsgQuotedCanary",
            "ErrFieldCanary",
            "ErrorChainCanary",
            "SpanUnquotedCanary",
            "SpanQuotedCanary",
            "SpanErrorCanary",
            "ReasonTextCanary",
            "Rust Tracing Fields",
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
                tracing::info_span!(
                    "import",
                    host = "canary-recorder.home.arpa",
                    database = "canary_household",
                    packs = 3u64,
                    path = "/home/alice/Span SpanUnquotedCanary Dir/x.sqlite",
                    detail = %"\"quoted SpanQuotedCanary words\"",
                    error = %"stage under /home/alice/Private SpanErrorCanary Archive failed",
                )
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
                    tracing::warn!(reason = "free ReasonTextCanary words", status = "failed", "Hub pack reconciliation");
                    tracing::warn!("stage at /home/alice/Private MsgUnquotedCanary Archive failed: \"quoted MsgQuotedCanary value\"");
                    tracing::warn!(
                        "removing {} failed: {:?}",
                        "/home/alice/Private MsgUnquotedCanary Archive",
                        "quoted MsgQuotedCanary value"
                    );
                    let stage = crate::import::source_db::stage::SourceDbStageError::RemoveStage {
                        path: "/home/alice/Private r2SpacedStageCanary Archive/imports/synthetic.sqlite".into(),
                        source: std::io::Error::from(std::io::ErrorKind::PermissionDenied),
                    };
                    // The history-refresh warning shape, then the stage cleanup error shape.
                    tracing::warn!(
                        reason = "too_many_changes",
                        error = %stage,
                        retry_in_s = 60u64,
                        "history refresh needs attention; the published history is unchanged"
                    );
                    tracing::error!(error = %stage, "could not discard unpublished physical source stage");
                    let chained = std::io::Error::other("remove /home/alice/Private ErrorChainCanary Archive/imports failed");
                    tracing::error!(error = &chained as &(dyn std::error::Error + 'static), "stage cleanup failed");
                    tracing::error!(error = "ErrFieldCanary multi word text", "plain error field");
                    let error = "connect to canary-recorder.home.arpa:54329 for database \"canary_household\" \
                                 after removing /home/canary-owner/My Hub/stage failed";
                    tracing::error!(%error, "could not open \"quoted MsgQuotedCanary name\" at /home/alice/Private MsgUnquotedCanary Archive");
                    });
            });
        });
        assert!(client.close(Some(std::time::Duration::from_secs(10))));
        let payload = String::from_utf8_lossy(&captured.lock().unwrap()).into_owned();
        // Events and breadcrumbs name their call site instead of their message.
        assert!(payload.contains("\"tesatlas_hub::runtime::telemetry::tests:"), "no call-site identity: {payload}");
        assert!(payload.contains("{\"type\":\"event\""), "no event captured: {payload}");
        assert!(!payload.contains("could not discard"), "an event message left: {payload}");
        assert!(payload.contains("\"transaction\""), "no transaction captured: {payload}");
        for canary in CANARIES {
            assert!(!payload.contains(canary), "{canary} reached the envelope: {payload}");
        }
        // The allow-listed diagnostics still arrive.
        assert!(payload.contains("prepare_schema_22") && payload.contains("511"), "{payload}");
        assert!(payload.contains("\"too_many_changes\"") && payload.contains("\"failed\""), "{payload}");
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
