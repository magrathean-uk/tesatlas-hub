// SPDX-License-Identifier: AGPL-3.0-only

//! The pack route's body: open, verify and stream one stored pack, with its
//! range handling.

use super::*;
use crate::http_range::RangeError;

/// How long after its last change a pack file must have been quiet before a
/// digest check of it is remembered. A file touched inside the same coarse
/// timestamp as the check could change again without moving its identity
/// (the "racily clean" case), so such a check is never trusted twice.
const VERIFIED_PACK_SETTLE_SECONDS: i64 = 3;
/// The most digest checks remembered. A Hub serves a few thousand packs; the
/// map is dropped whole past this, and each pack is then re-checked once.
const MAX_REMEMBERED_PACK_CHECKS: usize = 16_384;

/// Which file a digest check was made against: the device and inode, the size
/// and both change times. A pack replaced, rewritten or truncated in place
/// moves at least one of them (the inode change time cannot be set by a
/// process), so a remembered check is only reused for the exact file it saw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct PackFileIdentity {
    device: u64,
    inode: u64,
    bytes: u64,
    modified: (i64, i64),
    changed: (i64, i64),
}

impl PackFileIdentity {
    pub(super) fn of(metadata: &std::fs::Metadata) -> Self {
        Self {
            device: metadata.dev(),
            inode: metadata.ino(),
            bytes: metadata.len(),
            modified: (metadata.mtime(), metadata.mtime_nsec()),
            changed: (metadata.ctime(), metadata.ctime_nsec()),
        }
    }

    fn is_settled(self, settle_seconds: i64) -> bool {
        let Ok(now) = SystemTime::now().duration_since(UNIX_EPOCH) else {
            return false;
        };
        let now = i64::try_from(now.as_secs()).unwrap_or(i64::MAX);
        now.saturating_sub(self.modified.0.max(self.changed.0)) >= settle_seconds
    }
}

/// The digest checks this Hub has already made on its pack files. A pack is
/// named by its SHA-256 and written once, so the check made when a file is
/// first served holds for as long as the same file is on disk; the next
/// request reads and hashes it again only if the file has moved.
pub(super) struct PackServeCache {
    verified: Mutex<HashMap<Sha256Digest, PackFileIdentity>>,
    settle_seconds: i64,
    /// The served physical heads, loaded once per catalogue state.
    pub(super) heads: crate::db::ServedHeadCache,
    /// Packs read and hashed, for tests that prove a check is not repeated.
    #[cfg(test)]
    pub(super) hashed: std::sync::atomic::AtomicUsize,
}

impl Default for PackServeCache {
    fn default() -> Self {
        Self::with_settle_seconds(VERIFIED_PACK_SETTLE_SECONDS)
    }
}

impl PackServeCache {
    pub(super) fn with_settle_seconds(settle_seconds: i64) -> Self {
        Self {
            verified: Mutex::new(HashMap::new()),
            settle_seconds,
            heads: crate::db::ServedHeadCache::default(),
            #[cfg(test)]
            hashed: std::sync::atomic::AtomicUsize::new(0),
        }
    }

    /// Count one pack read and hashed (tests only).
    pub(super) fn note_hashed(&self) {
        #[cfg(test)]
        self.hashed.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }

    pub(super) fn is_verified(&self, digest: Sha256Digest, identity: PackFileIdentity) -> bool {
        self.verified
            .lock()
            .is_ok_and(|verified| verified.get(&digest) == Some(&identity))
    }

    /// Remember a successful digest check of the file `identity` describes.
    pub(super) fn remember(&self, digest: Sha256Digest, identity: PackFileIdentity) {
        if !identity.is_settled(self.settle_seconds) {
            return;
        }
        if let Ok(mut verified) = self.verified.lock() {
            if verified.len() >= MAX_REMEMBERED_PACK_CHECKS {
                verified.clear();
            }
            verified.insert(digest, identity);
        }
    }
}

