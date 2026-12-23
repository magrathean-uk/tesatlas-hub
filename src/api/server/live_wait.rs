// SPDX-License-Identifier: AGPL-3.0-only

//! `GET /v1/vehicles/{vehicle_id}/sync/wait?after_live_sequence=N[&timeout_s=T][&after_head_sequence=H]`
//! (hub-sync-v1@1.7.0, capability `sync.live_wait`): a long poll a foreground
//! App holds open so it learns of new data within a second of the Hub
//! publishing it, over the connection it already has.
//!
//! The answer is `200 {"live_sequence": M, "head_sequence": H}` as soon as the
//! vehicle's live sequence is not N, or its head is not the one the wait
//! started against (or `after_head_sequence`), and an empty `204` when
//! `timeout_s` (1 to 25, default 25) passes with nothing new. The caller then
//! runs `changes-since` and waits again with the sequence it was given.
//!
//! Bounds, all separate from the pack-stream slots and from the in-flight
//! request cap (the route is mounted outside that cap, because a wait is a
//! request that is meant to last): one waiter per device (a second wait of the
//! same device replaces the first, which ends with an empty `409`), and
//! [`MAX_WAITERS`] waiters in all (a further device gets `503` with
//! `Retry-After: 5`). A waiter holds no slot of any kind once its client
//! disconnects: the handler future is dropped and its guard frees the entry.
//! The bearer and the vehicle grant are read again every [`AUTH_RECHECK`] (5 s)
//! while a wait is open, so a revoked device or a removed grant ends its wait,
//! and once more before a held wait answers with anything published while it
//! was held.
//!
//! # The publishing seam
//!
//! The sequence lives in [`LiveWait`], one process-wide instance
//! ([`process`]). Whatever applies a change to what the App reads reports it
//! through [`LivePublisher`] ([`publisher`]):
//!
//! - [`LiveChange::ViewRefreshed`]: an incremental view refresh committed.
//! - [`LiveChange::Head`]: the served physical head moved to a sequence.
//! - [`LiveChange::Live`]: the live journal reached a sequence (adopted when it
//!   is ahead of the current one).
//!
//! Until the refresh calls the publisher itself, an interim sampler feeds the
//! same trait: while a vehicle has at least one waiter, one task looks at the
//! catalogue every [`SAMPLE_INTERVAL`] on one held connection, reads nothing unless
//! SQLite's `data_version` says another connection committed, and then reads
//! the vehicle's physical head, lineage head and history refresh basis and
//! publishes what changed. It also reads where the live overlay's journal
//! stands (its own store, one row) on every sample, so a live step is news
//! even when nothing in the catalogue moved with it. It stops when the last waiter leaves, so an idle Hub
//! does no sampling at all. A publisher call makes the sampler redundant but not wrong
//! (a change seen twice only wakes a waiter twice).

use super::*;
use rusqlite::OptionalExtension;
use std::sync::{Mutex, PoisonError};
use tokio::sync::{oneshot, watch};

pub(super) const CAPABILITY: &str = "sync.live_wait";
/// The hub-sync-v1@1.5.0 overlay token; discovery names it after [`CAPABILITY`].
pub(super) const LIVE_OVERLAY_CAPABILITY: &str = "sync.live";
/// The profile whose clients are told of [`CAPABILITY`] in discovery. It
/// includes everything of hub-sync-v1@1.6.0.
const LIVE_WAIT_PROFILE_ID: &str = "hub-sync-v1@1.7.0";
/// Waiters in all, across devices.
pub(super) const MAX_WAITERS: usize = 64;
const DEFAULT_TIMEOUT_S: u64 = 25;
const MAX_TIMEOUT_S: u64 = 25;
/// How often the bearer and the grant are read while a wait is open. Each
/// waiter's phase is spread over a further [`RECHECK_SPREAD_MS`], and the reads
/// take one turn at a time: 64 waiters reading the catalogue at once cost far
/// more CPU than the same reads in turn.
const AUTH_RECHECK: Duration = Duration::from_secs(5);
const RECHECK_SPREAD_MS: u64 = 2_500;
/// The interim sampler's period; a wake after a change is at most this late.
const SAMPLE_INTERVAL: Duration = Duration::from_millis(500);
const BUSY_RETRY_AFTER_S: &str = "5";
/// Whether the request selected hub-sync-v1@1.7.0, exactly once.
pub(super) fn selected_in(headers: &HeaderMap) -> bool {
    let mut values = headers.get_all(SYNC_PROFILE_HEADER).iter();
    matches!(
        (values.next(), values.next()),
        (Some(value), None) if value.as_bytes() == LIVE_WAIT_PROFILE_ID.as_bytes()
    )
}

