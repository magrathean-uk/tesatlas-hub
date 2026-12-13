// SPDX-License-Identifier: AGPL-3.0-only

//! `GET /v1/vehicles/{vehicle_id}/sync/bundle?manifest_id=M&from_chunk=N`
//! (hub-sync-v1@1.6.0, capability `sync.pack_bundle`): the whole physical
//! snapshot a bootstrap manifest names, as one streamed response.
//!
//! The response body is a sequence of frames, one per chunk from `from_chunk`
//! on, in chunk order:
//!
//! ```text
//! chunk_index  u32, big endian   the chunk's ordinal in the manifest
//! length       u64, big endian   compressed bytes of the pack
//! sha256       32 bytes          the pack's SHA-256 (the manifest's digest)
//! bytes        length bytes      identical to GET /v1/packs/sha256/{digest}.sqlite.zst
//! ```
//!
//! The bearer, the vehicle grant and the catalogue head are checked once, up
//! front; the bearer and the grant are checked again as the body is delivered.
//! A bundle holds one pack-stream slot (global and per device) for its whole
//! life, where the per-pack route holds one per pack. Every pack is checked
//! against its digest before its frame is sent, as the per-pack route does.

use super::*;

pub(super) const CAPABILITY: &str = "sync.pack_bundle";
/// The profile whose clients are told of [`CAPABILITY`] in discovery.
const BUNDLE_PROFILE_ID: &str = "hub-sync-v1@1.6.0";
const BUNDLE_MEDIA_TYPE: &str = "application/vnd.teslatlas.sync-pack-bundle;version=1";
/// `chunk_index` (4) + `length` (8) + `sha256` (32).
const FRAME_HEADER_BYTES: usize = 4 + 8 + 32;
/// Includes the frame being read, queued frames and frames held by HTTP.
pub(super) const BUNDLE_FRAMES_IN_FLIGHT: usize = 4;
/// Stop producing frames after this long. The client resumes with `from_chunk`.
const BUNDLE_MAX_DURATION: Duration = Duration::from_secs(30 * 60);
/// How often the bearer and the grant are checked while the body is delivered.
const BUNDLE_AUTHORIZATION_RECHECK: Duration = Duration::from_millis(250);

/// Whether the request selected hub-sync-v1@1.6.0, exactly once.
pub(super) fn selected_in(headers: &HeaderMap) -> bool {
    let mut values = headers.get_all(SYNC_PROFILE_HEADER).iter();
    matches!(
        (values.next(), values.next()),
        (Some(value), None) if value.as_bytes() == BUNDLE_PROFILE_ID.as_bytes()
    )
}

struct BundleQuery {
    manifest_id: Uuid,
    from_chunk: u32,
}

/// `manifest_id` (a UUID, required) and `from_chunk` (decimal digits, default
/// 0), each at most once and nothing else.
fn parse_query(uri: &Uri) -> Option<BundleQuery> {
    let mut manifest_id = None;
    let mut from_chunk = None;
    for (name, value) in url::form_urlencoded::parse(uri.query()?.as_bytes()) {
        match name.as_ref() {
            "manifest_id" => {
                if manifest_id.replace(Uuid::parse_str(&value).ok()?).is_some() {
                    return None;
                }
            }
            "from_chunk" => {
                if value.is_empty()
                    || value.len() > 10
                    || !value.bytes().all(|byte| byte.is_ascii_digit())
                    || from_chunk.replace(value.parse::<u32>().ok()?).is_some()
                {
                    return None;
                }
            }
            _ => return None,
        }
    }
    Some(BundleQuery {
        manifest_id: manifest_id?,
        from_chunk: from_chunk.unwrap_or(0),
    })
}

struct BundleChunk {
    ordinal: u32,
    digest: Sha256Digest,
    bytes: u64,
    path: std::path::PathBuf,
}

enum HeadLookup {
    Found(Vec<BundleChunk>),
    /// No servable physical head of this vehicle has this manifest id.
    Unknown,
    Unavailable,
}

