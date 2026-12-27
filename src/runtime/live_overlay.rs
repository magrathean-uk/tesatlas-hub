// SPDX-License-Identifier: AGPL-3.0-only

//! The live overlay's service: it binds the overlay store to the vehicle's
//! served head, feeds it the sessions the incremental history refresh wrote,
//! publishes them as small signed changed sets, and answers the
//! `changes-since` questions of hub-sync-v1@1.5.0.
//!
//! One writer (the refresh turn, serialised) and one reader connection (the
//! routes) share the store's SQLite file, so a request never waits for a head
//! seed or a step build. The overlay's packs live in a directory of their own,
//! outside the catalogue's reclaim: they are named by the journal and stay
//! readable for a while after a fold retires it.
//!
//! Nothing here reads the recorder except through [`RouteSource`], which reads
//! the exact rows of the sessions being published (each drive with its
//! positions, each charge with its samples and position, and the addresses
//! and geofences they name), so a live row is the row a full publication of
//! the same recorder carries.

use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    future::Future,
    hash::{Hash, Hasher},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard},
    time::{Duration, Instant},
};

use thiserror::Error;
use uuid::Uuid;

use crate::{
    db::{HubStore, PendingPhysicalV3Admission, StoreError, StoredPack, SyncMutation},
    hub_pack::{ProjectionBinding, cleanup_stale_pack_staging},
    source_db_reader::LiveSessionRows,
    manifest_signing::ManifestSigning,
    platform::private_directory::{create_directory_all_durably, durable_sync_fd},
    protocol::{CursorKey, Sha256Digest},
    runtime::history_rebuild::{FoldCause, OverlayState},
    sync::physical_live::{
        ApplyOutcome, FoldBound, HeadSeed, JournalEntry, LiveHeadIdentity, LiveStepLimits, LiveStore,
        LiveStoreError, PrepareOutcome, RotationReason, RotationRoot, StepContext, exact_rows_by_key, exact_session_rows,
    },
};

/// How long the packs of a head's steps stay readable after a fold retired the
/// head, so a device that was handed a receipt just before it can still finish
/// its download. Kept in memory only: a restart ends every download anyway, and
/// the device then asks for changes again.
const PACK_GRACE: Duration = Duration::from_secs(3_600);

#[derive(Debug, Error)]
pub enum OverlayError {
    #[error("the live overlay store failed: {0}")]
    Store(String),
    #[error("the catalogue failed: {0}")]
    Hub(String),
    #[error("the recorder rows of the sessions could not be read: {0}")]
    Routes(String),
    #[error("the live overlay could not sign or encode: {0}")]
    Encode(String),
    #[error("the live overlay worker stopped")]
    Worker,
}

impl From<LiveStoreError> for OverlayError {
    fn from(error: LiveStoreError) -> Self {
        Self::Store(error.to_string())
    }
}

impl From<StoreError> for OverlayError {
    fn from(error: StoreError) -> Self {
        Self::Hub(error.to_string())
    }
}

/// Where the exact rows of the sessions being published come from: the
/// recorder, in production. One call per catch-up that publishes a drive or
/// a charge.
pub trait RouteSource: Send + Sync {
    fn sessions(
        &self,
        drive_ids: Vec<i64>,
        charge_ids: Vec<i64>,
    ) -> impl Future<Output = Result<LiveSessionRows, String>> + Send;
}

/// The recorder as the source of exact rows: one short read-only session per
/// catch-up that publishes a session.
pub struct RecorderRoutes {
    source: crate::source_db_connection::ReadOnlySource,
    password: crate::credentials::SourceDbPassword,
    car_id: i64,
    limits: crate::source_db_reader::SourceDbReadLimits,
}

/// Rows one catch-up reads; above it the sessions are left to the next full
/// rebuild rather than held in memory.
const MAX_SESSION_ROWS: usize = 1_500_000;

impl RecorderRoutes {
    pub fn new(
        source: crate::source_db_connection::ReadOnlySource,
        password: crate::credentials::SourceDbPassword,
        car_id: i64,
        mut limits: crate::source_db_reader::SourceDbReadLimits,
    ) -> Self {
        limits.connect_timeout = limits.connect_timeout.min(Duration::from_secs(8));
        limits.copy_statement_timeout = limits.copy_statement_timeout.min(Duration::from_secs(60));
        Self { source, password, car_id, limits }
    }
}

impl RouteSource for RecorderRoutes {
    async fn sessions(&self, drive_ids: Vec<i64>, charge_ids: Vec<i64>) -> Result<LiveSessionRows, String> {
        crate::source_db_reader::read_live_sessions(
            &self.source,
            &self.password,
            self.car_id,
            &drive_ids,
            &charge_ids,
            self.limits,
            MAX_SESSION_ROWS,
        )
        .await
        .map_err(|error| error.to_string())
    }
}

/// What a catch-up did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CatchUp {
    /// No served physical head, or no overlay head to bind to: the packs
    /// move only with a full rebuild.
    Unavailable,
    /// The overlay carries what is outstanding. `steps` live steps were
    /// published by this call; `live_sequence` is where the head stands.
    Serving { steps: u32, live_sequence: u64 },
    /// As `Serving` for the drives and charges, but a table the overlay does
    /// not carry (software updates, vehicle states, the car, settings) changed
    /// since the head was built: only a new head brings those rows to the App.
    ServingSessions { steps: u32, live_sequence: u64 },
    /// What is outstanding is not something a step can carry: fold into a new
    /// head.
    Fold(FoldCause),
}

impl CatchUp {
    /// Whether this call published at least one live step: news for the
    /// Apps that wait, whatever the read model's own refresh did.
    pub fn published_steps(self) -> bool {
        matches!(self, Self::Serving { steps, .. } | Self::ServingSessions { steps, .. } if steps > 0)
    }

    /// The scheduler's view of this result.
    pub fn overlay_state(self) -> OverlayState {
        match self {
            Self::Unavailable => OverlayState::Unavailable,
            Self::Serving { .. } => OverlayState::Serving,
            Self::ServingSessions { .. } => OverlayState::ServingSessions,
            Self::Fold(cause) => OverlayState::FoldRequired(cause),
        }
    }
}

/// The answer to a 1.5 `changes-since` request, resolved against the store
/// (the order of `live_rules.base_resolution`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum LiveAnswer {
    /// The base is a head or live position this Hub never signed: 422.
    Unrecorded,
    /// The base is a head that is not the one to serve: signed 409.
    RebaseHeadChanged,
    /// Live service is paused for a rotation that puts the head's own steps
    /// in doubt (a regression or a commitment the Hub cannot stand behind),
    /// or the base is ahead of the store: a transient failure.
    Paused,
    /// The base is current: a signed no-op at this live sequence.
    NoOp { live_sequence: u64 },
    /// The next step.
    Step(Box<JournalEntry>),
}

/// The head roots among `drives` and `charges` (at or below the head's
/// highest source id of each), as a rotation names them.
fn roots_at_or_below(drives: &[i64], head_drive: i64, charges: &[i64], head_charge: i64) -> Vec<RotationRoot> {
    drives
        .iter()
        .filter(|id| **id <= head_drive)
        .map(|id| ("drives", *id))
        .chain(charges.iter().filter(|id| **id <= head_charge).map(|id| ("charging_processes", *id)))
        .collect()
}

/// A refresh that keeps a fold says why and for how long: a rebuild that
/// never publishes (a refusal, no room) leaves the published head served,
/// and only this line shows it. Ids only, never row content.
fn log_pending_fold(
    store: &LiveStore,
    vehicle_id: Uuid,
    cause: FoldCause,
    bound: &FoldBound,
    now_ms: i64,
) -> Result<(), LiveStoreError> {
    match store.rotation_requested(vehicle_id)? {
        Some(pending) => tracing::info!(
            %vehicle_id,
            ?cause,
            reason = pending.stored.as_str(),
            roots = pending.roots.as_str(),
            pending_secs = pending.age_secs(now_ms),
            pauses_live_service = pending.pauses_live_service(),
            "live head fold pending"
        ),
        None => {
            let due = store.fold_due(vehicle_id, bound)?;
            tracing::info!(%vehicle_id, ?cause, bound = ?due, "live head fold pending");
        }
    }
    Ok(())
}

