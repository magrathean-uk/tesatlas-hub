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
/// Frames read ahead of the client. A frame is a pack, 150 kB in practice.
const BUNDLE_FRAMES_IN_FLIGHT: usize = 4;
/// A bundle ends after this long; the client resumes with `from_chunk`. It
/// bounds how long one slow client can hold a stream slot.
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
) -> HeadLookup {
    match cache.heads.served_head(store, vehicle_id) {
        Ok(crate::db::ServedHeadState::Served(head)) if head.snapshot_id == manifest_id => {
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
    let lookup = tokio::task::spawn_blocking(move || {
        resolve_head(&store, &cache, vehicle_id, query.manifest_id)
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

fn bundle_body(
    chunks: Vec<BundleChunk>,
    permit: tokio::sync::OwnedSemaphorePermit,
    device_slot: PackDeviceSlot,
    authorization: Option<Arc<BundleAuthorization>>,
    cache: Arc<PackServeCache>,
) -> Body {
    // The producer owns both slots, as it does for a single pack: a client that
    // stops reading fills the channel, the bounded send expires and the slots
    // are released.
    let (sender, receiver) = tokio::sync::mpsc::channel(BUNDLE_FRAMES_IN_FLIGHT);
    tokio::spawn(async move {
        let _permit = permit;
        let _device_slot = device_slot;
        let started = Instant::now();
        let ended_early = |reason: &'static str| std::io::Error::other(reason);
        for chunk in &chunks {
            let frame = if started.elapsed() > BUNDLE_MAX_DURATION {
                Err(ended_early("the bundle reached its time limit"))
            } else {
                match tokio::time::timeout(PACK_STREAM_IDLE_TIMEOUT, read_frame(chunk, &cache)).await {
                    Ok(Ok(frame)) => Ok(frame),
                    Ok(Err(error)) => {
                        tracing::error!(%error, digest = %chunk.digest, "cannot read a pack for a bundle");
                        Err(error)
                    }
                    Err(_) => Err(ended_early("reading a pack timed out")),
                }
            };
            let failed = frame.is_err();
            if !matches!(
                tokio::time::timeout(PACK_STREAM_IDLE_TIMEOUT, sender.send(frame)).await,
                Ok(Ok(()))
            ) || failed
            {
                // An error item aborts the response, which the client sees as
                // a body shorter than its Content-Length and resumes.
                return;
            }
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
            Some((item, Some((receiver, authorization, checked))))
        },
    ))
}

/// One frame: the header and the pack's bytes, read through a descriptor
/// opened without following links and checked against the catalogue's size
/// and the pack's digest (the digest check is skipped for a file already
/// checked, see `PackFileIdentity`).
async fn read_frame(chunk: &BundleChunk, cache: &PackServeCache) -> std::io::Result<Bytes> {
    if !(1..=MAX_ADMITTED_PHYSICAL_PACK_BYTES).contains(&chunk.bytes) {
        return Err(std::io::Error::other("pack size is outside the profile"));
    }
    let file = pack_stream::open_admitted_physical_pack(&chunk.path)?;
    let metadata = file.metadata().await?;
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
    let mut bounded = tokio::io::AsyncReadExt::take(file, chunk.bytes + 1);
    tokio::io::AsyncReadExt::read_to_end(&mut bounded, &mut frame).await?;
    if frame.len() != FRAME_HEADER_BYTES + length {
        return Err(std::io::Error::other("pack file changed while it was read"));
    }
    if !cache.is_verified(chunk.digest, identity) {
        cache.note_hashed();
        if Sha256Digest::of_bytes(&frame[FRAME_HEADER_BYTES..]) != chunk.digest {
            return Err(std::io::Error::other(
                "pack bytes do not match the catalogued digest",
            ));
        }
        // Remembered only when the file is still the one that was stat-ed.
        if bounded
            .into_inner()
            .metadata()
            .await
            .is_ok_and(|after| pack_stream::PackFileIdentity::of(&after) == identity)
        {
            cache.remember(chunk.digest, identity);
        }
    }
    Ok(Bytes::from(frame))
}