/// The chunks of the vehicle's served physical head when that head is
/// `manifest_id`. A superseded manifest is as unknown as one that never
/// existed: the client asks for the current manifest again. The head is read
/// through the shared cache, so a resumed bundle does not load it again.
fn resolve_head(
    store: &HubStore,
    cache: &PackServeCache,
    vehicle_id: Uuid,
    manifest_id: Uuid,
    device_id: Uuid,
) -> HeadLookup {
    match cache.heads.served_head(store, vehicle_id) {
        Ok(crate::db::ServedHeadState::Served(head)) if head.snapshot_id == manifest_id => {
            match cache.stable_bootstraps.took_stable(store, device_id, vehicle_id, manifest_id) {
                Ok(false) => {}
                Ok(true) => return stable_chunks(store, vehicle_id, manifest_id),
                Err(error) => {
                    tracing::error!(%error, %vehicle_id, "cannot tell which manifest a bundle follows");
                    return HeadLookup::Unavailable;
                }
            }
            HeadLookup::Found(
                head.chunks
                    .iter()
                    .map(|chunk| BundleChunk {
                        ordinal: chunk.ordinal,
                        digest: chunk.digest,
                        bytes: chunk.compressed_bytes,
                        path: store
                            .packs_dir()
                            .join("sha256")
                            .join(format!("{}.sqlite.zst", chunk.digest)),
                    })
                    .collect(),
            )
        }
        Ok(_) => HeadLookup::Unknown,
        Err(error) => {
            tracing::error!(%error, %vehicle_id, "cannot load the physical head for a pack bundle");
            HeadLookup::Unavailable
        }
    }
}

/// The stable (hub-sync-v1@1.8.0) chunks of head `manifest_id`, for a device
/// that bootstrapped it from its stable manifest. Both manifests of a head
/// carry its snapshot id, so the bundle follows the one the device was given.
fn stable_chunks(store: &HubStore, vehicle_id: Uuid, manifest_id: Uuid) -> HeadLookup {
    match store.physical_v3_stable_chunks(vehicle_id, manifest_id) {
        Ok(Some(chunks)) => HeadLookup::Found(
            chunks
                .iter()
                .map(|chunk| BundleChunk {
                    ordinal: chunk.ordinal,
                    digest: chunk.sha256,
                    bytes: chunk.compressed_bytes,
                    path: store
                        .packs_dir()
                        .join("sha256")
                        .join(format!("{}.sqlite.zst", chunk.sha256)),
                })
                .collect(),
        ),
        // The stable rows left with a rotation between the lookups.
        Ok(None) => HeadLookup::Unknown,
        Err(error) => {
            tracing::error!(%error, %vehicle_id, "cannot load the stable chunks for a pack bundle");
            HeadLookup::Unavailable
        }
    }
}

/// Which bootstrap manifest each device was last given per vehicle: the
/// stable one of a head (hub-sync-v1@1.8.0) or a head-bound one. The bundle
/// route names only a manifest id, which both manifests of a head share, so
/// it streams the chunks of the manifest the device holds. Kept in memory and
/// bounded; after a restart the device's offer leases decide instead.
#[derive(Default)]
pub(super) struct StableBootstraps {
    given: Mutex<HashMap<(Uuid, Uuid), Option<Uuid>>>,
}

/// Devices and vehicles remembered at once; past it the record restarts and
/// the leases decide for the devices it forgot.
const MAX_REMEMBERED_BOOTSTRAPS: usize = 4_096;

impl StableBootstraps {
    /// `device_id` was given the stable manifest of head `snapshot_id`.
    pub(super) fn record(&self, device_id: Uuid, vehicle_id: Uuid, snapshot_id: Uuid) {
        self.remember(device_id, vehicle_id, Some(snapshot_id));
    }

    /// `device_id` was given a head-bound bootstrap manifest of the vehicle.
    pub(super) fn record_head_bound(&self, device_id: Uuid, vehicle_id: Uuid) {
        self.remember(device_id, vehicle_id, None);
    }