/// The `Range` a pack request may be served: none when an `If-Range` names
/// another representation than this digest's strong ETag (a date included),
/// so the answer is the full 200 body (RFC 9110, section 13.1.5).
pub(super) fn pack_range_header(
    headers: &HeaderMap,
    digest: Sha256Digest,
) -> Result<Option<&str>, RangeError> {
    let mut fields = headers.get_all(header::RANGE).iter();
    let Some(first) = fields.next() else {
        return Ok(None);
    };
    if headers
        .get(header::IF_RANGE)
        .is_some_and(|tag| tag.as_bytes() != format!("\"{digest}\"").as_bytes())
    {
        return Ok(None);
    }
    // Multiple field lines are one comma-separated value. The pack route
    // serves one range only. Never return just the first part of a request.
    if fields.next().is_some() {
        return Err(RangeError::MultipleRanges);
    }
    Ok(first.to_str().ok())
}

pub(super) async fn stream_pack(
    stored: StoredPack,
    range_header: Result<Option<&str>, RangeError>,
    permit: tokio::sync::OwnedSemaphorePermit,
    device_slot: PackDeviceSlot,
    verify_digest: bool,
    media_type: &'static str,
    cache: &PackServeCache,
) -> Response {
    let opened = if verify_digest {
        open_admitted_physical_pack(&stored.path)
    } else {
        tokio::fs::File::open(&stored.path).await
    };
    let mut file = match opened {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            tracing::error!(digest = %stored.digest, "published pack file is missing");
            return StatusCode::SERVICE_UNAVAILABLE.into_response();
        }
        Err(error) => {
            tracing::error!(%error, digest = %stored.digest, "cannot open pack file");
            return StatusCode::SERVICE_UNAVAILABLE.into_response();
        }
    };
    let metadata = match file.metadata().await {
        Ok(metadata) if metadata.is_file() && metadata.len() == stored.compressed_bytes => metadata,
        Ok(_) => {
            tracing::error!(digest = %stored.digest, "published pack file size mismatch");
            return StatusCode::SERVICE_UNAVAILABLE.into_response();
        }
        Err(error) => {
            tracing::error!(%error, digest = %stored.digest, "cannot stat pack file");
            return StatusCode::SERVICE_UNAVAILABLE.into_response();
        }
    };
    // Every pack, a legacy catalogued one included, is checked against its
    // digest through the descriptor it is served from before any byte is
    // sent, so a same-size damaged file is refused for a range too. The check
    // is made once per file: a file whose identity is the one already checked
    // (see `PackFileIdentity`) streams from its descriptor without being read
    // and hashed again.
    let identity = PackFileIdentity::of(&metadata);
    let already_verified = cache.is_verified(stored.digest, identity);
    let verified_bytes = if already_verified {
        None
    } else {
        cache.note_hashed();
        let max_bytes = if verify_digest {
            MAX_ADMITTED_PHYSICAL_PACK_BYTES
        } else {
            MAX_CATALOGUED_PACK_BYTES
        };
        let bytes = match read_verified_physical_pack(
            &mut file,
            stored.compressed_bytes,
            stored.digest,
            max_bytes,
        )
        .await
        {
            Ok(bytes) => bytes,
            Err(error) => {
                tracing::error!(%error, digest = %stored.digest, "cannot verify pack bytes against their digest");
                return StatusCode::SERVICE_UNAVAILABLE.into_response();
            }
        };
        // Remembered only when the file is the one that was stat-ed before
        // the read, so a write during the read is not blessed.
        if file
            .metadata()
            .await
            .is_ok_and(|after| PackFileIdentity::of(&after) == identity)
        {
            cache.remember(stored.digest, identity);
        }
        Some(bytes)
    };
    let range = match range_header.and_then(|field| parse_single_range(field, metadata.len())) {
        Ok(range) => range,
        Err(_) => return range_not_satisfiable(metadata.len()),
    };
    let content_length = match HeaderValue::from_str(&range.len().to_string()) {
        Ok(value) => value,
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    let etag = match HeaderValue::from_str(&format!("\"{}\"", stored.digest)) {
        Ok(value) => value,
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    let mut response = Response::builder()
        .status(if range.is_partial() {
            StatusCode::PARTIAL_CONTENT
        } else {
            StatusCode::OK
        })
        .header(
            header::CACHE_CONTROL,
            HeaderValue::from_static("private, max-age=31536000, immutable"),
        )
        .header(header::CONTENT_TYPE, HeaderValue::from_static(media_type))
        .header(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"))
        .header(header::CONTENT_LENGTH, content_length)
        .header(header::ETAG, etag);
    if range.is_partial() {
        let content_range = match HeaderValue::from_str(&range.content_range()) {
            Ok(value) => value,
            Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        };
        response = response.header(header::CONTENT_RANGE, content_range);
    }
    let body = match verified_bytes {
        Some(verified_bytes) => {
            let start = usize::try_from(range.start).expect("pack start fits usize");
            let end = usize::try_from(range.end + 1).expect("pack end fits usize");
            verified_pack_body(
                verified_bytes.slice(start..end),
                permit,
                device_slot,
                PACK_STREAM_IDLE_TIMEOUT,
            )
        }
        None => {
            if tokio::io::AsyncSeekExt::seek(&mut file, std::io::SeekFrom::Start(range.start))
                .await
                .is_err()
            {
                return StatusCode::SERVICE_UNAVAILABLE.into_response();
            }
            pack_stream_body(
                tokio::io::AsyncReadExt::take(file, range.len()),
                permit,
                device_slot,
                PACK_STREAM_IDLE_TIMEOUT,
            )
        }
    };
    response
        .body(body)
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

pub(super) fn open_admitted_physical_pack(path: &FsPath) -> std::io::Result<tokio::fs::File> {
    open_admitted_physical_pack_file(path).map(tokio::fs::File::from_std)
}

pub(super) fn open_admitted_physical_pack_file(path: &FsPath) -> std::io::Result<fs::File> {
    let descriptor = open(
        path,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK,
        Mode::empty(),
    )
    .map_err(|_| std::io::Error::other("admitted physical pack cannot be safely opened"))?;
    Ok(descriptor.into())
}

pub(super) async fn read_verified_physical_pack(
    file: &mut tokio::fs::File,
    expected_bytes: u64,
    expected_digest: Sha256Digest,
    max_bytes: u64,
) -> std::io::Result<Bytes> {
    if !(1..=max_bytes).contains(&expected_bytes) {
        return Err(std::io::Error::other("pack size is outside the profile"));
    }
    tokio::io::AsyncSeekExt::seek(file, std::io::SeekFrom::Start(0)).await?;
    let capacity = usize::try_from(expected_bytes)
        .map_err(|_| std::io::Error::other("admitted physical pack is too large"))?;
    let mut bytes = Vec::with_capacity(capacity);
    let mut bounded = tokio::io::AsyncReadExt::take(file, expected_bytes + 1);
    tokio::io::AsyncReadExt::read_to_end(&mut bounded, &mut bytes).await?;
    // Hashing a whole pack would hold a runtime thread for as long as it takes.
    let bytes = Bytes::from(bytes);
    let hashed = bytes.clone();
    let digest = tokio::task::spawn_blocking(move || Sha256Digest::of_bytes(&hashed))
        .await
        .map_err(std::io::Error::other)?;
    if bytes.len() != capacity || digest != expected_digest {
        return Err(std::io::Error::other(
            "pack bytes do not match the catalogued digest",
        ));
    }
    Ok(bytes)
}

fn range_not_satisfiable(complete_length: u64) -> Response {
    let content_range = HeaderValue::from_str(&unsatisfied_content_range(complete_length))
        .expect("content range made only from digits");
    (
        StatusCode::RANGE_NOT_SATISFIABLE,
        [
            (header::ACCEPT_RANGES, HeaderValue::from_static("bytes")),
            (header::CONTENT_RANGE, content_range),
        ],
    )
        .into_response()
}