/// The tables no live step carries that changed between the source the served
/// head was built from and the one the history view reflects, by name, and
/// `positions` when the view recorded an edit or removal of stored ones. Empty
/// while no view leads. Read from stored records on every turn, so a restart
/// loses nothing, and the import that builds the next head ends it.
///
/// `addresses` is not listed: a published session brings the addresses it
/// names, and nearly every new drive adds one. Checkpoints that cannot be
/// compared are not judged here: the refresh leaves those to a full import.
fn tables_behind_head(hub: &HubStore, vehicle_id: Uuid) -> Result<Vec<String>, OverlayError> {
    let Some((binding, view, rewritten)) = hub.history_refresh_basis_with_rewrites(vehicle_id)? else {
        return Ok(Vec::new());
    };
    let Some(head) = hub.history_position_checkpoint(&binding)? else { return Ok(Vec::new()) };
    let addresses = crate::source_db_schema::SourceTable::Addresses.name();
    let changes = view.refresh_changes(&head);
    // An earlier build's record cannot tell an append from an edit: both count.
    let rewritten = rewritten.unwrap_or_else(|| changes.as_ref().is_some_and(|found| found.may_rewrite_positions()));
    let mut tables = changes.map_or_else(Vec::new, |changes| changes.tables);
    tables.retain(|table| table.as_str() != addresses);
    if rewritten {
        tables.push(crate::source_db_schema::SourceTable::Positions.name().to_owned());
    }
    Ok(tables)
}

/// The base a request names, and the head the Hub serves now.
pub(crate) struct BaseQuery<'a> {
    pub vehicle_id: Uuid,
    pub base_receipt_id: &'a str,
    pub base_manifest_id: &'a str,
    pub base_manifest_sha256: &'a str,
    pub base_sequence: u64,
    pub base_live_sequence: u64,
    pub current: &'a LiveHeadIdentity,
}

#[derive(Clone)]
pub struct LiveOverlay {
    inner: Arc<Inner>,
}

