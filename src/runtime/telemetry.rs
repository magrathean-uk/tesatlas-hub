// SPDX-License-Identifier: AGPL-3.0-only

//! Opt-in error reporting and Cron Monitor check-ins.
//!
//! Stock builds never contain a reporting client: everything here is a no-op
//! unless the Hub is built with the `sentry` cargo feature (off by default)
//! and, at run time, a DSN is configured in `TESATLAS_HUB_SENTRY_DSN`.
//!
//! Even then the Hub sends error events and check-ins only, never traces or
//! spans, and nothing the SDK assembled is passed on. Each event is rebuilt
//! with a fixed shape from the Hub's own record of it, made from static
//! tracing metadata: level, timestamp, release, environment, the fixed host
//! name, the call site's module and line and its target, a panic's type, the
//! stack frames (function, module, file name and line) and the fields named in
//! [`SAFE_FIELDS`] under exactly those keys, holding a number, a boolean or one
//! of the diagnostic codes in [`KNOWN_CODES`]. Messages, error text, span
//! names, contexts (the operating system and runtime among them), tags, extra
//! keys, users and anything else an SDK caller supplies never leave.

use std::time::Duration;

/// The environment variable that opts a build with the `sentry` feature in.
pub const DSN_ENV: &str = "TESATLAS_HUB_SENTRY_DSN";
/// Optional environment name (default `self-hosted`).
pub const ENVIRONMENT_ENV: &str = "TESATLAS_HUB_SENTRY_ENVIRONMENT";

/// How often the serving Hub checks in to its heartbeat monitor.
pub const HEARTBEAT_INTERVAL: Duration = Duration::from_secs(5 * 60);

/// The Cron Monitors the Hub checks in to; a check-in for any other slug is dropped.
pub const MONITOR_SLUGS: &[&str] = &["history-refresh", "hub-heartbeat", "hub-test-checkin"];

/// The structured fields whose values may leave the process: diagnostic
/// codes, states and reasons, timings, attempt counters and the Hub's own pack
/// counts. A number or boolean in one of them is sent; text only when it is one
/// of [`KNOWN_CODES`]. Every other field (recorder host, port and database,
/// DNS names, paths, car selection, vehicle ids, row counts, error text and any
/// owner value) is dropped. Only these exact keys pass: a prefixed or
/// otherwise extended key is dropped too.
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
    "source_tls_declined", "source_schema_unsupported", "insufficient_free_space", "working_file_limit", "sync_packs_behind", "rebuild_crashed", "import_failed",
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

/// Fixed host name on every event, so the machine name never leaves.
#[cfg(feature = "sentry")]
const SERVER_NAME: &str = "hub";

/// The static key of an allow-listed field (see [`SAFE_FIELDS`]): exactly one
/// of the listed names, never a prefixed or extended form of one.
pub fn safe_field(key: &str) -> Option<&'static str> {
    SAFE_FIELDS.iter().copied().find(|field| *field == key)
}

/// True when a structured field's value may leave the process.
pub fn is_safe_field(key: &str) -> bool {
    safe_field(key).is_some()
}

/// The static form of a fixed diagnostic code (see [`KNOWN_CODES`]).
pub fn known_code(text: &str) -> Option<&'static str> {
    KNOWN_CODES.iter().copied().find(|code| *code == text)
}

/// True when `text` is one of the fixed [`KNOWN_CODES`].
pub fn is_known_code(text: &str) -> bool {
    known_code(text).is_some()
}

#[cfg(feature = "sentry")]
mod client {
    use super::{DSN_ENV, ENVIRONMENT_ENV, MONITOR_SLUGS, SERVER_NAME, known_code, safe_field};
    use sentry::protocol::{
        Breadcrumb, Envelope, EnvelopeItem, Event, Exception, Frame, Map, Mechanism, MonitorCheckIn, MonitorConfig,
        MonitorSchedule, Stacktrace, Value,
    };
    use sentry::transports::DefaultTransportFactory;
    use sentry::{Transport, TransportFactory, TransportOptions};
    use std::cell::RefCell;
    use std::collections::BTreeSet;
    use std::sync::{Arc, Mutex, PoisonError};
    use std::{borrow::Cow, time::Duration};
    use tracing::field::{Field, Visit};

    const RELEASE: &str = env!("CARGO_PKG_VERSION");

    /// What the Hub itself reports: a call site's static identity and target
    /// (none for a panic), allow-listed fields and the stack. Built only by
    /// [`CallsiteLayer`] and the panic hook, never from an SDK event.
    pub(super) struct Report {
        level: sentry::Level,
        site: Option<(String, &'static str)>,
        fields: Map<String, Value>,
        frames: Vec<Frame>,
        panic: bool,
    }