    fn remember(&self, device_id: Uuid, vehicle_id: Uuid, given: Option<Uuid>) {
        let mut remembered = self.given.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if remembered.len() >= MAX_REMEMBERED_BOOTSTRAPS && !remembered.contains_key(&(device_id, vehicle_id)) {
            remembered.clear();
        }
        remembered.insert((device_id, vehicle_id), given);
    }

    /// Whether a bundle of head `snapshot_id` for this device follows the
    /// head's stable manifest.
    fn took_stable(
        &self,
        store: &HubStore,
        device_id: Uuid,
        vehicle_id: Uuid,
        snapshot_id: Uuid,
    ) -> Result<bool, crate::db::StoreError> {
        let remembered = self
            .given
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .get(&(device_id, vehicle_id))
            .copied();
        match remembered {
            Some(given) => Ok(given == Some(snapshot_id)),
            None => store.device_leases_only_stable_chunks_at(
                device_id,
                vehicle_id,
                snapshot_id,
                current_epoch_ms().map_err(|_| crate::db::StoreError::PhysicalV3RetentionInvalid)?,
            ),
        }
    }
}

/// What a bundle's body rechecks as it is delivered: the bearer still
/// authenticates and the device still holds the vehicle.
struct BundleAuthorization {
    store: Arc<HubStore>,
    bearer: zeroize::Zeroizing<String>,
    vehicle_id: Uuid,
}

impl BundleAuthorization {
    fn allows_delivery(&self) -> bool {
        let Ok(Some(device)) = self.store.authenticate_device(&self.bearer) else {
            return false;
        };
        matches!(
            self.store.vehicle_accessible(
                VehicleScope::Device(device.device_id),
                self.vehicle_id,
                VehicleVisibility::Active,
            ),
            Ok(true)
        )
    }
}

pub(super) async fn pack_bundle(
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
    if let Err(denied) =
        require_vehicle_access(&state, &device, vehicle_id, VehicleVisibility::Active)
    {
        return denied.into_public_api_response();
    }
    let Some(query) = parse_query(&uri) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    // The catalogue pass reads and verifies the whole head, so it runs off the
    // async runtime like the other lineage-verifying routes.
    let store = Arc::clone(&state.store);
    let cache = Arc::clone(&state.pack_cache);
    let device_id = device.device_id;
    let lookup = tokio::task::spawn_blocking(move || {
        resolve_head(&store, &cache, vehicle_id, query.manifest_id, device_id)
    })
    .await
    .unwrap_or(HeadLookup::Unavailable);
    let mut chunks = match lookup {
        HeadLookup::Found(chunks) => chunks,
        HeadLookup::Unknown => return StatusCode::NOT_FOUND.into_response(),
        HeadLookup::Unavailable => return StatusCode::SERVICE_UNAVAILABLE.into_response(),
    };
    let Ok(total_chunks) = u32::try_from(chunks.len()) else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    if query.from_chunk > total_chunks {
        return StatusCode::BAD_REQUEST.into_response();
    }
    chunks.retain(|chunk| chunk.ordinal >= query.from_chunk);
    let content_length = chunks
        .iter()
        .map(|chunk| FRAME_HEADER_BYTES as u64 + chunk.bytes)
        .sum::<u64>();
    let mut response = Response::builder()
        .status(StatusCode::OK)
        .header(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))
        .header(header::CONTENT_TYPE, HeaderValue::from_static(BUNDLE_MEDIA_TYPE))
        .header(header::CONTENT_LENGTH, content_length);
    if method == axum::http::Method::HEAD {
        // A HEAD names the bundle's size and takes no stream slot.
        response = response.header(header::ACCEPT_RANGES, HeaderValue::from_static("none"));
        return response
            .body(Body::empty())
            .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response());
    }
    let Some(device_slot) = state.try_acquire_pack_device_slot(device.device_id) else {
        return pack_slots_busy();
    };
    let Ok(permit) = state.pack_stream_slots.clone().try_acquire_owned() else {
        return pack_slots_busy();
    };
    let authorization = state.require_device_auth.then(|| {
        Arc::new(BundleAuthorization {
            store: Arc::clone(&state.store),
            bearer: zeroize::Zeroizing::new(
                bearer_from_headers(&headers)
                    .expect("authenticated bearer")
                    .to_owned(),
            ),
            vehicle_id,
        })
    });
    let body = bundle_body(
        chunks,
        permit,
        device_slot,
        authorization,
        Arc::clone(&state.pack_cache),
    );
    response
        .header(header::ACCEPT_RANGES, HeaderValue::from_static("none"))
        .body(body)
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