struct Inner {
    writer: Mutex<LiveStore>,
    reader: Mutex<LiveStore>,
    packs_dir: PathBuf,
    bound: FoldBound,
    limits: LiveStepLimits,
    minimum_free_bytes: u64,
    /// The last JSON each session was sent with, so an unchanged session is
    /// not converted again on every turn. Lost at restart: one re-send.
    sent: Mutex<HashMap<(Uuid, &'static str, i64), u64>>,
    /// The packs of folded heads, for [`PACK_GRACE`] after the fold.
    retired: Mutex<HashMap<Sha256Digest, RetiredPack>>,
    /// One catch-up at a time.
    serial: tokio::sync::Mutex<()>,
}

struct RetiredPack {
    vehicle_id: Uuid,
    compressed_bytes: u64,
    retired_at: Instant,
}

impl RetiredPack {
    fn is_readable(&self) -> bool {
        self.retired_at.elapsed() < PACK_GRACE
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Persists the entries of `directory` with the platform's durable barrier.
fn sync_directory(directory: &Path) -> std::io::Result<()> {
    crate::platform::file_attempts::note_directory_sync(directory);
    let held = std::fs::File::open(directory)?;
    durable_sync_fd(std::os::fd::AsFd::as_fd(&held)).map_err(|error| std::io::Error::from_raw_os_error(error.errno))
}

fn json_hash(json: &str) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    json.hash(&mut hasher);
    hasher.finish()
}

/// A charge as sent: its own JSON and the JSON of every sample, so a sample
/// edited without a change to the charge is sent again too.
fn charge_hash(json: &str, samples: &[(i64, &str)]) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    json.hash(&mut hasher);
    samples.hash(&mut hasher);
    hasher.finish()
}

fn upsert(vehicle_id: Uuid, revision: i64, car_id: i64, entity: &str, entity_id: i64, payload: String) -> SyncMutation {
    SyncMutation {
        vehicle_id,
        revision,
        entity: entity.to_owned(),
        entity_id,
        car_id,
        operation: "upsert".to_owned(),
        payload_json: payload,
    }
}

/// The identity a live checkpoint holds for a head: the exact bytes of its
/// 1.5 manifest, and the head's own all-history commitment. That is the
/// `target_raw_sha256` the 1.4 changed set which published the head signed,
/// when there is one, so a 1.4 client that reached the head that way and then
/// selects 1.5 finds the value it holds. A head no changed set published (a
/// first head, or one reached only by a complete replacement) gives no client
/// a commitment to compare; it uses the digest over its ordered chunk digests.
/// Either way the overlay keeps the value it bound for the life of the head.
/// A head whose commitment is unknown (see [`established_commitment`]) gets
/// the chunk digest here too, but the overlay signs no step against it.
pub(crate) fn head_identity(
    signing: &ManifestSigning,
    admission: &PendingPhysicalV3Admission,
    hub: &HubStore,
) -> Result<LiveHeadIdentity, OverlayError> {
    identity_with(signing, admission, established_commitment(hub, admission)?)
}

/// The head's all-history commitment, when the Hub can establish it: the
/// one recorded when the head was admitted (every head this build admits has
/// one), else, for a head an earlier build admitted whose transition expired
/// before the record existed, the sealed-stage digest its kept record holds,
/// when that digest derives the head's own snapshot ID. The snapshot ID binds
/// the digest of the stage the head was built from, which is exactly what any
/// 1.4 changed set to the head signed. `None`: unknown (review H-8).
pub(crate) fn established_commitment(
    hub: &HubStore,
    admission: &PendingPhysicalV3Admission,
) -> Result<Option<String>, OverlayError> {
    if let Some(recorded) = hub.physical_v3_published_target_raw_sha256(admission.vehicle_id, &admission.receipt_id)? {
        return Ok(Some(recorded));
    }
    let kept = match hub.physical_v3_kept(admission.vehicle_id) {
        Ok(Some(kept)) => kept,
        // No kept stage, or a record this build cannot read: unknown.
        Ok(None) | Err(crate::db::StoreError::PhysicalV3AdmissionConflict) => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    let Ok(stage) = kept.stage.parse::<Sha256Digest>() else { return Ok(None) };
    let derives = crate::physical_publication::physical_v3_snapshot_id(stage, &binding_of(admission)) == admission.snapshot_id;
    Ok(derives.then(|| stage.to_string()))
}

fn identity_with(
    signing: &ManifestSigning,
    admission: &PendingPhysicalV3Admission,
    published: Option<String>,
) -> Result<LiveHeadIdentity, OverlayError> {
    let target_raw_sha256 = match published {
        Some(commitment) => commitment,
        None => admission.ordered_chunks_sha256.to_string(),
    };
    let manifest = signing
        .signed_physical_manifest_document_live(admission)
        .map_err(|error| OverlayError::Encode(error.to_string()))?;
    Ok(LiveHeadIdentity {
        manifest_id: admission.snapshot_id.to_string(),
        receipt_id: admission.receipt_id.clone(),
        manifest_sha256: Sha256Digest::of_bytes(&manifest).to_string(),
        sequence: admission.head_sequence,
        target_raw_sha256,
    })
}

/// The same head: everything but the commitment, which is bound once.
fn same_head(bound: &LiveHeadIdentity, current: &LiveHeadIdentity) -> bool {
    bound.receipt_id == current.receipt_id
        && bound.manifest_id == current.manifest_id
        && bound.manifest_sha256 == current.manifest_sha256
        && bound.sequence == current.sequence
}

fn binding_of(admission: &PendingPhysicalV3Admission) -> ProjectionBinding {
    ProjectionBinding {
        installation_id: admission.installation_id,
        account_id: admission.account_id,
        vehicle_id: admission.vehicle_id,
        generation: admission.manifest.generation,
        selected_car_id: admission.selected_car_id,
    }
}

/// The overlay the routes serve from: one per process, installed at start.
/// Routes read it per request, so the order of starting the router and the
/// history service does not matter.
#[derive(Default)]
pub(crate) struct LiveOverlaySlot {
    overlay: std::sync::RwLock<Option<LiveOverlay>>,
    /// Wakes the history service for an overlay catch-up (see
    /// [`install_catch_up_wake`]).
    catch_up: Mutex<Option<tokio::sync::mpsc::Sender<()>>>,
    /// Paired devices whose last `changes-since` could not negotiate the
    /// overlay (a 1.3 or 1.4 request: 1.6 and 1.7 keep the 1.4 request). They
    /// read only the physical head, so a change the overlay carries must
    /// still reach a new head for them. Kept for the process: after a
    /// restart a device is listed again by its next request.
    head_readers: Mutex<BTreeSet<Uuid>>,
}

impl LiveOverlaySlot {
    pub(crate) fn get(&self) -> Option<LiveOverlay> {
        self.overlay.read().unwrap_or_else(|poisoned| poisoned.into_inner()).clone()
    }

    fn set(&self, overlay: Option<LiveOverlay>) {
        *self.overlay.write().unwrap_or_else(|poisoned| poisoned.into_inner()) = overlay;
    }

    /// Asks the history service for a turn that brings the overlay and the
    /// App's packs up to the read model. A turn already queued covers it.
    pub(crate) fn wake_catch_up(&self) {
        if let Some(sender) = lock(&self.catch_up).as_ref() {
            let _ = sender.try_send(());
        }
    }

    /// Records how a device asked for changes: `live` when its request
    /// negotiated the overlay. A device newly seen reading only the head
    /// wakes a catch-up, so a change the overlay already carries goes on to a
    /// new head for it.
    pub(crate) fn note_changes_reader(&self, device_id: Uuid, live: bool) {
        let added = {
            let mut readers = lock(&self.head_readers);
            if live {
                readers.remove(&device_id);
                false
            } else {
                readers.insert(device_id)
            }
        };
        if added {
            self.wake_catch_up();
        }
    }

    fn head_readers(&self) -> Vec<Uuid> {
        lock(&self.head_readers).iter().copied().collect()
    }

    /// A slot of its own for a test, whose catch-up requests go to `sender`.
    #[cfg(test)]
    pub(crate) fn with_catch_up_wake(sender: tokio::sync::mpsc::Sender<()>) -> Self {
        Self { catch_up: Mutex::new(Some(sender)), ..Self::default() }
    }
}

pub(crate) fn process_slot() -> Arc<LiveOverlaySlot> {
    static SLOT: std::sync::OnceLock<Arc<LiveOverlaySlot>> = std::sync::OnceLock::new();
    Arc::clone(SLOT.get_or_init(Arc::default))
}

/// Serves `overlay` from the routes of this process.
/// Feeds the wait route from the refresh's change feed (see the wait route's
/// module documentation). Call inside the runtime that serves the routes.
pub fn forward_history_changes(feed: crate::runtime::history_refresh::HistoryChangeFeed, vehicle_id: Uuid) {
    crate::api::server::live_wait::forward_change_feed(feed, vehicle_id);
}

pub fn install(overlay: LiveOverlay) {
    process_slot().set(Some(overlay));
}

/// Where the live journal of the overlay this process serves stands for the
/// vehicle (see [`LiveOverlay::live_position`]): `Ok(None)` with no overlay
/// installed or no head bound, `Err` when the store could not be read.
pub(crate) fn served_live_position(vehicle_id: Uuid) -> Result<Option<(String, u64)>, OverlayError> {
    process_slot().get().map_or(Ok(None), |overlay| overlay.live_position(vehicle_id))
}

/// Where the routes of this process send a catch-up request: the first App
/// pairing (an overlay with nothing to serve skipped its earlier turns) and a
/// device that reads only the physical head.
pub fn install_catch_up_wake(sender: tokio::sync::mpsc::Sender<()>) {
    *lock(&process_slot().catch_up) = Some(sender);
}

/// Devices of this process that read only the physical head (see
/// [`LiveOverlaySlot::note_changes_reader`]); the history service checks
/// which of them are still paired.
pub fn head_only_readers() -> Vec<Uuid> {
    process_slot().head_readers()
}

/// Stops serving the overlay from the routes of this process.
pub fn uninstall() {
    process_slot().set(None);
}

/// What a catch-up decided in its first, blocking phase.
enum Plan {
    Done(CatchUp),
    Work(Box<Work>),
}

struct Work {
    identity: LiveHeadIdentity,
    binding: ProjectionBinding,
    car_id: i64,
    /// (drive ID, drive JSON) of every drive to publish: new ones, changed
    /// ones, and live ones whose stored route changed since it was last sent
    /// (a later recorder edit: an elevation back-fill, a terrain-style edit).
    /// Their rows are read from the recorder.
    drives: Vec<(i64, String)>,
    /// The stamp of each listed drive's stored route, remembered once sent.
    route_stamps: HashMap<i64, u64>,
    charges: Vec<(i64, String)>,
    samples: Vec<(i64, i64, String)>,
    /// A table no step carries changed since the head: see
    /// [`tables_behind_head`].
    tables_behind: bool,
}

impl LiveOverlay {
    /// Opens (creating) the overlay's store and pack directory under `dir`.
    pub fn open(dir: &Path) -> Result<Self, OverlayError> {
        Self::open_inner(dir, FoldBound::default(), LiveStepLimits::default(), 64 * 1024 * 1024)
    }

    fn open_inner(
        dir: &Path,
        bound: FoldBound,
        limits: LiveStepLimits,
        minimum_free_bytes: u64,
    ) -> Result<Self, OverlayError> {
        let packs_dir = dir.join("packs");
        // Every directory a journalled pack is reached through, made here (new
        // ones private, existing ones left as they are).
        create_directory_all_durably(&packs_dir.join("sha256")).map_err(LiveStoreError::from)?;
        // Retry the sync even for a directory that exists. A previous
        // start may have stopped after creating it but before its parent
        // was synced. Do this once, before opening the journal.
        let holder = dir.parent().filter(|parent| !parent.as_os_str().is_empty()).unwrap_or_else(|| Path::new("."));
        for directory in [holder, dir, packs_dir.as_path()] {
            sync_directory(directory).map_err(LiveStoreError::from)?;
        }
        // A step that was cut short leaves its temporary files, and no other
        // sweep looks in this folder. Nothing builds a step before this returns.
        if cleanup_stale_pack_staging(&packs_dir).is_err() {
            tracing::warn!("temporary files of an interrupted live step could not be removed");
        }
        let path = dir.join("live.sqlite");
        let overlay = Self {
            inner: Arc::new(Inner {
                writer: Mutex::new(LiveStore::open(&path)?),
                reader: Mutex::new(LiveStore::open(&path)?),
                packs_dir,
                bound,
                limits,
                minimum_free_bytes,
                sent: Mutex::new(HashMap::new()),
                retired: Mutex::new(HashMap::new()),
                serial: tokio::sync::Mutex::new(()),
            }),
        };
        overlay.remove_stale_packs();
        Ok(overlay)
    }

    /// The bound head's receipt and its live position for the vehicle, `None`
    /// with no head bound. Blocking (one short read). The wait route compares
    /// it: a step a catch-up commits is news to a waiting App even when the
    /// read model it publishes was committed in an earlier turn.
    pub(crate) fn live_position(&self, vehicle_id: Uuid) -> Result<Option<(String, u64)>, OverlayError> {
        let store = lock(&self.inner.reader);
        Ok(store.head(vehicle_id)?.map(|head| (head.identity.receipt_id, head.live_position)))
    }

    /// Brings the overlay up to the read model: binds it to the served head,
    /// publishes the sessions the history view lists above the head as live
    /// steps, and says whether the overlay carries the change.
    pub async fn catch_up<R: RouteSource>(
        &self,
        hub: &HubStore,
        cursor_key: &CursorKey,
        vehicle_id: Uuid,
        routes: &R,
        now_ms: i64,
    ) -> Result<CatchUp, OverlayError> {
        let _serial = self.inner.serial.lock().await;
        let plan = {
            let (this, hub, key) = (self.clone(), hub.clone(), cursor_key.clone());
            tokio::task::spawn_blocking(move || this.plan(&hub, &key, vehicle_id, now_ms))
                .await
                .map_err(|_| OverlayError::Worker)??
        };
        let work = match plan {
            Plan::Done(done) => return Ok(done),
            Plan::Work(work) => *work,
        };
        let sessions = if work.drives.is_empty() && work.charges.is_empty() {
            LiveSessionRows::default()
        } else {
            let drive_ids = work.drives.iter().map(|(id, _)| *id).collect();
            let charge_ids = work.charges.iter().map(|(id, _)| *id).collect();
            routes.sessions(drive_ids, charge_ids).await.map_err(OverlayError::Routes)?
        };
        let (this, key) = (self.clone(), cursor_key.clone());
        tokio::task::spawn_blocking(move || this.publish(&key, vehicle_id, work, &sessions, now_ms))
            .await
            .map_err(|_| OverlayError::Worker)?
    }

    /// Phase one (blocking): the head, the fold checks, the new sessions.
    fn plan(&self, hub: &HubStore, cursor_key: &CursorKey, vehicle_id: Uuid, now_ms: i64) -> Result<Plan, OverlayError> {
        let Some(admission) = hub.pending_physical_v3_control_admission_for_vehicle(vehicle_id)? else {
            return Ok(Plan::Done(CatchUp::Unavailable));
        };
        if !crate::db::physical_v3_admission_is_public(&admission) {
            return Ok(Plan::Done(CatchUp::Unavailable));
        }
        let signing = ManifestSigning::from_cursor_key(cursor_key);
        let published = established_commitment(hub, &admission)?;
        let mut identity = identity_with(&signing, &admission, published.clone())?;
        let binding = binding_of(&admission);
        let mut store = lock(&self.inner.writer);
        match store.head(vehicle_id)? {
            // The same head bound with another commitment than the one its
            // publication recorded (bound before the commitment was recorded
            // durably): with nothing signed yet it is corrected in place; once
            // a step carries the wrong value the head is folded into a new
            // one, as a head's commitment never changes between its steps.
            Some(head)
                if same_head(&head.identity, &identity)
                    && published.as_ref().is_some_and(|commitment| *commitment != head.identity.target_raw_sha256) =>
            {
                if !store.rebind_unsigned_commitment(vehicle_id, &identity)? {
                    store.request_rotation(vehicle_id, RotationReason::CommitmentRepair)?;
                    identity = head.identity;
                }
            }
            // The same head: the commitment it was bound with stays.
            Some(head) if same_head(&head.identity, &identity) => identity = head.identity,
            existing => {
                let seed = HeadSeed::from_head_packs(&admission.manifest, &binding, hub.packs_dir())?;
                if existing.is_some() {
                    // First, so no request falls between the journal and the grace.
                    self.retire_packs(vehicle_id, store.journal_packs(vehicle_id)?);
                    store.rotate_head(vehicle_id, &identity, &seed, 0, now_ms)?;
                    lock(&self.inner.sent).retain(|(vehicle, _, _), _| *vehicle != vehicle_id);
                    drop(store);
                    self.remove_stale_packs();
                    store = lock(&self.inner.writer);
                } else {
                    store.activate_head(vehicle_id, &identity, &seed, 0)?;
                }
            }
        }
        // A head whose commitment the Hub cannot establish signs no step: a
        // 1.4 client that reached it through a changed set holds a value the
        // Hub no longer knows (review H-8). One an earlier build already
        // signed steps for is folded now; otherwise it serves its no-ops and
        // is folded into a new head, whose commitment is recorded, as soon as
        // there is something to publish.
        let commitment_unknown = published.is_none();
        if commitment_unknown && store.head(vehicle_id)?.is_some_and(|head| head.high_water > 0) {
            store.request_rotation(vehicle_id, RotationReason::CommitmentUnknown)?;
        }
        match store.overlay_state(vehicle_id, &self.inner.bound)? {
            OverlayState::FoldRequired(cause) => {
                log_pending_fold(&store, vehicle_id, cause, &self.inner.bound, now_ms)?;
                return Ok(Plan::Done(CatchUp::Fold(cause)));
            }
            OverlayState::Unavailable => return Ok(Plan::Done(CatchUp::Unavailable)),
            OverlayState::Serving | OverlayState::ServingSessions => {}
        }
        // Said, not folded: a fold would hold back every live step until the
        // rebuild ends, and the steps of this head are not in doubt.
        let behind = tables_behind_head(hub, vehicle_id)?;
        let tables_behind = !behind.is_empty();
        if tables_behind {
            tracing::info!(
                %vehicle_id,
                tables = ?behind,
                "live sync does not carry these changed tables; a new head is needed"
            );
        }
        let nothing = |car_id: i64| Work {
            identity: identity.clone(),
            binding: binding.clone(),
            car_id,
            drives: Vec::new(),
            route_stamps: HashMap::new(),
            charges: Vec::new(),
            samples: Vec::new(),
            tables_behind,
        };
        let Some(mut sessions) = hub.live_overlay_sessions(vehicle_id)? else {
            // Nothing is ahead of the head; an interrupted earlier turn may
            // still have rows waiting for their step.
            return Self::unless_unsignable(&store, vehicle_id, commitment_unknown, nothing(binding.selected_car_id));
        };
        // A session at or below the head's highest source ID belongs to the head.
        // One the view removed is a deletion, one whose rows it wrote an edit:
        // a step can carry neither. One it only re-read (it shares a source
        // checkpoint range with a new session) and wrote unchanged is neither.
        let (head_drive, head_charge) = store.source_session_bounds(vehicle_id, || {
            HeadSeed::from_head_packs(&admission.manifest, &binding, hub.packs_dir())
        })?;
        let removed = roots_at_or_below(&sessions.removed_drive_ids, head_drive, &sessions.removed_charge_ids, head_charge);
        if !removed.is_empty() {
            store.request_rotation_for(vehicle_id, RotationReason::Tombstone, &removed)?;
            return Ok(Plan::Done(CatchUp::Fold(FoldCause::UnpublishableChange)));
        }
        let edited = roots_at_or_below(&sessions.changed_drive_ids, head_drive, &sessions.changed_charge_ids, head_charge);
        if !edited.is_empty() {
            store.request_rotation_for(vehicle_id, RotationReason::HeadRootEdit, &edited)?;
            return Ok(Plan::Done(CatchUp::Fold(FoldCause::UnpublishableChange)));
        }
        // What the head holds unchanged is not the overlay's to publish.
        sessions.drives.retain(|(id, _)| *id > head_drive);
        sessions.drive_routes.retain(|(id, _)| *id > head_drive);
        sessions.charges.retain(|(id, _)| *id > head_charge);
        sessions.charge_samples.retain(|(charge, _, _)| *charge > head_charge);
        // A live session the read model no longer holds was deleted in the
        // recorder. A step never deletes: the head is folded, and the new head
        // reaches the App without it.
        let live_drives = store.live_ids(vehicle_id, "drives")?;
        let live_charges = store.live_ids(vehicle_id, "charging_processes")?;
        let listed_drives: BTreeSet<i64> = sessions.drives.iter().map(|(id, _)| *id).collect();
        let listed_charges: BTreeSet<i64> = sessions.charges.iter().map(|(id, _)| *id).collect();
        let gone: Vec<RotationRoot> = live_drives
            .iter()
            .filter(|id| **id > head_drive && !listed_drives.contains(id))
            .map(|id| ("drives", *id))
            .chain(
                live_charges
                    .iter()
                    .filter(|id| **id > head_charge && !listed_charges.contains(id))
                    .map(|id| ("charging_processes", *id)),
            )
            .collect();
        if !gone.is_empty() {
            store.request_rotation_for(vehicle_id, RotationReason::Tombstone, &gone)?;
            return Ok(Plan::Done(CatchUp::Fold(FoldCause::UnpublishableChange)));
        }
        let mut samples_of: BTreeMap<i64, Vec<(i64, &str)>> = BTreeMap::new();
        for (charge, id, json) in &sessions.charge_samples {
            samples_of.entry(*charge).or_default().push((*id, json.as_str()));
        }
        let charge_stamps: Vec<(i64, u64)> = sessions
            .charges
            .iter()
            .map(|(id, json)| (*id, charge_hash(json, samples_of.get(id).map_or(&[][..], Vec::as_slice))))
            .collect();
        let routes: HashMap<i64, u64> = sessions.drive_routes.iter().copied().collect();
        let (drives, charges, samples) = {
            let sent = lock(&self.inner.sent);
            let unchanged = |table: &'static str, id: i64, hash: u64| sent.get(&(vehicle_id, table, id)) == Some(&hash);
            let drives: Vec<(i64, String)> = sessions
                .drives
                .iter()
                .filter(|(id, json)| !unchanged("drives", *id, json_hash(json)))
                .cloned()
                .collect();
            let charges: Vec<(i64, String)> = sessions
                .charges
                .iter()
                .zip(&charge_stamps)
                .filter(|(_, (id, stamp))| !unchanged("charging_processes", *id, *stamp))
                .map(|(charge, _)| charge.clone())
                .collect();
            let charge_ids: BTreeSet<i64> = charges.iter().map(|(id, _)| *id).collect();
            let samples: Vec<(i64, i64, String)> =
                sessions.charge_samples.iter().filter(|(charge, _, _)| charge_ids.contains(charge)).cloned().collect();
            // A drive the overlay holds whose stored route is not the one its
            // positions were last sent from is read again. After a restart
            // every live drive is compared once; an unchanged row is not
            // stored again.
            let mut drives = drives;
            let listed: BTreeSet<i64> = drives.iter().map(|(id, _)| *id).collect();
            drives.extend(
                sessions
                    .drives
                    .iter()
                    .filter(|(id, _)| live_drives.contains(id) && !listed.contains(id))
                    .filter(|(id, _)| routes.get(id).is_some_and(|stamp| !unchanged("routes", *id, *stamp)))
                    .cloned(),
            );
            (drives, charges, samples)
        };
        // A sample the overlay holds that the read model no longer lists was
        // deleted: fold, as for a deleted session.
        for (charge, _) in &charges {
            if !live_charges.contains(charge) {
                continue;
            }
            let listed: BTreeSet<i64> = samples_of.get(charge).into_iter().flatten().map(|(id, _)| *id).collect();
            let gone: Vec<RotationRoot> = store
                .child_ids(vehicle_id, "charges", *charge)?
                .into_iter()
                .filter(|id| !listed.contains(id))
                .map(|id| ("charges", id))
                .collect();
            if !gone.is_empty() {
                let gone: Vec<RotationRoot> = std::iter::once(("charging_processes", *charge)).chain(gone).collect();
                store.request_rotation_for(vehicle_id, RotationReason::Tombstone, &gone)?;
                return Ok(Plan::Done(CatchUp::Fold(FoldCause::UnpublishableChange)));
            }
        }
        let work = Work {
            identity,
            binding,
            car_id: sessions.car_id,
            drives,
            route_stamps: routes,
            charges,
            samples,
            tables_behind,
        };
        Self::unless_unsignable(&store, vehicle_id, commitment_unknown, work)
    }

    /// `work`, unless it would sign a step against a head whose commitment
    /// is unknown: then the head is folded instead.
    fn unless_unsignable(
        store: &LiveStore,
        vehicle_id: Uuid,
        commitment_unknown: bool,
        work: Work,
    ) -> Result<Plan, OverlayError> {
        let publishes = !work.drives.is_empty() || !work.charges.is_empty() || store.pending_summary(vehicle_id)?.rows > 0;
        if commitment_unknown && publishes {
            store.request_rotation(vehicle_id, RotationReason::CommitmentUnknown)?;
            return Ok(Plan::Done(CatchUp::Fold(FoldCause::UnpublishableChange)));
        }
        Ok(Plan::Work(Box::new(work)))
    }

    /// Phase two (blocking): store the recorder's exact rows of the sessions,
    /// and publish every step that is pending.
    fn publish(
        &self,
        cursor_key: &CursorKey,
        vehicle_id: Uuid,
        work: Work,
        sessions: &LiveSessionRows,
        now_ms: i64,
    ) -> Result<CatchUp, OverlayError> {
        let mut store = lock(&self.inner.writer);
        let head = store.head(vehicle_id)?.ok_or(LiveStoreError::NoHead)?;
        if head.identity != work.identity {
            // The head moved between the phases; the next turn starts over.
            return Ok(CatchUp::Unavailable);
        }
        let exact = exact_rows_by_key(exact_session_rows(sessions)?);
        // A session the recorder no longer holds is left to the next turn:
        // the view drops it, and a live one that is gone folds.
        let drives: Vec<&(i64, String)> = work.drives.iter().filter(|(id, _)| exact.contains_key(&("drives", *id))).collect();
        let charges: Vec<&(i64, String)> =
            work.charges.iter().filter(|(id, _)| exact.contains_key(&("charging_processes", *id))).collect();
        // A position of a live drive that the recorder no longer holds was
        // deleted: a step cannot delete.
        let live_drives = store.live_ids(vehicle_id, "drives")?;
        for (drive_id, _) in &drives {
            if !live_drives.contains(drive_id) {
                continue;
            }
            let route: BTreeSet<i64> = exact
                .values()
                .filter(|row| row.table == "positions" && row.int("drive_id") == Some(*drive_id))
                .map(|row| row.id)
                .collect();
            let gone: Vec<RotationRoot> = store
                .child_ids(vehicle_id, "positions", *drive_id)?
                .into_iter()
                .filter(|id| !route.contains(id))
                .map(|id| ("positions", id))
                .collect();
            if !gone.is_empty() {
                let gone: Vec<RotationRoot> = std::iter::once(("drives", *drive_id)).chain(gone).collect();
                store.request_rotation_for(vehicle_id, RotationReason::Tombstone, &gone)?;
                return Ok(CatchUp::Fold(FoldCause::UnpublishableChange));
            }
        }
        let closed_charges: BTreeSet<i64> = charges
            .iter()
            .filter(|(_, json)| {
                serde_json::from_str::<crate::hub_pack::ProjectionCharge>(json)
                    .is_ok_and(|charge| charge.end_date_ms.is_some())
            })
            .map(|(id, _)| *id)
            .collect();
        // A sample the view listed that the recorder no longer holds was
        // deleted after the view committed: it is never converted from the
        // view and signed. One the overlay already published folds (a step
        // cannot delete); one it never sent is left out, as a full
        // publication of the recorder leaves it out.
        let mut samples: Vec<&(i64, i64, String)> = Vec::with_capacity(work.samples.len());
        // The view's samples left out because the recorder no longer held
        // them: what was sent for their charge is not what the view lists.
        let mut left_out: BTreeSet<(i64, i64)> = BTreeSet::new();
        for sample in &work.samples {
            let (charge, id, _) = sample;
            if !closed_charges.contains(charge) {
                // A sample of a charge that is not closed has no root to join.
                continue;
            }
            if !exact.contains_key(&("charges", *id)) {
                if store.child_ids(vehicle_id, "charges", *charge)?.contains(id) {
                    store.request_rotation_for(
                        vehicle_id,
                        RotationReason::Tombstone,
                        &[("charging_processes", *charge), ("charges", *id)],
                    )?;
                    return Ok(CatchUp::Fold(FoldCause::UnpublishableChange));
                }
                left_out.insert((*charge, *id));
                continue;
            }
            samples.push(sample);
        }
        let mut mutations = Vec::new();
        let mut revision = head.applied_revision;
        let mut push = |mutations: &mut Vec<SyncMutation>, entity: &str, entity_id: i64, payload: String| {
            revision += 1;
            mutations.push(upsert(vehicle_id, revision, work.car_id, entity, entity_id, payload));
        };
        for (id, json) in &drives {
            push(&mut mutations, "drive", *id, json.clone());
        }
        for (id, json) in &charges {
            push(&mut mutations, "charge", *id, json.clone());
        }
        for (_, id, json) in samples {
            push(&mut mutations, "charge_sample", *id, json.clone());
        }
        if !mutations.is_empty() {
            match store.apply_mutations_exact(vehicle_id, &mutations, &exact)? {
                ApplyOutcome::Applied { .. } => {}
                ApplyOutcome::NeedsRotation(_) => return Ok(CatchUp::Fold(FoldCause::UnpublishableChange)),
            }
        }
        let mut steps = 0_u32;
        loop {
            let outcome = {
                let context = StepContext {
                    binding: &work.binding,
                    cursor_key,
                    packs_dir: &self.inner.packs_dir,
                    minimum_free_bytes: self.inner.minimum_free_bytes,
                    limits: self.inner.limits,
                };
                store.prepare_step(vehicle_id, &context)?
            };
            match outcome {
                PrepareOutcome::Nothing => break,
                PrepareOutcome::NeedsRotation(_) => return Ok(CatchUp::Fold(FoldCause::UnpublishableChange)),
                PrepareOutcome::Step(mut step) => {
                    store.commit_step(&mut step, now_ms)?;
                    steps += 1;
                }
            }
        }
        // Only now is the content stored and published: remember what was sent.
        let mut sent = lock(&self.inner.sent);
        for (id, json) in &drives {
            sent.insert((vehicle_id, "drives", *id), json_hash(json));
            if let Some(stamp) = work.route_stamps.get(id) {
                sent.insert((vehicle_id, "routes", *id), *stamp);
            }
        }
        // A charge's stamp is of what this step sent: the view's samples less
        // those the recorder no longer held. A sample left out and then
        // restored unchanged leaves the view as it was, so the view's stamp
        // differs from this one and the charge is sent again with it (review
        // round 3); one that stays deleted leaves the view, which then stamps
        // as sent.
        let mut sent_samples: BTreeMap<i64, Vec<(i64, &str)>> = BTreeMap::new();
        for (charge, id, json) in &work.samples {
            if !left_out.contains(&(*charge, *id)) {
                sent_samples.entry(*charge).or_default().push((*id, json.as_str()));
            }
        }
        for (id, json) in &charges {
            let stamp = charge_hash(json, sent_samples.get(id).map_or(&[][..], Vec::as_slice));
            sent.insert((vehicle_id, "charging_processes", *id), stamp);
        }
        drop(sent);
        let live_sequence = store.head(vehicle_id)?.map_or(0, |head| head.live_position);
        Ok(if work.tables_behind {
            CatchUp::ServingSessions { steps, live_sequence }
        } else {
            CatchUp::Serving { steps, live_sequence }
        })
    }

    // -- The reader side, for the routes. ------------------------------------

    /// Resolves a 1.5 base against the store, in the order of the profile's
    /// `live_rules.base_resolution`. Blocking (one short read).
    pub(crate) fn resolve(&self, query: &BaseQuery<'_>) -> Result<LiveAnswer, OverlayError> {
        let store = lock(&self.inner.reader);
        let active = store.head(query.vehicle_id)?;
        let current = query.current;
        let named = |identity: &LiveHeadIdentity| {
            identity.manifest_id == query.base_manifest_id
                && identity.manifest_sha256 == query.base_manifest_sha256
                && identity.sequence == query.base_sequence
        };
        // The head the store holds for the head to serve: its position and
        // high-water mark. A head the store has not caught up to is at 0.
        let serving = active.as_ref().filter(|head| head.identity.receipt_id == current.receipt_id);
        let (position, high_water) = serving.map_or((0, 0), |head| (head.live_position, head.high_water));
        if query.base_receipt_id == current.receipt_id {
            if !named(current) {
                return Ok(LiveAnswer::Unrecorded);
            }
        } else if let Some(head) = active.as_ref().filter(|head| head.identity.receipt_id == query.base_receipt_id) {
            // The store's own head, not yet rotated away from.
            return Ok(if named(&head.identity) { LiveAnswer::RebaseHeadChanged } else { LiveAnswer::Unrecorded });
        } else {
            return Ok(match store.ledger_entry(query.vehicle_id, query.base_receipt_id)? {
                Some((identity, _, _)) if named(&identity) => LiveAnswer::RebaseHeadChanged,
                _ => LiveAnswer::Unrecorded,
            });
        }
        // A fold for a change a step cannot carry leaves the head's signed
        // steps intact, and no step is signed while it waits: the head keeps
        // being served (a no-op or its next step) until the rebuild publishes
        // the new one, as the 1.4 route serves it meanwhile. Only a head whose
        // own steps are in doubt pauses.
        if serving.is_some()
            && store.rotation_requested(query.vehicle_id)?.is_some_and(|pending| pending.pauses_live_service())
        {
            return Ok(LiveAnswer::Paused);
        }
        if query.base_live_sequence > high_water {
            return Ok(LiveAnswer::Unrecorded);
        }
        if query.base_live_sequence > position {
            drop(store);
            self.request_rotation(query.vehicle_id, RotationReason::LiveRegression)?;
            return Ok(LiveAnswer::Paused);
        }
        if query.base_live_sequence == position {
            return Ok(LiveAnswer::NoOp { live_sequence: position });
        }
        match store.journal_entry(query.vehicle_id, &current.receipt_id, query.base_live_sequence + 1)? {
            Some(entry) => Ok(LiveAnswer::Step(Box::new(entry))),
            None => {
                // The step after a position the store holds is missing (a
                // lost journal tail): a rebase needs a newer head, so the
                // head is folded and the request waits.
                drop(store);
                self.request_rotation(query.vehicle_id, RotationReason::LiveRegression)?;
                Ok(LiveAnswer::Paused)
            }
        }
    }

    /// The all-history commitment the overlay bound for the vehicle's head:
    /// what every live step of the head signs as `target_raw_sha256`.
    #[cfg(test)]
    pub(crate) fn bound_commitment(&self, vehicle_id: Uuid) -> Option<String> {
        lock(&self.inner.reader).head(vehicle_id).ok().flatten().map(|head| head.identity.target_raw_sha256)
    }

    /// Stores read-model mutations as pending live rows, as a catch-up does
    /// before it publishes them (tests that need a step to sign).
    #[cfg(test)]
    pub(crate) fn apply_for_test(&self, vehicle_id: Uuid, mutations: &[SyncMutation]) -> ApplyOutcome {
        lock(&self.inner.writer).apply_mutations(vehicle_id, mutations).expect("apply mutations")
    }

    /// Asks for a fold. A turn that is publishing holds the writer for a
    /// while; the request is then left to the next one, never waited for.
    fn request_rotation(&self, vehicle_id: Uuid, reason: RotationReason) -> Result<(), OverlayError> {
        match self.inner.writer.try_lock() {
            Ok(store) => Ok(store.request_rotation(vehicle_id, reason)?),
            Err(std::sync::TryLockError::Poisoned(poisoned)) => Ok(poisoned.into_inner().request_rotation(vehicle_id, reason)?),
            Err(std::sync::TryLockError::WouldBlock) => Ok(()),
        }
    }

    /// Where the pack of a live step named by its digest lives, and the vehicle
    /// whose grant decides who may read it: a pack of the journal, or one a fold
    /// retired within the grace.
    pub(crate) fn pack(&self, digest: Sha256Digest) -> Result<Option<(Uuid, StoredPack)>, OverlayError> {
        let name = digest.to_string();
        let journalled = lock(&self.inner.reader).journal_pack(&name)?;
        let found = journalled.or_else(|| {
            lock(&self.inner.retired)
                .get(&digest)
                .filter(|pack| pack.is_readable())
                .map(|pack| (pack.vehicle_id, pack.compressed_bytes))
        });
        let Some((vehicle_id, compressed_bytes)) = found else {
            return Ok(None);
        };
        let path = self.inner.packs_dir.join("sha256").join(format!("{name}.sqlite.zst"));
        Ok(Some((vehicle_id, StoredPack { digest, compressed_bytes, path })))
    }

    /// Keeps the packs of a head about to be folded readable for the grace.
    fn retire_packs(&self, vehicle_id: Uuid, packs: Vec<(String, u64)>) {
        let retired_at = Instant::now();
        let mut retired = lock(&self.inner.retired);
        for (digest, compressed_bytes) in packs {
            if let Ok(digest) = digest.parse::<Sha256Digest>() {
                retired.insert(digest, RetiredPack { vehicle_id, compressed_bytes, retired_at });
            }
        }
    }

    /// The live rows the overlay holds for a vehicle (tests compare them with
    /// a full publication).
    #[cfg(test)]
    pub(crate) fn live_rows(&self, vehicle_id: Uuid) -> Vec<crate::sync::physical_live::LiveRow> {
        lock(&self.inner.reader).rows(vehicle_id, true).expect("live rows")
    }

    /// Removes the pack files that no journal names and no grace keeps. No step
    /// is being built while this runs: the overlay is opening, or the turn that
    /// calls it is the only writer.
    fn remove_stale_packs(&self) {
        let Ok(mut kept) = lock(&self.inner.writer).journal_pack_digests() else { return };
        {
            let mut retired = lock(&self.inner.retired);
            retired.retain(|_, pack| pack.is_readable());
            kept.extend(retired.keys().map(Sha256Digest::to_string));
        }
        let Ok(entries) = std::fs::read_dir(self.inner.packs_dir.join("sha256")) else { return };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.strip_suffix(".sqlite.zst").is_some_and(|digest| !kept.contains(digest)) {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
}

#[cfg(test)]
mod slot_tests {
    use super::*;

    /// Review H-1: a device whose request cannot negotiate the overlay is
    /// listed as a head reader (waking one catch-up, so what the overlay
    /// already carries goes on to a new head), and leaves the list once it
    /// asks the 1.5 way.
    #[test]
    fn a_head_only_reader_is_listed_once_and_wakes_one_catch_up() {
        let (sender, mut woken) = tokio::sync::mpsc::channel(1);
        let slot = LiveOverlaySlot::with_catch_up_wake(sender);
        let (old_app, new_app) = (Uuid::from_u128(14), Uuid::from_u128(15));
        slot.note_changes_reader(new_app, true);
        assert!(woken.try_recv().is_err(), "an App that negotiates the overlay needs no head");
        assert!(slot.head_readers().is_empty());
        slot.note_changes_reader(old_app, false);
        assert_eq!(woken.try_recv(), Ok(()), "a new head reader wakes a catch-up");
        slot.note_changes_reader(old_app, false);
        assert!(woken.try_recv().is_err(), "a known head reader wakes nothing");
        assert_eq!(slot.head_readers(), vec![old_app]);
        // The App was updated: it asks the 1.5 way and needs no head of its own.
        slot.note_changes_reader(old_app, true);
        assert!(slot.head_readers().is_empty());
    }

    /// Review H-9: a pairing wakes a catch-up; without a history service
    /// installed it is a no-op.
    #[test]
    fn a_catch_up_request_reaches_the_installed_service_and_coalesces() {
        LiveOverlaySlot::default().wake_catch_up();
        let (sender, mut woken) = tokio::sync::mpsc::channel(1);
        let slot = LiveOverlaySlot::with_catch_up_wake(sender);
        slot.wake_catch_up();
        slot.wake_catch_up();
        assert_eq!(woken.try_recv(), Ok(()));
        assert!(woken.try_recv().is_err(), "one queued request covers both");
    }
}

/// Changes of the small tables no live step carries, through a real store,
/// served head and catch-up; the two source checkpoints are synthetic.
#[cfg(test)]
mod table_change_tests {
    use serde_json::{Value, json};

    use super::*;
    use crate::runtime::history_rebuild::{PackCatchUp, pack_catch_up};

    /// Nothing here lists a session, so the recorder is never asked for one.
    struct NoSessions;

    impl RouteSource for NoSessions {
        async fn sessions(&self, _drive_ids: Vec<i64>, _charge_ids: Vec<i64>) -> Result<LiveSessionRows, String> {
            Err("no session changed".to_owned())
        }
    }

    struct Fixture {
        store: HubStore,
        key: CursorKey,
        binding: ProjectionBinding,
        run_id: Uuid,
        /// The source checkpoint the served head was built from.
        checkpoint: Value,
        overlay: LiveOverlay,
        _temp: tempfile::TempDir,
    }

    impl Fixture {
        /// A store serving the head of one committed import.
        fn new() -> Self {
            let temp = crate::private_tempdir().expect("private test root");
            let store = HubStore::initialize(temp.path().join("store")).expect("store");
            let key = CursorKey::from_bytes([0x2a; 32]);
            let gate = store.try_acquire_publication_gate().expect("gate");
            let (binding, candidate) =
                crate::sync::physical_fragments::tests::public_admission_candidate_fixture_for_source_and_sequence(
                    &temp.path().join("head"),
                    &store,
                    &key,
                    1,
                    "table-changes",
                    1,
                );
            let head = store.stage_pending_physical_v3_admission(&gate, candidate).expect("served head");
            drop(gate);
            let (run_id, generation) = (Uuid::from_u128(0x51), Uuid::from_u128(0x52));
            let digest = Sha256Digest::of_bytes(b"synthetic kept archive").to_string();
            let kept = json!({
                "stage": digest,
                "source": "",
                "archive": {"generation": generation, "format": 1, "digest": digest, "bytes": 1, "decoded_bytes": 1},
            });
            let checkpoint = serde_json::to_value(crate::source_db_reader::handback_checkpoints(4, 3).0).expect("checkpoint");
            let overlay = LiveOverlay::open(&temp.path().join("overlay")).expect("overlay");
            let fixture = Self { store, key, binding, run_id, checkpoint, overlay, _temp: temp };
            fixture.put("physical_v3_kept", &kept);
            fixture.put(
                "physical_v3_import_revision",
                &json!({"run_id": run_id, "kept": generation, "head": head.snapshot_id}),
            );
            fixture.put(
                "history_position_checkpoint",
                &json!({
                    "run_id": run_id, "binding": fixture.binding, "kept": kept, "checkpoint": fixture.checkpoint,
                }),
            );
            fixture
        }

        fn put(&self, record: &str, value: &Value) {
            self.store
                .open()
                .expect("catalogue")
                .execute(
                    "INSERT OR REPLACE INTO hub_metadata(key, value) VALUES (?1, ?2)",
                    [format!("{record}:{}", self.binding.vehicle_id), value.to_string()],
                )
                .expect("store the record");
        }

        /// The incremental refresh found one more row in each of `tables` and
        /// no changed drive or charge.
        fn refresh(&self, tables: &[&str], superseded: bool) {
            let mut checkpoint = self.checkpoint.clone();
            let mut found = BTreeSet::new();
            for list in ["tables", "value_tables"] {
                for table in checkpoint["basis"][list].as_array_mut().expect("table digests") {
                    let name = table["table"].as_str().expect("table name").to_owned();
                    if tables.contains(&name.as_str()) {
                        table["rows"] = json!(table["rows"].as_u64().expect("row count") + 1);
                        found.insert(name);
                    }
                }
            }
            assert_eq!(found.len(), tables.len(), "every table is part of the refresh basis: {found:?}");
            self.put(
                "history_refresh_view",
                &json!({
                    "binding": self.binding, "checkpoint": checkpoint, "superseded": superseded,
                    "drives": [], "charges": [], "revision": self.run_id,
                    "changed": {"drives": [], "charges": [], "removed_drives": [], "removed_charges": []},
                }),
            );
        }

        async fn catch_up(&self) -> CatchUp {
            self.overlay
                .catch_up(&self.store, &self.key, self.binding.vehicle_id, &NoSessions, 1_000)
                .await
                .expect("catch-up")
        }
    }

    const CURRENT: CatchUp = CatchUp::Serving { steps: 0, live_sequence: 0 };
    const BEHIND: CatchUp = CatchUp::ServingSessions { steps: 0, live_sequence: 0 };

    /// One software update and one vehicle state, and nothing else: no live
    /// step carries them, so the turn asks for a new head, also when every
    /// paired App is on live sync, and does not pause the steps for it.
    #[tokio::test]
    async fn one_update_and_one_state_alone_ask_for_a_new_head() {
        let fixture = Fixture::new();
        assert_eq!(fixture.catch_up().await, CURRENT, "nothing changed since the head");

        fixture.refresh(&["updates", "states"], false);
        assert!(fixture.store.history_refresh_view_is_ahead(fixture.binding.vehicle_id).expect("view"));
        assert_eq!(
            tables_behind_head(&fixture.store, fixture.binding.vehicle_id).expect("tables"),
            ["states", "updates"]
        );
        // Every turn says so until a new head is built, not only the first.
        for _ in 0..2 {
            let caught_up = fixture.catch_up().await;
            assert_eq!(caught_up, BEHIND);
            assert_eq!(pack_catch_up(caught_up.overlay_state(), false), PackCatchUp::PublishHeadDaily);
        }
        let pending = lock(&fixture.overlay.inner.writer).rotation_requested(fixture.binding.vehicle_id).expect("rotation");
        assert!(pending.is_none(), "live steps go on while the rebuild waits");

        // The full import reconciled the read model: the view leads no more.
        fixture.refresh(&["updates", "states"], true);
        assert_eq!(fixture.catch_up().await, CURRENT);
    }

    #[tokio::test]
    async fn a_car_or_setting_asks_for_a_new_head_and_an_address_does_not() {
        let fixture = Fixture::new();
        for table in ["cars", "car_settings", "settings"] {
            fixture.refresh(&[table], false);
            assert_eq!(fixture.catch_up().await, BEHIND, "{table}");
        }
        // A session brings the addresses it names; a new one starts no rebuild.
        fixture.refresh(&["addresses"], false);
        let caught_up = fixture.catch_up().await;
        assert_eq!(caught_up, CURRENT);
        assert_eq!(pack_catch_up(caught_up.overlay_state(), false), PackCatchUp::LiveOverlay);
    }

    /// An edited parked position is in no session, so no live step shows it.
    /// The view's record keeps asking for a head, across turns and a restart,
    /// until a full import supersedes it.
    #[tokio::test]
    async fn a_rewritten_position_asks_for_a_new_head_until_one_exists() {
        let fixture = Fixture::new();
        // The view's first stored range has gained a row.
        let view = |rewritten: Option<bool>, superseded: bool| {
            let mut checkpoint = fixture.checkpoint.clone();
            let count = checkpoint["ranges"][0]["count"].as_u64().expect("row count");
            checkpoint["ranges"][0]["count"] = json!(count + 1);
            let mut view = json!({
                "binding": fixture.binding, "checkpoint": checkpoint, "superseded": superseded,
                "drives": [], "charges": [], "revision": fixture.run_id,
                "changed": {"drives": [], "charges": [], "removed_drives": [], "removed_charges": []},
            });
            if let Some(rewritten) = rewritten {
                view["positions_rewritten"] = json!(rewritten);
            }
            fixture.put("history_refresh_view", &view);
        };
        // An ordinary append.
        view(Some(false), false);
        assert_eq!(fixture.catch_up().await, CURRENT);

        view(Some(true), false);
        assert_eq!(fixture.catch_up().await, BEHIND);
        let restarted = LiveOverlay::open(&fixture._temp.path().join("overlay")).expect("overlay");
        let caught_up = restarted
            .catch_up(&fixture.store, &fixture.key, fixture.binding.vehicle_id, &NoSessions, 2_000)
            .await
            .expect("catch-up");
        assert_eq!(caught_up, BEHIND);

        // An earlier build's record cannot tell an append from an edit.
        view(None, false);
        assert_eq!(fixture.catch_up().await, BEHIND);

        view(Some(true), true);
        assert_eq!(fixture.catch_up().await, CURRENT);
    }

    /// A Hub that is stopped while it builds a step leaves temporary files in the
    /// overlay's own staging folder. The next start removes them.
    #[test]
    fn opening_the_overlay_removes_the_files_of_an_interrupted_step() {
        use std::os::unix::fs::PermissionsExt as _;

        let temp = crate::private_tempdir().expect("private test root");
        let dir = temp.path().join("overlay");
        let staging = dir.join("packs/.staging");
        std::fs::create_dir_all(&staging).expect("staging folder");
        std::fs::set_permissions(&staging, std::fs::Permissions::from_mode(0o700)).expect("private staging");
        let leftovers = ["physical-delta-aB3dE9.sqlite", "physical-delta-Zz0Yy1.zst"].map(|name| staging.join(name));
        for path in &leftovers {
            std::fs::write(path, b"half a step").expect("leftover");
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600)).expect("private file");
        }
        LiveOverlay::open(&dir).expect("overlay");
        assert!(leftovers.iter().all(|path| !path.exists()));
    }

    /// No live journal is made until the directory entries above it are
    /// persisted, also when a failed start left some directories behind.
    #[test]
    fn live_pack_directory_failed_parent_sync_stops_every_open() {
        use crate::platform::private_directory::with_directory_sync_faults;

        let temp = crate::private_tempdir().expect("private test root");
        let dir = temp.path().join("overlay");
        for attempt in ["fresh", "retry"] {
            let (opened, calls) = with_directory_sync_faults(|| LiveOverlay::open(&dir));
            assert!(opened.is_err(), "{attempt}");
            assert!(!calls.is_empty(), "{attempt}");
            assert!(!dir.join("live.sqlite").exists(), "{attempt}");
        }
    }

    /// Directories that are already there may never have been persisted.
    #[test]
    fn live_pack_directory_existing_tree_passes_the_parent_syncs() {
        use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};

        use crate::platform::private_directory::{with_directory_sync_faults, with_sync_observations};

        let temp = crate::private_tempdir().expect("private test root");
        let dir = temp.path().join("overlay");
        let packs = dir.join("packs");
        let objects = packs.join("sha256");
        std::fs::create_dir_all(&objects).expect("existing tree");
        for path in [&dir, &packs, &objects] {
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o750)).expect("mode");
        }

        let (opened, _) = with_directory_sync_faults(|| LiveOverlay::open(&dir));
        assert!(opened.is_err());
        assert!(!dir.join("live.sqlite").exists());

        let (opened, events) = with_sync_observations(|| LiveOverlay::open(&dir));
        opened.expect("overlay");
        // The parents that hold the entries for `overlay`, `packs` and `sha256`.
        for parent in [temp.path(), dir.as_path(), packs.as_path()] {
            let facts = std::fs::metadata(parent).expect("parent");
            assert!(
                events.iter().any(|&(_, regular, device, inode)| !regular && device == facts.dev() && inode == facts.ino()),
                "no barrier for {}",
                parent.strip_prefix(temp.path()).expect("under the test root").display()
            );
        }
        for path in [&dir, &packs, &objects] {
            assert_eq!(std::fs::metadata(path).expect("directory").permissions().mode() & 0o777, 0o750);
        }
    }

    /// Steps published in the same turn still wake the waiting Apps.
    #[test]
    fn steps_count_as_published_while_other_tables_are_behind() {
        assert!(CatchUp::ServingSessions { steps: 1, live_sequence: 1 }.published_steps());
        assert!(!BEHIND.published_steps());
    }
}