/// What a wait answers with and compares against.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub(crate) struct LiveState {
    pub(crate) live_sequence: u64,
    pub(crate) head_sequence: u64,
}

/// A change to what the App reads, as reported by whatever applied it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LiveChange {
    /// An incremental view refresh committed: the sequence moves by one.
    ViewRefreshed,
    /// The served physical head is now at `head_sequence`; a different value
    /// moves the live sequence by one.
    Head { head_sequence: u64 },
    /// The live journal reached `live_sequence`; adopted when ahead of ours.
    #[allow(dead_code)] // fed by the live journal once it publishes; tested through the trait
    Live { live_sequence: u64 },
}

/// The seam the refresh feeds: one call per applied change, from any thread.
pub(crate) trait LivePublisher: Send + Sync {
    fn publish(&self, vehicle_id: Uuid, change: LiveChange);
}

/// The process-wide publisher every router of this process waits on.
#[allow(dead_code)] // the seam of the history refresh, which has not been wired to it yet
pub(crate) fn publisher() -> Arc<dyn LivePublisher> {
    process()
}

/// Wakes the wait route of `vehicle_id` after every change the history refresh
/// applies (the feed is bumped once the turn, including the live overlay's
/// catch-up, has ended). The task ends with the feed.
pub(crate) fn forward_change_feed(feed: crate::runtime::history_refresh::HistoryChangeFeed, vehicle_id: Uuid) {
    let mut receiver = feed.subscribe(vehicle_id);
    let publisher = publisher();
    tokio::spawn(async move {
        while receiver.changed().await.is_ok() {
            publisher.publish(vehicle_id, LiveChange::ViewRefreshed);
        }
    });
}

/// The process-wide registry; a production router always uses it.
pub(crate) fn process() -> Arc<LiveWait> {
    static PROCESS: std::sync::OnceLock<Arc<LiveWait>> = std::sync::OnceLock::new();
    Arc::clone(PROCESS.get_or_init(|| Arc::new(LiveWait::new())))
}

struct Channel {
    sender: watch::Sender<LiveState>,
    /// Waiters currently reading this vehicle; the sampler runs while above zero.
    users: usize,
    sampler_running: bool,
    /// What the interim sampler last saw. `None` until its first sample.
    sampled: Option<Sampled>,
    /// Whether the head in the state came from a publisher or a sample, so a
    /// first sample never overwrites one a publisher already set.
    head_known: bool,
    /// The interim sampler's held connection and last reading.
    reader: Arc<Mutex<SamplerReader>>,
}

/// The interim sampler's held read connection and what it last read.
#[derive(Default)]
struct SamplerReader {
    connection: Option<rusqlite::Connection>,
    data_version: Option<i64>,
    last: Option<Sampled>,
}

/// What one interim sample read. The heads are compared whole (a rotation to
/// another snapshot is a change), but only the sequence is reported.
#[derive(Clone, PartialEq)]
struct Sampled {
    /// The physical head: sequence and snapshot.
    physical_head: Option<(i64, String)>,
    /// The V2 lineage head the Hub's own collector publishes: sequence and digest.
    v2_head: Option<(i64, String)>,
    view: Option<crate::source_db_reader::SourceDbPositionCheckpoint>,
    /// The live overlay's bound head (receipt) and its live position. It is
    /// kept in a store of its own, so it is read on every sample whatever the
    /// catalogue's `data_version` says: a catch-up that commits a step of a
    /// read model refreshed earlier moves nothing else (review H-9).
    live: Option<(String, u64)>,
}

impl Sampled {
    /// The head sequence a wait reports: the physical head's, else the lineage's.
    fn head_sequence(&self) -> u64 {
        self.physical_head
            .as_ref()
            .or(self.v2_head.as_ref())
            .and_then(|(sequence, _)| u64::try_from(*sequence).ok())
            .unwrap_or(0)
    }
}

struct Waiter {
    id: u64,
    replaced: oneshot::Sender<()>,
}