fn pack_slots_busy() -> Response {
    (
        StatusCode::SERVICE_UNAVAILABLE,
        [(header::RETRY_AFTER, HeaderValue::from_static("1"))],
    )
        .into_response()
}

/// HTTP can retain the last frame after dropping the body, or split it into
/// several writes. Keep both stream slots and one frame permit with the
/// allocation until the last slice is written or discarded.
struct BundleFrame {
    bytes: Vec<u8>,
    _slots: Arc<(tokio::sync::OwnedSemaphorePermit, PackDeviceSlot)>,
    _frame: tokio::sync::OwnedSemaphorePermit,
}

impl AsRef<[u8]> for BundleFrame {
    fn as_ref(&self) -> &[u8] {
        &self.bytes
    }
}

fn bundle_body(
    chunks: Vec<BundleChunk>,
    permit: tokio::sync::OwnedSemaphorePermit,
    device_slot: PackDeviceSlot,
    authorization: Option<Arc<BundleAuthorization>>,
    cache: Arc<PackServeCache>,
) -> Body {
    if chunks.is_empty() {
        return Body::empty();
    }
    let slots = Arc::new((permit, device_slot));
    let (sender, receiver) = tokio::sync::mpsc::channel(BUNDLE_FRAMES_IN_FLIGHT);
    tokio::spawn(async move {
        // Cancel a pending file read or capacity wait on disconnect.
        tokio::select! {
            biased;
            _ = sender.closed() => {}
            () = produce_frames(&sender, chunks, &cache, &slots) => {}
        }
    });
    Body::from_stream(stream::unfold(
        Some((receiver, authorization, None::<Instant>)),
        |state| async move {
            let (mut receiver, authorization, mut checked) = state?;
            let item = receiver.recv().await?;
            if let Some(access) = authorization.as_ref()
                && checked.is_none_or(|at| at.elapsed() >= BUNDLE_AUTHORIZATION_RECHECK)
            {
                let access = Arc::clone(access);
                let allowed = tokio::task::spawn_blocking(move || access.allows_delivery())
                    .await
                    .unwrap_or(false);
                if !allowed {
                    return Some((
                        Err(std::io::Error::new(
                            std::io::ErrorKind::PermissionDenied,
                            "pack access is no longer authorised",
                        )),
                        None,
                    ));
                }
                checked = Some(Instant::now());
            }
            let next = item.is_ok().then_some((receiver, authorization, checked));
            Some((item, next))
        },
    ))
}