    // The SDK calls `before_send`, `before_breadcrumb` and the transport
    // synchronously on the thread that captured, so a record handed over in a
    // thread-local slot is the provenance check: an event or breadcrumb with no
    // record of the Hub's own behind it (a direct SDK call, an event processor,
    // a later integration) is dropped, and what is sent is rebuilt from the
    // record, not from what the SDK assembled.
    thread_local! {
        static PENDING_EVENT: RefCell<Option<Report>> = const { RefCell::new(None) };
        static PENDING_BREADCRUMB: RefCell<Option<Breadcrumb>> = const { RefCell::new(None) };
        static APPROVED_EVENT: RefCell<Option<Event<'static>>> = const { RefCell::new(None) };
    }

    /// Call-site identities and targets seen from static tracing metadata. A
    /// breadcrumb on an outgoing event keeps its message and category only when
    /// both are in here, whatever put it on the scope.
    static SITES: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

    fn register_site(identity: &str, target: &str) {
        let mut sites = SITES.lock().unwrap_or_else(PoisonError::into_inner);
        for site in [identity, target] {
            if !sites.contains(site) {
                sites.insert(site.to_owned());
            }
        }
    }

    fn is_site(text: &str) -> bool {
        SITES.lock().unwrap_or_else(PoisonError::into_inner).contains(text)
    }

    /// An allow-listed field rebuilt under its static key: a number, a boolean
    /// or a known code, nothing else.
    fn fixed_field(key: &str, value: &Value) -> Option<(String, Value)> {
        let key = safe_field(key)?;
        let value = match value {
            Value::Bool(flag) => Value::Bool(*flag),
            Value::Number(number) => Value::Number(number.clone()),
            Value::String(text) => Value::from(known_code(text)?),
            _ => return None,
        };
        Some((key.to_owned(), value))
    }

    fn fixed_fields(fields: &Map<String, Value>) -> Map<String, Value> {
        fields.iter().filter_map(|(key, value)| fixed_field(key, value)).collect()
    }

    /// Records only allow-listed fields under their static keys. `Debug` and
    /// `Display` values of an allow-listed field are formatted and kept only
    /// when the result is a known code; error values and every other field are
    /// never read.
    #[derive(Default)]
    pub(super) struct Fields(pub(super) Map<String, Value>);