#[derive(Default)]
struct Inner {
    channels: HashMap<Uuid, Channel>,
    waiters: HashMap<Uuid, Waiter>,
    next_waiter: u64,
}

/// Per-vehicle live sequences, their waiters and the bounds on both.
pub(crate) struct LiveWait {
    inner: Mutex<Inner>,
    /// One recheck of a bearer and a grant at a time.
    rechecks: tokio::sync::Semaphore,
    max_waiters: usize,
    /// Where every vehicle's sequence starts: the creation time in milliseconds,
    /// so a sequence a client held before a restart is never ahead of the new
    /// one by accident (and a client at 0 always gets an immediate answer).
    base_sequence: u64,
}

impl LiveWait {
    pub(crate) fn new() -> Self {
        Self {
            inner: Mutex::new(Inner::default()),
            rechecks: tokio::sync::Semaphore::new(1),
            max_waiters: MAX_WAITERS,
            base_sequence: current_epoch_ms()
                .ok()
                .and_then(|ms| u64::try_from(ms).ok())
                .unwrap_or(0),
        }
    }

    #[cfg(test)]
    pub(crate) fn with_max_waiters(mut self, max_waiters: usize) -> Self {
        self.max_waiters = max_waiters;
        self
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn channel<'a>(&self, inner: &'a mut Inner, vehicle_id: Uuid) -> &'a mut Channel {
        inner.channels.entry(vehicle_id).or_insert_with(|| Channel {
            sender: watch::channel(LiveState {
                live_sequence: self.base_sequence,
                head_sequence: 0,
            })
            .0,
            users: 0,
            sampler_running: false,
            sampled: None,
            head_known: false,
            reader: Arc::new(Mutex::new(SamplerReader::default())),
        })
    }

    #[cfg(test)]
    pub(crate) fn state(&self, vehicle_id: Uuid) -> LiveState {
        let mut inner = self.lock();
        *self.channel(&mut inner, vehicle_id).sender.borrow()
    }

    /// Whether the vehicle's first sample has been taken.
    fn baseline_ready(&self, vehicle_id: Uuid) -> bool {
        self.lock().channels.get(&vehicle_id).is_some_and(|channel| channel.sampled.is_some())
    }

    /// Whether the vehicle's head is known (a first sample or a publisher set
    /// it), so a wait may report it. Before that the state holds a placeholder.
    fn head_established(&self, vehicle_id: Uuid) -> bool {
        self.lock().channels.get(&vehicle_id).is_some_and(|channel| channel.head_known)
    }

    #[cfg(test)]
    pub(crate) fn sampler_running(&self, vehicle_id: Uuid) -> bool {
        self.lock().channels.get(&vehicle_id).is_some_and(|channel| channel.sampler_running)
    }

    /// Holds the vehicle's sampler reader: a sample started meanwhile waits
    /// until the guard is dropped.
    #[cfg(test)]
    pub(crate) fn hold_sampler(&self, vehicle_id: Uuid) -> Arc<Mutex<impl Sized>> {
        self.channel_reader(vehicle_id)
    }

    #[cfg(test)]
    pub(crate) fn sampled(&self, vehicle_id: Uuid) -> bool {
        self.baseline_ready(vehicle_id)
    }

    #[cfg(test)]
    pub(crate) fn waiting(&self) -> usize {
        self.lock().waiters.len()
    }

    #[cfg(test)]
    pub(crate) fn users(&self, vehicle_id: Uuid) -> usize {
        self.lock().channels.get(&vehicle_id).map_or(0, |channel| channel.users)
    }

    /// Takes a waiter slot for the device, replacing the device's own earlier
    /// waiter. `Err` when [`MAX_WAITERS`] other devices already wait.
    fn register(self: &Arc<Self>, device_id: Uuid, vehicle_id: Uuid) -> Result<Registration, ()> {
        let mut inner = self.lock();
        if !inner.waiters.contains_key(&device_id) && inner.waiters.len() >= self.max_waiters {
            return Err(());
        }
        inner.next_waiter += 1;
        let id = inner.next_waiter;
        let (replaced_sender, replaced) = oneshot::channel();
        if let Some(previous) = inner.waiters.insert(device_id, Waiter { id, replaced: replaced_sender }) {
            // The earlier wait ends with a 409; its receiver being gone (it
            // already ended) is not an error.
            let _ = previous.replaced.send(());
        }
        let channel = self.channel(&mut inner, vehicle_id);
        channel.users += 1;
        let first_user = !channel.sampler_running;
        channel.sampler_running = true;
        Ok(Registration {
            first_user,
            guard: WaiterGuard {
                live: Arc::clone(self),
                device_id,
                vehicle_id,
                id,
            },
            replaced,
        })
    }

    fn channel_reader(&self, vehicle_id: Uuid) -> Arc<Mutex<SamplerReader>> {
        let mut inner = self.lock();
        Arc::clone(&self.channel(&mut inner, vehicle_id).reader)
    }

    pub(crate) fn subscribe(&self, vehicle_id: Uuid) -> watch::Receiver<LiveState> {
        let mut inner = self.lock();
        self.channel(&mut inner, vehicle_id).sender.subscribe()
    }

    /// One interim sample of the vehicle, published as changes (the first
    /// sample only sets the baseline).
    async fn sample_and_apply(self: &Arc<Self>, store: &Arc<HubStore>, vehicle_id: Uuid) {
        let store = Arc::clone(store);
        let reader = Arc::clone(&self.channel_reader(vehicle_id));
        let Ok(sampled) = tokio::task::spawn_blocking(move || read_sample(&store, vehicle_id, &reader)).await else {
            return;
        };
        let Some(sampled) = sampled else { return };
        let mut changes = Vec::new();
        {
            let mut inner = self.lock();
            let channel = self.channel(&mut inner, vehicle_id);
            match channel.sampled.replace(sampled.clone()) {
                None => {
                    // The baseline: the head is adopted without a change, and
                    // only when no publisher has set one.
                    if !channel.head_known {
                        channel.head_known = true;
                        let head = sampled.head_sequence();
                        channel.sender.send_if_modified(|state| {
                            state.head_sequence = head;
                            false
                        });
                    }
                }
                Some(previous) => {
                    if previous.physical_head != sampled.physical_head || previous.v2_head != sampled.v2_head {
                        changes.push(LiveChange::Head { head_sequence: sampled.head_sequence() });
                    }
                    if previous.view != sampled.view || previous.live != sampled.live {
                        changes.push(LiveChange::ViewRefreshed);
                    }
                }
            }
        }
        for change in changes {
            self.publish(vehicle_id, change);
        }
    }

    /// One sample now, as the sampler takes it (the first sets the baseline).
    #[cfg(test)]
    pub(crate) async fn sample_now(self: &Arc<Self>, store: &Arc<HubStore>, vehicle_id: Uuid) {
        self.sample_and_apply(store, vehicle_id).await;
    }

    /// The interim sampler of one vehicle; see the module documentation.
    fn spawn_sampler(self: &Arc<Self>, store: Arc<HubStore>, vehicle_id: Uuid) {
        let live = Arc::clone(self);
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(SAMPLE_INTERVAL).await;
                {
                    let mut inner = live.lock();
                    let channel = live.channel(&mut inner, vehicle_id);
                    if channel.users == 0 {
                        channel.sampler_running = false;
                        // An idle vehicle holds no connection.
                        let mut reader = channel.reader.lock().unwrap_or_else(PoisonError::into_inner);
                        reader.connection = None;
                        reader.data_version = None;
                        return;
                    }
                }
                live.sample_and_apply(&store, vehicle_id).await;
            }
        });
    }
}