async fn produce_frames(
    sender: &tokio::sync::mpsc::Sender<std::io::Result<Bytes>>,
    chunks: Vec<BundleChunk>,
    cache: &Arc<PackServeCache>,
    slots: &Arc<(tokio::sync::OwnedSemaphorePermit, PackDeviceSlot)>,
) {
    let budget = Arc::new(tokio::sync::Semaphore::new(BUNDLE_FRAMES_IN_FLIGHT));
    let deadline = tokio::time::Instant::now() + BUNDLE_MAX_DURATION;
    let mut reads = tokio::task::JoinSet::new();
    for chunk in chunks {
        // Reserve before allocating. Dequeuing a frame for authorisation or
        // handing it to HTTP must not let the reader allocate a replacement.
        // A single frame can take longer than the idle timeout to drain.
        // ConnectionIo observes write progress. Only the overall production
        // deadline applies while waiting for a frame to be released.
        let Ok(Ok(permit)) =
            tokio::time::timeout_at(deadline, Arc::clone(&budget).acquire_owned()).await
        else {
            return;
        };
        let frame = if tokio::time::Instant::now() >= deadline {
            Err(std::io::Error::other("the bundle reached its time limit"))
        } else {
            let digest = chunk.digest;
            let cache = Arc::clone(cache);
            let slots = Arc::clone(slots);
            // Dispatch the whole read once. A filesystem call still running
            // after cancellation keeps the same permits as a delivered frame.
            reads.spawn_blocking(move || {
                let bytes = read_frame(&chunk, &cache)?;
                Ok(Bytes::from_owner(BundleFrame {
                    bytes,
                    _slots: slots,
                    _frame: permit,
                }))
            });
            let read = async {
                reads
                    .join_next()
                    .await
                    .expect("one pending frame read")
                    .map_err(std::io::Error::other)?
            };
            match tokio::time::timeout(PACK_STREAM_IDLE_TIMEOUT, read).await {
                Ok(Ok(frame)) => Ok(frame),
                Ok(Err(error)) => {
                    tracing::error!(%error, %digest, "cannot read a pack for a bundle");
                    Err(error)
                }
                Err(_) => Err(std::io::Error::other("reading a pack timed out")),
            }
        };
        // Every earlier queued frame holds a permit, so there is room even
        // for a terminal read error. The client resumes after a short body.
        let failed = frame.is_err();
        if sender.try_send(frame).is_err() || failed {
            return;
        }
    }
}

/// One frame: the header and the pack's bytes, read through a descriptor
/// opened without following links and checked against the catalogue's size
/// and the pack's digest (the digest check is skipped for a file already
/// checked, see `PackFileIdentity`).
fn read_frame(chunk: &BundleChunk, cache: &PackServeCache) -> std::io::Result<Vec<u8>> {
    if !(1..=MAX_ADMITTED_PHYSICAL_PACK_BYTES).contains(&chunk.bytes) {
        return Err(std::io::Error::other("pack size is outside the profile"));
    }
    let mut file = pack_stream::open_admitted_physical_pack_file(&chunk.path)?;
    let metadata = file.metadata()?;
    if !metadata.is_file() || metadata.len() != chunk.bytes {
        return Err(std::io::Error::other(
            "pack file does not match its catalogue entry",
        ));
    }
    let identity = pack_stream::PackFileIdentity::of(&metadata);
    let length = usize::try_from(chunk.bytes)
        .map_err(|_| std::io::Error::other("pack is too large"))?;
    let mut frame = Vec::with_capacity(FRAME_HEADER_BYTES + length);
    frame.extend_from_slice(&chunk.ordinal.to_be_bytes());
    frame.extend_from_slice(&chunk.bytes.to_be_bytes());
    frame.extend_from_slice(chunk.digest.as_bytes());
    frame.resize(FRAME_HEADER_BYTES + length, 0);
    file.read_exact(&mut frame[FRAME_HEADER_BYTES..])?;
    // Probe for growth without reserving more payload memory.
    match file.read_exact(&mut [0]) {
        Err(error) if error.kind() == std::io::ErrorKind::UnexpectedEof => {}
        Err(error) => return Err(error),
        Ok(()) => return Err(std::io::Error::other("pack file changed while it was read")),
    }
    if !cache.is_verified(chunk.digest, identity) {
        cache.note_hashed();
        if Sha256Digest::of_bytes(&frame[FRAME_HEADER_BYTES..]) != chunk.digest {
            return Err(std::io::Error::other(
                "pack bytes do not match the catalogued digest",
            ));
        }
        // Remembered only when the file is still the one that was stat-ed.
        if file
            .metadata()
            .is_ok_and(|after| pack_stream::PackFileIdentity::of(&after) == identity)
        {
            cache.remember(chunk.digest, identity);
        }
    }
    Ok(frame)
}
