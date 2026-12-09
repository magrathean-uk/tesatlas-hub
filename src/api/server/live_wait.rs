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
//! The bearer and the vehicle grant are read again every [`AUTH_RECHECK`] while
//! a wait is open, so a revoked device or a removed grant ends its wait.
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
//! same trait: while a vehicle has at least one waiter, one task reads its head
//! sequence and its history refresh basis every [`SAMPLE_INTERVAL`] and publishes
//! what changed. It stops when the last waiter leaves, so an idle Hub does no
//! sampling at all. A publisher call makes the sampler redundant but not wrong
//! (a change seen twice only wakes a waiter twice).

use super::*;
use std::sync::{Mutex, PoisonError};
use tokio::sync::{oneshot, watch};

pub(super) const CAPABILITY: &str = "sync.live_wait";
/// The profile whose clients are told of [`CAPABILITY`] in discovery. It
/// includes everything of hub-sync-v1@1.6.0.
const LIVE_WAIT_PROFILE_ID: &str = "hub-sync-v1@1.7.0";
/// Waiters in all, across devices.
pub(super) const MAX_WAITERS: usize = 64;
const DEFAULT_TIMEOUT_S: u64 = 25;
const MAX_TIMEOUT_S: u64 = 25;
/// How often the bearer and the grant are read while a wait is open.
const AUTH_RECHECK: Duration = Duration::from_secs(2);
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
}

#[derive(Clone, PartialEq)]
struct Sampled {
    head_sequence: Option<u64>,
    view: Option<crate::source_db_reader::SourceDbPositionCheckpoint>,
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
        })
    }

    #[cfg(test)]
    pub(crate) fn state(&self, vehicle_id: Uuid) -> LiveState {
        let mut inner = self.lock();
        *self.channel(&mut inner, vehicle_id).sender.borrow()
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

    fn subscribe(&self, vehicle_id: Uuid) -> watch::Receiver<LiveState> {
        let mut inner = self.lock();
        self.channel(&mut inner, vehicle_id).sender.subscribe()
    }

    /// One interim sample of the vehicle, published as changes (the first
    /// sample only sets the baseline).
    async fn sample_and_apply(self: &Arc<Self>, store: &Arc<HubStore>, vehicle_id: Uuid) {
        let store = Arc::clone(store);
        let Ok(sampled) = tokio::task::spawn_blocking(move || read_sample(&store, vehicle_id)).await else {
            return;
        };
        let Some(sampled) = sampled else { return };
        let mut changes = Vec::new();
        {
            let mut inner = self.lock();
            let channel = self.channel(&mut inner, vehicle_id);
            match channel.sampled.replace(sampled.clone()) {
                None => {
                    // The baseline: the head is adopted without a change.
                    let head = sampled.head_sequence.unwrap_or(0);
                    channel.sender.send_if_modified(|state| {
                        let moved = state.head_sequence != head;
                        state.head_sequence = head;
                        moved
                    });
                }
                Some(previous) => {
                    if previous.head_sequence != sampled.head_sequence {
                        changes.push(LiveChange::Head { head_sequence: sampled.head_sequence.unwrap_or(0) });
                    }
                    if previous.view != sampled.view {
                        changes.push(LiveChange::ViewRefreshed);
                    }
                }
            }
        }
        for change in changes {
            self.publish(vehicle_id, change);
        }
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
        self.channel(&mut inner, vehicle_id).sender.send_if_modified(|state| match change {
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

/// What the interim sampler reads: the head's sequence and the history refresh
/// basis, both single read-only catalogue reads. `None` when the catalogue
/// could not be read (the next sample tries again).
fn read_sample(store: &HubStore, vehicle_id: Uuid) -> Option<Sampled> {
    let head_sequence = match store.v2_head(vehicle_id) {
        Ok(head) => head.and_then(|(_, sequence, _)| u64::try_from(sequence).ok()),
        Err(error) => {
            tracing::debug!(%error, %vehicle_id, "live wait cannot read the head sequence");
            return None;
        }
    };
    let view = match store.history_refresh_basis(vehicle_id) {
        Ok(basis) => basis.map(|(_, checkpoint)| checkpoint),
        Err(error) => {
            tracing::debug!(%error, %vehicle_id, "live wait cannot read the history refresh basis");
            return None;
        }
    };
    Some(Sampled { head_sequence, view })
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
}

impl WaitAuthorization {
    fn check(&self) -> Recheck {
        let Ok(Some(device)) = self.store.authenticate_device(&self.bearer) else {
            return Recheck::Unauthorized;
        };
        match self.store.vehicle_accessible(
            VehicleScope::Device(device.device_id),
            self.vehicle_id,
            VehicleVisibility::Active,
        ) {
            Ok(true) => Recheck::Allowed,
            _ => Recheck::NotGranted,
        }
    }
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
    let device = match require_authorized_device(&state, &headers) {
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
    let live = Arc::clone(&state.live_wait);
    let Ok(Registration { first_user, guard, mut replaced }) = live.register(device.device_id, vehicle_id) else {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            [(header::RETRY_AFTER, HeaderValue::from_static(BUSY_RETRY_AFTER_S))],
        )
            .into_response();
    };
    if first_user {
        // The baseline (or what changed while nobody waited) is read before the
        // wait starts, then the sampler keeps watching while anyone waits.
        // The sampler starts first, so a client that leaves during the first
        // read cannot strand the "running" flag.
        live.spawn_sampler(Arc::clone(&state.store), vehicle_id);
        live.sample_and_apply(&state.store, vehicle_id).await;
    }
    let authorization = state.require_device_auth.then(|| WaitAuthorization {
        store: Arc::clone(&state.store),
        bearer: zeroize::Zeroizing::new(
            bearer_from_headers(&headers)
                .expect("authenticated bearer")
                .to_owned(),
        ),
        vehicle_id,
    });
    let authorization = authorization.map(Arc::new);

    let mut receiver = live.subscribe(vehicle_id);
    let started_head = receiver.borrow().head_sequence;
    let head_baseline = query.after_head_sequence.unwrap_or(started_head);
    let deadline = tokio::time::sleep(query.timeout);
    tokio::pin!(deadline);
    let mut recheck = tokio::time::interval(AUTH_RECHECK);
    recheck.tick().await; // the first tick is immediate
    let response = loop {
        let current = *receiver.borrow_and_update();
        // A sequence other than the caller's is news; one above ours means the
        // Hub restarted since the caller last waited, which the caller also
        // answers with a catch-up.
        if current.live_sequence != query.after_live_sequence || current.head_sequence != head_baseline {
            break (
                [(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))],
                Json(current),
            )
                .into_response();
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
                if let Some(access) = authorization.as_ref() {
                    let access = Arc::clone(access);
                    match tokio::task::spawn_blocking(move || access.check()).await {
                        Ok(Recheck::Allowed) => {}
                        Ok(Recheck::Unauthorized) | Err(_) => break unauthorized(),
                        Ok(Recheck::NotGranted) => break vehicle_not_found(),
                    }
                }
            }
        }
    };
    drop(guard);
    response
}