impl LivePublisher for LiveWait {
    fn publish(&self, vehicle_id: Uuid, change: LiveChange) {
        let mut inner = self.lock();
        let channel = self.channel(&mut inner, vehicle_id);
        if matches!(change, LiveChange::Head { .. }) {
            channel.head_known = true;
        }
        channel.sender.send_if_modified(|state| match change {
            LiveChange::ViewRefreshed => {
                state.live_sequence += 1;
                true
            }
            LiveChange::Head { head_sequence } => {
                if state.head_sequence == head_sequence {
                    return false;
                }
                state.head_sequence = head_sequence;
                state.live_sequence += 1;
                true
            }
            LiveChange::Live { live_sequence } => {
                if live_sequence <= state.live_sequence {
                    return false;
                }
                state.live_sequence = live_sequence;
                true
            }
        });
    }
}

/// What the interim sampler reads, on the held connection: nothing at all when
/// `PRAGMA data_version` is the one of the last read (no other connection has
/// committed), else the physical head's row, the lineage head's row and the
/// history refresh basis. `None` when the catalogue could not be read (the next
/// sample tries again).
fn read_sample(store: &HubStore, vehicle_id: Uuid, reader: &Mutex<SamplerReader>) -> Option<Sampled> {
    let mut reader = reader.lock().unwrap_or_else(PoisonError::into_inner);
    let reader = &mut *reader;
    let result = (|| -> Result<Sampled, crate::db::StoreError> {
        if reader.connection.is_none() {
            reader.connection = Some(store.open()?);
        }
        let connection = reader.connection.as_ref().expect("connection was just opened");
        let data_version: i64 = connection
            .query_row("PRAGMA data_version", [], |row| row.get(0))
            .map_err(crate::db::StoreError::Query)?;
        // A live store that cannot be read keeps the last reading: a guess
        // would wake every waiter twice.
        let live = crate::runtime::live_overlay::served_live_position(vehicle_id)
            .unwrap_or_else(|_| reader.last.as_ref().and_then(|last| last.live.clone()));
        if let (Some(last), Some(version)) = (reader.last.as_mut(), reader.data_version)
            && version == data_version
        {
            last.live = live;
            return Ok(last.clone());
        }
        let key = vehicle_id.to_string();
        let head = |sql: &str| {
            connection
                .query_row(sql, [key.as_str()], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?)))
                .optional()
                .map_err(crate::db::StoreError::Query)
        };
        let physical_head =
            head("SELECT head_sequence, snapshot_id FROM pending_physical_v3_admissions WHERE vehicle_id = ?1")?;
        let v2_head = head("SELECT head_sequence, head_digest FROM sync_heads WHERE vehicle_id = ?1")?;
        let view = store.history_refresh_basis(vehicle_id)?.map(|(_, checkpoint)| checkpoint);
        let sampled = Sampled { physical_head, v2_head, view, live };
        reader.data_version = Some(data_version);
        reader.last = Some(sampled.clone());
        Ok(sampled)
    })();
    match result {
        Ok(sampled) => Some(sampled),
        Err(error) => {
            // A connection that failed is not trusted again.
            reader.connection = None;
            reader.data_version = None;
            tracing::debug!(%error, %vehicle_id, "live wait cannot sample the catalogue");
            None
        }
    }
}