    impl Fields {
        fn keep(&mut self, field: &Field, value: Value) {
            if let Some((key, value)) = fixed_field(field.name(), &value) {
                self.0.insert(key, value);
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
            if safe_field(field.name()).is_some() && known_code(value).is_some() {
                self.keep(field, value.into());
            }
        }

        fn record_error(&mut self, _field: &Field, _value: &(dyn std::error::Error + 'static)) {}

        fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
            if safe_field(field.name()).is_some() {
                let text = format!("{value:?}");
                if known_code(&text).is_some() {
                    self.keep(field, text.into());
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

    /// A stack frame rebuilt from function, module, file name (never its
    /// directory) and line; addresses, paths, source lines and variables go.
    fn fixed_frame(frame: &Frame) -> Frame {
        Frame {
            function: frame.function.clone(),
            module: frame.module.clone(),
            filename: frame
                .filename
                .as_deref()
                .map(|path| path.rsplit(['/', '\\']).next().unwrap_or_default().to_owned()),
            lineno: frame.lineno,
            ..Frame::default()
        }
    }

    fn current_frames() -> Vec<Frame> {
        sentry::integrations::backtrace::current_stacktrace()
            .map(|stack| stack.frames.iter().map(fixed_frame).collect())
            .unwrap_or_default()
    }

    /// Hands `report` to `before_send` through the slot and captures an empty
    /// event for it. Nested reports on the same thread are skipped.
    fn capture(report: Report) {
        let level = report.level;
        let busy = PENDING_EVENT.with(|slot| {
            let mut slot = slot.borrow_mut();
            let busy = slot.is_some();
            if !busy {
                *slot = Some(report);
            }
            busy
        });
        if busy {
            return;
        }
        sentry::capture_event(Event { level, ..Event::default() });
        PENDING_EVENT.with(|slot| slot.borrow_mut().take());
        APPROVED_EVENT.with(|slot| slot.borrow_mut().take());
    }

    fn add_breadcrumb(breadcrumb: Breadcrumb) {
        PENDING_BREADCRUMB.with(|slot| *slot.borrow_mut() = Some(breadcrumb));
        sentry::add_breadcrumb(Breadcrumb::default());
        PENDING_BREADCRUMB.with(|slot| slot.borrow_mut().take());
    }

    /// Turns errors into events and the other levels into breadcrumbs, built
    /// from the call site's static metadata and the fields [`Fields`] keeps.
    /// The message, error values and enclosing spans are never read.
    pub(super) struct CallsiteLayer;

    impl<S: tracing::Subscriber> tracing_subscriber::Layer<S> for CallsiteLayer {
        fn on_event(&self, event: &tracing::Event<'_>, _ctx: tracing_subscriber::layer::Context<'_, S>) {
            if PENDING_EVENT.with(|slot| slot.borrow().is_some()) {
                return;
            }
            let metadata = event.metadata();
            let mut fields = Fields::default();
            event.record(&mut fields);
            let level = sentry_level(*metadata.level());
            let identity = callsite_identity(metadata);
            let target = metadata.target();
            register_site(&identity, target);
            if *metadata.level() == tracing::Level::ERROR {
                capture(Report { level, site: Some((identity, target)), fields: fields.0, frames: current_frames(), panic: false });
            } else {
                add_breadcrumb(Breadcrumb {
                    ty: "log".into(),
                    category: Some(target.to_owned()),
                    level,
                    message: Some(identity),
                    data: fields.0,
                    ..Breadcrumb::default()
                });
            }
        }
    }

    /// Reports a panic by type and stack only: its payload and location text
    /// are never read.
    pub(super) fn report_panic() {
        capture(Report { level: sentry::Level::Fatal, site: None, fields: Map::new(), frames: current_frames(), panic: true });
        if let Some(client) = sentry::Hub::current().client() {
            client.flush(None);
        }
    }

    /// Replaces the SDK's panic integration, which would send the payload.
    pub(super) fn install_panic_hook() {
        let next = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            report_panic();
            next(info);
        }));
    }

    /// `before_breadcrumb`: whatever the SDK was handed, only the breadcrumb
    /// [`CallsiteLayer`] built on this thread is kept.
    pub(super) fn fixed_breadcrumb(_offered: Breadcrumb) -> Option<Breadcrumb> {
        PENDING_BREADCRUMB.with(|slot| slot.borrow_mut().take())
    }

    /// A breadcrumb on an outgoing event, rebuilt: message and category only
    /// when both are call-site identities seen from static metadata.
    fn recheck_breadcrumb(breadcrumb: &Breadcrumb) -> Option<Breadcrumb> {
        let message = breadcrumb.message.as_deref().filter(|text| is_site(text))?;
        let category = breadcrumb.category.as_deref().filter(|text| is_site(text))?;
        Some(Breadcrumb {
            timestamp: breadcrumb.timestamp,
            ty: "log".into(),
            category: Some(category.to_owned()),
            level: breadcrumb.level,
            message: Some(message.to_owned()),
            data: fixed_fields(&breadcrumb.data),
        })
    }

    /// `before_send`: drops an event the Hub did not report itself and builds
    /// the one it did from its record. Of the SDK's event only the id, the
    /// timestamp and the (rebuilt) breadcrumbs are used.
    pub(super) fn fixed_event(offered: Event<'static>, environment: &str) -> Option<Event<'static>> {
        let report = PENDING_EVENT.with(|slot| slot.borrow_mut().take())?;
        let (message, logger) = match report.site {
            Some((identity, target)) => (Some(identity), Some(target.to_owned())),
            None => (None, None),
        };
        let stacktrace = (!report.frames.is_empty()).then(|| Stacktrace { frames: report.frames, ..Stacktrace::default() });
        let (exception, stacktrace) = if report.panic {
            let panic = Exception {
                ty: "panic".into(),
                mechanism: Some(Mechanism { ty: "panic".into(), handled: Some(false), ..Mechanism::default() }),
                stacktrace,
                ..Exception::default()
            };
            (vec![panic], None)
        } else {
            (Vec::new(), stacktrace)
        };
        let event = Event {
            event_id: offered.event_id,
            level: report.level,
            timestamp: offered.timestamp,
            platform: Cow::Borrowed("native"),
            server_name: Some(Cow::Borrowed(SERVER_NAME)),
            release: Some(Cow::Borrowed(RELEASE)),
            environment: Some(Cow::Owned(environment.to_owned())),
            message,
            logger,
            exception: exception.into(),
            stacktrace,
            extra: report.fields,
            breadcrumbs: offered.breadcrumbs.values.iter().filter_map(recheck_breadcrumb).collect::<Vec<_>>().into(),
            ..Event::default()
        };
        APPROVED_EVENT.with(|slot| *slot.borrow_mut() = Some(event.clone()));
        Some(event)
    }

    /// A check-in rebuilt for a known monitor: id, status, duration and an
    /// interval schedule.
    fn fixed_check_in(check_in: &MonitorCheckIn) -> Option<MonitorCheckIn> {
        let slug = MONITOR_SLUGS.iter().find(|slug| **slug == check_in.monitor_slug)?;
        let monitor_config = check_in.monitor_config.as_ref().and_then(|config| match config.schedule {
            MonitorSchedule::Interval { value, unit } => Some(MonitorConfig {
                schedule: MonitorSchedule::Interval { value, unit },
                checkin_margin: config.checkin_margin,
                max_runtime: config.max_runtime,
                timezone: None,
                failure_issue_threshold: config.failure_issue_threshold,
                recovery_threshold: config.recovery_threshold,
            }),
            _ => None,
        });
        Some(MonitorCheckIn {
            check_in_id: check_in.check_in_id,
            monitor_slug: (*slug).to_owned(),
            status: check_in.status,
            environment: None,
            duration: check_in.duration,
            monitor_config,
        })
    }

    /// The transport boundary: an event leaves only as the one `before_send`
    /// built on this thread for the same id, a check-in only rebuilt for a
    /// known monitor, client reports (counts of dropped items) as they are.
    /// Transactions, spans, sessions, attachments, logs, envelope headers and
    /// anything a later SDK adds are dropped.
    pub(super) fn fixed_envelope(envelope: Envelope) -> Envelope {
        let mut fixed = Envelope::new();
        for item in envelope.into_items() {
            match item {
                EnvelopeItem::Event(event) => {
                    let approved = APPROVED_EVENT.with(|slot| slot.borrow_mut().take());
                    if let Some(approved) = approved.filter(|approved| approved.event_id == event.event_id) {
                        fixed.add_item(approved);
                    }
                }
                EnvelopeItem::MonitorCheckIn(check_in) => {
                    if let Some(check_in) = fixed_check_in(&check_in) {
                        fixed.add_item(check_in);
                    }
                }
                item @ EnvelopeItem::ClientReport(_) => fixed.add_item(item),
                _ => {}
            }
        }
        fixed
    }

    pub(super) struct FixedShapeTransport(pub(super) Arc<dyn Transport>);

    impl Transport for FixedShapeTransport {
        fn send_envelope(&self, envelope: Envelope) {
            let fixed = fixed_envelope(envelope);
            if fixed.items().next().is_some() {
                self.0.send_envelope(fixed);
            }
        }

        fn flush(&self, timeout: Duration) -> bool {
            self.0.flush(timeout)
        }

        fn shutdown(&self, timeout: Duration) -> bool {
            self.0.shutdown(timeout)
        }
    }

    struct FixedShapeTransportFactory;

    impl TransportFactory for FixedShapeTransportFactory {
        fn create_transport_with_options(&self, options: TransportOptions) -> Arc<dyn Transport> {
            Arc::new(FixedShapeTransport(DefaultTransportFactory.create_transport_with_options(options)))
        }
    }

    pub(super) fn init() -> Option<sentry::ClientInitGuard> {
        let dsn = std::env::var(DSN_ENV).ok()?;
        let environment = std::env::var(ENVIRONMENT_ENV)
            .ok()
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| "self-hosted".to_owned());
        let guard = sentry::init(options(&dsn, environment)?);
        install_panic_hook();
        Some(guard)
    }

    /// Whether reporting is asked for but its address cannot be used, so
    /// nothing would ever be sent. An absent or empty address asks for nothing.
    pub(super) fn address_is_unusable(dsn: Option<&std::ffi::OsStr>) -> bool {
        dsn.is_some_and(|dsn| match dsn.to_str() {
            Some(dsn) => !dsn.trim().is_empty() && options(dsn, String::new()).is_none(),
            None => true,
        })
    }

    /// The client options of an opted-in Hub: no tracing, no default
    /// integrations (contexts, panic payloads, debug images), and every
    /// outbound path (events, breadcrumbs and the transport itself) rebuilt
    /// as above.
    pub(super) fn options(dsn: &str, environment: String) -> Option<sentry::ClientOptions> {
        let dsn = dsn.trim();
        if dsn.is_empty() {
            return None;
        }
        let event_environment = environment.clone();
        let mut options = sentry::ClientOptions::new()
            .sample_rate(1.0)
            .traces_sample_rate(0.0)
            .before_send(move |event| fixed_event(event, &event_environment))
            .before_breadcrumb(fixed_breadcrumb);
        options.dsn = Some(dsn.parse().ok()?);
        options.release = Some(Cow::Borrowed(RELEASE));
        options.environment = Some(Cow::Owned(environment));
        options.send_default_pii = false;
        options.attach_stacktrace = false;
        options.default_integrations = false;
        options.server_name = Some(Cow::Borrowed(SERVER_NAME));
        options.transport = Some(Arc::new(FixedShapeTransportFactory));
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

/// Errors become events, warnings and info breadcrumbs, both through
/// [`client::CallsiteLayer`]. Spans are not traced.
#[cfg(feature = "sentry")]
fn with_reporting<S>(subscriber: S) -> impl tracing::Subscriber + Send + Sync + 'static
where
    S: tracing::Subscriber + for<'a> tracing_subscriber::registry::LookupSpan<'a> + Send + Sync + 'static,
{
    use tracing_subscriber::{Layer as _, filter::LevelFilter, layer::SubscriberExt as _};
    subscriber.with(client::CallsiteLayer.with_filter(LevelFilter::INFO))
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
/// It also says once in the service log whether reporting works, never the
/// address: a monitor that never heard from this Hub cannot report it missing.
/// Must be called inside a Tokio runtime, once logging is installed.
pub fn spawn_heartbeat() {
    #[cfg(feature = "sentry")]
    if client::address_is_unusable(std::env::var_os(DSN_ENV).as_deref()) {
        tracing::warn!("error reporting is off: the address in TESATLAS_HUB_SENTRY_DSN is not valid");
    }
    if !enabled() {
        return;
    }
    tracing::info!("error reporting is active");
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
        for field in ["error", "packs", "duration_ms", "reason", "phase"] {
            assert!(is_safe_field(field), "{field}");
        }
        for field in [
            "host",
            "port",
            "database",
            "selected_car_id",
            "total_rows",
            "vehicle_id",
            "path",
            "detail",
            "import:host",
            "refresh:phase",
            "R3ExtraKeyCanary:packs",
            "packs ",
            "code.line.number",
        ] {
            assert!(!is_safe_field(field), "{field}");
        }
        assert_eq!(safe_field("packs"), Some("packs"));
    }

    #[test]
    fn only_known_codes_pass() {
        assert!(is_known_code("too_many_changes") && is_known_code("NotFound"));
        assert!(!is_known_code("too many changes") && !is_known_code("/home/alice") && !is_known_code(""));
    }

    #[cfg(feature = "sentry")]
    #[test]
    fn a_mistyped_reporting_address_is_told_apart_from_none() {
        let unusable = |dsn: &str| client::address_is_unusable(Some(std::ffi::OsStr::new(dsn)));
        assert!(!client::address_is_unusable(None));
        for asks_for_nothing_or_works in ["", "  ", "http://synthetic@127.0.0.1/1"] {
            assert!(!unusable(asks_for_nothing_or_works), "{asks_for_nothing_or_works:?}");
        }
        for mistyped in ["127.0.0.1/1", "http://127.0.0.1/1", "http//synthetic@127.0.0.1/1"] {
            assert!(unusable(mistyped), "{mistyped:?}");
        }
    }

    #[cfg(feature = "sentry")]
    mod log_text {
        use super::*;
        use std::io::{self, Write};
        use std::sync::{Arc, Mutex};
        use tracing_subscriber::layer::SubscriberExt as _;

        #[derive(Clone, Default)]
        struct Capture(Arc<Mutex<Vec<u8>>>);

        impl Capture {
            fn text(&self) -> String {
                String::from_utf8(self.0.lock().unwrap().clone()).unwrap()
            }
        }

        impl Write for Capture {
            fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
                self.0.lock().unwrap().write(bytes)
            }

            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }

        impl sentry::Transport for Capture {
            fn send_envelope(&self, envelope: sentry::Envelope) {
                envelope.to_writer(&mut *self.0.lock().unwrap()).unwrap();
            }
        }

        fn assert_log_text_stays_local(text: &str, private_fragments: &[&str]) {
            let logs = Capture::default();
            let wire = Capture::default();
            let mut options = client::options("http://synthetic@127.0.0.1/1", "test".into()).unwrap();
            let transport = Arc::new(client::FixedShapeTransport(Arc::new(wire.clone())));
            options.transport = Some(Arc::new(transport));
            let hub = Arc::new(sentry::Hub::new(Some(Arc::new(sentry::Client::from(options))), Arc::default()));
            let writer = logs.clone();
            let subscriber = with_reporting(
                tracing_subscriber::registry()
                    .with(tracing_subscriber::fmt::layer().with_writer(move || writer.clone())),
            );
            sentry::Hub::run(hub, || {
                tracing::subscriber::with_default(subscriber, || {
                    tracing::warn!(reason = "too_many_changes", error = %text, "{text}");
                    tracing::error!(packs = 7u64, error = %text, "{text}");
                });
            });

            assert!(logs.text().contains(text), "local log lost {text:?}");
            let wire = wire.text();
            assert!(wire.contains("\"packs\":7"), "error event missing: {wire}");
            assert!(wire.contains("\"reason\":\"too_many_changes\""), "warning breadcrumb missing: {wire}");
            assert!(!wire.contains(text), "free text reached the wire: {wire}");
            for fragment in private_fragments {
                assert!(!wire.contains(fragment), "{fragment:?} reached the wire: {wire}");
            }
        }

        #[test]
        fn password_with_spaced_equals_stays_local() {
            assert_log_text_stays_local("connect with password = SpacedEqualsCanary", &["SpacedEqualsCanary"]);
        }

        #[test]
        fn password_without_separator_stays_local() {
            assert_log_text_stays_local("connect with password BarePasswordCanary", &["BarePasswordCanary"]);
        }

        #[test]
        fn hyphenated_api_key_header_stays_local() {
            assert_log_text_stays_local("sent x-api-key: ApiKeyCanary", &["ApiKeyCanary"]);
        }

        #[test]
        fn credentials_without_url_scheme_stay_local() {
            assert_log_text_stays_local("connect to UserCanary:PasswordCanary@192.0.2.10", &[
                "UserCanary", "PasswordCanary", "192.0.2.10",
            ]);
        }

        #[test]
        fn ip_with_port_and_path_stays_local() {
            assert_log_text_stays_local("request to 198.51.100.20:54329/PathCanary", &[
                "198.51.100.20", "54329", "PathCanary",
            ]);
        }

        #[test]
        fn ipv6_with_zone_id_stays_local() {
            assert_log_text_stays_local("bind fe80::1%en0", &["fe80::1", "%en0"]);
        }

        #[test]
        fn ordinary_log_text_stays_verbatim_in_local_output() {
            assert_log_text_stays_local("history refresh needs attention", &[]);
        }
    }

    /// Whatever reaches the transport without the Hub's own record behind it
    /// leaves nothing: a direct transaction with spans, an SDK event with
    /// canaries in every field the reviewer named (11 December 2026), and a
    /// check-in for an unknown monitor. A known monitor's check-in is rebuilt
    /// without its free-text fields.
    #[cfg(feature = "sentry")]
    #[test]
    fn the_transport_drops_what_the_hub_did_not_build() {
        use sentry::protocol::{
            Breadcrumb, Context, DynamicSamplingContext, Envelope, EnvelopeHeaders, Event, Exception, Frame,
            MonitorCheckIn, MonitorCheckInStatus, MonitorConfig, MonitorIntervalUnit, MonitorSchedule, OsContext,
            RuntimeContext, Span, Stacktrace, TraceContext, Transaction, Uuid, Value,
        };
        let trace = TraceContext {
            op: Some("TraceOpCanary".into()),
            description: Some("TraceDescriptionCanary".into()),
            data: [
                ("error".to_owned(), Value::from("RootSpanDataCanary")),
                ("code.file.path".to_owned(), Value::from("/home/synthetic/BuildPathCanary/src/runtime.rs")),
            ]
            .into(),
            ..TraceContext::default()
        };
        let mut transaction = Transaction { name: Some("TxNameCanary".into()), ..Transaction::default() };
        transaction.contexts.insert("trace".into(), trace.clone().into());
        transaction.spans.push(Span {
            op: Some("SpanOpCanary".into()),
            description: Some("SpanDescriptionCanary".into()),
            ..Span::default()
        });
        let mut event = Event {
            message: Some("SdkMessageCanary".into()),
            logger: Some("SdkLoggerCanary".into()),
            transaction: Some("SdkTransactionCanary".into()),
            ..Event::default()
        };
        event.exception.values.push(Exception {
            ty: "SdkExceptionTypeCanary".into(),
            value: Some("SdkExceptionValueCanary".into()),
            module: Some("SdkExceptionModuleCanary".into()),
            stacktrace: Some(Stacktrace {
                frames: vec![Frame { function: Some("SdkFrameCanary".into()), ..Frame::default() }],
                ..Stacktrace::default()
            }),
            ..Exception::default()
        });
        event.extra.insert("R3ExtraKeyCanary:packs".into(), 7.into());
        event.contexts.insert("trace".into(), trace.into());
        event.contexts.insert(
            "os".into(),
            Context::Os(Box::new(OsContext {
                name: Some("OsNameCanary".into()),
                other: [("OsExtraKeyCanary".to_owned(), Value::from("OsExtraValueCanary"))].into(),
                ..OsContext::default()
            })),
        );
        event.contexts.insert(
            "runtime".into(),
            Context::Runtime(Box::new(RuntimeContext {
                name: Some("RuntimeNameCanary".into()),
                other: [("RuntimeMapKeyCanary".to_owned(), Value::from(1))].into(),
                ..RuntimeContext::default()
            })),
        );
        event.breadcrumbs.values.push(Breadcrumb {
            category: Some("CrumbCategoryCanary".into()),
            message: Some("CrumbMessageCanary".into()),
            ..Breadcrumb::default()
        });
        let config = MonitorConfig {
            schedule: MonitorSchedule::Interval { value: 5, unit: MonitorIntervalUnit::Minute },
            checkin_margin: Some(5),
            max_runtime: Some(60),
            timezone: Some("TimezoneCanary".into()),
            failure_issue_threshold: Some(1),
            recovery_threshold: Some(1),
        };
        let check_in = |slug: &str| MonitorCheckIn {
            check_in_id: Uuid::new_v4(),
            monitor_slug: slug.into(),
            status: MonitorCheckInStatus::Ok,
            environment: Some("CheckInEnvironmentCanary".into()),
            duration: Some(1.5),
            monitor_config: Some(config.clone()),
        };
        let dsc = DynamicSamplingContext::new().with_transaction("SamplingContextCanary".into());
        let mut envelope = Envelope::new().with_headers(EnvelopeHeaders::new().with_trace(dsc));
        envelope.add_item(transaction);
        envelope.add_item(event);
        envelope.add_item(check_in("SlugCanary"));
        envelope.add_item(check_in("hub-heartbeat"));
        let fixed = client::fixed_envelope(envelope);
        let mut wire = Vec::new();
        fixed.to_writer(&mut wire).unwrap();
        let wire = String::from_utf8(wire).unwrap();
        assert_eq!(fixed.items().count(), 1, "{wire}");
        assert!(wire.contains("\"hub-heartbeat\""), "{wire}");
        assert!(!wire.contains("\"trace\""), "a trace header reached the wire: {wire}");
        assert!(!wire.contains("Canary"), "a canary reached the wire: {wire}");
    }

    /// The reviewer's loopback probes (H1, 10 and 11 December 2026): an
    /// opted-in Hub with the installed subscriber and transport records INFO
    /// and WARN breadcrumbs with recorder details, car selection, a row count
    /// and free text in allow-listed fields, spans with recorder details, a
    /// spaced path and an `error` field, then ERRORs whose messages and
    /// `error` fields hold quoted and unquoted multi-word values and a private
    /// stage path with a space in a directory name (the real stage error type).
    /// Then runtime span names and operations through the SDK span fields, SDK
    /// transactions and spans, direct SDK events and breadcrumbs, scope tags,
    /// extras (a numeric value under a canary-prefixed allow-listed key), user,
    /// OS and runtime contexts, an event processor that adds its own, and a
    /// real panic with a canary payload. The envelopes the transport puts on
    /// the wire to a loopback receiver must hold none of the canaries, no trace
    /// or span and no context, while the Hub's own events still arrive.
    #[cfg(feature = "sentry")]
    #[test]
    fn the_outbound_envelope_holds_no_recorder_or_owner_value() {
        use sentry::protocol::{
            Breadcrumb, Context, Envelope, Event, Exception, OsContext, RuntimeContext, Span, TraceContext, Transaction,
            Value,
        };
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
            "EventTraceDescriptionCanary",
            "EventRootSpanDataCanary",
            "EventBuildPathCanary",
            "ReasonTextCanary",
            "Rust Tracing Fields",
            // Round 3: runtime span identities, SDK events, contexts and extra keys.
            "RuntimeSpanNameCanary",
            "RuntimeSpanOpCanary",
            "ChildSpanNameCanary",
            "ChildSpanOpCanary",
            "SdkTxNameCanary",
            "SdkTxOpCanary",
            "SdkChildOpCanary",
            "SdkChildDescriptionCanary",
            "ForcedTxCanary",
            "ForcedSpanCanary",
            "SdkMessageCanary",
            "SdkLoggerCanary",
            "SdkTransactionCanary",
            "SdkExceptionCanary",
            "SdkCaptureMessageCanary",
            "SdkCrumbMessageCanary",
            "SdkCrumbCategoryCanary",
            "TagKeyCanary",
            "TagValueCanary",
            "R3ExtraKeyCanary",
            "ExtraValueCanary",
            "UserNameCanary",
            "ScopeTransactionCanary",
            "OsNameCanary",
            "OsExtraKeyCanary",
            "OsExtraValueCanary",
            "RuntimeCtxKeyCanary",
            "RuntimeNameCanary",
            "RuntimeMapKeyCanary",
            "ProcessorCrumbCanary",
            "ProcessorContextCanary",
            "ProcessorExtraCanary",
            "PanicPayloadCanary",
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
        client::install_panic_hook();
        sentry::Hub::run(hub, || {
            sentry::configure_scope(|scope| {
                scope.set_tag("TagKeyCanary", "TagValueCanary");
                scope.set_extra("R3ExtraKeyCanary:packs", 7.into());
                scope.set_extra("packs", "ExtraValueCanary".into());
                scope.set_user(Some(sentry::User { username: Some("UserNameCanary".into()), ..Default::default() }));
                scope.set_transaction(Some("ScopeTransactionCanary"));
                scope.set_context(
                    "os",
                    Context::Os(Box::new(OsContext {
                        name: Some("OsNameCanary".into()),
                        other: [("OsExtraKeyCanary".to_owned(), Value::from("OsExtraValueCanary"))].into(),
                        ..OsContext::default()
                    })),
                );
                scope.set_context(
                    "RuntimeCtxKeyCanary",
                    Context::Runtime(Box::new(RuntimeContext {
                        name: Some("RuntimeNameCanary".into()),
                        other: [("RuntimeMapKeyCanary".to_owned(), Value::from(1))].into(),
                        ..RuntimeContext::default()
                    })),
                );
                scope.add_event_processor(|mut event| {
                    event.breadcrumbs.values.push(Breadcrumb {
                        message: Some("ProcessorCrumbCanary".into()),
                        category: Some("ProcessorCrumbCanary".into()),
                        ..Breadcrumb::default()
                    });
                    event.contexts.insert("ProcessorContextCanary".into(), Context::Other(Default::default()));
                    event.contexts.insert("trace".into(), TraceContext {
                        description: Some("EventTraceDescriptionCanary".into()),
                        data: [
                            ("error".to_owned(), Value::from("EventRootSpanDataCanary")),
                            ("code.file.path".to_owned(), Value::from("/home/synthetic/EventBuildPathCanary/src/runtime.rs")),
                        ]
                        .into(),
                        ..TraceContext::default()
                    }.into());
                    event.extra.insert("ProcessorExtraCanary:packs".into(), 9.into());
                    Some(event)
                });
            });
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
                // Runtime span names and operations through the SDK's span fields.
                let runtime_name = format!("RuntimeSpanNameCanary-{port}");
                tracing::info_span!("refresh", sentry.name = %runtime_name, sentry.op = %"RuntimeSpanOpCanary").in_scope(|| {
                    tracing::info_span!("child", sentry.name = %"ChildSpanNameCanary", sentry.op = %"ChildSpanOpCanary")
                        .in_scope(|| tracing::error!(packs = 4u64, "inside runtime spans"));
                });
                // SDK transactions: sampled out, and one forced to the transport.
                let transaction = sentry::start_transaction(sentry::TransactionContext::new("SdkTxNameCanary", "SdkTxOpCanary"));
                let child = transaction.start_child("SdkChildOpCanary", "SdkChildDescriptionCanary");
                child.finish();
                transaction.finish();
                let mut forced = Transaction { name: Some("ForcedTxCanary".into()), ..Transaction::default() };
                forced.spans.push(Span { op: Some("ForcedSpanCanary".into()), ..Span::default() });
                let mut envelope = Envelope::new();
                envelope.add_item(forced);
                client.send_envelope(envelope);
                // Direct SDK events and breadcrumbs, through capture and straight to the transport.
                let mut event = Event {
                    message: Some("SdkMessageCanary".into()),
                    logger: Some("SdkLoggerCanary".into()),
                    transaction: Some("SdkTransactionCanary".into()),
                    ..Event::default()
                };
                event.exception.values.push(Exception {
                    ty: "SdkExceptionCanary".into(),
                    module: Some("SdkExceptionCanary".into()),
                    ..Exception::default()
                });
                event.extra.insert("R3ExtraKeyCanary:packs".into(), 5.into());
                sentry::capture_event(event.clone());
                client.send_envelope(Envelope::from(event));
                sentry::capture_message("SdkCaptureMessageCanary", sentry::Level::Error);
                sentry::add_breadcrumb(Breadcrumb {
                    message: Some("SdkCrumbMessageCanary".into()),
                    category: Some("SdkCrumbCategoryCanary".into()),
                    ..Breadcrumb::default()
                });
                // A real panic with a canary payload, caught.
                let caught = std::panic::catch_unwind(|| panic!("PanicPayloadCanary at /home/alice/Private Archive"));
                assert!(caught.is_err());
                tracing::error!(duration_ms = 3u64, "the last Hub error");
            });
        });
        assert!(client.close(Some(std::time::Duration::from_secs(10))));
        let payload = String::from_utf8_lossy(&captured.lock().unwrap()).into_owned();
        // Events and breadcrumbs name their call site instead of their message.
        assert!(payload.contains("\"tesatlas_hub::runtime::telemetry::tests:"), "no call-site identity: {payload}");
        assert!(payload.contains("{\"type\":\"event\""), "no event captured: {payload}");
        assert!(payload.contains("\"type\":\"panic\""), "no panic captured: {payload}");
        assert!(payload.contains("\"function\":\"tesatlas_hub::"), "no stack frames: {payload}");
        assert!(payload.contains("\"server_name\":\"hub\""), "{payload}");
        assert!(!payload.contains("could not discard"), "an event message left: {payload}");
        for absent in [
            "{\"type\":\"transaction\"",
            "\"spans\"",
            "\"contexts\"",
            "\"tags\"",
            "\"user\"",
            "\"sdk\"",
            "\"abs_path\"",
            "\"code.file.path\"",
            "\"instruction_addr\"",
            "/home/",
            "/Users/",
        ] {
            assert!(!payload.contains(absent), "{absent} reached the envelope: {payload}");
        }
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

    /// The reporting layer must compose with the subscriber the Hub installs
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