struct Registration {
    first_user: bool,
    guard: WaiterGuard,
    replaced: oneshot::Receiver<()>,
}

/// Frees the device's waiter entry and the vehicle's user count when the wait
/// ends for any reason, including the client going away.
struct WaiterGuard {
    live: Arc<LiveWait>,
    device_id: Uuid,
    vehicle_id: Uuid,
    id: u64,
}

impl Drop for WaiterGuard {
    fn drop(&mut self) {
        let mut inner = self.live.lock();
        // A replaced waiter must not take its replacement's entry with it.
        if inner.waiters.get(&self.device_id).is_some_and(|waiter| waiter.id == self.id) {
            inner.waiters.remove(&self.device_id);
        }
        if let Some(channel) = inner.channels.get_mut(&self.vehicle_id) {
            channel.users = channel.users.saturating_sub(1);
        }
    }
}

/// The wait route's own handler bound: the longest wait plus a margin. It has
/// no in-flight cap; the waiter table bounds it.
const HANDLER_TIMEOUT: Duration = Duration::from_secs(30);

/// The resource limits of the wait route: only the handler bound above, and
/// the decoration every limited route's refusals get.
pub(super) fn apply_limits(router: Router, cors: CorsPolicy) -> Router {
    let router = router.layer(TimeoutLayer::with_status_code(
        StatusCode::SERVICE_UNAVAILABLE,
        HANDLER_TIMEOUT,
    ));
    let router = if crate::runtime::development_event_log::enabled() {
        router.layer(axum::middleware::from_fn(development_http_event))
    } else {
        router
    };
    router.layer(axum::middleware::from_fn_with_state(
        cors,
        browser_cors::decorate_resource_limit_response,
    ))
}

#[cfg(test)]
impl AppState {
    /// A registry of its own, so a test's waiters and sequences are its own.
    pub(super) fn with_live_wait(mut self, live_wait: Arc<LiveWait>) -> Self {
        self.live_wait = live_wait;
        self
    }
}

struct WaitQuery {
    after_live_sequence: u64,
    after_head_sequence: Option<u64>,
    timeout: Duration,
}

fn decimal(value: &str) -> Option<u64> {
    (!value.is_empty() && value.len() <= 20 && value.bytes().all(|byte| byte.is_ascii_digit()))
        .then(|| value.parse::<u64>().ok())
        .flatten()
}

/// `after_live_sequence` (required), `timeout_s` (1 to 25) and
/// `after_head_sequence`, each decimal digits and at most once; nothing else.
fn parse_query(uri: &Uri) -> Option<WaitQuery> {
    let (mut after_live, mut after_head, mut timeout_s) = (None, None, None);
    for (name, value) in url::form_urlencoded::parse(uri.query()?.as_bytes()) {
        let slot = match name.as_ref() {
            "after_live_sequence" => &mut after_live,
            "after_head_sequence" => &mut after_head,
            "timeout_s" => &mut timeout_s,
            _ => return None,
        };
        if slot.replace(decimal(&value)?).is_some() {
            return None;
        }
    }
    let timeout_s = timeout_s.unwrap_or(DEFAULT_TIMEOUT_S);
    (1..=MAX_TIMEOUT_S).contains(&timeout_s).then_some(())?;
    Some(WaitQuery {
        after_live_sequence: after_live?,
        after_head_sequence: after_head,
        timeout: Duration::from_secs(timeout_s),
    })
}

/// What an open wait rechecks: the bearer still authenticates and the device
/// still holds the vehicle.
struct WaitAuthorization {
    store: Arc<HubStore>,
    bearer: zeroize::Zeroizing<String>,
    vehicle_id: Uuid,
}

enum Recheck {
    Allowed,
    Unauthorized,
    NotGranted,
    /// The catalogue could not be read, so neither refusal is known.
    Unavailable,
}

impl Recheck {
    /// The answer that ends the wait, `None` while it may go on.
    fn refusal(self) -> Option<Response> {
        match self {
            Self::Allowed => None,
            Self::Unauthorized => Some(unauthorized()),
            Self::NotGranted => Some(vehicle_not_found()),
            Self::Unavailable => Some(answer(StatusCode::SERVICE_UNAVAILABLE)),
        }
    }
}

impl WaitAuthorization {
    fn check(&self) -> Recheck {
        let device = match self.store.authenticate_device(&self.bearer) {
            Ok(Some(device)) => device,
            Ok(None) => return Recheck::Unauthorized,
            Err(error) => {
                tracing::warn!(%error, "cannot check the bearer of an open wait");
                return Recheck::Unavailable;
            }
        };
        match self.store.vehicle_accessible(
            VehicleScope::Device(device.device_id),
            self.vehicle_id,
            VehicleVisibility::Active,
        ) {
            Ok(true) => Recheck::Allowed,
            Ok(false) => Recheck::NotGranted,
            Err(error) => {
                tracing::warn!(%error, "cannot check the vehicle grant of an open wait");
                Recheck::Unavailable
            }
        }
    }
}

/// One recheck of an open wait's bearer and grant, one at a time across all
/// waiters. A failed read ends the wait as unavailable: a held wait never
/// answers on a guess, and never tells a paired device that it is refused.
async fn recheck_access(live: &LiveWait, access: &Arc<WaitAuthorization>) -> Recheck {
    let access = Arc::clone(access);
    let Ok(_turn) = live.rechecks.acquire().await else { return Recheck::Unavailable };
    tokio::task::spawn_blocking(move || access.check()).await.unwrap_or(Recheck::Unavailable)
}

fn news(state: LiveState) -> Response {
    ([(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))], Json(state)).into_response()
}

fn answer(status: StatusCode) -> Response {
    (status, [(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))]).into_response()
}

pub(super) async fn wait(
    State(state): State<AppState>,
    method: axum::http::Method,
    uri: Uri,
    headers: HeaderMap,
) -> Response {
    let device = match authorized_device(&state, &headers).await {
        Ok(device) => device,
        Err(status) => return device_auth_reject(status),
    };
    let vehicle_id = match json_sync_route_vehicle(&uri) {
        Ok(vehicle_id) => vehicle_id,
        Err(response) => return response,
    };
    if let Err(denied) = require_vehicle_access(&state, &device, vehicle_id, VehicleVisibility::Active) {
        return denied.into_public_api_response();
    }
    let Some(query) = parse_query(&uri) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    if method == axum::http::Method::HEAD {
        // A HEAD checks the route and the grant and does not wait.
        return answer(StatusCode::NO_CONTENT);
    }
    let authorization = state.require_device_auth.then(|| {
        Arc::new(WaitAuthorization {
            store: Arc::clone(&state.store),
            bearer: zeroize::Zeroizing::new(
                bearer_from_headers(&headers)
                    .expect("authenticated bearer")
                    .to_owned(),
            ),
            vehicle_id,
        })
    });
    // The wait's own clock starts here, so a first read never stretches it.
    let deadline = tokio::time::sleep(query.timeout);
    tokio::pin!(deadline);
    let live = Arc::clone(&state.live_wait);
    let Ok(Registration { first_user, guard, mut replaced }) = live.register(device.device_id, vehicle_id) else {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            [(header::RETRY_AFTER, HeaderValue::from_static(BUSY_RETRY_AFTER_S))],
        )
            .into_response();
    };
    if first_user {
        // The registration that set the "running" flag starts the sampler at
        // once, before any answer or await: whatever this wait does next, the
        // sampler sees the last user leave and clears the flag itself.
        live.spawn_sampler(Arc::clone(&state.store), vehicle_id);
    }
    if first_user || !live.baseline_ready(vehicle_id) {
        // The baseline (or what changed while nobody waited) is read before
        // anything is answered, so even a caller that is behind is told the
        // head the catalogue holds, never the placeholder.
        live.sample_and_apply(&state.store, vehicle_id).await;
    }
    if !live.head_established(vehicle_id) {
        // The catalogue could not be read and no publisher has named the head:
        // there is no head to report yet.
        // The profile's 503 for a catalogue that cannot be read: no Retry-After.
        return answer(StatusCode::SERVICE_UNAVAILABLE);
    }
    let mut receiver = live.subscribe(vehicle_id);
    // A caller that is already behind is answered before it waits. What it is
    // told may have been published during the first sample (a cold vehicle,
    // a sequence-0 caller): the bearer and the grant are read again after the
    // state is taken, as for every answer that carries published data.
    {
        let current = *receiver.borrow();
        if current.live_sequence != query.after_live_sequence
            || query.after_head_sequence.is_some_and(|head| head != current.head_sequence)
        {
            if let Some(access) = authorization.as_ref()
                && let Some(refusal) = recheck_access(&live, access).await.refusal()
            {
                return refusal;
            }
            return news(current);
        }
    }

    let started_head = receiver.borrow().head_sequence;
    let head_baseline = query.after_head_sequence.unwrap_or(started_head);
    let spread = Duration::from_millis(u64::try_from(device.device_id.as_u128() % u128::from(RECHECK_SPREAD_MS)).unwrap_or(0));
    let mut recheck = tokio::time::interval_at(tokio::time::Instant::now() + AUTH_RECHECK + spread, AUTH_RECHECK);
    recheck.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    let response = loop {
        let current = *receiver.borrow_and_update();
        // A sequence other than the caller's is news; one above ours means the
        // Hub restarted since the caller last waited, which the caller also
        // answers with a catch-up.
        if current.live_sequence != query.after_live_sequence || current.head_sequence != head_baseline {
            // Published while the wait was held: the bearer and the grant are
            // read again first, so a device revoked (or a grant removed) since
            // the last periodic recheck learns nothing new.
            if let Some(access) = authorization.as_ref()
                && let Some(refusal) = recheck_access(&live, access).await.refusal()
            {
                break refusal;
            }
            break news(current);
        }
        tokio::select! {
            changed = receiver.changed() => {
                if changed.is_err() {
                    break answer(StatusCode::SERVICE_UNAVAILABLE);
                }
            }
            _ = &mut replaced => break answer(StatusCode::CONFLICT),
            () = &mut deadline => break answer(StatusCode::NO_CONTENT),
            _ = recheck.tick() => {
                if let Some(access) = authorization.as_ref()
                    && let Some(refusal) = recheck_access(&live, access).await.refusal()
                {
                    break refusal;
                }
            }
        }
    };
    drop(guard);
    response
}
